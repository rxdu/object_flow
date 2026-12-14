//! The core's checker (ADR-0156): what `scripts/check-flows.py` checks of a
//! flow description, run by the engine, held to the Python checker's
//! findings over every design module and every plant of its self-test.
//!
//! It runs the checker's steps 1 to 6: each file loaded strictly, checked
//! against the schema, its YAML literals given their expression text, every
//! expression parsed, its imports and the names its closure declares, the
//! names and relationships of the module, with its migration's rules and its
//! checks against the previous version, and the sixty-four checks of
//! `declaration-syntax.md` §10 on the core's reading of the modules, and the
//! contradictions within each type; then each examples file's names, and
//! each of its examples run (`docs/design/core-checker.md` §1).

mod data;
mod doc;
mod examples;
mod lines;
mod logic;
mod migration;
mod model;
mod names;
pub(crate) use names::children;
// an expression's direct subexpressions, which the metric read walks too
pub(crate) use names::children as children_of;
// what a move's or a backfill's expression reads, which the publish reads
// as the checker does (ADR-0256)
pub(crate) use doc::reads as member_reads;
pub(crate) use migration::BACKFILL_READS;
mod notices;
mod optional;
mod raw;
mod run;
pub mod schema;
mod steps;
mod view;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::eval::ACTOR_KIND;
use crate::yaml::Seg;
use schema::Schema;

/// Fatal, refusing a publish, or a notice, reported beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Fatal,
    Notice,
}

impl Severity {
    pub fn text(self) -> &'static str {
        match self {
            Severity::Fatal => "fatal",
            Severity::Notice => "notice",
        }
    }
}

/// One finding: the file, the line, its severity, its code and what it says.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

/// The store's own types, each kept in a table named by its name in lower
/// case, which no type or observation kind of a module is named as,
/// ignoring case (`DESIGN.md` §9, ADR-0265).
const BUILT_IN_TABLES: &[&str] = &[
    crate::model::OPERATOR_TYPE,
    crate::model::PROPOSAL,
    crate::model::DECLARATION_CHANGE,
    crate::model::SUBSCRIPTION,
    crate::model::LABEL,
];

/// The kinds of declaration a module names, by the key that holds them.
const DECLARES: &[&str] = &[
    "enumerations",
    "values",
    "sequences",
    "evaluators",
    "machines",
    "types",
];

/// What the checks find, with the figures a publish report carries beside
/// them (`publish-and-import.md` §2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub findings: Vec<Finding>,
    /// For each type step 5 analysed, the guard conditions it decided in
    /// full and all it read (ADR-0137 decision 3).
    pub analysed: BTreeMap<String, (usize, usize)>,
    /// For each transition, `<Type>.<transition>`, the examples that
    /// request it, applied or refused (ADR-0136).
    pub examples: BTreeMap<String, Vec<String>>,
    /// Each invariant a type declares, `<Type>.<name>`, by its form:
    /// `local`, `traversal` or `type_scan` (§3.4, ADR-0055).
    pub forms: BTreeMap<String, String>,
    /// Each invariant a type declares, `<Type>.<name>`, with the
    /// transitions that could violate it (`DESIGN.md` §5.6).
    pub violators: BTreeMap<String, Vec<String>>,
}

/// The findings over the modules and examples files given, in import
/// order, each with its name; `previous` maps a file to the text of the
/// version before it.
pub fn check(files: &[(String, String)], previous: &BTreeMap<String, String>) -> Vec<Finding> {
    checked(files, previous).findings
}

