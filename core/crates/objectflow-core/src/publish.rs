//! A publish's dry run: a change's source checked and its examples run
//! (step 1, by the core's own checker since ADR-0156), loaded as the next
//! version, compared with the installed one, and every object read into the
//! impact report a person approves (`publish-and-import.md` §1 steps 1 to 4,
//! §2, ADR-0155).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::eval::{Evaluator, NotRun, truth};
use crate::model::{Declared, Enforce, Kind, Library, PROPOSAL, Type};
use crate::reads::{self, Availability};
use crate::request::{failing_invariants, names_read, takes_from};
use crate::value::Value;
use crate::world::{Object, World};

/// How much a finding matters (`publish-and-import.md` §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The publish is refused.
    Fatal,
    /// A person must choose before it can proceed.
    Decision,
    /// Reported, and it proceeds.
    Notice,
}

impl Severity {
    pub fn text(self) -> &'static str {
        match self {
            Severity::Fatal => "fatal",
            Severity::Decision => "decision",
            Severity::Notice => "notice",
        }
    }
}

/// One thing a publish has to say, with the objects it names.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    /// The impact's category, which names what it is about.
    pub code: String,
    pub message: String,
    pub affected: Vec<String>,
}

/// What a dry run found: the parts of `publish-and-import.md` §2's
/// `PublishReport` the core computes, the rest named as not computed where
/// [`report_json`] writes it (ADR-0155 decision 5).
#[derive(Clone, Debug, PartialEq)]
pub struct PublishReport {
    pub version: i64,
    pub accepted: bool,
    pub now: i64,
    pub findings: Vec<Finding>,
    pub change_id: Option<String>,
    pub source_ref: Option<String>,
    pub source_digest: Option<String>,
    pub proposals_invalidated: usize,
    /// Per transition, `<Type>.<transition>`, the examples that request it,
    /// applied and refused; reported, never required (ADR-0136).
    pub examples: BTreeMap<String, Vec<String>>,
    /// Per type, the guard conditions the contradiction analysis decided in
    /// full, of all it read (ADR-0137).
    pub analysed: BTreeMap<String, (usize, usize)>,
    /// Every declared type's metric dimensions that name an actor in the
    /// version under publish, as `declaration` marks them, for an upper
    /// layer's door (`publish-and-import.md` §2, ADR-0114); none where the
    /// version does not load.
    pub person_dimensions: Vec<String>,
    /// Each invariant a type of the version declares, `<Type>.<name>`, by
    /// its form, `local`, `traversal` or `type_scan` (§3.4, ADR-0055).
    pub invariant_forms: BTreeMap<String, String>,
    /// Each invariant a type of the version declares with the transitions
    /// that could violate it (`DESIGN.md` §5.6).
    pub could_violate: BTreeMap<String, Vec<String>>,
}

impl PublishReport {
    /// The ids each impact names, per category (ADR-0096).
    pub fn affected(&self) -> BTreeMap<String, Vec<String>> {
        self.findings
            .iter()
            .filter(|f| !f.affected.is_empty())
            .map(|f| (f.code.clone(), f.affected.clone()))
            .collect()
    }

    pub fn fatal(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Fatal)
    }
}

/// What a dry run reads its change from.
#[derive(Debug)]
pub struct Draft<'a> {
    pub change_id: Option<&'a str>,
    pub source: &'a [(String, String)],
    pub source_ref: Option<&'a str>,
    pub source_digest: Option<&'a str>,
    /// Whose offers are compared, the actor asking.
    pub actor: &'a str,
}

/// A change's dry run computed on a read of the store beside its writes,
/// for a `submit` or `refresh` to record without computing it under the
/// writer's lock (DRYRUN-LOCK): taken only where the change and the store's
/// version are what the read saw, and computed again otherwise. The report
/// is the reviewer's to read, and an approval computes its own again.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub change: String,
    /// The change's version and the store's declaration version it was
    /// computed at.
    pub change_version: i64,
    pub at: i64,
    pub report: PublishReport,
}

/// A change as a dry run reads it: its id, version and state, and its
/// draft, read once so its checks run with no read of the store open
/// (ADR-0195 decision 1).
#[derive(Debug)]
pub struct ChangeRead {
    pub change: String,
    pub change_version: i64,
    pub state: String,
    pub source: Vec<(String, String)>,
    pub source_ref: String,
    pub source_digest: String,
}

impl ChangeRead {
    /// The draft it holds, as the actor given asks for its dry run.
    pub fn draft<'a>(&'a self, actor: &'a str) -> Draft<'a> {
        Draft {
            change_id: Some(&self.change),
            source: &self.source,
            source_ref: Some(&self.source_ref),
            source_digest: Some(&self.source_digest),
            actor,
        }
    }
}

/// A `DeclarationChange` as the world holds it, or none.
pub fn change_read(world: &World<'_>, change: &str) -> Result<Option<ChangeRead>, NotRun> {
    let Some(o) = world
        .get(change)?
        .filter(|o| o.type_ == crate::model::DECLARATION_CHANGE)
    else {
        return Ok(None);
    };
    let (source, source_ref, source_digest) = draft_of(o);
    Ok(Some(ChangeRead {
        change: o.id.clone(),
        change_version: o.version,
        state: o.state.clone(),
        source,
        source_ref,
        source_digest,
    }))
}

/// A change's source, reference and digest, as its record holds them.
pub(crate) fn draft_of(o: &Object) -> (Vec<(String, String)>, String, String) {
    let text = |a: &str| match o.attr(a) {
        Value::Text(t) => t,
        _ => String::new(),
    };
    let source: Vec<(String, String)> =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text("source"))
            .unwrap_or_default()
            .into_iter()
            .map(|(n, t)| (n, t.as_str().unwrap_or_default().to_string()))
            .collect();
    (source, text("source_ref"), text("source_digest"))
}

/// The dry run a `submit` or `refresh` of a change would record, computed on
/// a read; none where the id names no change in a state either is taken
/// from.
#[cfg(test)]
pub fn prepare(world: &World<'_>, change: &str, actor: &str) -> Result<Option<Prepared>, NotRun> {
    let Some(o) = world
        .get(change)?
        .filter(|o| o.type_ == crate::model::DECLARATION_CHANGE)
        .filter(|o| o.state == "DRAFTED" || o.state == "SUBMITTED")
    else {
        return Ok(None);
    };
    let (source, source_ref, source_digest) = draft_of(o);
    let report = dry_run(
        world,
        &Draft {
            change_id: Some(&o.id),
            source: &source,
            source_ref: Some(&source_ref),
            source_digest: Some(&source_digest),
            actor,
        },
    )?;
    Ok(Some(Prepared {
        change: o.id.clone(),
        change_version: o.version,
        at: world.lib.version,
        report,
    }))
}

/// Findings gathered by category, in the order first met, with the ids each
/// already names, by its place, so that naming one more is a lookup and not
/// a search of its list: a backfill names every object of its type under one
/// finding, which a search would make quadratic in them.
#[derive(Debug, Default)]
struct Found(Vec<Finding>, BTreeMap<usize, BTreeSet<String>>);

impl Found {
    fn add(
        &mut self,
        severity: Severity,
        code: String,
        message: impl Into<String>,
        id: Option<&str>,
    ) {
        let message = message.into();
        let Found(findings, named) = self;
        let at = match findings.iter().position(|f| f.code == code) {
            // one of its code met already takes the graver severity and its
            // message, so a fatal met after a notice of its code refuses the
            // publish whatever order the objects are met in
            Some(at) => {
                let f = &mut findings[at];
                if gravity(severity) < gravity(f.severity) {
                    f.severity = severity;
                    f.message = message;
                }
                at
            }
            None => {
                findings.push(Finding {
                    severity,
                    code,
                    message,
                    affected: Vec::new(),
                });
                findings.len() - 1
            }
        };
        if let Some(id) = id {
            let f = &mut findings[at];
            // seeded from the list the first time, for a finding pushed
            // whole rather than added
            let named = named
                .entry(at)
                .or_insert_with(|| f.affected.iter().cloned().collect());
            if named.insert(id.to_string()) {
                f.affected.push(id.to_string());
            }
        }
    }
}

/// How grave a severity is, the gravest least: a fatal finding, then a
/// decision, then a notice.
fn gravity(s: Severity) -> u8 {
    match s {
        Severity::Fatal => 0,
        Severity::Decision => 1,
        Severity::Notice => 2,
    }
}

/// A report as the wire and a change's `report` carry it: the parts the core
/// computes, and those it does not, `invariants` to `flags`, named in
/// `not_computed` (ADR-0155 decision 5).
pub fn report_json(r: &PublishReport) -> serde_json::Value {
    serde_json::json!({
        "version": r.version,
        "accepted": r.accepted,
        "now": crate::value::timestamp_text(r.now),
        "findings": r.findings.iter().map(|f| serde_json::json!({
            "severity": f.severity.text(), "code": f.code, "message": f.message,
            "affected": f.affected.len(), "sample": f.affected.iter().take(5).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "change_id": r.change_id,
        "source_ref": r.source_ref,
        "source_digest": r.source_digest,
        "proposals_invalidated": r.proposals_invalidated,
        "affected": r.affected(),
        "examples": r.examples,
        "analysed": r.analysed,
        "person_dimensions": r.person_dimensions,
        "invariant_forms": r.invariant_forms,
        "could_violate": r.could_violate,
        "not_computed": [
            "invariants", "sweepable", "unsweepable", "queryable_derives", "worst_case_fanout",
            "observed_fanout", "replaced_creations", "creations_past_first_state", "observing_clauses",
            "flags",
        ],
    })
}

/// The dry run over a sandbox's objects.
pub fn dry_run(world: &World<'_>, draft: &Draft<'_>) -> Result<PublishReport, NotRun> {
    simulate_as(world, draft, false).map(|s| s.report)
}

/// A dry run, and what an approval would install from it: the next
/// version's library and every object as its mappings leave it, so the
/// publish does what its dry run reported (`publish-and-import.md` §1).
#[derive(Debug)]
pub struct Simulated {
    pub report: PublishReport,
    /// Each object shared with the store as read where the version leaves
    /// it as it was (ADR-0222).
    pub install: Option<(Library, BTreeMap<String, Rc<Object>>)>,
}

pub fn simulate(world: &World<'_>, draft: &Draft<'_>) -> Result<Simulated, NotRun> {
    simulate_as(world, draft, true)
}

/// [`simulate`], keeping what an approval installs only where it is
/// installing: a dry run's report needs no copy of every object as the
/// mappings leave it, which would be a third copy of the store in memory,
/// beside the store as read and the simulation (MEMORY).
fn simulate_as(
    world: &World<'_>,
    draft: &Draft<'_>,
    installing: bool,
) -> Result<Simulated, NotRun> {
    let checked = checks_of(world.lib, world.now, draft)?;
    simulate_checked(world, draft, checked, installing)
}

/// Step 1 of a dry run, the checks and the examples, which read the
/// installed version and nothing of the store: run with no read of the store
/// open, so a change's checks, which an agent's large change made take
/// minutes, hold no read mark that an erasure's cut of the write-ahead log
/// must wait for (eighth production review ERASE-WAL-DRYRUN, ADR-0195
/// decision 1).
#[derive(Debug)]
pub struct Checked {
    found: Found,
    report: PublishReport,
    at: i64,
}

/// The checks of a draft against the installed version `old`, at `now`.
pub fn checks_of(old: &Library, now: i64, draft: &Draft<'_>) -> Result<Checked, NotRun> {
    checks_until(old, now, draft, None)
}

/// [`checks_of`] by a deadline, where one is given: a dry run's, so a
/// change's checks hold its one slot no longer than the deadline (eleventh
/// production review). Checks past it are not run as a read past its
/// deadline is not, their findings incomplete.
pub fn checks_until(
    old: &Library,
    now: i64,
    draft: &Draft<'_>,
    until: Option<std::time::Instant>,
) -> Result<Checked, NotRun> {
    let deadline = crate::check::until(until);
    let checked = checks_by(old, now, draft)?;
    if deadline.passed() {
        return Err(NotRun::TimedOut(
            "the change's checks passed the dry run's deadline; a change this large needs a longer --dry-run-timeout"
                .into(),
        ));
    }
    Ok(checked)
}

fn checks_by(old: &Library, now: i64, draft: &Draft<'_>) -> Result<Checked, NotRun> {
    let mut found = Found::default();
    let report = PublishReport {
        version: old.version + 1,
        accepted: false,
        now,
        findings: Vec::new(),
        change_id: draft.change_id.map(str::to_string),
        source_ref: draft.source_ref.map(str::to_string),
        source_digest: draft.source_digest.map(str::to_string),
        proposals_invalidated: 0,
        examples: BTreeMap::new(),
        analysed: BTreeMap::new(),
        person_dimensions: Vec::new(),
        invariant_forms: BTreeMap::new(),
        could_violate: BTreeMap::new(),
    };
    // step 1, the checks and the examples (ADR-0156), each module against
    // the installed version of it, the examples reading the files the
    // change carries beside the version (ADR-0232 decision 1)
    let previous: BTreeMap<String, String> = old.source.iter().cloned().collect();
    let (version, carried) = crate::source::parted(draft.source);
    let read = |name: &str| {
        carried
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.clone())
    };
    let checks = crate::check::checked_as(&version, &previous, &read, true);
    // every declared type's marks in the version under publish, read from
    // it whether or not its impact can be (§2, ADR-0114)
    let person_dimensions = match Library::load(&version) {
        Ok(lib) => {
            let mut out = Vec::new();
            for (tn, t) in &lib.types {
                if !builtin(tn) && t.observation_on.is_none() {
                    out.extend(crate::metric::person_dimensions(&lib, tn)?);
                }
            }
            out.sort();
            out
        }
        Err(_) => Vec::new(),
    };
    let report = PublishReport {
        examples: checks.examples,
        analysed: checks.analysed,
        invariant_forms: checks.forms,
        could_violate: checks.violators,
        person_dimensions,
        ..report
    };
    // each of the checks' findings of its own, never merged with another
    // of its code, since each says a different thing (D608); an exact repeat
    // once, found by a set, never by comparing each with every one before
    // it, which is quadratic in a change's findings (thirteenth production
    // review D)
    let mut seen: BTreeSet<(String, String)> = found
        .0
        .iter()
        .map(|f| (f.code.clone(), f.message.clone()))
        .collect();
    for f in checks.findings {
        let severity = match f.severity {
            crate::check::Severity::Fatal => Severity::Fatal,
            crate::check::Severity::Notice => Severity::Notice,
        };
        let (severity, code) = match f.code.as_str() {
            // an example's failure by the name the design gives it (ADR-0136
            // decision 5, publish-and-import.md §1 step 1)
            "example" => (Severity::Fatal, "example_failed".to_string()),
            // an example the core does not run has not passed, and
            // nothing unchecked is installed (ADR-0155 decision 1, ADR-0156
            // decision 3)
            "notrun" => (Severity::Fatal, "example_not_run".to_string()),
            // a version's source is the whole version, so an import from a
            // module it does not carry resolves to nothing (ADR-0161)
            "imports" => (Severity::Fatal, "check:imports".to_string()),
            other => (severity, format!("check:{other}")),
        };
        let message = if f.code == "imports" {
            format!(
                "{}:{}: {}; a version carries every module it imports from, so it is refused",
                f.file, f.line, f.message
            )
        } else {
            format!("{}:{}: {}", f.file, f.line, f.message)
        };
        if seen.insert((code.clone(), message.clone())) {
            found.0.push(Finding {
                severity,
                code,
                message,
                affected: Vec::new(),
            });
        }
    }
    Ok(Checked {
        found,
        report,
        at: old.version,
    })
}

/// A dry run of a draft whose checks were run apart: its impact over the
/// objects (ADR-0195 decision 1).
pub fn dry_run_checked(
    world: &World<'_>,
    draft: &Draft<'_>,
    checked: Checked,
) -> Result<PublishReport, NotRun> {
    simulate_checked(world, draft, checked, false).map(|s| s.report)
}

/// Steps 2 and 3 after the checks: the checks made again where they were run
/// against another installed version than the world's.
fn simulate_checked(
    world: &World<'_>,
    draft: &Draft<'_>,
    checked: Checked,
    installing: bool,
) -> Result<Simulated, NotRun> {
    let checked = if checked.at == world.lib.version {
        checked
    } else {
        checks_until(world.lib, world.now, draft, world.deadline)?
    };
    let Checked { found, report, .. } = checked;
    let report = PublishReport {
        now: world.now,
        ..report
    };
    // the dry run goes on past what the checks refuse, reporting everything
    // (publish-and-import.md §1 step 4), except where the rules they refuse
    // cannot be run over the objects, which it says
    let checked = found.0.clone();
    let refused = checked.iter().any(|f| f.severity == Severity::Fatal);
    match impact(world, draft, found, report.clone(), installing) {
        // a read of the store that failed is not a rule that cannot run
        Err(NotRun::Unsupported(e)) if refused => {
            let mut found = Found(checked, BTreeMap::new());
            found.add(
                Severity::Notice,
                "not_computed".into(),
                format!("the impact past the checks' fatal findings, whose rules cannot be run over the objects: {e}"),
                None,
            );
            let mut report = report;
            report.findings = found.0;
            Ok(Simulated {
                report,
                install: None,
            })
        }
        other => other,
    }
}

/// The world a version is simulated in, over the read it simulates on: its
/// deadline bounding the simulation, so a new rule's cost over the objects
/// stops there (PUBLISH-SCALE), and its stop, so an urgent cut of the log
/// stops the simulation as it stops the read (ADR-0195 decision 1).
/// Gives a simulation each object's version as the store held it, once,
/// where a backfill's or a clear's expression reads `declaration_version`,
/// which reads the object's own before the publish (`flow-format.md` §4.16,
/// D716): the simulation has no log to read it from.
fn held_versions(
    sim: &mut World<'_>,
    e: &crate::expr::Expr,
    new: &Library,
    world: &World<'_>,
) -> Result<(), NotRun> {
    if !sim.versions.is_empty() || !reads_declaration_version(e) {
        return Ok(());
    }
    let mut held = BTreeMap::new();
    for t in new.types.keys() {
        for o in sim.of_type(t)? {
            if !held.contains_key(&o.id) {
                held.insert(o.id.clone(), world.version_of(&o.id)?);
            }
        }
    }
    sim.versions = held;
    Ok(())
}

/// Whether an expression reads `declaration_version`, of its object or one
/// it reaches.
fn reads_declaration_version(e: &crate::expr::Expr) -> bool {
    use crate::expr::Expr;
    matches!(e, Expr::Name(n) | Expr::Path(_, n) if n == "declaration_version")
        || crate::check::children(e)
            .into_iter()
            .any(reads_declaration_version)
}

fn simulating<'l>(new: &'l Library, world: &World<'_>) -> World<'l> {
    let mut sim = World::new(new, world.now);
    sim.deadline = world.deadline;
    sim.stop = world.stop.clone();
    sim
}

/// The type at the top of a type's family in a version, which its legacy
/// keys and its history are kept by (ADR-0272).
fn history_root(lib: &Library, tn: &str) -> String {
    crate::model::bases(tn, &lib.types)
        .last()
        .cloned()
        .unwrap_or_else(|| tn.to_string())
}

/// The roots whose history a version holds open: each family's with a type
/// declaring a history, retired ones aside (ADR-0272 decision 5).
fn history_roots(lib: &Library) -> BTreeSet<String> {
    lib.types
        .iter()
        .filter(|(_, t)| t.history.is_some() && !t.retired)
        .map(|(tn, _)| history_root(lib, tn))
        .collect()
}

/// A type a version dropped, as the store keeps it: its objects and history
/// readable, no transition but its erasure, so the personal data its objects
/// hold can still be erased (`storage-schema.md` §10, the audit's personal
/// data S14).
pub(crate) fn retired(t: &crate::model::Type) -> crate::model::Type {
    let mut r = t.clone();
    r.transitions
        .retain(|(_, x)| x.kind == crate::model::Kind::Erasure);
    r.retired = true;
    r
}

/// Whether a test left the dry run's empty copy out, so it times the impact
/// over the objects alone, which grows with them, the copy growing with the
/// tables a version changes (ADR-0248).
#[cfg(test)]
fn copy_left_out() -> bool {
    COPY_LEFT_OUT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn copy_left_out() -> bool {
    false
}

#[cfg(test)]
thread_local! {
    static COPY_LEFT_OUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether an attribute's change of type is a reference following a moved
/// type: the version before referenced a type the version moves, and this
/// one references another, a set or one alike, so its values are carried,
/// never set aside, and each referent's new type is checked (ADR-0229
/// decision 5).
pub(crate) fn follows_move(
    m: &crate::model::Migration,
    was: &crate::model::Attribute,
    now: &crate::model::Attribute,
) -> bool {
    was.many == now.many
        && matches!(
            (&was.declared, &now.declared),
            (Declared::Reference(from), Declared::Reference(_)) if m.moved(from).is_some()
        )
}

/// Whether an attribute's change of type is an enumeration the version
/// renames, which keeps its values, each member by its name (ADR-0247
/// decision 1).
pub(crate) fn follows_rename(
    m: &crate::model::Migration,
    was: &crate::model::Attribute,
    now: &crate::model::Attribute,
) -> bool {
    was.many == now.many
        && matches!(
            (&was.declared, &now.declared),
            (Declared::Scalar(from), Declared::Scalar(to)) if from != to && m.enumeration_now(from) == to
        )
}

/// Whether the publish carries an attribute's values across its change of
/// type: a reference following a moved type, or an enumeration renamed.
pub(crate) fn carries(
    m: &crate::model::Migration,
    was: &crate::model::Attribute,
    now: &crate::model::Attribute,
) -> bool {
    follows_move(m, was, now) || follows_rename(m, was, now)
}

/// A value under the names the version gives: a member of an enumeration it
/// renames, alone or in a set, under the enumeration's new name, its member
/// kept; any other value as it is (ADR-0247 decision 1).
pub(crate) fn renamed_member(m: &crate::model::Migration, v: Value) -> Value {
    if m.renamed_enumerations.is_empty() {
        return v;
    }
    match v {
        Value::Member {
            enumeration,
            member,
        } => Value::Member {
            enumeration: m.enumeration_now(&enumeration).to_string(),
            member,
        },
        Value::Set(items) => Value::Set(items.into_iter().map(|i| renamed_member(m, i)).collect()),
        other => other,
    }
}

/// The members a move's expression for one attribute reads, as the checker
/// reads them, that the old type `ot` lacks: over a store whose installed
/// version lacks one, the entry gives the attribute nothing, and the move
/// carries it by its name (ADR-0256 decision 1).
fn lacked<'r>(ot: &crate::model::Type, reads: Option<&'r BTreeSet<String>>) -> Vec<&'r str> {
    reads
        .into_iter()
        .flatten()
        .filter(|r| {
            ot.attribute(r).is_none()
                && !ot.derived.iter().any(|(n, _)| n == *r)
                && !crate::check::BACKFILL_READS.contains(&r.as_str())
        })
        .map(String::as_str)
        .collect()
}

/// Each rename, removed state, removed member, move's mapped state and
/// move's attribute naming what the installed version lacks, a notice: the
/// entry has nothing to act on, and changes nothing, so one source serves a
/// store without it, a new one or one the mapping already reached (ADR-0230
/// decision 2, ADR-0252, ADR-0256). The checker leaves these to the publish
/// (`check::checked_as` with `installed` set); a type the installed
/// version does not hold is `moves`'s.
fn not_applicable(old: &Library, m: &crate::model::Migration, found: &mut Found) {
    let v = old.version;
    let held = |tn: &str| old.type_(tn).filter(|t| !t.retired);
    let mut notice = |code: String, message: String| {
        found.add(Severity::Notice, code, message, None);
    };
    for (tn, from, _) in &m.renamed_attributes {
        if held(tn).is_none_or(|t| t.attribute(from).is_none()) {
            notice(
                format!("migration_not_applicable:renamed_attributes:{tn}.{from}"),
                format!(
                    "the migration renames {tn}.{from}, which the installed version, {v}, does not have: the entry renames nothing"
                ),
            );
        }
    }
    // an enumeration rename over a store whose installed version lacks the
    // old one, a new store or one the rename reached, renames nothing
    // (ADR-0247 decision 1)
    for (from, _) in &m.renamed_enumerations {
        if !old.enumerations.contains_key(from) {
            notice(
                format!("migration_not_applicable:renamed_enumerations:{from}"),
                format!(
                    "the migration renames the enumeration {from}, which the installed version, {v}, does not have: the entry renames nothing"
                ),
            );
        }
    }
    for (tn, st, _) in &m.removed_states {
        if held(tn).is_none_or(|t| t.state(st).is_none()) {
            notice(
                format!("migration_not_applicable:removed_states:{tn}.{st}"),
                format!(
                    "the migration maps {tn}.{st}, which the installed version, {v}, does not have: the entry moves nothing"
                ),
            );
        }
    }
    // a move's state map naming a state the installed old type lacks, over a
    // store already past it, carries nothing for it; a type the installed
    // version does not hold is `moves`'s notice (ADR-0252)
    for (tn, entries) in &m.moved_types {
        let Some(t) = held(tn) else { continue };
        let mapped: BTreeSet<&str> = entries
            .iter()
            .flat_map(|e| e.states.iter().map(|(st, _)| st.as_str()))
            .collect();
        for st in mapped.into_iter().filter(|st| t.state(st).is_none()) {
            notice(
                format!("migration_not_applicable:moved_types:{tn}.{st}"),
                format!(
                    "the move of {tn} maps {tn}.{st}, which the installed version, {v}, does not have: the entry carries nothing for it"
                ),
            );
        }
        // a move's attribute reading what the installed old type lacks, over
        // a store already past it, gives nothing, and the attribute is
        // carried by its name (ADR-0256 decision 1)
        for e in entries {
            for (a, _) in &e.attributes {
                let lacks = lacked(t, e.reads.get(a));
                if !lacks.is_empty() {
                    notice(
                        format!("migration_not_applicable:moved_types:{tn}.{}.{a}", e.to),
                        format!(
                            "the move of {tn} to {} gives {a} from {}, which the installed version, {v}, does not have: the entry gives it nothing, and {a} is carried by its name",
                            e.to,
                            lacks.join(", ")
                        ),
                    );
                }
            }
        }
    }
    for (en, x, _) in &m.removed_members {
        // a member of an enumeration the version renames is mapped under the
        // new name, since renames apply first (ADR-0247 decision 1)
        if old
            .enumerations
            .get(m.enumeration_was(en))
            .is_none_or(|members| !members.contains(x))
        {
            notice(
                format!("migration_not_applicable:removed_members:{en}.{x}"),
                format!(
                    "the migration maps {en}.{x}, which the installed version, {v}, does not have: the entry moves nothing"
                ),
            );
        }
    }
}

/// A move leaving an old attribute behind, carried into no attribute of its
/// target and given from none, where the target has an attribute of its
/// type that takes nothing: noticed as the same drop in place is, which may
/// be a rename (ADR-0256 decision 4). Read over the installed old type, so
/// an entry giving from what it lacks gives nothing here either.
fn moved_attribute_notices(old: &Library, new: &Library, found: &mut Found) {
    let m = &new.migration;
    for (tn, entries) in &m.moved_types {
        let Some(ot) = old.type_(tn).filter(|t| !t.retired) else {
            continue;
        };
        for e in entries {
            let Some(nt) = new.type_(&e.to).filter(|t| !t.retired) else {
                continue;
            };
            let gives = |a: &str| {
                e.attributes.iter().any(|(n, _)| n == a) && lacked(ot, e.reads.get(a)).is_empty()
            };
            let read: BTreeSet<&str> = e
                .attributes
                .iter()
                .filter(|(a, _)| gives(a))
                .flat_map(|(a, _)| e.reads.get(a).into_iter().flatten().map(String::as_str))
                .collect();
            let carried = |a: &str, spec: &crate::model::Attribute| {
                ot.attribute(a).is_some_and(|was| {
                    (was.declared == spec.declared && was.many == spec.many)
                        || carries(m, was, spec)
                })
            };
            for (d, was) in ot.attributes.iter().filter(|(_, w)| !w.derived_end()) {
                if read.contains(d.as_str()) || nt.attribute(d).is_some_and(|spec| carried(d, spec))
                {
                    continue;
                }
                let alike: Vec<String> = nt
                    .attributes
                    .iter()
                    .filter(|(a, spec)| {
                        !spec.derived_end()
                            && !gives(a)
                            && !carried(a, spec)
                            && spec.declared == was.declared
                            && spec.many == was.many
                    })
                    .map(|(a, _)| format!("{}.{a}", e.to))
                    .collect();
                if !alike.is_empty() {
                    found.add(
                        Severity::Notice,
                        format!("possible_rename:{tn}.{d}"),
                        format!(
                            "the move of {tn} to {} leaves {tn}.{d} behind where {}, of its type, takes nothing, which may be a rename",
                            e.to,
                            alike.join(", ")
                        ),
                        None,
                    );
                }
            }
        }
    }
}

/// Each object of a type the version moves, as its entry leaves it: an
/// object of the entry's type, its id kept, its attributes given or carried,
/// its state mapped, with the type it left (ADR-0229 decisions 2 and 3).
/// Read under the new version, where the old type stands retired, so an
/// entry's expressions read the old object and the version's enumerations.
fn moves(
    world: &World<'_>,
    new: &Library,
    m: &crate::model::Migration,
    all: &[&Object],
    found: &mut Found,
) -> Result<BTreeMap<String, (String, Rc<Object>)>, NotRun> {
    let mut out = BTreeMap::new();
    // a type no module of the installed version declares, which the checker
    // run on one module cannot see, has nothing to move: the entry moves
    // nothing, a notice, so one source serves a store without the type, a
    // new one or one the move already reached (ADR-0230 decision 2)
    let mut idle = BTreeSet::new();
    let named = m
        .moved_types
        .iter()
        .map(|(tn, _)| ("moved_types", tn))
        .chain(m.retired_types.iter().map(|(tn, _)| ("retired_types", tn)));
    for (key, tn) in named {
        // a type an earlier version retired is no module's of the installed
        // version either, though the library keeps it for its objects, which
        // stay retired
        let held = world.lib.type_(tn);
        if held.is_none_or(|t| t.retired) {
            let why = if held.is_some() {
                "holds retired, so its objects stay retired"
            } else {
                "does not declare"
            };
            found.add(
                Severity::Notice,
                format!("migration_not_applicable:{key}:{tn}"),
                format!(
                    "the migration names {tn}, which the installed version, {}, {why}: the entry moves nothing",
                    world.lib.version
                ),
                None,
            );
            idle.insert(tn.clone());
        } else if new.type_(tn).is_some_and(|t| !t.retired) {
            found.add(
                Severity::Fatal,
                format!("moved_type:{tn}"),
                format!("the migration names {tn}, which the version still declares"),
                None,
            );
        }
    }
    if m.moved_types.is_empty() {
        return Ok(out);
    }
    let mut pre = simulating(new, world);
    for o in all {
        if let Some(x) = world.shared(&o.id) {
            pre.insert_shared(x)?;
        }
    }
    for (tn, entries) in &m.moved_types {
        // the checker refuses a type the version keeps, and one the
        // installed version lacks or holds retired moves nothing
        let Some(ot) = new.type_(tn).filter(|t| t.retired && !idle.contains(tn)) else {
            continue;
        };
        // no migration reaches an observation (ADR-0101), and an observation
        // kind is no type a module declares, so the checker cannot refuse it
        if ot.observation_on.is_some() {
            found.add(
                Severity::Fatal,
                format!("moved_type:{tn}"),
                format!(
                    "the migration moves {tn}, an observation kind, which no migration reaches"
                ),
                None,
            );
            continue;
        }
        for o in pre.of_type(tn)?.into_iter().filter(|o| o.type_ == *tn) {
            let ev = Evaluator::new(&pre, Some(ot), Some(&o.id));
            let mut takes = Vec::new();
            for e in entries {
                let covers = match &e.where_ {
                    None => true,
                    Some(w) => truth(&ev.eval(w)?)?.unwrap_or(false),
                };
                if covers {
                    takes.push(e);
                }
            }
            let e = match takes.as_slice() {
                [e] => *e,
                [] => {
                    found.add(
                        Severity::Fatal,
                        format!("moved_type:{tn}"),
                        format!("objects of {tn} that no entry of its moved_types takes"),
                        Some(&o.id),
                    );
                    continue;
                }
                _ => {
                    found.add(
                        Severity::Fatal,
                        format!("moved_type_twice:{tn}"),
                        format!(
                            "objects of {tn} that more than one entry of its moved_types takes"
                        ),
                        Some(&o.id),
                    );
                    continue;
                }
            };
            // the checker refuses it first; never an object left behind
            // unsaid
            let Some(nt) = new.type_(&e.to).filter(|t| !t.retired) else {
                found.add(
                    Severity::Fatal,
                    format!("moved_type:{tn}"),
                    format!("objects of {tn} whose entry moves them to {}, which the version does not declare", e.to),
                    Some(&o.id),
                );
                continue;
            };
            let state = e
                .states
                .iter()
                .find(|(s, _)| *s == o.state)
                .map(|(_, to)| to.clone())
                .or_else(|| nt.state(&o.state).map(|_| o.state.clone()));
            let Some(state) = state else {
                found.add(
                    Severity::Fatal,
                    format!("moved_state:{tn}.{}", o.state),
                    format!(
                        "objects of {tn} are in {}, which their entry maps nowhere and {} does not have",
                        o.state, e.to
                    ),
                    Some(&o.id),
                );
                continue;
            };
            // each attribute of the target given, else carried from the old
            // attribute of its name and type, else absent; an erased
            // object's personal ones left absent, as a backfill skips them
            let erased = pre.parts(o)?.erased;
            let mut attrs = BTreeMap::new();
            for (a, spec) in &nt.attributes {
                if spec.derived_end() || (erased && spec.personal) {
                    continue;
                }
                // an expression reading what the installed old type lacks
                // gives nothing, `not_applicable`'s notice (ADR-0256)
                let given = e
                    .attributes
                    .iter()
                    .find(|(n, _)| n == a)
                    .filter(|_| lacked(ot, e.reads.get(a)).is_empty());
                let v = match given {
                    Some((_, x)) => match fitted(spec, renamed_member(m, ev.eval(x)?)) {
                        Ok(v) => v,
                        Err(why) => {
                            found.add(
                                Severity::Fatal,
                                format!("mapping:moved_types:{tn}.{}.{a}", e.to),
                                format!(
                                    "the move of {tn} to {} gives {a} what it cannot hold: {why}",
                                    e.to
                                ),
                                Some(&o.id),
                            );
                            continue;
                        }
                    },
                    None if ot.attribute(a).is_some_and(|oa| {
                        (oa.declared == spec.declared && oa.many == spec.many)
                            || carries(m, oa, spec)
                    }) =>
                    {
                        o.attr(a)
                    }
                    None => Value::Absent,
                };
                if !v.is_absent() {
                    attrs.insert(a.clone(), v);
                }
            }
            let mut x = o.clone();
            x.type_ = e.to.clone();
            x.state = state;
            x.attrs = attrs;
            // its state's interval read as the target's, so a state that
            // keeps its name keeps its interval (ADR-0229 decision 4)
            if let Some(spans) = x.parts_mut()?.spans.get_mut("state") {
                for sp in spans {
                    if let Value::State { type_, .. } = &mut sp.value {
                        type_.clone_from(&e.to);
                    }
                }
            }
            found.add(
                Severity::Notice,
                format!("mapping:moved_types:{tn}.{}", e.to),
                format!("objects of {tn} move to {}", e.to),
                Some(&o.id),
            );
            out.insert(o.id.clone(), (tn.clone(), Rc::new(x)));
        }
    }
    Ok(out)
}

/// A type the version removes and does not move: refused while it holds an
/// object not in a final state, unless the version retires it on purpose,
/// and its objects named when it is retired (ADR-0229 decision 1). An
/// observation kind is born final and needs no decision, and a type an
/// earlier version retired is removed already.
fn removed_types(
    world: &World<'_>,
    new: &Library,
    m: &crate::model::Migration,
    found: &mut Found,
) -> Result<(), NotRun> {
    for (tn, ot) in &world.lib.types {
        if builtin(tn)
            || ot.retired
            || ot.observation_on.is_some()
            || !new.type_(tn).is_some_and(|t| t.retired)
            || m.moved(tn).is_some()
        {
            continue;
        }
        let on_purpose = m.retired_types.iter().any(|(t, _)| t == tn);
        let objects: Vec<&Object> = world
            .of_type(tn)?
            .into_iter()
            .filter(|o| o.type_ == *tn)
            .collect();
        let live: Vec<&&Object> = objects
            .iter()
            .filter(|o| ot.state(&o.state).is_some_and(|s| !s.is_final))
            .collect();
        if !on_purpose && !live.is_empty() {
            for o in live {
                found.add(
                    Severity::Fatal,
                    format!("removed_type:{tn}"),
                    format!(
                        "objects of {tn}, which the version removes, are not in a final state: move them with moved_types, or retire them with retired_types"
                    ),
                    Some(&o.id),
                );
            }
            continue;
        }
        for o in objects {
            found.add(
                Severity::Notice,
                format!("retired:{tn}"),
                format!("objects of {tn}, which the version removes and retires: they stay readable and take no transition but their erasure"),
                Some(&o.id),
            );
        }
    }
    Ok(())
}

/// Steps 2 and 3 over the objects, after the checks: the source loaded,
/// compared with the installed version, and every object it touches read
/// into the report.
fn impact(
    world: &World<'_>,
    draft: &Draft<'_>,
    mut found: Found,
    mut report: PublishReport,
    installing: bool,
) -> Result<Simulated, NotRun> {
    let old = world.lib;
    // the version alone, never a file its examples read (ADR-0232 decision 1)
    let mut new = match Library::load(&crate::source::parted(draft.source).0) {
        Ok(lib) => lib,
        Err(e) => {
            found.add(
                Severity::Fatal,
                "load".into(),
                format!("{}:{}: {}", e.file, e.line, e.message),
                None,
            );
            report.findings = found.0;
            return Ok(Simulated {
                report,
                install: None,
            });
        }
    };
    new.version = old.version + 1;
    // a type the version drops is retired: its objects and history stay
    // readable, and nothing creates or changes one (storage-schema.md §10)
    for (tn, t) in &old.types {
        if !new.types.contains_key(tn) {
            new.hold_retired(tn.clone(), retired(t));
        }
    }
    // a type's history before a freeze opens no later than the publish that
    // opens it, and never on a root an earlier version closed: one that
    // version's successor no longer held open (ADR-0272 decision 5)
    let mut versions: Vec<&Library> = world.earlier.values().collect();
    versions.push(old);
    let closed: BTreeSet<String> = versions
        .windows(2)
        .flat_map(|pair| {
            let after = history_roots(pair[1]);
            history_roots(pair[0])
                .into_iter()
                .filter(move |r| !after.contains(r))
        })
        .collect();
    for (tn, nt) in &new.types {
        let Some(before) = nt.history.filter(|_| !nt.retired) else {
            continue;
        };
        if old
            .types
            .get(tn)
            .is_some_and(|ot| ot.history.is_some() && !ot.retired)
        {
            continue;
        }
        if before > world.now {
            found.add(
                Severity::Fatal,
                format!("history_after_publish:{tn}"),
                format!(
                    "{tn} opens its history before {}, which is after this publish: a history opens on a freeze already past (ADR-0272)",
                    crate::value::timestamp_text(before)
                ),
                None,
            );
        }
        let root = history_root(&new, tn);
        if closed.contains(&root) {
            found.add(
                Severity::Fatal,
                format!("history_closed:{tn}"),
                format!(
                    "{tn} opens its history on {root}, which an earlier version closed: a type's history is opened once and closed for good (ADR-0272)"
                ),
                None,
            );
        }
    }
    // a type the version adds names its objects `<type>-<n>`, which an
    // actor's identity of that shape, in any case, would then name too, and
    // a request naming it would find the object: refused, naming the actors
    // that hold such an identity by their objects, never the identity
    // (D669, ADR-0205 decision 4)
    for (tn, nt) in &new.types {
        if old.types.contains_key(tn) || nt.abstract_ {
            continue;
        }
        let prefix = format!("{}-", tn.to_ascii_lowercase());
        for (an, at) in &old.types {
            let Some((attr, _)) = at.actor_identity() else {
                continue;
            };
            for o in world.of_type(an)? {
                let shadowed = match o.attr(attr) {
                    Value::Text(held) => held
                        .to_ascii_lowercase()
                        .strip_prefix(&prefix)
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
                    _ => false,
                };
                if o.type_ == *an && shadowed {
                    found.add(
                        Severity::Fatal,
                        format!("identity_shadowed:{tn}"),
                        format!(
                            "{tn} names its objects as these actors' identities are written; give them others first"
                        ),
                        Some(&o.id),
                    );
                }
            }
        }
    }
    let m = new.migration.clone();
    not_applicable(old, &m, &mut found);
    moved_attribute_notices(old, &new, &mut found);
    // the objects as the mappings leave them, read under the new version:
    // each the store's own, shared with the world it was read in, until a
    // mapping writes it, which copies it then, never a copy of the store
    // beside the store as read (MEMORY, ADR-0222)
    let mut mapped: BTreeMap<String, Rc<Object>> = BTreeMap::new();
    // each set and counter a backfill fills that its object held none of
    let mut unwritten: BTreeSet<(String, String)> = BTreeSet::new();
    // every object whole, the version carrying each record over
    let all = world.in_order()?;
    world.with_parts(&all)?;
    // moves first, each moved object an object of its target for every
    // mapping after (ADR-0229)
    let moving = moves(world, &new, &m, &all, &mut found)?;
    removed_types(world, &new, &m, &mut found)?;
    for o in all {
        let Some(mut x) = world.shared(&o.id) else {
            return Err(NotRun::Unsupported(format!(
                "{}, which the world read and does not hold",
                o.id
            )));
        };
        if builtin(&o.type_) {
            // no change touches a built-in type, whose objects, the actors
            // among them, stand as they are
            mapped.insert(o.id.clone(), x);
            continue;
        }
        let from = moving.get(&o.id).map(|(from, mv)| {
            x = mv.clone();
            from
        });
        let Some(nt) = new.type_(&x.type_).filter(|t| !t.retired) else {
            // a retired type's objects are read for nothing
            mapped.insert(o.id.clone(), x);
            continue;
        };
        // an enumeration the version renames: each value of it, and each
        // interval's, under the new name, its member kept, which writes
        // nothing, a stored member being its name (ADR-0247 decision 1)
        if !m.renamed_enumerations.is_empty() {
            let renamed: Vec<(String, Value)> = x
                .attrs
                .iter()
                .filter_map(|(a, v)| {
                    let r = renamed_member(&m, v.clone());
                    (r != *v).then(|| (a.clone(), r))
                })
                .collect();
            if !renamed.is_empty() {
                let w = Rc::make_mut(&mut x);
                for (a, v) in renamed {
                    w.attrs.insert(a, v);
                }
            }
            if x.held_parts()?
                .spans
                .values()
                .flatten()
                .any(|sp| renamed_member(&m, sp.value.clone()) != sp.value)
            {
                for spans in Rc::make_mut(&mut x).parts_mut()?.spans.values_mut() {
                    for sp in spans {
                        sp.value =
                            renamed_member(&m, std::mem::replace(&mut sp.value, Value::Absent));
                    }
                }
            }
        }
        // an attribute of a name an earlier version dropped starts absent,
        // what its objects held kept for history (storage-schema.md §10)
        if let Some(ot) = old.type_(&o.type_).filter(|_| from.is_none()) {
            for a in added_again(world.earlier, ot, nt) {
                let parts = x.held_parts()?;
                if parts.spans.contains_key(a) || parts.writes.contains_key(a) {
                    let parts = Rc::make_mut(&mut x).parts_mut()?;
                    parts.spans.remove(a);
                    parts.writes.remove(a);
                }
            }
        }
        // renames first, which write nothing of their own; a moved object
        // holds its target's names already
        for (tn, from, to) in &m.renamed_attributes {
            if moving.contains_key(&o.id) {
                continue;
            }
            if new.is_a(&o.type_, tn) {
                if x.attrs.contains_key(from) {
                    let w = Rc::make_mut(&mut x);
                    if let Some(v) = w.attrs.remove(from) {
                        w.attrs.insert(to.clone(), v);
                    }
                }
                // a rename carries the attribute's history, its intervals
                // included (publish-and-import.md §3)
                if x.held_parts()?.spans.contains_key(from.as_str()) {
                    let parts = Rc::make_mut(&mut x).parts_mut()?;
                    if let Some(spans) = parts.spans.remove(from.as_str()) {
                        parts.spans.insert(to.as_str().into(), spans);
                    }
                }
                // and its write index, as the approval carries it: for any
                // attribute the installed type declares, a column, a stored
                // set or a derived end, so an invariant or a guard reading
                // `changed_since` of the new name is judged on who last wrote
                // it (`storage-schema.md` §10, ADR-0146)
                if old
                    .type_(&o.type_)
                    .is_some_and(|ot| ot.attribute(from).is_some())
                    && x.held_parts()?.writes.contains_key(from.as_str())
                {
                    let parts = Rc::make_mut(&mut x).parts_mut()?;
                    if let Some(at) = parts.writes.remove(from.as_str()) {
                        parts.writes.insert(to.as_str().into(), at);
                    }
                }
            }
        }
        // an attribute whose type changed starts absent, its values set aside
        // with their history (storage-schema.md §10); a moved object's were
        // given or carried for its target
        if let Some(ot) = old.type_(&o.type_).filter(|_| from.is_none()) {
            for (a, spec) in &ot.attributes {
                if nt.attribute(a).is_some_and(|na| {
                    (na.declared != spec.declared || na.many != spec.many) && !carries(&m, spec, na)
                }) && (x.attrs.contains_key(a) || x.held_parts()?.spans.contains_key(a.as_str()))
                {
                    let w = Rc::make_mut(&mut x);
                    w.attrs.remove(a);
                    w.parts_mut()?.spans.remove(a.as_str());
                }
            }
        }
        // a set the object holds none of is empty, and a counter zero, as
        // its row will be, neither ever absent (flow-format.md §4.3)
        for (a, spec) in &nt.attributes {
            if x.attrs.contains_key(a) {
                continue;
            }
            if let Some(v) = crate::world::never_absent(spec) {
                Rc::make_mut(&mut x).attrs.insert(a.clone(), v);
                if m.backfill.iter().any(|(_, attr, _)| attr == a) {
                    unwritten.insert((x.id.clone(), a.clone()));
                }
            }
        }
        // an observation is born final, and no migration reaches one: a
        // removed member it holds is fatal below (storage-schema.md §10)
        if nt.observation_on.is_some() {
            mapped.insert(x.id.clone(), x);
            continue;
        }
        // then removed enumeration members, a set keeping the target once
        for (en, from, to) in &m.removed_members {
            let mut changed = false;
            for (a, spec) in &nt.attributes {
                if !matches!(&spec.declared, Declared::Scalar(s) if s == en) {
                    continue;
                }
                let is = |v: &Value| matches!(v, Value::Member { enumeration, member } if enumeration == en && member == from);
                let target = Value::Member {
                    enumeration: en.clone(),
                    member: to.clone(),
                };
                match x.attrs.get(a).cloned() {
                    Some(Value::Set(items)) if items.iter().any(is) => {
                        let mut out: Vec<Value> = Vec::new();
                        for i in items {
                            let i = if is(&i) { target.clone() } else { i };
                            if !out.contains(&i) {
                                out.push(i);
                            }
                        }
                        Rc::make_mut(&mut x)
                            .attrs
                            .insert(a.clone(), Value::Set(out));
                        changed = true;
                    }
                    Some(v) if is(&v) => {
                        Rc::make_mut(&mut x).attrs.insert(a.clone(), target.clone());
                        changed = true;
                    }
                    _ => {}
                }
            }
            if changed {
                found.add(
                    Severity::Notice,
                    format!("mapping:removed_members:{en}.{from}"),
                    format!("objects holding {en}.{from} take {en}.{to}"),
                    Some(&o.id),
                );
            }
        }
        // then removed states
        // a moved object's state was mapped by its entry
        let old_type = old.type_(&o.type_).filter(|_| from.is_none());
        if old_type.is_some_and(|ot| ot.state(&o.state).is_some()) && nt.state(&o.state).is_none() {
            match m
                .removed_states
                .iter()
                .find(|(tn, s, _)| new.is_a(&o.type_, tn) && *s == o.state)
            {
                Some((_, _, to)) => {
                    found.add(
                        Severity::Notice,
                        format!("mapping:removed_states:{}.{}", o.type_, o.state),
                        format!("objects in {}.{} move to {to}", o.type_, o.state),
                        Some(&o.id),
                    );
                    Rc::make_mut(&mut x).state = to.clone();
                }
                None => found.add(
                    Severity::Fatal,
                    format!("removed_state:{}.{}", o.type_, o.state),
                    format!(
                        "objects are in {}.{}, which the version removes and no mapping moves",
                        o.type_, o.state
                    ),
                    Some(&o.id),
                ),
            }
        }
        mapped.insert(x.id.clone(), x);
    }
    let mut sim = simulating(&new, world);
    for o in mapped.into_values() {
        sim.insert_shared(o)?;
    }
    // then backfills, in the order written, each reading the object as the
    // mappings before it left it, an erased object's personal values
    // skipped; one the installed version's migration holds, unchanged, ran
    // at that version's publish, and runs once on a store (ADR-0230
    // decision 4)
    for (tn, attr, e) in &m.backfill {
        if old
            .migration
            .backfill
            .iter()
            .any(|b| (&b.0, &b.1, &b.2) == (tn, attr, e))
        {
            found.add(
                Severity::Notice,
                format!("migration_applied:backfill:{tn}.{attr}"),
                format!(
                    "the installed version, {}, ran this backfill of {tn}.{attr} unchanged, and a backfill runs once on a store: it writes nothing",
                    old.version
                ),
                None,
            );
            continue;
        }
        held_versions(&mut sim, e, &new, world)?;
        let ids: Vec<String> = sim.of_type(tn)?.iter().map(|o| o.id.clone()).collect();
        for id in ids {
            let Some(o) = sim.get(&id)? else { continue };
            let Some(t) = new.type_(&o.type_).filter(|t| t.observation_on.is_none()) else {
                continue;
            };
            if sim.parts(o)?.erased && t.attribute(attr).is_some_and(|a| a.personal) {
                continue;
            }
            let v = renamed_member(
                &new.migration,
                Evaluator::new(&sim, Some(t), Some(&id)).eval(e)?,
            );
            // a backfill writes what its attribute holds, an integer to a
            // decimal at its scale; a value it cannot hold refuses the
            // publish (the audit's values W1 and W3, ADR-0205 decision 1)
            let v = match t.attribute(attr).map(|a| fitted(a, v.clone())) {
                // an identity well formed, as one an input sends is (the
                // audit's write path I-03)
                Some(Ok(Value::Text(text)))
                    if t
                        .attribute(attr)
                        .is_some_and(|a| matches!(&a.declared, crate::model::Declared::Scalar(d) if d == "identity"))
                        && crate::wire::identity_fault(&text, &new).is_some() =>
                {
                    let why = crate::wire::identity_fault(&text, &new).unwrap_or_default();
                    found.add(
                        Severity::Fatal,
                        format!("mapping:backfill:{tn}.{attr}"),
                        format!("the backfill of {tn}.{attr} writes what it cannot hold: {why}"),
                        Some(&id),
                    );
                    continue;
                }
                Some(Ok(fitted)) => fitted,
                Some(Err(why)) => {
                    found.add(
                        Severity::Fatal,
                        format!("mapping:backfill:{tn}.{attr}"),
                        format!("the backfill of {tn}.{attr} writes what it cannot hold: {why}"),
                        Some(&id),
                    );
                    continue;
                }
                None => v,
            };
            let v = match t.attribute(attr).and_then(crate::world::never_absent) {
                Some(empty) if v.is_absent() => empty,
                _ => v,
            };
            if o.attr(attr) != v {
                found.add(
                    Severity::Notice,
                    format!("mapping:backfill:{tn}.{attr}"),
                    format!("the backfill of {tn}.{attr} writes these objects"),
                    Some(&id),
                );
                // one replacing a value the object holds, as the mappings
                // before it left it, a set empty or not, is a rewrite, named
                // apart from a fill (ADR-0231)
                let filled = unwritten.remove(&(id.clone(), attr.clone()));
                if !filled && !o.attr(attr).is_absent() {
                    found.add(
                        Severity::Notice,
                        format!("backfill_rewrites:{tn}.{attr}"),
                        format!("the backfill of {tn}.{attr} replaces a value these objects hold"),
                        Some(&id),
                    );
                }
                if let Some(o) = sim.get_mut(&id)? {
                    if v.is_absent() {
                        o.attrs.remove(attr);
                    } else {
                        o.attrs.insert(attr.clone(), v);
                    }
                }
            }
        }
    }
    // then clears, in the order written, each condition reading the object
    // as the backfills left it, clearing a value it holds where the
    // condition is true; one the installed version's migration holds,
    // unchanged, runs once on a store, as a backfill does (ADR-0268)
    for (tn, attr, e) in &m.clear {
        if old
            .migration
            .clear
            .iter()
            .any(|c| (&c.0, &c.1, &c.2) == (tn, attr, e))
        {
            found.add(
                Severity::Notice,
                format!("migration_applied:clear:{tn}.{attr}"),
                format!(
                    "the installed version, {}, ran this clear of {tn}.{attr} unchanged, and a clear runs once on a store: it clears nothing",
                    old.version
                ),
                None,
            );
            continue;
        }
        held_versions(&mut sim, e, &new, world)?;
        let ids: Vec<String> = sim.of_type(tn)?.iter().map(|o| o.id.clone()).collect();
        for id in ids {
            let Some(o) = sim.get(&id)? else { continue };
            let Some(t) = new.type_(&o.type_).filter(|t| t.observation_on.is_none()) else {
                continue;
            };
            if o.attr(attr).is_absent()
                || Evaluator::new(&sim, Some(t), Some(&id)).eval(e)? != Value::Bool(true)
            {
                continue;
            }
            found.add(
                Severity::Notice,
                format!("mapping:clear:{tn}.{attr}"),
                format!("the clear of {tn}.{attr} removes the value these objects hold"),
                Some(&id),
            );
            if let Some(o) = sim.get_mut(&id)? {
                o.attrs.remove(attr);
            }
        }
    }
    // a reference holds an object of the type it references: one a mapping
    // wrote, given, carried or backfilled, its value fitted by its kind
    // alone, and one to an object that moves, where its type references a
    // type the object no longer is, a retired type's, whose declaration
    // stays, among them (ADR-0229 decision 5)
    for o in sim.in_order()? {
        let Some(t) = new.type_(&o.type_).filter(|_| !builtin(&o.type_)) else {
            continue;
        };
        let before = world.get(&o.id)?;
        for (a, spec) in &t.attributes {
            let Declared::Reference(to) = &spec.declared else {
                continue;
            };
            if spec.derived_end() {
                continue;
            }
            let now = o.attr(a);
            let written = before.is_none_or(|b| b.type_ != o.type_ || b.attr(a) != now);
            if !written && moving.is_empty() {
                continue;
            }
            let referents: Vec<String> = match now {
                Value::Object(r) => vec![r],
                Value::Set(items) => items
                    .into_iter()
                    .filter_map(|i| match i {
                        Value::Object(r) => Some(r),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            for r in referents
                .iter()
                .filter(|r| written || moving.contains_key(*r))
            {
                let landed = sim.get(r)?.map(|x| x.type_.clone());
                if landed.is_some_and(|l| !new.is_a(&l, to)) {
                    if moving.contains_key(r) {
                        found.add(
                            Severity::Fatal,
                            format!("moved_reference:{}.{a}", o.type_),
                            format!(
                                "objects of {} reference, by {a}, objects the version moves where {a}, a reference to {to}, cannot hold them",
                                o.type_
                            ),
                            Some(&o.id),
                        );
                    } else {
                        found.add(
                            Severity::Fatal,
                            format!("mapping_reference:{}.{a}", o.type_),
                            format!(
                                "a mapping gives objects of {} by {a}, a reference to {to}, objects it cannot hold",
                                o.type_
                            ),
                            Some(&o.id),
                        );
                    }
                    break;
                }
            }
        }
    }
    // what the mapped objects hold that the version cannot
    // each by the name the version gives the enumeration, a renamed one's
    // members the new one lacks among them (ADR-0247 decision 1)
    let removed_members: Vec<(String, String)> = old
        .enumerations
        .iter()
        .flat_map(|(en, members)| {
            let en = new.migration.enumeration_now(en);
            members
                .iter()
                .filter(|mem| new.enumerations.get(en).is_none_or(|ms| !ms.contains(mem)))
                .map(|mem| (en.to_string(), mem.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    // the change's admits some object's violation needs, by position
    let mut admits_used: BTreeSet<usize> = BTreeSet::new();
    for o in sim.in_order()? {
        if builtin(&o.type_) {
            continue;
        }
        let Some(t) = new.type_(&o.type_).filter(|t| !t.retired) else {
            continue;
        };
        for (a, spec) in &t.attributes {
            let v = o.attr(a);
            let holds = |en: &str, mem: &str| {
                match &v {
                Value::Member { enumeration, member } => enumeration == en && member == mem,
                Value::Set(items) => items
                    .iter()
                    .any(|i| matches!(i, Value::Member { enumeration, member } if enumeration == en && member == mem)),
                _ => false,
            }
            };
            for (en, mem) in &removed_members {
                if holds(en, mem) {
                    found.add(
                        Severity::Fatal,
                        format!("removed_member:{en}.{mem}"),
                        format!("objects hold {en}.{mem}, which the version removes and no mapping replaces"),
                        Some(&o.id),
                    );
                }
            }
            // a required value, new or made required, left absent
            let counter = matches!(&spec.declared, Declared::Scalar(s) if s == "counter");
            if !spec.optional && spec.default.is_none() && !spec.many && !counter && v.is_absent() {
                found.add(
                    Severity::Fatal,
                    format!("required_absent:{}.{a}", o.type_),
                    format!(
                        "{}.{a} is required and these objects have none, nor a backfill to give it",
                        o.type_
                    ),
                    Some(&o.id),
                );
            }
        }
        // a state no transition or assertion of the version reaches, a
        // mirror's excepted, which the import writes
        if !t.mirror && t.state(&o.state).is_some() && !reachable(t, &o.state) {
            found.add(
                Severity::Fatal,
                format!("unreachable_state:{}.{}", o.type_, o.state),
                format!(
                    "objects are in {}.{}, which no transition or assertion of the version reaches",
                    o.type_, o.state
                ),
                Some(&o.id),
            );
        }
        // parts a mapping into a final state would strand
        let moved = world
            .get(&o.id)?
            .is_some_and(|before| before.state != o.state);
        if moved && t.state(&o.state).is_some_and(|s| s.is_final) {
            for (a, spec) in &t.attributes {
                if !spec.composite || spec.survives_always {
                    continue;
                }
                let parts: Vec<String> = match o.attr(a) {
                    Value::Set(items) => items
                        .into_iter()
                        .filter_map(|i| {
                            if let Value::Object(p) = i {
                                Some(p)
                            } else {
                                None
                            }
                        })
                        .collect(),
                    Value::Object(p) => vec![p],
                    _ => opposite_parts(&sim, o, spec)?,
                };
                for p in parts {
                    let live = sim.get(&p)?.is_some_and(|po| {
                        new.type_(&po.type_)
                            .and_then(|pt| pt.state(&po.state))
                            .is_some_and(|s| !s.is_final)
                    });
                    if live {
                        found.add(
                            Severity::Fatal,
                            format!("stranded:{}.{a}", o.type_),
                            format!("a mapping moves these into a final state and would strand their live {a}"),
                            Some(&o.id),
                        );
                    }
                }
            }
        }
        // every invariant, once, after the mappings: a violation no standing
        // admission covers is a decision, which an admit may resolve, and a
        // standing admission whose invariant now holds, or which the version
        // no longer declares, is discharged (D531)
        let failing = failing_invariants(&sim, o)?;
        let admissions = &sim.parts(o)?.admissions;
        // a moved object's admissions admitted its old type's invariants,
        // each discharged by the move, none covering the target's (ADR-0229
        // decision 4)
        let moved_from = moving.get(&o.id).map(|(from, _)| from.as_str());
        // a standing admission covers its invariant while the version leaves
        // the invariant unchanged, compared parsed; a changed one is
        // discharged, and its violation is a decision again (ADR-0299)
        let kept = |n: &str| invariant_unchanged(old.type_(&o.type_), t, n);
        for n in admissions
            .iter()
            .filter(|n| moved_from.is_some() || !failing.contains(n) || !kept(n))
        {
            match moved_from {
                Some(from) => found.add(
                    Severity::Notice,
                    format!("discharged:{from}.{n}"),
                    format!(
                        "these objects hold an admitted violation of {from}.{n}, an invariant of the type they move from, which the move discharges"
                    ),
                    Some(&o.id),
                ),
                None if !kept(n) => found.add(
                    Severity::Notice,
                    format!("discharged:{}.{n}", o.type_),
                    format!(
                        "these objects hold an admitted violation of {}.{n}, which the version changes, so the publish discharges it",
                        o.type_
                    ),
                    Some(&o.id),
                ),
                None => found.add(
                    Severity::Notice,
                    format!("discharged:{}.{n}", o.type_),
                    format!(
                        "these objects hold an admitted violation of {}.{n} that the version cures, which the publish discharges",
                        o.type_
                    ),
                    Some(&o.id),
                ),
            }
        }
        for n in failing {
            if moved_from.is_none() && admissions.contains(&n) && kept(&n) {
                continue;
            }
            // a kind's new invariant applies to recordings after the publish,
            // and nothing can change the observations that violate it
            // (ADR-0146)
            if t.observation_on.is_some() {
                found.add(
                    Severity::Notice,
                    format!("observation_invariant:{}.{n}", o.type_),
                    format!("observations already recorded violate {}.{n}, which applies to later recordings", o.type_),
                    Some(&o.id),
                );
                continue;
            }
            let qualified = format!("{}.{n}", o.type_);
            let mut admitted = false;
            for (i, (inv, _)) in m.admit.iter().enumerate() {
                if inv
                    .rsplit_once('.')
                    .is_some_and(|(tn, name)| name == n && new.is_a(&o.type_, tn))
                {
                    admits_used.insert(i);
                    admitted = true;
                }
            }
            found.add(
                Severity::Decision,
                format!("invariant:{qualified}"),
                if admitted {
                    format!("these objects would violate {qualified}, which the change admits")
                } else {
                    format!("these objects would violate {qualified}: fix them first, backfill, or admit it")
                },
                Some(&o.id),
            );
            if admitted && t.state(&o.state).is_some_and(|s| s.is_final) {
                found.add(
                    Severity::Notice,
                    format!("admit_final:{qualified}"),
                    "an admission on objects in a final state, which no transition can discharge",
                    Some(&o.id),
                );
            }
        }
    }
    // an admit no object's violation needs is reported, but one the
    // installed version's migration holds unchanged, whose objects its own
    // admissions cover (`publish-and-import.md` §2, ADR-0299)
    for (i, admit) in m.admit.iter().enumerate() {
        if !admits_used.contains(&i) && !old.migration.admit.contains(admit) {
            found.add(
                Severity::Notice,
                format!("admit_unused:{}", admit.0),
                format!(
                    "the change admits {}, which the publish leaves violated on no object",
                    admit.0
                ),
                None,
            );
        }
    }
    clauses_and_offers(world, &sim, draft.actor, &mut found)?;
    report.proposals_invalidated = proposals(world, &new, &mut found)?;
    // every other open change, which the publish supersedes
    for c in world.of_type(crate::model::DECLARATION_CHANGE)? {
        if Some(c.id.as_str()) != draft.change_id
            && (c.state == "DRAFTED" || c.state == "SUBMITTED")
        {
            found.add(
                Severity::Notice,
                "superseded".into(),
                "open changes the publish supersedes",
                Some(&c.id),
            );
        }
    }
    attribute_notices(world, &new, &mut found)?;
    // the approval's table changes run on an empty copy of the tables they
    // touch, and on PostgreSQL the locks they take judged against the
    // server's, a dry run's alone, the approval running them for real, and
    // only where nothing else is fatal (ADR-0248)
    if !installing && !copy_left_out() && !found.0.iter().any(|f| f.severity == Severity::Fatal) {
        for (fatal, code, message) in crate::store::tables_on_empty_copy(world, &new)? {
            let severity = if fatal {
                Severity::Fatal
            } else {
                Severity::Notice
            };
            found.add(severity, code, message, None);
        }
    }
    report.findings = found.0;
    report.accepted = !report.fatal()
        && report.findings.iter().all(|f| {
            f.severity != Severity::Decision || {
                let inv = f.code.trim_start_matches("invariant:");
                m.admit.iter().any(|(a, _)| {
                    a == inv
                        || inv
                            .rsplit_once('.')
                            .zip(a.rsplit_once('.'))
                            .is_some_and(|((t, n), (at, an))| n == an && new.is_a(t, at))
                })
            }
        });
    if !installing {
        return Ok(Simulated {
            report,
            install: None,
        });
    }
    // the simulation's objects taken out of it, never copied, since a copy
    // of every object, beside the store as read and the simulation, would be
    // an approval's peak in memory (MEMORY); one the version leaves as it
    // was is still the store's own, shared (ADR-0222)
    let objects: BTreeMap<String, Rc<Object>> = sim
        .into_shared()
        .into_iter()
        .map(|o| (o.id.clone(), o))
        .collect();
    Ok(Simulated {
        report,
        install: Some((new, objects)),
    })
}

/// Whether a type is one of the store's own, which no change declares.
pub(crate) fn builtin(type_: &str) -> bool {
    [
        crate::model::OPERATOR_TYPE,
        PROPOSAL,
        crate::model::DECLARATION_CHANGE,
        crate::model::SUBSCRIPTION,
        crate::model::LABEL,
    ]
    .contains(&type_)
}

/// Whether a state is one some transition or assertion of the type enters.
fn reachable(t: &Type, state: &str) -> bool {
    t.transitions
        .iter()
        .any(|(_, x)| x.to.iter().any(|s| s == state))
}

/// A composite end its parts store, read from their side.
fn opposite_parts(
    world: &World<'_>,
    o: &Object,
    spec: &crate::model::Attribute,
) -> Result<Vec<String>, NotRun> {
    let (Declared::Reference(target), Some(back)) = (&spec.declared, &spec.opposite) else {
        return Ok(Vec::new());
    };
    Ok(world
        .of_type(target)?
        .iter()
        .filter(|p| p.attr(back) == Value::Object(o.id.clone()))
        .map(|p| p.id.clone())
        .collect())
}

/// The clauses the version newly enforces that would refuse an object, and
/// the transitions each object gains or loses, a transition whose verdict
/// waits on an input, an evaluator or a metric being neither, and none
/// consulted (`publish-and-import.md` §1 step 3, D537, D538).
fn clauses_and_offers(
    old: &World<'_>,
    new: &World<'_>,
    actor: &str,
    found: &mut Found,
) -> Result<(), NotRun> {
    for o in new.in_order()? {
        if builtin(&o.type_) {
            continue;
        }
        let (Some(nt), Some(before)) = (
            new.lib.type_(&o.type_).filter(|t| !t.retired),
            old.get(&o.id)?,
        ) else {
            continue;
        };
        let ot = old.lib.type_(&o.type_);
        for (xn, x) in &nt.transitions {
            if x.kind == Kind::Initial || !takes_from(nt, x, &o.state) {
                continue;
            }
            let was = ot.and_then(|t| t.transition(xn));
            for (g, mode) in &x.guards {
                if *mode != Enforce::Deny {
                    continue;
                }
                let enforced_before = was.is_some_and(|w| {
                    w.guards
                        .iter()
                        .any(|(wg, wm)| wg == g && *wm == Enforce::Deny)
                });
                if enforced_before {
                    continue;
                }
                let Some(c) = nt.condition(g) else { continue };
                let mut read = std::collections::BTreeSet::new();
                names_read(&c.expression, &mut read);
                if read.contains("inputs") {
                    continue; // decided when the inputs are given
                }
                let asking = Evaluator::new(new, Some(nt), Some(&o.id)).consulting_no_metric();
                let ok = truth(&asking.eval(&c.expression)?)?;
                if ok != Some(true) && !asking.unanswered.get() {
                    found.add(
                        Severity::Notice,
                        format!("newly_enforced:{}.{xn}.{g}", o.type_),
                        format!(
                            "{}.{xn} newly denies on {g}, which these objects fail",
                            o.type_
                        ),
                        Some(&o.id),
                    );
                }
            }
        }
        // as availability classes it: a refusal is one whatever it left
        // unevaluated, and an offer otherwise waits only on a `deny` clause
        // it could not evaluate, which alone could refuse it (D538)
        let class = |offers: &[reads::Offer], t: Option<&crate::model::Type>, xn: &str| {
            offers
                .iter()
                .find(|f| f.transition == xn && f.creates.is_none())
                .map(|f| {
                    let deny = |g: &String| {
                        t.and_then(|t| t.transition(xn)).is_some_and(|x| {
                            x.guards.iter().any(|(n, m)| n == g && *m == Enforce::Deny)
                        })
                    };
                    if f.availability != Availability::Unavailable && f.unevaluated.iter().any(deny)
                    {
                        Availability::AvailableWithInput
                    } else {
                        f.availability
                    }
                })
        };
        let before_offers = reads::offers(old, actor, &before.id, false)?.unwrap_or_default();
        let after_offers = reads::offers(new, actor, &o.id, false)?.unwrap_or_default();
        let names: std::collections::BTreeSet<String> = before_offers
            .iter()
            .chain(&after_offers)
            .filter(|f| f.creates.is_none())
            .map(|f| f.transition.clone())
            .collect();
        for xn in names {
            let (b, a) = (
                class(&before_offers, ot, &xn),
                class(&after_offers, Some(nt), &xn),
            );
            let gained = a == Some(Availability::Available)
                && matches!(b, None | Some(Availability::Unavailable));
            let lost = b == Some(Availability::Available)
                && matches!(a, None | Some(Availability::Unavailable));
            if gained {
                found.add(
                    Severity::Notice,
                    format!("gained:{}.{xn}", o.type_),
                    format!("these objects gain {}.{xn}", o.type_),
                    Some(&o.id),
                );
            }
            if lost {
                found.add(
                    Severity::Notice,
                    format!("lost:{}.{xn}", o.type_),
                    format!("these objects lose {}.{xn}", o.type_),
                    Some(&o.id),
                );
            }
        }
    }
    Ok(())
}

/// The pending proposals the version invalidates: its transition removed or
/// no longer proposable, an input it no longer takes, or a value its type no
/// longer holds (`DESIGN.md` §9). Returns how many.
fn proposals(world: &World<'_>, new: &Library, found: &mut Found) -> Result<usize, NotRun> {
    let mut n = 0;
    for p in world.of_type(PROPOSAL)? {
        if p.state != "PENDING" {
            continue;
        }
        let text = |a: &str| match p.attr(a) {
            Value::Text(t) => t,
            _ => String::new(),
        };
        let x = new
            .type_(&text("target_type"))
            .and_then(|t| t.transition(&text("transition")).map(|x| (t, x)));
        let inputs: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(&text("inputs")).unwrap_or_default();
        let breaks = match x {
            None => true,
            Some((t, x)) => {
                !x.proposable
                    || inputs.iter().any(|(k, v)| {
                        let declared = x
                            .inputs
                            .iter()
                            .find(|(n, _)| n == k)
                            .map(|(_, i)| (&i.declared, i.many, i.media_types.as_slice()))
                            .or_else(|| {
                                x.required_inputs
                                    .iter()
                                    .chain(&x.optional_inputs)
                                    .any(|n| n == k)
                                    .then(|| {
                                        t.attribute(k).map(|a| {
                                            (&a.declared, a.many, a.media_types.as_slice())
                                        })
                                    })
                                    .flatten()
                            });
                        // a file of a media type the input no longer takes
                        // is a value it no longer holds (ADR-0239)
                        match declared {
                            None => true,
                            // a list an each takes: more entries than its
                            // limit, or an entry holding a field it no longer
                            // takes or a value its field no longer holds
                            // (ADR-0290)
                            Some((crate::model::Declared::Entries(e), _, _)) => {
                                entries_break(v, e, new)
                            }
                            Some((d, many, media)) => crate::wire::decode(v, d, many, new)
                                .map_or(true, |v| !crate::request::media_taken(media, &v)),
                        }
                    })
            }
        };
        if breaks {
            n += 1;
            found.add(
                Severity::Notice,
                "proposals_invalidated".into(),
                "pending proposals the version invalidates",
                Some(&p.id),
            );
        }
    }
    Ok(n)
}

/// Whether a pending proposal's list no longer fits the list an each takes
/// under a new version: more entries than its limit, an entry that is no
/// object, or one holding a field the target no longer takes or a value its
/// field no longer holds, each judged as an input's value is, by its type
/// alone (ADR-0290).
fn entries_break(v: &serde_json::Value, e: &crate::model::Entries, new: &Library) -> bool {
    let Some(items) = v.as_array() else {
        return !v.is_null();
    };
    i64::try_from(items.len()).unwrap_or(i64::MAX) > e.limit
        || items.iter().any(|entry| {
            entry.as_object().is_none_or(|given| {
                given.iter().any(|(f, x)| match e.field(f) {
                    None => true,
                    Some(_) if x.is_null() => false,
                    Some(i) => crate::wire::decode(x, &i.declared, i.many, new)
                        .map_or(true, |v| !crate::request::media_taken(&i.media_types, &v)),
                })
            })
        })
}

/// Whether a new list of media types takes less than the installed one: it
/// is added, or some media type or range the installed one lists it does
/// not take, a range only by listing it (ADR-0239 decision 5).
fn narrowed(installed: &[String], new: &[String]) -> bool {
    !new.is_empty()
        && (installed.is_empty()
            || installed.iter().any(|t| {
                if t.ends_with("/*") {
                    !new.contains(t)
                } else {
                    !crate::model::takes_media(new, t)
                }
            }))
}

/// A value a mapping writes, fitted to its attribute as a request's is: one
/// it cannot hold, a file of a media type it does not take among them
/// (ADR-0239), is why not.
fn fitted(a: &crate::model::Attribute, v: Value) -> Result<Value, String> {
    let v = crate::request::fit_value(&a.declared, a.many, v)?;
    if crate::request::media_taken(&a.media_types, &v) {
        Ok(v)
    } else {
        Err("a file of a media type it does not take".to_string())
    }
}

/// Each attribute a version gives a type under a name the installed one
/// lacks and an earlier one declared, which a version since dropped.
pub(crate) fn added_again<'n>(
    earlier: &BTreeMap<i64, Library>,
    old: &Type,
    new: &'n Type,
) -> Vec<&'n str> {
    let dropped = |n: &str| {
        earlier
            .values()
            .any(|l| l.type_(&old.name).is_some_and(|t| t.attribute(n).is_some()))
    };
    new.attributes
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| old.attribute(n).is_none() && dropped(n))
        .collect()
}

/// Notices of the declaration: an attribute dropped where one of its type
/// is added, which may be a rename, and an attribute whose type changed,
/// which is a drop and an add of the same name, naming each object holding
/// a value it sets aside, which its migration records (the audit's write
/// path A-06).
fn attribute_notices(world: &World<'_>, new: &Library, found: &mut Found) -> Result<(), NotRun> {
    let old = world.lib;
    for (tn, nt) in &new.types {
        let Some(ot) = old.type_(tn) else { continue };
        // a rename keyed by an abstract base renames it in its family
        let renamed = |a: &str| {
            new.migration
                .renamed_attributes
                .iter()
                .any(|(t, from, _)| new.is_a(tn, t) && from == a)
        };
        for (a, spec) in &ot.attributes {
            match nt.attribute(a) {
                // a reference following a moved type keeps its values
                // (ADR-0229 decision 5)
                // and an enumeration renamed keeps them (ADR-0247)
                Some(now) if carries(&new.migration, spec, now) => {}
                Some(now) if now.declared != spec.declared || now.many != spec.many => {
                    let code = format!("type_changed:{tn}.{a}");
                    let message =
                        format!("{tn}.{a} changes its type, a drop and an add of the same name");
                    found.add(Severity::Notice, code.clone(), message.clone(), None);
                    for o in world.of_type(tn)? {
                        if o.type_ == *tn && !o.attr(a).is_absent() {
                            found.add(Severity::Notice, code.clone(), message.clone(), Some(&o.id));
                        }
                    }
                }
                // a list that takes less binds what is written from now and
                // keeps what is held, each object holding a file it no longer
                // takes named (ADR-0239 decision 5)
                Some(now) if narrowed(&spec.media_types, &now.media_types) => {
                    let code = format!("media_types_narrowed:{tn}.{a}");
                    let message = format!(
                        "{tn}.{a} takes fewer media types than before; a file it holds of another stays until written"
                    );
                    found.add(Severity::Notice, code.clone(), message.clone(), None);
                    for o in world.of_type(tn)? {
                        if o.type_ == *tn
                            && !crate::request::media_taken(&now.media_types, &o.attr(a))
                        {
                            found.add(Severity::Notice, code.clone(), message.clone(), Some(&o.id));
                        }
                    }
                }
                // a base has no objects: each type of its family is noticed,
                // as the checker notices it
                None if !nt.abstract_
                    && !renamed(a)
                    && nt.attributes.iter().any(|(n, x)| {
                        ot.attribute(n).is_none()
                            && x.declared == spec.declared
                            && x.many == spec.many
                    }) =>
                {
                    found.add(
                        Severity::Notice,
                        format!("possible_rename:{tn}.{a}"),
                        format!("{tn}.{a} is dropped where an attribute of its type is added, which may be a rename"),
                        None,
                    );
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Whether an invariant of a type reads alike in the installed version and
/// the change, compared parsed: a declared one by its expression, a state's
/// requirement by the attributes it requires, and every other generated one,
/// an attribute's uniqueness or an actor's identity, by its name, so a
/// standing admission of it still covers it (`publish-and-import.md` §1,
/// ADR-0299).
fn invariant_unchanged(old_t: Option<&Type>, new_t: &Type, n: &str) -> bool {
    let Some(old_t) = old_t else {
        return false;
    };
    let declared = |t: &Type| {
        t.invariants
            .iter()
            .find(|(m, _)| m == n)
            .map(|(_, e)| e.clone())
    };
    let required = |t: &Type| {
        t.states
            .iter()
            .find(|(s, _)| format!("{}_invariant", s.to_lowercase()) == n)
            .map(|(_, s)| s.required_attributes.clone())
    };
    declared(old_t) == declared(new_t) && required(old_t) == required(new_t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{OPERATOR, Remedy};
    use crate::request::{Request, request};
    use crate::store::Store;
    use crate::verdict::{InputReason, Verdict};
    use serde_json::{Value as Json, json};

    const V1: &str = r#"
module: fleet
categories: [live, closed]
enumerations:
  Grade: [A, B, OLD]
  OverrideReason: [LEGACY]
types:
  Robot:
    description: A robot of the fleet.
    tracking: record
    attributes:
      serial: { type: string }
      grade: { type: Grade, optional: true }
    states:
      READY: { category: live }
      HOLD: { category: live }
      RETIRED: { category: closed, final: true }
    conditions:
      graded: { description: The robot is graded., expression: grade is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: READY, required_inputs: [serial], optional_inputs: [grade] }
      hold: { kind: external, from: [READY], to: HOLD, proposable: true }
      release: { kind: external, from: [HOLD], to: READY }
      retire: { kind: external, from: [READY], to: RETIRED, guards: { graded: audit } }
"#;

    /// The second version: HOLD and Grade.OLD removed, a required `site`, an
    /// invariant three robots meet differently, `graded` enforced, and no
    /// `hold`; each part of the migration switched on or off.
    fn v2(map_hold: bool, backfill: bool, admit: bool) -> String {
        let mut migration = String::from(
            "migration:\n  description: The fleet without holds.\n  removed_members:\n    Grade: { OLD: B }\n",
        );
        if map_hold {
            migration.push_str("  removed_states:\n    Robot: { HOLD: READY }\n");
        }
        if backfill {
            migration.push_str("  backfill:\n    Robot: { site: '\"north\"' }\n");
        }
        if admit {
            migration.push_str("  admit:\n    - { invariant: Robot.graded_when_ready, reason: OverrideReason.LEGACY }\n");
        }
        format!(
            r#"
module: fleet
categories: [live, closed]
enumerations:
  Grade: [A, B]
  OverrideReason: [LEGACY]
types:
  Robot:
    description: A robot of the fleet.
    tracking: record
    attributes:
      serial: {{ type: string }}
      grade: {{ type: Grade, optional: true }}
      site: {{ type: string }}
    states:
      READY: {{ category: live }}
      RETIRED: {{ category: closed, final: true }}
    invariants:
      graded_when_ready: {{ description: A ready robot is graded., expression: "state != Robot.READY or grade is not null" }}
    conditions:
      graded: {{ description: The robot is graded., expression: grade is not null, remedy: self_serviceable }}
    transitions:
      add: {{ kind: initial, to: READY, required_inputs: [serial, site], optional_inputs: [grade] }}
      retire: {{ kind: external, from: [READY], to: RETIRED, guards: {{ graded: deny }} }}
{migration}"#
        )
    }

    fn req(s: &mut Store, xn: &str, target: (&str, bool), inputs: Json) -> Verdict {
        let (name, is_type) = target;
        let r = Request {
            transition: xn.into(),
            actor: OPERATOR.into(),
            object_id: (!is_type).then(|| name.to_string()),
            type_: is_type.then(|| name.to_string()),
            inputs: inputs
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        request(s, &r).unwrap().unwrap()
    }

    fn created(v: &Verdict) -> String {
        match v {
            Verdict::Satisfied { object_id, .. } => object_id.clone(),
            other => panic!("{other:?}"),
        }
    }

    /// A sandbox at version 1 holding three robots, a pending proposal of
    /// `hold`, and another open change.
    fn fleet() -> (Store, [String; 3], String, String) {
        let lib = Library::load(&[("fleet.yaml".into(), V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ready = created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R1", "grade": "A"}),
        ));
        let held = created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R2", "grade": "OLD"}),
        ));
        created(&req(&mut s, "hold", (&held, false), json!({})));
        let bare = created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R3"}),
        ));
        let proposal = Request {
            transition: "hold".into(),
            actor: OPERATOR.into(),
            object_id: Some(ready.clone()),
            type_: None,
            inputs: Default::default(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let proposal = created(&request(&mut s, &proposal).unwrap().unwrap());
        let other = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"fleet": V1}, "source_ref": "git:fleet@0"}),
        ));
        (s, [ready, held, bare], proposal, other)
    }

    fn draft(s: &mut Store, text: &str) -> String {
        created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"fleet": text}, "source_ref": "git:fleet@1"}),
        ))
    }

    fn run(s: &Store, change: &str, text: &str) -> PublishReport {
        let w = s.snapshot().unwrap();
        dry_run(
            &w,
            &Draft {
                change_id: Some(change),
                source: &[("fleet".to_string(), text.to_string())],
                source_ref: Some("git:fleet@1"),
                source_digest: None,
                actor: OPERATOR,
            },
        )
        .unwrap()
    }

    fn run_on(s: &Store, change: &str, module: &str, text: &str) -> PublishReport {
        let w = s.snapshot().unwrap();
        dry_run(
            &w,
            &Draft {
                change_id: Some(change),
                source: &[(module.to_string(), text.to_string())],
                source_ref: Some("git:lab@1"),
                source_digest: None,
                actor: OPERATOR,
            },
        )
        .unwrap()
    }

    fn ids(r: &PublishReport, code: &str) -> Vec<String> {
        r.affected().get(code).cloned().unwrap_or_default()
    }

    /// A finding names each object once, in the order first named, whether
    /// it was added a name at a time or pushed whole with its list: the set
    /// that makes naming one a lookup keeps the list's order and nothing more.
    #[test]
    fn a_finding_names_each_object_once_in_the_order_first_named() {
        let mut found = Found(
            vec![Finding {
                severity: Severity::Notice,
                code: "pushed".into(),
                message: "pushed whole".into(),
                affected: vec!["b".into()],
            }],
            BTreeMap::new(),
        );
        for id in ["c", "a", "c", "b", "a"] {
            found.add(Severity::Notice, "added".into(), "added", Some(id));
            found.add(Severity::Notice, "pushed".into(), "added", Some(id));
        }
        found.add(Severity::Notice, "added".into(), "added", None);
        let named: Vec<(&str, Vec<&str>)> = found
            .0
            .iter()
            .map(|f| {
                (
                    f.code.as_str(),
                    f.affected.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                ("pushed", vec!["b", "c", "a"]),
                ("added", vec!["c", "a", "b"])
            ]
        );
    }

    /// A refused approval is a row of the attempt log, its transition
    /// `publish` on the change, by its actor, with its verdict (the audit's
    /// write path A-02).
    #[test]
    fn a_refused_approval_is_an_attempt() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true);
        let change = draft(&mut s, &text);
        let (v, _) = s.publish(OPERATOR, &change, 1).unwrap().unwrap();
        assert!(matches!(v, Verdict::Unavailable { .. }), "{v:?}");
        let w = s.snapshot().unwrap();
        let rows: Vec<_> = w
            .attempts()
            .unwrap()
            .iter()
            .filter(|a| a.transition.as_deref() == Some("publish"))
            .collect();
        assert_eq!(rows.len(), 1, "{rows:#?}");
        assert_eq!(
            (
                rows[0].type_.as_deref(),
                rows[0].object_id.as_deref(),
                rows[0].verdict.as_str(),
                rows[0].actor_id.as_str()
            ),
            (
                Some(crate::model::DECLARATION_CHANGE),
                Some(change.as_str()),
                "unavailable",
                OPERATOR
            )
        );
    }

    /// A version adding a type whose ids would name an identity an actor
    /// holds, in any case of its letters, is refused, naming the actor by
    /// its object and never the identity (D669, ADR-0205 decision 4).
    #[test]
    fn a_type_whose_ids_would_name_a_held_identity_is_refused() {
        let v1 = "\nmodule: fleet\ncategories: [live, closed]\ntypes:\n  Staff:\n    description: A person on the staff.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human }\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      hire: { kind: initial, to: ON, required_inputs: [login] }\n      leave: { kind: external, from: [ON], to: OFF }\n";
        let v2 = format!(
            "{v1}  Gadget:\n    description: A gadget.\n    tracking: record\n    states:\n      UP: {{ category: live }}\n      DOWN: {{ category: closed, final: true }}\n    transitions:\n      make: {{ kind: initial, to: UP }}\n      scrap: {{ kind: external, from: [UP], to: DOWN }}\n"
        );
        let lib = Library::load(&[("fleet.yaml".into(), v1.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let shadowed = created(&req(
            &mut s,
            "hire",
            ("Staff", true),
            json!({"login": "Gadget-12"}),
        ));
        created(&req(
            &mut s,
            "hire",
            ("Staff", true),
            json!({"login": "gadget-twelve"}),
        ));
        let change = draft(&mut s, &v2);
        let r = run(&s, &change, &v2);
        assert!(!r.accepted, "{:#?}", r.findings);
        assert_eq!(ids(&r, "identity_shadowed:Gadget"), vec![shadowed]);
        let said = format!("{:?}", r.findings);
        assert!(!said.to_lowercase().contains("gadget-12"), "{said}");
    }

    /// A backfill of an actor's identity is held as an input sending it
    /// is: one the wire refuses, shaped as an object's id, refuses the
    /// publish, and one another actor holds is `identity_taken` (the audit's
    /// write path I-03).
    #[test]
    fn a_backfilled_identity_is_held_as_one_sent() {
        let v1 = "\nmodule: fleet\ncategories: [live, closed]\ntypes:\n  Staff:\n    description: A person on the staff.\n    tracking: record\n    attributes:\n      staff_no: { type: string }\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      hire: { kind: initial, to: ON, required_inputs: [staff_no] }\n      leave: { kind: external, from: [ON], to: OFF }\n  Bot:\n    description: An agent.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: agent }\n    states:\n      UP: { category: live }\n      DOWN: { category: closed, final: true }\n    transitions:\n      start: { kind: initial, to: UP, required_inputs: [login] }\n      stop: { kind: external, from: [UP], to: DOWN }\n";
        let v2 = v1
            .replace(
                "      staff_no: { type: string }\n",
                "      staff_no: { type: string }\n      login: { type: identity, actor_kind: human, optional: true }\n",
            )
            + "migration:\n  description: Each person signs in by staff number.\n  backfill:\n    Staff: { login: staff_no }\n";
        let refused = |staff_no: &str| {
            let lib = Library::load(&[("fleet.yaml".into(), v1.to_string())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            created(&req(
                &mut s,
                "start",
                ("Bot", true),
                json!({"login": "helper"}),
            ));
            created(&req(
                &mut s,
                "hire",
                ("Staff", true),
                json!({"staff_no": staff_no}),
            ));
            let change = draft(&mut s, &v2);
            let r = run(&s, &change, &v2);
            assert!(!r.accepted, "{staff_no}: {:#?}", r.findings);
            r.findings
                .iter()
                .map(|f| format!("{} {}", f.code, f.message))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let shaped = refused("bot-2");
        assert!(
            shaped.contains("mapping:backfill:Staff.login") && shaped.contains("cannot hold"),
            "{shaped}"
        );
        let taken = refused("HELPER");
        assert!(taken.contains("identity_taken"), "{taken}");
    }

    /// A backfill writes what its attribute holds and refuses the publish
    /// where it cannot (the audit's values W1 and W3, ADR-0205 decision 1).
    #[test]
    fn a_backfill_of_another_type_refuses_the_publish() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true).replace(r#"site: '"north"'"#, "site: '5'");
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        assert!(!r.accepted);
        assert!(
            r.findings.iter().any(|f| f.severity == Severity::Fatal
                && f.code == "mapping:backfill:Robot.site"
                && f.message.contains("cannot hold")),
            "{:#?}",
            r.findings
        );
    }

    #[test]
    fn a_dry_run_names_every_object_each_impact_reaches() {
        let (mut s, [ready, held, bare], proposal, other) = fleet();
        let text = v2(true, true, true);
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        assert_eq!(r.version, 2);
        assert!(r.accepted, "{:#?}", r.findings);
        assert_eq!(
            ids(&r, "mapping:removed_states:Robot.HOLD"),
            vec![held.clone()]
        );
        assert_eq!(
            ids(&r, "mapping:removed_members:Grade.OLD"),
            vec![held.clone()]
        );
        assert_eq!(ids(&r, "mapping:backfill:Robot.site").len(), 3);
        assert_eq!(
            ids(&r, "invariant:Robot.graded_when_ready"),
            vec![bare.clone()]
        );
        assert_eq!(
            ids(&r, "newly_enforced:Robot.retire.graded"),
            vec![bare.clone()]
        );
        // every robot that could hold loses it; the one held moves to READY
        assert_eq!(
            ids(&r, "lost:Robot.hold"),
            vec![ready.clone(), bare.clone()]
        );
        assert_eq!(ids(&r, "gained:Robot.retire"), vec![held.clone()]);
        assert_eq!(ids(&r, "lost:Robot.retire"), vec![bare.clone()]);
        assert_eq!(ids(&r, "proposals_invalidated"), vec![proposal]);
        assert_eq!(r.proposals_invalidated, 1);
        assert_eq!(ids(&r, "superseded"), vec![other]);
        let decision = r
            .findings
            .iter()
            .find(|f| f.severity == Severity::Decision)
            .unwrap();
        assert!(decision.message.contains("admits"));
    }

    /// A guard reading a metric is not consulted by a dry run, as an
    /// evaluator is not asked (D537), and an offer it leaves unevaluated is
    /// classed as availability classes it, whatever the guards' order: a
    /// refusal on another clause is a loss, an offer passing every other
    /// clause waits on it, and an audited clause, which refuses nothing,
    /// leaves nothing waiting (D538).
    #[test]
    fn a_dry_run_consults_no_metric_and_classes_an_offer_as_availability_does() {
        let (mut s, [_, held, bare], _, _) = fleet();
        // four robots priced at USD 4.00, over the ceiling, were it read
        let metered = |guards: &str| {
            let text = v2(true, true, true)
                .replace(
                    "migration:\n",
                    "    metrics:\n      priced: { description: Robots priced., source: objects, item: o, expression: count() * USD 1.00 }\nmigration:\n",
                )
                .replace(
                    "remedy: self_serviceable }\n",
                    "remedy: self_serviceable }\n      settled: { description: Few robots priced., expression: \"metric(priced) < USD 3.00\", remedy: dependent }\n",
                )
                .replace("guards: { graded: deny }", guards);
            assert!(text.contains(guards) && text.contains("metric(priced)"));
            text
        };
        for guards in [
            "guards: { graded: deny, settled: deny }",
            "guards: { settled: deny, graded: deny }",
        ] {
            let text = metered(guards);
            let change = draft(&mut s, &text);
            let r = run(&s, &change, &text);
            assert!(
                ids(&r, "newly_enforced:Robot.retire.settled").is_empty(),
                "{guards}"
            );
            assert_eq!(
                ids(&r, "newly_enforced:Robot.retire.graded"),
                vec![bare.clone()]
            );
            // refused on `graded` whatever `settled` would say; the held
            // robot, graded once mapped, waits on it
            assert_eq!(ids(&r, "lost:Robot.retire"), vec![bare.clone()], "{guards}");
            assert!(ids(&r, "gained:Robot.retire").is_empty(), "{guards}");
        }
        let text = metered("guards: { graded: deny, settled: audit }");
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        assert_eq!(ids(&r, "gained:Robot.retire"), vec![held]);
        assert_eq!(ids(&r, "lost:Robot.retire"), vec![bare]);
    }

    #[test]
    fn a_dry_run_reports_what_the_checks_find() {
        let (mut s, _, _, _) = fleet();
        // a guard on no declared condition, at the line of the guard
        let text = v2(true, true, true)
            .replace("guards: {{ graded: deny }}", "guards: {{ grade: deny }}")
            .replace("guards: { graded: deny }", "guards: { grade: deny }");
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        let refused = r
            .findings
            .iter()
            .find(|f| f.code == "check:names" && f.severity == Severity::Fatal)
            .expect("the checks' finding");
        assert!(
            refused
                .message
                .starts_with("fleet:24: Robot.retire guards on 'grade'"),
            "{}",
            refused.message
        );
        assert!(r.fatal() && !r.accepted);
        // a clean module's notices are reported, and refuse nothing
        let clean = v2(true, true, true);
        let r = run(&s, &change, &clean);
        assert!(
            r.findings
                .iter()
                .any(|f| f.code == "check:self_serviceable" && f.severity == Severity::Notice)
        );
        assert!(r.accepted, "{:#?}", r.findings);
    }

    /// Two of the checks' findings of one code, in two modules, are each
    /// reported (D608).
    #[test]
    fn each_of_the_checks_findings_is_reported() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true);
        let change = draft(&mut s, &text);
        let bare = "module: bare\ncategories: [live]\ntypes:\n  T:\n    description: A type with two states.\n    tracking: record\n    states: { S: { category: live, description: Open. }, E: { category: live, final: true, description: Done. } }\n    conditions: { ready: { description: Ready., expression: 'true', remedy: self_serviceable } }\n    transitions: { t: { kind: initial, to: S }, e: { kind: external, from: S, to: E, guards: { ready: deny } } }\n";
        let w = s.snapshot().unwrap();
        let r = dry_run(
            &w,
            &Draft {
                change_id: Some(&change),
                source: &[
                    ("fleet".to_string(), text.clone()),
                    ("bare".to_string(), bare.to_string()),
                ],
                source_ref: Some("git:fleet@1"),
                source_digest: None,
                actor: OPERATOR,
            },
        )
        .unwrap();
        let mut modules: Vec<&str> = r
            .findings
            .iter()
            .filter(|f| f.code == "check:self_serviceable")
            .filter_map(|f| f.message.split(':').next())
            .collect();
        modules.sort_unstable();
        assert_eq!(modules, ["bare", "fleet"], "{:#?}", r.findings);
    }

    #[test]
    fn a_dry_run_runs_the_examples_and_refuses_one_that_fails() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true);
        let change = draft(&mut s, &text);
        let examples = |verdict: &str| {
            format!(
                "examples_for: fleet\nexamples:\n  a_graded_robot_is_retired:\n    description: A graded robot is retired.\n    \
                 steps:\n      - request: {{ type: Robot, transition: add, as: r, inputs: {{ serial: R1, site: north, grade: Grade.A }} }}\n    \
                 request: {{ object: r, transition: retire }}\n    expect: {verdict}\n"
            )
        };
        let with = |ex: &str| {
            let w = s.snapshot().unwrap();
            dry_run(
                &w,
                &Draft {
                    change_id: Some(&change),
                    source: &[
                        ("fleet".to_string(), text.clone()),
                        ("fleet.examples".to_string(), ex.to_string()),
                    ],
                    source_ref: Some("git:fleet@1"),
                    source_digest: None,
                    actor: OPERATOR,
                },
            )
            .unwrap()
        };
        let r = with(&examples("{ verdict: applied, state: RETIRED }"));
        // which example requests each transition, and what step 5 decided
        assert_eq!(
            r.examples.get("Robot.retire"),
            Some(&vec!["a_graded_robot_is_retired".to_string()])
        );
        assert_eq!(r.analysed.get("Robot"), Some(&(1, 1)));
        assert!(
            r.findings.iter().all(|f| f.code != "example_failed"),
            "{:#?}",
            r.findings
        );
        assert!(r.accepted, "{:#?}", r.findings);
        let r = with(&examples(
            "{ verdict: unsatisfied, clause: graded, remedy: self_serviceable }",
        ));
        let failed = r
            .findings
            .iter()
            .find(|f| f.code == "example_failed")
            .expect("the example's failure");
        assert_eq!(failed.severity, Severity::Fatal);
        assert!(
            failed.message.contains("a_graded_robot_is_retired: "),
            "{}",
            failed.message
        );
        assert!(r.fatal() && !r.accepted);
        // an example reaching what the core cannot run refuses the publish,
        // which cannot say it passed: here a `publish` step naming a file the
        // change does not carry (ADR-0232 decision 1)
        let r = with(&examples("{ verdict: applied, state: RETIRED }").replace(
            "    steps:\n",
            "    steps:\n      - publish: { source: [fleet-v0.yaml] }\n",
        ));
        let unrun = r
            .findings
            .iter()
            .find(|f| f.code == "example_not_run")
            .unwrap_or_else(|| panic!("{:#?}", r.findings));
        assert_eq!(unrun.severity, Severity::Fatal);
        assert!(r.fatal() && !r.accepted);
    }

    /// A change's checks grow with what it declares, not with its square: a
    /// module of 4,000 types checks in about twice the time of 2,000; and a
    /// mapping of 100,000 keys parses in a moment (ninth production review
    /// N-4, N-8).
    #[test]
    fn a_changes_checks_and_its_parse_grow_with_what_it_holds() {
        const NOTE: &str = "module: n\ncategories: [live, closed]\ntypes:\n  Note:\n    description: A note.\n    tracking: record\n    states:\n      OPEN: { category: live, description: Open. }\n      DONE: { category: closed, final: true, description: Done. }\n    transitions:\n      jot: { kind: initial, to: OPEN }\n      done: { kind: external, from: OPEN, to: DONE }\n";
        let module = |n: usize| {
            NOTE.to_string()
                + &(0..n)
                    .map(|i| format!("  T{i}:\n    description: A thing.\n    tracking: record\n    states:\n      ON: {{ category: live, description: On. }}\n      OFF: {{ category: closed, final: true, description: Off. }}\n    transitions:\n      make: {{ kind: initial, to: ON }}\n      stop: {{ kind: external, from: ON, to: OFF }}\n"))
                    .collect::<String>()
        };
        let lib = Library::load(&[("n.yaml".into(), NOTE.into())]).unwrap();
        let timed = |n: usize| {
            let source = [("n".to_string(), module(n))];
            let d = Draft {
                change_id: None,
                source: &source,
                source_ref: Some("test"),
                source_digest: None,
                actor: OPERATOR,
            };
            let t = std::time::Instant::now();
            assert!(checks_of(&lib, 0, &d).is_ok());
            t.elapsed().as_secs_f64()
        };
        // four times the types: about four times the time, where a check
        // quadratic in them takes sixteen. Bounded at eight, the two's
        // geometric mean, since CI's shared runners measured 5.6 for checks
        // that grow linearly, failing a bound of 5.5 on unrelated changes
        // (2026-10-17, run 38999362004)
        const BOUND: f64 = 8.0;
        let (small, large) = (timed(1000), timed(4000));
        assert!(
            large < small * BOUND,
            "checks: 1,000 types {small:.2} s, 4,000 types {large:.2} s"
        );
        // and types the checks refuse, each with findings of its own, which
        // comparing each finding with every one before it, or finding its
        // line by searching every type's key, would make quadratic
        // (D646)
        let refused = |n: usize| {
            let text = "module: m\ncategories: [live, closed]\ntypes:\n".to_string()
                + &(0..n)
                    .map(|i| format!("  T{i}: {{ description: x }}\n"))
                    .collect::<String>();
            let source = [("m".to_string(), text)];
            let d = Draft {
                change_id: None,
                source: &source,
                source_ref: Some("test"),
                source_digest: None,
                actor: OPERATOR,
            };
            let t = std::time::Instant::now();
            let checked = checks_of(&lib, 0, &d).unwrap();
            assert!(checked.found.0.len() > n, "{}", checked.found.0.len());
            t.elapsed().as_secs_f64()
        };
        let (small, large) = (refused(1000), refused(4000));
        assert!(
            large < small * BOUND,
            "checks: 1,000 refused types {small:.2} s, 4,000 {large:.2} s"
        );
        let keys = format!(
            "{{{}}}",
            (0..100_000)
                .map(|i| format!("k{i}: {i}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let t = std::time::Instant::now();
        assert!(crate::yaml::load(&keys).is_ok());
        let took = t.elapsed().as_secs_f64();
        assert!(took < 10.0, "parse: 100,000 keys {took:.2} s");
        // and a key named twice is still found
        assert!(crate::yaml::load("{a: 1, b: 2, a: 3}").is_err());
        // a condition comparing `state` 20,000 times, each compared state
        // found where it is, never by collecting the rest of the text again
        let long = NOTE
            .replace(
                "    transitions:
      jot:",
                &format!(
                    "    conditions:
      many: {{ description: Many., expression: \"{}\" }}
    transitions:
      jot:",
                    vec!["state == OPEN"; 20_000].join(" or ")
                ),
            )
            .replace(
                "done: { kind: external, from: OPEN, to: DONE }",
                "done: { kind: external, from: OPEN, to: DONE, guards: { many: deny } }",
            );
        let source = [("n".to_string(), long)];
        let d = Draft {
            change_id: None,
            source: &source,
            source_ref: Some("test"),
            source_digest: None,
            actor: OPERATOR,
        };
        let t = std::time::Instant::now();
        let _ = checks_of(&lib, 0, &d);
        let took = t.elapsed().as_secs_f64();
        assert!(
            took < 10.0,
            "checks: a condition of 20,000 states {took:.2} s"
        );
        // a chain of derived attributes each reading the one before twice
        // unfolds to 2^n reads, and every check that reads one through those
        // it reads would walk each again (eleventh production review): a
        // change's own is refused before any check walks it, its first link
        // past the bound named once
        let diamond = |n: usize| {
            (1..n)
                .map(|i| {
                    format!(
                        "      d{i}: {{ description: One., expression: this.d{} + this.d{} }}\n",
                        i - 1,
                        i - 1
                    )
                })
                .collect::<String>()
        };
        let own = NOTE.replace(
            "    transitions:",
            &format!(
                "    derived_attributes:\n      d0: {{ description: The first., expression: this.x + this.x }}\n{}    invariants:\n      big: {{ description: Big., expression: d39 > 0 }}\n    transitions:",
                diamond(40)
            ),
        )
        .replace(
            "    tracking: record\n    states:",
            "    tracking: record\n    attributes:\n      x: { type: int, optional: true }\n    states:",
        );
        let source = [("n".to_string(), own)];
        let d = Draft {
            change_id: None,
            source: &source,
            source_ref: Some("test"),
            source_digest: None,
            actor: OPERATOR,
        };
        let t = std::time::Instant::now();
        let checked = checks_of(&lib, 0, &d).unwrap();
        let took = t.elapsed().as_secs_f64();
        assert!(took < 10.0, "checks: a diamond chain of 40 {took:.2} s");
        let fatal: Vec<&str> = checked
            .found
            .0
            .iter()
            .filter(|f| f.severity == Severity::Fatal)
            .map(|f| f.message.as_str())
            .collect();
        assert!(
            fatal.len() == 1
                && fatal[0].ends_with(": Note.d13 unfolds to more than 10000 reads of derived attributes, each counted as often as it is made: one reading another twice reads all that one reads twice"),
            "{:?}",
            checked.found.0
        );
        // an invariant reading a derived attribute is unfolded as one: past
        // the bound through none past it, the invariant is refused by its path
        let chain = |n: usize, invariants: &str| {
            NOTE.replace(
                "    tracking: record\n    states:",
                "    tracking: record\n    attributes:\n      x: { type: int, optional: true }\n    states:",
            )
            .replace(
                "    transitions:",
                &format!(
                    "    derived_attributes:\n      d0: {{ description: The first., expression: this.x + this.x }}\n{}    invariants:\n{invariants}    transitions:",
                    diamond(n)
                ),
            )
        };
        let source = [(
            "n".to_string(),
            chain(
                13,
                "      big: { description: Big., expression: d12 + d12 > 0 }\n",
            ),
        )];
        let d = Draft {
            change_id: None,
            source: &source,
            source_ref: Some("test"),
            source_digest: None,
            actor: OPERATOR,
        };
        let checked = checks_of(&lib, 0, &d).unwrap();
        let fatal: Vec<&str> = checked
            .found
            .0
            .iter()
            .filter(|f| f.severity == Severity::Fatal)
            .map(|f| f.message.as_str())
            .collect();
        assert!(
            fatal.len() == 1
                && fatal[0].ends_with(": types.Note.invariants.big.expression unfolds to more than 10000 reads of derived attributes, each counted as often as it is made: one reading another twice reads all that one reads twice"),
            "{:?}",
            checked.found.0
        );
        // and many expressions, each within it, are checked to the dry run's
        // deadline, never past it
        let many: String = (0..200)
            .map(|i| format!("      big{i}: {{ description: Big., expression: d12 > {i} }}\n"))
            .collect();
        let source = [("n".to_string(), chain(13, &many))];
        let d = Draft {
            change_id: None,
            source: &source,
            source_ref: Some("test"),
            source_digest: None,
            actor: OPERATOR,
        };
        let t = std::time::Instant::now();
        let late = checks_until(
            &lib,
            0,
            &d,
            Some(std::time::Instant::now() + std::time::Duration::from_millis(50)),
        );
        let took = t.elapsed().as_secs_f64();
        assert!(matches!(late, Err(NotRun::TimedOut(_))), "{took:.2} s");
        assert!(took < 5.0, "checks past their deadline {took:.2} s");
        // and a chain split across a module and one importing it, each within
        // the bound, is counted whole, its importer refused by its first link
        // (twelfth production review)
        let end = "    states:\n      S: { category: live, description: Open. }\n      E: { category: closed, final: true, description: Done. }\n";
        let ca = format!(
            "module: ca\ncategories: [live, closed]\ntypes:\n  TA:\n    description: A thing.\n    tracking: record\n    attributes:\n      x: {{ type: int }}\n{end}    derived_attributes:\n      a0: {{ description: The first., expression: this.x + this.x }}\n{}    transitions:\n      t: {{ kind: initial, to: S, required_inputs: [x] }}\n      e: {{ kind: external, from: S, to: E }}\n",
            (1..13)
                .map(|i| format!(
                    "      a{i}: {{ description: One., expression: this.a{} + this.a{} }}\n",
                    i - 1,
                    i - 1
                ))
                .collect::<String>()
        );
        let cb = format!(
            "module: cb\nimports:\n  ca: [TA]\ncategories: [live, closed]\ntypes:\n  TB:\n    description: A thing.\n    tracking: record\n    attributes:\n      r: {{ reference: TA, optional: true }}\n{end}    derived_attributes:\n      b0: {{ description: The first., expression: r.a12 + r.a12 }}\n{}    invariants:\n      big: {{ description: Big., expression: b12 > 0 }}\n    transitions:\n      t: {{ kind: initial, to: S }}\n      e: {{ kind: external, from: S, to: E }}\n",
            (1..13)
                .map(|i| format!(
                    "      b{i}: {{ description: One., expression: this.b{} + this.b{} }}\n",
                    i - 1,
                    i - 1
                ))
                .collect::<String>()
        );
        let source = [("ca".to_string(), ca), ("cb".to_string(), cb)];
        let d = Draft {
            change_id: None,
            source: &source,
            source_ref: Some("test"),
            source_digest: None,
            actor: OPERATOR,
        };
        let t = std::time::Instant::now();
        let checked = checks_until(
            &lib,
            0,
            &d,
            Some(std::time::Instant::now() + std::time::Duration::from_secs(20)),
        )
        .unwrap();
        let took = t.elapsed().as_secs_f64();
        let fatal: Vec<&str> = checked
            .found
            .0
            .iter()
            .filter(|f| f.severity == Severity::Fatal)
            .map(|f| f.message.as_str())
            .collect();
        assert!(
            fatal.len() == 1
                && fatal[0].ends_with(": TB.b0 unfolds to more than 10000 reads of derived attributes, each counted as often as it is made: one reading another twice reads all that one reads twice"),
            "{:?}",
            checked.found.0
        );
        assert!(took < 10.0, "checks: a split chain {took:.2} s");
    }

    /// A dry run over a store's objects grows with the types a change
    /// declares only as they add work of their own, never a walk of every
    /// type of the library for each object's lookup by key (tenth production
    /// review). Timed with the empty copy of the tables left out, which
    /// makes a table for each new type, its own linear cost measured apart
    /// (ADR-0248): with it, CI's PostgreSQL took 1.52 s for 50 types and
    /// 14.00 s for 800 on 2026-11-04, past this bound.
    #[test]
    fn a_dry_runs_impact_does_not_walk_every_type_for_each_object() {
        COPY_LEFT_OUT.with(|c| c.set(true));
        const SHOP: &str = "module: shop\ncategories: [live, closed]\ntypes:\n  Item:\n    description: An item.\n    tracking: record\n    attributes:\n      sku: { type: string, unique: true }\n    states:\n      ON: { category: live, description: On. }\n      OFF: { category: closed, final: true, description: Off. }\n    transitions:\n      add: { kind: initial, to: ON, required_inputs: [sku] }\n      drop: { kind: external, from: ON, to: OFF }\n";
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        for i in 0..6000 {
            created(&req(
                &mut s,
                "add",
                ("Item", true),
                json!({"sku": format!("S{i}")}),
            ));
        }
        let timed = |n: usize| {
            let extra = "module: extra\ncategories: [live, closed]\ntypes:\n".to_string()
                + &(0..n)
                    .map(|i| format!("  T{i}:\n    description: A thing.\n    tracking: record\n    states:\n      ON: {{ category: live, description: On. }}\n      OFF: {{ category: closed, final: true, description: Off. }}\n    transitions:\n      make: {{ kind: initial, to: ON }}\n      stop: {{ kind: external, from: ON, to: OFF }}\n"))
                    .collect::<String>();
            let source = [
                ("shop".to_string(), SHOP.to_string()),
                ("extra".to_string(), extra),
            ];
            let d = Draft {
                change_id: None,
                source: &source,
                source_ref: Some("test"),
                source_digest: None,
                actor: OPERATOR,
            };
            let w = s.snapshot().unwrap();
            let t = std::time::Instant::now();
            assert!(dry_run(&w, &d).is_ok());
            t.elapsed().as_secs_f64()
        };
        let (few, many) = (timed(50), timed(800));
        COPY_LEFT_OUT.with(|c| c.set(false));
        // sixteen times the types: well under sixteen times the time
        assert!(
            many < few * 8.0,
            "50 types {few:.2} s, 800 types {many:.2} s"
        );
    }

    /// A dry run's checks run apart from any read of the store, and its
    /// impact on a world that carries its read's stop, so an urgent cut of
    /// the log stops it as it stops every read (eighth production review
    /// ERASE-WAL-DRYRUN, ADR-0195 decision 1).
    #[test]
    fn a_dry_runs_impact_is_stopped_by_an_urgent_cut() {
        let (mut s, _, _, _) = fleet();
        for i in 0..300 {
            created(&req(
                &mut s,
                "add",
                ("Robot", true),
                json!({"serial": format!("S{i}"), "grade": "A"}),
            ));
        }
        let text = V1.replace(
            "serial: { type: string }",
            "serial: { type: string }\n      note: { type: string, optional: true }",
        );
        let change = draft(&mut s, &text);
        let source = [("fleet".to_string(), text.clone())];
        let d = Draft {
            change_id: Some(&change),
            source: &source,
            source_ref: Some("git:fleet@1"),
            source_digest: None,
            actor: OPERATOR,
        };
        let w = s.snapshot().unwrap();
        let checked = checks_of(w.lib, w.now, &d).unwrap();
        // the same checks give the same report on a world the cut leaves be
        assert!(dry_run_checked(&w, &d, checks_of(w.lib, w.now, &d).unwrap()).is_ok());
        drop(w);
        let mut w = s.snapshot().unwrap();
        let epoch = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1));
        w.stop = Some((epoch, 0));
        let stopped = dry_run_checked(&w, &d, checked);
        assert!(
            matches!(&stopped, Err(NotRun::TimedOut(m)) if m.contains("log could be cut")),
            "{stopped:?}"
        );
        // the world the version is simulated in carries the read's stop and
        // deadline, whatever the read itself reads
        let sim = simulating(w.lib, &w);
        assert!(sim.stop.is_some() && sim.deadline == w.deadline);
    }

    /// An `admit` no object's violation needs is a notice, but one the
    /// installed version's migration holds unchanged, whose objects its own
    /// admissions cover (`publish-and-import.md` §2, ADR-0299 decision 5,
    /// D739).
    #[test]
    fn an_admit_no_violation_needs_is_a_notice_but_one_kept_unchanged() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true);
        let unused = |r: &PublishReport| notice(r, "admit_unused:Robot.graded_when_ready");
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        assert!(!unused(&r), "{:#?}", r.findings);
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        // the robot's violation stands admitted: the admit kept unchanged is
        // no notice
        let again = draft(&mut s, &text);
        let r = run(&s, &again, &text);
        assert!(!unused(&r), "{:#?}", r.findings);
        // with another reason it is another admit, which nothing needs
        let other = text
            .replace(
                "OverrideReason: [LEGACY]",
                "OverrideReason: [LEGACY, AUDIT]",
            )
            .replace(
                "reason: OverrideReason.LEGACY",
                "reason: OverrideReason.AUDIT",
            );
        let r = run(&s, &again, &other);
        assert!(unused(&r), "{:#?}", r.findings);
    }

    /// A standing admission covers its invariant while the version leaves
    /// it unchanged, compared parsed; changed, it is discharged and the
    /// violation is a decision again, which an admit records anew
    /// (`publish-and-import.md` §1, ADR-0299 decision 5, D740).
    #[test]
    fn a_standing_admission_covers_only_the_invariant_it_admitted() {
        let (mut s, [_, _, bare], _, _) = fleet();
        let publish = |s: &mut Store, text: &str| {
            let change = draft(s, text);
            created(&req(s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{verdict:?} {report:#?}"
            );
        };
        publish(&mut s, &v2(true, true, true));
        let was = "\"state != Robot.READY or grade is not null\"";
        // written otherwise, the same parsed: still covered
        let spaced =
            v2(true, true, false).replace(was, "\"state  !=  Robot.READY or grade is not null\"");
        let change = draft(&mut s, &spaced);
        let r = run(&s, &change, &spaced);
        assert!(
            r.accepted && ids(&r, "invariant:Robot.graded_when_ready").is_empty(),
            "{:#?}",
            r.findings
        );
        // changed, and still failing: discharged, and a decision again
        let tighter = "\"state != Robot.READY or (grade is not null and serial is not null)\"";
        let changed = v2(true, true, false).replace(was, tighter);
        let r = run(&s, &change, &changed);
        assert!(!r.accepted);
        assert_eq!(
            ids(&r, "invariant:Robot.graded_when_ready"),
            vec![bare.clone()]
        );
        assert!(
            notice(&r, "discharged:Robot.graded_when_ready"),
            "{:#?}",
            r.findings
        );
        // admitted again, its admission stands, recorded anew
        publish(&mut s, &v2(true, true, true).replace(was, tighter));
        let w = s.snapshot().unwrap();
        let o = w.whole(&bare).unwrap().unwrap();
        assert!(w.parts(o).unwrap().admissions.contains("graded_when_ready"));
    }

    #[test]
    fn what_no_mapping_covers_is_fatal_and_an_unadmitted_violation_a_decision() {
        let (mut s, [_, held, bare], _, _) = fleet();
        let text = v2(false, false, false);
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        assert!(!r.accepted);
        assert_eq!(ids(&r, "removed_state:Robot.HOLD"), vec![held.clone()]);
        assert_eq!(ids(&r, "required_absent:Robot.site").len(), 3);
        assert_eq!(ids(&r, "invariant:Robot.graded_when_ready"), vec![bare]);
        // a submit is refused while the dry run finds anything fatal
        assert_eq!(
            req(&mut s, "submit", (&change, false), json!({})),
            Verdict::Unsatisfied {
                clause: "dry_run_clean".into(),
                remedy: Some(Remedy::UnreachableFromHere)
            }
        );
        // with every mapping but no admit, nothing is fatal, and one decision
        // stays unresolved, so it is not accepted
        let partial = v2(true, true, false);
        let r = run(&s, &change, &partial);
        assert!(!r.fatal() && !r.accepted);
    }

    #[test]
    fn a_change_is_drafted_submitted_and_ended_by_its_own_transitions() {
        let (mut s, _, _, _) = fleet();
        assert_eq!(
            req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"fleet": V1}, "source_ref": ""})
            ),
            Verdict::invalid_input([("source_ref".to_string(), InputReason::Malformed)])
        );
        // and one not sent is missing, as any input not sent is (the guides'
        // audit G-44)
        assert_eq!(
            req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"fleet": V1}})
            ),
            Verdict::invalid_input([("source_ref".to_string(), InputReason::Missing)])
        );
        // a file under a name it does not declare
        assert_eq!(
            req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"lab": V1}, "source_ref": "git:fleet@1"})
            ),
            Verdict::invalid_input([("source".to_string(), InputReason::Malformed)])
        );
        let text = v2(true, true, true);
        let change = draft(&mut s, &text);
        let w = s.snapshot().unwrap();
        let c = w.whole(&change).unwrap().unwrap();
        let want = crate::source::digest(&[("fleet".to_string(), text.clone())]).unwrap();
        assert_eq!(c.attr("source_digest"), Value::Text(want));
        assert_eq!(c.attr("base_version"), Value::Int(1));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let w = s.snapshot().unwrap();
        let c = w.whole(&change).unwrap().unwrap();
        assert_eq!(c.state, "SUBMITTED");
        let Value::Text(report) = c.attr("report") else {
            panic!("no report attached")
        };
        assert_eq!(
            serde_json::from_str::<Json>(&report).unwrap()["accepted"],
            json!(true)
        );
        created(&req(&mut s, "refresh", (&change, false), json!({})));
        assert!(matches!(
            req(&mut s, "supersede", (&change, false), json!({})),
            Verdict::NotRequestable { .. }
        ));
        created(&req(&mut s, "reject", (&change, false), json!({})));
        assert_eq!(
            req(&mut s, "withdraw", (&change, false), json!({})),
            Verdict::Unavailable {
                state: "REJECTED".into()
            }
        );
        // a submit is decided by the core's own checks, in any store
        // (ADR-0156 decision 5)
        let other = draft(&mut s, &text);
        let r = Request {
            transition: "submit".into(),
            actor: OPERATOR.into(),
            object_id: Some(other),
            type_: None,
            inputs: Default::default(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        assert!(matches!(
            request(&mut s, &r).unwrap().unwrap(),
            Verdict::Satisfied { .. }
        ));
    }

    fn approve(s: &mut Store, change: &str, version: i64) -> (Verdict, Option<PublishReport>) {
        s.publish(OPERATOR, change, version).unwrap().unwrap()
    }

    fn submitted(s: &mut Store, text: &str) -> (String, i64) {
        let change = draft(s, text);
        created(&req(s, "submit", (&change, false), json!({})));
        let version = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        (change, version)
    }

    fn refused(clause: &str) -> Verdict {
        Verdict::Unsatisfied {
            clause: clause.into(),
            remedy: Some(Remedy::UnreachableFromHere),
        }
    }

    #[test]
    fn a_publish_discharges_the_admissions_its_version_cures() {
        const MIGRATION: &str = "migration:\n  description: The fleet without holds.\n  removed_members:\n    Grade: { OLD: B }\n";
        const INVARIANT: &str = "    invariants:\n      graded_when_ready: { description: A ready robot is graded., expression: \"state != Robot.READY or grade is not null\" }\n";
        // the version curing it: a backfill grading every robot, or the
        // invariant dropped with no mapping touching the robot
        let cures = [
            v2(false, false, false).replace(
                MIGRATION,
                "migration:\n  description: Every robot graded.\n  backfill:\n    Robot: { grade: 'Grade.A' }\n",
            ),
            v2(false, false, false).replace(MIGRATION, "").replace(INVARIANT, ""),
        ];
        for (i, v3) in cures.iter().enumerate() {
            let (mut s, [ready, _, bare], _, _) = fleet();
            let (change, v) = submitted(&mut s, &v2(true, true, true));
            assert!(matches!(
                approve(&mut s, &change, v).0,
                Verdict::Satisfied { .. }
            ));
            let admissions = |s: &Store| {
                s.snapshot()
                    .unwrap()
                    .whole(&bare)
                    .unwrap()
                    .unwrap()
                    .held_parts()
                    .unwrap()
                    .admissions
                    .clone()
            };
            assert!(admissions(&s).contains("graded_when_ready"));
            let (change, v) = submitted(&mut s, v3);
            let r = run(&s, &change, v3);
            assert!(r.accepted, "cure {i}: {:#?}", r.findings);
            assert_eq!(
                ids(&r, "discharged:Robot.graded_when_ready"),
                vec![bare.clone()],
                "cure {i}"
            );
            assert!(matches!(
                approve(&mut s, &change, v).0,
                Verdict::Satisfied { .. }
            ));
            // discharged at the publish, on the robot's own migration
            assert!(admissions(&s).is_empty(), "cure {i}");
            let migration = s.history(&bare).unwrap().pop().unwrap();
            assert_eq!(migration.source, "migrated", "cure {i}");
            assert_eq!(
                migration.payload["discharges"],
                json!(["graded_when_ready"]),
                "cure {i}"
            );
            let at: Option<i64> = s
                .connection()
                .query_row(
                    "SELECT discharged_position FROM of_admission WHERE object_id = ?1",
                    [&bare],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(at, Some(migration.position), "cure {i}");
            // a later request on another robot discharges nothing of it
            req(&mut s, "retire", (&ready, false), json!({}));
            assert_eq!(s.history(&bare).unwrap().len(), {
                let w = s.snapshot().unwrap();
                usize::try_from(w.whole(&bare).unwrap().unwrap().version).unwrap()
            });
        }
    }

    #[test]
    fn a_publish_indexes_the_identifiers_its_version_marks() {
        let (mut s, [ready, _, _], _, _) = fleet();
        let lookup = |s: &Store| s.snapshot().unwrap().external_id("crm", "R1").unwrap();
        // marked external, a robot is found by the serial it held already
        let marked = V1.replace(
            "      serial: { type: string }",
            "      serial: { type: string, external: crm }",
        );
        let (change, v) = submitted(&mut s, &marked);
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        assert_eq!(lookup(&s), Some(ready.clone()));
        // and no longer once unmarked (D533)
        let (change, v) = submitted(&mut s, V1);
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        assert_eq!(lookup(&s), None);
    }

    /// A publish approved by an actor of a declared type, which the
    /// approval reads by id before the install reads every object, installs
    /// as any other: the install reads each object's record, the actor's
    /// among them, for the identifiers it held (ADR-0165).
    #[test]
    fn a_publish_approved_by_a_declared_actor_reads_every_record_it_installs() {
        const USER: &str = "  User:\n    description: A person who works the fleet.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n    states: { ACTIVE: { category: live }, GONE: { category: closed, final: true } }\n    transitions:\n      add: { kind: initial, to: ACTIVE, required_inputs: [login] }\n      leave: { kind: external, from: [ACTIVE], to: GONE }\n  Robot:\n";
        let v1 = V1.replacen("  Robot:\n", USER, 1);
        let lib = Library::load(&[("fleet.yaml".into(), v1.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(&mut s, "add", ("User", true), json!({"login": "ana"})));
        let robot = created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R1"}),
        ));
        let marked = v1.replace(
            "      serial: { type: string }",
            "      serial: { type: string, external: crm }",
        );
        let (change, v) = submitted(&mut s, &marked);
        let (verdict, _) = s.publish(&ana, &change, v).unwrap().unwrap();
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        let w = s.snapshot().unwrap();
        assert_eq!(w.external_id("crm", "R1").unwrap(), Some(robot));
        assert_eq!(
            w.whole(&ana).unwrap().unwrap().attr("login"),
            Value::Text("ana".into())
        );
    }

    /// A version is approved only by the kinds of actor the installed
    /// version declares in `publishing.taken_by`, refused another kind as
    /// `publish_taken_by`, `delegable`: read from the installed version, so
    /// a change dropping the rule is still refused to an agent; with none
    /// declared, an agent is refused and any other kind taken; the store's
    /// operator always may approve, so no declaration shuts every approver
    /// out (third production review AGENT-APPROVE, ADR-0187 decision 1,
    /// ADR-0195 decision 4).
    #[test]
    fn a_version_is_approved_only_by_the_kinds_the_installed_one_declares() {
        const ACTORS: &str = "  User:\n    description: A person who works the fleet.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n    states: { ACTIVE: { category: live }, GONE: { category: closed, final: true } }\n    transitions:\n      add: { kind: initial, to: ACTIVE, required_inputs: [login] }\n      leave: { kind: external, from: [ACTIVE], to: GONE }\n  Bot:\n    description: An agent of the fleet.\n    tracking: record\n    attributes:\n      handle: { type: identity, actor_kind: agent, unique: true }\n    states: { ACTIVE: { category: live }, GONE: { category: closed, final: true } }\n    transitions:\n      add: { kind: initial, to: ACTIVE, required_inputs: [handle] }\n      retire: { kind: external, from: [ACTIVE], to: GONE }\n  Robot:\n";
        let with = |kinds: &str| {
            V1.replacen("  Robot:\n", ACTORS, 1).replacen(
                "module: fleet\n",
                &format!("module: fleet\npublishing: {{ taken_by: [{kinds}] }}\n"),
                1,
            )
        };
        let humans = with("human");
        let lib = Library::load(&[("fleet.yaml".into(), humans.clone())]).unwrap();
        assert_eq!(lib.publishing, Some(vec!["human".to_string()]));
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(&mut s, "add", ("User", true), json!({"login": "ana"})));
        let bot = created(&req(&mut s, "add", ("Bot", true), json!({"handle": "bot"})));
        let refused = |v: &Verdict, change: &str| {
            matches!(v, Verdict::InvariantViolated { failures, remedy: Some(Remedy::Delegable) }
                if failures.len() == 1
                    && failures[0].invariant == "publish_taken_by"
                    && failures[0].object_id.as_deref() == Some(change))
        };
        // the rule dropped by the change, read from the installed version
        let open = humans.replacen("publishing: { taken_by: [human] }\n", "", 1);
        let (change, v) = submitted(&mut s, &open);
        let (verdict, _) = s.publish(&bot, &change, v).unwrap().unwrap();
        assert!(refused(&verdict, &change), "{verdict:?}");
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&change).unwrap().unwrap().state, "SUBMITTED");
        drop(w);
        // a person approves it, and the store then declares no rule
        let (verdict, _) = s.publish(&ana, &change, v).unwrap().unwrap();
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        assert_eq!(s.lib.publishing, None);
        // with none declared, an agent's approval is refused and a person's
        // taken (eighth production review, ADR-0195 decision 4)
        let services = with("service");
        let (change, v) = submitted(&mut s, &services);
        let (verdict, _) = s.publish(&bot, &change, v).unwrap().unwrap();
        assert!(refused(&verdict, &change), "{verdict:?}");
        let (verdict, _) = s.publish(&ana, &change, v).unwrap().unwrap();
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        // under [service], a person is refused and the operator approves
        let (change, v) = submitted(&mut s, &humans);
        let (verdict, _) = s.publish(&ana, &change, v).unwrap().unwrap();
        assert!(refused(&verdict, &change), "{verdict:?}");
        let (verdict, _) = approve(&mut s, &change, v);
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        // and two modules declaring it differently do not load
        let other = "module: yard\npublishing: { taken_by: [agent] }\ncategories: [live]\ntypes:\n  Bay:\n    description: A bay.\n    tracking: record\n    states: { OPEN: { category: live } }\n    transitions:\n      open: { kind: initial, to: OPEN }\n";
        let both = Library::load(&[
            ("fleet.yaml".into(), humans),
            ("yard.yaml".into(), other.into()),
        ]);
        assert!(both.is_err());
    }

    #[test]
    fn an_erased_value_a_version_marks_is_never_indexed() {
        let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"nick": "ana"}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        // the nick, not personal, outlives the erasure, and the version
        // makes it personal and an identifier at once: it is redacted, and
        // lookup never finds it (D533)
        let text = SHOP_V1.replace(
            "      nick: { type: string, optional: true }",
            "      nick: { type: string, optional: true, personal: true, external: crm }",
        );
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"shop": &text}, "source_ref": "git:shop@1"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&ana).unwrap().unwrap().attr("nick"), Value::Absent);
        assert_eq!(w.external_id("crm", "ana").unwrap(), None);
    }

    #[test]
    fn a_publish_indexes_a_uniqueness_it_adds_and_drops_one_it_removes() {
        let (mut s, _, _, _) = fleet();
        let indexed = |s: &Store| -> bool {
            s.connection()
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = 't_robot_serial_key_ix'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap()
                == 1
        };
        assert!(!indexed(&s));
        let unique = V1.replace(
            "      serial: { type: string }",
            "      serial: { type: string, unique: true }",
        );
        let (change, v) = submitted(&mut s, &unique);
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        assert!(indexed(&s));
        let (change, v) = submitted(&mut s, V1);
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        assert!(!indexed(&s));
    }

    /// A metric read's filter a row cannot answer, a number where a boolean
    /// is read, is refused `malformed_filter` with a short reason (ninth
    /// production review N-3, ADR-0196 decision 7).
    #[test]
    fn a_metric_filter_a_row_cannot_answer_is_malformed() {
        let (s, _, _, _) = fleet();
        let w = s.snapshot().unwrap();
        let keep = vec!["state".to_string()];
        let page = crate::metric::page(
            &w,
            None,
            "Robot.time_in_state",
            &BTreeMap::new(),
            Some(&keep),
            None,
            Some("1"),
        )
        .unwrap();
        assert_eq!(page.refused, Some("malformed_filter"), "{page:?}");
        assert!(
            page.reason.as_deref().is_some_and(|r| r.len() < 250),
            "{page:?}"
        );
    }

    /// A state the installed version no longer declares, which a robot's
    /// history holds from before the publish removed it, follows those it
    /// declares in a page's order (D536).
    #[test]
    fn a_removed_state_follows_the_declared_ones_in_a_page() {
        let (mut s, _, _, _) = fleet();
        let (change, v) = submitted(&mut s, &v2(true, true, true));
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        let w = s.snapshot().unwrap();
        let keep = vec!["state".to_string()];
        let page = crate::metric::page(
            &w,
            None,
            "Robot.time_in_state",
            &BTreeMap::new(),
            Some(&keep),
            None,
            None,
        )
        .unwrap();
        let states: Vec<Value> = page
            .rows
            .iter()
            .map(|r| r.dimensions[0].1.clone())
            .collect();
        let state = |n: &str| Value::State {
            type_: "Robot".into(),
            name: n.into(),
        };
        assert_eq!(states, [state("READY"), state("HOLD")]);
    }

    #[test]
    fn an_approval_installs_what_its_dry_run_reported() {
        let (mut s, [ready, held, bare], proposal, other) = fleet();
        let (change, v) = submitted(&mut s, &v2(true, true, true));
        // the approver read an earlier version of the change
        assert_eq!(
            approve(&mut s, &change, v - 1).0,
            Verdict::Stale {
                expected: v - 1,
                actual: v
            }
        );
        let (verdict, report) = approve(&mut s, &change, v);
        let Verdict::Satisfied { events, .. } = verdict else {
            panic!("{verdict:?}")
        };
        // the publish event, three migrations, a supersession, an invalidation
        assert_eq!(events.len(), 6);
        assert!(report.unwrap().accepted);
        assert_eq!(s.lib.version, 2);
        // every object as the mappings left it, read back under version 2
        let w = s.snapshot().unwrap();
        let h = w.whole(&held).unwrap().unwrap();
        assert_eq!(h.state, "READY");
        let member = |m: &str| Value::Member {
            enumeration: "Grade".into(),
            member: m.into(),
        };
        assert_eq!(h.attr("grade"), member("B"));
        for id in [&ready, &held, &bare] {
            assert_eq!(
                w.whole(id).unwrap().unwrap().attr("site"),
                Value::Text("north".into())
            );
        }
        assert!(
            w.whole(&bare)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .admissions
                .contains("graded_when_ready")
        );
        assert_eq!(w.whole(&other).unwrap().unwrap().state, "SUPERSEDED");
        assert_eq!(w.whole(&proposal).unwrap().unwrap().state, "INVALIDATED");
        let c = w.whole(&change).unwrap().unwrap();
        assert_eq!(c.state, "PUBLISHED");
        assert_eq!(c.attr("approved_by"), Value::Text(OPERATOR.into()));
        // the held robot's intervals: HOLD and OLD closed at its migration,
        // READY and B opened there, marked migrated
        for (d, was, now) in [
            (
                "state",
                Value::State {
                    type_: "Robot".into(),
                    name: "HOLD".into(),
                },
                Value::State {
                    type_: "Robot".into(),
                    name: "READY".into(),
                },
            ),
            ("grade", member("OLD"), member("B")),
        ] {
            let spans = &h.held_parts().unwrap().spans[d];
            let (before, last) = (&spans[spans.len() - 2], &spans[spans.len() - 1]);
            assert_eq!((&before.value, &last.value), (&was, &now), "{d}");
            assert_eq!(before.left_position, Some(last.entered_position));
            assert!(last.migrated && !before.migrated, "{d}");
        }
        // each migration recorded under the version it migrated from, its
        // state's source left as it was
        let history = s.history(&held).unwrap();
        let migrate = history.last().unwrap();
        assert_eq!(
            (migrate.transition.as_str(), migrate.source.as_str()),
            ("migrate", "migrated")
        );
        assert_eq!(migrate.declaration_version, 1);
        let published = s.history(&change).unwrap();
        assert_eq!(published.last().unwrap().declaration_version, 2);
        // a migration is caused by the publish's event
        assert_eq!(migrate.cause, Some(published.last().unwrap().position));
        let (source, versions): (String, i64) = s
            .conn()
            .query_row(
                "SELECT (SELECT state_source FROM t_robot WHERE id = ?1), \
                 (SELECT count(*) FROM of_declaration)",
                [&held],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((source.as_str(), versions), ("observed", 3));
        // the table holds the version's shape: HOLD refused, site required
        for broken in [
            "UPDATE t_robot SET state = 'HOLD'",
            "UPDATE t_robot SET site = NULL",
            "UPDATE t_robot SET grade = 'OLD'",
        ] {
            assert!(s.conn().execute(broken, []).is_err(), "{broken}");
        }
        // and the store runs version 2's requests
        assert!(matches!(
            req(&mut s, "add", ("Robot", true), json!({"serial": "R4"})),
            Verdict::InvalidInput { .. }
        ));
        created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R4", "grade": "A", "site": "south"}),
        ));
        created(&req(&mut s, "retire", (&held, false), json!({})));
        assert_eq!(
            req(&mut s, "retire", (&bare, false), json!({})),
            Verdict::Unsatisfied {
                clause: "graded".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
    }

    #[test]
    fn an_approval_is_refused_on_anything_its_approver_did_not_see() {
        let (mut s, _, _, _) = fleet();
        // a decision no admit resolves
        let (change, v) = submitted(&mut s, &v2(true, true, false));
        let (verdict, report) = approve(&mut s, &change, v);
        assert_eq!(verdict, refused("decision_unresolved"));
        assert!(!report.unwrap().accepted);
        created(&req(&mut s, "withdraw", (&change, false), json!({})));
        // an object the attached report did not name
        let (change, v) = submitted(&mut s, &v2(true, true, true));
        created(&req(
            &mut s,
            "add",
            ("Robot", true),
            json!({"serial": "R4", "grade": "A"}),
        ));
        assert_eq!(approve(&mut s, &change, v).0, refused("impact_unchanged"));
        assert_eq!(s.lib.version, 1);
        // a refresh attaches the report again, and the approval of it installs
        created(&req(&mut s, "refresh", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        assert_eq!(s.lib.version, 2);
        // a change drafted on version 2 that changes nothing installs version
        // 3, with no migration: version 2's text without its migration, which
        // maps what version 2 no longer has and the checks refuse
        let same = v2(true, true, true);
        let same = same.split("migration:").next().unwrap().to_string();
        let (change, v) = submitted(&mut s, &same);
        let (verdict, _) = approve(&mut s, &change, v);
        let Verdict::Satisfied { events, .. } = verdict else {
            panic!("{verdict:?}")
        };
        assert_eq!((events.len(), s.lib.version), (1, 3));
    }

    const SHOP_V1: &str = r#"
module: shop
categories: [live, closed]
enumerations:
  Tier: [GOLD, SILVER]
  Size: [S, L]
types:
  Customer:
    description: A customer.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      nick: { type: string, optional: true }
      tier: { type: Tier, optional: true }
      size: { type: Size, optional: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, tier, size] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Coupon:
    description: A coupon.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ISSUED: { category: live }
      USED: { category: closed, final: true }
    transitions:
      issue: { kind: initial, to: ISSUED, required_inputs: [code] }
      redeem: { kind: external, from: [ISSUED], to: USED }
"#;

    /// `tier` renamed, `size` an enumeration no more, `nick` personal and
    /// required by an invariant, `band` newly tracked, and `Coupon` retired on purpose (ADR-0229 decision 1).
    const SHOP_V2: &str = r#"
module: shop
categories: [live, closed]
enumerations:
  Tier: [GOLD, SILVER]
  Band: [LOW, HIGH]
types:
  Customer:
    description: A customer.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      nick: { type: string, optional: true, personal: true }
      level: { type: Tier, optional: true }
      size: { type: string, optional: true }
      band: { type: Band, optional: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    invariants:
      nicknamed: { description: A rule., expression: nick is not null }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, level, size, band] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
migration:
  description: What the new version does to the objects of the old.
  renamed_attributes:
    Customer: { tier: level }
  retired_types:
    Coupon: Coupons are no longer issued, and those held stay readable.
"#;

    const LAB: &str = r#"
module: lab
categories: [live, closed]
enumerations:
  Grade: [A, B, OLD]
types:
  Sample:
    description: A sample.
    tracking: record
    attributes:
      label: { type: string }
    observations:
      checks:
        description: A check of a sample.
        kind: Check
        attributes:
          grade: { type: Grade }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      take: { kind: initial, to: OPEN, required_inputs: [label] }
      finish: { kind: external, from: [OPEN], to: DONE }
"#;

    /// Check 54 refuses a kind's invariant reading its subject, and this
    /// loads one without the checks, as `Library::load` does, to hold step
    /// 7's rule alone: a kind's invariants are checked on the recording.
    #[test]
    fn a_kinds_invariant_is_checked_on_the_recording_alone() {
        let text = LAB
            .replace(
                "          grade: { type: Grade }\n",
                "          grade: { type: Grade }\n        invariants:\n          labelled: { description: Its sample is labelled., expression: subject.label != \"\" }\n",
            )
            .replace(
                "      finish: { kind: external, from: [OPEN], to: DONE }\n",
                "      finish: { kind: external, from: [OPEN], to: DONE }\n      relabel: { kind: internal, from: [OPEN], required_inputs: [label] }\n",
            );
        let lib = Library::load(&[("lab.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let sample = created(&req(
            &mut s,
            "take",
            ("Sample", true),
            json!({"label": "S1"}),
        ));
        let record = |s: &mut Store| {
            req(
                s,
                "record",
                ("Check", true),
                json!({"subject": &sample, "grade": "A"}),
            )
        };
        created(&record(&mut s));
        // a write the recorded check reads does not re-check it (DESIGN.md
        // §5.11, ADR-0146); a recording after it is checked
        created(&req(
            &mut s,
            "relabel",
            (&sample, false),
            json!({"label": ""}),
        ));
        assert!(matches!(
            record(&mut s),
            Verdict::InvariantViolated { failures, .. }
                if failures.len() == 1 && failures[0].invariant == "labelled"
        ));
    }

    /// A version changing an attribute's type names each object holding a
    /// value it sets aside, and records the setting aside on each, a
    /// migration naming the change (the audit's write path A-06); an object
    /// holding no value is untouched.
    #[test]
    fn a_retyped_attribute_names_each_object_holding_a_value() {
        let retyped = SHOP_V1.replace(
            "nick: { type: string, optional: true }",
            "nick: { type: int, optional: true }",
        );
        let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"nick": "a"}),
        ));
        let bo = created(&req(&mut s, "join", ("Customer", true), json!({})));
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"shop": retyped}, "source_ref": "git:shop@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let w = s.snapshot().unwrap();
        let c = w.whole(&change).unwrap().unwrap();
        let v = c.version;
        // the report the submit attached, as the approver reads it
        let Value::Text(attached) = c.attr("report") else {
            panic!("no report attached");
        };
        let attached: serde_json::Value = serde_json::from_str(&attached).unwrap();
        drop(w);
        let (verdict, _) = approve(&mut s, &change, v);
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        let finding = attached["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["code"] == "type_changed:Customer.nick")
            .expect("the type change's notice")
            .clone();
        // one affected, the customer holding a nick
        assert_eq!(finding["affected"], json!(1));
        let last = s.history(&ana).unwrap().last().cloned().unwrap();
        assert_eq!(last.transition, "migrate");
        assert_eq!(
            last.payload["mappings"],
            json!(["type_changed:Customer.nick"])
        );
        assert!(
            s.history(&bo)
                .unwrap()
                .iter()
                .all(|e| e.transition != "migrate")
        );
    }

    /// A lab whose folders hold files no list restricts yet, for the
    /// versions that add lists (ADR-0239).
    const LAB_V1: &str = r#"
module: lab
categories: [live, closed]
types:
  Folder:
    description: A folder of files.
    tracking: record
    attributes:
      scan: { type: file, optional: true }
      old: { type: file, optional: true }
      photos: { type: "file[]" }
    states:
      OPEN: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [scan, old] }
      shoot: { kind: internal, from: [OPEN], required_inputs: [photos] }
      rescan: { kind: internal, from: [OPEN], required_inputs: [scan] }
      touch: { kind: internal, from: [OPEN] }
      close: { kind: external, from: [OPEN], to: CLOSED }
      file:
        kind: internal
        from: [OPEN]
        proposable: true
        inputs: { upload: { type: file } }
"#;

    fn lab_file(media_type: &str) -> Json {
        json!({"hash": format!("sha256:{}", "b".repeat(64)), "size": 10, "media_type": media_type})
    }

    fn lab() -> Store {
        let lib = Library::load(&[("lab.yaml".into(), LAB_V1.into())]).unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    fn lab_draft(s: &mut Store, text: &str) -> String {
        created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"lab": text}, "source_ref": "git:lab@2"}),
        ))
    }

    /// A version narrowing a file's media types keeps every value held and
    /// names each object holding one it no longer takes; a list widened is
    /// noticed nowhere; and what is held stays until a write, which the list
    /// then binds (ADR-0239 decision 5).
    #[test]
    fn a_narrowed_list_of_media_types_keeps_what_is_held_and_names_it() {
        let mut s = lab();
        let open = |s: &mut Store, inputs: Json| created(&req(s, "open", ("Folder", true), inputs));
        let pdf = open(&mut s, json!({"scan": lab_file("application/pdf")}));
        let png = open(&mut s, json!({"scan": lab_file("image/png")}));
        let bare = open(&mut s, json!({}));
        let shots = open(&mut s, json!({}));
        created(&req(
            &mut s,
            "shoot",
            (&shots, false),
            json!({"photos": [lab_file("image/jpeg"), lab_file("image/png")]}),
        ));
        let v2 = LAB_V1
            .replace(
                "scan: { type: file, optional: true }",
                "scan: { type: file, optional: true, media_types: [application/pdf] }",
            )
            .replace(
                "photos: { type: \"file[]\" }",
                "photos: { type: \"file[]\", media_types: [image/*] }",
            );
        let change = lab_draft(&mut s, &v2);
        let r = run_on(&s, &change, "lab", &v2);
        assert!(!r.fatal(), "{:?}", r.findings);
        assert_eq!(
            ids(&r, "media_types_narrowed:Folder.scan"),
            vec![png.clone()]
        );
        assert!(
            r.findings
                .iter()
                .any(|f| f.code == "media_types_narrowed:Folder.photos")
        );
        assert_eq!(
            ids(&r, "media_types_narrowed:Folder.photos"),
            Vec::<String>::new()
        );
        assert!(
            r.findings
                .iter()
                .all(|f| !f.code.starts_with("type_changed")),
            "{:?}",
            r.findings
        );
        let _ = (pdf, bare, shots);
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, _) = approve(&mut s, &change, v);
        assert!(matches!(verdict, Verdict::Satisfied { .. }), "{verdict:?}");
        // held, and kept by a transition writing nothing to it
        created(&req(&mut s, "touch", (&png, false), json!({})));
        let held = s.snapshot().unwrap().get(&png).unwrap().unwrap().clone();
        assert!(
            matches!(held.attrs.get("scan"), Some(Value::File { media_type, .. }) if media_type == "image/png")
        );
        assert!(matches!(
            req(
                &mut s,
                "rescan",
                (&png, false),
                json!({"scan": lab_file("image/png")})
            ),
            Verdict::InvalidInput { .. }
        ));
        // the list widened takes what it took, so nothing is noticed
        let v3 = v2.replace(
            "media_types: [application/pdf]",
            "media_types: [application/pdf, image/*]",
        );
        let change = lab_draft(&mut s, &v3);
        let r = run_on(&s, &change, "lab", &v3);
        assert!(
            r.findings
                .iter()
                .all(|f| !f.code.starts_with("media_types_narrowed")),
            "{:?}",
            r.findings
        );
    }

    /// A backfill writing a file its attribute's list does not take is
    /// fatal, as a value it cannot hold is, and one writing only files it
    /// takes is not (ADR-0239 decision 2). The objects a backfill writes are
    /// named under its code too, so the fatal finding names each.
    #[test]
    fn a_backfill_writing_a_file_its_list_does_not_take_is_fatal() {
        let v2 = LAB_V1.replace(
            "scan: { type: file, optional: true }",
            "scan: { type: file, optional: true, media_types: [application/pdf] }",
        ) + "migration:\n  description: Each folder's scan is its old file.\n  backfill:\n    Folder: { scan: old }\n";
        for (held, fatal) in [
            (vec!["image/png", "application/pdf"], true),
            (vec!["application/pdf"], false),
        ] {
            let mut s = lab();
            for m in &held {
                created(&req(
                    &mut s,
                    "open",
                    ("Folder", true),
                    json!({"old": lab_file(m)}),
                ));
            }
            let change = lab_draft(&mut s, &v2);
            let r = run_on(&s, &change, "lab", &v2);
            assert_eq!(r.fatal(), fatal, "{held:?}: {:?}", r.findings);
            let refused = r.findings.iter().any(|f| {
                f.code == "mapping:backfill:Folder.scan"
                    && f.message
                        .contains("a file of a media type it does not take")
            });
            assert_eq!(refused, fatal, "{held:?}: {:?}", r.findings);
        }
    }

    /// A backfill writing a value its attribute cannot hold refuses the
    /// publish whatever order its objects are met in, its submit refused
    /// `dry_run_clean`, though the first object it meets fits.
    #[test]
    fn a_backfill_it_cannot_write_refuses_the_publish_in_either_order() {
        let v1 = LAB_V1
            .replace(
                "old: { type: file, optional: true }",
                "old: { type: file, optional: true }\n      n: { type: int, optional: true }\n      d: { type: \"decimal(4,2)\", optional: true }",
            )
            .replace("optional_inputs: [scan, old]", "optional_inputs: [scan, old, n]");
        let v2 = v1.clone()
            + "migration:\n  description: d from n.\n  backfill:\n    Folder: { d: n }\n";
        for ns in [[1, 1_000_000], [1_000_000, 1]] {
            let lib = Library::load(&[("lab.yaml".into(), v1.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ids: Vec<String> = ns
                .iter()
                .map(|n| created(&req(&mut s, "open", ("Folder", true), json!({"n": n}))))
                .collect();
            let change = lab_draft(&mut s, &v2);
            let r = run_on(&s, &change, "lab", &v2);
            let backfill = r
                .findings
                .iter()
                .find(|f| f.code == "mapping:backfill:Folder.d")
                .unwrap_or_else(|| panic!("{ns:?}: {:?}", r.findings));
            assert_eq!(
                backfill.severity,
                Severity::Fatal,
                "{ns:?}: {:?}",
                r.findings
            );
            assert!(
                backfill.message.contains("cannot hold"),
                "{ns:?}: {backfill:?}"
            );
            // its submit, which a fatal dry run refuses, never reaches an
            // approval
            let submitted = req(&mut s, "submit", (&change, false), json!({}));
            assert!(
                matches!(&submitted, Verdict::Unsatisfied { clause, .. } if clause == "dry_run_clean"),
                "{ns:?}: {submitted:?}"
            );
            let w = s.snapshot().unwrap();
            for id in &ids {
                assert_eq!(
                    w.get(id).unwrap().unwrap().attrs.get("d"),
                    None,
                    "{ns:?}: {id}"
                );
            }
        }
    }

    /// A pending proposal holding a file the new version's input no longer
    /// takes is one the version invalidates (ADR-0239 decision 2).
    #[test]
    fn a_proposal_holding_a_file_its_input_no_longer_takes_is_invalidated() {
        let mut s = lab();
        let folder = created(&req(&mut s, "open", ("Folder", true), json!({})));
        let proposal = Request {
            transition: "file".into(),
            actor: OPERATOR.into(),
            object_id: Some(folder),
            type_: None,
            inputs: [("upload".to_string(), lab_file("image/png"))]
                .into_iter()
                .collect(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let proposal = created(&request(&mut s, &proposal).unwrap().unwrap());
        let narrowed = LAB_V1.replace(
            "inputs: { upload: { type: file } }",
            "inputs: { upload: { type: file, media_types: [application/pdf] } }",
        );
        let change = lab_draft(&mut s, &narrowed);
        let r = run_on(&s, &change, "lab", &narrowed);
        assert_eq!(ids(&r, "proposals_invalidated"), vec![proposal]);
        let widened = LAB_V1.replace(
            "inputs: { upload: { type: file } }",
            "inputs: { upload: { type: file, media_types: [image/*] } }",
        );
        let change = lab_draft(&mut s, &widened);
        let r = run_on(&s, &change, "lab", &widened);
        assert_eq!(ids(&r, "proposals_invalidated"), Vec::<String>::new());
    }

    /// A pending proposal's list a new version no longer takes as it stands
    /// is one the version invalidates, in the core as in the reference: an
    /// entry holding a field the target no longer takes, or more entries
    /// than the new limit; one that still fits is not (ADR-0290).
    #[test]
    fn a_proposal_holding_entries_the_version_no_longer_takes_is_invalidated() {
        const PLACED: &str = r#"module: placed
categories: [live, closed]
types:
  Product:
    description: A product an order's line takes.
    tracking: record
    attributes:
      code: { type: string, description: Its code. }
    states:
      LISTED: { description: Listed., category: live }
      RETIRED: { description: Retired., category: closed, final: true }
    transitions:
      list: { kind: initial, to: LISTED, required_inputs: [code], description: Lists it. }
      retire: { kind: external, from: [LISTED], to: RETIRED, description: Retires it. }
  Order:
    description: An order placed with its lines.
    tracking: record
    attributes:
      title: { type: string, description: Its title. }
    states:
      PLACED: { description: Placed., category: live }
      CLOSED: { description: Closed., category: closed, final: true }
    transitions:
      place:
        kind: initial
        to: PLACED
        required_inputs: [title]
        proposable: true
        description: Places it with its lines.
        effect:
          - create: { type: Line, transition: add, inputs: { order: this }, each: lines, limit: 3 }
      close: { kind: external, from: [PLACED], to: CLOSED, description: Closes it. }
  Line:
    description: A line of an order.
    tracking: record
    attributes:
      order: { reference: Order, description: Its order. }
      product: { reference: Product, description: Its product. }
      qty: { type: int, description: How many units. }
      rush: { type: bool, optional: true, description: Whether it ships first. }
    states:
      OPEN: { description: Open., category: live }
      CLOSED: { description: Closed., category: closed, final: true }
    transitions:
      add:
        kind: initial
        to: OPEN
        description: Adds it.
        required_inputs: [order, product, qty]
        optional_inputs: [rush]
      close: { kind: external, from: [OPEN], to: CLOSED, description: Closes it. }
"#;
        let lib = Library::load(&[("placed.yaml".into(), PLACED.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let product = created(&req(
            &mut s,
            "list",
            ("Product", true),
            json!({"code": "A"}),
        ));
        let propose = |s: &mut Store, lines: Json| -> String {
            let r = Request {
                transition: "place".into(),
                actor: OPERATOR.into(),
                object_id: None,
                type_: Some("Order".into()),
                inputs: [
                    ("title".to_string(), json!("Asked")),
                    ("lines".to_string(), lines),
                ]
                .into_iter()
                .collect(),
                occurred_at: None,
                propose: true,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            created(&request(s, &r).unwrap().unwrap())
        };
        let rushed = propose(
            &mut s,
            json!([{"product": product, "qty": 1, "rush": true}]),
        );
        let plain = propose(
            &mut s,
            json!([{"product": product, "qty": 1}, {"product": product, "qty": 2}]),
        );
        let draft = |s: &mut Store, text: &str| -> String {
            created(&req(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"placed": text}, "source_ref": "git:placed@2"}),
            ))
        };
        let later = |old: &str, new: &str| -> String {
            assert_eq!(PLACED.matches(old).count(), 1, "{old}");
            PLACED.replace(old, new)
        };
        // the line's rush dropped: an entry holding it no longer fits
        let dropped = later(
            "      rush: { type: bool, optional: true, description: Whether it ships first. }\n",
            "",
        )
        .replace("        optional_inputs: [rush]\n", "");
        let change = draft(&mut s, &dropped);
        let r = run_on(&s, &change, "placed", &dropped);
        assert_eq!(
            ids(&r, "proposals_invalidated"),
            vec![rushed.clone()],
            "{:?}",
            r.findings
        );
        // the limit lowered: a list past it no longer fits
        let lowered = later("each: lines, limit: 3", "each: lines, limit: 1");
        let change = draft(&mut s, &lowered);
        let r = run_on(&s, &change, "placed", &lowered);
        assert_eq!(
            ids(&r, "proposals_invalidated"),
            vec![plain],
            "{:?}",
            r.findings
        );
    }

    #[test]
    /// Erasure reaches every value personal under any version an object's
    /// history was written under (ADR-0146 decision 2): after a version
    /// unmarks, drops or retypes a personal attribute, erasing a customer
    /// who joined before leaves its name in no row, kept or set-aside column
    /// or past event; and one who joined after the unmarking keeps a name
    /// that was never personal.
    fn a_version_unmarking_dropping_or_retyping_a_personal_value_leaves_it_erasable() {
        let unmarked = SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }",
        );
        let dropped = SHOP_V1
            .replace(
                "      name: { type: string, optional: true, personal: true }\n",
                "",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [nick, tier, size]",
            );
        let retyped = SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: int, optional: true }",
        );
        for (what, text, column) in [
            ("unmarked", unmarked, "name"),
            ("dropped", dropped, "name"),
            ("retyped", retyped, "name__v1"),
        ] {
            let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"name": "Ana", "nick": "a"}),
            ));
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"shop": text}, "source_ref": "git:shop@1"}),
            ));
            created(&req(&mut s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(&mut s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{what}: {verdict:?} {report:#?}"
            );
            assert_eq!(s.lib.version, 2, "{what}");
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let held: Option<String> = s
                .conn()
                .query_row(
                    &format!("SELECT {column} FROM t_customer WHERE id = ?1"),
                    [&ana],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(held, None, "{what}: the {column} column");
            let joined = s.history(&ana).unwrap().into_iter().next().unwrap();
            assert_eq!(
                joined.payload["inputs"]["name"],
                json!(null),
                "{what}: the join event"
            );
            assert_eq!(joined.payload["inputs"]["nick"], json!("a"), "{what}");
            // and what it wrote, personal under the version it was written
            // under, though a later version dropped or retyped the attribute
            // (ADR-0209 decision 2)
            assert_eq!(
                joined.payload["wrote"]["name"],
                json!(null),
                "{what}: the join event's write"
            );
            assert_eq!(joined.payload["wrote"]["nick"], json!("a"), "{what}");
            if what == "unmarked" {
                // a name given under the version that unmarked it was never
                // personal, and an erasure leaves it
                let bo = created(&req(
                    &mut s,
                    "join",
                    ("Customer", true),
                    json!({"name": "Bo"}),
                ));
                created(&req(
                    &mut s,
                    "forget",
                    (&bo, false),
                    json!({"reason": "asked"}),
                ));
                assert_eq!(
                    s.snapshot()
                        .unwrap()
                        .whole(&bo)
                        .unwrap()
                        .unwrap()
                        .attr("name"),
                    Value::Text("Bo".into())
                );
            }
        }
    }

    /// What a migration wrote is judged under the version it installed,
    /// though its event names the version before (`storage-schema.md` §9,
    /// ADR-0209 decision 2): `alias`, personal and backfilled by the second
    /// version, then unmarked, dropped, retyped or renamed by the third, is in
    /// no row or past event of an erased customer, the migration's own
    /// included.
    #[test]
    fn a_value_a_migration_wrote_while_personal_is_erasable() {
        let v2 = SHOP_V1.replace(
            "      nick: { type: string, optional: true }\n",
            "      nick: { type: string, optional: true }\n      alias: { type: string, optional: true, personal: true }\n",
        );
        let backfilled = format!(
            "{v2}migration:\n  description: An alias for each customer.\n  backfill:\n    Customer: {{ alias: name }}\n"
        );
        let unmarked = v2.replace(
            "alias: { type: string, optional: true, personal: true }",
            "alias: { type: string, optional: true }",
        );
        let dropped = v2.replace(
            "      alias: { type: string, optional: true, personal: true }\n",
            "",
        );
        let retyped = v2.replace(
            "alias: { type: string, optional: true, personal: true }",
            "alias: { type: int, optional: true }",
        );
        // renamed and unmarked at once, the value named as the migration's
        // version named it
        let renamed = format!(
            "{}migration:\n  description: The alias is a handle.\n  renamed_attributes:\n    Customer: {{ alias: handle }}\n",
            v2.replace(
                "alias: { type: string, optional: true, personal: true }",
                "handle: { type: string, optional: true }",
            )
        );
        for (what, text, column) in [
            ("unmarked", unmarked, "alias"),
            ("dropped", dropped, "alias"),
            ("retyped", retyped, "alias__v2"),
            ("renamed", renamed, "handle"),
        ] {
            let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"name": "Ana", "nick": "a"}),
            ));
            for (text, at) in [(&backfilled, "git:shop@2"), (&text, "git:shop@3")] {
                let change = created(&req(
                    &mut s,
                    "draft",
                    (crate::model::DECLARATION_CHANGE, true),
                    json!({"source": {"shop": text}, "source_ref": at}),
                ));
                created(&req(&mut s, "submit", (&change, false), json!({})));
                let v = s
                    .snapshot()
                    .unwrap()
                    .whole(&change)
                    .unwrap()
                    .unwrap()
                    .version;
                let (verdict, report) = approve(&mut s, &change, v);
                assert!(
                    matches!(verdict, Verdict::Satisfied { .. }),
                    "{what} at {at}: {verdict:?} {report:#?}"
                );
            }
            assert_eq!(s.lib.version, 3, "{what}");
            let migrated = s
                .history(&ana)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == "migrate")
                .expect("the backfill's migration");
            assert_eq!(migrated.declaration_version, 1, "{what}");
            assert_eq!(migrated.payload["wrote"]["alias"], json!("Ana"), "{what}");
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let held: Option<String> = s
                .conn()
                .query_row(
                    &format!("SELECT {column} FROM t_customer WHERE id = ?1"),
                    [&ana],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(held, None, "{what}: the {column} column");
            let migrated = s
                .history(&ana)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == "migrate")
                .unwrap();
            assert_eq!(
                migrated.payload["wrote"]["alias"],
                json!(null),
                "{what}: the migration's write"
            );
        }
    }

    /// A rename writes no value though the migration it shares with a
    /// backfill names it in `wrote`: `name`, written while not personal and
    /// renamed `alias`, personal, beside a backfill of `nick`, is kept by an
    /// erasure once a later version unmarks it, judged under the version that
    /// wrote it (ADR-0146 decision 2).
    #[test]
    fn a_rename_beside_a_backfill_writes_no_value_an_erasure_judges() {
        let v1 = SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }",
        );
        let renamed = SHOP_V1
            .replace(
                "name: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true, personal: true }",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [alias, nick, tier, size]",
            );
        let v2 = format!(
            "{renamed}migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: {{ name: alias }}\n  backfill:\n    Customer: {{ nick: '\"n\"' }}\n"
        );
        let v3 = renamed.replace(
            "alias: { type: string, optional: true, personal: true }",
            "alias: { type: string, optional: true }",
        );
        let lib = Library::load(&[("shop.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"name": "Ana"}),
        ));
        for (text, at) in [(&v2, "git:shop@2"), (&v3, "git:shop@3")] {
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"shop": text}, "source_ref": at}),
            ));
            created(&req(&mut s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(&mut s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{at}: {verdict:?} {report:#?}"
            );
        }
        let migrated = s
            .history(&ana)
            .unwrap()
            .into_iter()
            .find(|e| e.transition == "migrate")
            .expect("the backfill's migration");
        assert_eq!(migrated.payload["wrote"]["alias"], json!("Ana"));
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let w = s.snapshot().unwrap();
        let o = w.whole(&ana).unwrap().unwrap();
        assert_eq!(o.attr("alias"), Value::Text("Ana".into()));
    }

    /// `name` with a correction, so the log holds it as written, as sent and
    /// as a correction's record of what it replaced and wrote.
    fn shop_corrected(text: &str) -> String {
        text.replace(
            "      leave: { kind: external, from: [ACTIVE], to: GONE }\n",
            "      leave: { kind: external, from: [ACTIVE], to: GONE }\n      fix_name: { kind: internal, from: [ACTIVE], corrects: [name], required_inputs: [name], inputs: { reason: { type: string } } }\n",
        )
    }

    /// Publish each text in turn on a store holding `ana`, approved.
    fn published_in_turn(s: &mut Store, texts: &[&str]) {
        published_as(s, "shop", texts);
    }

    /// Every column of the store that holds a text, as `<table>.<column>`,
    /// whatever reads it: what an erasure must leave none of.
    fn stored(s: &Store, text: &str) -> Vec<String> {
        let names = |sql: &str, at: usize| -> Vec<String> {
            let mut q = s.conn().prepare(sql).unwrap();
            let rows = q.query_map([], |r| r.get::<_, String>(at)).unwrap();
            rows.map(Result::unwrap).collect()
        };
        let mut out = Vec::new();
        for t in names("SELECT name FROM sqlite_master WHERE type = 'table'", 0) {
            for c in names(&format!("PRAGMA table_info(\"{t}\")"), 1) {
                let n: i64 = s
                    .conn()
                    .query_row(
                        &format!(
                            "SELECT count(*) FROM \"{t}\" WHERE CAST(\"{c}\" AS TEXT) LIKE ?1"
                        ),
                        [format!("%{text}%")],
                        |r| r.get(0),
                    )
                    .unwrap();
                if n > 0 {
                    out.push(format!("{t}.{c}"));
                }
            }
        }
        out.sort();
        out
    }

    /// Each version of one module published in turn, as `published_in_turn`.
    fn published_as(s: &mut Store, module: &str, texts: &[&str]) {
        for (i, text) in texts.iter().enumerate() {
            let change = created(&req(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {module: text}, "source_ref": format!("git:{module}@{}", i + 2)}),
            ));
            created(&req(s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{i}: {verdict:?} {report:#?}"
            );
        }
    }

    /// Every copy of `name` an object's events hold, by part.
    fn copies(s: &Store, id: &str, name: &str) -> Vec<(String, Json)> {
        let mut out = Vec::new();
        for e in s.history(id).unwrap() {
            for part in [["wrote", name], ["inputs", name]] {
                let v = &e.payload[part[0]][part[1]];
                if !v.is_null() {
                    out.push((
                        format!("{} {}.{}", e.transition, part[0], part[1]),
                        v.clone(),
                    ));
                }
            }
            for half in ["replaced", "value"] {
                let v = &e.payload["corrected"][name][half];
                if !v.is_null() {
                    out.push((
                        format!("{} corrected.{name}.{half}", e.transition),
                        v.clone(),
                    ));
                }
            }
        }
        out
    }

    /// A value written while not personal, then renamed into an attribute
    /// the version marks personal, is personal now, and an erasure leaves
    /// none of it in an event written under its old name, as it leaves none
    /// in one the rename did not reach (ADR-0146 decision 2).
    #[test]
    fn an_erasure_reaches_a_value_renamed_into_a_personal_attribute() {
        let v1 = shop_corrected(&SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }",
        ));
        let v2 = shop_corrected(SHOP_V1)
            .replace(
                "name: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true, personal: true }",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [alias, nick, tier, size]",
            )
            .replace(
                "fix_name: { kind: internal, from: [ACTIVE], corrects: [name], required_inputs: [name]",
                "fix_name: { kind: internal, from: [ACTIVE], corrects: [alias], required_inputs: [alias]",
            )
            + "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: { name: alias }\n";
        let lib = Library::load(&[("shop.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"name": "Ana"}),
        ));
        created(&req(
            &mut s,
            "fix_name",
            (&ana, false),
            json!({"name": "Anna", "reason": "typo"}),
        ));
        published_in_turn(&mut s, &[&v2]);
        assert!(!copies(&s, &ana, "name").is_empty());
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(copies(&s, &ana, "name"), vec![]);
        assert_eq!(copies(&s, &ana, "alias"), vec![]);
    }

    /// A correction's record of a value personal under the version it was
    /// written under goes with what the event wrote, once a later version
    /// unmarked or dropped the attribute (ADR-0209 decision 2).
    #[test]
    fn an_erasure_reaches_a_correction_of_a_value_personal_when_written() {
        let v1 = shop_corrected(SHOP_V1);
        let unmarked = v1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }",
        );
        let dropped = v1
            .replace(
                "      name: { type: string, optional: true, personal: true }\n",
                "",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [nick, tier, size]",
            )
            .replace(
                "      fix_name: { kind: internal, from: [ACTIVE], corrects: [name], required_inputs: [name], inputs: { reason: { type: string } } }\n",
                "",
            );
        for (what, text) in [("unmarked", unmarked), ("dropped", dropped)] {
            let lib = Library::load(&[("shop.yaml".into(), v1.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"name": "Ana"}),
            ));
            created(&req(
                &mut s,
                "fix_name",
                (&ana, false),
                json!({"name": "Anna", "reason": "typo"}),
            ));
            published_in_turn(&mut s, &[&text]);
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            assert_eq!(copies(&s, &ana, "name"), vec![], "{what}");
        }
    }

    const BADGES: &str = r#"module: badges
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
      issue_badge:
        kind: internal
        from: [ACTIVE]
        effect:
          - create: { type: Badge, transition: issue, inputs: { holder_name: name, person: this } }
  Badge:
    description: A badge.
    tracking: record
    attributes:
      holder_name: { type: string, optional: true, personal: true }
      person: { reference: Person }
    states:
      ACTIVE: { category: live }
      VOID: { category: closed, final: true }
    transitions:
      issue:
        kind: initial
        to: ACTIVE
        required_inputs: [holder_name, person]
        effect:
          - create: { type: Card, transition: print, inputs: { text: inputs.holder_name, badge: this } }
      void: { kind: external, from: [ACTIVE], to: VOID }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Card:
    description: A printed card.
    tracking: record
    attributes:
      text: { type: string, optional: true, personal: true }
      badge: { reference: Badge }
    states:
      ACTIVE: { category: live }
      SHRED: { category: closed, final: true }
    transitions:
      print: { kind: initial, to: ACTIVE, required_inputs: [text, badge] }
      shred: { kind: external, from: [ACTIVE], to: SHRED }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;

    /// An erasure's walk reads each event's step as the version it was
    /// written under declared it, of the type its object was then: a step a
    /// later version removed, or a transition a move left behind under
    /// another name, still passed the erased value on when it ran, so the
    /// badge and the card it reached are cleared, each copy its events
    /// recorded among them, under the name it was written by where a later
    /// version renamed the attribute (`storage-schema.md` §9 step 12).
    #[test]
    fn an_erasure_walks_each_step_as_the_version_it_ran_under_declared_it() {
        let step = "        effect:\n          - create: { type: Card, transition: print, inputs: { text: inputs.holder_name, badge: this } }\n";
        let removed = BADGES.replace(step, "");
        let mut moved = BADGES.to_string();
        for (old, new) in [
            (
                "  Badge:\n    description: A badge.\n",
                "  Pass:\n    description: A pass.\n",
            ),
            (
                "      issue:\n        kind: initial\n",
                "      make:\n        kind: initial\n",
            ),
            (
                "{ type: Badge, transition: issue,",
                "{ type: Pass, transition: make,",
            ),
            (
                "      badge: { reference: Badge }\n",
                "      badge: { reference: Pass }\n",
            ),
        ] {
            assert_eq!(moved.matches(old).count(), 1, "{old}");
            moved = moved.replace(old, new);
        }
        moved.push_str("migration:\n  description: Badges are passes.\n  moved_types:\n    Badge: [ { to: Pass } ]\n");
        let mut renamed = BADGES.to_string();
        for (old, new) in [
            (
                "      text: { type: string, optional: true, personal: true }\n",
                "      label: { type: string, optional: true, personal: true }\n",
            ),
            (
                "inputs: { text: inputs.holder_name, badge: this }",
                "inputs: { label: inputs.holder_name, badge: this }",
            ),
            (
                "required_inputs: [text, badge]",
                "required_inputs: [label, badge]",
            ),
        ] {
            assert_eq!(renamed.matches(old).count(), 1, "{old}");
            renamed = renamed.replace(old, new);
        }
        renamed.push_str("migration:\n  description: A card's text is its label.\n  renamed_attributes:\n    Card: { text: label }\n");
        for (what, text, label) in [
            ("a step removed", removed, "text"),
            ("a type moved", moved, "text"),
            ("an attribute renamed", renamed, "label"),
        ] {
            let lib = Library::load(&[("badges.yaml".into(), BADGES.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let dana = created(&req(
                &mut s,
                "add",
                ("Person", true),
                json!({"name": "Dana Doe"}),
            ));
            created(&req(&mut s, "issue_badge", (&dana, false), json!({})));
            let w = s.snapshot().unwrap();
            let badge = w.of_type("Badge").unwrap()[0].id.clone();
            let card = w.of_type("Card").unwrap()[0].id.clone();
            drop(w);
            published_as(&mut s, "badges", &[&text]);
            created(&req(
                &mut s,
                "forget",
                (&dana, false),
                json!({"reason": "asked"}),
            ));
            let w = s.snapshot().unwrap();
            let b = w.whole(&badge).unwrap().unwrap();
            assert!(b.attr("holder_name").is_absent(), "{what}: the badge");
            let c = w.whole(&card).unwrap().unwrap();
            assert!(c.attr(label).is_absent(), "{what}: the card");
            drop(w);
            assert_eq!(copies(&s, &badge, "holder_name"), vec![], "{what}");
            assert_eq!(copies(&s, &card, "text"), vec![], "{what}");
            assert_eq!(copies(&s, &card, "label"), vec![], "{what}");
        }
    }

    /// An erasure's walk up reads each caller's step as the version its
    /// event was written under declared it: a desk's input that a later
    /// version no longer passes into the person's name still passed the
    /// erased value when the desk enrolled her, so it is redacted on the
    /// desk's event (`storage-schema.md` §9 step 3).
    #[test]
    fn an_erasure_walks_up_each_callers_step_as_its_version_declared_it() {
        let desk = r#"  Desk:
    description: A front desk.
    tracking: record
    attributes:
      label: { type: string, optional: true }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN }
      shut: { kind: external, from: [OPEN], to: SHUT }
      enrol:
        kind: internal
        from: [OPEN]
        inputs: { full_name: { type: string } }
        effect:
          - create: { type: Person, transition: add, inputs: { name: inputs.full_name } }
"#;
        let v1 = BADGES.replacen("  Badge:\n", &format!("{desk}  Badge:\n"), 1);
        let step = "inputs: { name: inputs.full_name } }";
        assert_eq!(v1.matches(step).count(), 1);
        let v2 = v1.replace(step, "inputs: { name: '\"anonymous\"' } }");
        let lib = Library::load(&[("badges.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let front = created(&req(&mut s, "open", ("Desk", true), json!({})));
        created(&req(
            &mut s,
            "enrol",
            (&front, false),
            json!({"full_name": "Dana Doe"}),
        ));
        let dana = s.snapshot().unwrap().of_type("Person").unwrap()[0]
            .id
            .clone();
        assert_eq!(copies(&s, &front, "full_name").len(), 1);
        published_as(&mut s, "badges", &[&v2]);
        created(&req(
            &mut s,
            "forget",
            (&dana, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(copies(&s, &front, "full_name"), vec![]);
    }

    /// The interval index too: a tracked personal enumeration's intervals
    /// are cleared by the version they were written under, whether a later
    /// version unmarked it, keeping its intervals, or retyped it, setting
    /// them aside as `tier__v1` (ADR-0146 decision 2, `storage-schema.md` §9
    /// step 9).
    #[test]
    fn an_erasure_clears_intervals_personal_under_the_version_they_were_written_under() {
        let v1 = SHOP_V1.replace(
            "tier: { type: Tier, optional: true }",
            "tier: { type: Tier, optional: true, personal: true }",
        );
        let unmarked = SHOP_V1.to_string();
        let retyped = SHOP_V1.replace(
            "tier: { type: Tier, optional: true }",
            "tier: { type: string, optional: true }",
        );
        // and where a version dropped it, or moved its object, giving it by
        // another name or none, and dropped the type it left
        let dropped = v1
            .replace(
                "      tier: { type: Tier, optional: true, personal: true }\n",
                "",
            )
            .replace("[name, nick, tier, size]", "[name, nick, size]");
        let moved = |gives: &str, text: &str| {
            text.replace("  Customer:\n", "  Client:\n")
                + &format!(
                    "migration:\n  description: A customer is a client.\n  moved_types:\n    Customer: [ {{ to: Client{gives} }} ]\n"
                )
        };
        let graded = v1
            .replace("      tier: {", "      grade: {")
            .replace("[name, nick, tier, size]", "[name, nick, grade, size]");
        let client = |text: &str| text.replace("  Customer:\n", "  Client:\n");
        for (what, texts, dimension) in [
            ("unmarked", vec![unmarked], "tier"),
            ("retyped", vec![retyped], "tier__v1"),
            ("dropped", vec![dropped.clone()], "tier"),
            ("moved", vec![moved("", &v1)], "tier"),
            ("moved and dropped", vec![moved("", &dropped)], "tier"),
            (
                "moved, then dropped",
                vec![moved("", &v1), client(&dropped)],
                "tier",
            ),
            (
                "moved and renamed",
                vec![moved(", attributes: { grade: tier }", &graded)],
                "tier",
            ),
            (
                "moved and renamed, as given",
                vec![moved(", attributes: { grade: tier }", &graded)],
                "grade",
            ),
        ] {
            let lib = Library::load(&[("shop.yaml".into(), v1.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"tier": "GOLD"}),
            ));
            let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
            published_as(&mut s, "shop", &texts);
            let held = |s: &Store| -> Vec<Option<String>> {
                let mut q = s
                    .conn()
                    .prepare(
                        "SELECT value FROM of_interval WHERE object_id = ?1 AND dimension = ?2",
                    )
                    .unwrap();
                q.query_map(crate::db::params![ana, dimension], |r| r.get(0))
                    .unwrap()
                    .map(Result::unwrap)
                    .collect()
            };
            assert!(
                held(&s).iter().any(Option::is_some),
                "{what}: a value before the erasure"
            );
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            assert!(
                !held(&s).is_empty() && held(&s).iter().all(Option::is_none),
                "{what}: {:?}",
                held(&s)
            );
        }
        // and by the publish that marks it, moving the customer erased
        // before to another type and name
        let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let of = ["GOLD", "SILVER"].map(|tier| {
            let given = json!({"tier": tier});
            created(&req(&mut s, "join", ("Customer", true), given))
        });
        let forget = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&of[0], false), forget));
        let text = moved(", attributes: { grade: tier }", &graded);
        published_as(&mut s, "shop", &[&text]);
        let held: Vec<(String, String)> = s
            .conn()
            .prepare("SELECT object_id, value FROM of_interval WHERE value IN ('GOLD', 'SILVER')")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(held, vec![(of[1].clone(), "SILVER".to_string()); 2]);
        // a value given after the unmarking stays, and the one before it,
        // personal then, is cleared, though the current value is not erased
        let lib = Library::load(&[("shop.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let bo = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"tier": "GOLD"}),
        ));
        let v2 = SHOP_V1.replace(
            "      leave: { kind: external, from: [ACTIVE], to: GONE }",
            "      leave: { kind: external, from: [ACTIVE], to: GONE }\n      retier: { kind: internal, from: [ACTIVE], required_inputs: [tier] }",
        );
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"shop": v2}, "source_ref": "git:shop@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        s.now += 60;
        created(&req(
            &mut s,
            "retier",
            (&bo, false),
            json!({"tier": "SILVER"}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&bo, false),
            json!({"reason": "asked"}),
        ));
        let mut q = s
            .conn()
            .prepare("SELECT value FROM of_interval WHERE object_id = ?1 AND dimension = 'tier' ORDER BY entered_at")
            .unwrap();
        let values: Vec<Option<String>> = q
            .query_map([&bo], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(values, vec![None, Some("SILVER".to_string())]);
    }

    /// A shelf whose book's `notes` is the derived end of an opposite pair,
    /// beside a cover, a stored reference (issue #59).
    const SHELF_ENDS: &str = r#"module: shelf
categories: [live]
types:
  Book:
    description: A book.
    tracking: record
    attributes:
      title: { type: string }
      cover: { reference: Note, optional: true }
      notes: { reference: "Note[]", opposite: book }
    states:
      ON_SHELF: { description: On the shelf., category: live }
      GONE: { description: Given away., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON_SHELF, required_inputs: [title], description: Adds a book. }
      set_cover: { kind: internal, from: ON_SHELF, required_inputs: [cover], description: Sets its cover. }
      give: { kind: external, from: ON_SHELF, to: GONE, description: Gives it away. }
  Note:
    description: A note on a book.
    tracking: record
    attributes:
      book: { reference: Book, opposite: notes }
      text: { type: string }
    states:
      KEPT: { description: Kept., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: KEPT, required_inputs: [book, text], description: Adds a note. }
      drop: { kind: external, from: KEPT, to: DROPPED, description: Drops it. }
"#;

    /// The shelf's next version as issue #59 gives it: the book's cover and
    /// its notes, the derived end of an opposite pair, renamed together.
    fn shelf_ends_renamed() -> String {
        let mut renamed = SHELF_ENDS.to_string();
        for (old, new) in [
            (
                "      cover: { reference: Note, optional: true }\n",
                "      cover_note: { reference: Note, optional: true }\n",
            ),
            (
                "      notes: { reference: \"Note[]\", opposite: book }\n",
                "      margin_notes: { reference: \"Note[]\", opposite: book }\n",
            ),
            ("required_inputs: [cover]", "required_inputs: [cover_note]"),
            (
                "      book: { reference: Book, opposite: notes }\n",
                "      book: { reference: Book, opposite: margin_notes }\n",
            ),
        ] {
            assert_eq!(renamed.matches(old).count(), 1, "{old}");
            renamed = renamed.replace(old, new);
        }
        renamed.push_str("migration:\n  description: A book's cover is its cover note, its notes its margin notes.\n  renamed_attributes:\n    Book: { cover: cover_note, notes: margin_notes }\n");
        renamed
    }

    /// Every table, index and schema the store's database holds, as its
    /// catalog lists them: what a dry run must leave as it was.
    fn catalog_of(s: &Store) -> Vec<String> {
        let sql = if s.conn().backend() == crate::db::Backend::Postgres {
            "SELECT 'schema ' || nspname FROM pg_namespace WHERE nspname LIKE 'of_dry%' \
             UNION ALL SELECT type || ' ' || name FROM sqlite_master ORDER BY 1"
        } else {
            "SELECT type || ' ' || name || ' ' || coalesce(sql, '') FROM sqlite_master ORDER BY 1"
        };
        let mut q = s.conn().prepare(sql).unwrap();
        q.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// A dry run runs the approval's table changes on an empty copy of the
    /// tables they touch: one the database refuses, as it refused 0.12.0's
    /// rename of a derived end, planted back, is a fatal finding naming the
    /// statement, so the submit is refused before its approval can fault; the
    /// same version without it is accepted; and the store's tables, indexes
    /// and schemas are as they were (issue #59, ADR-0248 decision 1).
    #[test]
    fn a_dry_run_refuses_a_table_change_the_database_refuses() {
        let lib = Library::load(&[("shelf.yaml".into(), SHELF_ENDS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let book = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Dune"}),
        ));
        created(&req(
            &mut s,
            "add",
            ("Note", true),
            json!({"book": book, "text": "A note."}),
        ));
        let was = catalog_of(&s);
        crate::store::PLANTED_DERIVED_END_RENAME.with(|c| c.set(true));
        let (change, planted) = drafted_on(&mut s, "shelf", &shelf_ends_renamed());
        let submitted = req(&mut s, "submit", (&change, false), json!({}));
        crate::store::PLANTED_DERIVED_END_RENAME.with(|c| c.set(false));
        assert!(!planted.accepted);
        let finding = planted
            .findings
            .iter()
            .find(|f| f.code == "table_change:Book")
            .unwrap_or_else(|| panic!("{:#?}", planted.findings));
        assert_eq!(finding.severity, Severity::Fatal);
        assert!(
            finding.message.contains("RENAME COLUMN") || finding.message.contains("no such column"),
            "{}",
            finding.message
        );
        assert_eq!(submitted, refused("dry_run_clean"));
        assert_eq!(catalog_of(&s), was);
        let (_, clean) = drafted_on(&mut s, "shelf", &shelf_ends_renamed());
        assert!(clean.accepted, "{:#?}", clean.findings);
        assert!(
            !clean
                .findings
                .iter()
                .any(|f| f.code.starts_with("table_change")),
            "{:#?}",
            clean.findings
        );
        assert_eq!(catalog_of(&s), was);
        assert_eq!(s.lib.version, 1);
    }

    /// The copy takes a version's types in batches, each with its own
    /// tables: a table the store holds where the approval would make its
    /// rebuild of the fortieth type, in the second batch, is refused naming
    /// that type, and the version without it is accepted (ADR-0248 decision
    /// 1).
    #[test]
    fn a_dry_runs_copy_takes_every_batch_of_types() {
        let module_of = |n: usize, renamed: bool| {
            let mut m = String::from("module: big\ncategories: [live, closed]\ntypes:\n");
            for i in 0..n {
                let a = if renamed { "b" } else { "a" };
                m.push_str(&format!("  T{i}:\n    description: Type {i}.\n    tracking: record\n    attributes:\n      {a}: {{ type: string }}\n    states:\n      OPEN: {{ category: live }}\n      DONE: {{ category: closed, final: true }}\n    transitions:\n      make: {{ kind: initial, to: OPEN, required_inputs: [{a}] }}\n      finish: {{ kind: external, from: OPEN, to: DONE }}\n"));
            }
            if renamed {
                m.push_str("migration:\n  description: Each a is b.\n  renamed_attributes:\n");
                for i in 0..n {
                    m.push_str(&format!("    T{i}: {{ a: b }}\n"));
                }
            }
            m
        };
        let module = |renamed: bool| module_of(40, renamed);
        let lib = Library::load(&[("big.yaml".into(), module(false))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        // a renamed column changes its type's table, which the approval
        // rebuilds after renaming the column
        let next = module(true);
        s.conn()
            .execute_batch("CREATE TABLE t_t9__rebuild (planted INTEGER);")
            .unwrap();
        let (_, report) = drafted_on(&mut s, "big", &next);
        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"table_change:T9"), "{codes:?}");
        s.conn().execute_batch("DROP TABLE t_t9__rebuild;").unwrap();
        let (_, report) = drafted_on(&mut s, "big", &next);
        assert!(report.accepted, "{:#?}", report.findings);
        // on PostgreSQL every batch's locks count: the forty types take more
        // than the first twenty of them, in a batch alone
        if s.conn().backend() == crate::db::Backend::Postgres {
            let need = |s: &mut Store, text: &str| -> i64 {
                crate::store::LOCK_CAPACITY.with(|c| c.set(Some(1)));
                let (_, report) = drafted_on(s, "big", text);
                crate::store::LOCK_CAPACITY.with(|c| c.set(None));
                report
                    .findings
                    .iter()
                    .find(|f| f.code == "table_change_locks")
                    .and_then(|f| f.message.split("take about ").nth(1))
                    .and_then(|r| r.split(' ').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or_else(|| panic!("{:#?}", report.findings))
            };
            let mut twenty = module(false);
            for i in 0..20 {
                twenty = twenty.replacen(&format!("  T{i}:\n    description: Type {i}.\n    tracking: record\n    attributes:\n      a: {{ type: string }}\n"), &format!("  T{i}:\n    description: Type {i}.\n    tracking: record\n    attributes:\n      a: {{ type: string }}\n      c: {{ type: string, optional: true }}\n"), 1);
            }
            let (all, part) = (need(&mut s, &next), need(&mut s, &twenty));
            assert!(all > part, "{all} for 40 types, {part} for 20");
        }
    }

    /// On PostgreSQL the locks the copy's batches take, summed, are the
    /// approval's lock need, judged against the lock table the server's
    /// settings size: past it a notice naming the setting to raise, which
    /// refuses nothing, and nothing within it; on SQLite, which has no such
    /// table, nothing (ADR-0248 decision 2).
    #[test]
    fn a_dry_run_judges_the_approvals_lock_need() {
        let lib = Library::load(&[("shelf.yaml".into(), SHELF_ENDS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let postgres = s.conn().backend() == crate::db::Backend::Postgres;
        let with_capacity = |s: &mut Store, capacity: Option<i64>| {
            crate::store::LOCK_CAPACITY.with(|c| c.set(capacity));
            let (_, report) = drafted_on(s, "shelf", &shelf_ends_renamed());
            crate::store::LOCK_CAPACITY.with(|c| c.set(None));
            report
        };
        let lock = |r: &PublishReport| {
            r.findings
                .iter()
                .find(|f| f.code == "table_change_locks")
                .cloned()
        };
        let tiny = with_capacity(&mut s, Some(1));
        assert!(tiny.accepted, "{:#?}", tiny.findings);
        if !postgres {
            assert!(lock(&tiny).is_none(), "{:#?}", tiny.findings);
            return;
        }
        let notice = lock(&tiny).unwrap_or_else(|| panic!("{:#?}", tiny.findings));
        assert_eq!(notice.severity, Severity::Notice);
        assert!(
            notice.message.contains("max_locks_per_transaction"),
            "{}",
            notice.message
        );
        let need: i64 = notice
            .message
            .split("take about ")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{}", notice.message));
        assert!(need > 1);
        // one lock short is past it, and as many as it takes is not
        let short = with_capacity(&mut s, Some(need - 1));
        assert!(
            short.accepted && lock(&short).is_some_and(|f| f.severity == Severity::Notice),
            "{:#?}",
            short.findings
        );
        let room = with_capacity(&mut s, Some(need));
        assert!(
            room.accepted && lock(&room).is_none(),
            "{:#?}",
            room.findings
        );
    }

    /// A version renaming a derived end, which has no column, beside another
    /// renamed column of its type applies (issue #59); every value, its
    /// intervals, its write index and the objects' histories read alike
    /// after it, under the new names.
    #[test]
    fn a_derived_ends_rename_beside_another_renamed_column_applies() {
        let mut renamed = SHELF_ENDS.to_string();
        for (old, new) in [
            (
                "      cover: { reference: Note, optional: true }\n",
                "      cover_note: { reference: Note, optional: true }\n",
            ),
            (
                "      notes: { reference: \"Note[]\", opposite: book }\n",
                "      margin_notes: { reference: \"Note[]\", opposite: book }\n",
            ),
            ("required_inputs: [cover]", "required_inputs: [cover_note]"),
            (
                "      book: { reference: Book, opposite: notes }\n",
                "      book: { reference: Book, opposite: margin_notes }\n",
            ),
        ] {
            assert_eq!(renamed.matches(old).count(), 1, "{old}");
            renamed = renamed.replace(old, new);
        }
        renamed.push_str("migration:\n  description: A book's cover is its cover note, its notes its margin notes.\n  renamed_attributes:\n    Book: { cover: cover_note, notes: margin_notes }\n");
        let lib = Library::load(&[("shelf.yaml".into(), SHELF_ENDS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let book = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Dune"}),
        ));
        let note = created(&req(
            &mut s,
            "add",
            ("Note", true),
            json!({"book": book, "text": "A note."}),
        ));
        created(&req(
            &mut s,
            "set_cover",
            (&book, false),
            json!({"cover": note}),
        ));
        let read = |s: &Store| {
            let w = s.snapshot().unwrap();
            let b = w.whole(&book).unwrap().unwrap();
            let n = w.whole(&note).unwrap().unwrap();
            (
                b.attrs.clone(),
                b.held_parts().unwrap().clone(),
                n.attrs.clone(),
                n.held_parts().unwrap().clone(),
                s.history(&book).unwrap(),
                s.history(&note).unwrap(),
            )
        };
        let (b_was, bp_was, n_was, np_was, bh_was, nh_was) = read(&s);
        assert!(bp_was.spans.contains_key("cover") && bp_was.writes.contains_key("cover"));
        published_as(&mut s, "shelf", &[&renamed]);
        assert_eq!(s.lib.version, 2);
        let (b_now, bp_now, n_now, np_now, bh_now, nh_now) = read(&s);
        assert_eq!(b_now.get("cover_note"), b_was.get("cover"));
        assert_eq!(b_now.get("title"), b_was.get("title"));
        assert!(!b_now.contains_key("cover"));
        // the end, which the note's `book` stores, read under its new name
        {
            let w = s.snapshot().unwrap();
            let end = crate::eval::Evaluator::new(&w, w.lib.type_("Book"), Some(&book))
                .eval(&crate::expr::parse("margin_notes").unwrap())
                .unwrap();
            assert_eq!(end, Value::Set(vec![Value::Object(note.clone())]));
        }
        assert_eq!(bp_now.spans.get("cover_note"), bp_was.spans.get("cover"));
        assert_eq!(bp_now.writes.get("cover_note"), bp_was.writes.get("cover"));
        assert!(!bp_now.spans.contains_key("cover") && !bp_now.writes.contains_key("cover"));
        assert_eq!(bp_now.spans.get("state"), bp_was.spans.get("state"));
        assert_eq!((n_now, np_now), (n_was, np_was));
        // the rename writes nothing of its own: each history is as it was
        assert_eq!(bh_now, bh_was);
        assert_eq!(nh_now, nh_was);
    }

    /// An order whose lines are the derived end of a composite pair, which
    /// each transition of a line writes on the order, and whose sign-off
    /// is fresh while neither its price nor its lines changed since; and a
    /// memo with an attribute of the lines' name (issue #59).
    const ORDER_LINES: &str = r#"module: desk
categories: [live]
types:
  Order:
    description: An order, signed off before it is closed.
    tracking: record
    attributes:
      price: { type: int }
      signed_at: { type: event, optional: true }
      lines:
        reference: "Line[]"
        aggregation: composite
        opposite: order
        description: Its lines.
        survives: [close]
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    conditions:
      fresh:
        description: It is signed off, and neither its price nor its lines changed since.
        expression: signed_at is not null and not changed_since([price, lines], signed_at)
        remedy: delegable
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [price], description: Opens an order. }
      add_line:
        kind: internal
        from: OPEN
        description: Adds a line.
        inputs:
          text: { type: string, description: The line's text. }
        effect:
          - create: { type: Line, transition: add, inputs: { order: this, text: inputs.text } }
      sign:
        kind: internal
        from: OPEN
        description: Signs the order off as it stands.
        effect:
          - assign: { location: signed_at, expr: this_event }
      close:
        kind: external
        from: OPEN
        to: DONE
        description: Closes a signed-off order.
        guards:
          fresh: deny
  Line:
    description: A line of an order.
    tracking: record
    attributes:
      order: { reference: Order, opposite: lines }
      text: { type: string }
    states:
      LIVE: { description: Live., category: live }
      GONE: { description: Gone., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LIVE, only_via: [Order.add_line], required_inputs: [order, text], description: Adds a line. }
      edit: { kind: internal, from: LIVE, required_inputs: [text], description: Edits the line. }
      drop: { kind: external, from: LIVE, to: GONE, description: Drops the line. }
  Memo:
    description: A memo, its lines a count.
    tracking: record
    attributes:
      lines: { type: int }
    states:
      FILED: { description: Filed., category: live }
      BINNED: { description: Binned., category: closed, final: true }
    transitions:
      file: { kind: initial, to: FILED, required_inputs: [lines], description: Files a memo. }
      bin: { kind: external, from: FILED, to: BINNED, description: Bins it. }
"#;

    /// A composite end's rename carries its write-index rows, which each
    /// transition of a part writes on its whole and `changed_since` reads,
    /// renamed alone, which leaves its type's table as it was, and beside a
    /// renamed column (issue #59): a line edited after the
    /// sign-off keeps the order's `close` refused after the publish, as it
    /// was before it, and another type's attribute of the old name keeps
    /// its own.
    #[test]
    fn a_derived_ends_rename_carries_its_write_index() {
        let mut alone = ORDER_LINES.to_string();
        for (old, new) in [
            (
                "      lines:\n        reference: \"Line[]\"\n",
                "      items:\n        reference: \"Line[]\"\n",
            ),
            (
                "changed_since([price, lines]",
                "changed_since([price, items]",
            ),
            (
                "      order: { reference: Order, opposite: lines }\n",
                "      order: { reference: Order, opposite: items }\n",
            ),
        ] {
            assert_eq!(alone.matches(old).count(), 1, "{old}");
            alone = alone.replace(old, new);
        }
        let mut beside = alone.clone();
        for (old, new) in [
            (
                "      price: { type: int }\n",
                "      amount: { type: int }\n",
            ),
            (
                "changed_since([price, items]",
                "changed_since([amount, items]",
            ),
            ("required_inputs: [price]", "required_inputs: [amount]"),
        ] {
            assert_eq!(beside.matches(old).count(), 1, "{old}");
            beside = beside.replace(old, new);
        }
        alone.push_str("migration:\n  description: An order's lines are its items.\n  renamed_attributes:\n    Order: { lines: items }\n");
        beside.push_str("migration:\n  description: An order's lines are its items, its price its amount.\n  renamed_attributes:\n    Order: { lines: items, price: amount }\n");
        for (what, text) in [("alone", alone), ("beside a renamed column", beside)] {
            let lib = Library::load(&[("desk.yaml".into(), ORDER_LINES.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let order = created(&req(&mut s, "open", ("Order", true), json!({"price": 10})));
            let memo = created(&req(&mut s, "file", ("Memo", true), json!({"lines": 3})));
            let Verdict::Satisfied { created: made, .. } =
                req(&mut s, "add_line", (&order, false), json!({"text": "a"}))
            else {
                panic!("{what}: add_line");
            };
            let line = made[0].clone();
            created(&req(&mut s, "sign", (&order, false), json!({})));
            created(&req(&mut s, "edit", (&line, false), json!({"text": "b"})));
            let writes = |s: &Store, id: &str| {
                s.snapshot()
                    .unwrap()
                    .whole(id)
                    .unwrap()
                    .unwrap()
                    .held_parts()
                    .unwrap()
                    .writes
                    .clone()
            };
            let stale =
                |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "fresh");
            let was = writes(&s, &order);
            let memo_was = writes(&s, &memo);
            assert!(was.contains_key("lines"), "{what}: {was:?}");
            let before = req(&mut s, "close", (&order, false), json!({}));
            assert!(stale(&before), "{what}: before the publish, {before:?}");
            published_as(&mut s, "desk", &[&text]);
            let now = writes(&s, &order);
            assert_eq!(now.get("items"), was.get("lines"), "{what}: {now:?}");
            assert!(!now.contains_key("lines"), "{what}: {now:?}");
            assert_eq!(writes(&s, &memo), memo_was, "{what}: the memo");
            let after = req(&mut s, "close", (&order, false), json!({}));
            assert!(stale(&after), "{what}: after the publish, {after:?}");
        }
    }

    /// A card whose title is a column and whose tags are a stored set, a
    /// table of their own, its sign-off fresh while neither changed since;
    /// and a memo with a column of the tags' name.
    const CARD_TAGS: &str = r#"module: cards
categories: [live]
types:
  Card:
    description: A card, signed off before it is closed.
    tracking: record
    attributes:
      title: { type: string }
      tags: { type: "string[]", optional: true }
      signed_at: { type: event, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    conditions:
      fresh:
        description: It is signed off, and neither its title nor its tags changed since.
        expression: signed_at is not null and not changed_since([title, tags], signed_at)
        remedy: delegable
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title], description: Opens a card. }
      retitle: { kind: internal, from: OPEN, required_inputs: [title], description: Retitles it. }
      tag: { kind: internal, from: OPEN, required_inputs: [tags], description: Sets its tags. }
      sign:
        kind: internal
        from: OPEN
        description: Signs the card off as it stands.
        effect:
          - assign: { location: signed_at, expr: this_event }
      close:
        kind: external
        from: OPEN
        to: DONE
        description: Closes a signed-off card.
        guards:
          fresh: deny
  Memo:
    description: A memo, its tags a count.
    tracking: record
    attributes:
      tags: { type: int }
    states:
      FILED: { description: Filed., category: live }
      BINNED: { description: Binned., category: closed, final: true }
    transitions:
      file: { kind: initial, to: FILED, required_inputs: [tags], description: Files a memo. }
      bin: { kind: external, from: FILED, to: BINNED, description: Bins it. }
"#;

    /// `CARD_TAGS` with the card's title renamed its heading, its tags
    /// renamed its keywords, or both, by the migration it ends with.
    fn cards_renamed(title: bool, tags: bool) -> String {
        let mut text = CARD_TAGS.to_string();
        let mut swaps = Vec::new();
        let mut renames = Vec::new();
        if title {
            swaps.extend([
                (
                    "      title: { type: string }\n",
                    "      heading: { type: string }\n",
                ),
                ("changed_since([title,", "changed_since([heading,"),
                (
                    "required_inputs: [title], description: Opens",
                    "required_inputs: [heading], description: Opens",
                ),
                (
                    "required_inputs: [title], description: Retitles",
                    "required_inputs: [heading], description: Retitles",
                ),
            ]);
            renames.push("title: heading");
        }
        if tags {
            swaps.extend([
                (
                    "      tags: { type: \"string[]\", optional: true }\n",
                    "      keywords: { type: \"string[]\", optional: true }\n",
                ),
                (" tags], signed_at)", " keywords], signed_at)"),
                (
                    "required_inputs: [tags], description: Sets",
                    "required_inputs: [keywords], description: Sets",
                ),
            ]);
            renames.push("tags: keywords");
        }
        for (old, new) in swaps {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            text = text.replace(old, new);
        }
        format!(
            "{text}migration:\n  description: A card's attributes renamed.\n  renamed_attributes:\n    Card: {{ {} }}\n",
            renames.join(", ")
        )
    }

    /// The upgrade to 0.13.0 carries the write index a rename of a stored
    /// set, or of an end without a column, left under its old name at 0.12.0
    /// and before, each stale row planted here as those publishes left it
    /// (ADR-0246). A card tagged after its sign-off, its tags renamed
    /// keywords and then labels, has its row carried through both, and its
    /// `close` refused again. A row of the old name beside a later write of
    /// the new is dropped. A later version's attribute of the old name, and
    /// a memo's column of it, keep their own rows. An order's composite end
    /// renamed alone has its row carried too.
    #[test]
    fn the_upgrade_to_0_13_0_carries_the_write_index_a_rename_left() {
        let rows = |s: &Store, id: &str| -> BTreeMap<String, i64> {
            s.snapshot()
                .unwrap()
                .whole(id)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .writes
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect()
        };
        // a row as a publish of 0.12.0 left it, under the old name
        let plant = |s: &Store, id: &str, now: &str, was: &str| {
            let moved = s
                .conn()
                .execute(
                    "UPDATE of_attribute_write SET attribute = ?3 WHERE object_id = ?1 AND attribute = ?2",
                    crate::db::params![id, now, was],
                )
                .unwrap();
            assert_eq!(moved, 1, "{id}: {now}");
        };
        let upgraded = |s: &Store| {
            let tx = s.conn().unchecked_transaction().unwrap();
            crate::release::renamed_write_index(&tx, 0).unwrap();
            tx.commit().unwrap();
        };
        let stale =
            |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "fresh");
        // the card's tags under the name given, without a migration
        let named = |name: &str| -> String {
            let mut text = CARD_TAGS.to_string();
            for (old, new) in [
                (
                    "      tags: { type: \"string[]\", optional: true }\n".to_string(),
                    format!("      {name}: {{ type: \"string[]\", optional: true }}\n"),
                ),
                (
                    " tags], signed_at)".to_string(),
                    format!(" {name}], signed_at)"),
                ),
                (
                    "required_inputs: [tags], description: Sets".to_string(),
                    format!("required_inputs: [{name}], description: Sets"),
                ),
            ] {
                assert_eq!(text.matches(&old).count(), 1, "{old}");
                text = text.replace(&old, &new);
            }
            text
        };
        let keywords = format!(
            "{}migration:\n  description: Tags are keywords.\n  renamed_attributes:\n    Card: {{ tags: keywords }}\n",
            named("keywords")
        );
        let labels = format!(
            "{}migration:\n  description: Keywords are labels.\n  renamed_attributes:\n    Card: {{ keywords: labels }}\n",
            named("labels")
        );
        // the old name declared again, with a transition writing it
        let mut again = named("labels");
        for (old, new) in [
            (
                "      labels: { type: \"string[]\", optional: true }\n",
                "      labels: { type: \"string[]\", optional: true }\n      tags: { type: \"string[]\", optional: true }\n",
            ),
            (
                "      sign:\n",
                "      retag: { kind: internal, from: OPEN, required_inputs: [tags], description: Sets its other tags. }\n      sign:\n",
            ),
        ] {
            assert_eq!(again.matches(old).count(), 1, "{old}");
            again = again.replace(old, new);
        }
        let lib = Library::load(&[("cards.yaml".into(), CARD_TAGS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let card = created(&req(
            &mut s,
            "open",
            ("Card", true),
            json!({"title": "Plan"}),
        ));
        created(&req(&mut s, "sign", (&card, false), json!({})));
        created(&req(
            &mut s,
            "tag",
            (&card, false),
            json!({"tags": ["urgent"]}),
        ));
        let later = created(&req(
            &mut s,
            "open",
            ("Card", true),
            json!({"title": "Later"}),
        ));
        created(&req(&mut s, "tag", (&later, false), json!({"tags": ["a"]})));
        let memo = created(&req(&mut s, "file", ("Memo", true), json!({"tags": 3})));
        let tagged = rows(&s, &card)["tags"];
        let memo_was = rows(&s, &memo);
        assert!(memo_was.contains_key("tags"), "{memo_was:?}");
        published_as(&mut s, "cards", &[&keywords]);
        plant(&s, &card, "keywords", "tags");
        plant(&s, &later, "keywords", "tags");
        // a write under the new name after the rename, beside the stale row
        created(&req(
            &mut s,
            "tag",
            (&later, false),
            json!({"keywords": ["b"]}),
        ));
        let rewritten = rows(&s, &later)["keywords"];
        assert!(rewritten > tagged, "{rewritten} {tagged}");
        let left = rows(&s, &later)["tags"];
        published_as(&mut s, "cards", &[&labels, &again]);
        // which 0.12.0 left where a version declared the first name again
        for (id, at) in [(&card, tagged), (&later, left)] {
            s.conn()
                .execute(
                    "INSERT INTO of_attribute_write (object_id, attribute, position) VALUES (?1, 'tags', ?2)",
                    crate::db::params![id, at],
                )
                .unwrap();
        }
        let fresh = created(&req(
            &mut s,
            "open",
            ("Card", true),
            json!({"title": "Fresh"}),
        ));
        created(&req(
            &mut s,
            "retag",
            (&fresh, false),
            json!({"tags": ["x"]}),
        ));
        let retagged = rows(&s, &fresh)["tags"];
        // as 0.12.0 left them: the card's row under the first name, the
        // later card's stale row beside its carried one
        assert_eq!(rows(&s, &card).get("tags"), Some(&tagged));
        assert_eq!(rows(&s, &later).get("labels"), Some(&rewritten));
        assert!(rows(&s, &later).contains_key("tags"));
        upgraded(&s);
        let card_now = rows(&s, &card);
        assert_eq!(card_now.get("labels"), Some(&tagged), "{card_now:?}");
        assert!(
            !card_now.contains_key("tags") && !card_now.contains_key("keywords"),
            "{card_now:?}"
        );
        let later_now = rows(&s, &later);
        assert_eq!(later_now.get("labels"), Some(&rewritten), "{later_now:?}");
        assert!(
            !later_now.contains_key("tags") && !later_now.contains_key("keywords"),
            "{later_now:?}"
        );
        assert_eq!(
            rows(&s, &fresh).get("tags"),
            Some(&retagged),
            "the old name declared again"
        );
        assert_eq!(
            rows(&s, &memo),
            memo_was,
            "the memo's column of the old name"
        );
        let close = req(&mut s, "close", (&card, false), json!({}));
        assert!(stale(&close), "after the upgrade, {close:?}");
        // an order's composite end, renamed alone
        let mut items = ORDER_LINES.to_string();
        for (old, new) in [
            (
                "      lines:\n        reference: \"Line[]\"\n",
                "      items:\n        reference: \"Line[]\"\n",
            ),
            (
                "changed_since([price, lines]",
                "changed_since([price, items]",
            ),
            (
                "      order: { reference: Order, opposite: lines }\n",
                "      order: { reference: Order, opposite: items }\n",
            ),
        ] {
            assert_eq!(items.matches(old).count(), 1, "{old}");
            items = items.replace(old, new);
        }
        items.push_str("migration:\n  description: An order's lines are its items.\n  renamed_attributes:\n    Order: { lines: items }\n");
        let lib = Library::load(&[("desk.yaml".into(), ORDER_LINES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let order = created(&req(&mut s, "open", ("Order", true), json!({"price": 10})));
        let Verdict::Satisfied { created: made, .. } =
            req(&mut s, "add_line", (&order, false), json!({"text": "a"}))
        else {
            panic!("add_line");
        };
        created(&req(&mut s, "sign", (&order, false), json!({})));
        created(&req(
            &mut s,
            "edit",
            (&made[0], false),
            json!({"text": "b"}),
        ));
        let edited = rows(&s, &order)["lines"];
        published_as(&mut s, "desk", &[&items]);
        plant(&s, &order, "items", "lines");
        upgraded(&s);
        let order_now = rows(&s, &order);
        assert_eq!(order_now.get("items"), Some(&edited), "{order_now:?}");
        assert!(!order_now.contains_key("lines"), "{order_now:?}");
        let close = req(&mut s, "close", (&order, false), json!({}));
        assert!(stale(&close), "the order after the upgrade, {close:?}");
    }

    /// A stored set's rename carries its write-index rows under its new
    /// name, as a column's and a derived end's are, renamed alone and
    /// beside a renamed column (`storage-schema.md` §10): a card tagged
    /// after its sign-off keeps its `close` refused after the publish, as
    /// it was before it, its tags carried and no interval made of them, a
    /// set being untracked (DESIGN.md §5.2), and another type's attribute
    /// of the old name keeps its own.
    #[test]
    fn a_stored_sets_rename_carries_its_write_index() {
        for (what, title) in [("alone", false), ("beside a renamed column", true)] {
            let lib = Library::load(&[("cards.yaml".into(), CARD_TAGS.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let card = created(&req(
                &mut s,
                "open",
                ("Card", true),
                json!({"title": "Plan"}),
            ));
            let memo = created(&req(&mut s, "file", ("Memo", true), json!({"tags": 3})));
            created(&req(&mut s, "sign", (&card, false), json!({})));
            created(&req(
                &mut s,
                "tag",
                (&card, false),
                json!({"tags": ["urgent", "q3"]}),
            ));
            let read = |s: &Store, id: &str| {
                let w = s.snapshot().unwrap();
                let o = w.whole(id).unwrap().unwrap();
                (o.attrs.clone(), o.held_parts().unwrap().clone())
            };
            let stale =
                |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "fresh");
            let (was, parts_was) = read(&s, &card);
            let memo_was = read(&s, &memo);
            let history_was = s.history(&card).unwrap();
            assert!(
                parts_was.writes.contains_key("tags"),
                "{what}: {parts_was:?}"
            );
            assert!(
                !parts_was.spans.contains_key("tags"),
                "{what}: {parts_was:?}"
            );
            let before = req(&mut s, "close", (&card, false), json!({}));
            assert!(stale(&before), "{what}: before the publish, {before:?}");
            published_as(&mut s, "cards", &[&cards_renamed(title, true)]);
            assert_eq!(s.lib.version, 2, "{what}");
            let (now, parts_now) = read(&s, &card);
            assert_eq!(now.get("keywords"), was.get("tags"), "{what}: {now:?}");
            assert!(!now.contains_key("tags"), "{what}: {now:?}");
            assert_eq!(
                parts_now.writes.get("keywords"),
                parts_was.writes.get("tags"),
                "{what}: {parts_now:?}"
            );
            assert!(
                !parts_now.writes.contains_key("tags"),
                "{what}: {parts_now:?}"
            );
            let heading = if title { "heading" } else { "title" };
            assert_eq!(
                parts_now.writes.get(heading),
                parts_was.writes.get("title"),
                "{what}: {parts_now:?}"
            );
            assert_eq!(parts_now.spans, parts_was.spans, "{what}");
            assert_eq!(read(&s, &memo), memo_was, "{what}: the memo");
            // the rename writes nothing of its own
            assert_eq!(s.history(&card).unwrap(), history_was, "{what}");
            let after = req(&mut s, "close", (&card, false), json!({}));
            assert!(stale(&after), "{what}: after the publish, {after:?}");
        }
    }

    /// `ORDER_LINES` with the order's lines renamed its items.
    fn order_lines_renamed() -> String {
        let mut text = ORDER_LINES.to_string();
        for (old, new) in [
            (
                "      lines:\n        reference: \"Line[]\"\n",
                "      items:\n        reference: \"Line[]\"\n",
            ),
            (
                "changed_since([price, lines]",
                "changed_since([price, items]",
            ),
            (
                "      order: { reference: Order, opposite: lines }\n",
                "      order: { reference: Order, opposite: items }\n",
            ),
        ] {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            text = text.replace(old, new);
        }
        text + "migration:\n  description: An order's lines are its items.\n  renamed_attributes:\n    Order: { lines: items }\n"
    }

    /// The kinds of attribute a rename is tried on, each read by its
    /// type's guard `fresh`: a card's title, a column; its tags, a stored
    /// set; and an order's lines, a composite derived end.
    const RENAMED_KINDS: [&str; 3] = ["a column", "a stored set", "a derived end"];

    /// A store at version 1 of the module a kind of rename is tried on,
    /// and the object it changes after its sign-off: a card retitled, a
    /// card tagged, or an order a line of which was edited.
    fn signed_then_changed(kind: &str) -> (Store, String) {
        let (file, text) = if kind == "a derived end" {
            ("desk.yaml", ORDER_LINES)
        } else {
            ("cards.yaml", CARD_TAGS)
        };
        let lib = Library::load(&[(file.into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        if kind == "a derived end" {
            let order = created(&req(&mut s, "open", ("Order", true), json!({"price": 10})));
            let Verdict::Satisfied { created: made, .. } =
                req(&mut s, "add_line", (&order, false), json!({"text": "a"}))
            else {
                panic!("add_line");
            };
            created(&req(&mut s, "sign", (&order, false), json!({})));
            created(&req(
                &mut s,
                "edit",
                (&made[0], false),
                json!({"text": "b"}),
            ));
            return (s, order);
        }
        let card = created(&req(
            &mut s,
            "open",
            ("Card", true),
            json!({"title": "Plan"}),
        ));
        created(&req(&mut s, "sign", (&card, false), json!({})));
        let (xn, inputs) = if kind == "a column" {
            ("retitle", json!({"title": "Plan B"}))
        } else {
            ("tag", json!({"tags": ["urgent"]}))
        };
        created(&req(&mut s, xn, (&card, false), inputs));
        (s, card)
    }

    /// A kind's next version, its module and the type it changes: what the
    /// kind reads renamed, or its name kept, and, where `invariant` says,
    /// a new invariant reading `changed_since` of it.
    fn renaming(kind: &str, rename: bool, invariant: bool) -> (&'static str, String, &'static str) {
        let (module, tn, mut text, read) = match (kind, rename) {
            ("a column", true) => ("cards", "Card", cards_renamed(true, false), "heading"),
            ("a column", false) => ("cards", "Card", CARD_TAGS.to_string(), "title"),
            ("a stored set", true) => ("cards", "Card", cards_renamed(false, true), "keywords"),
            ("a stored set", false) => ("cards", "Card", CARD_TAGS.to_string(), "tags"),
            (_, true) => ("desk", "Order", order_lines_renamed(), "items"),
            (_, false) => ("desk", "Order", ORDER_LINES.to_string(), "lines"),
        };
        if invariant {
            let at = "    conditions:\n";
            assert_eq!(text.matches(at).count(), 1, "{kind}");
            text = text.replace(
                at,
                &format!(
                    "    invariants:\n      unchanged_since_signed:\n        description: Nothing it reads changed after its sign-off.\n        expression: signed_at is null or not changed_since([{read}], signed_at)\n{at}"
                ),
            );
        }
        (module, text, tn)
    }

    /// A change of the text drafted and dry run, its id and its report.
    fn drafted_on(s: &mut Store, module: &str, text: &str) -> (String, PublishReport) {
        let change = created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {module: text}, "source_ref": format!("git:{module}@next")}),
        ));
        let report = run_on(s, &change, module, text);
        (change, report)
    }

    /// The change submitted and approved, the approval's verdict.
    fn submitted_and_approved(s: &mut Store, change: &str) -> (Verdict, Option<PublishReport>) {
        created(&req(s, "submit", (change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(change)
            .unwrap()
            .unwrap()
            .version;
        approve(s, change, v)
    }

    /// The dry run carries a rename's write index as its approval does,
    /// for each kind of attribute: an object changed after its sign-off,
    /// whose `close` its guard refuses, is reported gaining and losing
    /// nothing, and the approval leaves `close` refused (`storage-schema.md`
    /// §10, issue #59).
    #[test]
    fn a_dry_run_reads_a_renamed_attributes_writes_as_its_approval_leaves_them() {
        let stale =
            |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "fresh");
        for kind in RENAMED_KINDS {
            let (mut s, id) = signed_then_changed(kind);
            let (module, text, _) = renaming(kind, true, false);
            let before = req(&mut s, "close", (&id, false), json!({}));
            assert!(stale(&before), "{kind}: before the publish, {before:?}");
            let (change, report) = drafted_on(&mut s, module, &text);
            let offers: Vec<&str> = report
                .findings
                .iter()
                .map(|f| f.code.as_str())
                .filter(|c| c.starts_with("gained:") || c.starts_with("lost:"))
                .collect();
            assert!(
                report.accepted && offers.is_empty(),
                "{kind}: {offers:?} {:#?}",
                report.findings
            );
            let (verdict, report) = submitted_and_approved(&mut s, &change);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{kind}: {verdict:?} {report:#?}"
            );
            let after = req(&mut s, "close", (&id, false), json!({}));
            assert!(stale(&after), "{kind}: after the publish, {after:?}");
        }
    }

    /// A version marking a text `not_blank` over a store holding one blank:
    /// the invariant it generates is a new invariant, the object holding the
    /// blank text a decision, so the change is not submitted and installs
    /// no violation nobody admitted, and an object holding a text is not
    /// named (ADR-0257 decision 3, ADR-0146).
    #[test]
    fn a_version_marking_a_text_not_blank_decides_each_blank_one_held() {
        const NOTES: &str = r#"
module: notes
categories: [live, closed]
types:
  Note:
    attributes:
      text: { type: string }
    states:
      KEPT: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
      drop: { kind: external, from: [KEPT], to: GONE }
"#;
        let lib = Library::load(&[("notes.yaml".into(), NOTES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let blank = created(&req(&mut s, "write", ("Note", true), json!({"text": "  "})));
        created(&req(&mut s, "write", ("Note", true), json!({"text": "a"})));
        let marked = NOTES.replace(
            "text: { type: string }",
            "text: { type: string, not_blank: true }",
        );
        let (change, report) = drafted_on(&mut s, "notes", &marked);
        assert_eq!(
            ids(&report, "invariant:Note.text_not_blank"),
            vec![blank],
            "{:#?}",
            report.findings
        );
        assert!(!report.accepted, "{:#?}", report.findings);
        // so the change is not submitted, its dry run unclean
        let v = req(&mut s, "submit", (&change, false), json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "dry_run_clean"),
            "{v:?}"
        );
    }

    /// A new invariant reading `changed_since` of a renamed attribute is
    /// judged on the writes the rename carries, for each kind of attribute:
    /// an object changed after its sign-off is a decision, as it is where
    /// the version keeps the name, and the approval is refused
    /// `decision_unresolved` (ADR-0146).
    #[test]
    fn a_new_invariant_over_a_renamed_attribute_reads_its_writes() {
        for kind in RENAMED_KINDS {
            for rename in [false, true] {
                let what = format!("{kind}, renamed {rename}");
                let (mut s, id) = signed_then_changed(kind);
                let (module, text, tn) = renaming(kind, rename, true);
                let (change, report) = drafted_on(&mut s, module, &text);
                assert_eq!(
                    ids(&report, &format!("invariant:{tn}.unchanged_since_signed")),
                    vec![id.clone()],
                    "{what}: {:#?}",
                    report.findings
                );
                assert!(!report.accepted, "{what}");
                let (verdict, _) = submitted_and_approved(&mut s, &change);
                assert_eq!(verdict, refused("decision_unresolved"), "{what}");
                assert_eq!(s.lib.version, 1, "{what}");
            }
        }
    }

    /// A memo whose name a later version removes.
    const MEMO_NAMED: &str = r#"module: memos
categories: [live]
types:
  Memo:
    description: A memo, signed off as it stands.
    tracking: record
    attributes:
      name: { type: string, optional: true }
      signed_at: { type: event, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, description: Opens a memo. }
      sign:
        kind: internal
        from: OPEN
        description: Signs it off as it stands.
        effect:
          - assign: { location: signed_at, expr: this_event }
      name_it: { kind: internal, from: OPEN, required_inputs: [name], description: Names it. }
      close: { kind: external, from: OPEN, to: DONE, description: Closes it. }
"#;

    /// A rename naming an attribute the installed version lacks renames
    /// nothing, its write index included, in the dry run as in the
    /// approval (ADR-0230 decision 2): a memo named after its sign-off, its
    /// name then removed, keeps that write under the old name, so a new
    /// invariant reading the new name holds in both.
    #[test]
    fn a_rename_of_an_attribute_the_installed_version_lacks_carries_no_write_index() {
        let lib = Library::load(&[("memos.yaml".into(), MEMO_NAMED.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let memo = created(&req(&mut s, "open", ("Memo", true), json!({})));
        created(&req(&mut s, "sign", (&memo, false), json!({})));
        created(&req(
            &mut s,
            "name_it",
            (&memo, false),
            json!({"name": "x"}),
        ));
        let mut dropped = MEMO_NAMED.to_string();
        for line in [
            "      name: { type: string, optional: true }\n",
            "      name_it: { kind: internal, from: OPEN, required_inputs: [name], description: Names it. }\n",
        ] {
            assert_eq!(dropped.matches(line).count(), 1, "{line}");
            dropped = dropped.replace(line, "");
        }
        published_as(&mut s, "memos", &[&dropped]);
        let writes = |s: &Store| {
            s.snapshot()
                .unwrap()
                .whole(&memo)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .writes
                .clone()
        };
        let was = writes(&s);
        assert!(was.contains_key("name"), "{was:?}");
        let mut aliased = dropped.clone();
        for (old, new) in [
            (
                "      signed_at: {",
                "      alias: { type: string, optional: true }\n      signed_at: {",
            ),
            (
                "    transitions:\n",
                "    invariants:\n      unchanged_since_signed:\n        description: Nothing named it after its sign-off.\n        expression: signed_at is null or not changed_since([alias], signed_at)\n    transitions:\n",
            ),
        ] {
            assert_eq!(aliased.matches(old).count(), 1, "{old}");
            aliased = aliased.replace(old, new);
        }
        aliased.push_str("migration:\n  description: A memo's name is its alias.\n  renamed_attributes:\n    Memo: { name: alias }\n");
        let (change, report) = drafted_on(&mut s, "memos", &aliased);
        assert!(
            notice(
                &report,
                "migration_not_applicable:renamed_attributes:Memo.name"
            ) && report.accepted,
            "{:#?}",
            report.findings
        );
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        assert_eq!(writes(&s), was);
        let after = req(&mut s, "close", (&memo, false), json!({}));
        assert!(matches!(after, Verdict::Satisfied { .. }), "{after:?}");
    }

    /// A shelf whose books are bound in a format, which the next version
    /// renames a binding (issue #58).
    const FORMAT_SHELF: &str = r#"module: shelf
categories: [live]
enumerations:
  Format: [HARDCOVER, PAPERBACK]
types:
  Book:
    description: A book.
    tracking: record
    attributes:
      title: { type: string }
      format: { type: Format }
      formats: { type: "Format[]", optional: true }
    states:
      ON_SHELF: { description: On the shelf., category: live }
      GONE: { description: Given away., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON_SHELF, required_inputs: [title, format], optional_inputs: [formats], description: Adds a book. }
      give: { kind: external, from: ON_SHELF, to: GONE, description: Gives it away. }
"#;

    /// The shelf with its format renamed a binding of `members`, an
    /// invariant reading the new name in a book's value and its intervals,
    /// which a book holding a member under the old name in either fails,
    /// and `migration`'s entries.
    fn bound_shelf(members: &str, migration: &str) -> String {
        let mut text = FORMAT_SHELF.to_string();
        for (old, new) in [
            ("  Format: [HARDCOVER, PAPERBACK]\n", format!("  Binding: [{members}]\n")),
            ("      format: { type: Format }\n", "      format: { type: Binding }\n".into()),
            ("      formats: { type: \"Format[]\", optional: true }\n", "      formats: { type: \"Binding[]\", optional: true }\n".into()),
            (
                "    transitions:\n",
                "    invariants:\n      bound: { description: A book is hard bound but Emma., expression: '(format == Binding.HARDCOVER and count(i in this.intervals(format) where i.value == Binding.HARDCOVER) > 0) or title == \"Emma\"' }\n    transitions:\n".into(),
            ),
        ] {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            text = text.replace(old, &new);
        }
        text.push_str(&format!(
            "migration:\n  description: A format is a binding.\n{migration}"
        ));
        text
    }

    const RENAMING: &str = "  renamed_enumerations:\n    Format: Binding\n";

    fn member(enumeration: &str, member: &str) -> Value {
        Value::Member {
            enumeration: enumeration.into(),
            member: member.into(),
        }
    }

    /// A store of the shelf holding Dune, hard bound and in both formats,
    /// and Emma, a paperback.
    fn format_shelf() -> (Store, String, String) {
        let lib = Library::load(&[("shelf.yaml".into(), FORMAT_SHELF.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let dune = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Dune", "format": "HARDCOVER", "formats": ["HARDCOVER", "PAPERBACK"]}),
        ));
        let emma = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Emma", "format": "PAPERBACK"}),
        ));
        (s, dune, emma)
    }

    /// What a book holds and has held: its values, its intervals, its write
    /// index and its history.
    #[allow(clippy::type_complexity)]
    fn book_as_held(
        s: &Store,
        id: &str,
    ) -> (
        BTreeMap<String, Value>,
        BTreeMap<crate::world::Name, Vec<crate::world::Span>>,
        BTreeMap<crate::world::Name, i64>,
        Vec<crate::store::Event>,
    ) {
        let w = s.snapshot().unwrap();
        let o = w.whole(id).unwrap().unwrap();
        let parts = o.held_parts().unwrap();
        (
            o.attrs.clone(),
            parts.spans.clone(),
            parts.writes.clone(),
            s.history(id).unwrap(),
        )
    }

    /// A version renaming an enumeration carries every attribute typed by
    /// it, a set of it among them: each value and each interval as it was,
    /// its member kept under the new name, no write and no event of its own,
    /// and an invariant reading the new name holding over each object in
    /// the dry run, as it would not over a member left under the old name
    /// (ADR-0247 decision 1, issue #58).
    #[test]
    fn a_version_renaming_an_enumeration_keeps_every_value_and_interval() {
        let (mut s, dune, emma) = format_shelf();
        let was: Vec<_> = [&dune, &emma].iter().map(|b| book_as_held(&s, b)).collect();
        let (change, report) = drafted_on(
            &mut s,
            "shelf",
            &bound_shelf("HARDCOVER, PAPERBACK", RENAMING),
        );
        assert!(report.accepted, "{:#?}", report.findings);
        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        for code in &codes {
            assert!(
                !code.starts_with("check:migration")
                    && !code.starts_with("type_changed:")
                    && !code.starts_with("required_absent:")
                    && !code.starts_with("invariant:"),
                "{codes:?}"
            );
        }
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        assert_eq!(s.lib.version, 2);
        let renaming = crate::model::Migration {
            renamed_enumerations: vec![("Format".into(), "Binding".into())],
            ..Default::default()
        };
        for (id, (attrs, spans, writes, history)) in [&dune, &emma].into_iter().zip(was) {
            let (attrs_now, spans_now, writes_now, history_now) = book_as_held(&s, id);
            let renamed: BTreeMap<String, Value> = attrs
                .into_iter()
                .map(|(a, v)| (a, renamed_member(&renaming, v)))
                .collect();
            assert_eq!(attrs_now, renamed, "{id}");
            let spans: BTreeMap<_, Vec<crate::world::Span>> = spans
                .into_iter()
                .map(|(d, rows)| {
                    let rows = rows
                        .into_iter()
                        .map(|mut sp| {
                            sp.value = renamed_member(&renaming, sp.value);
                            sp
                        })
                        .collect();
                    (d, rows)
                })
                .collect();
            assert_eq!(spans_now, spans, "{id}");
            assert_eq!(writes_now, writes, "{id}");
            assert_eq!(history_now, history, "{id}: no migration of its own");
        }
        let (dune_now, ..) = book_as_held(&s, &dune);
        assert_eq!(dune_now["format"], member("Binding", "HARDCOVER"));
        assert_eq!(
            dune_now["formats"],
            Value::Set(vec![
                member("Binding", "HARDCOVER"),
                member("Binding", "PAPERBACK")
            ])
        );
        let after = req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Emma", "format": "PAPERBACK"}),
        );
        assert!(matches!(after, Verdict::Satisfied { .. }), "{after:?}");
    }

    /// A member the renamed enumeration drops is mapped under its new name,
    /// renames applying first; with no mapping, the objects holding it are
    /// refused, named under the new name. A book holding none of it, which
    /// no mapping reaches, keeps its value and its intervals through the
    /// table's rebuild (ADR-0247 decision 1).
    #[test]
    fn a_renamed_enumerations_dropped_member_is_mapped_under_its_new_name() {
        let (mut s, dune, emma) = format_shelf();
        let kim = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Kim", "format": "HARDCOVER"}),
        ));
        let kim_was = book_as_held(&s, &kim);
        let (_, unmapped) = drafted_on(&mut s, "shelf", &bound_shelf("HARDCOVER", RENAMING));
        assert!(!unmapped.accepted);
        let mut refused = ids(&unmapped, "removed_member:Binding.PAPERBACK");
        refused.sort();
        let mut both = vec![dune.clone(), emma.clone()];
        both.sort();
        assert_eq!(refused, both, "{:#?}", unmapped.findings);
        let mapped =
            format!("{RENAMING}  removed_members:\n    Binding: {{ PAPERBACK: HARDCOVER }}\n");
        let (change, report) = drafted_on(&mut s, "shelf", &bound_shelf("HARDCOVER", &mapped));
        assert!(report.accepted, "{:#?}", report.findings);
        let mut mapped_ids = ids(&report, "mapping:removed_members:Binding.PAPERBACK");
        mapped_ids.sort();
        assert_eq!(mapped_ids, both);
        assert!(!notice(
            &report,
            "migration_not_applicable:removed_members:Binding.PAPERBACK"
        ));
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let (dune_now, ..) = book_as_held(&s, &dune);
        let (emma_now, ..) = book_as_held(&s, &emma);
        assert_eq!(
            dune_now["formats"],
            Value::Set(vec![member("Binding", "HARDCOVER")])
        );
        assert_eq!(emma_now["format"], member("Binding", "HARDCOVER"));
        let kim_now = book_as_held(&s, &kim);
        assert_eq!(kim_now.0["format"], member("Binding", "HARDCOVER"));
        let renamed_spans: Vec<crate::world::Span> = kim_was.1["format"]
            .iter()
            .cloned()
            .map(|mut sp| {
                sp.value = member("Binding", "HARDCOVER");
                sp
            })
            .collect();
        assert_eq!(kim_now.1["format"], renamed_spans);
        assert_eq!(kim_now.3, kim_was.3, "no migration of its own");
        // each migration wrote what its mapping changed, and not a member
        // only renamed with its enumeration
        let wrote = |id: &str| {
            let history = s.history(id).unwrap();
            let last = history.last().unwrap();
            assert_eq!(last.transition, "migrate", "{id}");
            last.payload["wrote"]
                .as_object()
                .map(|w| w.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        assert_eq!(wrote(&dune), vec!["formats".to_string()]);
        assert_eq!(wrote(&emma), vec!["format".to_string()]);
    }

    /// One source serves a store that took the rename: the entry renames
    /// nothing, a notice, and every value stays as it is (ADR-0230 decision
    /// 2, ADR-0247 decision 1).
    #[test]
    fn an_enumeration_rename_over_a_store_that_took_it_renames_nothing() {
        let (mut s, dune, _) = format_shelf();
        let v2 = bound_shelf("HARDCOVER, PAPERBACK", RENAMING);
        published_as(&mut s, "shelf", &[&v2]);
        let was = book_as_held(&s, &dune);
        let v3 = v2.replace(
            "description: A book.\n",
            "description: A book of the shelf.\n",
        );
        let (change, report) = drafted_on(&mut s, "shelf", &v3);
        assert!(
            report.accepted
                && notice(
                    &report,
                    "migration_not_applicable:renamed_enumerations:Format"
                ),
            "{:#?}",
            report.findings
        );
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let now = book_as_held(&s, &dune);
        assert_eq!((now.0, now.1, now.2), (was.0, was.1, was.2));
    }

    /// An approval of a rename that fails installs nothing: the version, each
    /// value, interval and event as before, and the same change, once the
    /// fault is gone, applied (PRD F2, ADR-0247 decision 1).
    #[test]
    fn a_failed_enumeration_rename_installs_nothing() {
        let (mut s, dune, emma) = format_shelf();
        let was: Vec<_> = [&dune, &emma].iter().map(|b| book_as_held(&s, b)).collect();
        // the member dropped changes the table's check, so the approval
        // rebuilds it, into a copy the store already holds
        let mapped =
            format!("{RENAMING}  removed_members:\n    Binding: {{ PAPERBACK: HARDCOVER }}\n");
        let (change, report) = drafted_on(&mut s, "shelf", &bound_shelf("HARDCOVER", &mapped));
        assert!(report.accepted, "{:#?}", report.findings);
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        s.conn()
            .execute_batch("CREATE TABLE t_book__rebuild (planted INTEGER);")
            .unwrap();
        assert!(s.publish(OPERATOR, &change, v).is_err());
        assert_eq!(s.lib.version, 1);
        for (id, held) in [&dune, &emma].into_iter().zip(&was) {
            assert_eq!(&book_as_held(&s, id), held, "{id}");
        }
        s.conn()
            .execute_batch("DROP TABLE t_book__rebuild;")
            .unwrap();
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let (emma_now, ..) = book_as_held(&s, &emma);
        assert_eq!(emma_now["format"], member("Binding", "HARDCOVER"));
    }

    /// The catalog's genre, bound in a format, which the next version moves
    /// to a category and renames a binding (issue #58).
    const FORMAT_CATALOG: &str = r#"module: catalog
categories: [live]
enumerations:
  Format: [HARDCOVER, PAPERBACK]
types:
  Genre:
    description: A genre.
    tracking: record
    attributes:
      name: { type: string }
      format: { type: Format, optional: true }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [format], description: Adds a genre. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
"#;

    /// A move gives an attribute of a renamed enumeration from the old
    /// one's value by its member, and carries one of its name alike
    /// (ADR-0247 decision 1, issue #58).
    #[test]
    fn a_move_gives_a_renamed_enumerations_value_by_its_member() {
        let lib = Library::load(&[("catalog.yaml".into(), FORMAT_CATALOG.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let genre = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Fiction", "format": "PAPERBACK"}),
        ));
        let mut v2 = FORMAT_CATALOG.to_string();
        for (old, new) in [
            (
                "  Format: [HARDCOVER, PAPERBACK]\n",
                "  Binding: [HARDCOVER, PAPERBACK]\n",
            ),
            (
                "  Genre:\n    description: A genre.\n",
                "  Category:\n    description: A category.\n",
            ),
            (
                "      format: { type: Format, optional: true }\n",
                "      format: { type: Binding, optional: true }\n      binding: { type: Binding, optional: true }\n",
            ),
            (
                "optional_inputs: [format]",
                "optional_inputs: [format, binding]",
            ),
        ] {
            assert_eq!(v2.matches(old).count(), 1, "{old}");
            v2 = v2.replace(old, new);
        }
        v2.push_str("migration:\n  description: A genre is a category, its format a binding.\n  renamed_enumerations:\n    Format: Binding\n  moved_types:\n    Genre:\n      - to: Category\n        attributes: { binding: format }\n");
        let (change, report) = drafted_on(&mut s, "catalog", &v2);
        assert!(report.accepted, "{:#?}", report.findings);
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        let moved = w.whole(&genre).unwrap().unwrap();
        assert_eq!(moved.type_, "Category");
        assert_eq!(moved.attr("binding"), member("Binding", "PAPERBACK"));
        assert_eq!(moved.attr("format"), member("Binding", "PAPERBACK"));
    }

    /// A reference renamed in the version that moves its referent's type
    /// is carried, as one keeping its name follows the move, and a referent
    /// landing in a type the renamed reference does not take is refused,
    /// `moved_reference` (ADR-0247 decision 2, ADR-0229 decision 5, issue
    /// #58).
    #[test]
    fn a_reference_renamed_as_its_referents_type_moves_is_carried() {
        let lib = Library::load(&[
            ("catalog.yaml".into(), GENRE_CATALOG.into()),
            ("shelf.yaml".into(), GENRE_SHELF.into()),
        ])
        .unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let fiction = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Fiction"}),
        ));
        let verse = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Verse"}),
        ));
        let dune = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Dune", "genre": fiction}),
        ));
        let odes = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Odes", "genre": verse}),
        ));
        let category = GENRE_CATALOG.replace(
            "  Genre:\n    description: A genre.\n",
            "  Category:\n    description: A category.\n",
        );
        let mut shelf = GENRE_SHELF.to_string();
        for (old, new) in [
            (
                "imports: { catalog: [Genre] }",
                "imports: { catalog: [Category] }",
            ),
            (
                "      genre: { reference: Genre }\n",
                "      category: { reference: Category }\n",
            ),
            (
                "required_inputs: [title, genre]",
                "required_inputs: [title, category]",
            ),
        ] {
            assert_eq!(shelf.matches(old).count(), 1, "{old}");
            shelf = shelf.replace(old, new);
        }
        shelf.push_str("migration:\n  description: A book's genre is its category.\n  renamed_attributes:\n    Book: { genre: category }\n");
        let draft = |s: &mut Store, catalog: &str| {
            let change = created(&req(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"catalog": catalog, "shelf": shelf}, "source_ref": "git:shelf@2"}),
            ));
            let w = s.snapshot().unwrap();
            let source = [
                ("catalog".to_string(), catalog.to_string()),
                ("shelf".to_string(), shelf.clone()),
            ];
            let report = dry_run(
                &w,
                &Draft {
                    change_id: Some(&change),
                    source: &source,
                    source_ref: Some("git:shelf@2"),
                    source_digest: None,
                    actor: OPERATOR,
                },
            )
            .unwrap();
            (change, report)
        };
        // a split whose verse lands in a topic, which the category does not take
        let topic = category.split("types:\n").nth(1).unwrap().replace(
            "  Category:\n    description: A category.\n",
            "  Topic:\n    description: A topic.\n",
        );
        let split = format!(
            "{category}{topic}migration:\n  description: A genre is a category, or verse a topic.\n  moved_types:\n    Genre:\n      - to: Category\n        where: 'name == \"Fiction\"'\n      - to: Topic\n        where: 'name != \"Fiction\"'\n"
        );
        let (_, report) = draft(&mut s, &split);
        assert!(!report.accepted);
        assert_eq!(
            ids(&report, "moved_reference:Book.category"),
            vec![odes.clone()],
            "{:#?}",
            report.findings
        );
        let moving = format!(
            "{category}migration:\n  description: A genre is a category.\n  moved_types:\n    Genre:\n      - to: Category\n"
        );
        let (change, report) = draft(&mut s, &moving);
        assert!(report.accepted, "{:#?}", report.findings);
        let (verdict, report) = submitted_and_approved(&mut s, &change);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        for (book, genre) in [(&dune, &fiction), (&odes, &verse)] {
            let b = w.whole(book).unwrap().unwrap();
            assert_eq!(b.attr("category"), Value::Object(genre.clone()), "{book}");
            assert!(b.attr("genre").is_absent());
            assert_eq!(w.whole(genre).unwrap().unwrap().type_, "Category");
        }
    }

    /// A genre's event's names after a version merging genres into
    /// categories, which renames a category's alias in the same version,
    /// and a later version renaming a category's name: the move renames
    /// none of the genre's names, its object taking its target's by name,
    /// and the later rename reaches it as a category (issue #62, ADR-0250).
    #[test]
    fn an_events_renamed_names_follow_its_object_through_a_move() {
        const CATALOG: &str = r#"module: catalog
categories: [live]
types:
  Genre:
    description: A genre.
    tracking: record
    attributes:
      name: { type: string }
      alias: { type: string, optional: true }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [alias], description: Adds a genre. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
  Category:
    description: A category.
    tracking: record
    attributes:
      name: { type: string }
      alias: { type: string, optional: true }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [alias], description: Adds a category. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
"#;
        let lib = Library::load(&[("catalog.yaml".into(), CATALOG.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let genre = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Ada", "alias": "A"}),
        ));
        let category = created(&req(
            &mut s,
            "add",
            ("Category", true),
            json!({"name": "Bo", "alias": "B"}),
        ));
        let category_only = CATALOG.split("  Category:\n").nth(1).unwrap();
        let header = CATALOG.split("  Genre:\n").next().unwrap();
        let merged = format!(
            "{header}  Category:\n{}",
            category_only
                .replace(
                    "      alias: { type: string, optional: true }\n",
                    "      nickname: { type: string, optional: true }\n"
                )
                .replace("optional_inputs: [alias]", "optional_inputs: [nickname]")
        ) + "migration:\n  description: A genre is a category, an alias a nickname.\n  renamed_attributes:\n    Category: { alias: nickname }\n  moved_types:\n    Genre:\n      - to: Category\n";
        published_as(&mut s, "catalog", &[&merged]);
        let titled = merged
            .split("migration:\n")
            .next()
            .unwrap()
            .replace(
                "      name: { type: string }\n",
                "      title: { type: string }\n",
            )
            .replace("required_inputs: [name]", "required_inputs: [title]")
            + "migration:\n  description: A name is a title.\n  renamed_attributes:\n    Category: { name: title }\n";
        published_as(&mut s, "catalog", &[&titled]);
        assert_eq!(s.lib.version, 3);
        let w = s.snapshot().unwrap();
        let mut then = w.types_then();
        let renamed = |then: &mut crate::world::TypesThen<'_, '_>, id: &str| {
            let first = &s.history(id).unwrap()[0];
            then.renamed(id, first.declaration_version, &first.payload)
                .unwrap()
        };
        // the genre's alias is no category's alias: the merge took none of
        // its names, and the later rename of the name reaches it
        assert_eq!(
            renamed(&mut then, &genre),
            BTreeMap::from([("name".to_string(), "title".to_string())])
        );
        // the category's own alias was renamed beside the merge
        assert_eq!(
            renamed(&mut then, &category),
            BTreeMap::from([
                ("alias".to_string(), "nickname".to_string()),
                ("name".to_string(), "title".to_string())
            ])
        );
    }

    /// Two modules of a version, the catalog moving its genre to a
    /// category and the shelf's book referencing it there (issue #60).
    const GENRE_CATALOG: &str = r#"module: catalog
categories: [live]
types:
  Genre:
    description: A genre.
    tracking: record
    attributes:
      name: { type: string }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], description: Adds a genre. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
"#;
    const GENRE_SHELF: &str = r#"module: shelf
imports: { catalog: [Genre] }
categories: [live]
types:
  Book:
    description: A book.
    tracking: record
    attributes:
      title: { type: string }
      genre: { reference: Genre }
    states:
      ON_SHELF: { description: On the shelf., category: live }
      GONE: { description: Given away., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON_SHELF, required_inputs: [title, genre], description: Adds a book. }
      give: { kind: external, from: ON_SHELF, to: GONE, description: Gives it away. }
"#;

    /// A reference to a type another module of the version moves is no
    /// change of type: the publish's report gives no `check:migration`
    /// notice for it, as none is given where one module holds both, and the
    /// approval carries its value to the moved object (issue #60,
    /// `flow-format.md` §4.16).
    #[test]
    fn a_reference_to_a_type_another_module_moves_is_no_change_of_type() {
        let mut catalog = GENRE_CATALOG.replace(
            "  Genre:\n    description: A genre.\n",
            "  Category:\n    description: A category.\n",
        );
        assert_ne!(catalog, GENRE_CATALOG);
        catalog.push_str("migration:\n  description: A genre is a category.\n  moved_types:\n    Genre:\n      - to: Category\n");
        let mut shelf = GENRE_SHELF.to_string();
        for (old, new) in [
            (
                "imports: { catalog: [Genre] }",
                "imports: { catalog: [Category] }",
            ),
            (
                "genre: { reference: Genre }",
                "genre: { reference: Category }",
            ),
        ] {
            assert_eq!(shelf.matches(old).count(), 1, "{old}");
            shelf = shelf.replace(old, new);
        }
        let lib = Library::load(&[
            ("catalog.yaml".into(), GENRE_CATALOG.into()),
            ("shelf.yaml".into(), GENRE_SHELF.into()),
        ])
        .unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let genre = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Fiction"}),
        ));
        let book = created(&req(
            &mut s,
            "add",
            ("Book", true),
            json!({"title": "Dune", "genre": genre}),
        ));
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"catalog": catalog, "shelf": shelf}, "source_ref": "git:shelf@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let codes: Vec<&str> = report
            .as_ref()
            .unwrap()
            .findings
            .iter()
            .map(|f| f.code.as_str())
            .collect();
        assert!(!codes.contains(&"check:migration"), "{codes:?}");
        assert!(
            codes.contains(&"mapping:moved_types:Genre.Category"),
            "{codes:?}"
        );
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&book).unwrap().unwrap().attr("genre"),
            Value::Object(genre.clone())
        );
        assert_eq!(w.whole(&genre).unwrap().unwrap().type_, "Category");
    }

    /// The type an object was of under each version, as a read answers it
    /// beside the version (ADR-0244): through a chain of moves, `Genre` to
    /// `Category` to `Topic`, and after a version moving nothing, whose
    /// migration names no move, so only the versions before it say where
    /// the object came from.
    #[test]
    fn a_read_names_the_type_an_object_was_of_under_each_version() {
        let lib = Library::load(&[("catalog.yaml".into(), GENRE_CATALOG.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let genre = created(&req(
            &mut s,
            "add",
            ("Genre", true),
            json!({"name": "Fiction"}),
        ));
        let named = |from: &str, to: &str, text: &str| {
            let head = format!("  {from}:\n    description: A {}.\n", from.to_lowercase());
            assert_eq!(text.matches(&head).count(), 1, "{head}");
            text.replace(
                &head,
                &format!("  {to}:\n    description: A {}.\n", to.to_lowercase()),
            )
        };
        let category = named("Genre", "Category", GENRE_CATALOG);
        let topic = named("Category", "Topic", &category);
        let quiet = topic.replace(
            "    description: A topic.\n",
            "    description: A topic of books.\n",
        );
        let versions = [
            format!(
                "{category}migration:\n  description: A genre is a category.\n  moved_types:\n    Genre:\n      - to: Category\n"
            ),
            format!(
                "{topic}migration:\n  description: A category is a topic.\n  moved_types:\n    Category:\n      - to: Topic\n"
            ),
            quiet,
        ];
        for text in &versions {
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"catalog": text}, "source_ref": "git:catalog@2"}),
            ));
            created(&req(&mut s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(&mut s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{verdict:?} {report:#?}"
            );
        }
        let w = s.snapshot().unwrap();
        assert_eq!(w.lib.version, 4);
        assert!(w.lib.migration.moved_types.is_empty());
        assert_eq!(w.whole(&genre).unwrap().unwrap().type_, "Topic");
        let mut then = w.types_then();
        let each: Vec<String> = (1..=4).map(|v| then.of(&genre, v).unwrap()).collect();
        assert_eq!(each, ["Genre", "Category", "Topic", "Topic"]);
        // an object no version moved is of its type under every version
        let fresh = {
            drop(then);
            drop(w);
            created(&req(
                &mut s,
                "add",
                ("Topic", true),
                json!({"name": "Poetry"}),
            ))
        };
        let w = s.snapshot().unwrap();
        let mut then = w.types_then();
        assert_eq!(then.of(&fresh, 1).unwrap(), "Topic");
        assert_eq!(then.of(&fresh, 4).unwrap(), "Topic");
    }

    /// A personal attribute renamed by one version and unmarked by the
    /// next is still erased from objects whose value was written before the
    /// rename, its name taken back through the rename (ADR-0146 decision 2).
    #[test]
    fn an_erasure_follows_a_personal_attribute_through_its_renames() {
        let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"name": "Ana"}),
        ));
        let renamed = SHOP_V1
            .replace(
                "name: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true, personal: true }",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [alias, nick, tier, size]",
            )
            + "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: { name: alias }\n";
        let unmarked = renamed
            .replace(
                "alias: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true }",
            )
            .replace(
                "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: { name: alias }\n",
                "",
            );
        for (n, text) in [(1, renamed), (2, unmarked)] {
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"shop": text}, "source_ref": format!("git:shop@{n}")}),
            ));
            created(&req(&mut s, "submit", (&change, false), json!({})));
            let v = s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .version;
            let (verdict, report) = approve(&mut s, &change, v);
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{verdict:?} {report:#?}"
            );
        }
        assert_eq!(s.lib.version, 3);
        let w = s.snapshot().unwrap();
        let held = w.whole(&ana).unwrap().unwrap();
        assert_eq!(held.attr("alias"), Value::Text("Ana".into()));
        // the write index follows the rename, so `changed_since` reads it
        assert!(
            held.held_parts().unwrap().writes.contains_key("alias")
                && !held.held_parts().unwrap().writes.contains_key("name")
        );
        drop(w);
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(
            s.snapshot()
                .unwrap()
                .whole(&ana)
                .unwrap()
                .unwrap()
                .attr("alias"),
            Value::Absent
        );
    }

    #[test]
    fn no_migration_reaches_an_observation() {
        let lib = Library::load(&[("lab.yaml".into(), LAB.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let sample = created(&req(
            &mut s,
            "take",
            ("Sample", true),
            json!({"label": "S1"}),
        ));
        let check = created(&req(
            &mut s,
            "record",
            ("Check", true),
            json!({"subject": &sample, "grade": "OLD"}),
        ));
        let lab = |members: &str, migration: &str| {
            LAB.replace("Grade: [A, B, OLD]", members).replace(
                "          grade: { type: Grade }\n",
                "          grade: { type: Grade }\n        invariants:\n          graded_a: { description: A check grades A., expression: grade == Grade.A }\n",
            ) + migration
        };
        // a removed member an observation holds is fatal, a mapping or not
        let text = lab(
            "Grade: [A, B]",
            "migration:\n  description: The lab without OLD.\n  removed_members:\n    Grade: { OLD: B }\n",
        );
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"lab": &text}, "source_ref": "git:lab@1"}),
        ));
        let r = run_on(&s, &change, "lab", &text);
        assert_eq!(ids(&r, "removed_member:Grade.OLD"), vec![check.clone()]);
        assert!(ids(&r, "mapping:removed_members:Grade.OLD").is_empty());
        // a kind's new invariant the observation violates is a notice
        let text = lab("Grade: [A, B, OLD]", "");
        let r = run_on(&s, &change, "lab", &text);
        assert!(r.accepted, "{:#?}", r.findings);
        assert_eq!(
            ids(&r, "observation_invariant:Check.graded_a"),
            vec![check.clone()]
        );
        // published, it binds later recordings and no request reads the
        // observation that violates it (D532)
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"lab": &text}, "source_ref": "git:lab@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        created(&req(
            &mut s,
            "take",
            ("Sample", true),
            json!({"label": "S2"}),
        ));
        assert!(matches!(
            req(
                &mut s,
                "record",
                ("Check", true),
                json!({"subject": &sample, "grade": "OLD"})
            ),
            Verdict::InvariantViolated { failures, .. }
                if failures.len() == 1 && failures[0].invariant == "graded_a" && failures[0].object_id.as_deref() != Some(check.as_str())
        ));
    }

    #[test]
    fn an_approval_keeps_what_a_version_drops_as_history() {
        let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let join =
            |s: &mut Store, inputs: Json| created(&req(s, "join", ("Customer", true), inputs));
        let erased = join(
            &mut s,
            json!({"name": "N", "nick": "a", "tier": "GOLD", "size": "S"}),
        );
        let kept = join(&mut s, json!({"nick": "b", "tier": "SILVER", "size": "L"}));
        let coupon = created(&req(
            &mut s,
            "issue",
            ("Coupon", true),
            json!({"code": "C1"}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&erased, false),
            json!({"reason": "asked"}),
        ));
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"shop": SHOP_V2}, "source_ref": "git:shop@1"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(&mut s, &change, v);
        let Verdict::Satisfied { events, .. } = verdict else {
            panic!("{verdict:?} {report:#?}")
        };
        // the publish; a migration for each customer whose retyped size it
        // sets aside, the erased one and the kept one, in id order (the
        // audit's write path A-06); then the erased customer's redaction,
        // after every migration (publish-and-import.md §1 step 5); a rename
        // writes no event
        assert_eq!(events.len(), 4);
        let by_position = |p: i64| {
            let w = s.snapshot().unwrap();
            let e = w
                .log()
                .unwrap()
                .into_iter()
                .find(|e| e.position == p)
                .unwrap()
                .clone();
            (e.object_id, e.transition)
        };
        assert_eq!(
            events[1..]
                .iter()
                .map(|p| by_position(*p))
                .collect::<Vec<_>>(),
            [
                (erased.clone(), "migrate".to_string()),
                (kept.clone(), "migrate".to_string()),
                (erased.clone(), "redact".to_string()),
            ]
        );
        let w = s.snapshot().unwrap();
        let k = w.whole(&kept).unwrap().unwrap();
        let tier = |m: &str| Value::Member {
            enumeration: "Tier".into(),
            member: m.into(),
        };
        assert_eq!(k.attr("level"), tier("SILVER"));
        assert_eq!(k.attr("size"), Value::Absent);
        assert_eq!(k.attr("nick"), Value::Text("b".into()));
        // the renamed attribute's intervals carried, the newly tracked one
        // opened at the publish event, marked migrated
        assert_eq!(
            k.held_parts().unwrap().spans["level"][0].value,
            tier("SILVER")
        );
        assert!(
            !k.held_parts().unwrap().spans.contains_key("tier")
                && !k.held_parts().unwrap().spans.contains_key("size")
        );
        let band = &k.held_parts().unwrap().spans["band"][0];
        assert!(band.migrated && band.value == Value::Absent);
        assert_eq!(band.entered_position, events[0]);
        // the newly personal nick redacted on the erased customer, its
        // history included, and the invariant its absence breaks admitted
        let e = w.whole(&erased).unwrap().unwrap();
        assert_eq!(e.attr("nick"), Value::Absent);
        assert!(e.held_parts().unwrap().admissions.contains("nicknamed"));
        let history = s.history(&erased).unwrap();
        assert_eq!(history[0].payload["inputs"]["nick"], Json::Null);
        let redact = history.last().unwrap();
        assert_eq!(
            (redact.transition.as_str(), &redact.payload),
            (
                "redact",
                &json!({"redacted": ["nick"], "wrote": {"nick": null}})
            )
        );
        // each one's events, the migration's and the redaction's among them,
        // reproduce its row (ADR-0209 decision 1)
        crate::store::assert_log_folds(&s, &kept);
        crate::store::assert_log_folds(&s, &erased);
        // the dropped type's object stays readable, and nothing creates one
        assert_eq!(w.whole(&coupon).unwrap().unwrap().state, "ISSUED");
        drop(w);
        assert!(!matches!(
            req(&mut s, "issue", ("Coupon", true), json!({"code": "C2"})),
            Verdict::Satisfied { .. }
        ));
        // the type-changed column and its intervals set aside, closed
        let (aside, open): (String, i64) = s
            .conn()
            .query_row(
                "SELECT (SELECT size__v1 FROM t_customer WHERE id = ?1), \
                 (SELECT count(*) FROM of_interval WHERE dimension = 'size__v1' AND left_position IS NULL)",
                [&kept],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((aside.as_str(), open), ("L", 0));
        // and the version's requests run over it
        created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"nick": "c", "level": "GOLD", "size": "XL", "band": "LOW"}),
        ));
    }

    /// A draft's evidence (ADR-0097 §5, ADR-0159): `draft` takes the
    /// references it cites, each a read's arguments, refusing one of another
    /// form; `submit` and `refresh` keep each read as it answered, a refusal
    /// as a value; a `revise` giving none keeps the citations and drops what a
    /// submission read; and a cited diagnostics read is not run.
    #[test]
    fn a_drafts_evidence_is_cited_then_read_at_submission() {
        let (mut s, _, _, _) = fleet();
        let refuse = |s: &mut Store| {
            assert!(!matches!(
                req(s, "add", ("Robot", true), json!({})),
                Verdict::Satisfied { .. }
            ));
        };
        refuse(&mut s);
        let text = v2(true, true, true);
        let draft = |s: &mut Store, evidence: Json| {
            req(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"fleet": text}, "source_ref": "git:fleet@1", "evidence": evidence}),
            )
        };
        // a reference not of its form is refused, the draft with it
        for wrong in [
            json!("metric(Robot.refusals)"),
            json!([{"metric": ""}]),
            json!([{"metric": "Robot.refusals", "bogus": 1}]),
            json!([{"metric": "Robot.refusals", "over": "forever"}]),
            json!([{"metric": "Robot.refusals", "keep": "transition"}]),
            json!([{"diagnostics": "Robot"}]),
        ] {
            assert_eq!(
                draft(&mut s, wrong.clone()),
                Verdict::invalid_input([("evidence".to_string(), InputReason::Malformed)]),
                "{wrong}"
            );
        }
        // a window the metric cannot take, since it counts what is open now
        // (ADR-0303 decision 4), a read it can, and a metric it does not
        // declare
        let cites = json!([
            {"metric": "Robot.work_in_progress", "over": "30 days"},
            {"metric": "Robot.refusals", "keep": ["transition"]},
            {"metric": "nope"}
        ]);
        let change = created(&draft(&mut s, cites.clone()));
        let evidence = |s: &Store| -> Json {
            match s
                .snapshot()
                .unwrap()
                .whole(&change)
                .unwrap()
                .unwrap()
                .attr("evidence")
            {
                Value::Text(t) => serde_json::from_str(&t).unwrap(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(evidence(&s), json!({ "cites": cites }));
        assert_eq!(s.history(&change).unwrap()[0].payload["evidence"], cites);
        // submitted, each reference is read as it then stands
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let read = evidence(&s)["read"].clone();
        assert_eq!(read[0]["reference"], cites[0]);
        assert_eq!(read[0]["refused"], json!("no_window"));
        assert_eq!(
            read[1]["rows"][0]["dimensions"],
            json!({"transition": "add"})
        );
        assert_eq!(read[1]["rows"][0]["value"], json!(1));
        assert_eq!(read[1]["as_of"], json!("2026-01-01T00:00:00Z"));
        assert_eq!(read[2]["refused"], json!("unknown_metric"));
        // a refresh reads again
        refuse(&mut s);
        created(&req(&mut s, "refresh", (&change, false), json!({})));
        assert_eq!(evidence(&s)["read"][1]["rows"][0]["value"], json!(2));
        // a revise giving none keeps the citations, and not the reads
        created(&req(&mut s, "reopen", (&change, false), json!({})));
        created(&req(
            &mut s,
            "revise",
            (&change, false),
            json!({"source": {"fleet": text}, "source_ref": "git:fleet@2"}),
        ));
        assert_eq!(evidence(&s), json!({ "cites": cites }));
        // one giving a diagnostics read reads it at submission (ADR-0160)
        let diagnostics = json!([{"diagnostics": "Robot", "over": "7 days"}]);
        created(&req(
            &mut s,
            "revise",
            (&change, false),
            json!({"source": {"fleet": text}, "source_ref": "git:fleet@3", "evidence": diagnostics}),
        ));
        assert_eq!(evidence(&s), json!({ "cites": diagnostics }));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let read = evidence(&s)["read"][0].clone();
        assert_eq!(
            (&read["reference"], &read["refused"]),
            (&diagnostics[0], &Json::Null)
        );
        assert!(
            read["diagnostics"]
                .as_array()
                .is_some_and(|d| !d.is_empty())
        );
    }

    /// A version's source is the whole version (ADR-0161): a module
    /// importing from a module the version does not carry is refused as a
    /// fatal finding, where the checker on a module alone only notices it.
    #[test]
    fn a_version_importing_from_a_module_it_does_not_carry_is_refused() {
        let (mut s, _, _, _) = fleet();
        let text = v2(true, true, true).replacen(
            "module: fleet\n",
            "module: fleet\nimports: { gone: [Thing] }\n",
            1,
        );
        assert!(text.contains("imports: { gone: [Thing] }"));
        let change = draft(&mut s, &text);
        let r = run(&s, &change, &text);
        let unresolved = r
            .findings
            .iter()
            .find(|f| f.code == "check:imports")
            .unwrap_or_else(|| panic!("{:#?}", r.findings));
        assert_eq!(unresolved.severity, Severity::Fatal);
        assert!(
            unresolved.message.contains("gone"),
            "{}",
            unresolved.message
        );
        assert!(r.fatal() && !r.accepted);
        // without the import the same version is accepted
        let clean = v2(true, true, true);
        let change = draft(&mut s, &clean);
        assert!(run(&s, &change, &clean).accepted);
    }

    /// `declaration` at an earlier version (`library-api.md` §6): each
    /// published version's library loads again from the source it recorded,
    /// the built-ins alone at version 0, and a version never published has
    /// none.
    #[test]
    fn an_earlier_versions_library_loads_from_its_source() {
        let (mut s, _, _, _) = fleet();
        let (change, v) = submitted(&mut s, &v2(true, true, true));
        assert!(matches!(
            approve(&mut s, &change, v).0,
            Verdict::Satisfied { .. }
        ));
        let first = s.library_at(1).unwrap().unwrap();
        let robot = first.type_("Robot").unwrap();
        assert_eq!(first.version, 1);
        assert!(robot.state("HOLD").is_some() && robot.transition("hold").is_some());
        assert!(robot.attribute("site").is_none());
        let second = s.library_at(2).unwrap().unwrap();
        let robot = second.type_("Robot").unwrap();
        assert_eq!(second.version, 2);
        assert!(robot.state("HOLD").is_none() && robot.attribute("site").is_some());
        let builtins = s.library_at(0).unwrap().unwrap();
        assert!(builtins.type_("Robot").is_none() && builtins.type_("Operator").is_some());
        assert!(s.library_at(9).unwrap().is_none());
    }

    const GRANTS_V1: &str = r#"
module: grants
categories: [live, closed]
types:
  RoleGrant:
    description: A role a person holds.
    tracking: record
    attributes:
      person: { type: string, indexed: true }
      role: { type: string, indexed: true }
    states:
      HELD: { description: Held., category: live }
      REVOKED: { description: Revoked., category: closed, final: true }
    transitions:
      grant: { kind: initial, to: HELD, required_inputs: [person, role] }
      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }
  Review:
    description: A review of the grants a person holds.
    tracking: record
    attributes:
      grant: { reference: RoleGrant, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [grant] }
      close: { kind: external, from: OPEN, to: DONE }
"#;

    /// The second version: a level in a scope where the first held a role,
    /// and an administrator's grant a type of its own, with `migration`
    /// appended.
    fn grants_v2(migration: &str) -> String {
        format!(
            r#"
module: grants
categories: [live, closed]
enumerations:
  Level: [READ, WRITE, ADMIN]
types:
  AccessGrant:
    description: A level in a scope a person holds.
    tracking: record
    attributes:
      person: {{ type: string, indexed: true }}
      scope: {{ type: string, indexed: true }}
      level: {{ type: Level }}
    states:
      HELD: {{ description: Held., category: live }}
      REVOKED: {{ description: Revoked., category: closed, final: true }}
    transitions:
      grant: {{ kind: initial, to: HELD, required_inputs: [person, scope, level] }}
      revoke: {{ kind: external, from: HELD, to: REVOKED, proposable: true }}
  AdminGrant:
    description: An administrator's grant.
    tracking: record
    attributes:
      person: {{ type: string, indexed: true }}
    states:
      ACTIVE: {{ description: Active., category: live }}
      ENDED: {{ description: Ended., category: closed, final: true }}
    transitions:
      grant: {{ kind: initial, to: ACTIVE, required_inputs: [person] }}
      end: {{ kind: external, from: ACTIVE, to: ENDED }}
  Review:
    description: A review of the grants a person holds.
    tracking: record
    attributes:
      grant: {{ reference: AccessGrant, optional: true }}
    states:
      OPEN: {{ description: Open., category: live }}
      DONE: {{ description: Done., category: closed, final: true }}
    transitions:
      open: {{ kind: initial, to: OPEN, optional_inputs: [grant] }}
      close: {{ kind: external, from: OPEN, to: DONE }}
migration:
  description: The second version holds a level in a scope where the first held a role.
{migration}"#
        )
    }

    const SPLIT: &str = r#"  moved_types:
    RoleGrant:
      - to: AccessGrant
        where: role != "admin"
        attributes:
          scope: 'if role == "leave.viewer" then "leave" else "identity"'
          level: 'if role == "leave.viewer" then Level.READ else Level.WRITE'
      - to: AdminGrant
        where: role == "admin"
        states: { HELD: ACTIVE, REVOKED: ENDED }
"#;

    /// A store at the first version holding three grants, one revoked.
    fn grants() -> (Store, [String; 3]) {
        let lib = Library::load(&[("grants.yaml".into(), GRANTS_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let grant = |s: &mut Store, person: &str, role: &str| {
            created(&req(
                s,
                "grant",
                ("RoleGrant", true),
                json!({"person": person, "role": role}),
            ))
        };
        let viewer = grant(&mut s, "ana", "leave.viewer");
        let admin = grant(&mut s, "ben", "admin");
        let revoked = grant(&mut s, "cy", "identity.writer");
        created(&req(&mut s, "revoke", (&revoked, false), json!({})));
        (s, [viewer, admin, revoked])
    }

    fn grants_change(s: &mut Store, text: &str) -> (String, i64) {
        let change = created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"grants": text}, "source_ref": "git:grants@1"}),
        ));
        created(&req(s, "submit", (&change, false), json!({})));
        let version = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        (change, version)
    }

    /// What an object's events, folded in order, give of its row
    /// (ADR-0209 decision 1).
    fn folded(s: &Store, id: &str) -> (String, BTreeMap<String, Json>) {
        let w = s.snapshot().unwrap();
        let mut state = String::new();
        let mut attrs = BTreeMap::new();
        for e in w.events_of(id).unwrap() {
            state = e.to_state.clone();
            for (a, v) in e
                .payload
                .get("wrote")
                .and_then(Json::as_object)
                .into_iter()
                .flatten()
            {
                if v.is_null() {
                    attrs.remove(a);
                } else {
                    attrs.insert(a.clone(), v.clone());
                }
            }
        }
        (state, attrs)
    }

    /// A version that splits a type moves each object into the type its
    /// entry names, its id, history and version kept, its attributes given
    /// or carried and its state mapped, with one recorded migration naming
    /// both types, and the moved objects take the target's transitions
    /// (ADR-0229 decisions 2 and 3).
    #[test]
    fn a_moved_type_carries_each_object_into_its_target_with_its_id_and_history() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let (change, v) = grants_change(&mut s, &grants_v2(SPLIT));
        let (verdict, report) = approve(&mut s, &change, v);
        let Verdict::Satisfied { events, .. } = verdict else {
            panic!("{verdict:?} {report:#?}")
        };
        // the publish, and one migration for each moved grant
        assert_eq!(events.len(), 4);
        let report = report.unwrap();
        assert_eq!(
            ids(&report, "mapping:moved_types:RoleGrant.AccessGrant"),
            vec![viewer.clone(), revoked.clone()]
        );
        assert_eq!(
            ids(&report, "mapping:moved_types:RoleGrant.AdminGrant"),
            vec![admin.clone()]
        );
        let w = s.snapshot().unwrap();
        let o = w.whole(&viewer).unwrap().unwrap();
        assert_eq!(
            (o.type_.as_str(), o.state.as_str()),
            ("AccessGrant", "HELD")
        );
        assert_eq!(o.attr("person"), Value::Text("ana".into()));
        assert_eq!(o.attr("scope"), Value::Text("leave".into()));
        assert_eq!(
            o.attr("level"),
            Value::Member {
                enumeration: "Level".into(),
                member: "READ".into()
            }
        );
        assert!(o.attr("role").is_absent());
        let a = w.whole(&admin).unwrap().unwrap();
        assert_eq!(
            (a.type_.as_str(), a.state.as_str()),
            ("AdminGrant", "ACTIVE")
        );
        let r = w.whole(&revoked).unwrap().unwrap();
        assert_eq!(
            (r.type_.as_str(), r.state.as_str()),
            ("AccessGrant", "REVOKED")
        );
        assert_eq!(
            r.attr("level"),
            Value::Member {
                enumeration: "Level".into(),
                member: "WRITE".into()
            }
        );
        // nothing left in the old type's table, read from the table itself
        assert!(w.of_type("RoleGrant").unwrap().is_empty());
        let left: i64 = s
            .conn()
            .query_row("SELECT count(*) FROM t_rolegrant", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        // its history whole, the move recorded on it naming both types, and
        // its events folded giving its row
        let history = w.events_of(&viewer).unwrap();
        let transitions: Vec<&str> = history.iter().map(|e| e.transition.as_str()).collect();
        assert_eq!(transitions, ["grant", "migrate"]);
        let mv = &history[1];
        assert_eq!(mv.source, "migrated");
        assert_eq!(
            mv.payload["moved"],
            json!({"from": "RoleGrant", "to": "AccessGrant"})
        );
        assert_eq!(o.version, 2);
        // a state that keeps its name keeps its interval; one the entry maps
        // closes at the move and opens its new state there (decision 4)
        let spans = &w.parts(o).unwrap().spans["state"];
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].entered_position, history[0].position);
        assert!(spans[0].left_position.is_none());
        let a_history = w.events_of(&admin).unwrap();
        let a_spans = &w.parts(a).unwrap().spans["state"];
        assert_eq!(a_spans.len(), 2);
        assert_eq!(a_spans[0].left_position, Some(a_history[1].position));
        assert_eq!(
            a_spans[1].value,
            Value::State {
                type_: "AdminGrant".into(),
                name: "ACTIVE".into()
            }
        );
        assert_eq!(a_spans[1].entered_position, a_history[1].position);
        drop(w);
        for id in [&viewer, &admin, &revoked] {
            let w = s.snapshot().unwrap();
            let o = w.whole(id).unwrap().unwrap();
            let held: BTreeMap<String, Json> = o
                .attrs
                .iter()
                .map(|(a, v)| (a.clone(), crate::wire::encode(v)))
                .collect();
            assert_eq!(folded(&s, id), (o.state.clone(), held), "{id}");
        }
        // a moved object takes its target's transitions
        let v = req(&mut s, "revoke", (&viewer, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let v = req(&mut s, "end", (&admin, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
    }

    /// A removed type holding an object not in a final state refuses the
    /// publish until the version moves it or retires it on purpose, and a
    /// retired one's objects are named (ADR-0229 decision 1).
    #[test]
    fn a_removed_type_holding_live_objects_needs_a_move_or_a_retirement() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let text = grants_v2("");
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"grants": &text}, "source_ref": "git:grants@1"}),
        ));
        // the submit runs the dry run, which refuses it
        assert_eq!(
            req(&mut s, "submit", (&change, false), json!({})),
            refused("dry_run_clean")
        );
        let report = run_on(&s, &change, "grants", &text);
        assert!(report.fatal());
        // the live grants, and not the revoked one
        assert_eq!(
            ids(&report, "removed_type:RoleGrant"),
            vec![viewer.clone(), admin.clone()]
        );
        let retire =
            "  retired_types:\n    RoleGrant: The roles are given up, and granted again by hand.\n";
        let (change, v) = grants_change(&mut s, &grants_v2(retire));
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let report = report.unwrap();
        assert!(ids(&report, "removed_type:RoleGrant").is_empty());
        assert_eq!(
            ids(&report, "retired:RoleGrant"),
            vec![viewer.clone(), admin, revoked]
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&viewer).unwrap().unwrap().type_, "RoleGrant");
        drop(w);
        // retired once, it is no type the next version removes: a version
        // that says nothing of it publishes, and one naming it again names
        // what the installed version holds retired, a notice (ADR-0230
        // decision 2)
        let next = grants_v2("").replace(
            "  Review:\n    description: A review of the grants a person holds.\n",
            "  Review:\n    description: A review of the grants one person holds.\n",
        );
        let (change, v) = grants_change(&mut s, &next);
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let report = grants_dry(&mut s, &grants_v2(retire));
        assert!(!report.fatal(), "{:#?}", report.findings);
        assert!(
            notice(&report, "migration_not_applicable:retired_types:RoleGrant"),
            "{:#?}",
            report.findings
        );
    }

    /// Whether the report holds a notice of the code given.
    fn notice(r: &PublishReport, code: &str) -> bool {
        r.findings
            .iter()
            .any(|f| f.severity == Severity::Notice && f.code == code)
    }

    /// A move or a retirement of a type the installed version never
    /// declared, over a store without it, moves nothing and publishes, a
    /// notice naming the installed version, so one source serves a new
    /// store as well as an older one (ADR-0230 decisions 1 and 2).
    #[test]
    fn a_move_of_a_type_the_store_never_held_moves_nothing_and_publishes() {
        for migration in [
            SPLIT,
            "  retired_types:\n    RoleGrant: The roles are given up.\n",
        ] {
            let lib = Library::load(&[]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let (change, v) = grants_change(&mut s, &grants_v2(migration));
            let (verdict, report) = approve(&mut s, &change, v);
            let report = report.unwrap();
            assert!(
                matches!(verdict, Verdict::Satisfied { .. }),
                "{verdict:?} {report:#?}"
            );
            let key = if migration == SPLIT {
                "moved_types"
            } else {
                "retired_types"
            };
            let code = format!("migration_not_applicable:{key}:RoleGrant");
            let f = report.findings.iter().find(|f| f.code == code);
            assert!(
                f.is_some_and(
                    |f| f.severity == Severity::Notice && f.message.contains("does not declare")
                ),
                "{:#?}",
                report.findings
            );
        }
    }

    /// A move kept in the source, published again once it applied, finds no
    /// object of the type it moves and publishes, a notice; and over a store
    /// that retired the type before, the move leaves its objects retired
    /// (ADR-0230 decisions 1 and 2).
    #[test]
    fn a_kept_move_publishes_again_and_leaves_a_retired_types_objects() {
        let (mut s, [viewer, ..]) = grants();
        published_as(&mut s, "grants", &[&grants_v2(SPLIT)]);
        let again = grants_v2(SPLIT).replace(
            "  Review:\n    description: A review of the grants a person holds.\n",
            "  Review:\n    description: A review of the grants one person holds.\n",
        );
        let (change, v) = grants_change(&mut s, &again);
        let (verdict, report) = approve(&mut s, &change, v);
        let report = report.unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        assert!(
            notice(&report, "migration_not_applicable:moved_types:RoleGrant"),
            "{:#?}",
            report.findings
        );
        assert_eq!(
            s.snapshot().unwrap().whole(&viewer).unwrap().unwrap().type_,
            "AccessGrant"
        );
        // retired first, the move names what the store holds retired
        let (mut s, [viewer, ..]) = grants();
        let retire = "  retired_types:\n    RoleGrant: The roles are given up.\n";
        published_as(&mut s, "grants", &[&grants_v2(retire)]);
        let (change, v) = grants_change(&mut s, &grants_v2(SPLIT));
        let (verdict, report) = approve(&mut s, &change, v);
        let report = report.unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let f = report
            .findings
            .iter()
            .find(|f| f.code == "migration_not_applicable:moved_types:RoleGrant");
        assert!(
            f.is_some_and(|f| f.severity == Severity::Notice && f.message.contains("retired")),
            "{:#?}",
            report.findings
        );
        assert!(ids(&report, "mapping:moved_types:RoleGrant.AccessGrant").is_empty());
        let w = s.snapshot().unwrap();
        let o = w.whole(&viewer).unwrap().unwrap();
        assert_eq!((o.type_.as_str(), o.state.as_str()), ("RoleGrant", "HELD"));
    }

    const THINGS_V1: &str = r#"
module: things
categories: [live, closed]
enumerations:
  Level: [NONE, READ]
types:
  Thing:
    description: A thing.
    tracking: record
    attributes:
      holder: { type: string, optional: true }
      level: { type: Level, optional: true }
      count: { type: int, optional: true }
    states:
      OLD: { description: Old., category: live }
      DONE: { description: Done., category: closed, final: true }
    transitions:
      make: { kind: initial, to: OLD, optional_inputs: [holder, level, count] }
      shut: { kind: external, from: OLD, to: DONE }
"#;

    /// The things' second version, its description given, with `migration`
    /// appended: `holder` renamed `person`, `OLD` gone into `OPEN`, `NONE`
    /// into `READ`.
    fn things_v2(description: &str, migration: &str) -> String {
        format!(
            r#"
module: things
categories: [live, closed]
enumerations:
  Level: [READ]
types:
  Thing:
    description: {description}
    tracking: record
    attributes:
      person: {{ type: string, optional: true }}
      level: {{ type: Level, optional: true }}
      count: {{ type: int, optional: true }}
    states:
      OPEN: {{ description: Open., category: live }}
      DONE: {{ description: Done., category: closed, final: true }}
    transitions:
      make: {{ kind: initial, to: OPEN, optional_inputs: [person, level, count] }}
      shut: {{ kind: external, from: OPEN, to: DONE }}
migration:
  description: The second version.
{migration}"#
        )
    }

    /// A store at the things' first version holding one thing.
    fn things() -> (Store, String) {
        let lib = Library::load(&[("things.yaml".into(), THINGS_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let thing = created(&req(
            &mut s,
            "make",
            ("Thing", true),
            json!({"holder": "ana", "level": "NONE", "count": 10}),
        ));
        (s, thing)
    }

    /// A version of the things published, its report.
    fn things_published(s: &mut Store, text: &str) -> PublishReport {
        let change = created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"things": text}, "source_ref": "git:things@2"}),
        ));
        created(&req(s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(s, &change, v);
        let report = report.unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        report
    }

    /// A rename, a removed state and a removed member kept in the source,
    /// published again once each applied, name what the installed version
    /// no longer has and publish, a notice each, the thing as the first
    /// publish left it (ADR-0230 decisions 1 and 2).
    #[test]
    fn a_kept_rename_state_and_member_publish_again_and_change_nothing() {
        let (mut s, thing) = things();
        let mappings = "  renamed_attributes:\n    Thing: { holder: person }\n  removed_states:\n    Thing: { OLD: OPEN }\n  removed_members:\n    Level: { NONE: READ }\n";
        things_published(&mut s, &things_v2("A thing.", mappings));
        let held = |s: &Store| {
            let w = s.snapshot().unwrap();
            let o = w.whole(&thing).unwrap().unwrap();
            (
                o.state.clone(),
                crate::wire::encode(&o.attr("person")),
                crate::wire::encode(&o.attr("level")),
            )
        };
        let first = held(&s);
        assert_eq!(first, ("OPEN".into(), json!("ana"), json!("READ")));
        let report = things_published(&mut s, &things_v2("A thing, kept.", mappings));
        for code in [
            "migration_not_applicable:renamed_attributes:Thing.holder",
            "migration_not_applicable:removed_states:Thing.OLD",
            "migration_not_applicable:removed_members:Level.NONE",
        ] {
            assert!(notice(&report, code), "{code}: {:#?}", report.findings);
        }
        assert_eq!(held(&s), first);
    }

    /// A span closed at the first version; the second renames `CLOSED`
    /// `CANCELLED`, and the third moves `Span` to `Period`, mapping `CLOSED`.
    const SPANS_V1: &str = r#"
module: spans
categories: [live, closed]
types:
  Span:
    description: A span of time.
    tracking: record
    attributes:
      label: { type: string }
    states:
      OPEN: { description: Open., category: live }
      CLOSED: { description: Ended., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label] }
      close: { kind: external, from: OPEN, to: CLOSED }
"#;

    /// The spans' version `n`, 2 or 3, as its doc above says.
    fn spans(n: u8) -> String {
        let cancelled = SPANS_V1
            .replace("CLOSED:", "CANCELLED:")
            .replace("to: CLOSED", "to: CANCELLED");
        match n {
            2 => {
                cancelled
                    + "migration:\n  description: CLOSED is CANCELLED.\n  removed_states:\n    Span: { CLOSED: CANCELLED }\n"
            }
            _ => {
                cancelled.replace("  Span:\n", "  Period:\n")
                    + "migration:\n  description: A span is a period.\n  moved_types:\n    Span: [ { to: Period, states: { CLOSED: CANCELLED } } ]\n"
            }
        }
    }

    /// A version of the spans published, its report: refused, the finding.
    fn spans_published(s: &mut Store, text: &str) -> PublishReport {
        let change = created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"spans": text}, "source_ref": "git:spans"}),
        ));
        created(&req(s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(s, &change, v);
        let report = report.unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        report
    }

    /// A booking's days, a value of several fields, at the first version.
    const DAYS_V1: &str = r#"
module: spans
categories: [live, closed]
values:
  DayRange:
    description: A span of days.
    attributes:
      first: { type: date }
      last: { type: date }
types:
  Span:
    description: A span of time.
    tracking: record
    attributes:
      label: { type: string }
      days: { type: DayRange }
    states:
      OPEN: { description: Open., category: live }
      CLOSED: { description: Ended., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label, days] }
      close: { kind: external, from: OPEN, to: CLOSED }
"#;

    /// A version adding an optional attribute holding a value to a type with
    /// objects publishes: the store makes its columns, the objects keep
    /// their values and hold none of it, and a later request writes it
    /// (ADR-0254 decision 6).
    #[test]
    fn a_version_adds_an_attribute_holding_a_value() {
        let lib = Library::load(&[("spans.yaml".into(), DAYS_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let days = json!({"first": "2026-11-02", "last": "2026-11-04"});
        let span = created(&req(
            &mut s,
            "open",
            ("Span", true),
            json!({"label": "a", "days": days}),
        ));
        let v2 = DAYS_V1
            .replace(
                "      days: { type: DayRange }\n",
                "      days: { type: DayRange }\n      later: { type: DayRange, optional: true }\n",
            )
            .replace(
                "required_inputs: [label, days] }",
                "required_inputs: [label, days], optional_inputs: [later] }",
            );
        spans_published(&mut s, &v2);
        let held = |s: &Store, id: &str, a: &str| {
            crate::wire::encode(&s.snapshot().unwrap().whole(id).unwrap().unwrap().attr(a))
        };
        assert_eq!(held(&s, &span, "days"), days);
        assert_eq!(held(&s, &span, "later"), json!(null));
        let later = json!({"first": "2026-12-01", "last": "2026-12-02"});
        let next = created(&req(
            &mut s,
            "open",
            ("Span", true),
            json!({"label": "b", "days": days, "later": later}),
        ));
        assert_eq!(held(&s, &next, "later"), later);
    }

    /// One source carries a store at the version that has a state a move
    /// maps and a store already past it: over the first the move carries
    /// the closed span into `CANCELLED`, and over the second the state map
    /// names what the installed version lacks, a notice, the span carried
    /// as it stands (ADR-0252, issue #67).
    #[test]
    fn a_moves_state_map_over_a_store_past_the_state_is_a_notice() {
        for path in [&[3u8][..], &[2, 3]] {
            let lib = Library::load(&[("spans.yaml".into(), SPANS_V1.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let span = created(&req(&mut s, "open", ("Span", true), json!({"label": "a"})));
            created(&req(&mut s, "close", (&span, false), json!({})));
            let mut report = None;
            for &n in path {
                report = Some(spans_published(&mut s, &spans(n)));
            }
            let report = report.unwrap();
            let code = "migration_not_applicable:moved_types:Span.CLOSED";
            assert_eq!(
                notice(&report, code),
                path.len() == 2,
                "{path:?}: {:#?}",
                report.findings
            );
            let w = s.snapshot().unwrap();
            let o = w.whole(&span).unwrap().unwrap();
            assert_eq!(
                (o.type_.as_str(), o.state.as_str()),
                ("Period", "CANCELLED"),
                "{path:?}"
            );
        }
    }

    /// Spans with a sort, an optional enumeration; [`sorted`] renames it
    /// `kind` at version 2 and moves `Span` to `Period` at version 3.
    const SORTED_V1: &str = r#"
module: spans
categories: [live, closed]
enumerations:
  Sort: [A, B]
types:
  Span:
    description: A span of time.
    tracking: record
    attributes:
      label: { type: string }
      sort: { type: Sort, optional: true }
    states:
      OPEN: { description: Open., category: live }
      CLOSED: { description: Ended., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label], optional_inputs: [sort] }
      close: { kind: external, from: OPEN, to: CLOSED }
"#;

    /// The sorted spans' version `n`: 2 renames `sort` `kind`, and 3 moves
    /// `Span` to `Period`, its move giving `kind` from `sort` where `given`.
    fn sorted(n: u8, given: bool) -> String {
        let kind = SORTED_V1
            .replace("      sort: {", "      kind: {")
            .replace("optional_inputs: [sort]", "optional_inputs: [kind]");
        if n == 2 {
            return kind
                + "migration:\n  description: A span's sort is its kind.\n  renamed_attributes:\n    Span: { sort: kind }\n";
        }
        let gives = if given {
            ", attributes: { kind: sort }"
        } else {
            ""
        };
        format!(
            "{}migration:\n  description: A span is a period.\n  moved_types:\n    Span: [ {{ to: Period{gives} }} ]\n",
            kind.replace("  Span:\n", "  Period:\n")
        )
    }

    /// One source moving a type carries an attribute an earlier version
    /// renamed, over a store at either version. Giving `kind` from `sort`,
    /// over a store at version 1 the move gives it, and over one at version
    /// 2, which has no `sort`, the entry gives nothing, a notice, and `kind`
    /// is carried by its name. The move alone carries `kind` over version 2
    /// and over version 1 leaves `sort` behind, noticed as a drop in place is
    /// (ADR-0256, issue #68).
    #[test]
    fn a_moves_attribute_over_a_store_past_a_rename_is_a_notice_and_one_left_behind_noticed() {
        let given_nothing = "migration_not_applicable:moved_types:Span.Period.kind";
        for given in [true, false] {
            for path in [&[3u8][..], &[2, 3]] {
                let lib = Library::load(&[("spans.yaml".into(), SORTED_V1.into())]).unwrap();
                let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
                let span = created(&req(
                    &mut s,
                    "open",
                    ("Span", true),
                    json!({"label": "a", "sort": "A"}),
                ));
                let mut report = None;
                for &n in path {
                    report = Some(spans_published(&mut s, &sorted(n, given)));
                }
                let report = report.unwrap();
                let past = path.len() == 2;
                let case = format!("given {given}, over version {}", path.len());
                assert_eq!(
                    notice(&report, given_nothing),
                    given && past,
                    "{case}: {:#?}",
                    report.findings
                );
                let behind = !given && !past;
                assert_eq!(
                    notice(&report, "possible_rename:Span.sort"),
                    behind,
                    "{case}: {:#?}",
                    report.findings
                );
                assert_eq!(
                    report.findings.iter().any(|f| f.code == "check:migration"
                        && f.message
                            .contains("leaves Span.sort behind, and Period.kind")),
                    behind,
                    "{case}: {:#?}",
                    report.findings
                );
                let w = s.snapshot().unwrap();
                let o = w.whole(&span).unwrap().unwrap();
                let kind = if behind {
                    Value::Absent
                } else {
                    member("Sort", "A")
                };
                assert_eq!(
                    (o.type_.as_str(), o.attr("kind")),
                    ("Period", kind),
                    "{case}"
                );
            }
        }
    }

    /// Members, the actors, and the notes they write; [`members_v2`] renames
    /// `Member` `Account` by a move.
    const MEMBERS_V1: &str = r#"
module: members
categories: [live, closed]
types:
  Member:
    description: A person who signs in.
    tracking: record
    attributes:
      principal_id: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { description: Signs in., category: live }
      ARCHIVED: { description: Gone., category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [principal_id] }
      archive: { kind: external, from: ACTIVE, to: ARCHIVED }
  Note:
    description: A note a member writes.
    tracking: record
    attributes:
      text: { type: string }
    states:
      KEPT: { description: Kept., category: live }
      GONE: { description: Gone., category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
      drop: { kind: external, from: KEPT, to: GONE }
"#;

    fn members_v2() -> String {
        MEMBERS_V1.replace("  Member:\n", "  Account:\n")
            + "migration:\n  description: A member is an account.\n  moved_types:\n    Member: [ { to: Account } ]\n"
    }

    /// A note written by the actor `who` names, its verdict.
    fn written_by(s: &mut Store, who: &str, text: &str) -> Verdict {
        let r = Request {
            transition: "write".into(),
            actor: who.into(),
            object_id: None,
            type_: Some("Note".into()),
            inputs: [("text".to_string(), json!(text))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        request(s, &r).unwrap().unwrap()
    }

    /// A version renames an actor's type by a move, approved by an actor it
    /// moves: each actor keeps its id, its identity and its state, the
    /// approver among them, and acts after the publish as before it; a
    /// move changing the actors' kind is still refused (ADR-0253, issue
    /// #66).
    #[test]
    fn a_move_renames_an_actors_type_and_its_actors_act_as_before() {
        let lib = Library::load(&[("members.yaml".into(), MEMBERS_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let u7 = created(&req(
            &mut s,
            "join",
            ("Member", true),
            json!({"principal_id": "u7"}),
        ));
        let u8 = created(&req(
            &mut s,
            "join",
            ("Member", true),
            json!({"principal_id": "u8"}),
        ));
        created(&req(&mut s, "archive", (&u8, false), json!({})));
        created(&written_by(&mut s, "u7", "before"));
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"members": members_v2()}, "source_ref": "git:members@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = s.publish("u7", &change, v).unwrap().unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        for (id, state) in [(&u7, "ACTIVE"), (&u8, "ARCHIVED")] {
            let o = w.whole(id).unwrap().unwrap();
            assert_eq!(
                (o.type_.as_str(), o.state.as_str()),
                ("Account", state),
                "{id}"
            );
        }
        drop(w);
        created(&written_by(&mut s, "u7", "after"));
        assert!(
            matches!(written_by(&mut s, "u8", "gone"), Verdict::Unsatisfied { ref clause, .. } if clause == "actor_active"),
            "an archived actor stays unable to act"
        );
        assert!(
            matches!(written_by(&mut s, "u9", "unknown"), Verdict::Unsatisfied { ref clause, .. } if clause == "actor_known"),
            "an identity no actor holds stays unknown"
        );
        // a move changing the actors' kind stays refused, at the submit
        let kind = MEMBERS_V1
            .replace("  Member:\n", "  Bot:\n")
            .replace("actor_kind: human", "actor_kind: agent")
            + "migration:\n  description: An account is a bot.\n  moved_types:\n    Account: [ { to: Bot } ]\n";
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"members": kind}, "source_ref": "git:members@3"}),
        ));
        assert_eq!(
            req(&mut s, "submit", (&change, false), json!({})),
            refused("dry_run_clean")
        );
    }

    /// A backfill the installed version's migration holds, unchanged, does
    /// not run again, a notice; changed, it runs (ADR-0230 decision 4).
    #[test]
    fn a_kept_backfill_runs_once_on_a_store_and_again_once_changed() {
        let (mut s, thing) = things();
        let fill = |e: &str| {
            format!(
                "  renamed_attributes:\n    Thing: {{ holder: person }}\n  removed_states:\n    Thing: {{ OLD: OPEN }}\n  removed_members:\n    Level: {{ NONE: READ }}\n  backfill:\n    Thing: {{ count: '{e}' }}\n"
            )
        };
        let count = |s: &Store| {
            crate::wire::encode(
                &s.snapshot()
                    .unwrap()
                    .whole(&thing)
                    .unwrap()
                    .unwrap()
                    .attr("count"),
            )
        };
        let report = things_published(&mut s, &things_v2("A thing.", &fill("count + 1")));
        assert!(!notice(&report, "migration_applied:backfill:Thing.count"));
        assert_eq!(count(&s), json!(11));
        let report = things_published(&mut s, &things_v2("A thing, kept.", &fill("count + 1")));
        assert!(
            notice(&report, "migration_applied:backfill:Thing.count"),
            "{:#?}",
            report.findings
        );
        assert_eq!(count(&s), json!(11), "a kept backfill ran again");
        things_published(&mut s, &things_v2("A thing, changed.", &fill("count + 2")));
        assert_eq!(count(&s), json!(13));
    }

    /// A backfill reads an object's `declaration_version` as the store held
    /// it, the version of its latest event, never the version the publish
    /// installs (`flow-format.md` §4.16, D716).
    #[test]
    fn a_backfill_reads_the_version_an_object_held() {
        let (mut s, thing) = things();
        let installed = s.snapshot().unwrap().lib.version;
        assert_eq!(installed, 1);
        // a clear's condition reads what a backfill reads, the same version:
        // read as the version under publish, it would clear `person`
        let report = things_published(
            &mut s,
            &things_v2(
                "A thing.",
                "  renamed_attributes:\n    Thing: { holder: person }\n  removed_states:\n    Thing: { OLD: OPEN }\n  removed_members:\n    Level: { NONE: READ }\n  backfill:\n    Thing: { count: 'declaration_version' }\n  clear:\n    Thing: { person: 'declaration_version == 2' }\n",
            ),
        );
        assert!(report.accepted, "{:#?}", report.findings);
        let w = s.snapshot().unwrap();
        assert_eq!(w.lib.version, installed + 1);
        let t = w.whole(&thing).unwrap().unwrap();
        assert_eq!(t.attr("count"), Value::Int(installed));
        assert_eq!(t.attr("person"), Value::Text("ana".into()));
        // a clear alone reading it reads it so too
        let (mut s, thing) = things();
        things_published(
            &mut s,
            &things_v2(
                "A thing.",
                "  renamed_attributes:\n    Thing: { holder: person }\n  removed_states:\n    Thing: { OLD: OPEN }\n  removed_members:\n    Level: { NONE: READ }\n  clear:\n    Thing: { person: 'declaration_version == 2' }\n",
            ),
        );
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&thing).unwrap().unwrap().attr("person"),
            Value::Text("ana".into())
        );
    }

    /// The things a backfill rewrites, at a version of each kind of
    /// attribute: `level` held, `tags` a set, `holder` renamed `person`
    /// below, and `count` an int, which becomes text.
    const HELD_V1: &str = r#"
module: things
categories: [live, closed]
enumerations:
  Level: [STAFF, COLLABORATOR]
types:
  Thing:
    description: A thing.
    tracking: record
    attributes:
      level: { type: Level, optional: true }
      tags: { type: "string[]" }
      holder: { type: string, optional: true }
      alias: { type: string, optional: true }
      count: { type: int, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    transitions:
      make: { kind: initial, to: OPEN, required_inputs: [tags], optional_inputs: [level, holder, count] }
      shut: { kind: external, from: OPEN, to: DONE }
"#;

    /// The second version, its description given: `holder` renamed
    /// `person`, `count` made text, `note` added, and a backfill of each.
    fn held_v2(description: &str) -> String {
        format!(
            r#"
module: things
categories: [live, closed]
enumerations:
  Level: [STAFF, COLLABORATOR]
types:
  Thing:
    description: {description}
    tracking: record
    attributes:
      level: {{ type: Level, optional: true }}
      tags: {{ type: "string[]" }}
      person: {{ type: string, optional: true }}
      alias: {{ type: string, optional: true }}
      count: {{ type: string, optional: true }}
      note: {{ type: string, optional: true }}
    states:
      OPEN: {{ description: Open., category: live }}
      DONE: {{ description: Done., category: closed, final: true }}
    transitions:
      make: {{ kind: initial, to: OPEN, required_inputs: [tags], optional_inputs: [level, person, count, note] }}
      shut: {{ kind: external, from: OPEN, to: DONE }}
migration:
  description: The second version.
  renamed_attributes:
    Thing: {{ holder: person }}
  backfill:
    Thing: {{ level: 'Level.STAFF', tags: '{{"x"}}', person: alias, count: '"c"', note: '"n"' }}
"#
        )
    }

    /// A backfill replacing a value an object holds, as the mappings before
    /// it left it, names the object under `backfill_rewrites` beside
    /// `mapping:backfill`, which names every object it writes: a held value
    /// replaced, an empty set and a held one, and a value a rename carried,
    /// cleared. A value it leaves as it was is neither; an attribute the
    /// version adds, or whose type it changes, starts absent, so its
    /// backfill fills. Published again, the backfill runs no more and
    /// rewrites nothing (ADR-0231, ADR-0230 decision 4).
    #[test]
    fn a_backfill_rewriting_a_held_value_is_named_apart_from_a_fill() {
        let lib = Library::load(&[("things.yaml".into(), HELD_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let mut make =
            |inputs: serde_json::Value| created(&req(&mut s, "make", ("Thing", true), inputs));
        let a = make(json!({"level": "COLLABORATOR", "tags": [], "holder": "ana", "count": 1}));
        let b = make(json!({"level": "STAFF", "tags": ["x"]}));
        let c = make(json!({"tags": ["y"], "count": 2}));
        let report = things_published(&mut s, &held_v2("A thing."));
        let named = |code: &str| ids(&report, code);
        for (attr, written, rewritten) in [
            ("level", vec![&a, &c], vec![&a]),
            ("tags", vec![&a, &c], vec![&a, &c]),
            ("person", vec![&a], vec![&a]),
            ("count", vec![&a, &b, &c], vec![]),
            ("note", vec![&a, &b, &c], vec![]),
        ] {
            assert_eq!(
                named(&format!("mapping:backfill:Thing.{attr}")),
                written.into_iter().cloned().collect::<Vec<_>>(),
                "{attr} written"
            );
            assert_eq!(
                named(&format!("backfill_rewrites:Thing.{attr}")),
                rewritten.into_iter().cloned().collect::<Vec<_>>(),
                "{attr} rewritten: {:#?}",
                report.findings
            );
        }
        assert!(
            report
                .findings
                .iter()
                .filter(|f| f.code.starts_with("backfill_rewrites:"))
                .all(|f| f.severity == Severity::Notice)
        );
        let w = s.snapshot().unwrap();
        let held = |id: &str| {
            let o = w.whole(id).unwrap().unwrap();
            ["level", "tags", "person", "count", "note"].map(|a| crate::wire::encode(&o.attr(a)))
        };
        assert_eq!(
            held(&a),
            [
                json!("STAFF"),
                json!(["x"]),
                json!(null),
                json!("c"),
                json!("n")
            ]
        );
        assert_eq!(
            held(&b),
            [
                json!("STAFF"),
                json!(["x"]),
                json!(null),
                json!("c"),
                json!("n")
            ]
        );
        drop(w);
        let again = things_published(&mut s, &held_v2("A thing, kept."));
        assert!(
            !again
                .findings
                .iter()
                .any(|f| f.code.starts_with("backfill_rewrites:")),
            "{:#?}",
            again.findings
        );
    }

    /// The things' codes, first version: `code` a required text, which
    /// `make` takes, and `note`, which none is given.
    const CODES_V1: &str = r#"
module: things
categories: [live, closed]
types:
  Thing:
    description: A thing.
    tracking: record
    attributes:
      code: { type: string }
      note: { type: string, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    transitions:
      make: { kind: initial, to: OPEN, required_inputs: [code], optional_inputs: [note] }
      shut: { kind: external, from: OPEN, to: DONE }
"#;

    /// A migration's `clear` gives an attribute no value where its
    /// condition holds: the second version makes `code` optional and never
    /// blank, trims each code and clears each left empty, a white-space code
    /// among them, since clears run after the backfills; each cleared object
    /// is named and its migration records the write, and `A`, whose
    /// condition is unknown, is kept. Kept
    /// unchanged, the clear runs no more on the store; changed, it runs
    /// (ADR-0268, issue #82).
    #[test]
    fn a_migrations_clear_gives_an_attribute_no_value_where_its_condition_holds() {
        let lib = Library::load(&[("things.yaml".into(), CODES_V1.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let mut make = |code: &str| {
            created(&req(
                &mut s,
                "make",
                ("Thing", true),
                json!({ "code": code }),
            ))
        };
        let (empty, spaced, coded) = (make(""), make("  "), make("A"));
        let v2 = |description: &str, condition: &str| {
            CODES_V1
                .replace(
                    "description: A thing.",
                    &format!("description: {description}"),
                )
                .replace(
                    "code: { type: string }",
                    "code: { type: string, optional: true, not_blank: true }",
                )
                .replace(
                    "required_inputs: [code], optional_inputs: [note]",
                    "optional_inputs: [code, note]",
                )
                + &format!(
                    "migration:\n  description: An empty code is none.\n  backfill:\n    Thing: {{ code: 'trim(code)' }}\n  clear:\n    Thing: {{ code: '{condition}' }}\n"
                )
        };
        // `A`'s condition is unknown, its note absent, and clears nothing
        let kept = "code == \"\" or note == \"n\"";
        let report = things_published(&mut s, &v2("A thing.", kept));
        assert_eq!(
            ids(&report, "mapping:backfill:Thing.code"),
            vec![spaced.clone()]
        );
        assert_eq!(
            ids(&report, "mapping:clear:Thing.code"),
            vec![empty.clone(), spaced.clone()],
            "{:#?}",
            report.findings
        );
        let code = |s: &Store, id: &str| {
            s.snapshot()
                .unwrap()
                .whole(id)
                .unwrap()
                .unwrap()
                .attr("code")
        };
        assert_eq!(code(&s, &empty), Value::Absent);
        assert_eq!(code(&s, &spaced), Value::Absent);
        assert_eq!(code(&s, &coded), Value::Text("A".into()));
        let migrated = s
            .history(&empty)
            .unwrap()
            .into_iter()
            .find(|e| e.transition == "migrate")
            .expect("the clear's migration");
        assert_eq!(
            migrated.payload["wrote"]["code"],
            json!(null),
            "{:#?}",
            migrated.payload
        );
        assert!(
            migrated.payload["wrote"]
                .as_object()
                .is_some_and(|w| w.contains_key("code")),
            "{:#?}",
            migrated.payload
        );
        assert_eq!(
            migrated.payload["mappings"],
            json!(["mapping:clear:Thing.code"])
        );
        // kept, it runs no more
        let again = things_published(&mut s, &v2("A thing, kept.", kept));
        assert!(
            notice(&again, "migration_applied:clear:Thing.code"),
            "{:#?}",
            again.findings
        );
        assert!(ids(&again, "mapping:clear:Thing.code").is_empty());
        // changed, it runs
        let changed = things_published(&mut s, &v2("A thing, changed.", "code == \"A\""));
        assert_eq!(
            ids(&changed, "mapping:clear:Thing.code"),
            vec![coded.clone()]
        );
        assert_eq!(code(&s, &coded), Value::Absent);
    }

    /// A clear keyed by an abstract base reaches every type of its family,
    /// as a backfill does (ADR-0268 decision 7).
    #[test]
    fn a_clear_keyed_by_an_abstract_base_reaches_its_family() {
        let sub = |n: &str| {
            format!(
                "  {n}:\n    description: One {n}.\n    extends: Item\n    states:\n      OPEN: {{ description: Open., category: live }}\n      DONE: {{ description: Done., category: closed, final: true }}\n    transitions:\n      make: {{ kind: initial, to: OPEN, required_inputs: [code] }}\n      shut: {{ kind: external, from: OPEN, to: DONE }}\n"
            )
        };
        let v1 = format!(
            "module: things\ncategories: [live, closed]\ntypes:\n  Item:\n    description: An item.\n    abstract: true\n    tracking: record\n    attributes:\n      code: {{ type: string }}\n{}{}",
            sub("Thing"),
            sub("Gadget")
        );
        let lib = Library::load(&[("things.yaml".into(), v1.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let thing = created(&req(&mut s, "make", ("Thing", true), json!({ "code": "" })));
        let gadget = created(&req(
            &mut s,
            "make",
            ("Gadget", true),
            json!({ "code": "" }),
        ));
        let v2 = v1.replace(
            "code: { type: string }",
            "code: { type: string, optional: true }",
        ) + "migration:\n  description: An empty code is none.\n  clear:\n    Item: { code: 'code == \"\"' }\n";
        let report = things_published(&mut s, &v2);
        let mut cleared = ids(&report, "mapping:clear:Item.code");
        cleared.sort();
        let mut both = vec![thing.clone(), gadget.clone()];
        both.sort();
        assert_eq!(cleared, both, "{:#?}", report.findings);
        let w = s.snapshot().unwrap();
        for id in [&thing, &gadget] {
            assert_eq!(w.whole(id).unwrap().unwrap().attr("code"), Value::Absent);
        }
    }

    /// A value a move carried into its target is held there, so a backfill
    /// of the target replacing it is a rewrite (ADR-0231 decision 1).
    #[test]
    fn a_backfill_replacing_a_value_a_move_carried_is_a_rewrite() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let migration = format!("{SPLIT}  backfill:\n    AccessGrant: {{ person: '\"zed\"' }}\n");
        let (change, v) = grants_change(&mut s, &grants_v2(&migration));
        let (verdict, report) = approve(&mut s, &change, v);
        let report = report.unwrap();
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let moved = vec![viewer.clone(), revoked.clone()];
        assert_eq!(ids(&report, "mapping:backfill:AccessGrant.person"), moved);
        assert_eq!(ids(&report, "backfill_rewrites:AccessGrant.person"), moved);
        let w = s.snapshot().unwrap();
        for (id, person) in [(&viewer, "zed"), (&admin, "ben"), (&revoked, "zed")] {
            assert_eq!(
                w.whole(id).unwrap().unwrap().attr("person"),
                Value::Text(person.into())
            );
        }
    }

    /// The grants' examples for the second version: a viewer's role grant
    /// made under the version before, the change published over it, is a
    /// grant of leave to read after, and is revoked as one; `state` is the
    /// state the example expects.
    fn grants_migrating(state: &str) -> String {
        format!(
            r#"
examples_for: grants
examples:
  a_viewers_role_grant_from_before_reads_leave_after:
    description: A viewer's role grant made under the version before is a grant of leave to read after, and is revoked.
    before: {{ source: [grants-v1.yaml] }}
    steps:
      - request: {{ type: RoleGrant, transition: grant, as: grant, inputs: {{ person: ana, role: leave.viewer }} }}
      - publish: {{ version: change }}
    request: {{ object: grant, transition: revoke }}
    expect: {{ verdict: applied, state: {state}, values: {{ scope: leave }} }}
"#
        )
    }

    /// A dry run of a source given whole, over a store's installed version.
    fn dry_whole(s: &Store, source: &[(&str, &str)]) -> PublishReport {
        let source: Vec<(String, String)> = source
            .iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect();
        let w = s.snapshot().unwrap();
        dry_run(
            &w,
            &Draft {
                change_id: None,
                source: &source,
                source_ref: Some("git:grants@2"),
                source_digest: None,
                actor: OPERATOR,
            },
        )
        .unwrap()
    }

    fn fatal_codes(r: &PublishReport) -> Vec<String> {
        r.findings
            .iter()
            .filter(|f| f.severity == Severity::Fatal)
            .map(|f| format!("{}: {}", f.code, f.message))
            .collect()
    }

    /// A change carrying the files its migration example starts from runs
    /// the example over an empty store: the role grant made under the version
    /// before is migrated by the change and revoked under it. The example is
    /// held to its expectation, is not run without the file, and the file is
    /// stored with the version and never installed as a module of it
    /// (ADR-0232 decisions 1 to 3).
    #[test]
    fn a_migration_example_starts_at_the_version_its_change_carries() {
        let lib = Library::load(&[]).unwrap();
        let s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let v2 = grants_v2(SPLIT);
        let examples = grants_migrating("REVOKED");
        let source = [
            ("grants", v2.as_str()),
            ("grants.examples", examples.as_str()),
            ("grants-v1.yaml", GRANTS_V1),
        ];
        let report = dry_whole(&s, &source);
        assert!(fatal_codes(&report).is_empty(), "{:#?}", report.findings);
        let wrong = grants_migrating("HELD");
        let report = dry_whole(
            &s,
            &[
                ("grants", &v2),
                ("grants.examples", &wrong),
                ("grants-v1.yaml", GRANTS_V1),
            ],
        );
        let fatal = fatal_codes(&report);
        assert!(
            fatal.len() == 1
                && fatal[0].starts_with("example_failed: grants.examples:")
                && fatal[0].contains("a_viewers_role_grant_from_before_reads_leave_after"),
            "{fatal:#?}"
        );
        let report = dry_whole(&s, &[("grants", &v2), ("grants.examples", &examples)]);
        let fatal = fatal_codes(&report);
        assert!(
            fatal.len() == 1
                && fatal[0].starts_with("example_not_run:")
                && fatal[0].contains("the version before's file grants-v1.yaml"),
            "{fatal:#?}"
        );
        // drafted, submitted and approved through the requests over a store
        // holding the version before's grants, the file carried under its
        // file name, and the grants moved by the version, not the file
        let (mut s, [viewer, ..]) = grants();
        let files: serde_json::Map<String, Json> = source
            .iter()
            .map(|(n, t)| (n.to_string(), Json::String(t.to_string())))
            .collect();
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": files, "source_ref": "git:grants@2"}),
        ));
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        // the moved type kept retired, as a dropped type is, and never
        // declared again by the carried file
        let declared = |lib: &Library| lib.type_("RoleGrant").is_some_and(|t| !t.retired);
        assert!(!declared(&s.lib), "the carried file was installed");
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&viewer).unwrap().unwrap().type_, "AccessGrant");
        drop(w);
        let installed = s.library_at(s.lib.version).unwrap().unwrap();
        assert!(installed.type_("AccessGrant").is_some());
        assert!(!declared(&installed), "the carried file was installed");
        assert!(
            installed.source.iter().all(|(n, _)| n != "grants-v1.yaml"),
            "{:?}",
            installed.source.iter().map(|f| &f.0).collect::<Vec<_>>()
        );
    }

    /// A draft takes a carried file beside the version's own, never alone.
    #[test]
    fn a_draft_takes_a_carried_file_beside_the_version_and_not_alone() {
        let lib = Library::load(&[]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let v = req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"grants-v1.yaml": GRANTS_V1}, "source_ref": "git:grants@2"}),
        );
        assert!(
            matches!(&v, Verdict::InvalidInput { inputs, .. } if inputs == &["source"]),
            "{v:?}"
        );
    }

    /// Only an example starting at the version before publishes the change,
    /// in one of its own steps (ADR-0232 decision 4).
    #[test]
    fn only_an_example_starting_before_publishes_the_change_once() {
        let lib = Library::load(&[]).unwrap();
        let s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let v2 = grants_v2(SPLIT);
        let cases = [
            (
                "      - publish: { version: change }\n",
                "",
                "publishes the change, which only an example starting at the version before does",
            ),
            (
                "",
                "    before: { source: [grants-v1.yaml] }\n",
                "publishes the change in 0 of its steps; it publishes it in one",
            ),
            (
                "      - publish: { version: change }\n      - publish: { version: change }\n",
                "    before: { source: [grants-v1.yaml] }\n",
                "publishes the change in 2 of its steps; it publishes it in one",
            ),
        ];
        for (steps, before, said) in cases {
            let examples = format!(
                "examples_for: grants\nexamples:\n  a_grant:\n    description: A grant.\n{before}    steps:\n      - request: {{ type: AccessGrant, transition: grant, as: g, inputs: {{ person: ana, scope: leave, level: READ }} }}\n{steps}    request: {{ object: g, transition: revoke }}\n    expect: {{ verdict: applied, state: REVOKED }}\n"
            );
            let report = dry_whole(
                &s,
                &[
                    ("grants", &v2),
                    ("grants.examples", &examples),
                    ("grants-v1.yaml", GRANTS_V1),
                ],
            );
            assert!(
                fatal_codes(&report)
                    .iter()
                    .any(|f| f.starts_with("check:names") && f.contains(said)),
                "{said}: {:#?}",
                fatal_codes(&report)
            );
        }
        let setup = "examples_for: grants\nsetups:\n  granted:\n    description: Granted.\n    steps:\n      - publish: { version: change }\nexamples:\n  a_grant:\n    description: A grant.\n    request: { type: AccessGrant, transition: grant, inputs: { person: ana, scope: leave, level: READ } }\n    expect: { verdict: applied, state: HELD }\n";
        let report = dry_whole(&s, &[("grants", &v2), ("grants.examples", setup)]);
        assert!(
            fatal_codes(&report)
                .iter()
                .any(|f| f.starts_with("check:names")
                    && f.contains(
                        "which only the steps of an example starting at the version before do"
                    )),
            "{:#?}",
            fatal_codes(&report)
        );
    }

    /// A reference to an object that moves keeps its value where it now
    /// references the type the object enters, its key naming that type's
    /// table; one referencing an object that enters a type it cannot hold
    /// refuses the publish (ADR-0229 decision 5).
    #[test]
    fn a_reference_to_a_moved_object_follows_it_or_refuses_the_publish() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let review = created(&req(
            &mut s,
            "open",
            ("Review", true),
            json!({"grant": viewer}),
        ));
        let (change, v) = grants_change(&mut s, &grants_v2(SPLIT));
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        let r = w.whole(&review).unwrap().unwrap();
        assert_eq!(r.attr("grant"), Value::Object(viewer.clone()));
        // the review took no migration: its values did not change
        assert_eq!(w.events_of(&review).unwrap().len(), 1);
        drop(w);
        let v = req(&mut s, "close", (&review, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        // a review of the administrator's grant, which enters a type its
        // reference cannot hold
        let (mut s, [_, admin_too, _]) = grants();
        let held = created(&req(
            &mut s,
            "open",
            ("Review", true),
            json!({"grant": admin_too}),
        ));
        let text = grants_v2(SPLIT);
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"grants": &text}, "source_ref": "git:grants@1"}),
        ));
        assert_eq!(
            req(&mut s, "submit", (&change, false), json!({})),
            refused("dry_run_clean")
        );
        let report = run_on(&s, &change, "grants", &text);
        assert_eq!(ids(&report, "moved_reference:Review.grant"), vec![held]);
        let _ = (admin, revoked);
    }

    /// A pending proposal on an object that moves is invalidated, though its
    /// target takes a transition of the same name: it was proposed under the
    /// old type's rules (ADR-0229 decision 4).
    #[test]
    fn a_pending_proposal_on_a_moved_object_is_invalidated() {
        let (mut s, [viewer, _, _]) = grants();
        let proposal = Request {
            transition: "revoke".into(),
            actor: OPERATOR.into(),
            object_id: Some(viewer.clone()),
            type_: None,
            inputs: Default::default(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let proposal = created(&request(&mut s, &proposal).unwrap().unwrap());
        let (change, v) = grants_change(&mut s, &grants_v2(SPLIT));
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        assert_eq!(
            ids(&report.unwrap(), "proposals_invalidated"),
            vec![proposal.clone()]
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&proposal).unwrap().unwrap().state, "INVALIDATED");
    }

    /// A moved object's standing admissions admitted its old type's
    /// invariants and are discharged by the move, and a violation of its
    /// target's invariant is a decision an `admit` resolves (ADR-0229
    /// decision 4).
    #[test]
    fn a_moved_objects_admissions_are_discharged_and_its_targets_judged_afresh() {
        let (mut s, [viewer, _, revoked]) = grants();
        let odd = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "dan", "role": "x"}),
        ));
        // a version that admits the odd grant's violation of a new invariant
        let admitting = GRANTS_V1
            .replace(
                "categories: [live, closed]\n",
                "categories: [live, closed]\nenumerations:\n  Why: [LEGACY]\n",
            )
            .replace(
                "    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person, role] }\n",
                "    invariants:\n      known_role: { description: A role is known., expression: role != \"x\" }\n    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person, role] }\n",
            )
            + "migration:\n  description: Admits the odd role.\n  admit:\n    - { invariant: RoleGrant.known_role, reason: Why.LEGACY }\n";
        let (change, v) = grants_change(&mut s, &admitting);
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        {
            let w = s.snapshot().unwrap();
            let o = w.whole(&odd).unwrap().unwrap();
            assert!(w.parts(o).unwrap().admissions.contains("known_role"));
        }
        // the move into a target whose own invariant of the same name the
        // identity grants break, which the version admits: another rule, so
        // the old admission covers none of it
        let moving = grants_v2(&format!(
            "{SPLIT}  admit:\n    - {{ invariant: AccessGrant.known_role, reason: Why.LEGACY }}\n"
        ))
        .replace(
            "enumerations:\n  Level: [READ, WRITE, ADMIN]\n",
            "enumerations:\n  Level: [READ, WRITE, ADMIN]\n  Why: [LEGACY]\n",
        )
        .replace(
            "    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person, scope, level] }\n",
            "    invariants:\n      known_role: { description: A grant is not of identity., expression: scope != \"identity\" }\n    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person, scope, level] }\n",
        );
        let (change, v) = grants_change(&mut s, &moving);
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let report = report.unwrap();
        assert_eq!(
            ids(&report, "discharged:RoleGrant.known_role"),
            vec![odd.clone()]
        );
        assert_eq!(
            ids(&report, "invariant:AccessGrant.known_role"),
            vec![revoked.clone(), odd.clone()]
        );
        let w = s.snapshot().unwrap();
        let o = w.whole(&odd).unwrap().unwrap();
        let held: Vec<&String> = w.parts(o).unwrap().admissions.iter().collect();
        assert_eq!(held, ["known_role"]);
        // and as the store holds them: the old admission discharged, the new
        // one standing
        let standing: i64 = s
            .conn()
            .query_row(
                "SELECT count(*) FROM of_admission WHERE object_id = ?1 AND discharged_position IS NULL",
                [&odd],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(standing, 1);
        let mv = w.events_of(&odd).unwrap().pop().unwrap();
        assert_eq!(mv.payload["discharges"], json!(["known_role"]));
        assert_eq!(mv.payload["admits"], json!(["known_role"]));
        let v = w.whole(&viewer).unwrap().unwrap();
        assert!(w.parts(v).unwrap().admissions.is_empty());
    }

    /// An erased object moves erased: its personal attributes stay absent in
    /// its target, and a later write of one is refused (ADR-0229 decision 4).
    #[test]
    fn an_erased_object_moves_erased() {
        let personal = |text: &str| {
            text.replace(
                "      person: { type: string, indexed: true }\n",
                "      person: { type: string, indexed: true, personal: true, optional: true }\n",
            )
            .replace(
                "      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }\n",
                "      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n",
            )
        };
        // a personal alias the move gives from the role, which is not
        let v2 = personal(&grants_v2(&SPLIT.replace(
            "          level: 'if role",
            "          alias: role\n          level: 'if role",
        )))
            .replace(
                "      level: { type: Level }\n",
                "      level: { type: Level }\n      alias: { type: string, personal: true, optional: true }\n",
            )
            .replace(
                "      end: { kind: external, from: ACTIVE, to: ENDED }\n",
                "      end: { kind: external, from: ACTIVE, to: ENDED }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n",
            );
        let lib = Library::load(&[("grants.yaml".into(), personal(GRANTS_V1))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "ana", "role": "leave.viewer"}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let ben = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "ben", "role": "leave.viewer"}),
        ));
        let (change, v) = grants_change(&mut s, &v2);
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        let o = w.whole(&ana).unwrap().unwrap();
        assert_eq!(o.type_, "AccessGrant");
        assert!(o.attr("person").is_absent());
        assert!(
            o.attr("alias").is_absent(),
            "an erased object's personal value is never given"
        );
        assert_eq!(
            o.attr("level"),
            Value::Member {
                enumeration: "Level".into(),
                member: "READ".into()
            }
        );
        assert!(w.parts(o).unwrap().erased);
        let b = w.whole(&ben).unwrap().unwrap();
        assert_eq!(b.attr("alias"), Value::Text("leave.viewer".into()));
        drop(w);
        let v = req(&mut s, "forget", (&ana, false), json!({"reason": "again"}));
        assert!(
            matches!(v, Verdict::Satisfied { .. }),
            "an erasure reaches it in its target: {v:?}"
        );
    }

    /// An erasure after a move reaches what the object held before it: each
    /// earlier event judged under the type it was of then, so a personal
    /// value the move left behind, and a personal input of a transition its
    /// target lacks, leave the log too (ADR-0229 decisions 3 and 4).
    #[test]
    fn an_erasure_after_a_move_reaches_what_the_object_held_before_it() {
        let v1 = GRANTS_V1
            .replace(
                "      person: { type: string, indexed: true }\n      role: { type: string, indexed: true }\n",
                "      person: { type: string, indexed: true, personal: true, optional: true }\n      role: { type: string, indexed: true }\n      phone: { type: string, personal: true, optional: true }\n",
            )
            .replace(
                "      grant: { kind: initial, to: HELD, required_inputs: [person, role] }\n",
                "      grant: { kind: initial, to: HELD, required_inputs: [role], optional_inputs: [person, phone] }\n      note: { kind: internal, from: HELD, inputs: { remark: { type: string, personal: true } } }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n",
            );
        let v2 = grants_v2(SPLIT)
            .replace(
                "      person: { type: string, indexed: true }\n",
                "      person: { type: string, indexed: true, personal: true, optional: true }\n",
            )
            .replace(
                "      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }\n",
                "      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n",
            )
            .replace(
                "      end: { kind: external, from: ACTIVE, to: ENDED }\n",
                "      end: { kind: external, from: ACTIVE, to: ENDED }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n",
            );
        let lib = Library::load(&[("grants.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "Ana", "role": "leave.viewer", "phone": "555"}),
        ));
        created(&req(
            &mut s,
            "note",
            (&ana, false),
            json!({"remark": "Ana's own words"}),
        ));
        let (change, v) = grants_change(&mut s, &v2);
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let history = s.history(&ana).unwrap();
        let (granted, noted) = (&history[0], &history[1]);
        assert_eq!(granted.transition, "grant");
        for (part, name) in [
            ("inputs", "person"),
            ("inputs", "phone"),
            ("wrote", "person"),
            ("wrote", "phone"),
        ] {
            assert_eq!(
                granted.payload[part][name],
                json!(null),
                "the grant's {part}.{name}"
            );
        }
        assert_eq!(granted.payload["inputs"]["role"], json!("leave.viewer"));
        assert_eq!(noted.transition, "note");
        assert_eq!(
            noted.payload["inputs"]["remark"],
            json!(null),
            "the note's remark"
        );
    }

    /// A move's writes are its target's, judged under the version it
    /// installed: `alias`, personal in the type a customer moves into and
    /// given by the move, then unmarked or dropped by the next version, is in
    /// no row or past event of the erased object, the move's own included
    /// (ADR-0229 decision 3, ADR-0209 decision 2).
    #[test]
    fn a_value_a_move_wrote_while_personal_is_erasable() {
        let client = SHOP_V1
            .replace("  Customer:\n    description: A customer.\n", "  Client:\n    description: A client.\n")
            .replace(
                "      nick: { type: string, optional: true }\n",
                "      nick: { type: string, optional: true }\n      alias: { type: string, optional: true, personal: true }\n",
            );
        let moved = format!(
            "{client}migration:\n  description: Customers are clients.\n  moved_types:\n    Customer: [ {{ to: Client, attributes: {{ alias: name }} }} ]\n"
        );
        let unmarked = client.replace(
            "alias: { type: string, optional: true, personal: true }",
            "alias: { type: string, optional: true }",
        );
        let dropped = client.replace(
            "      alias: { type: string, optional: true, personal: true }\n",
            "",
        );
        // and one it renames, the target keeping none by the name it left
        let renamed = |text: &str| {
            text.replace("      nick: { type: string, optional: true }\n", "")
                .replace("[name, nick, tier, size]", "[name, tier, size]")
                .replace("attributes: { alias: name }", "attributes: { alias: nick }")
        };
        for (what, moved, text) in [
            ("renamed, unmarked", renamed(&moved), renamed(&unmarked)),
            ("renamed, dropped", renamed(&moved), renamed(&dropped)),
            ("unmarked", moved.clone(), unmarked),
            ("dropped", moved, dropped),
        ] {
            let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"name": "Ana", "nick": "Ana"}),
            ));
            for (text, at) in [(&moved, "git:shop@2"), (&text, "git:shop@3")] {
                let change = created(&req(
                    &mut s,
                    "draft",
                    (crate::model::DECLARATION_CHANGE, true),
                    json!({"source": {"shop": text}, "source_ref": at}),
                ));
                created(&req(&mut s, "submit", (&change, false), json!({})));
                let v = s
                    .snapshot()
                    .unwrap()
                    .whole(&change)
                    .unwrap()
                    .unwrap()
                    .version;
                let (verdict, report) = approve(&mut s, &change, v);
                assert!(
                    matches!(verdict, Verdict::Satisfied { .. }),
                    "{what} at {at}: {verdict:?} {report:#?}"
                );
            }
            let mv = s
                .history(&ana)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == "migrate")
                .expect("the move");
            assert_eq!(mv.payload["moved"]["to"], json!("Client"), "{what}");
            assert_eq!(mv.payload["wrote"]["alias"], json!("Ana"), "{what}");
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let held: Option<String> = s
                .conn()
                .query_row("SELECT alias FROM t_client WHERE id = ?1", [&ana], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(held, None, "{what}: the alias column");
            let mv = s
                .history(&ana)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == "migrate")
                .unwrap();
            assert_eq!(
                mv.payload["wrote"]["alias"],
                json!(null),
                "{what}: the move's write"
            );
        }
    }

    /// A version moving a type another module of the installed version
    /// declared is checked against that module, the module moving it one
    /// the version before had or one new in the version: a personal value
    /// carried into an attribute that is not, and a type that does not move
    /// yet, each refuse the publish as within one module (ADR-0229
    /// decisions 6 and 7).
    #[test]
    fn a_move_of_another_modules_type_is_checked_against_that_module() {
        let roles = GRANTS_V1
            .replace("module: grants\n", "module: roles\n")
            .split("  Review:\n")
            .next()
            .unwrap()
            .to_string();
        let kept = "
module: grants
categories: [live, closed]
types:
  AdminGrant:
    description: An administrator's grant.
    tracking: record
    attributes:
      person: { type: string, indexed: true }
    states:
      ACTIVE: { description: Active., category: live }
      ENDED: { description: Ended., category: closed, final: true }
    transitions:
      grant: { kind: initial, to: ACTIVE, required_inputs: [person] }
      end: { kind: external, from: ACTIVE, to: ENDED }
";
        let marked = roles.replace(
            "person: { type: string, indexed: true }",
            "person: { type: string, indexed: true, personal: true }",
        );
        let actor = roles.replace(
            "      role: { type: string, indexed: true }\n",
            "      role: { type: string, indexed: true }\n      login: { type: identity, actor_kind: human, optional: true }\n",
        );
        let carried =
            "carries person, personal in RoleGrant, into AccessGrant.person, which is not";
        let unmovable = "the migration moves RoleGrant, an actor's type";
        let text = grants_v2(SPLIT);
        for (what, installed, want) in [
            (
                "a personal value, by a module the version before had",
                vec![("roles", &marked), ("grants", &kept.to_string())],
                carried,
            ),
            (
                "a personal value, by a module new in the version",
                vec![("roles", &marked)],
                carried,
            ),
            (
                "an actor's type, by a module the version before had",
                vec![("roles", &actor), ("grants", &kept.to_string())],
                unmovable,
            ),
            (
                "an actor's type, by a module new in the version",
                vec![("roles", &actor)],
                unmovable,
            ),
        ] {
            let files: Vec<(String, String)> = installed
                .iter()
                .map(|(m, t)| (m.to_string(), t.to_string()))
                .collect();
            let lib = Library::load(&files).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            created(&req(
                &mut s,
                "grant",
                ("RoleGrant", true),
                json!({"person": "ana", "role": "leave.viewer"}),
            ));
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"grants": &text}, "source_ref": "git:grants@2"}),
            ));
            let report = run_on(&s, &change, "grants", &text);
            assert!(report.fatal(), "{what}: {report:#?}");
            assert!(
                report.findings.iter().any(|f| f.severity == Severity::Fatal
                    && f.code == "check:names"
                    && f.message.contains(want)),
                "{what}: {:#?}",
                report.findings
            );
            // the submit runs the dry run, which refuses it
            assert_eq!(
                req(&mut s, "submit", (&change, false), json!({})),
                refused("dry_run_clean"),
                "{what}"
            );
        }
    }

    /// An object erased before its type moves has what its target newly
    /// marks personal redacted, judged against the type it left: `nick`,
    /// not personal in `Customer`, personal in `Client`, a type new in the
    /// version or one it kept, is in no event of the erased customer after
    /// the move (publish-and-import.md §1 step 5, D527).
    #[test]
    fn a_moved_erased_object_has_what_its_target_newly_marks_personal_redacted() {
        let customer =
            &SHOP_V1[SHOP_V1.find("  Customer:\n").unwrap()..SHOP_V1.find("  Coupon:\n").unwrap()];
        let client = customer
            .replace(
                "  Customer:\n    description: A customer.\n",
                "  Client:\n    description: A client.\n",
            )
            .replace(
                "nick: { type: string, optional: true }",
                "nick: { type: string, optional: true, personal: true }",
            );
        let moved = format!(
            "{}migration:\n  description: Customers are clients.\n  moved_types:\n    Customer: [ {{ to: Client }} ]\n",
            SHOP_V1.replace(customer, &client)
        );
        let kept = SHOP_V1.replace("  Coupon:\n", &format!("{client}  Coupon:\n"));
        // and one the move gives the target by another name
        let renaming = moved
            .replace(
                "nick: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true, personal: true }",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [name, alias, tier, size]",
            )
            .replace(
                "[ { to: Client } ]",
                "[ { to: Client, attributes: { alias: nick } } ]",
            );
        // and one renamed by a version before the move
        let handled = SHOP_V1
            .replace(
                "nick: { type: string, optional: true }",
                "handle: { type: string, optional: true }",
            )
            .replace("[name, nick, tier, size]", "[name, handle, tier, size]");
        let nicked = format!(
            "{SHOP_V1}migration:\n  description: A handle is a nick.\n  renamed_attributes:\n    Customer: {{ handle: nick }}\n"
        );
        for (what, v1, published) in [
            ("a new type", SHOP_V1.to_string(), vec![&moved]),
            ("a type kept", kept, vec![&moved]),
            ("another name", SHOP_V1.to_string(), vec![&renaming]),
            ("renamed before", handled, vec![&nicked, &moved]),
        ] {
            let lib = Library::load(&[("shop.yaml".into(), v1)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                if what == "renamed before" {
                    json!({"name": "Ana", "handle": "ana-nick"})
                } else {
                    json!({"name": "Ana", "nick": "ana-nick"})
                },
            ));
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let held = |s: &Store| format!("{:?}", s.history(&ana).unwrap()).contains("ana-nick");
            assert!(held(&s), "{what}: before");
            let texts: Vec<&str> = published.iter().map(|t| t.as_str()).collect();
            published_in_turn(&mut s, &texts);
            let w = s.snapshot().unwrap();
            let o = w.whole(&ana).unwrap().unwrap();
            assert_eq!(o.type_, "Client", "{what}");
            assert!(o.attr("nick").is_absent(), "{what}");
            drop(w);
            assert!(!held(&s), "{what}");
            let transitions: Vec<String> = s
                .history(&ana)
                .unwrap()
                .into_iter()
                .map(|e| e.transition)
                .collect();
            assert_eq!(
                transitions.last().map(String::as_str),
                Some("redact"),
                "{what}"
            );
        }
    }

    const DESK: &str = r#"module: desk
categories: [live, closed]
types:
  Employee:
    description: An employee.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      hire: { kind: initial, to: ON, required_inputs: [code] }
      leave: { kind: external, from: [ON], to: OFF }
  Customer:
    description: A customer.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [code] }
      leave: { kind: external, from: [ON], to: OFF }
  Ticket:
    description: A ticket.
    tracking: record
    attributes:
      customer: { reference: Customer }
      owner: { reference: Employee, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [customer], optional_inputs: [owner] }
      close: { kind: external, from: [OPEN], to: DONE }
"#;

    /// A reference a mapping writes holds an object of the type it
    /// references: a ticket's customer given to `owner`, a reference to an
    /// employee, by a backfill or by a move's attributes, refuses the
    /// publish, the value fitting a reference by its kind alone (ADR-0229
    /// decision 5).
    #[test]
    fn a_reference_a_mapping_writes_holds_the_type_it_references() {
        let case = DESK[DESK.find("  Ticket:\n").unwrap()..].replace(
            "  Ticket:\n    description: A ticket.\n",
            "  Case:\n    description: A case.\n",
        );
        let backfilled = format!(
            "{DESK}migration:\n  description: Each ticket's owner is its customer.\n  backfill:\n    Ticket: {{ owner: customer }}\n"
        );
        let moved = format!(
            "{}{case}migration:\n  description: Tickets are cases.\n  moved_types:\n    Ticket: [ {{ to: Case, attributes: {{ owner: customer }} }} ]\n",
            &DESK[..DESK.find("  Ticket:\n").unwrap()]
        );
        for (what, text, code) in [
            ("a backfill", backfilled, "mapping_reference:Ticket.owner"),
            ("a move", moved, "mapping_reference:Case.owner"),
        ] {
            let lib = Library::load(&[("desk.yaml".into(), DESK.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            created(&req(
                &mut s,
                "hire",
                ("Employee", true),
                json!({"code": "e1"}),
            ));
            let customer = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"code": "c1"}),
            ));
            let ticket = created(&req(
                &mut s,
                "open",
                ("Ticket", true),
                json!({"customer": customer}),
            ));
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"desk": &text}, "source_ref": "git:desk@2"}),
            ));
            let report = run_on(&s, &change, "desk", &text);
            assert!(report.fatal(), "{what}: {report:#?}");
            assert_eq!(ids(&report, code), vec![ticket.clone()], "{what}");
        }
    }

    /// A change's dry run over the grants, drafted and never submitted.
    fn grants_dry(s: &mut Store, text: &str) -> PublishReport {
        let change = created(&req(
            s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"grants": text}, "source_ref": "git:grants@1"}),
        ));
        run_on(s, &change, "grants", text)
    }

    /// Every object of a moved type meets exactly one entry, in a state its
    /// entry places, holding what its target requires: an object no entry
    /// takes, one two take, one in a state with no place, and a required
    /// attribute left absent each refuse the publish, naming the objects
    /// (ADR-0229 decision 2).
    #[test]
    fn a_move_refuses_an_object_without_one_entry_a_state_or_a_required_value() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let none = grants_dry(
            &mut s,
            &grants_v2(&SPLIT.replace("where: role == \"admin\"", "where: role == \"x\"")),
        );
        assert!(none.fatal());
        assert_eq!(ids(&none, "moved_type:RoleGrant"), vec![admin.clone()]);
        let twice = grants_dry(
            &mut s,
            &grants_v2(&SPLIT.replace("where: role != \"admin\"", "where: role != \"x\"")),
        );
        assert_eq!(
            ids(&twice, "moved_type_twice:RoleGrant"),
            vec![admin.clone()]
        );
        let placed = grants_dry(
            &mut s,
            &grants_v2(&SPLIT.replace("        states: { HELD: ACTIVE, REVOKED: ENDED }\n", "")),
        );
        assert_eq!(
            ids(&placed, "moved_state:RoleGrant.HELD"),
            vec![admin.clone()]
        );
        let absent = grants_dry(
            &mut s,
            &grants_v2(&SPLIT.replace(
                "          level: 'if role == \"leave.viewer\" then Level.READ else Level.WRITE'\n",
                "",
            )),
        );
        assert_eq!(
            ids(&absent, "required_absent:AccessGrant.level"),
            vec![viewer.clone(), revoked.clone()]
        );
        // none of it moved anything
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&viewer).unwrap().unwrap().type_, "RoleGrant");
    }

    /// Two removed types merge into one new type, and a removed type merges
    /// into one the version keeps, whose own objects take no migration
    /// (ADR-0229 decision 2).
    #[test]
    fn a_move_merges_types_into_a_new_one_and_into_one_kept() {
        let temp = "  TempGrant:\n    description: A role held for a while.\n    tracking: record\n    attributes:\n      person: { type: string, indexed: true }\n    states:\n      HELD: { description: Held., category: live }\n      REVOKED: { description: Revoked., category: closed, final: true }\n    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person] }\n";
        let v1 = format!("{GRANTS_V1}{temp}");
        let lib = Library::load(&[("grants.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let role = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "ana", "role": "leave.viewer"}),
        ));
        let held = created(&req(
            &mut s,
            "grant",
            ("TempGrant", true),
            json!({"person": "ben"}),
        ));
        let merge = "  moved_types:\n    RoleGrant:\n      - to: AccessGrant\n        attributes: { scope: '\"leave\"', level: Level.READ }\n    TempGrant:\n      - to: AccessGrant\n        attributes: { scope: '\"temp\"', level: Level.READ }\n";
        let (change, v) = grants_change(&mut s, &grants_v2(merge));
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        for (id, scope) in [(&role, "leave"), (&held, "temp")] {
            let o = w.whole(id).unwrap().unwrap();
            assert_eq!(
                (o.type_.as_str(), o.attr("scope")),
                ("AccessGrant", Value::Text(scope.into()))
            );
        }
        drop(w);
        // into a type the version keeps: the first version holds an access
        // grant of its own beside the role it merges
        let access = "  AccessGrant:\n    description: A level in a scope a person holds.\n    tracking: record\n    attributes:\n      person: { type: string, indexed: true }\n      scope: { type: string, indexed: true }\n      level: { type: Level }\n    states:\n      HELD: { description: Held., category: live }\n      REVOKED: { description: Revoked., category: closed, final: true }\n    transitions:\n      grant: { kind: initial, to: HELD, required_inputs: [person, scope, level] }\n      revoke: { kind: external, from: HELD, to: REVOKED, proposable: true }\n";
        let v1 = format!("{GRANTS_V1}{access}").replace(
            "categories: [live, closed]\n",
            "categories: [live, closed]\nenumerations:\n  Level: [READ, WRITE, ADMIN]\n",
        );
        let lib = Library::load(&[("grants.yaml".into(), v1)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let role = created(&req(
            &mut s,
            "grant",
            ("RoleGrant", true),
            json!({"person": "ana", "role": "leave.viewer"}),
        ));
        let kept = created(&req(
            &mut s,
            "grant",
            ("AccessGrant", true),
            json!({"person": "cy", "scope": "identity", "level": "ADMIN"}),
        ));
        let into_kept = "  moved_types:\n    RoleGrant:\n      - to: AccessGrant\n        attributes: { scope: '\"leave\"', level: Level.READ }\n";
        let (change, v) = grants_change(&mut s, &grants_v2(into_kept));
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&role).unwrap().unwrap().type_, "AccessGrant");
        assert_eq!(w.of_type("AccessGrant").unwrap().len(), 2);
        // the kept grant took no migration
        assert_eq!(w.events_of(&kept).unwrap().len(), 1);
    }

    /// A publish whose install fails once every object has moved installs
    /// nothing: each object of the removed type is where it was, and the
    /// same approval, unfaulted, installs it (ADR-0229 decision 10).
    #[cfg(feature = "faults")]
    #[test]
    fn a_publish_whose_install_fails_moves_nothing() {
        let (mut s, [viewer, admin, revoked]) = grants();
        let (change, v) = grants_change(&mut s, &grants_v2(SPLIT));
        crate::request::faults::set(Some("publish_error:install"));
        let failed = s.publish(OPERATOR, &change, v);
        crate::request::faults::set(None);
        assert!(failed.is_err(), "{failed:?}");
        assert_eq!(s.lib.version, 1);
        {
            let w = s.snapshot().unwrap();
            for id in [&viewer, &admin, &revoked] {
                let o = w.whole(id).unwrap().unwrap();
                assert_eq!(o.type_, "RoleGrant", "{id}");
                assert!(
                    w.events_of(id)
                        .unwrap()
                        .iter()
                        .all(|e| e.transition != "migrate")
                );
            }
            assert!(
                w.of_type("AccessGrant").is_err() || w.of_type("AccessGrant").unwrap().is_empty()
            );
        }
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&viewer).unwrap().unwrap().type_, "AccessGrant");
    }

    /// Assets of two kinds, `tag` declared on their abstract base, each
    /// kind erasable; `personal` marks the base's `tag`.
    fn assets(personal: bool) -> String {
        let mut text = format!(
            "\nmodule: assets\ncategories: [live, closed]\ntypes:\n  Asset:\n    description: An asset.\n    abstract: true\n    tracking: record\n    attributes:\n      tag: {{ type: string, optional: true{} }}\n",
            if personal { ", personal: true" } else { "" }
        );
        for (t, st) in [("Laptop", "IN_USE"), ("Server", "RACKED")] {
            text += &format!(
                "  {t}:\n    description: A {}.\n    extends: Asset\n    states:\n      {st}: {{ category: live }}\n      GONE: {{ category: closed, final: true }}\n    transitions:\n      receive: {{ kind: initial, to: {st}, optional_inputs: [tag] }}\n      dispose: {{ kind: external, from: [{st}], to: GONE }}\n      forget: {{ kind: erasure, inputs: {{ reason: {{ type: string }} }} }}\n",
                t.to_lowercase()
            );
        }
        text
    }

    /// `assets` with the base's `tag` renamed `label` by a rename keyed by
    /// the base.
    fn assets_relabelled(personal: bool) -> String {
        assets(personal)
            .replace("      tag: {", "      label: {")
            .replace("[tag]", "[label]")
            + "migration:\n  description: A tag is a label.\n  renamed_attributes:\n    Asset: { tag: label }\n"
    }

    /// A rename keyed by an abstract base reaches every object of its
    /// family: each kind's value and write index are carried under the new
    /// name, its column renamed in its own table, and no kind's attribute
    /// is noticed as dropped (`publish-and-import.md` §1 step 5, ADR-0147).
    #[test]
    fn a_rename_keyed_by_an_abstract_base_reaches_its_family() {
        let lib = Library::load(&[("assets.yaml".into(), assets(false))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let laptop = created(&req(
            &mut s,
            "receive",
            ("Laptop", true),
            json!({"tag": "L-1"}),
        ));
        let server = created(&req(
            &mut s,
            "receive",
            ("Server", true),
            json!({"tag": "S-1"}),
        ));
        let written = |s: &Store, id: &str, a: &str| {
            s.snapshot()
                .unwrap()
                .whole(id)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .writes
                .get(a)
                .copied()
        };
        let was = [laptop.clone(), server.clone()].map(|id| written(&s, &id, "tag"));
        assert!(was.iter().all(Option::is_some), "{was:?}");
        let v2 = assets_relabelled(false);
        let change = created(&req(
            &mut s,
            "draft",
            (crate::model::DECLARATION_CHANGE, true),
            json!({"source": {"assets": v2}, "source_ref": "git:assets@2"}),
        ));
        let report = run_on(&s, &change, "assets", &v2);
        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(
            !codes.iter().any(|c| c.starts_with("possible_rename:")),
            "{codes:?}"
        );
        created(&req(&mut s, "submit", (&change, false), json!({})));
        let v = s
            .snapshot()
            .unwrap()
            .whole(&change)
            .unwrap()
            .unwrap()
            .version;
        let (verdict, report) = approve(&mut s, &change, v);
        assert!(
            matches!(verdict, Verdict::Satisfied { .. }),
            "{verdict:?} {report:#?}"
        );
        let w = s.snapshot().unwrap();
        for (id, want) in [(&laptop, "L-1"), (&server, "S-1")] {
            let o = w.whole(id).unwrap().unwrap();
            assert_eq!(o.attr("label"), Value::Text(want.into()), "{}", o.type_);
            assert!(o.attr("tag").is_absent(), "{}", o.type_);
        }
        drop(w);
        let now = [laptop.clone(), server.clone()].map(|id| written(&s, &id, "label"));
        assert_eq!(now, was);
        assert!(
            [&laptop, &server]
                .iter()
                .all(|id| written(&s, id, "tag").is_none())
        );
    }

    /// A possible rename is noticed on each kind of a family whose value no
    /// rename carries, never on the abstract base, which holds no objects,
    /// as the checker notices it: renames keyed by every kind leave none.
    #[test]
    fn a_possible_rename_is_noticed_on_each_kind_and_not_on_its_abstract_base() {
        let lib = Library::load(&[("assets.yaml".into(), assets(false))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(
            &mut s,
            "receive",
            ("Laptop", true),
            json!({"tag": "L-1"}),
        ));
        let labelled = assets(false)
            .replace("      tag: {", "      label: {")
            .replace("[tag]", "[label]");
        let keyed = |renames: &str| {
            format!(
                "{labelled}migration:\n  description: A tag is a label.\n  renamed_attributes:\n{renames}"
            )
        };
        for (v2, want) in [
            (
                keyed("    Laptop: { tag: label }\n    Server: { tag: label }\n"),
                vec![],
            ),
            (
                keyed("    Laptop: { tag: label }\n"),
                vec!["possible_rename:Server.tag"],
            ),
            (
                labelled.clone(),
                vec!["possible_rename:Laptop.tag", "possible_rename:Server.tag"],
            ),
        ] {
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"assets": v2}, "source_ref": "git:assets@2"}),
            ));
            let report = run_on(&s, &change, "assets", &v2);
            let mut codes: Vec<&str> = report
                .findings
                .iter()
                .map(|f| f.code.as_str())
                .filter(|c| c.starts_with("possible_rename:"))
                .collect();
            codes.sort_unstable();
            assert_eq!(codes, want, "{v2}");
        }
    }

    /// A value written while not personal, then renamed by its abstract
    /// base into an attribute the version marks personal, leaves no copy in
    /// an event written under its old name once erased, as a rename keyed
    /// by the type itself leaves none (ADR-0146 decision 2, ADR-0147).
    #[test]
    fn an_erasure_reaches_a_value_its_base_renamed_into_a_personal_attribute() {
        let lib = Library::load(&[("assets.yaml".into(), assets(false))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let laptop = created(&req(
            &mut s,
            "receive",
            ("Laptop", true),
            json!({"tag": "L-1"}),
        ));
        published_as(&mut s, "assets", &[&assets_relabelled(true)]);
        assert!(!copies(&s, &laptop, "tag").is_empty());
        created(&req(
            &mut s,
            "forget",
            (&laptop, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(copies(&s, &laptop, "tag"), vec![]);
        assert_eq!(copies(&s, &laptop, "label"), vec![]);
    }
    /// A proposal filed while its transition's effect passed an input into
    /// a contact's personal attribute is reached by the contact's erasure
    /// after a version drops the call, its inputs being what that version's
    /// effect would have passed (`DESIGN.md` §8, ADR-0299 decision 5, D715).
    #[test]
    fn an_erasure_reaches_a_proposal_its_filing_version_would_have_called() {
        const CRM: &str = r#"
module: crm
categories: [live, closed]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      email: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      set_email: { kind: internal, from: [ACTIVE], required_inputs: [email], only_via: [Customer.update], description: Sets the email. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Customer:
    description: A customer.
    tracking: record
    attributes:
      contact: { reference: Contact }
    states:
      OPEN: { category: live, description: Open. }
      CLOSED: { category: closed, final: true, description: Closed. }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [contact], description: Opens one. }
      close: { kind: external, from: [OPEN], to: CLOSED, description: Closes it. }
      update: { kind: internal, from: [OPEN], proposable: true, inputs: { address: { type: string } }, description: Updates the contact's email., effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }
"#;
        let v2 = CRM
            .replace(
                ", effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }",
                " }",
            )
            .replace(", only_via: [Customer.update]", "");
        let lib = Library::load(&[("crm.yaml".into(), CRM.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(&mut s, "add", ("Contact", true), json!({})));
        let customer = created(&req(
            &mut s,
            "open",
            ("Customer", true),
            json!({"contact": ana}),
        ));
        let r = Request {
            transition: "update".into(),
            actor: OPERATOR.into(),
            object_id: Some(customer.clone()),
            type_: None,
            inputs: json!({"address": "ana@example.org"})
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let proposal = created(&request(&mut s, &r).unwrap().unwrap());
        published_as(&mut s, "crm", &[&v2]);
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let w = s.snapshot().unwrap();
        let p = w.whole(&proposal).unwrap().unwrap();
        assert_eq!(p.attr("inputs"), Value::Text("{}".into()), "{}", p.state);
        drop(w);
        // filed while the email was not personal, the version marking it so
        // and dropping the call; and filed before a version moves the
        // contact into another type and drops the call
        let unmarked = CRM.replace(
            "email: { type: string, optional: true, personal: true }",
            "email: { type: string, optional: true }",
        );
        let moved = v2.replace("  Contact:\n", "  Person:\n").replace(
            "      contact: { reference: Contact }",
            "      contact: { reference: Person }",
        ) + "migration:\n  description: A contact is a person.\n  moved_types:\n    Contact: [ { to: Person } ]\n";
        // and filed while the email was a mail, the version renaming it
        let mailed = CRM
            .replace(
                "email: { type: string, optional: true, personal: true }",
                "mail: { type: string, optional: true }",
            )
            .replace("required_inputs: [email]", "required_inputs: [mail]")
            .replace(
                "inputs: { email: inputs.address }",
                "inputs: { mail: inputs.address }",
            );
        let renamed = v2.clone()
            + "migration:\n  description: The mail is an email.\n  renamed_attributes:\n    Contact: { mail: email }\n";
        // a move in one version and a rename in the next; and an input the
        // callee writes into what a version renames and marks
        let person = |text: &str| {
            text.replace("  Contact:\n", "  Person:\n").replace(
                "      contact: { reference: Contact }",
                "      contact: { reference: Person }",
            )
        };
        let plain = v2
            .replace(
                "email: { type: string, optional: true, personal: true }",
                "mail: { type: string, optional: true }",
            )
            .replace("required_inputs: [email]", "required_inputs: [mail]");
        let moved_mail = person(&plain)
            + "migration:\n  description: A contact is a person.\n  moved_types:\n    Contact: [ { to: Person } ]\n";
        let moved_email = person(&v2)
            + "migration:\n  description: The mail is an email.\n  renamed_attributes:\n    Person: { mail: email }\n";
        let written = mailed.replace(
            "set_email: { kind: internal, from: [ACTIVE], required_inputs: [mail], only_via: [Customer.update], description: Sets the email. }",
            "set_email: { kind: internal, from: [ACTIVE], inputs: { to: { type: string } }, only_via: [Customer.update], description: Sets the email., effect: [ { assign: { location: mail, expr: inputs.to } } ] }",
        )
        .replace("inputs: { mail: inputs.address }", "inputs: { to: inputs.address }");
        let renamed_note = renamed.clone();
        // the rename first, and a move that renames
        let mail_email = renamed.clone();
        let email_moved = person(&v2)
            + "migration:\n  description: A contact is a person.\n  moved_types:\n    Contact: [ { to: Person } ]\n";
        let moved_renaming = person(&v2)
            + "migration:\n  description: A contact is a person.\n  moved_types:\n    Contact: [ { to: Person, attributes: { email: mail } } ]\n";
        for (what, v1, published) in [
            ("marked later", unmarked, vec![v2.clone()]),
            ("moved", CRM.to_string(), vec![moved]),
            ("renamed", mailed.clone(), vec![renamed]),
            (
                "moved, then renamed",
                mailed.clone(),
                vec![moved_mail, moved_email],
            ),
            (
                "renamed, then moved",
                mailed.clone(),
                vec![mail_email, email_moved],
            ),
            ("renamed by its move", mailed.clone(), vec![moved_renaming]),
            ("written into it", written, vec![renamed_note]),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), v1)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(&mut s, "add", ("Contact", true), json!({})));
            let customer = created(&req(
                &mut s,
                "open",
                ("Customer", true),
                json!({"contact": ana}),
            ));
            let r = Request {
                object_id: Some(customer.clone()),
                ..r.clone()
            };
            let proposal = created(&request(&mut s, &r).unwrap().unwrap());
            let texts: Vec<&str> = published.iter().map(String::as_str).collect();
            published_as(&mut s, "crm", &texts);
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let w = s.snapshot().unwrap();
            let p = w.whole(&proposal).unwrap().unwrap();
            assert_eq!(
                p.attr("inputs"),
                Value::Text("{}".into()),
                "{what}: {}",
                p.state
            );
        }
    }

    /// An erasure takes the erased person's values out of proposals on other
    /// objects and leaves everyone else's, whatever a version since renamed,
    /// dropped, reused or moved: a proposal is judged by the versions from
    /// the one it was filed under to the one that decided it, each call's
    /// target read by the names that version gave (`DESIGN.md` §8, ADR-0300,
    /// D746). In each case Ana's customer and Bo's hold alike proposals, and
    /// Ana is erased.
    #[test]
    fn an_erasure_leaves_another_persons_proposals_as_they_are() {
        const CRM: &str = r#"
module: crm
categories: [live, closed]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      email: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      set_email: { kind: internal, from: [ACTIVE], required_inputs: [email], only_via: [Customer.update], description: Sets the email. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Customer:
    description: A customer.
    tracking: record
    attributes:
      contact: { reference: Contact }
      referrer: { reference: Contact, optional: true }
    states:
      OPEN: { category: live, description: Open. }
      CLOSED: { category: closed, final: true, description: Closed. }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [contact], optional_inputs: [referrer], description: Opens one. }
      close: { kind: external, from: [OPEN], to: CLOSED, description: Closes it. }
      refer: { kind: internal, from: [OPEN], optional_inputs: [referrer], description: Records who referred it. }
      update: { kind: internal, from: [OPEN], proposable: true, inputs: { address: { type: string }, memo: { type: string } }, description: Updates the contact's email., effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }
"#;
        let migrated = |text: String, what: &str| {
            format!("{text}migration:\n  description: The customers change.\n{what}")
        };
        // the reference renamed
        let person = CRM
            .replace(
                "      contact: { reference: Contact }",
                "      person: { reference: Contact }",
            )
            .replace("required_inputs: [contact]", "required_inputs: [person]")
            .replace("target: contact,", "target: person,");
        let renamed = migrated(
            person.clone(),
            "  renamed_attributes:\n    Customer: { contact: person }\n",
        );
        // then its old name given to who referred the customer
        let reused = migrated(
            person
                .replace(
                    "      referrer: { reference: Contact, optional: true }",
                    "      contact: { reference: Contact, optional: true }",
                )
                .replace("optional_inputs: [referrer]", "optional_inputs: [contact]"),
            "  renamed_attributes:\n    Customer: { referrer: contact }\n",
        );
        // the freed name given to a reference of its own
        let added = person
            .replace(
                "      referrer: { reference: Contact, optional: true }",
                "      referrer: { reference: Contact, optional: true }\n      contact: { reference: Contact, optional: true }",
            )
            .replace(
                "refer: { kind: internal, from: [OPEN], optional_inputs: [referrer]",
                "refer: { kind: internal, from: [OPEN], optional_inputs: [referrer, contact]",
            );
        // the call in a loop over the contacts it holds, by a path and by no
        // path, and a version dropping the call
        let call = "effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ]";
        let looped = CRM
            .replace(
                call,
                "effect: [ { foreach: { item: c, array: contacts, limit: 5, steps: [ { call: { target: c, transition: set_email, inputs: { email: inputs.address } } } ] } } ]",
            )
            .replace(
                "      referrer: {",
                "      contacts: { reference: \"Contact[]\", opposite: held_by }\n      referrer: {",
            )
            .replace(
                "      email: {",
                "      held_by: { reference: Customer, opposite: contacts, optional: true }\n      email: {",
            )
            .replace(
                "      leave: {",
                "      join: { kind: internal, from: [ACTIVE], optional_inputs: [held_by], description: Joins a customer. }\n      leave: {",
            );
        let computed = looped.replace(
            "array: contacts,",
            "array: \"if true then contacts else contacts\",",
        );
        let uncalled = looped
            .replace(
                ", effect: [ { foreach: { item: c, array: contacts, limit: 5, steps: [ { call: { target: c, transition: set_email, inputs: { email: inputs.address } } } ] } } ]",
                "",
            )
            .replace(", only_via: [Customer.update]", "");
        // the loop's set dropped, with the end that stores it or without
        let unpaired = CRM
            .replace(&format!(", {call}"), "")
            .replace(", only_via: [Customer.update]", "");
        let unset = uncalled
            .replace(
                "      contacts: { reference: \"Contact[]\", opposite: held_by }\n",
                "",
            )
            .replace(", opposite: contacts", "");
        // the call to whom each names, read through the set
        let mated = |text: &str| {
            text.replace(
                "      email: {",
                "      mate: { reference: Contact, optional: true }\n      email: {",
            )
            .replace("target: c,", "target: c.mate,")
            .replace(
                "optional_inputs: [held_by]",
                "optional_inputs: [held_by, mate]",
            )
        };
        let (mates, unmated) = (mated(&looped), mated(&unpaired));
        let pathed = mates
            .replace("array: contacts,", "array: contacts.mate,")
            .replace("target: c.mate,", "target: c,");
        // who referred the customer, dropped with the call to them
        let unreferred = unpaired
            .replace("      referrer: { reference: Contact, optional: true }\n", "")
            .replace("optional_inputs: [referrer], description: Opens", "description: Opens")
            .replace("      refer: { kind: internal, from: [OPEN], optional_inputs: [referrer], description: Records who referred it. }\n", "");
        // an input the call does not read, dropped
        let dropped = CRM.replace(
            "address: { type: string }, memo: { type: string }",
            "address: { type: string }",
        );
        // the reference dropped with the call, or made another kind of
        // attribute, what it named left in the log
        let bare = CRM
            .replace("      contact: { reference: Contact }\n", "")
            .replace("required_inputs: [contact], ", "")
            .replace(", effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }", " }")
            .replace(", only_via: [Customer.update]", "");
        let retyped = bare
            .replace(
                "      referrer: {",
                "      contact: { type: string, optional: true }\n      referrer: {",
            )
            .replace(
                "optional_inputs: [referrer], description: Opens",
                "optional_inputs: [contact, referrer], description: Opens",
            );
        // a derived attribute the call went through, dropped
        let through = CRM
            .replace("    states:\n      OPEN: { category: live", "    derived_attributes:\n      reached: { description: Whom it reaches., expression: contact }\n    states:\n      OPEN: { category: live")
            .replace("target: contact,", "target: reached,");
        // a path through another object, whose own reference is renamed
        let through_account = CRM
            .replace("  Customer:\n", "  Account:\n    description: A customer's account.\n    tracking: record\n    attributes:\n      holder: { reference: Contact }\n    states:\n      ON: { category: live, description: On. }\n      OFF: { category: closed, final: true, description: Off. }\n    transitions:\n      begin: { kind: initial, to: ON, required_inputs: [holder], description: Begins one. }\n      end: { kind: external, from: [ON], to: OFF, description: Ends it. }\n  Customer:\n")
            .replace("      referrer: { reference: Contact, optional: true }", "      referrer: { reference: Contact, optional: true }\n      account: { reference: Account, optional: true }")
            .replace("optional_inputs: [referrer], description: Opens", "optional_inputs: [referrer, account], description: Opens")
            .replace("target: contact,", "target: account.holder,");
        let account_renamed = migrated(
            through_account
                .replace(
                    "      holder: { reference: Contact }",
                    "      owner: { reference: Contact }",
                )
                .replace("required_inputs: [holder]", "required_inputs: [owner]")
                .replace("target: account.holder,", "target: account.owner,"),
            "  renamed_attributes:\n    Account: { holder: owner }\n",
        );
        // the customer moved into another type
        let moved = migrated(
            CRM.replace("  Customer:\n", "  Client:\n")
                .replace("Customer.update", "Client.update"),
            "  moved_types:\n    Customer: [ { to: Client } ]\n",
        );
        // the call once reached whoever referred the customer
        let referred = CRM.replace("target: contact,", "target: referrer,");
        let cleared = referred
            .replace(
                "      referrer: { reference: Contact, optional: true }",
                "      referrer: { reference: Contact, optional: true }\n      nobody: { reference: Contact, optional: true }",
            )
            .replace(
                "      refer: {",
                "      unrefer: { kind: internal, from: [OPEN], description: Forgets who referred it., effect: [ { assign: { location: referrer, expr: nobody } } ] }\n      refer: {",
            );
        let kept = CRM.to_string();
        for (text, absent) in [
            (&unpaired, "contacts"),
            (&unset, "contacts"),
            (&unmated, "contacts"),
            (&unreferred, "referrer"),
        ] {
            assert!(!text.contains(absent) && !text.contains("effect"), "{text}");
        }
        for (what, v1, published, after, decided) in [
            ("nothing published", CRM, vec![], false, false),
            ("renamed, filed before", CRM, vec![&renamed], false, false),
            ("renamed, filed after", CRM, vec![&renamed], true, false),
            ("renamed, decided before", CRM, vec![&renamed], false, true),
            (
                "reused, filed before",
                CRM,
                vec![&renamed, &reused],
                false,
                false,
            ),
            (
                "reused, filed after",
                CRM,
                vec![&renamed, &reused],
                true,
                false,
            ),
            (
                "reused, decided before",
                CRM,
                vec![&renamed, &reused],
                false,
                true,
            ),
            ("an input dropped", CRM, vec![&dropped], false, true),
            ("moved", CRM, vec![&moved], false, true),
            ("the reference dropped", CRM, vec![&bare], false, false),
            (
                "the reference dropped, decided",
                CRM,
                vec![&bare],
                false,
                true,
            ),
            (
                "renamed, then dropped",
                CRM,
                vec![&renamed, &bare],
                false,
                false,
            ),
            ("the reference retyped", CRM, vec![&retyped], false, false),
            (
                "a derivation renamed under",
                &through,
                vec![&renamed],
                false,
                false,
            ),
            (
                "retargeted, filed after",
                &referred,
                vec![&kept],
                true,
                false,
            ),
            (
                "retargeted, decided before",
                CRM,
                vec![&referred],
                false,
                true,
            ),
            (
                "a path's end renamed",
                &through_account,
                vec![&account_renamed],
                false,
                true,
            ),
            (
                "the freed name given anew",
                CRM,
                vec![&renamed, &added],
                false,
                false,
            ),
            ("a loop", &looped, vec![], false, false),
            (
                "a loop, its version gone by",
                &looped,
                vec![&uncalled],
                false,
                false,
            ),
            ("a computed loop", &computed, vec![], false, false),
            (
                "a loop unreadable since",
                &computed,
                vec![&uncalled],
                false,
                false,
            ),
            (
                "a loop unreadable since, its items alone naming them",
                &computed,
                vec![&uncalled],
                false,
                false,
            ),
            (
                "a loop, its pair dropped",
                &looped,
                vec![&unpaired],
                false,
                false,
            ),
            (
                "a loop, its pair dropped, decided",
                &looped,
                vec![&unpaired],
                false,
                true,
            ),
            (
                "a loop, its set dropped",
                &looped,
                vec![&unset],
                false,
                false,
            ),
            (
                "a loop over mates, unreadable since",
                &pathed,
                vec![&unmated],
                false,
                false,
            ),
            (
                "a loop's mates, unreadable since",
                &mates,
                vec![&unmated],
                false,
                false,
            ),
            (
                "cleared, then dropped",
                &cleared,
                vec![&unreferred],
                false,
                false,
            ),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), v1.to_string())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(&mut s, "add", ("Contact", true), json!({})));
            let bo = created(&req(&mut s, "add", ("Contact", true), json!({})));
            // each referred by the other, so a target read by the wrong
            // reference names the wrong person
            let open = |s: &mut Store, contact: &str, referrer: &str| {
                let mut inputs = json!({"contact": contact, "referrer": referrer});
                if what == "a path's end renamed" {
                    inputs["account"] = json!(created(&req(
                        s,
                        "begin",
                        ("Account", true),
                        json!({"holder": contact}),
                    )));
                }
                // no path to tell the two apart by, only what each names
                if what.contains("unreadable") {
                    inputs["referrer"] = Json::Null;
                }
                if what.contains("alone") {
                    let other = created(&req(s, "add", ("Contact", true), json!({})));
                    inputs["contact"] = json!(other);
                }
                if what == "cleared, then dropped" {
                    inputs = json!({"contact": bo, "referrer": ana});
                }
                let customer = created(&req(s, "open", ("Customer", true), inputs));
                if what.contains("mates") {
                    let other = created(&req(s, "add", ("Contact", true), json!({})));
                    created(&req(
                        s,
                        "join",
                        (&other, false),
                        json!({"held_by": customer, "mate": contact}),
                    ));
                } else if what.contains("loop") {
                    created(&req(
                        s,
                        "join",
                        (contact, false),
                        json!({"held_by": customer}),
                    ));
                }
                customer
            };
            let of_ana = open(&mut s, &ana, &bo);
            let of_bo = open(&mut s, &bo, &ana);
            if what == "cleared, then dropped" {
                created(&req(&mut s, "unrefer", (&of_bo, false), json!({})));
            }
            let file = |s: &mut Store, on: &str, address: &str| {
                let r = Request {
                    transition: "update".into(),
                    actor: OPERATOR.into(),
                    object_id: Some(on.to_string()),
                    type_: None,
                    inputs: json!({"address": address, "memo": "rang"})
                        .as_object()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
                    occurred_at: None,
                    propose: true,
                    expires_at: None,
                    expected_version: None,
                    target_version: None,
                    principal: None,
                    idempotency_key: None,
                    context: None,
                };
                created(&request(s, &r).unwrap().unwrap())
            };
            let mut filed = Vec::new();
            if !after {
                filed = vec![
                    file(&mut s, &of_ana, "ana@x.org"),
                    file(&mut s, &of_bo, "bo@x.org"),
                ];
                for p in filed.iter().filter(|_| decided) {
                    created(&req(&mut s, "reject", (p, false), json!({})));
                }
            }
            let texts: Vec<&str> = published.iter().map(|t| t.as_str()).collect();
            published_as(&mut s, "crm", &texts);
            if what == "the freed name given anew" {
                for (on, other) in [(&of_ana, &bo), (&of_bo, &ana)] {
                    created(&req(
                        &mut s,
                        "refer",
                        (on, false),
                        json!({"contact": other}),
                    ));
                }
            }
            if after {
                filed = vec![
                    file(&mut s, &of_ana, "ana@x.org"),
                    file(&mut s, &of_bo, "bo@x.org"),
                ];
            }
            let held = |s: &Store, id: &str| {
                let w = s.snapshot().unwrap();
                let p = w.whole(id).unwrap().unwrap();
                (p.state.clone(), p.attr("inputs"))
            };
            let bos = held(&s, &filed[1]);
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            assert_eq!(held(&s, &filed[1]), bos, "{what}: Bo's is left as it was");
            assert_eq!(
                held(&s, &filed[0]),
                (
                    if decided { "REJECTED" } else { "INVALIDATED" }.to_string(),
                    Value::Text(r#"{"memo":"rang"}"#.into())
                ),
                "{what}: Ana's loses her address"
            );
            let kept = format!("{:?}", s.history(&filed[0]).unwrap());
            assert!(!kept.contains("ana@x.org"), "{what}: {kept}");
        }
    }

    const CALLED: &str = r#"
module: crm
categories: [live, closed]
types:
  Account:
    description: An account.
    tracking: record
    attributes:
      contact: { reference: Contact }
    states:
      OPEN: { category: live, description: Open. }
      CLOSED: { category: closed, final: true, description: Closed. }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [contact], description: Opens it. }
      close: { kind: external, from: [OPEN], to: CLOSED, description: Closes it. }
      switch: { kind: internal, from: [OPEN], required_inputs: [contact], description: Gives it another contact. }
      relay:
        kind: internal
        from: [OPEN]
        description: Passes an address and a memo to the contact.
        inputs: { address: { type: string }, memo: { type: string } }
        effect:
          - call: { target: contact, transition: reach, inputs: { email: inputs.address, note: inputs.memo } }
  Contact:
    description: A contact.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      email: { type: string, optional: true }
      channel: { reference: Channel }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [channel], optional_inputs: [name], description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      reach:
        kind: internal
        from: [ACTIVE]
        optional_inputs: [email]
        inputs: { note: { type: string } }
        only_via: [Account.relay]
        description: Is reached, and logs the address on its channel.
        effect:
          - call: { target: channel, transition: log, inputs: { address: inputs.email } }
      ping: { kind: internal, from: [ACTIVE], description: Logs its address again., effect: [ { call: { target: channel, transition: log, inputs: { address: email } } } ] }
      hint: { kind: internal, from: [ACTIVE], inputs: { words: { type: string } }, description: Passes words to its channel., effect: [ { call: { target: channel, transition: label, inputs: { text: inputs.words } } } ] }
      tag: { kind: internal, from: [ACTIVE], description: Tags it., effect: [ { create: { type: Tag, transition: add, inputs: { contact: this }, each: tags, limit: 10 } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Channel:
    description: A channel.
    tracking: record
    attributes:
      label: { type: string }
      last: { type: string, optional: true, personal: true, external: mail }
      said: { type: string, optional: true }
    states:
      LIVE: { category: live, description: Live. }
      SHUT: { category: closed, final: true, description: Shut. }
    transitions:
      make: { kind: initial, to: LIVE, required_inputs: [label], description: Makes one. }
      shut: { kind: external, from: [LIVE], to: SHUT, description: Shuts it. }
      log: { kind: internal, from: [LIVE], inputs: { address: { type: string } }, only_via: [Contact.reach, Contact.ping], description: Logs an address., effect: [ { assign: { location: last, expr: inputs.address } } ] }
      label: { kind: internal, from: [LIVE], inputs: { text: { type: string } }, only_via: [Contact.hint], description: Notes what was said., effect: [ { assign: { location: said, expr: inputs.text } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
  Tag:
    description: A tag on a contact.
    tracking: record
    attributes:
      contact: { reference: Contact }
      text: { type: string, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [contact], optional_inputs: [text], only_via: [Contact.tag], description: Adds one. }
      drop: { kind: external, from: [ON], to: OFF, description: Drops it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
"#;

    /// What an erasure or a publish completing one takes is the erased
    /// person's alone: an account that passed Ana's address and then Bo's,
    /// and the channel both log on, keep Bo's, as Bo's contact does, whether
    /// Ana is erased before the version marks the values personal or after
    /// (`DESIGN.md` §8, `publish-and-import.md` §1, D746).
    #[test]
    fn a_redaction_leaves_another_persons_values_on_a_shared_object() {
        let marked = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(
                "inputs: { note: { type: string } }",
                "inputs: { note: { type: string, personal: true } }",
            )
            .replace(
                "      text: { type: string, optional: true }\n",
                "      text: { type: string, optional: true, personal: true }\n",
            )
            .replace(
                "      said: { type: string, optional: true }\n",
                "      said: { type: string, optional: true, personal: true }\n",
            );
        for published in [true, false] {
            let first = if published { CALLED } else { &marked };
            let lib = Library::load(&[("crm.yaml".into(), first.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "mail"}),
            ));
            let people = ["ana", "bo"].map(|who| {
                created(&req(
                    &mut s,
                    "add",
                    ("Contact", true),
                    json!({"name": who, "channel": channel}),
                ))
            });
            let account = created(&req(
                &mut s,
                "open",
                ("Account", true),
                json!({"contact": people[0]}),
            ));
            for (who, id) in ["ana", "bo"].iter().zip(&people) {
                created(&req(
                    &mut s,
                    "switch",
                    (&account, false),
                    json!({"contact": id}),
                ));
                created(&req(
                    &mut s,
                    "relay",
                    (&account, false),
                    json!({"address": format!("{who}@x.org"), "memo": format!("{who} rang")}),
                ));
                created(&req(&mut s, "ping", (id, false), json!({})));
                created(&req(
                    &mut s,
                    "hint",
                    (id, false),
                    json!({"words": format!("{who} says")}),
                ));
                created(&req(
                    &mut s,
                    "tag",
                    (id, false),
                    json!({"tags": [{"text": format!("{who} vip")}]}),
                ));
            }
            // every payload of every object that mentions Bo's, and what
            // the objects hold
            let of_bo = |s: &Store| {
                let mut out: Vec<String> = Vec::new();
                for id in [&people[1], &account, &channel] {
                    for e in s.history(id).unwrap() {
                        let p = e.payload.to_string();
                        if p.contains("bo@x.org")
                            || p.contains("bo rang")
                            || p.contains("bo says")
                            || p.contains("bo vip")
                        {
                            out.push(format!("{id} {} {p}", e.transition));
                        }
                    }
                }
                let w = s.snapshot().unwrap();
                for (id, a) in [
                    (&people[1], "email"),
                    (&people[1], "name"),
                    (&channel, "last"),
                    (&channel, "said"),
                ] {
                    out.push(format!(
                        "{id}.{a} {:?}",
                        w.whole(id).unwrap().unwrap().attr(a)
                    ));
                }
                out.push(format!(
                    "{:?}",
                    w.external_all().unwrap().keys().collect::<Vec<_>>()
                ));
                out
            };
            let before = of_bo(&s);
            assert!(before.len() > 10, "{before:#?}");
            created(&req(
                &mut s,
                "forget",
                (&people[0], false),
                json!({"reason": "asked"}),
            ));
            if published {
                published_as(&mut s, "crm", &[&marked]);
            }
            assert_eq!(of_bo(&s), before, "published: {published}");
            for id in [&people[0], &account, &channel] {
                let all = format!(
                    "{:?}",
                    s.history(id)
                        .unwrap()
                        .iter()
                        .map(|e| &e.payload)
                        .collect::<Vec<_>>()
                );
                assert!(
                    !all.contains("ana@x.org") && !all.contains("ana rang"),
                    "{id}: {all}"
                );
                crate::store::assert_log_folds(&s, id);
            }
        }
    }

    /// A publish newly marking an attribute or an input personal reaches,
    /// on an object already erased, what an erasure under the new marking
    /// would: the object's own events, its caller's event, whose inputs
    /// passed the value on, and the event it caused, which took it into an
    /// attribute personal there, which it clears; every other object it
    /// reaches records a `redact` event (`publish-and-import.md` §1,
    /// `DESIGN.md` §8, ADR-0299 decision 5, D735, D741).
    #[test]
    fn a_publish_redacts_a_newly_personal_value_in_its_callers_events() {
        let v2 = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(
                "inputs: { note: { type: string } }",
                "inputs: { note: { type: string, personal: true } }",
            )
            .replace(
                "      text: { type: string, optional: true }\n",
                "      text: { type: string, optional: true, personal: true }\n",
            )
            .replace(
                "      said: { type: string, optional: true }\n",
                "      said: { type: string, optional: true, personal: true }\n",
            )
            // the transition that passed the words on is gone, and the
            // event it wrote is judged as its version declared it
            .replace(
                "      hint: { kind: internal, from: [ACTIVE], inputs: { words: { type: string } }, description: Passes words to its channel., effect: [ { call: { target: channel, transition: label, inputs: { text: inputs.words } } } ] }\n",
                "",
            )
            .replace(", only_via: [Contact.hint]", "");
        let lib = Library::load(&[("crm.yaml".into(), CALLED.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let channel = created(&req(
            &mut s,
            "make",
            ("Channel", true),
            json!({"label": "mail"}),
        ));
        let contact = created(&req(
            &mut s,
            "add",
            ("Contact", true),
            json!({"name": "Ana", "channel": channel}),
        ));
        let account = created(&req(
            &mut s,
            "open",
            ("Account", true),
            json!({"contact": contact}),
        ));
        created(&req(
            &mut s,
            "relay",
            (&account, false),
            json!({"address": "ana@example.org", "memo": "rang"}),
        ));
        // the address again, from the attribute, by an event that wrote none,
        // and a tag an each made from a list
        created(&req(&mut s, "ping", (&contact, false), json!({})));
        created(&req(
            &mut s,
            "hint",
            (&contact, false),
            json!({"words": "rang twice"}),
        ));
        created(&req(
            &mut s,
            "tag",
            (&contact, false),
            json!({"tags": [{"text": "vip"}]}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&contact, false),
            json!({"reason": "asked"}),
        ));
        let tagged = |s: &Store| {
            s.history(&contact)
                .unwrap()
                .iter()
                .find(|e| e.transition == "tag")
                .unwrap()
                .payload["inputs"]["tags"][0]
                .clone()
        };
        assert_eq!(tagged(&s), json!({"text": "vip"}));
        // erased while neither was personal, the copies stand
        assert!(!copies(&s, &contact, "email").is_empty());
        assert!(!copies(&s, &contact, "note").is_empty());
        assert!(!copies(&s, &account, "address").is_empty());
        assert!(!copies(&s, &channel, "address").is_empty());
        assert!(!copies(&s, &channel, "last").is_empty());
        assert!(!copies(&s, &contact, "words").is_empty());
        published_as(&mut s, "crm", &[&v2]);
        for (id, name) in [
            (&contact, "email"),
            (&contact, "note"),
            (&account, "address"),
            (&account, "memo"),
            (&channel, "address"),
            (&channel, "last"),
            (&contact, "words"),
        ] {
            assert_eq!(copies(&s, id, name), vec![], "{name}");
        }
        // the list's field the version marks personal, in the contact's event
        assert_eq!(tagged(&s), json!({"text": null}));
        // the channel's copy, personal there, is cleared, and every other
        // object the redaction reached records it
        let w = s.snapshot().unwrap();
        assert!(w.whole(&channel).unwrap().unwrap().attr("last").is_absent());
        // and no lookup finds the channel by the address it held
        assert!(
            !w.external_all()
                .unwrap()
                .keys()
                .any(|(source, value)| source == "mail" && value.contains("ana@")),
            "{:?}",
            w.external_all().unwrap()
        );
        drop(w);
        for (id, names) in [
            (&account, json!(["address", "memo"])),
            (&channel, json!(["address", "last"])),
        ] {
            let history = s.history(id).unwrap();
            let redact = history.last().unwrap();
            assert_eq!(
                (redact.transition.as_str(), &redact.payload["redacted"]),
                ("redact", &names)
            );
        }
        let history = s.history(&contact).unwrap();
        let redact = history.last().unwrap();
        assert_eq!(
            (redact.transition.as_str(), &redact.payload["redacted"]),
            ("redact", &json!(["email", "note", "tags", "words"]))
        );
        crate::store::assert_log_folds(&s, &contact);
        crate::store::assert_log_folds(&s, &account);
        crate::store::assert_log_folds(&s, &channel);
        // an erasure under the new marking clears the channel's copy alike,
        // and no lookup finds the channel by it (`DESIGN.md` §8, §10)
        let lib = Library::load(&[("crm.yaml".into(), v2.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let channel = created(&req(
            &mut s,
            "make",
            ("Channel", true),
            json!({"label": "mail"}),
        ));
        let contact = created(&req(
            &mut s,
            "add",
            ("Contact", true),
            json!({"name": "Ana", "channel": channel}),
        ));
        let account = created(&req(
            &mut s,
            "open",
            ("Account", true),
            json!({"contact": contact}),
        ));
        created(&req(
            &mut s,
            "relay",
            (&account, false),
            json!({"address": "ana@example.org", "memo": "rang"}),
        ));
        let found = |s: &Store| {
            s.snapshot()
                .unwrap()
                .external_all()
                .unwrap()
                .keys()
                .any(|(source, value)| source == "mail" && value.contains("ana@"))
        };
        assert!(found(&s));
        created(&req(
            &mut s,
            "forget",
            (&contact, false),
            json!({"reason": "asked"}),
        ));
        assert!(!found(&s));
    }

    /// No copy of a value an installed version marks personal outlives its
    /// person's erasure in the log, whatever versions since renamed the
    /// attribute or moved its object, in what order, and whether the person
    /// was erased before the marking or after; another person's stands
    /// (`DESIGN.md` §8, ADR-0146 decision 2, ADR-0229, D749).
    #[test]
    fn an_erasure_reaches_a_value_renamed_and_moved_since() {
        let i = SHOP_V1.find("  Customer:\n").unwrap();
        let j = SHOP_V1.find("  Coupon:\n").unwrap();
        let shop = |type_: &str, name: &str, personal: bool, migration: &str| {
            let marked = if personal { ", personal: true" } else { "" };
            let customer = SHOP_V1[i..j]
                .replace("  Customer:\n", &format!("  {type_}:\n"))
                .replace(
                    "nick: { type: string, optional: true }",
                    &format!("{name}: {{ type: string, optional: true{marked} }}"),
                )
                .replace(
                    "[name, nick, tier, size]",
                    &format!("[name, {name}, tier, size]"),
                );
            let text = SHOP_V1.replace(&SHOP_V1[i..j], &customer);
            if migration.is_empty() {
                text
            } else {
                format!("{text}migration:\n  description: A change.\n{migration}")
            }
        };
        let renamed = |type_: &str, from: &str, to: &str| {
            format!("  renamed_attributes:\n    {type_}: {{ {from}: {to} }}\n")
        };
        let moved =
            |given: &str| format!("  moved_types:\n    Customer: [ {{ to: Client{given} }} ]\n");
        let anew = |text: &str| {
            text.replace(
                "      alias: {",
                "      nick: { type: string, optional: true }\n      alias: {",
            )
        };
        for (what, between) in [
            ("marked alone", vec![shop("Customer", "nick", true, "")]),
            (
                "renamed, then moved",
                vec![
                    shop(
                        "Customer",
                        "alias",
                        false,
                        &renamed("Customer", "nick", "alias"),
                    ),
                    shop("Client", "alias", false, &moved("")),
                    shop("Client", "alias", true, ""),
                ],
            ),
            (
                "moved, then renamed",
                vec![
                    shop("Client", "nick", false, &moved("")),
                    shop(
                        "Client",
                        "alias",
                        false,
                        &renamed("Client", "nick", "alias"),
                    ),
                    shop("Client", "alias", true, ""),
                ],
            ),
            (
                "renamed by the move",
                vec![
                    shop(
                        "Client",
                        "alias",
                        false,
                        &moved(", attributes: { alias: nick }"),
                    ),
                    shop("Client", "alias", true, ""),
                ],
            ),
            (
                "renamed by the move, then again",
                vec![
                    shop(
                        "Client",
                        "handle",
                        false,
                        &moved(", attributes: { handle: nick }"),
                    ),
                    shop(
                        "Client",
                        "alias",
                        false,
                        &renamed("Client", "handle", "alias"),
                    ),
                    shop("Client", "alias", true, ""),
                ],
            ),
            (
                "renamed by the move, its name given anew",
                vec![
                    anew(&shop(
                        "Client",
                        "alias",
                        false,
                        &moved(", attributes: { alias: nick, nick: '\"none\"' }"),
                    )),
                    anew(&shop("Client", "alias", true, "")),
                ],
            ),
            (
                "renamed and marked after a move",
                vec![
                    shop("Client", "nick", false, &moved("")),
                    shop("Client", "alias", true, &renamed("Client", "nick", "alias")),
                ],
            ),
        ] {
            for before in [false, true] {
                let lib =
                    Library::load(&[("shop.yaml".into(), shop("Customer", "nick", false, ""))])
                        .unwrap();
                let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
                let people = ["ana", "bo"].map(|who| {
                    created(&req(
                        &mut s,
                        "join",
                        ("Customer", true),
                        json!({"name": who, "nick": format!("{who}-nick")}),
                    ))
                });
                let forget = |s: &mut Store| {
                    created(&req(
                        s,
                        "forget",
                        (&people[0], false),
                        json!({"reason": "asked"}),
                    ));
                };
                if before {
                    forget(&mut s);
                }
                let texts: Vec<&str> = between.iter().map(String::as_str).collect();
                published_in_turn(&mut s, &texts);
                if !before {
                    forget(&mut s);
                }
                let held = |id: &str| format!("{:?}", s.history(id).unwrap());
                let what = format!("{what}, erased before: {before}");
                assert!(!held(&people[0]).contains("ana-nick"), "{what}");
                assert!(held(&people[1]).contains("bo-nick"), "{what}");
                // and no export gives one, of either
                let w = s.snapshot().unwrap();
                let rows = crate::export::export(&w, "log", None)
                    .unwrap()
                    .lines
                    .join("\n");
                assert!(!rows.contains("-nick"), "{what}: {rows}");
            }
        }
    }

    /// An erasure judges a moved object's values by what it was when each
    /// was written: one personal before the move and unmarked since is gone
    /// from its row, its intervals and its log, another's stands
    /// (ADR-0146 decision 2, ADR-0229, D749).
    #[test]
    fn an_erasure_judges_a_moved_objects_values_by_what_it_was() {
        let shop = |type_: &str, personal: bool, migration: &str| {
            let i = SHOP_V1.find("  Customer:\n").unwrap();
            let j = SHOP_V1.find("  Coupon:\n").unwrap();
            let marked = if personal { ", personal: true" } else { "" };
            let customer = SHOP_V1[i..j]
                .replace("  Customer:\n", &format!("  {type_}:\n"))
                .replace(
                    "tier: { type: Tier, optional: true }",
                    &format!("tier: {{ type: Tier, optional: true{marked} }}"),
                );
            SHOP_V1.replace(&SHOP_V1[i..j], &customer) + migration
        };
        let first = shop("Customer", true, "");
        let lib = Library::load(&[("shop.yaml".into(), first)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let people = ["ana", "bo"].map(|_| {
            created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"tier": "GOLD"}),
            ))
        });
        let moved = shop(
            "Client",
            true,
            "migration:\n  description: A customer is a client.\n  moved_types:\n    Customer: [ { to: Client } ]\n",
        );
        published_in_turn(&mut s, &[&moved, &shop("Client", false, "")]);
        created(&req(
            &mut s,
            "forget",
            (&people[0], false),
            json!({"reason": "asked"}),
        ));
        for (id, gone) in [(&people[0], true), (&people[1], false)] {
            let w = s.snapshot().unwrap();
            let o = w.whole(id).unwrap().unwrap();
            assert_eq!(o.attr("tier").is_absent(), gone, "the row");
            let spans = &w.parts(o).unwrap().spans["tier"];
            assert!(!spans.is_empty());
            assert!(
                spans.iter().all(|sp| sp.value.is_absent() == gone),
                "the intervals: {spans:?}"
            );
            drop(w);
            assert_eq!(copies(&s, id, "tier").is_empty(), gone, "the log");
            crate::store::assert_log_folds(&s, id);
        }
    }

    /// A contact's rating, personal, noted on its desk, whose two ratings
    /// are personal and tracked.
    const RATED: &str = r#"
module: crm
categories: [live, closed]
enumerations:
  Tier: [GOLD, SILVER]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      desk: { reference: Desk }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [desk], optional_inputs: [name], description: Adds one. }
      rate: { kind: internal, from: [ACTIVE], inputs: { tier: { type: Tier, personal: true } }, description: Rates it., effect: [ { call: { target: desk, transition: note, inputs: { tier: inputs.tier } } } ] }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Desk:
    description: A desk.
    tracking: record
    attributes:
      label: { type: string }
      tier: { type: Tier, optional: true, personal: true }
      spare: { type: Tier, optional: true, personal: true }
    states:
      LIVE: { category: live, description: Live. }
      SHUT: { category: closed, final: true, description: Shut. }
    transitions:
      make: { kind: initial, to: LIVE, required_inputs: [label], optional_inputs: [spare], description: Makes one. }
      note: { kind: internal, from: [LIVE], inputs: { tier: { type: Tier } }, only_via: [Contact.rate], description: Notes a rating., effect: [ { assign: { location: tier, expr: inputs.tier } } ] }
      mend: { kind: internal, from: [LIVE], corrects: [tier], required_inputs: [tier], inputs: { reason: { type: string, personal: true } }, description: Mends a rating noted wrongly. }
      shut: { kind: external, from: [LIVE], to: SHUT, description: Shuts it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
"#;

    /// An erasure leaves no copy of a person's value in the row, the
    /// intervals or the log of an object that noted it, whatever a version
    /// since made of it (`storage-schema.md` §9 step 12): one noted over
    /// since, one whose desk a version moved, giving it by another name, the
    /// two swapped, or copied beside its own, and one a version dropped or
    /// set aside. Another's stands, as does what a correction since said it
    /// was, or another wrote (D753, D754, D755).
    #[test]
    fn an_erasure_reaches_the_intervals_of_a_copy_another_object_holds() {
        let desk = &RATED[RATED.find("  Desk:\n").unwrap()..];
        let moved = |gives: &str, desk: &dyn Fn(&str) -> String| {
            RATED
                .replace(&RATED[RATED.find("  Desk:\n").unwrap()..], "")
                .replace("reference: Desk", "reference: Post")
                + &desk(&RATED[RATED.find("  Desk:\n").unwrap()..])
                    .replace("  Desk:\n", "  Post:\n")
                + &format!(
                    "migration:\n  description: A desk is a post.\n  moved_types:\n    Desk: [ {{ to: Post{gives} }} ]\n"
                )
        };
        let same = |d: &str| d.to_string();
        let renamed = |d: &str| {
            d.replace("      tier: {", "      grade: {")
                .replace("location: tier", "location: grade")
                .replace("[tier]", "[grade]")
        };
        let in_place = RATED.replace(desk, &renamed(desk))
            + "migration:\n  description: A tier is a grade.\n  renamed_attributes:\n    Desk: { tier: grade }\n";
        let mend = "corrects: [tier], required_inputs: [tier], ";
        let noted = ", effect: [ { assign: { location: tier, expr: inputs.tier } } ]";
        let tier = "      tier: { type: Tier, optional: true, personal: true }\n";
        let dropped = |d: &str| {
            [mend, noted, tier].iter().fold(d.to_string(), |d, part| {
                assert_eq!(d.matches(part).count(), 1, "{part}");
                d.replace(part, "")
            })
        };
        let retyped = |d: &str| {
            dropped(d).replace(
                "      spare: {",
                "      tier: { type: string, optional: true, personal: true }\n      spare: {",
            )
        };
        let in_place_of = |text: String| RATED.replace(desk, &text);
        let regraded = RATED.replace("Tier", "Grade")
            + "migration:\n  description: A tier is a grade.\n  renamed_enumerations:\n    Tier: Grade\n";
        // each case: the version published, if any, and the step since the
        // rating
        for (what, version, since) in [
            ("as it was", None, ""),
            ("noted over since", None, "rate"),
            ("renamed", Some(in_place.clone()), ""),
            ("noted over and renamed", Some(in_place), "rate"),
            ("moved", Some(moved("", &same)), ""),
            ("noted over and moved", Some(moved("", &same)), "rate"),
            (
                "moved by another name",
                Some(moved(", attributes: { grade: tier }", &renamed)),
                "",
            ),
            (
                "noted over and moved by another name",
                Some(moved(", attributes: { grade: tier }", &renamed)),
                "rate",
            ),
            ("dropped", Some(in_place_of(dropped(desk))), ""),
            (
                "noted over and dropped",
                Some(in_place_of(dropped(desk))),
                "rate",
            ),
            ("retyped", Some(in_place_of(retyped(desk))), ""),
            ("moved and dropped", Some(moved("", &dropped)), ""),
            ("mended", None, "mend"),
            ("mended and moved", Some(moved("", &same)), "mend"),
            (
                "noted over and swapped",
                Some(moved(", attributes: { tier: spare, spare: tier }", &same)),
                "rate",
            ),
            (
                "swapped",
                Some(moved(", attributes: { tier: spare, spare: tier }", &same)),
                "",
            ),
            (
                "copied",
                Some(moved(", attributes: { spare: tier }", &same)),
                "",
            ),
            ("its enumeration renamed", Some(regraded.clone()), ""),
            (
                "noted over, its enumeration renamed",
                Some(regraded.clone()),
                "rate",
            ),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), RATED.to_string())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let of = ["ana", "bo"].map(|who| {
                let desk = created(&req(
                    &mut s,
                    "make",
                    ("Desk", true),
                    json!({"label": who, "spare": "SILVER"}),
                ));
                let contact = created(&req(
                    &mut s,
                    "add",
                    ("Contact", true),
                    json!({"desk": desk}),
                ));
                created(&req(
                    &mut s,
                    "rate",
                    (&contact, false),
                    json!({"tier": "GOLD"}),
                ));
                (contact, desk)
            });
            for (_, desk) in &of {
                if since == "mend" {
                    let mended = json!({"tier": "SILVER", "reason": "wrong"});
                    created(&req(&mut s, "mend", (desk, false), mended));
                }
                if since == "rate" {
                    let other = created(&req(
                        &mut s,
                        "add",
                        ("Contact", true),
                        json!({"desk": desk}),
                    ));
                    created(&req(
                        &mut s,
                        "rate",
                        (&other, false),
                        json!({"tier": "SILVER"}),
                    ));
                }
            }
            if let Some(v) = &version {
                published_as(&mut s, "crm", &[v]);
            }
            created(&req(
                &mut s,
                "forget",
                (&of[0].0, false),
                json!({"reason": "asked"}),
            ));
            for ((_, desk), gone) in of.iter().zip([true, false]) {
                let w = s.snapshot().unwrap();
                let o = w.whole(desk).unwrap().unwrap();
                // every interval the table holds, those of a dimension the
                // installed version lacks among them
                let of_value = |v: &str| -> Vec<String> {
                    s.conn()
                        .prepare(
                            "SELECT dimension FROM of_interval WHERE object_id = ?1 AND value = ?2",
                        )
                        .unwrap()
                        .query_map([desk.as_str(), v], |r| r.get(0))
                        .unwrap()
                        .map(Result::unwrap)
                        .collect()
                };
                let golden: Vec<_> = o
                    .attrs
                    .iter()
                    .filter(|(_, v)| format!("{v:?}").contains("GOLD"))
                    .collect();
                assert_eq!(
                    of_value("GOLD").is_empty(),
                    gone || since == "mend",
                    "{what}: {:?}",
                    of_value("GOLD")
                );
                assert_eq!(
                    golden.is_empty(),
                    gone || !since.is_empty() || what.contains("dropped") || what == "retyped",
                    "{what}: the row: {golden:?}"
                );
                // the desk's own spare, and the other's rating
                let others = 1 + usize::from(!since.is_empty());
                assert!(of_value("SILVER").len() >= others, "{what}: the other's");
                drop(w);
                let log = format!("{:?}", s.history(desk).unwrap());
                assert_eq!(!log.contains("GOLD"), gone, "{what}: the log: {log}");
                assert!(log.contains("SILVER"), "{what}: the other's, in the log");
            }
        }
    }

    /// Contacts in a group, which notes the name one tells it, and an item
    /// of the group's; each type's rule as a test writes it.
    const GROUPED: &str = r#"
module: crm
categories: [live, closed]
enumerations:
  Name: [ANA]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      name: { type: Name, optional: true, personal: true, indexed: true }
      nick: { type: string, optional: true, personal: true }
      group: { reference: Group, optional: true, opposite: members }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    derived_attributes:
      known: { expression: name is not null, description: Whether it is named. }
      told: { expression: known, description: Whether it is known. }
    invariants:
      rule: { description: A rule., expression: 'CONTACT' }
    transitions:
      add: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, group], description: Adds one. }
      tell: { kind: internal, from: [ACTIVE], description: Tells its group its name., effect: [ { call: { target: group, transition: note, inputs: { who: name } } } ] }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Group:
    description: A group.
    tracking: record
    attributes:
      label: { type: string }
      owner: { reference: Contact, optional: true }
      members: { reference: 'Contact[]', opposite: group }
      last: { type: Name, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      IDLE: { category: live, REQUIRED description: Idle. }
      GONE: { category: closed, final: true, description: Gone. }
    invariants:
      rule: { description: A rule., expression: 'GROUP' }
    conditions:
      noted: { description: It was told a name., expression: last is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [label], description: Adds one. }
      note: { kind: internal, from: [ACTIVE], inputs: { who: { type: Name } }, only_via: [Contact.tell], description: Notes a name., effect: [ { assign: { location: last, expr: inputs.who } } ] }
      own: { kind: internal, from: [ACTIVE], required_inputs: [owner], description: Gives it an owner. }
      relabel: { kind: internal, from: [ACTIVE, IDLE], required_inputs: [label], description: Labels it again. }
      hush: { kind: internal, from: [IDLE], description: Clears the name., effect: [ { clear: [last] } ] }
      rest: { kind: external, from: [ACTIVE], to: IDLE, guards: { noted: deny }, description: Rests. }
      leave: { kind: external, from: [IDLE], to: GONE, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
  Item:
    description: An item.
    tracking: record
    attributes:
      group: { reference: Group }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    invariants:
      rule: { description: A rule., expression: 'ITEM' }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [group], description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
"#;

    /// Each rule that breaks where a contact's name is erased: what it reads,
    /// the placeholder it takes, and the rule.
    const RULES: &[(&str, &str, &str)] = &[
        ("its own", "CONTACT", "name is not null"),
        ("its own, by this", "CONTACT", "this.name is not null"),
        ("a derived attribute", "CONTACT", "known"),
        ("a derived attribute of one", "CONTACT", "told"),
        (
            "a reference",
            "GROUP",
            "owner is null or owner.name is not null",
        ),
        (
            "a reference's derived attribute",
            "GROUP",
            "owner is null or owner.told",
        ),
        (
            "each member",
            "GROUP",
            "all(c in members: c.name is not null)",
        ),
        (
            "a count of members",
            "GROUP",
            "count(c in members) == count(c in members where c.name is not null)",
        ),
        (
            "another contact's",
            "CONTACT",
            "none(c in Contact where c.group == group and (c.name is null) != (name is null))",
        ),
        (
            "two references",
            "ITEM",
            "group.owner is null or group.owner.name is not null",
        ),
        (
            "a reference's members",
            "ITEM",
            "all(c in group.members: c.name is not null)",
        ),
        ("a copy", "GROUP", "state != IDLE or last is not null"),
        (
            "a copy's interval",
            "GROUP",
            "state != IDLE or any(i in this.intervals(last) where i.value is not null)",
        ),
        (
            "a copy's interval, since cleared",
            "GROUP",
            "state != IDLE or any(i in this.intervals(last) where i.value is not null)",
        ),
        (
            "its own interval",
            "CONTACT",
            "any(i in this.intervals(name) where i.value is not null)",
        ),
        (
            "a reference's copy",
            "ITEM",
            "group.state != Group.IDLE or group.last is not null",
        ),
        (
            "a state's requirement",
            "REQUIRED ",
            "required_attributes: [last], ",
        ),
    ];

    /// The flow with a rule in place of one placeholder, the rest holding;
    /// a state requiring the copy, none clearing it.
    fn ruled(at: &str, rule: &str) -> String {
        let text = ["CONTACT", "GROUP", "ITEM"]
            .iter()
            .filter(|p| **p != at)
            .fold(GROUPED.replace(at, rule), |t, p| t.replace(p, "1 == 1"))
            .replace("REQUIRED ", "");
        if at == "REQUIRED " {
            let hush = text.find("      hush: {").unwrap();
            let end = hush + text[hush..].find('\n').unwrap() + 1;
            return format!("{}{}", &text[..hush], &text[end..]);
        }
        text
    }

    /// A contact, and a group that it is of, owns, and has told its name;
    /// the group idle, with an item and another contact of that name.
    fn grouped(s: &mut Store) -> [String; 2] {
        let add = |s: &mut Store, t: &str, given: Json| created(&req(s, "add", (t, true), given));
        let group = add(s, "Group", json!({"label": "x"}));
        let named = json!({"name": "ANA", "nick": "a", "group": group});
        let [ana, bo] = [0, 1].map(|_| add(s, "Contact", named.clone()));
        add(s, "Item", json!({"group": group}));
        created(&req(s, "own", (&group, false), json!({"owner": ana})));
        created(&req(s, "tell", (&ana, false), json!({})));
        created(&req(s, "rest", (&group, false), json!({})));
        created(&req(s, "leave", (&bo, false), json!({})));
        [ana, group]
    }

    /// Every object's broken rules, each of them admitted on it.
    fn admitted(s: &Store, what: &str) -> Vec<String> {
        let w = s.snapshot().unwrap();
        let mut out = Vec::new();
        for t in ["Contact", "Group", "Item"] {
            for o in w.of_type(t).unwrap() {
                let o = w.whole(&o.id).unwrap().unwrap();
                let failing = crate::request::failing_invariants(&w, o).unwrap();
                let standing = &o.held_parts().unwrap().admissions;
                let standing: Vec<String> = standing.iter().cloned().collect();
                assert_eq!(failing, standing, "{what}: {}", o.id);
                out.extend(standing.iter().map(|n| format!("{t}.{n}")));
            }
        }
        out
    }

    /// An erasure is never refused for a rule it breaks: however the rule
    /// reads what it took, its own, a copy or a copy's interval, and of
    /// whichever object, it is admitted on the object it fails on
    /// (`DESIGN.md` §8; D759). One it breaks by what else it does is not.
    #[test]
    fn an_erasure_admits_each_rule_it_breaks_however_it_reads_what_was_erased() {
        for (what, at, rule) in RULES {
            let lib = Library::load(&[("crm.yaml".into(), ruled(at, rule))])
                .unwrap_or_else(|e| panic!("{what}: {e:#?}"));
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let [ana, group] = grouped(&mut s);
            if what.ends_with("cleared") {
                created(&req(&mut s, "hush", (&group, false), json!({})));
            }
            assert_eq!(admitted(&s, what), Vec::<String>::new(), "{what}");
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            assert!(!admitted(&s, what).is_empty(), "{what}");
        }
        // one the erasure's own effect breaks, reading none of what it erased
        // or reading it too, the rule failing with it put back (F2); and one
        // failing only where both the effect and the erasure wrote
        for (rule, admits) in [
            ("label != \"gone\"", false),
            (
                "label != \"gone\" and (owner is null or owner.name is null or owner.name is not null)",
                false,
            ),
            ("label != \"gone\" or owner.name is not null", true),
        ] {
            let text = ruled("GROUP", rule).replace(
                "forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }",
                "forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them., effect: [ { call: { target: group, transition: relabel, inputs: { label: '\"gone\"' } } } ] }",
            );
            let lib = Library::load(&[("crm.yaml".into(), text)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let [ana, _] = grouped(&mut s);
            let v = req(&mut s, "forget", (&ana, false), json!({"reason": "asked"}));
            if admits {
                created(&v);
                assert_eq!(admitted(&s, rule), ["Group.rule"], "{rule}");
            } else {
                assert!(
                    matches!(v, Verdict::InvariantViolated { .. }),
                    "{rule}: {v:?}"
                );
            }
        }
    }

    /// `GROUPED` with a second name, a set of names a group is told, and
    /// transitions that mark its name and stamp or unstamp the second, the
    /// contact's erasure taking `effect` and the group `rule`.
    fn marked(rule: &str, effect: &str) -> String {
        let forget = "forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }";
        let note = "effect: [ { assign: { location: last, expr: inputs.who } } ] }";
        let last = "last: { type: Name, optional: true, personal: true }";
        let relabel = "      relabel: {";
        let mut text = ruled("GROUP", rule);
        for (from, to) in [
            ("Name: [ANA]", "Name: [ANA, BO]".to_string()),
            (
                forget,
                forget.replace("them. }", &format!("them., effect: [ {{ {effect} }} ] }}")),
            ),
            (
                note,
                note.replace(
                    " ] }",
                    ", { add: { location: names, expr: inputs.who } } ] }",
                ),
            ),
            (
                last,
                format!("{last}\n      names: {{ type: 'Name[]', personal: true }}"),
            ),
            (
                relabel,
                format!(
                    "      mark: {{ kind: internal, from: [ACTIVE, IDLE], inputs: {{ who: {{ type: Name }} }}, description: Marks a name., effect: [ {{ assign: {{ location: last, expr: inputs.who }} }} ] }}\n      stamp: {{ kind: internal, from: [ACTIVE, IDLE], description: Stamps the second name., effect: [ {{ add: {{ location: names, expr: Name.BO }} }} ] }}\n      unstamp: {{ kind: internal, from: [ACTIVE, IDLE], description: Unstamps it., effect: [ {{ remove: {{ location: names, expr: Name.BO }} }} ] }}\n{relabel}"
                ),
            ),
        ] {
            assert_eq!(text.matches(from).count(), 1, "{from}");
            text = text.replace(from, &to);
        }
        text
    }

    /// An erasure admits what it took, put back where nothing wrote it
    /// since, and no more: a copy its effect gives another value, or an
    /// element its effect takes out of a set the erasure thinned, breaks the
    /// rule whatever the erasure took, and refuses the erasure (F2).
    #[test]
    fn an_erasure_puts_back_only_what_it_took() {
        let mark = "call: { target: group, transition: mark, inputs: { who: Name.BO } }";
        let unstamp = "call: { target: group, transition: unstamp }";
        let ana_in = "state != IDLE or any(n in names where n == Name.ANA)";
        let bo_in = "state != IDLE or any(n in names where n == Name.BO)";
        for (rule, effect, admits) in [
            ("last is null or last != Name.BO", mark, false),
            (bo_in, unstamp, false),
            (ana_in, "call: { target: group, transition: stamp }", true),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), marked(rule, effect))])
                .unwrap_or_else(|e| panic!("{rule}: {e:#?}"));
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let add =
                |s: &mut Store, t: &str, given: Json| created(&req(s, "add", (t, true), given));
            let group = add(&mut s, "Group", json!({"label": "x"}));
            let ana = add(&mut s, "Contact", json!({"name": "ANA", "group": group}));
            created(&req(&mut s, "stamp", (&group, false), json!({})));
            created(&req(&mut s, "tell", (&ana, false), json!({})));
            created(&req(&mut s, "rest", (&group, false), json!({})));
            let v = req(&mut s, "forget", (&ana, false), json!({"reason": "asked"}));
            if admits {
                created(&v);
                assert_eq!(admitted(&s, rule), ["Group.rule"], "{rule}");
            } else {
                assert!(
                    matches!(v, Verdict::InvariantViolated { .. }),
                    "{rule}, {effect}: {v:?}"
                );
            }
        }
    }

    /// A publish that completes an erasure admits each rule its redaction
    /// breaks, as the erasure would have, of every object, so none is
    /// refused its next write for it (D527, D760).
    #[test]
    fn a_publish_admits_each_rule_its_redaction_breaks() {
        for (what, at, rule) in RULES {
            let v2 = ruled(at, rule);
            let v1 = v2.replace(
                "name: { type: Name, optional: true, personal: true, indexed: true }",
                "name: { type: Name, optional: true, indexed: true }",
            );
            assert_ne!(v1, v2);
            let lib = Library::load(&[("crm.yaml".into(), v1)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let [ana, group] = grouped(&mut s);
            if what.ends_with("cleared") {
                created(&req(&mut s, "hush", (&group, false), json!({})));
            }
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            assert_eq!(admitted(&s, what), Vec::<String>::new(), "{what}");
            published_as(&mut s, "crm", &[&v2]);
            assert!(!admitted(&s, what).is_empty(), "{what}");
            created(&req(
                &mut s,
                "relabel",
                (&group, false),
                json!({"label": "y"}),
            ));
        }
    }

    /// An erasure leaves another's write of the value it takes, made once a
    /// third replaced the first's: in the row a version since moved by
    /// another name, in that version's event, and in a correction's record
    /// of what it replaced; and, in such a record, what a version's backfill
    /// gave since (D754, D757).
    #[test]
    fn an_erasure_leaves_anothers_write_of_the_same_value() {
        let migrated =
            |text: String, m: &str| format!("{text}migration:\n  description: A change.\n{m}");
        let desk = RATED.find("  Desk:\n").unwrap();
        let moved = migrated(
            RATED[..desk].replace("reference: Desk", "reference: Post")
                + &RATED[desk..]
                    .replace("  Desk:\n", "  Post:\n")
                    .replace("      tier: {", "      grade: {")
                    .replace("location: tier", "location: grade")
                    .replace("[tier]", "[grade]"),
            "  moved_types:\n    Desk: [ { to: Post, attributes: { grade: tier } } ]\n",
        );
        let filled = migrated(
            RATED.to_string(),
            "  backfill:\n    Desk: { tier: Tier.SILVER }\n",
        );
        for (what, since, version) in [
            ("moved", &["SILVER", "GOLD"][..], Some(&moved)),
            ("corrected", &["SILVER", "GOLD"], None),
            ("backfilled, then corrected", &[], Some(&filled)),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), RATED.to_string())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let desk = created(&req(&mut s, "make", ("Desk", true), json!({"label": "x"})));
            let mut rate = |tier: &str| {
                let contact = created(&req(
                    &mut s,
                    "add",
                    ("Contact", true),
                    json!({"desk": desk}),
                ));
                created(&req(
                    &mut s,
                    "rate",
                    (&contact, false),
                    json!({"tier": tier}),
                ));
                contact
            };
            let ana = rate("GOLD");
            for tier in since {
                rate(tier);
            }
            if let Some(v) = version {
                published_as(&mut s, "crm", &[v]);
            }
            if what != "moved" {
                let mended = json!({"tier": "GOLD", "reason": "wrong"});
                created(&req(&mut s, "mend", (&desk, false), mended));
            }
            created(&req(
                &mut s,
                "forget",
                (&ana, false),
                json!({"reason": "asked"}),
            ));
            let history = s.history(&desk).unwrap();
            let of = |source: &str| {
                let e = history.iter().rev().find(|e| e.source == source);
                e.unwrap_or_else(|| panic!("{what}: {source}"))
                    .payload
                    .clone()
            };
            let w = s.snapshot().unwrap();
            let o = w.whole(&desk).unwrap().unwrap();
            match what {
                "moved" => {
                    assert_eq!(crate::wire::encode(&o.attr("grade")), "GOLD", "{what}");
                    assert_eq!(of("migrated")["wrote"]["grade"], "GOLD", "{what}");
                }
                "corrected" => assert_eq!(of("corrected")["corrected"]["tier"]["replaced"], "GOLD"),
                _ => assert_eq!(of("corrected")["corrected"]["tier"]["replaced"], "SILVER"),
            }
        }
    }

    /// Whatever a version since dropped, retyped, moved or renamed, at either
    /// end, an erasure leaves nothing of the value anywhere in the store: no
    /// column or table kept for history, no event and no external
    /// identifier, with the value marked personal before it or by the
    /// publish that completes it (`storage-schema.md` §9 steps 1 and 12).
    #[test]
    fn an_erasure_leaves_no_copy_a_version_kept() {
        let marked = CALLED.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        let without = |text: &str, parts: &[(&str, &str)]| {
            parts.iter().fold(text.to_string(), |t, (from, to)| {
                assert_eq!(t.matches(from).count(), 1, "{from}");
                t.replace(from, to)
            })
        };
        let last = "last: { type: string, optional: true, personal: true, external: mail }";
        let logs = ", effect: [ { assign: { location: last, expr: inputs.address } } ]";
        let holder_drops = |t: &str| without(t, &[(&format!("      {last}\n"), ""), (logs, "")]);
        let holder_retypes = |t: &str| {
            let now = "last: { type: int, optional: true, personal: true }";
            without(t, &[(last, now), (logs, "")])
        };
        let person_drops = without(
            &marked,
            &[
                (
                    "      email: { type: string, optional: true, personal: true }\n",
                    "",
                ),
                (
                    "        optional_inputs: [email]\n        inputs: { note: { type: string } }",
                    "        inputs: { note: { type: string }, email: { type: string, optional: true } }",
                ),
                (
                    "      ping: { kind: internal, from: [ACTIVE], description: Logs its address again., effect: [ { call: { target: channel, transition: log, inputs: { address: email } } } ] }\n",
                    "",
                ),
                ("Contact.reach, Contact.ping", "Contact.reach"),
            ],
        );
        let line = |t: &str| t.replace("Channel", "Line");
        let person = |t: &str| t.replace("Contact", "Person");
        let moved = |text: String, moves: &[(&str, &str)]| {
            let lines: String = moves
                .iter()
                .map(|(from, to)| format!("    {from}: [ {{ to: {to} }} ]\n"))
                .collect();
            format!("{text}migration:\n  description: A move.\n  moved_types:\n{lines}")
        };
        let to_line = &[("Channel", "Line")][..];
        let to_person = &[("Contact", "Person")][..];
        let dropped = holder_drops(&marked);
        // each case's versions, and whether the first version that marks the
        // address is published after the erasure, completing it
        for (what, texts, completes) in [
            ("as it was", vec![], false),
            ("the holder drops it", vec![dropped.clone()], false),
            (
                "the holder retypes it",
                vec![holder_retypes(&marked)],
                false,
            ),
            (
                "the holder moves",
                vec![moved(line(&marked), to_line)],
                false,
            ),
            (
                "the holder moves and drops it",
                vec![moved(line(&dropped), to_line)],
                false,
            ),
            (
                "the holder drops it, then moves",
                vec![dropped.clone(), moved(line(&dropped), to_line)],
                false,
            ),
            ("unmarked", vec![CALLED.to_string()], false),
            (
                "the person's type drops it",
                vec![person_drops.clone()],
                false,
            ),
            (
                "unmarked, then dropped",
                vec![CALLED.to_string(), person_drops.clone()],
                false,
            ),
            (
                "the person moves",
                vec![moved(person(&marked), to_person)],
                false,
            ),
            (
                "the person moves and drops it",
                vec![moved(person(&person_drops), to_person)],
                false,
            ),
            (
                "the person drops it, then moves",
                vec![
                    person_drops.clone(),
                    moved(person(&person_drops), to_person),
                ],
                false,
            ),
            (
                "the holder drops it, then adds it again",
                vec![dropped.clone(), marked.clone()],
                false,
            ),
            (
                "the holder drops it, then adds it of another type",
                vec![dropped.clone(), holder_retypes(&marked)],
                false,
            ),
            (
                "the holder drops it, adds it again and drops it",
                vec![dropped.clone(), marked.clone(), dropped.clone()],
                false,
            ),
            (
                "the person drops it, then adds it again",
                vec![person_drops.clone(), marked.clone()],
                false,
            ),
            (
                "completed, the holder adding it again",
                vec![holder_drops(CALLED), marked.clone()],
                true,
            ),
            ("completed", vec![marked.clone()], true),
            (
                "completed, the holder dropping it",
                vec![dropped.clone()],
                true,
            ),
            (
                "completed, the holder retyping it",
                vec![holder_retypes(&marked)],
                true,
            ),
            (
                "completed once the holder dropped it",
                vec![holder_drops(CALLED), dropped.clone()],
                true,
            ),
            (
                "completed, both moving",
                vec![moved(
                    person(&line(&marked)),
                    &[("Contact", "Person"), ("Channel", "Line")],
                )],
                true,
            ),
        ] {
            let first = if completes { CALLED } else { marked.as_str() };
            let lib = Library::load(&[("crm.yaml".into(), first.to_string())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "x"}),
            ));
            let contact = created(&req(
                &mut s,
                "add",
                ("Contact", true),
                json!({"channel": channel}),
            ));
            let account = created(&req(
                &mut s,
                "open",
                ("Account", true),
                json!({"contact": contact}),
            ));
            let sent = json!({"address": "ana@x.org", "memo": "rang"});
            created(&req(&mut s, "relay", (&account, false), sent));
            created(&req(&mut s, "ping", (&contact, false), json!({})));
            let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
            let forget = |s: &mut Store| {
                created(&req(
                    s,
                    "forget",
                    (&contact, false),
                    json!({"reason": "asked"}),
                ));
            };
            assert!(!stored(&s, "ana@x.org").is_empty(), "{what}");
            if completes {
                forget(&mut s);
                assert!(!stored(&s, "ana@x.org").is_empty(), "{what}");
                published_as(&mut s, "crm", &texts);
            } else {
                published_as(&mut s, "crm", &texts);
                forget(&mut s);
            }
            assert_eq!(stored(&s, "ana@x.org"), Vec::<String>::new(), "{what}");
        }
    }

    /// A copy another object's column keeps for history stays where another
    /// write replaced it before a version dropped the attribute or set it
    /// aside, and goes where one wrote it since, under the version that set
    /// it aside.
    #[test]
    fn an_erasure_leaves_a_kept_column_another_write_filled() {
        let marked = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(
                "      log: {",
                "      relabel: { kind: internal, from: [LIVE], optional_inputs: [last], description: Gives it an address. }\n      log: {",
            );
        let last = "last: { type: string, optional: true, personal: true, external: mail }";
        let logs = ", effect: [ { assign: { location: last, expr: inputs.address } } ]";
        let retyped = marked
            .replace(last, "last: { type: int, optional: true, personal: true }")
            .replace(logs, "");
        let dropped = marked
            .replace(&format!("      {last}\n"), "")
            .replace(
                ", optional_inputs: [last], description: Gives",
                ", description: Gives",
            )
            .replace(logs, "");
        for (what, text, column, before, after, left) in [
            ("dropped", &dropped, "last", None, None, None),
            (
                "written over, dropped",
                &dropped,
                "last",
                Some("bo@x.org"),
                None,
                Some("bo@x.org"),
            ),
            ("set aside", &retyped, "last__v1", None, None, None),
            (
                "set aside, written since",
                &retyped,
                "last__v1",
                None,
                Some(5),
                None,
            ),
            (
                "written over, set aside",
                &retyped,
                "last__v1",
                Some("bo@x.org"),
                None,
                Some("bo@x.org"),
            ),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), marked.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "x"}),
            ));
            let contact = created(&req(
                &mut s,
                "add",
                ("Contact", true),
                json!({"channel": channel}),
            ));
            let account = created(&req(
                &mut s,
                "open",
                ("Account", true),
                json!({"contact": contact}),
            ));
            let sent = json!({"address": "ana@x.org", "memo": "rang"});
            created(&req(&mut s, "relay", (&account, false), sent));
            if let Some(v) = before {
                created(&req(
                    &mut s,
                    "relabel",
                    (&channel, false),
                    json!({"last": v}),
                ));
            }
            published_as(&mut s, "crm", &[text]);
            if let Some(v) = after {
                created(&req(
                    &mut s,
                    "relabel",
                    (&channel, false),
                    json!({"last": v}),
                ));
            }
            created(&req(
                &mut s,
                "forget",
                (&contact, false),
                json!({"reason": "asked"}),
            ));
            let held: Option<String> = s
                .conn()
                .query_row(
                    &format!("SELECT {column} FROM t_channel WHERE id = ?1"),
                    [&channel],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(held.as_deref(), left, "{what}");
            assert_eq!(stored(&s, "ana@x.org"), Vec::<String>::new(), "{what}");
        }
    }

    /// A move takes the object's rows out of the tables that keep a set an
    /// earlier version dropped or retyped, with the set tables the type has
    /// yet and the row's own columns kept so (ADR-0229 decision 3): else the
    /// publish left a row naming none, and failed. An erasure then leaves
    /// nothing of it.
    #[test]
    fn a_move_takes_the_rows_of_a_set_a_version_dropped() {
        let set = "      phones: { type: 'string[]', personal: true }\n";
        let adds = ", effect: [ { add: { location: phones, expr: inputs.number } } ]";
        let v1 = CALLED
            .replace(
                "      name: { type: string, optional: true, personal: true }\n",
                &format!("      name: {{ type: string, optional: true, personal: true }}\n{set}"),
            )
            .replace(
                "      ping: {",
                &format!("      say: {{ kind: internal, from: [ACTIVE], inputs: {{ number: {{ type: string }} }}, description: Says.{adds} }}\n      ping: {{"),
            );
        for now in ["", "      phones: { type: 'int[]', personal: true }\n"] {
            let v2 = v1.replace(set, now).replace(adds, "");
            let v3 = v2
                .replace("  Contact:\n", "  Person:\n")
                .replace("reference: Contact", "reference: Person")
                .replace("Contact.", "Person.")
                + "migration:\n  description: A change.\n  moved_types:\n    Contact: [ { to: Person } ]\n";
            let lib = Library::load(&[("crm.yaml".into(), v1.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "x"}),
            ));
            let given = json!({"channel": channel});
            let contact = created(&req(&mut s, "add", ("Contact", true), given));
            let said = json!({"number": "ana one"});
            created(&req(&mut s, "say", (&contact, false), said));
            published_as(&mut s, "crm", &[&v2, &v3]);
            assert_eq!(stored(&s, "ana one"), ["of_event.payload"], "{now}");
            let forget = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&contact, false), forget));
            assert_eq!(stored(&s, "ana one"), Vec::<String>::new(), "{now}");
        }
    }

    /// An erasure takes its own elements out of the table that keeps a set
    /// another object's type dropped or retyped, whatever they are of, each
    /// compared as the table holds it, and leaves every other.
    #[test]
    fn an_erasure_takes_elements_of_any_type_out_of_a_kept_set() {
        for (kind, [ana, bo], other) in [
            ("int", [json!(4), json!(5)], "string"),
            ("decimal(6,2)", [json!("4.50"), json!("5.50")], "string"),
            (
                "money(USD)",
                [json!("USD 4.50"), json!("USD 5.50")],
                "string",
            ),
            ("duration", [json!("2 h"), json!("3 h")], "string"),
            ("date", [json!("2026-01-04"), json!("2026-01-05")], "int"),
            (
                "timestamp",
                [json!("2026-01-04T00:00:00Z"), json!("2026-01-05T00:00:00Z")],
                "int",
            ),
            ("Tier", [json!("GOLD"), json!("SILVER")], "int"),
            ("identity", [json!("ana@x.org"), json!("bo@x.org")], "int"),
        ] {
            let seen = |of: &str| {
                format!("      seen: {{ type: '{of}[]', optional: true, personal: true }}\n")
            };
            let adds = "{ add: { location: seen, expr: inputs.tier } }";
            let v1 = RATED
                .replace(
                    "      tier: { type: Tier, optional: true, personal: true }\n",
                    &seen(kind),
                )
                .replace("{ assign: { location: tier, expr: inputs.tier } }", adds)
                .replace(
                    "{ type: Tier, personal: true }",
                    &format!("{{ type: '{kind}', personal: true }}"),
                )
                .replace(
                    "{ tier: { type: Tier } }",
                    &format!("{{ tier: {{ type: '{kind}' }} }}"),
                )
                .replace("      mend:", "      fill: { kind: internal, from: [LIVE], optional_inputs: [seen], description: Fills it. }\n      mend:")
                .lines()
                .filter(|l| !l.starts_with("      mend:"))
                .fold(String::new(), |t, l| t + l + "\n");
            for (now, table) in [("", "t_desk__seen"), (&*seen(other), "t_desk__seen__v1")] {
                let v2 = v1
                    .replace(&seen(kind), now)
                    .replace(&format!(", effect: [ {adds} ]"), "")
                    .replace(
                        "optional_inputs: [seen], ",
                        if now.is_empty() {
                            ""
                        } else {
                            "optional_inputs: [seen], "
                        },
                    );
                let lib = Library::load(&[("crm.yaml".into(), v1.clone())])
                    .unwrap_or_else(|e| panic!("{kind}: {e:#?}"));
                let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
                let desk = created(&req(&mut s, "make", ("Desk", true), json!({"label": "x"})));
                let of = [&ana, &bo].map(|given| {
                    let contact = created(&req(
                        &mut s,
                        "add",
                        ("Contact", true),
                        json!({"desk": desk}),
                    ));
                    let rated = json!({"tier": given});
                    created(&req(&mut s, "rate", (&contact, false), rated));
                    contact
                });
                published_as(&mut s, "crm", &[&v2]);
                let kept = |s: &Store| -> Vec<i64> {
                    s.conn()
                        .prepare(&format!("SELECT ordinal FROM {table} ORDER BY ordinal"))
                        .unwrap()
                        .query_map([], |r| r.get(0))
                        .unwrap()
                        .map(Result::unwrap)
                        .collect()
                };
                assert_eq!(kept(&s), [0, 1], "{kind}, {table}");
                if !now.is_empty() {
                    let of_new = if other == "int" {
                        json!([7])
                    } else {
                        json!(["x"])
                    };
                    created(&req(
                        &mut s,
                        "fill",
                        (&desk, false),
                        json!({"seen": of_new}),
                    ));
                }
                let forget = json!({"reason": "asked"});
                created(&req(&mut s, "forget", (&of[0], false), forget));
                assert_eq!(kept(&s), [1], "{kind}, {table}");
            }
        }
    }

    /// An erasure leaves the column an attribute's earlier type was set
    /// aside in, which another's write filled before the copy was made, and
    /// clears the one the copy's own type was.
    #[test]
    fn an_erasure_leaves_a_column_set_aside_before_the_copy() {
        let last = "last: { type: string, optional: true, personal: true, external: mail }";
        let logs = ", effect: [ { assign: { location: last, expr: inputs.address } } ]";
        let text = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(
                "      log: {",
                "      relabel: { kind: internal, from: [LIVE], optional_inputs: [last], description: Gives it an address. }\n      log: {",
            );
        let number = text
            .replace(last, "last: { type: int, optional: true, personal: true }")
            .replace(logs, "");
        let lib = Library::load(&[("crm.yaml".into(), number.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let channel = created(&req(
            &mut s,
            "make",
            ("Channel", true),
            json!({"label": "x"}),
        ));
        created(&req(
            &mut s,
            "relabel",
            (&channel, false),
            json!({"last": 5}),
        ));
        published_as(&mut s, "crm", &[&text]);
        let given = json!({"channel": channel});
        let contact = created(&req(&mut s, "add", ("Contact", true), given));
        let given = json!({"contact": contact});
        let account = created(&req(&mut s, "open", ("Account", true), given));
        let sent = json!({"address": "ana@x.org", "memo": "rang"});
        created(&req(&mut s, "relay", (&account, false), sent));
        published_as(&mut s, "crm", &[&number]);
        let held = |s: &Store| -> (Option<i64>, Option<String>) {
            s.conn()
                .query_row(
                    "SELECT last__v1, last__v2 FROM t_channel WHERE id = ?1",
                    [&channel],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap()
        };
        assert_eq!(held(&s), (Some(5), Some("ana@x.org".into())));
        created(&req(
            &mut s,
            "forget",
            (&contact, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(held(&s), (Some(5), None));
    }

    /// What an erased object held in an attribute a later version dropped
    /// leaves the column of each field of a value too, and the intervals of
    /// a reference (`storage-schema.md` §9 steps 1 and 9).
    #[test]
    fn an_erasure_clears_a_dropped_values_fields_and_a_dropped_references_intervals() {
        let v1 = r#"
module: crm
categories: [live, closed]
values:
  Home: { description: A home., attributes: { street: { type: string }, town: { type: string, optional: true } } }
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string }
      home: { type: Home, optional: true, personal: true }
      phones: { type: "string[]", personal: true }
      boss: { reference: Person, optional: true, personal: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [name], optional_inputs: [home, phones, boss], description: Joins. }
      leave: { kind: external, from: [ON], to: OFF, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
"#;
        let mut v2 = v1.replace(", optional_inputs: [home, phones, boss]", "");
        for dropped in [
            "      home: { type: Home, optional: true, personal: true }\n",
            "      phones: { type: \"string[]\", personal: true }\n",
            "      boss: { reference: Person, optional: true, personal: true }\n",
        ] {
            assert_eq!(v2.matches(dropped).count(), 1);
            v2 = v2.replace(dropped, "");
        }
        let lib = Library::load(&[("crm.yaml".into(), v1.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let join = |s: &mut Store, inputs| created(&req(s, "join", ("Person", true), inputs));
        let boss = join(&mut s, json!({"name": "boss"}));
        let of = ["ana", "bo"].map(|n| {
            join(
                &mut s,
                json!({"name": n, "home": {"street": format!("{n} street")}, "phones": [format!("{n} phone")], "boss": boss}),
            )
        });
        published_as(&mut s, "crm", &[&v2]);
        let forget = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&of[0], false), forget));
        let bosses = |id: &str| -> i64 {
            s.conn()
                .query_row(
                    "SELECT count(*) FROM of_interval WHERE object_id = ?1 AND value = ?2",
                    [id, &boss],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!((bosses(&of[0]), bosses(&of[1])), (0, 1));
        for of in ["street", "phone"] {
            assert_eq!(stored(&s, &format!("ana {of}")), Vec::<String>::new());
            assert!(!stored(&s, &format!("bo {of}")).is_empty(), "{of}");
        }
    }

    /// A person, of whom a version drops and a later one adds each of four
    /// attributes, with a rule.
    const DROPPED: &str = r#"
module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string }
      nick: { type: string, optional: true }
      tier: { type: Tier, optional: true }
      tags: { type: "string[]", optional: true }
      boss: { reference: Person, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    invariants:
      rule: { description: A rule., expression: 'RULE' }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [name], optional_inputs: [nick, tier, tags, boss], description: Joins. }
      leave: { kind: external, from: [ON], to: OFF, description: Leaves. }
"#;

    /// `DROPPED` with its rule and each pair of texts in place, each once.
    fn dropping(rule: &str, edits: &[(&str, &str)]) -> String {
        let mut text = DROPPED.replace("RULE", rule);
        for (from, to) in edits {
            assert_eq!(text.matches(from).count(), 1, "{from}");
            text = text.replace(from, to);
        }
        text
    }

    /// `DROPPED` without its four attributes.
    fn all_dropped() -> String {
        dropping(
            "1 == 1",
            &[
                ("      nick: { type: string, optional: true }\n", ""),
                ("      tier: { type: Tier, optional: true }\n", ""),
                ("      tags: { type: \"string[]\", optional: true }\n", ""),
                ("      boss: { reference: Person, optional: true }\n", ""),
                (", optional_inputs: [nick, tier, tags, boss]", ""),
            ],
        )
    }

    /// A store of `DROPPED` with a boss and one who holds each attribute.
    fn joined() -> (Store, [String; 2]) {
        let lib = Library::load(&[("crm.yaml".into(), DROPPED.replace("RULE", "1 == 1"))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let boss = created(&req(
            &mut s,
            "join",
            ("Person", true),
            json!({"name": "boss"}),
        ));
        let ana = created(&req(
            &mut s,
            "join",
            ("Person", true),
            json!({"name": "ana", "nick": "annie", "tier": "GOLD", "tags": ["early"], "boss": boss}),
        ));
        (s, [boss, ana])
    }

    /// An attribute a version adds under a name an earlier one dropped
    /// starts absent, of the same type or another, a set empty, what its
    /// objects held set aside for history, its intervals with it, and no
    /// write of it read (`storage-schema.md` §10). So the version's rules
    /// are judged of what its objects hold once it is installed (F2).
    #[test]
    fn an_attribute_of_a_dropped_ones_name_starts_absent() {
        let others = [
            ("nick: { type: string,", "nick: { type: int,"),
            ("tier: { type: Tier,", "tier: { type: string,"),
            ("tags: { type: \"string[]\",", "tags: { type: \"int[]\","),
            ("boss: { reference: Person,", "boss: { type: string,"),
        ];
        for (what, text) in [
            (
                "as they were",
                dropping("nick is null and tier is null and boss is null", &[]),
            ),
            ("of other types", dropping("nick is null", &others)),
        ] {
            let (mut s, [boss, ana]) = joined();
            let dropped = all_dropped();
            published_as(&mut s, "crm", &[&dropped, &text]);
            let w = s.snapshot().unwrap();
            let now = w.whole(&ana).unwrap().unwrap();
            let held: Vec<(&str, &Value)> =
                now.attrs.iter().map(|(a, v)| (a.as_str(), v)).collect();
            assert_eq!(
                held,
                [
                    ("name", &Value::Text("ana".into())),
                    ("tags", &Value::Set(Vec::new()))
                ],
                "{what}"
            );
            let parts = now.held_parts().unwrap();
            let written: Vec<&str> = parts.writes.keys().map(|k| &**k).collect();
            assert_eq!(written, ["name"], "{what}");
            // what is tracked again opens at the publish, absent
            for (d, spans) in &parts.spans {
                if &**d != "state" {
                    assert_eq!(spans.len(), 1, "{what}: {d}");
                    assert!(spans[0].value.is_absent(), "{what}: {d}");
                    assert!(spans[0].left_position.is_none(), "{what}: {d}");
                }
            }
            drop(w);
            assert_eq!(
                stored(&s, "annie"),
                ["of_event.payload", "t_person.nick__v1"],
                "{what}"
            );
            assert_eq!(
                stored(&s, "early"),
                ["of_event.payload", "t_person__tags__v1.value"],
                "{what}"
            );
            assert!(
                stored(&s, "GOLD").contains(&"t_person.tier__v1".to_string()),
                "{what}"
            );
            assert!(
                stored(&s, &boss).contains(&"t_person.boss_id__v1".to_string()),
                "{what}"
            );
            let aside: i64 = s
                .conn()
                .query_row(
                    "SELECT count(*) FROM of_interval WHERE object_id = ?1 AND dimension = 'tier__v1' AND value = 'GOLD'",
                    [&ana],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(aside, 1, "{what}");
        }
        // dropped and added twice, each set aside under its own version
        let (mut s, [_, ana]) = joined();
        let whole = dropping("1 == 1", &[]);
        published_as(&mut s, "crm", &[&all_dropped(), &whole]);
        let bo = json!({"name": "bo", "nick": "bobby", "tags": ["tardy"]});
        created(&req(&mut s, "join", ("Person", true), bo));
        published_as(&mut s, "crm", &[&all_dropped(), &whole]);
        assert_eq!(
            [stored(&s, "annie"), stored(&s, "bobby")].map(|c| c[1].clone()),
            ["t_person.nick__v1", "t_person.nick__v3"]
        );
        assert_eq!(
            [stored(&s, "early"), stored(&s, "tardy")].map(|c| c[1].clone()),
            ["t_person__tags__v1.value", "t_person__tags__v3.value"]
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&ana).unwrap().unwrap().attr("nick"), Value::Absent);
        // and one renamed into a dropped one's name carries its own value
        // and its own write
        let (mut s, [_, ana]) = joined();
        let mut renamed = dropping(
            "1 == 1",
            &[
                ("      name: { type: string }\n", ""),
                (
                    "nick: { type: string, optional: true }",
                    "nick: { type: string }",
                ),
                (
                    "required_inputs: [name], optional_inputs: [nick, ",
                    "required_inputs: [nick], optional_inputs: [",
                ),
            ],
        );
        renamed.push_str("migration:\n  description: A name is a nick.\n  renamed_attributes:\n    Person: { name: nick }\n");
        let joined_at = {
            let w = s.snapshot().unwrap();
            let was = w.whole(&ana).unwrap().unwrap();
            was.held_parts().unwrap().writes["name"]
        };
        published_as(&mut s, "crm", &[&all_dropped(), &renamed]);
        let w = s.snapshot().unwrap();
        let now = w.whole(&ana).unwrap().unwrap();
        assert_eq!(now.attr("nick"), Value::Text("ana".into()));
        assert_eq!(now.held_parts().unwrap().writes["nick"], joined_at);
        // a rule every object then breaks is the dry run's to report
        for (rule, broken) in [("nick is null", false), ("nick is not null", true)] {
            let (mut s, [_, ana]) = joined();
            published_as(&mut s, "crm", &[&all_dropped()]);
            let text = dropping(rule, &[]);
            let change = created(&req(
                &mut s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"crm": text}, "source_ref": "git:crm@3"}),
            ));
            let r = run_on(&s, &change, "crm", &text);
            assert_eq!(
                ids(&r, "invariant:Person.rule").contains(&ana),
                broken,
                "{rule}: {r:#?}"
            );
        }
    }

    /// Things in stock, with a rule.
    const STOCK: &str = r#"
module: shop
categories: [live, closed]
types:
  Stock:
    description: A stock of things.
    tracking: quantity
    attributes:
      name: { type: string }
      on_hand: { type: counter }
      ADDED
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    invariants:
      rule: { description: A rule., expression: 'RULE' }
    transitions:
      open: { kind: initial, to: ON, required_inputs: [name], description: Opens one. }
      put: { kind: internal, from: [ON], inputs: { n: { type: int } }, description: Puts some., effect: [ { assign: { location: on_hand, expr: on_hand + inputs.n } } ] }
      close: { kind: external, from: [ON], to: OFF, description: Closes it. }
"#;

    /// A version that adds a set or a counter, or gives one another type,
    /// finds it empty, or zero, of every object, as it stands once
    /// installed: its rules are judged so, and an object a mapping writes
    /// beside it, moved or not, holds it (`flow-format.md` §4.3, F2).
    #[test]
    fn a_set_or_a_counter_a_version_adds_is_empty_or_zero() {
        let held = "held: { type: counter }";
        let marks = "marks: { type: 'string[]', optional: true }";
        let stock = |rule: &str, added: &str| STOCK.replace("RULE", rule).replace("ADDED", added);
        let opened = || {
            let lib = Library::load(&[(
                "shop.yaml".into(),
                STOCK.replace("RULE", "1 == 1").replace("      ADDED\n", ""),
            )])
            .unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let name = json!({"name": "nails"});
            let id = created(&req(&mut s, "open", ("Stock", true), name));
            (s, id)
        };
        let report = |s: &mut Store, text: &str| {
            let change = created(&req(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"shop": text}, "source_ref": "git:shop@2"}),
            ));
            run_on(s, &change, "shop", text)
        };
        for (rule, added, broken) in [
            ("held > 0", held, true),
            ("held == 0", held, false),
            ("held is not null", held, false),
            ("any(m in marks where m == \"a\")", marks, true),
            ("\"a\" in marks", marks, true),
            ("not (\"a\" in marks)", marks, false),
            ("marks is not null", marks, false),
        ] {
            let (mut s, id) = opened();
            let text = stock(rule, added);
            let r = report(&mut s, &text);
            assert_eq!(
                ids(&r, "invariant:Stock.rule"),
                if broken { vec![id] } else { Vec::new() },
                "{rule}: {r:#?}"
            );
            assert!(
                !r.findings
                    .iter()
                    .any(|f| f.message.contains("needs a backfill")),
                "{rule}: {r:#?}"
            );
            if !broken {
                published_as(&mut s, "shop", &[&text]);
            }
        }
        let after = |s: &Store, id: &str| {
            let w = s.snapshot().unwrap();
            let o = w.whole(id).unwrap().unwrap();
            let wrote = w.events_of(id).unwrap().last().unwrap().payload["wrote"].clone();
            ([o.attr("held"), o.attr("marks")], wrote)
        };
        let none = [Value::Int(0), Value::Set(Vec::new())];
        // beside another attribute a mapping writes, the two written by none
        let both = format!("{held}\n      {marks}\n      nick: {{ type: string, optional: true }}");
        let migrated = |m: &str| {
            let text = stock("1 == 1", &both);
            format!("{text}migration:\n  description: A change.\n{m}")
        };
        let (mut s, id) = opened();
        let text = migrated("  backfill:\n    Stock: { nick: name }\n");
        published_as(&mut s, "shop", &[&text]);
        assert_eq!(after(&s, &id), (none.clone(), json!({"nick": "nails"})));
        // filled by a backfill, which rewrites nothing; one giving no value
        // leaves it as it is
        let (mut s, id) = opened();
        let text = migrated("  backfill:\n    Stock: { held: '3', marks: '{\"a\"}' }\n");
        let r = report(&mut s, &text);
        assert!(
            !r.findings
                .iter()
                .any(|f| f.code.starts_with("backfill_rewrites")),
            "{r:#?}"
        );
        published_as(&mut s, "shop", &[&text]);
        let full = [Value::Int(3), Value::Set(vec![Value::Text("a".into())])];
        let wrote = json!({"held": 3, "marks": ["a"]});
        assert_eq!(after(&s, &id), (full, wrote));
        let (mut s, id) = opened();
        let counted = "n: { type: int, optional: true }";
        let text = stock("1 == 1", &format!("{held}\n      {counted}"))
            + "migration:\n  description: A change.\n  backfill:\n    Stock: { held: n }\n";
        published_as(&mut s, "shop", &[&text]);
        assert_eq!(after(&s, &id).0[0], Value::Int(0));
        // and one moved into a type that has them
        let (mut s, id) = opened();
        let text = stock("1 == 1", &both).replace("Stock", "Bin")
            + "migration:\n  description: A change.\n  moved_types:\n    Stock: [ { to: Bin } ]\n";
        published_as(&mut s, "shop", &[&text]);
        assert_eq!(after(&s, &id).0, none);
    }

    /// An element a person's value gave a set goes with the person from each
    /// set of its name, one a version dropped or set aside and the one a
    /// later version added, which held none of it before.
    #[test]
    fn an_erasure_takes_its_element_out_of_a_set_added_again() {
        let set = "      heard: { type: 'string[]', personal: true }\n";
        let adds = ", effect: [ { add: { location: heard, expr: inputs.address } } ]";
        let said = "      said: { type: string, optional: true }\n";
        let marked = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(said, &format!("{said}{set}"))
            .replace(
                ", effect: [ { assign: { location: last, expr: inputs.address } } ]",
                adds,
            );
        let hears = "      hear: { kind: internal, from: [LIVE], required_inputs: [heard], description: Hears some. }\n";
        let marked = marked.replace("      log: {", &format!("{hears}      log: {{"));
        let dropped = marked.replace(set, "").replace(adds, "").replace(hears, "");
        let retyped = marked.replace("'string[]'", "'int[]'").replace(adds, "");
        for (what, between) in [("dropped", dropped), ("retyped", retyped.clone())] {
            let lib = Library::load(&[("crm.yaml".into(), marked.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let label = json!({"label": "x"});
            let channel = created(&req(&mut s, "make", ("Channel", true), label));
            let people = ["ana", "bo"].map(|who| {
                let on = json!({"channel": channel});
                let contact = created(&req(&mut s, "add", ("Contact", true), on));
                let of = json!({"contact": contact});
                let account = created(&req(&mut s, "open", ("Account", true), of));
                (who, contact, account)
            });
            let heard = |s: &mut Store| {
                for (who, _, account) in &people {
                    let sent = json!({"address": format!("{who}@x.org"), "memo": "rang"});
                    created(&req(s, "relay", (account, false), sent));
                }
            };
            heard(&mut s);
            published_as(&mut s, "crm", &[&between, &marked]);
            heard(&mut s);
            let held = stored(&s, "ana@x.org");
            assert_eq!(held, stored(&s, "bo@x.org"), "{what}");
            let sets = held.iter().filter(|c| c.contains("heard")).count();
            assert_eq!(sets, 2, "{what}: {held:?}");
            let reason = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&people[0].1, false), reason));
            assert_eq!(stored(&s, "ana@x.org"), Vec::<String>::new(), "{what}");
            assert_eq!(stored(&s, "bo@x.org"), held, "{what}");
            // one the channel gave itself, since set aside too, is its own
            let own = json!({"heard": ["bo@x.org", "cy@x.org"]});
            created(&req(&mut s, "hear", (&channel, false), own));
            published_as(&mut s, "crm", &[&retyped]);
            let reason = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&people[1].1, false), reason));
            let left = stored(&s, "bo@x.org");
            assert_eq!(
                left,
                ["of_event.payload", "t_channel__heard__v3.value"],
                "{what}"
            );
        }
    }

    /// An interval of the person's own that a publish opened for a value its
    /// move gave goes too, its attribute dropped since.
    #[test]
    fn an_erasure_takes_an_interval_a_publish_opened_for_a_move() {
        let desk = r#"
module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Desk:
    description: A desk.
    tracking: record
    attributes:
      tier: { type: Tier, optional: true, personal: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, optional_inputs: [tier], description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
"#;
        let post = desk.replace("Desk", "Post").replace("tier", "grade");
        let moved = post.clone()
            + "migration:\n  description: A move.\n  moved_types:\n    Desk: [ { to: Post, attributes: { grade: tier } } ]\n";
        let dropped = post
            .replace(
                "      grade: { type: Tier, optional: true, personal: true }\n",
                "      label: { type: string, optional: true }\n",
            )
            .replace("[grade]", "[label]");
        let lib = Library::load(&[("crm.yaml".into(), desk.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let gold = json!({"tier": "GOLD"});
        let desk = created(&req(&mut s, "make", ("Desk", true), gold));
        published_as(&mut s, "crm", &[&moved, &dropped]);
        let held = stored(&s, "GOLD");
        assert!(held.contains(&"of_interval.value".to_string()), "{held:?}");
        let reason = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&desk, false), reason));
        let left = stored(&s, "GOLD");
        assert!(
            !left.iter().any(|c| c.starts_with("of_interval")),
            "{left:?}"
        );
    }

    /// A value a migration gave an attribute a version added again, or gave
    /// another type and back, is no copy of what the attribute held before:
    /// an erasure leaves it, the same or not.
    #[test]
    fn an_erasure_leaves_what_a_backfill_gave_an_attribute_added_again() {
        let marked = CALLED.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        let last = "      last: { type: string, optional: true, personal: true, external: mail }\n";
        let logs = ", effect: [ { assign: { location: last, expr: inputs.address } } ]";
        let dropped = marked.replace(last, "").replace(logs, "");
        let retyped = marked
            .replace(last, "      last: { type: int, optional: true }\n")
            .replace(logs, "");
        let filled = marked.clone()
            + "migration:\n  description: A change.\n  backfill:\n    Channel: { last: label }\n";
        for (what, between) in [("dropped", dropped), ("retyped", retyped)] {
            let lib = Library::load(&[("crm.yaml".into(), marked.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let label = json!({"label": "ana@x.org"});
            let channel = created(&req(&mut s, "make", ("Channel", true), label));
            let on = json!({"channel": channel});
            let contact = created(&req(&mut s, "add", ("Contact", true), on));
            let of = json!({"contact": contact});
            let account = created(&req(&mut s, "open", ("Account", true), of));
            let sent = json!({"address": "ana@x.org", "memo": "rang"});
            created(&req(&mut s, "relay", (&account, false), sent));
            published_as(&mut s, "crm", &[&between, &filled]);
            let reason = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&contact, false), reason));
            let w = s.snapshot().unwrap();
            let o = w.whole(&channel).unwrap().unwrap();
            assert_eq!(o.attr("last"), Value::Text("ana@x.org".into()), "{what}");
            let events = w.events_of(&channel).unwrap();
            let gave = events
                .iter()
                .rev()
                .find(|e| e.source == "migrated")
                .unwrap();
            assert_eq!(gave.payload["wrote"]["last"], json!("ana@x.org"), "{what}");
        }
    }

    /// A copy a version dropped went with the row a later one moved, so what
    /// a column of the type it moved into keeps is another write's.
    #[test]
    fn an_erasure_leaves_a_column_of_the_type_its_copy_moved_into() {
        let marked = CALLED
            .replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
            .replace(
                "      log: {",
                "      relabel: { kind: internal, from: [LIVE], optional_inputs: [last], description: Gives it an address. }\n      log: {",
            );
        let mut dropped = marked.clone();
        for (from, to) in [
            (
                "      last: { type: string, optional: true, personal: true, external: mail }\n",
                "",
            ),
            (
                ", optional_inputs: [last], description: Gives",
                ", description: Gives",
            ),
            (
                ", effect: [ { assign: { location: last, expr: inputs.address } } ]",
                "",
            ),
        ] {
            assert_eq!(dropped.matches(from).count(), 1, "{from}");
            dropped = dropped.replace(from, to);
        }
        let line = |t: &str| t.replace("Channel", "Line");
        let moved = line(&marked)
            + "migration:\n  description: A move.\n  moved_types:\n    Channel: [ { to: Line } ]\n";
        let lib = Library::load(&[("crm.yaml".into(), marked.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let label = json!({"label": "x"});
        let channel = created(&req(&mut s, "make", ("Channel", true), label));
        let on = json!({"channel": channel});
        let contact = created(&req(&mut s, "add", ("Contact", true), on));
        let of = json!({"contact": contact});
        let account = created(&req(&mut s, "open", ("Account", true), of));
        let sent = json!({"address": "ana@x.org", "memo": "rang"});
        created(&req(&mut s, "relay", (&account, false), sent));
        published_as(&mut s, "crm", &[&dropped, &moved]);
        let own = json!({"last": "bo@x.org"});
        created(&req(&mut s, "relabel", (&channel, false), own));
        published_as(&mut s, "crm", &[&line(&dropped)]);
        let reason = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&contact, false), reason));
        assert_eq!(stored(&s, "ana@x.org"), Vec::<String>::new());
        assert!(stored(&s, "bo@x.org").contains(&"t_line.last".to_string()));
    }

    /// What an event passed on goes with the erased wherever the attribute
    /// was personal under any version the object's history was written
    /// under, the event's own or not (ADR-0146 decision 2).
    #[test]
    fn an_erasure_takes_what_another_versions_mark_makes_personal() {
        let marked = CALLED.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        // marked by a version since gone, after it was passed on or before
        let unmarked = CALLED.to_string();
        for (first, versions) in [
            (&unmarked, vec![(&marked, Some("hint")), (&unmarked, None)]),
            (&marked, vec![(&unmarked, Some("ping"))]),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), first.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let label = json!({"label": "x"});
            let channel = created(&req(&mut s, "make", ("Channel", true), label));
            let on = json!({"channel": channel});
            let contact = created(&req(&mut s, "add", ("Contact", true), on));
            let of = json!({"contact": contact});
            let account = created(&req(&mut s, "open", ("Account", true), of));
            let sent = json!({"address": "ana@x.org", "memo": "rang"});
            created(&req(&mut s, "relay", (&account, false), sent));
            created(&req(&mut s, "ping", (&contact, false), json!({})));
            for (text, does) in versions {
                published_as(&mut s, "crm", &[text]);
                if let Some(x) = does {
                    let words = if x == "hint" {
                        json!({"words": "hello"})
                    } else {
                        json!({})
                    };
                    created(&req(&mut s, x, (&contact, false), words));
                }
            }
            let copy = |s: &Store| stored(s, "ana@x.org").contains(&"t_channel.last".to_string());
            assert!(copy(&s));
            let reason = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&contact, false), reason));
            assert!(!copy(&s), "{:?}", stored(&s, "ana@x.org"));
        }
    }

    /// A copy of a reference or of a value that another object's columns
    /// keep for history goes too, from each column it is in.
    #[test]
    fn an_erasure_clears_a_reference_and_a_value_another_object_kept() {
        let v1 = r#"
module: crm
categories: [live, closed]
values:
  Home: { description: A home., attributes: { street: { type: string }, town: { type: string, optional: true } } }
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      desk: { reference: Desk }
      home: { type: Home, optional: true, personal: true }
      boss: { reference: Person, optional: true, personal: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [desk], optional_inputs: [home, boss], description: Joins. }
      leave: { kind: external, from: [ON], to: OFF, description: Leaves. }
      tell: { kind: internal, from: [ON], description: Tells its desk., effect: [ { call: { target: desk, transition: note, inputs: { place: home, lead: boss } } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
  Desk:
    description: A desk.
    tracking: record
    attributes:
      label: { type: string, optional: true }
      place: { type: Home, optional: true, personal: true }
      lead: { reference: Person, optional: true, personal: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
      note: { kind: internal, from: [ON], optional_inputs: [place, lead], only_via: [Person.tell], description: Notes them. }
"#;
        let mut v2 = v1.to_string();
        for gone in [
            "      home: { type: Home, optional: true, personal: true }\n",
            "      boss: { reference: Person, optional: true, personal: true }\n",
            ", optional_inputs: [home, boss]",
            "      tell: { kind: internal, from: [ON], description: Tells its desk., effect: [ { call: { target: desk, transition: note, inputs: { place: home, lead: boss } } } ] }\n",
            "      place: { type: Home, optional: true, personal: true }\n",
            "      lead: { reference: Person, optional: true, personal: true }\n",
            "      note: { kind: internal, from: [ON], optional_inputs: [place, lead], only_via: [Person.tell], description: Notes them. }\n",
        ] {
            assert_eq!(v2.matches(gone).count(), 1, "{gone}");
            v2 = v2.replace(gone, "");
        }
        let lib = Library::load(&[("crm.yaml".into(), v1.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let people = ["ana", "bo"].map(|who| {
            let desk = created(&req(&mut s, "make", ("Desk", true), json!({})));
            let on = json!({"desk": desk});
            let boss = created(&req(&mut s, "join", ("Person", true), on));
            let given =
                json!({"desk": desk, "home": {"street": format!("{who} street")}, "boss": boss});
            let person = created(&req(&mut s, "join", ("Person", true), given));
            created(&req(&mut s, "tell", (&person, false), json!({})));
            (person, boss)
        });
        published_as(&mut s, "crm", &[&v2]);
        let kept = |s: &Store, who: usize| {
            let held = stored(s, ["ana street", "bo street"][who]);
            let lead = stored(s, &people[who].1);
            (
                held.contains(&"t_desk.place__street".to_string()),
                lead.contains(&"t_desk.lead_id".to_string()),
            )
        };
        assert_eq!((kept(&s, 0), kept(&s, 1)), ((true, true), (true, true)));
        let reason = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&people[0].0, false), reason));
        assert_eq!((kept(&s, 0), kept(&s, 1)), ((false, false), (true, true)));
        assert_eq!(stored(&s, "ana street"), Vec::<String>::new());
    }

    /// An erasure blanks the intervals of what was personal, by each name
    /// they have stood under: a version that moved the object renamed none
    /// of its own, whatever it renamed of the type it moved into.
    #[test]
    fn an_erasure_leaves_an_interval_a_moves_version_renamed_another_into() {
        let v1 = r#"
module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Desk:
    description: A desk.
    tracking: record
    attributes:
      tier: { type: Tier, optional: true, personal: true }
      grade: { type: Tier, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, optional_inputs: [tier, grade], description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
  Post:
    description: A post.
    tracking: record
    attributes:
      tier: { type: Tier, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, optional_inputs: [tier], description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets. }
"#;
        let i = v1.find("  Desk:").unwrap();
        let j = v1.find("  Post:").unwrap();
        let v2 = format!("{}{}", &v1[..i], &v1[j..])
            .replace("      tier: {", "      grade: {")
            .replace("optional_inputs: [tier]", "optional_inputs: [grade]")
            + "migration:\n  description: A desk is a post.\n  renamed_attributes:\n    Post: { tier: grade }\n  moved_types:\n    Desk: [ { to: Post } ]\n";
        let lib = Library::load(&[("crm.yaml".into(), v1.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let both = json!({"tier": "GOLD", "grade": "SILVER"});
        let desk = created(&req(&mut s, "make", ("Desk", true), both));
        published_as(&mut s, "crm", &[&v2]);
        let reason = json!({"reason": "asked"});
        created(&req(&mut s, "forget", (&desk, false), reason));
        assert!(
            !stored(&s, "GOLD")
                .iter()
                .any(|c| c.starts_with("of_interval"))
        );
        assert!(stored(&s, "SILVER").contains(&"of_interval.value".to_string()));
    }

    /// A reference a version stops timing, its other end made a single one,
    /// and a later one times again opens an interval there, the time between
    /// untracked (`DESIGN.md` §7).
    #[test]
    fn a_member_tracked_again_opens_its_interval() {
        let many = r#"
module: crm
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      desk: { reference: Desk, optional: true, opposite: people }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      join: { kind: initial, to: ON, optional_inputs: [desk], description: Joins. }
      leave: { kind: external, from: [ON], to: OFF, description: Leaves. }
  Desk:
    description: A desk.
    tracking: record
    attributes:
      people: { reference: "Person[]", opposite: desk }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
"#;
        let one = many
            .replace("opposite: people }", "opposite: people, stored: true }")
            .replace(
                "reference: \"Person[]\", opposite",
                "reference: Person, optional: true, opposite",
            );
        let lib = Library::load(&[("crm.yaml".into(), many.to_string())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let desk = created(&req(&mut s, "make", ("Desk", true), json!({})));
        let sits = json!({"desk": desk});
        let person = created(&req(&mut s, "join", ("Person", true), sits));
        published_as(&mut s, "crm", &[&one]);
        published_as(&mut s, "crm", &[many]);
        let w = s.snapshot().unwrap();
        let o = w.whole(&person).unwrap().unwrap();
        let spans = &w.parts(o).unwrap().spans["desk"];
        let open: Vec<bool> = spans.iter().map(|x| x.left_position.is_none()).collect();
        assert_eq!(open, [false, true], "{spans:?}");
    }

    /// The elements a person's value gave a set on another object go with
    /// the person, from the set and from each event that wrote it with them,
    /// and every other person's stay, whichever is erased and whatever a
    /// version since named, moved, dropped or retyped (`storage-schema.md`
    /// §9 step 12). One another write took out, or the set given whole,
    /// since, is that write's, as is one the set held before.
    #[test]
    fn an_erasure_takes_its_own_elements_out_of_another_objects_set() {
        let unmarked = CALLED
            .replace(
                "      said: { type: string, optional: true }\n",
                "      said: { type: string, optional: true }\n      heard: { type: 'string[]', personal: true }\n",
            )
            .replace(
                "effect: [ { assign: { location: last, expr: inputs.address } } ]",
                "effect: [ { add: { location: heard, expr: inputs.address } } ]",
            )
            .replace(
                "      log: {",
                "      hear: { kind: internal, from: [LIVE], inputs: { who: { type: string } }, description: Hears one., effect: [ { add: { location: heard, expr: inputs.who } } ] }\n      unhear: { kind: internal, from: [LIVE], inputs: { who: { type: string } }, description: Forgets one., effect: [ { remove: { location: heard, expr: inputs.who } } ] }\n      hear_all: { kind: internal, from: [LIVE], inputs: { all: { type: 'string[]' } }, description: Hears each., effect: [ { assign: { location: heard, expr: inputs.all } } ] }\n      mend: { kind: internal, from: [LIVE], corrects: [heard], required_inputs: [heard], inputs: { reason: { type: string, personal: true } }, description: Mends what it heard. }\n      hear_over: { kind: internal, from: [LIVE], inputs: { all: { type: 'string[]' } }, description: Hears each., effect: [ { foreach: { item: one, array: inputs.all, limit: 5, steps: [ { assign: { location: heard, expr: inputs.all } } ] } } ] }\n      hear_some: { kind: internal, from: [LIVE], optional_inputs: [others], inputs: { who: { type: string } }, description: Hears some., effect: [ { assign: { location: heard, expr: inputs.others } }, { add: { location: heard, expr: inputs.who } } ] }\n      log: {",
            )
            .replace(
                "      heard: {",
                "      others: { type: 'string[]', optional: true, personal: true }\n      heard: {",
            );
        let marked = unmarked.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        let migrated =
            |text: String, m: &str| format!("{text}migration:\n  description: A change.\n{m}");
        let known = marked.replace("heard", "known");
        let line = |t: &str| t.replace("Channel", "Line");
        let steps = [
            ", effect: [ { add: { location: heard, expr: inputs.address } } ]",
            ", effect: [ { add: { location: heard, expr: inputs.who } } ]",
            ", effect: [ { remove: { location: heard, expr: inputs.who } } ]",
            ", effect: [ { assign: { location: heard, expr: inputs.all } } ]",
            ", effect: [ { foreach: { item: one, array: inputs.all, limit: 5, steps: [ { assign: { location: heard, expr: inputs.all } } ] } } ]",
            ", effect: [ { assign: { location: heard, expr: inputs.others } }, { add: { location: heard, expr: inputs.who } } ]",
        ];
        let mends = "corrects: [heard], required_inputs: [heard], ";
        let inert = steps.iter().fold(marked.clone(), |t, st| {
            assert_eq!(t.matches(st).count(), 1, "{st}");
            t.replace(st, "")
        });
        let dropped = inert
            .replace("      heard: { type: 'string[]', personal: true }\n", "")
            .replace(mends, "");
        let retyped = inert.replace("heard: { type: 'string[]'", "heard: { type: 'int[]'");
        type Does<'a> = &'a [(&'a str, Json)];
        let none: Does<'_> = &[];
        // each case's name, what the channel's own requests do first and
        // since, the versions published, and where the other's element is
        // held: the set's name, or the table it is kept in; whether the
        // erased's own stays too, another write's
        for (what, first, since, texts, held, stays) in [
            ("as it was", none, none, vec![], "heard", false),
            (
                "heard before",
                &[("hear", json!({"who": "ana@x.org"}))],
                none,
                vec![],
                "heard",
                true,
            ),
            (
                "taken out and heard again",
                none,
                &[
                    ("unhear", json!({"who": "ana@x.org"})),
                    ("hear", json!({"who": "ana@x.org"})),
                ],
                vec![],
                "heard",
                true,
            ),
            (
                "another taken out",
                &[("hear", json!({"who": "cy@x.org"}))],
                &[("unhear", json!({"who": "cy@x.org"}))],
                vec![],
                "heard",
                false,
            ),
            (
                "given whole since",
                none,
                &[(
                    "hear_all",
                    json!({"all": ["ana@x.org", "bo@x.org", "cy@x.org"]}),
                )],
                vec![],
                "heard",
                true,
            ),
            (
                "given whole in a loop since",
                none,
                &[(
                    "hear_over",
                    json!({"all": ["ana@x.org", "bo@x.org", "cy@x.org"]}),
                )],
                vec![],
                "heard",
                true,
            ),
            (
                "given whole since by its own input",
                none,
                &[(
                    "mend",
                    json!({"heard": ["ana@x.org", "bo@x.org", "cy@x.org"], "reason": "wrong"}),
                )],
                vec![],
                "heard",
                true,
            ),
            (
                "given whole since by an input left out",
                none,
                &[("hear_some", json!({"who": "cy@x.org"}))],
                vec![],
                "heard",
                false,
            ),
            (
                "corrected to leave it out",
                none,
                &[("mend", json!({"heard": ["bo@x.org"], "reason": "wrong"}))],
                vec![],
                "heard",
                false,
            ),
            (
                "corrected, then corrected again",
                none,
                &[
                    (
                        "mend",
                        json!({"heard": ["bo@x.org", "cy@x.org"], "reason": "wrong"}),
                    ),
                    ("mend", json!({"heard": ["bo@x.org"], "reason": "again"})),
                ],
                vec![],
                "heard",
                false,
            ),
            (
                "renamed",
                none,
                &[("hear", json!({"who": "cy@x.org"}))],
                vec![migrated(
                    known.clone(),
                    "  renamed_attributes:\n    Channel: { heard: known }\n",
                )],
                "known",
                false,
            ),
            (
                "moved",
                none,
                &[("hear", json!({"who": "cy@x.org"}))],
                vec![migrated(
                    line(&marked),
                    "  moved_types:\n    Channel: [ { to: Line } ]\n",
                )],
                "heard",
                false,
            ),
            (
                "moved by another name",
                none,
                &[("hear", json!({"who": "cy@x.org"}))],
                vec![migrated(
                    line(&known),
                    "  moved_types:\n    Channel: [ { to: Line, attributes: { known: heard } } ]\n",
                )],
                "known",
                false,
            ),
            (
                "dropped",
                none,
                none,
                vec![dropped],
                "t_channel__heard.value",
                false,
            ),
            (
                "retyped",
                none,
                none,
                vec![retyped],
                "t_channel__heard__v1.value",
                false,
            ),
            (
                "retyped once the holder moved",
                none,
                none,
                vec![
                    migrated(
                        line(&marked),
                        "  moved_types:\n    Channel: [ { to: Line } ]\n",
                    ),
                    line(&inert.replace("heard: { type: 'string[]'", "heard: { type: 'int[]'")),
                ],
                "t_line__heard__v2.value",
                false,
            ),
            (
                "moved without it",
                none,
                none,
                vec![migrated(
                    line(&inert)
                        .replace("      heard: { type: 'string[]', personal: true }\n", "")
                        .replace(mends, ""),
                    "  moved_types:\n    Channel: [ { to: Line } ]\n",
                )],
                "of_event.payload",
                false,
            ),
        ] {
            // the one erased asked for first, or last, and before or after
            // the publish that marks the address
            for (order, completes) in [
                (["ana", "bo"], false),
                (["bo", "ana"], false),
                (["ana", "bo"], true),
                (["bo", "ana"], true),
            ] {
                let what = format!("{what}, {order:?}, {completes}");
                let base = if completes { &unmarked } else { &marked };
                let lib = Library::load(&[("crm.yaml".into(), base.clone())]).unwrap();
                let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
                let channel = created(&req(
                    &mut s,
                    "make",
                    ("Channel", true),
                    json!({"label": "x"}),
                ));
                let does = |s: &mut Store, steps: Does<'_>| {
                    for (step, inputs) in steps {
                        created(&req(s, step, (&channel, false), inputs.clone()));
                    }
                };
                does(&mut s, first);
                let mut ana = None;
                for who in order {
                    let contact = created(&req(
                        &mut s,
                        "add",
                        ("Contact", true),
                        json!({"channel": channel}),
                    ));
                    let account = created(&req(
                        &mut s,
                        "open",
                        ("Account", true),
                        json!({"contact": contact}),
                    ));
                    let sent = json!({"address": format!("{who}@x.org"), "memo": "rang"});
                    created(&req(&mut s, "relay", (&account, false), sent));
                    if who == "ana" {
                        ana = Some(contact);
                    }
                }
                let ana = ana.unwrap();
                let forget = |s: &mut Store| {
                    created(&req(s, "forget", (&ana, false), json!({"reason": "asked"})));
                };
                let mut texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                if completes {
                    forget(&mut s);
                    if texts.is_empty() {
                        texts.push(&marked);
                    }
                    // what was heard whole is its own once it is published
                    does(&mut s, if held == "heard" { since } else { none });
                }
                published_as(&mut s, "crm", &texts);
                if !completes {
                    does(&mut s, since);
                    forget(&mut s);
                }
                let of = |text: &str| stored(&s, text);
                let bo = of("bo@x.org");
                if held.contains('.') {
                    assert_eq!(of("ana@x.org"), Vec::<String>::new(), "{what}");
                    assert!(bo.contains(&held.to_string()), "{what}: {bo:?}");
                    continue;
                }
                let w = s.snapshot().unwrap();
                let o = w.whole(&channel).unwrap().unwrap();
                let Some(Value::Set(items)) = o.attrs.get(held) else {
                    panic!("{what}: {:?}", o.attrs);
                };
                let has = |v: &str| items.contains(&Value::Text(v.into()));
                assert!(has("bo@x.org"), "{what}: {items:?}");
                assert_eq!(has("ana@x.org"), stays, "{what}: {items:?}");
                if !stays {
                    assert_eq!(of("ana@x.org"), Vec::<String>::new(), "{what}");
                }
                drop(w);
                // a rename's events fold by both names
                if held == "heard" {
                    crate::store::assert_log_folds(&s, &channel);
                }
            }
        }
    }

    /// A list a call gives a set whole is the caller's throughout, what the
    /// set held before among it: erasing the caller leaves none of it, and
    /// erasing one whose list it replaced leaves it as it is (D755).
    #[test]
    fn an_erasure_takes_a_set_a_call_gave_whole() {
        let list = "{ type: 'string[]', personal: true }";
        let text = CALLED
            .replace(
                "      said: { type: string, optional: true }\n",
                &format!("      said: {{ type: string, optional: true }}\n      heard: {list}\n"),
            )
            .replace(
                "      ping: {",
                &format!("      tell: {{ kind: internal, from: [ACTIVE], inputs: {{ all: {list} }}, description: Tells them., effect: [ {{ call: {{ target: channel, transition: hear_all, inputs: {{ all: inputs.all }} }} }} ] }}\n      ping: {{"),
            )
            .replace(
                "      log: {",
                "      hear_all: { kind: internal, from: [LIVE], inputs: { all: { type: 'string[]' } }, only_via: [Contact.tell], description: Hears them., effect: [ { assign: { location: heard, expr: inputs.all } } ] }\n      log: {",
            );
        for (erased, left) in [(0, vec!["one", "three"]), (1, vec![])] {
            let lib = Library::load(&[("crm.yaml".into(), text.clone())])
                .unwrap_or_else(|e| panic!("{e:#?}"));
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "x"}),
            ));
            let of = [["one", "two"], ["one", "three"]].map(|all| {
                let given = json!({"channel": channel});
                let contact = created(&req(&mut s, "add", ("Contact", true), given));
                created(&req(&mut s, "tell", (&contact, false), json!({"all": all})));
                contact
            });
            let forget = json!({"reason": "asked"});
            created(&req(&mut s, "forget", (&of[erased], false), forget));
            let w = s.snapshot().unwrap();
            let heard = crate::wire::encode(&w.whole(&channel).unwrap().unwrap().attr("heard"));
            assert_eq!(heard, json!(left), "{erased}");
        }
    }

    /// A list a loop gives a personal set an entry at a time is personal as
    /// one assigned whole is (`declaration-syntax.md` §10, check 10): an
    /// erasure takes it from the person's own events, and from the set of an
    /// object a call passed it to, leaving another person's, at any depth of
    /// loop.
    #[test]
    fn an_erasure_reaches_a_list_a_loop_writes_from() {
        let list = "{ type: 'string[]', personal: true }";
        let hears = |effect: &str| {
            CALLED
                .replace(
                    "      name: { type: string, optional: true, personal: true }\n",
                    &format!("      name: {{ type: string, optional: true, personal: true }}\n      phones: {list}\n"),
                )
                .replace(
                    "      said: { type: string, optional: true }\n",
                    &format!("      said: {{ type: string, optional: true }}\n      heard: {list}\n"),
                )
                .replace(
                    "      ping: {",
                    "      name_each: { kind: internal, from: [ACTIVE], inputs: { topics: { type: 'string[]' }, who: { type: string } }, description: Names it., effect: [ { foreach: { item: t, array: inputs.topics, limit: 5, steps: [ { assign: { location: name, expr: inputs.who } } ] } } ] }\n      call_on: { kind: internal, from: [ACTIVE], inputs: { numbers: { type: 'string[]' } }, description: Takes numbers., effect: [ { foreach: { item: n, array: inputs.numbers, limit: 5, steps: [ { add: { location: phones, expr: n } } ] } } ] }\n      tell: { kind: internal, from: [ACTIVE], description: Tells them all., effect: [ { call: { target: channel, transition: hear_all, inputs: { all: phones } } } ] }\n      ping: {",
                )
                .replace(
                    "      log: {",
                    &format!("      hear_all: {{ kind: internal, from: [LIVE], inputs: {{ all: {{ type: 'string[]' }} }}, only_via: [Contact.tell], description: Hears each., effect: [ {effect} ] }}\n      log: {{"),
                )
        };
        let add = "{ add: { location: heard, expr: one } }";
        let over = |array: &str, inner: &str, item: &str| {
            format!(
                "{{ foreach: {{ item: {item}, array: {array}, limit: 5, steps: [ {inner} ] }} }}"
            )
        };
        for (what, effect) in [
            ("a loop", over("inputs.all", add, "one")),
            (
                "a loop in a loop over a range",
                format!(
                    "{{ foreach: {{ item: i, range: 2, limit: 2, steps: [ {} ] }} }}",
                    over("inputs.all", add, "one")
                ),
            ),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), hears(&effect))])
                .unwrap_or_else(|e| panic!("{what}: {e:#?}"));
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "x"}),
            ));
            let of = ["ana", "bo"].map(|who| {
                let contact = created(&req(
                    &mut s,
                    "add",
                    ("Contact", true),
                    json!({"channel": channel}),
                ));
                let numbers = json!({"numbers": [format!("{who} one"), format!("{who} two")]});
                created(&req(&mut s, "call_on", (&contact, false), numbers));
                // what it loops over and never writes is no personal value
                let named = json!({"topics": [format!("{who} topic")], "who": who});
                created(&req(&mut s, "name_each", (&contact, false), named));
                created(&req(&mut s, "tell", (&contact, false), json!({})));
                contact
            });
            assert!(!stored(&s, "ana one").is_empty(), "{what}");
            created(&req(
                &mut s,
                "forget",
                (&of[0], false),
                json!({"reason": "asked"}),
            ));
            assert_eq!(stored(&s, "ana one"), Vec::<String>::new(), "{what}");
            assert_eq!(stored(&s, "ana two"), Vec::<String>::new(), "{what}");
            assert_eq!(stored(&s, "ana topic"), ["of_event.payload"], "{what}");
            let w = s.snapshot().unwrap();
            let heard = w.whole(&channel).unwrap().unwrap().attrs["heard"].clone();
            assert_eq!(
                heard,
                Value::Set(vec![
                    Value::Text("bo one".into()),
                    Value::Text("bo two".into())
                ]),
                "{what}"
            );
        }
    }

    /// An erasure's walk down reads a moved object's events by the names
    /// they were written under, at both ends: an address the contact logged
    /// on its channel is gone from it, whichever of the two a version since
    /// moved, giving its attribute by another name, and one no longer
    /// personal; another contact's stands (`storage-schema.md` §9 step 12,
    /// D749).
    #[test]
    fn an_erasures_walk_reads_a_moved_objects_events_by_their_names() {
        let marked = CALLED.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        let migrated = |text: &str, moved: &str| {
            format!("{text}migration:\n  description: A move.\n  moved_types:\n    {moved}\n")
        };
        // the contact moved, its email an address
        let person = marked
            .replace("Contact", "Person")
            .replace("      email: {", "      address: {")
            .replace("optional_inputs: [email]", "optional_inputs: [address]")
            .replace(
                "inputs: { email: inputs.address,",
                "inputs: { address: inputs.address,",
            )
            .replace(
                "inputs: { address: inputs.email }",
                "inputs: { address: inputs.address }",
            )
            .replace("inputs: { address: email }", "inputs: { address: address }");
        let person = migrated(
            &person,
            "Contact: [ { to: Person, attributes: { address: email } } ]",
        );
        // the channel moved, what it last logged its latest
        let line = marked
            .replace("Channel", "Line")
            .replace("      last: {", "      latest: {")
            .replace("location: last,", "location: latest,")
            .replace(
                "      label: { type: string }",
                "      name: { type: string }",
            )
            .replace("required_inputs: [label]", "required_inputs: [name]");
        let line = migrated(
            &line,
            "Channel: [ { to: Line, attributes: { latest: last, name: label } } ]",
        );
        // its attribute renamed, by a version that migrates it otherwise too
        let refiled = marked
            .replace("      last: {", "      latest: {")
            .replace("location: last,", "location: latest,")
            + "migration:\n  description: The last is the latest.\n  renamed_attributes:\n    Channel: { last: latest }\n  backfill:\n    Channel: { said: label }\n";
        // the contact moved by its names, then its email unmarked
        let plain = marked.replace("Contact", "Person");
        let unmarked = plain.replace(
            "email: { type: string, optional: true, personal: true }",
            "email: { type: string, optional: true }",
        );
        let plain = migrated(&plain, "Contact: [ { to: Person } ]");
        for (what, published, latest) in [
            ("nothing", vec![], "last"),
            ("the contact moved", vec![&person], "last"),
            ("the channel moved", vec![&line], "latest"),
            ("unmarked since", vec![&plain, &unmarked], "last"),
            ("the channel renamed and migrated", vec![&refiled], "latest"),
        ] {
            for before in [false, true] {
                let what = format!("{what}, erased before: {before}");
                // erased before, the first version published marks the email
                let first = if before {
                    CALLED.to_string()
                } else {
                    marked.clone()
                };
                let mut texts: Vec<&str> = published.iter().map(|t| t.as_str()).collect();
                if before && texts.is_empty() {
                    texts.push(&marked);
                }
                let lib = Library::load(&[("crm.yaml".into(), first)]).unwrap();
                let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
                let of = ["ana", "bo"].map(|who| {
                    let channel = created(&req(
                        &mut s,
                        "make",
                        ("Channel", true),
                        json!({"label": format!("{who}@x.org")}),
                    ));
                    let contact = created(&req(
                        &mut s,
                        "add",
                        ("Contact", true),
                        json!({"channel": channel}),
                    ));
                    let account = created(&req(
                        &mut s,
                        "open",
                        ("Account", true),
                        json!({"contact": contact}),
                    ));
                    created(&req(
                        &mut s,
                        "relay",
                        (&account, false),
                        json!({"address": format!("{who}@x.org"), "memo": "rang"}),
                    ));
                    // logged again from the attribute, by no input
                    created(&req(&mut s, "ping", (&contact, false), json!({})));
                    (contact, channel)
                });
                let forget = |s: &mut Store| {
                    created(&req(
                        s,
                        "forget",
                        (&of[0].0, false),
                        json!({"reason": "asked"}),
                    ));
                };
                if before {
                    forget(&mut s);
                }
                published_as(&mut s, "crm", &texts);
                if !before {
                    forget(&mut s);
                }
                for ((_, channel), gone) in of.iter().zip([true, false]) {
                    // every value the log holds of it, but its label and
                    // what is given from it, the same text and no copy
                    let held: Vec<String> = s
                        .history(channel)
                        .unwrap()
                        .iter()
                        .flat_map(|e| {
                            ["inputs", "wrote"].map(|part| {
                                e.payload[part]
                                    .as_object()
                                    .into_iter()
                                    .flatten()
                                    .filter(|(k, v)| {
                                        !["label", "name", "said"].contains(&k.as_str())
                                            && v.to_string().contains("@x.org")
                                    })
                                    .map(|(k, v)| format!("{k}: {v}"))
                                    .collect::<String>()
                            })
                        })
                        .collect();
                    assert_eq!(held.concat().is_empty(), gone, "{what}: the log: {held:?}");
                    if latest != "last" || published.is_empty() {
                        let label = if what.contains("the channel moved") {
                            "name"
                        } else {
                            "label"
                        };
                        assert!(!copies(&s, channel, label).is_empty(), "{what}: the label");
                    }
                    let w = s.snapshot().unwrap();
                    let o = w.whole(channel).unwrap().unwrap();
                    assert_eq!(o.attr(latest).is_absent(), gone, "{what}: the row");
                }
            }
        }
    }

    /// A value a migration gave a channel's attribute after a person's was
    /// copied into it is none of theirs: their erasure leaves it in the
    /// log, and in the row where a move had renamed the attribute (D750).
    #[test]
    fn an_erasure_leaves_a_value_a_migration_gave_since() {
        let marked = CALLED.replace(
            "email: { type: string, optional: true }",
            "email: { type: string, optional: true, personal: true }",
        );
        let line = marked
            .replace("Channel", "Line")
            .replace("      last: {", "      latest: {")
            .replace("location: last,", "location: latest,");
        let moved = format!(
            "{line}migration:\n  description: A channel is a line.\n  moved_types:\n    Channel: [ {{ to: Line, attributes: {{ latest: last }} }} ]\n"
        );
        let filled = |text: &str, type_: &str, a: &str| {
            format!(
                "{text}migration:\n  description: The last is the label.\n  backfill:\n    {type_}: {{ {a}: label }}\n"
            )
        };
        let (kept, refilled) = (
            filled(&marked, "Channel", "last"),
            filled(&line, "Line", "latest"),
        );
        for (what, published, name) in [
            ("filled", vec![&kept], "last"),
            ("moved, then filled", vec![&moved, &refilled], "latest"),
        ] {
            let lib = Library::load(&[("crm.yaml".into(), marked.clone())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let channel = created(&req(
                &mut s,
                "make",
                ("Channel", true),
                json!({"label": "mail"}),
            ));
            let contact = created(&req(
                &mut s,
                "add",
                ("Contact", true),
                json!({"channel": channel}),
            ));
            let account = created(&req(
                &mut s,
                "open",
                ("Account", true),
                json!({"contact": contact}),
            ));
            created(&req(
                &mut s,
                "relay",
                (&account, false),
                json!({"address": "ana@x.org", "memo": "rang"}),
            ));
            let texts: Vec<&str> = published.iter().map(|t| t.as_str()).collect();
            published_as(&mut s, "crm", &texts);
            created(&req(
                &mut s,
                "forget",
                (&contact, false),
                json!({"reason": "asked"}),
            ));
            let held = format!("{:?}", s.history(&channel).unwrap());
            assert!(!held.contains("ana@x.org"), "{what}: {held}");
            let w = s.snapshot().unwrap();
            let o = w.whole(&channel).unwrap().unwrap();
            // one no move renamed is cleared, the write index naming the
            // event that copied it still (`TODO.md`)
            if what != "filled" {
                assert_eq!(o.attr(name), Value::Text("mail".into()), "{what}");
            }
            drop(w);
            assert_eq!(copies(&s, &channel, name).len(), 1, "{what}: {held}");
        }
    }

    /// A move copying a value into an attribute it marks personal, its
    /// source kept under its own name, redacts the copy of a person erased
    /// before or after, and leaves the source, in the row and the log
    /// (`publish-and-import.md` §1, D749).
    #[test]
    fn a_redaction_leaves_what_a_move_copied_a_value_from() {
        let i = SHOP_V1.find("  Customer:\n").unwrap();
        let j = SHOP_V1.find("  Coupon:\n").unwrap();
        let client = SHOP_V1[i..j]
            .replace("  Customer:\n", "  Client:\n")
            .replace(
                "nick: { type: string, optional: true }",
                "nick: { type: string, optional: true }\n      alias: { type: string, optional: true, personal: true }",
            );
        let moved = format!(
            "{}migration:\n  description: Customers are clients.\n  moved_types:\n    Customer: [ {{ to: Client, attributes: {{ alias: nick }} }} ]\n",
            SHOP_V1.replace(&SHOP_V1[i..j], &client)
        );
        for before in [false, true] {
            let lib = Library::load(&[("shop.yaml".into(), SHOP_V1.into())]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let ana = created(&req(
                &mut s,
                "join",
                ("Customer", true),
                json!({"name": "Ana", "nick": "ana-nick"}),
            ));
            let forget = |s: &mut Store| {
                created(&req(s, "forget", (&ana, false), json!({"reason": "asked"})));
            };
            if before {
                forget(&mut s);
            }
            published_in_turn(&mut s, &[&moved]);
            if !before {
                forget(&mut s);
            }
            let w = s.snapshot().unwrap();
            let o = w.whole(&ana).unwrap().unwrap();
            assert!(o.attr("alias").is_absent(), "{before}");
            assert_eq!(o.attr("nick"), Value::Text("ana-nick".into()), "{before}");
            drop(w);
            assert_eq!(copies(&s, &ana, "alias"), vec![], "{before}");
            assert!(!copies(&s, &ana, "nick").is_empty(), "{before}");
            crate::store::assert_log_folds(&s, &ana);
        }
    }

    /// A contact erased while its address was not personal, the address
    /// renamed by one version and the contact moved by the next into a type
    /// that marks it personal: the caller's event that passed the address
    /// keeps no copy, and another contact's stands
    /// (`publish-and-import.md` §1, D747).
    #[test]
    fn a_publish_redacts_a_moved_objects_value_in_its_callers_events() {
        let first = CALLED
            .replace("      email: {", "      mail: {")
            .replace("optional_inputs: [email]", "optional_inputs: [mail]")
            .replace(
                "inputs: { email: inputs.address,",
                "inputs: { mail: inputs.address,",
            )
            .replace(
                "inputs: { address: inputs.email }",
                "inputs: { address: inputs.mail }",
            )
            .replace("inputs: { address: email }", "inputs: { address: mail }");
        let second = CALLED.to_string();
        let renamed = format!(
            "{second}migration:\n  description: A mail is an email.\n  renamed_attributes:\n    Contact: {{ mail: email }}\n"
        );
        let moved = format!(
            "{}migration:\n  description: A contact is a person.\n  moved_types:\n    Contact: [ {{ to: Person }} ]\n",
            second.replace("Contact", "Person").replace(
                "email: { type: string, optional: true }",
                "email: { type: string, optional: true, personal: true }",
            )
        );
        let lib = Library::load(&[("crm.yaml".into(), first)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let channel = created(&req(
            &mut s,
            "make",
            ("Channel", true),
            json!({"label": "mail"}),
        ));
        let mut of = Vec::new();
        for who in ["ana", "bo"] {
            let id = created(&req(
                &mut s,
                "add",
                ("Contact", true),
                json!({"name": who, "channel": channel}),
            ));
            let account = created(&req(
                &mut s,
                "open",
                ("Account", true),
                json!({"contact": id}),
            ));
            created(&req(
                &mut s,
                "relay",
                (&account, false),
                json!({"address": format!("{who}@x.org"), "memo": "rang"}),
            ));
            of.push((id, account));
        }
        created(&req(
            &mut s,
            "forget",
            (&of[0].0, false),
            json!({"reason": "asked"}),
        ));
        assert!(!copies(&s, &of[0].1, "address").is_empty());
        published_as(&mut s, "crm", &[&renamed, &moved]);
        assert_eq!(copies(&s, &of[0].1, "address"), vec![]);
        assert!(!copies(&s, &of[1].1, "address").is_empty());
        crate::store::assert_log_folds(&s, &of[0].1);
    }

    /// An object erased while an attribute was not personal, the attribute
    /// renamed by one version and marked personal by the next: no event
    /// keeps the value under the name it had first (`publish-and-import.md`
    /// §1, ADR-0146 decision 2, D747).
    #[test]
    fn a_publish_redacts_a_value_an_earlier_version_renamed() {
        let shop = |name: &str, personal: bool| {
            let marked = if personal { ", personal: true" } else { "" };
            SHOP_V1
                .replace(
                    "nick: { type: string, optional: true }",
                    &format!("{name}: {{ type: string, optional: true{marked} }}"),
                )
                .replace(
                    "optional_inputs: [name, nick, tier, size]",
                    &format!("optional_inputs: [name, {name}, tier, size]"),
                )
        };
        let renamed = shop("alias", false)
            + "migration:\n  description: A nick is an alias.\n  renamed_attributes:\n    Customer: { nick: alias }\n";
        let lib = Library::load(&[("shop.yaml".into(), shop("nick", false))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            ("Customer", true),
            json!({"name": "Ana", "nick": "ana-nick"}),
        ));
        created(&req(
            &mut s,
            "forget",
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        published_in_turn(&mut s, &[&renamed, &shop("alias", true)]);
        let kept = format!("{:?}", s.history(&ana).unwrap());
        assert!(!kept.contains("ana-nick"), "{kept}");
        crate::store::assert_log_folds(&s, &ana);
    }

    /// An object erased while an attribute was not personal, then a
    /// version renaming the attribute into one it marks personal: the
    /// publish redacts the value it carried, records the redaction, and
    /// leaves no copy of it in an event written under the old name, whether
    /// the rename is keyed by the type or by its abstract base
    /// (`publish-and-import.md` §1 step 5, D527, ADR-0146 decision 2).
    #[test]
    fn a_publish_redacts_a_value_renamed_into_a_newly_personal_attribute() {
        let shop_v1 = shop_corrected(&SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }",
        ));
        let shop_v2 = shop_corrected(SHOP_V1)
            .replace(
                "name: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true, personal: true }",
            )
            .replace(
                "optional_inputs: [name, nick, tier, size]",
                "optional_inputs: [alias, nick, tier, size]",
            )
            .replace(
                "fix_name: { kind: internal, from: [ACTIVE], corrects: [name], required_inputs: [name]",
                "fix_name: { kind: internal, from: [ACTIVE], corrects: [alias], required_inputs: [alias]",
            )
            + "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: { name: alias }\n";
        for (what, module, v1, v2, tn, xn, inputs, old, new) in [
            (
                "keyed by the type",
                "shop",
                shop_v1,
                shop_v2,
                "Customer",
                "join",
                json!({"name": "Ana"}),
                "name",
                "alias",
            ),
            (
                "keyed by its base",
                "assets",
                assets(false),
                assets_relabelled(true),
                "Laptop",
                "receive",
                json!({"tag": "L-1"}),
                "tag",
                "label",
            ),
        ] {
            let lib = Library::load(&[(format!("{module}.yaml"), v1)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let id = created(&req(&mut s, xn, (tn, true), inputs));
            created(&req(
                &mut s,
                "forget",
                (&id, false),
                json!({"reason": "asked"}),
            ));
            assert!(!copies(&s, &id, old).is_empty(), "{what}");
            published_as(&mut s, module, &[&v2]);
            let w = s.snapshot().unwrap();
            let o = w.whole(&id).unwrap().unwrap();
            assert!(o.attr(new).is_absent(), "{what}: {:?}", o.attr(new));
            drop(w);
            let history = s.history(&id).unwrap();
            let redact = history.last().unwrap();
            assert_eq!(
                (redact.transition.as_str(), &redact.payload["redacted"]),
                ("redact", &json!([new])),
                "{what}"
            );
            assert_eq!(copies(&s, &id, old), vec![], "{what}");
            assert_eq!(copies(&s, &id, new), vec![], "{what}");
        }
    }
}