/// Whether a character is in YAML's printable set, which PyYAML's reader
/// admits (YAML 1.2 §5.1, `c-printable`).
fn printable(c: char) -> bool {
    matches!(c,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{7E}' | '\u{85}' | '\u{A0}'..='\u{D7FF}'
        | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// A character that shows nothing or reorders what follows: a
/// bidirectional control, a zero-width or invisible mark, by its code point.
fn hiding(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{FEFF}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
    )
}

thread_local! {
    /// When the checks running on this thread must end by, if they must.
    static UNTIL: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    /// Whether they passed it, after which nothing more is unfolded.
    static LATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static STEPS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The checks this thread runs held to a deadline while the guard lives: a
/// dry run's, so a change's checks, which unfold every expression a derived
/// attribute reads at each read, hold its slot no longer than that
/// (eleventh production review).
#[derive(Debug)]
pub struct Until {
    before: Option<std::time::Instant>,
}

/// Holds the checks on this thread to `at`, where it is given.
pub fn until(at: Option<std::time::Instant>) -> Until {
    LATE.set(false);
    Until {
        before: UNTIL.replace(at),
    }
}

impl Until {
    /// Whether the checks passed the deadline, their findings incomplete.
    pub fn passed(&self) -> bool {
        LATE.get()
    }
}

impl Drop for Until {
    fn drop(&mut self) {
        UNTIL.set(self.before);
        LATE.set(false);
    }
}

/// Whether the checks have passed their deadline: read at each step that
/// unfolds a derived attribute into what reads it, the clock every 256 such
/// steps. Once late, no such step unfolds anything, so the checks end in
/// time linear in the change, their findings discarded.
pub(crate) fn late() -> bool {
    if LATE.get() {
        return true;
    }
    let Some(at) = UNTIL.get() else {
        return false;
    };
    let n = STEPS.get().wrapping_add(1);
    STEPS.set(n);
    if n.is_multiple_of(256) && std::time::Instant::now() > at {
        LATE.set(true);
    }
    LATE.get()
}

/// The findings, with the figures beside them, over the files `check` takes,
/// given with no directory, so an example's `publish` step is not run.
pub fn checked(files: &[(String, String)], previous: &BTreeMap<String, String>) -> Checked {
    checked_reading(files, previous, &run::no_files)
}

/// [`checked`], an example's `publish` step reading the files it names
/// through `read`, each beside the examples file (ADR-0166 decision 3).
pub fn checked_reading(
    files: &[(String, String)],
    previous: &BTreeMap<String, String>,
    read: run::Reader<'_>,
) -> Checked {
    checked_as(files, previous, read, false)
}

/// The checks, `previous` a store's installed version where `installed`
/// is set and else the version before it. Against the installed version,
/// as a publish checks a change, a mapping naming a state, a member or an
/// attribute that version lacks is left to the publish, which notices it
/// as an entry with nothing to act on; against the version before it is a
/// fatal mistake (ADR-0230 decisions 2 and 5).
pub fn checked_as(
    files: &[(String, String)],
    previous: &BTreeMap<String, String>,
    read: run::Reader<'_>,
    installed: bool,
) -> Checked {
    let mut out = Checked::default();
    let found = &mut out.findings;
    let schema = match Schema::flow() {
        Ok(s) => s,
        Err(e) => {
            found.push(Finding {
                file: "flow.schema.json".into(),
                line: 1,
                severity: Severity::Fatal,
                code: "schema".into(),
                message: e.0,
            });
            return out;
        }
    };
    let examples_schema = match Schema::examples() {
        Ok(s) => s,
        Err(e) => {
            found.push(Finding {
                file: "examples.schema.json".into(),
                line: 1,
                severity: Severity::Fatal,
                code: "schema".into(),
                message: e.0,
            });
            return out;
        }
    };
    let mut examples_files = Vec::new();
    // each module that reached the end of step 3, for step 4: its file's
    // index, its tree and its document
    let mut modules: Vec<(usize, crate::yaml::Node, Value)> = Vec::new();
    let mut parsed = 0usize;
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // each module's values, which no other module imports in this release
    // (ADR-0254)
    let mut values_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // each module's observation kinds, which another imports by name (ADR-0270)
    let mut recorded_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // each module that declares who approves a version, in the order
    // checked, with the kinds it declares, sorted (ADR-0187 decision 1)
    let mut approvers: Vec<(String, Vec<String>)> = Vec::new();
    // the agent kinds of actor declared, and each module's transitions open
    // to them, by its file and its `module` line (ADR-0189 decision 1)
    let mut agents: Vec<String> = Vec::new();
    let mut opened: Vec<(String, usize, BTreeMap<String, usize>)> = Vec::new();
    // every type of the modules checked so far, as the view holds it
    let mut library = doc::Obj::new();
    // the most each derived attribute's name unfolds to in those modules
    // (`raw::fan_out_errors`)
    let mut unfolded: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    // every machine declared, a type of the view that no object has
    let mut machines: BTreeSet<String> = BTreeSet::new();
    let mut uses: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // each module's types, enumerations and machines, which one store holds
    // together (ADR-0163 decision 5)
    let mut stored: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // each type's and observation kind's name in lower case, the table a
    // store keeps its objects in, with the name, its module and whether it
    // is a type (ADR-0265)
    let mut tables: BTreeMap<String, (String, String, bool)> = BTreeMap::new();
    // every type a module of the version moves, which a reference in any
    // module follows (`flow-format.md` §4.16, issue #60)
    let moved = migration::moved_types(files);
    // every enumeration a module of the version renames, which an attribute
    // in any module follows (ADR-0247)
    let renames = migration::renamed_enumerations(files);
    let enum_renames: BTreeMap<String, String> = renames
        .iter()
        .map(|(_, o, n)| (o.clone(), n.clone()))
        .collect();
    let enum_modules = migration::version_enumerations(files);
    let enums_before = migration::previous_enumerations(previous);
    // every type a module checked declares, and each type and enumeration of
    // the version before by its module's file: one that changes module under
    // its own name is the same, neither gone from the module it left nor new
    // in the one it reached (ADR-0229 decision 7)
    let version_types = migration::version_types(files);
    let homes = migration::previous_homes(previous);
    // every attribute a module of the version renames, which an each in any
    // module may derive (ADR-0290)
    let attribute_renames = migration::renamed_attributes(files);
    for (index, (file, text)) in files.iter().enumerate() {
        let fatal = |found: &mut Vec<Finding>, line: usize, code: &str, message: String| {
            found.push(Finding {
                file: file.clone(),
                line,
                severity: Severity::Fatal,
                code: code.into(),
                message,
            });
        };
        // a source shows what it says: a bidirectional control or an
        // invisible formatting character can make it read otherwise than it
        // shows (fifth production review, ADR-0190 decision 9)
        if let Some((i, c)) = text
            .char_indices()
            .find(|(i, c)| hiding(*c) && !(*i == 0 && *c == '\u{FEFF}'))
        {
            fatal(
                found,
                text[..i].matches('\n').count() + 1,
                "yaml",
                format!(
                    "a bidirectional control or invisible formatting character, U+{:04X}, which can make a source read otherwise than it shows (ADR-0190)",
                    u32::from(c)
                ),
            );
            continue;
        }
        // a character outside YAML's printable set is refused, as PyYAML's
        // reader refuses it (the values audit's C2)
        if let Some((i, c)) = text.char_indices().find(|(_, c)| !printable(*c)) {
            fatal(
                found,
                text[..i].matches('\n').count() + 1,
                "yaml",
                format!(
                    "unacceptable character #x{:04x}: special characters are not allowed",
                    u32::from(c)
                ),
            );
            continue;
        }
        let node = match crate::yaml::load(text) {
            Ok(n) => n,
            Err(e) => {
                let mut message = e.message;
                if message == "mapping values are not allowed here" {
                    // an aggregate's body, sum(x in c: body), puts ": " inside
                    // a plain scalar
                    message.push_str(
                        "; a value containing a colon and a space, such as an aggregate's body, is quoted or written after >-",
                    );
                }
                fatal(found, e.line, "yaml", message);
                continue;
            }
        };
        parsed += 1;
        let mut doc = schema::typed(&node);
        if doc.get("examples_for").is_some() {
            // an examples file is checked once every module is (flow-format.md §11)
            examples_files.push((file.clone(), node, doc));
            continue;
        }
        let errors = schema::findings(&schema, &doc);
        if !errors.is_empty() {
            for (path, message) in errors {
                fatal(found, node.line_at(&path), "schema", message);
            }
            continue;
        }
        literals(&schema, &mut doc);
        let mut bad = false;
        let exprs = expressions(&schema, &doc);
        for (path, text) in &exprs {
            if let Err(e) = crate::expr::parse(text) {
                bad = true;
                fatal(
                    found,
                    node.line_at(path),
                    "syntax",
                    format!("{e}: not an expression of declaration-syntax.md §8"),
                );
            }
        }
        if bad {
            continue;
        }
        // a derived attribute unfolding past its bound is refused before any
        // later step walks it, the modules checked before counted (eleventh
        // and twelfth production reviews)
        let (wide, sizes) = raw::fan_out_errors(&doc, &exprs, &unfolded);
        if !wide.is_empty() {
            for (path, code, message) in wide {
                fatal(found, node.line_at(&path), &code, message);
            }
            continue;
        }
        for (name, n, deep) in sizes {
            let most = unfolded.entry(name).or_insert((0, 0));
            *most = (most.0.max(n), most.1.max(deep));
        }
        let module = doc
            .get("module")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let imports: Vec<(String, Vec<String>)> = doc
            .get("imports")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(m, names)| {
                        let names = names
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default();
                        (m.clone(), names)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (m, names) in &imports {
            let at = node.line_at(&[Seg::Key("imports".into()), Seg::Key(m.clone())]);
            let Some(theirs) = declared.get(m) else {
                found.push(Finding {
                    file: file.clone(),
                    line: at,
                    severity: Severity::Notice,
                    code: "imports".into(),
                    message: format!(
                        "{m} is not among the files checked, so steps 2 and 3 cannot check what is imported from it"
                    ),
                });
                continue;
            };
            // an observation kind a type of the module declares is imported by
            // name, as a create records it (ADR-0270)
            let recorded = recorded_of.get(m);
            for n in names {
                if !theirs.contains(n) && !recorded.is_some_and(|r| r.contains(n)) {
                    fatal(
                        found,
                        at,
                        "names",
                        format!("imports '{n}' from {m}, which does not declare it"),
                    );
                } else if values_of.get(m).is_some_and(|vs| vs.contains(n)) {
                    fatal(
                        found,
                        at,
                        "names",
                        format!(
                            "imports '{n}' from {m}, a value, which a module uses where it is declared in this release; a type of {m} holding it imports it with its fields (ADR-0254)"
                        ),
                    );
                }
            }
        }
        // a name is declared once across the closure: the modules this one
        // imports, and theirs (the model's check 33)
        let mut mine: BTreeMap<String, &str> = BTreeMap::new();
        for kind in DECLARES {
            if let Some(o) = doc.get(*kind).and_then(Value::as_object) {
                for n in o.keys() {
                    mine.insert(n.clone(), kind);
                }
            }
        }
        let mut closure = BTreeSet::new();
        let mut todo: Vec<String> = imports
            .iter()
            .map(|(m, _)| m.clone())
            .filter(|m| declared.contains_key(m))
            .collect();
        while let Some(m) = todo.pop() {
            if closure.insert(m.clone()) {
                todo.extend(
                    uses.get(&m)
                        .into_iter()
                        .flatten()
                        .filter(|n| declared.contains_key(*n))
                        .cloned(),
                );
            }
        }
        for m in &closure {
            let theirs = &declared[m];
            for (n, kind) in &mine {
                if theirs.contains(n) {
                    fatal(
                        found,
                        node.line_at(&[Seg::Key((*kind).to_string()), Seg::Key(n.clone())]),
                        "names",
                        format!(
                            "{n} is also declared by {m}, which is in this module's closure; a name is declared once across the closure (the model's check 33)"
                        ),
                    );
                }
            }
        }
        // who approves a version is declared alike by every module that
        // declares it (ADR-0187 decision 1)
        if let Some(kinds) = doc
            .get("publishing")
            .and_then(|p| p.get("taken_by"))
            .and_then(Value::as_array)
        {
            let mut kinds: Vec<String> = kinds
                .iter()
                .filter_map(|k| k.as_str().map(str::to_string))
                .collect();
            kinds.sort();
            if let Some((m, theirs)) = approvers.iter().find(|(_, t)| *t != kinds) {
                fatal(
                    found,
                    node.line_at(&[Seg::Key("publishing".into()), Seg::Key("taken_by".into())]),
                    "names",
                    format!(
                        "publishing.taken_by is [{}], where {m} declares [{}]; a version's approvers are declared alike by every module that declares them (ADR-0187)",
                        kinds.join(", "),
                        theirs.join(", ")
                    ),
                );
            }
            approvers.push((module.clone(), kinds));
        }
        // and across every module checked with it, since one store holds them
        // all: a type, an enumeration or a machine of a name once (ADR-0163)
        let held: BTreeSet<String> = mine
            .iter()
            .filter(|(_, k)| matches!(**k, "enumerations" | "values" | "machines" | "types"))
            .map(|(n, _)| n.clone())
            .collect();
        for (m, theirs) in &stored {
            if closure.contains(m) {
                continue;
            }
            for n in held.intersection(theirs) {
                fatal(
                    found,
                    node.line_at(&[Seg::Key(mine[n].to_string()), Seg::Key(n.clone())]),
                    "names",
                    format!(
                        "{n} is also declared by {m}, which is checked with this module; a store holds one type, enumeration, value or machine of a name (ADR-0163)"
                    ),
                );
            }
        }
        // a store keeps each type's objects, an observation kind's among
        // them, in a table named by its name in lower case, so no two are
        // named alike ignoring case, and none as a built-in type
        // (ADR-0265); two types named alike are refused above, as the
        // closure's or as a store's
        // every type, then every observation kind, as `check-flows.py` names them
        let mut named: Vec<(String, Vec<Seg>, bool)> = doc::obj(&doc, "types")
            .keys()
            .map(|tn| {
                (
                    tn.clone(),
                    vec![Seg::Key("types".into()), Seg::Key(tn.clone())],
                    true,
                )
            })
            .collect();
        for (tn, t) in doc::obj(&doc, "types") {
            for (on, o) in doc::obj(t, "observations") {
                if let Some(kind) = o.get("kind").and_then(Value::as_str) {
                    named.push((
                        kind.to_string(),
                        ["types", tn.as_str(), "observations", on.as_str(), "kind"]
                            .iter()
                            .map(|k| Seg::Key((*k).to_string()))
                            .collect(),
                        false,
                    ));
                }
            }
        }
        // a kind of actor is written qualified as `ActorKind.<kind>`, so
        // nothing a module declares takes that name (ADR-0269)
        let called = |k: &str| match k {
            "enumerations" => "an enumeration",
            "values" => "a value",
            "sequences" => "a sequence",
            "evaluators" => "an evaluator",
            "machines" => "a machine",
            _ => "a type",
        };
        let reserved = mine
            .get(ACTOR_KIND)
            .map(|k| {
                (
                    vec![Seg::Key((*k).to_string()), Seg::Key(ACTOR_KIND.into())],
                    called(k),
                )
            })
            .into_iter()
            .chain(
                named
                    .iter()
                    .filter(|(n, _, is_type)| !is_type && n == ACTOR_KIND)
                    .map(|(_, at, _)| (at.clone(), "an observation kind")),
            )
            .collect::<Vec<_>>();
        for (at, what) in reserved {
            fatal(
                found,
                node.line_at(&at),
                "names",
                format!(
                    "{ACTOR_KIND} cannot name {what}: {ACTOR_KIND}.<kind> names a kind of actor (ADR-0269)"
                ),
            );
        }
        for (n, at, is_type) in named {
            let low = n.to_lowercase();
            if let Some(built_in) = BUILT_IN_TABLES.iter().find(|b| b.to_lowercase() == low) {
                fatal(
                    found,
                    node.line_at(&at),
                    "names",
                    format!(
                        "{n} is named as the built-in type {built_in}, ignoring case; a store keeps each type's objects, an observation kind's among them, in a table named by its name in lower case (ADR-0265)"
                    ),
                );
            } else if let Some((other, m, other_type)) = tables.get(&low) {
                if !(is_type && *other_type && *other == n && *m != module) {
                    let by = if *m == module {
                        String::new()
                    } else {
                        format!(", which {m} declares")
                    };
                    let named_as = if *other == n {
                        format!("is declared again as a type or an observation kind{by}")
                    } else {
                        format!("is named as {other}{by}, ignoring case")
                    };
                    fatal(
                        found,
                        node.line_at(&at),
                        "names",
                        format!(
                            "{n} {named_as}; a store keeps each type's objects, an observation kind's among them, in a table named by its name in lower case (ADR-0265)"
                        ),
                    );
                }
            } else {
                tables.insert(low, (n, module.clone(), is_type));
            }
        }
        stored.insert(module.clone(), held);
        declared.insert(module.clone(), mine.keys().cloned().collect());
        recorded_of.insert(
            module.clone(),
            view::observation_kinds(doc::obj(&doc, "types"))
                .keys()
                .cloned()
                .collect(),
        );
        values_of.insert(
            module.clone(),
            doc::keys(&doc, "values").into_iter().collect(),
        );
        uses.insert(module, imports.into_iter().map(|(m, _)| m).collect());
        // step 3: the module's names and relationships, over its view
        let v = view::View::new(&doc, &library);
        let notice = |found: &mut Vec<Finding>, line: usize, code: String, message: String| {
            found.push(Finding {
                file: file.clone(),
                line,
                severity: Severity::Notice,
                code,
                message,
            });
        };
        // a type the version moves read in the module of the version before
        // that declared it, this module's own or another's, so a move is
        // checked alike from any module, a module new in the version among
        // them (ADR-0229); and so is a type or an enumeration this module
        // declares that another module declared, moved here under its own
        // name (ADR-0229 decision 7)
        let moving = !previous.is_empty()
            && !doc::obj(doc.get("migration").unwrap_or(&Value::Null), "moved_types").is_empty();
        let arriving = doc::keys(&doc, "types")
            .into_iter()
            .chain(doc::keys(&doc, "enumerations"))
            .any(|n| homes.get(&n).is_some_and(|f| f != file));
        let before = if moving || arriving {
            migration::previous_types(previous, file, &library)
        } else {
            doc::Obj::new()
        };
        let (pair, pair_notes) = match previous.get(file).and_then(|t| crate::yaml::load(t).ok()) {
            Some(prev) => migration::migration_pair_errors(
                &schema::typed(&prev),
                &doc,
                &library,
                &before,
                installed,
                &moved,
                &enum_renames,
                &enums_before,
                &version_types,
            ),
            None if moving || arriving => migration::migration_pair_errors(
                &Value::Object(doc::Obj::new()),
                &doc,
                &library,
                &before,
                installed,
                &moved,
                &enum_renames,
                &enums_before,
                &version_types,
            ),
            None => (Vec::new(), Vec::new()),
        };
        for (p, code, message) in pair_notes
            .into_iter()
            .chain(migration::final_admission_notes(&doc, &v.doc))
        {
            notice(found, node.line_at(&p), code, message);
        }
        let view_types = doc::obj(&v.doc, "types").clone();
        let fatal_found = raw::order_errors(&doc)
            .into_iter()
            .chain(raw::family_errors(&doc, &library))
            .chain(raw::machine_errors(&doc, &view_types))
            .chain(raw::acts_errors(&doc, &view_types))
            .chain(raw::decimal_errors(&doc))
            .chain(raw::type_name_errors(&doc))
            .chain(raw::declared_value_errors(&doc))
            .chain(raw::not_blank_errors(&doc))
            .chain(names::name_errors(&v.doc, &library))
            .chain(view::taken_by_errors(&v.doc))
            .chain(view::column_errors(&v.doc))
            .chain(view::rest_errors(&v.doc))
            .chain(view::each_rename_errors(
                &v.doc,
                &{
                    let mut kinds = library.clone();
                    kinds.extend(view_types.clone());
                    kinds
                },
                &attribute_renames,
            ))
            .chain(migration::migration_errors(&doc, &v.doc))
            .chain(migration::renamed_enumeration_errors(
                file,
                &renames,
                &enum_modules,
            ))
            .chain(pair);
        let mut seen: BTreeSet<(Vec<Seg>, String)> = BTreeSet::new();
        for (p, code, mut message) in fatal_found {
            let Some(p) = v.back(&p) else { continue };
            if let (Some(Seg::Key(first)), Some(Seg::Key(name))) = (p.first(), p.get(1))
                && first == "machines"
                && message.contains('\'')
            {
                // a machine's attributes are the ones it requires of its binders
                message = message.replace(
                    &format!(", which {name} does not declare"),
                    &format!(", which {name} does not require"),
                );
            }
            if seen.insert((p.clone(), message.clone())) {
                fatal(found, node.line_at(&p), &code, message);
            }
        }
        for (tn, t) in view_types {
            library.insert(tn, t);
        }
        machines.extend(doc::keys(&doc, "machines"));
        // each invariant a type declares, at the type declaring it, by its
        // form (§3.4, ADR-0055)
        for (tn, t) in view::types(&v.doc) {
            for (i, spec) in doc::obj(t, "invariants") {
                if !view::inherited(t, "invariants", i) {
                    let expr = spec.get("expression").map(doc::py_str).unwrap_or_default();
                    let form = names::invariant_form(&library, &tn, &expr, &BTreeSet::new());
                    out.forms.insert(format!("{tn}.{i}"), form.to_string());
                    out.violators.insert(
                        format!("{tn}.{i}"),
                        names::could_violate(&library, &tn, &expr, &machines),
                    );
                }
            }
        }
        for (p, code, message) in notices::notices(&v.doc)
            .into_iter()
            .chain(notices::unwritten(&v.doc, &doc))
            .chain(notices::absents(&v.doc, &library))
            .chain(notices::unknowns(&v.doc, &library))
            .chain(notices::befores(&v.doc))
            .chain(notices::vetoes(&v.doc, &library))
            .chain(notices::reaches(&v.doc))
        {
            if let Some(p) = v.back(&p) {
                notice(found, node.line_at(&p), code, message);
            }
        }
        agents.extend(notices::agent_kinds(&doc, &v.doc));
        opened.push((
            file.clone(),
            node.line_at(&[Seg::Key("module".into())]),
            notices::agent_open(&doc, &v.doc),
        ));
        modules.push((index, node, doc));
    }
    // where the version declares an agent kind of actor, each module's
    // transitions an agent may take on the wire, which name no taken_by; its
    // generated tools offer them only for proposing (ADR-0189 decision 1)
    // and where none declares who approves a version, the default the engine
    // applies, an agent refused and any other kind taken (ADR-0187,
    // ADR-0190 decision 10, ADR-0195 decision 4)
    if !agents.is_empty()
        && approvers.is_empty()
        && let Some((file, line, _)) = opened.first()
    {
        let mut kinds = agents.clone();
        kinds.sort();
        found.push(Finding {
            file: file.clone(),
            line: *line,
            severity: Severity::Notice,
            code: "publishing_open".into(),
            message: format!(
                "the version declares an agent kind of actor ({}) and no module declares publishing.taken_by, so an agent's approval of the next version is refused and any other kind's taken; declare publishing: {{ taken_by: [human] }} to say who approves (ADR-0195)",
                kinds.join(", ")
            ),
        });
    }
    if !agents.is_empty() {
        agents.sort();
        for (file, line, counts) in opened {
            if counts.is_empty() {
                continue;
            }
            let by_type: Vec<String> = counts.iter().map(|(tn, n)| format!("{tn} ({n})")).collect();
            found.push(Finding {
                file,
                line,
                severity: Severity::Notice,
                code: "agent_open".into(),
                message: format!(
                    "an agent may take on the wire the transitions here that name no taken_by: {}, since the version declares an agent kind of actor ({}); an agent's generated tools offer them only for proposing, where they may be proposed (ADR-0189)",
                    by_type.join(", "),
                    agents.join(", ")
                ),
            });
        }
    }
    let all_parsed = parsed == files.len();
    // each examples file's shape, then what it names against the modules
    // checked (publish-and-import.md §1 step 1, flow-format.md §11)
    let by_name: BTreeMap<String, Value> = modules
        .iter()
        .map(|(_, _, d)| (doc::str_or(d, "module", ""), d.clone()))
        .collect();
    for (file, node, doc) in &examples_files {
        let mut errors: Vec<(doc::Path, String, String)> =
            schema::examples_findings(&examples_schema, doc)
                .into_iter()
                .map(|(path, message)| (path, "schema".to_string(), message))
                .collect();
        if errors.is_empty() {
            let (named, requested, exercised, seen) =
                examples::example_errors(doc, &library, &by_name);
            for ((tn, xn), names) in &requested {
                out.examples
                    .entry(format!("{tn}.{xn}"))
                    .or_default()
                    .extend(names.iter().cloned());
            }
            if named.is_empty() {
                let module = doc::str_or(doc, "examples_for", "");
                let (untaken, untested) =
                    examples::uncovered(&by_name[&module], &library, &requested, &exercised);
                let unread = examples::starting_before(doc);
                for message in examples::coverage_notices(&module, &untaken, &untested, &unread) {
                    found.push(Finding {
                        file: file.clone(),
                        line: node.line_at(&[crate::yaml::Seg::Key("examples".into())]),
                        severity: Severity::Notice,
                        code: "coverage".into(),
                        message,
                    });
                }
                // each rule no example sees act (ADR-0304)
                for message in examples::rule_coverage(&by_name[&module], &library, &seen, &unread)
                {
                    found.push(Finding {
                        file: file.clone(),
                        line: node.line_at(&[crate::yaml::Seg::Key("examples".into())]),
                        severity: Severity::Notice,
                        code: "rule_coverage".into(),
                        message,
                    });
                }
            }
            errors = named;
        }
        for (path, code, message) in errors {
            found.push(Finding {
                file: file.clone(),
                line: node.line_at(&path),
                severity: Severity::Fatal,
                code,
                message,
            });
        }
    }
    // step 4, the sixty-four checks, once no file has a fatal finding and
    // every file loaded, over every module together (ADR-0156 decision 1)
    if all_parsed && !found.iter().any(|f| f.severity == Severity::Fatal) {
        let docs: Vec<Value> = modules.iter().map(|(_, _, d)| d.clone()).collect();
        let mut fours: Vec<(usize, usize, u32, String)> = model::checks(&docs)
            .into_iter()
            .map(|f| {
                let (index, node, _) = &modules[f.module];
                (*index, node.line_at(&f.path), f.check, f.message)
            })
            .collect();
        // the text checker reports a check's words once, at the first line
        fours.sort();
        let mut said = BTreeSet::new();
        for (index, line, check, message) in fours {
            if said.insert((check, message.clone())) {
                found.push(Finding {
                    file: files[index].0.clone(),
                    line,
                    severity: Severity::Fatal,
                    code: format!("check {check}"),
                    message,
                });
            }
        }
    }
    // step 5, contradictions within one type, once step 4 found nothing
    // fatal: each module's own types, as the view reads them (ADR-0137)
    if all_parsed && !found.iter().any(|f| f.severity == Severity::Fatal) {
        let mut enums: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (_, _, doc) in &modules {
            for (n, members) in doc::obj(doc, "enumerations") {
                let members = members
                    .as_array()
                    .map(|a| a.iter().map(doc::py_str).collect())
                    .unwrap_or_default();
                enums.insert(n.clone(), members);
            }
        }
        // a follow of a transition changes another object, as a cascade does
        // (ADR-0292)
        let followed = names::followed_by(&library);
        for (index, node, doc) in &modules {
            for tn in doc::obj(doc, "types").keys() {
                let Some(t) = library.get(tn) else { continue };
                if doc::flag(t, "abstract") {
                    continue;
                }
                let mine: BTreeSet<String> = followed
                    .keys()
                    .filter(|(k, _)| k == tn)
                    .map(|(_, w)| w.clone())
                    .collect();
                let (logic, whole, total) = logic::analyse_type(tn, t, &enums, &mine);
                out.analysed.insert(tn.clone(), (whole, total));
                for (path, fatal, code, message) in logic {
                    found.push(Finding {
                        file: files[*index].0.clone(),
                        line: node.line_at(&path),
                        severity: if fatal {
                            Severity::Fatal
                        } else {
                            Severity::Notice
                        },
                        code: code.to_string(),
                        message,
                    });
                }
            }
        }
    }
    // step 6, each example run by the core against the modules checked,
    // once nothing before it is fatal (flow-format.md §11.5, ADR-0156
    // decision 3)
    if all_parsed
        && !examples_files.is_empty()
        && !found.iter().any(|f| f.severity == Severity::Fatal)
    {
        let lib = crate::model::Library::load(files);
        for (file, node, doc) in &examples_files {
            let ran = match &lib {
                Ok(lib) => run::run_examples(lib, doc, file, read),
                Err(e) => doc::obj(doc, "examples")
                    .keys()
                    .map(|n| {
                        (
                            n.clone(),
                            run::Outcome::NotRun(format!(
                                "the modules, which the core cannot load: {}:{}: {}",
                                e.file, e.line, e.message
                            )),
                        )
                    })
                    .collect(),
            };
            for (name, outcome) in ran {
                let line = node.line_at(&[
                    crate::yaml::Seg::Key("examples".into()),
                    crate::yaml::Seg::Key(name.clone()),
                ]);
                match outcome {
                    run::Outcome::Passed => {}
                    run::Outcome::Failed(why) => found.push(Finding {
                        file: file.clone(),
                        line,
                        severity: Severity::Fatal,
                        code: "example".into(),
                        message: format!("{name}: {why}"),
                    }),
                    run::Outcome::NotRun(what) => found.push(Finding {
                        file: file.clone(),
                        line,
                        severity: Severity::Notice,
                        code: "notrun".into(),
                        message: format!(
                            "{name} is not run: it reaches {what}, which the core does not yet run"
                        ),
                    }),
                }
            }
        }
    }
    out
}

/// The schemas a schema stands for: itself, or the expression it refers to,
/// with its references followed and its alternatives and conditional
/// branches added, as `check-flows.py`'s `branches` follows them.
fn branches<'s>(schema: &'s Schema, sch: &'s Value) -> Vec<&'s Value> {
    if let Some(r) = sch.get("$ref").and_then(Value::as_str) {
        if r == EXPRESSION {
            return vec![sch];
        }
        return schema
            .resolve(r)
            .map(|t| branches(schema, t))
            .unwrap_or_default();
    }
    let mut out = vec![sch];
    for k in ["anyOf", "oneOf", "allOf"] {
        for b in sch.get(k).and_then(Value::as_array).into_iter().flatten() {
            out.extend(branches(schema, b));
        }
    }
    for k in ["then", "else"] {
        if let Some(b) = sch.get(k) {
            out.extend(branches(schema, b));
        }
    }
    out
}

const EXPRESSION: &str = "#/definitions/expression";

/// The schemas for a mapping's key or a sequence's items, under a set.
fn inner<'s>(schema: &'s Schema, schemas: &[&'s Value], key: Option<&str>) -> Vec<&'s Value> {
    let mut out = Vec::new();
    for sch in schemas {
        match key {
            Some(k) => {
                if let Some(sub) = sch.get("properties").and_then(|p| p.get(k)) {
                    out.extend(branches(schema, sub));
                } else if let Some(sub @ Value::Object(_)) = sch.get("additionalProperties") {
                    out.extend(branches(schema, sub));
                }
            }
            None => {
                if let Some(sub @ Value::Object(_)) = sch.get("items") {
                    out.extend(branches(schema, sub));
                }
            }
        }
    }
    out
}

fn is_expression(schemas: &[&Value]) -> bool {
    schemas
        .iter()
        .any(|s| s.get("$ref").and_then(Value::as_str) == Some(EXPRESSION))
}

fn yaml_literal(v: &Value) -> bool {
    v.is_boolean() || v.is_number()
}

/// Each expression written as YAML's own boolean or number given its
/// literal (`flow-format.md` §5), where the schema expects an expression and
/// no alternative takes the value as YAML's own, as `final: true` and
/// `limit: 50` are (`check-flows.py`'s `literals`).
fn literals(schema: &Schema, doc: &mut Value) {
    fn native(sch: &Value) -> bool {
        let typed = match sch.get("type") {
            Some(Value::String(t)) => matches!(t.as_str(), "boolean" | "integer" | "number"),
            Some(Value::Array(ts)) => ts
                .iter()
                .any(|t| matches!(t.as_str(), Some("boolean" | "integer" | "number"))),
            _ => false,
        };
        typed
            || sch.get("const").is_some_and(yaml_literal)
            || sch
                .get("enum")
                .and_then(Value::as_array)
                .is_some_and(|e| e.iter().any(yaml_literal))
    }
    fn walk(schema: &Schema, node: &mut Value, schemas: &[&Value]) {
        let convert = |v: &Value, inner: &[&Value]| {
            yaml_literal(v) && is_expression(inner) && !inner.iter().any(|s| native(s))
        };
        match node {
            Value::Object(o) => {
                for (k, v) in o.iter_mut() {
                    let sub = inner(schema, schemas, Some(k));
                    if convert(v, &sub) {
                        *v = Value::String(literal(v));
                    } else {
                        walk(schema, v, &sub);
                    }
                }
            }
            Value::Array(items) => {
                let sub = inner(schema, schemas, None);
                for v in items.iter_mut() {
                    if convert(v, &sub) {
                        *v = Value::String(literal(v));
                    } else {
                        walk(schema, v, &sub);
                    }
                }
            }
            _ => {}
        }
    }
    let top = branches(schema, schema.root());
    walk(schema, doc, &top);
}

/// A boolean or a number as Python's `str` writes it, which is the literal
/// the reference checker gives it.
fn literal(v: &Value) -> String {
    match v {
        Value::Bool(true) => "true".into(),
        Value::Bool(false) => "false".into(),
        Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), py_float),
        other => other.to_string(),
    }
}

/// Python's `repr` of a float: the shortest digits that round-trip, with
/// `.0` on a whole number and an exponent below 1e-4 or from 1e16.
fn py_float(f: f64) -> String {
    let a = f.abs();
    if a != 0.0 && !(1e-4..1e16).contains(&a) {
        let s = format!("{f:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let e: i32 = e.parse().unwrap_or(0);
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let s = format!("{f}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

/// Every expression in a description, with its path: the positions the
/// schema marks as expressions (`flowexpr.expressions`).
fn expressions(schema: &Schema, doc: &Value) -> Vec<(Vec<Seg>, String)> {
    fn walk(
        schema: &Schema,
        node: &Value,
        schemas: &[&Value],
        path: &mut Vec<Seg>,
        out: &mut Vec<(Vec<Seg>, String)>,
    ) {
        if is_expression(schemas) && (node.is_string() || yaml_literal(node)) {
            let text = node.as_str().map_or_else(|| literal(node), str::to_string);
            out.push((path.clone(), text));
            return;
        }
        match node {
            Value::Object(o) => {
                for (k, v) in o {
                    let sub = inner(schema, schemas, Some(k));
                    path.push(Seg::Key(k.clone()));
                    walk(schema, v, &sub, path, out);
                    path.pop();
                }
            }
            Value::Array(items) => {
                let sub = inner(schema, schemas, None);
                for (i, v) in items.iter().enumerate() {
                    path.push(Seg::Index(i));
                    walk(schema, v, &sub, path, out);
                    path.pop();
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let top = branches(schema, schema.root());
    walk(schema, doc, &top, &mut Vec::new(), &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEDGER: &str = "module: ledger\ncategories: [live, closed]\ntypes:\n  Account:\n    description: An account.\n    tracking: record\n    attributes:\n      count: { type: int }\n    states:\n      OPEN: { category: live }\n      SHUT: { category: closed, final: true }\n    derived_attributes:\n      refused: { description: Its refusals., expression: \"count(a in this.attempts)\" }\n    transitions:\n      open: { kind: initial, to: OPEN, required_inputs: [count] }\n      shut: { kind: external, from: [OPEN], to: SHUT }\n";

    fn fatal(module: &str) -> Vec<String> {
        let files = [("ledger.yaml".to_string(), module.to_string())];
        check(&files, &BTreeMap::new())
            .into_iter()
            .filter(|f| f.severity == Severity::Fatal)
            .map(|f| f.message)
            .collect()
    }

    /// An object's attempts read outside a metric are refused twice by step
    /// 3, by its reads and by its typing (the model's check 24), each saying
    /// the attempt log is a metric's to read; a metric over objects reads
    /// them (ADR-0286).
    #[test]
    fn an_objects_attempts_are_a_metrics_to_read() {
        let said = fatal(LEDGER);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(
            said.iter()
                .all(|m| m.contains("attempt log, which a metric reads alone (ADR-0286)")),
            "{said:?}"
        );
        let metric = LEDGER.replace(
            "      refused: { description: Its refusals., expression: \"count(a in this.attempts)\" }\n",
            "      doubled: { description: Twice the count., expression: count * 2 }\n",
        ) + "    metrics:\n      refused_often:\n        description: Accounts refused more than once.\n        source: objects\n        item: o\n        expression: \"count(where count(a in o.attempts) > 1)\"\n";
        assert_eq!(fatal(&metric), Vec::<String>::new());
    }
}
