//! Step 6 of the flow checker: each example of an examples file run by the
//! core against the version under publish (ADR-0156 decision 3,
//! `flow-format.md` §11.5).
//!
//! Each example runs in an empty in-memory store holding version 0 and the
//! modules checked, or the version before it names, which a `publish: {
//! version: change }` step installs them over (ADR-0232), its clock starting
//! where every example's does, and is
//! played as the Flow Studio's replay plays one through the wire
//! (`apps/flow-studio/server/tests/replay.py`): each step a request, a
//! decision on a proposal or an import, and each expectation matched against
//! the verdict, the object and the events, as `flow-format.md` §11.4 states.
//! This is a port of that matcher, the wire's calls replaced by the core's
//! own: an outcome is `passed`, `failed` or `not run`, the last where the
//! core reaches what it does not yet run. A `publish` step and a `before`
//! read their files through the reader its caller gives, each beside the
//! examples file or carried in a change; one finding none does not run the
//! example (ADR-0166 decision 3, ADR-0232 decision 2).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value as Json, json};

use super::doc::{list, obj, py_str, re, str_or};
use super::logic::Rat;
use crate::import::{ImportBatch, ImportedObject, Raise, import_batch};
use crate::model::{DECLARATION_CHANGE, Library, OPERATOR};
use crate::reads;
use crate::request::{Request, request};
use crate::store::{Event, Store};
use crate::value::{parse_duration, parse_timestamp, timestamp_text};
use crate::verdict::Verdict;
use crate::wire::encode;

/// Where every example's clock starts (`flow-format.md` §11.3).
pub const CLOCK_START: &str = "2026-01-01T00:00:00Z";

const VERBS: &[&str] = &["request", "propose", "approve", "reject", "withdraw"];

/// The members every object has, and their kinds (`flow-format.md` §5).
const BUILT_IN: &[(&str, &str)] = &[
    ("id", "text"),
    ("open", "bool"),
    ("created_at", "timestamp"),
    ("created_by_kind", "text"),
    ("recorded_from", "timestamp"),
    ("declaration_version", "int"),
];

static INSTANT: LazyLock<Regex> = LazyLock::new(|| re(r"^now(?: ([+-]) ([0-9]+) (\w+))?$"));

/// How an example's run ends: an outcome, `passed` or `failed`, or `not
/// run`, with why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed(String),
    NotRun(String),
}

/// Why a run stopped before its expectation was matched.
enum Stop {
    Failed(String),
    NotRun(String),
}

type Played<T> = Result<T, Stop>;

fn failed<T>(why: impl Into<String>) -> Played<T> {
    Err(Stop::Failed(why.into()))
}

impl From<crate::store::StoreError> for Stop {
    fn from(e: crate::store::StoreError) -> Stop {
        Stop::Failed(format!("the store failed: {e}"))
    }
}

/// A construct the core does not run is an example not run; a read of the
/// store that failed is the store's failure (ADR-0164).
impl From<crate::eval::NotRun> for Stop {
    fn from(e: crate::eval::NotRun) -> Stop {
        match e {
            crate::eval::NotRun::Unsupported(w) => Stop::NotRun(w),
            // a call with no stubbed answer fails the example (flow-format.md
            // §11.3, ADR-0136, D722)
            crate::eval::NotRun::Unanswered(c) => Stop::Failed(format!(
                "the evaluator function {}.{} is called, and the example stubs no answer for it",
                c.evaluator, c.function
            )),
            crate::eval::NotRun::Unreadable(w) => Stop::Failed(format!("the store failed: {w}")),
            crate::eval::NotRun::TimedOut(w) => Stop::Failed(w),
            e @ crate::eval::NotRun::OutOfRange(_) => Stop::NotRun(e.what().to_string()),
        }
    }
}

impl From<crate::request::NoVerdict> for Stop {
    fn from(e: crate::request::NoVerdict) -> Stop {
        match e {
            crate::request::NoVerdict::NotRun(n) => Stop::from(n),
            crate::request::NoVerdict::KeyReused { key } => {
                Stop::Failed(format!("the key {key} was applied to another request"))
            }
        }
    }
}

/// Where a `publish` step reads a file it names: the file of that name
/// beside the examples file, none where it was given with no directory.
pub type Reader<'r> = &'r dyn Fn(&str) -> Option<String>;

/// A reader that finds no file, for an examples file given with no
/// directory.
pub fn no_files(_name: &str) -> Option<String> {
    None
}

/// One example's run: the store it runs in, the aliases it has bound, where
/// its examples file is, by name and by the reader of the files beside it,
/// and the modules of the version under publish, which a `publish: {
/// version: change }` step installs (ADR-0232 decision 3).
struct Player<'r> {
    store: Store,
    aliases: BTreeMap<String, String>,
    types: BTreeMap<String, String>,
    file: &'r str,
    read: Reader<'r>,
    change: &'r [(String, String)],
}

impl Player<'_> {
    // ── reading ──────────────────────────────────────────────────────────
    /// A type's declaration as the module gives it.
    fn decl(&self, tn: &str) -> Played<Json> {
        match self.store.lib.type_(tn) {
            Some(t) => Ok(t.source.clone()),
            None => failed(format!("no type {tn} is declared")),
        }
    }

    fn type_of(&mut self, oid: &str) -> Played<String> {
        if let Some(t) = self.types.get(oid) {
            return Ok(t.clone());
        }
        let world = self.store.snapshot()?;
        let Some(o) = world.get(oid)? else {
            return failed(format!("no object {oid}"));
        };
        let t = o.type_.clone();
        drop(world);
        self.types.insert(oid.to_string(), t.clone());
        Ok(t)
    }

    fn alias(&self, a: &str) -> Played<String> {
        match self.aliases.get(a) {
            Some(id) => Ok(id.clone()),
            None => failed(format!("no object is named {a}")),
        }
    }

    /// An object as the wire's `get` reports it: its state, its attributes
    /// and derived attributes encoded as the wire carries them, and the
    /// members every object has (the service's `object_json`).
    fn object(&self, id: &str) -> Played<Json> {
        let world = self.store.snapshot()?;
        let Some(view) = reads::get(&world, id)? else {
            return failed(format!("no object {id}"));
        };
        let o = &view.object;
        let Some(t) = self.store.lib.type_(&o.type_) else {
            return failed(format!("no type {} is declared", o.type_));
        };
        let declaration_version = self
            .store
            .history(&o.id)?
            .last()
            .map_or(self.store.lib.version, |e| e.declaration_version);
        let mut attributes = serde_json::Map::new();
        for (n, _) in &t.attributes {
            attributes.insert(n.clone(), encode(&o.attr(n)));
        }
        for (n, v) in &view.derived {
            attributes.insert(n.clone(), encode(v));
        }
        Ok(json!({
            "id": o.id, "type": o.type_, "state": o.state, "declaration_version": declaration_version,
            "created_at": timestamp_text(o.created_at), "created_by_kind": o.created_by_kind,
            "attributes": attributes, "recorded_from": timestamp_text(o.recorded_from), "open": view.open,
        }))
    }

    // ── an example's value as the wire carries it ────────────────────────
    fn instant(&self, v: &Json) -> Played<String> {
        let Some(text) = v.as_str() else {
            return failed(format!("{} is not a time", py_str(v)));
        };
        let Some(m) = INSTANT.captures(text) else {
            return match parse_timestamp(text) {
                Some(t) => Ok(timestamp_text(t)),
                None => failed(format!("{text} is not a time")),
            };
        };
        let shift = match (m.get(1), m.get(2), m.get(3)) {
            (Some(sign), Some(n), Some(unit)) => {
                let Some(s) = parse_duration(&format!("{} {}", n.as_str(), unit.as_str())) else {
                    return failed(format!("{text} is not a time"));
                };
                if sign.as_str() == "-" { -s } else { s }
            }
            _ => 0,
        };
        Ok(timestamp_text(self.store.now + shift))
    }

    fn wire_value(&self, v: &Json, spec: Option<&Json>) -> Played<Json> {
        let spec = spec.cloned().unwrap_or(Json::Null);
        if v.is_null() {
            return Ok(Json::Null);
        }
        if let Some(r) = spec.get("reference") {
            if py_str(r).ends_with("[]") {
                let items = v.as_array().map(Vec::as_slice).unwrap_or_default();
                return items
                    .iter()
                    .map(|a| self.alias(&py_str(a)).map(Json::from))
                    .collect::<Played<Vec<_>>>()
                    .map(Json::Array);
            }
            return self.alias(&py_str(v)).map(Json::from);
        }
        // a list an each takes, written as a list of mappings, each field as
        // its input declares it, as `declaration` gives the entries (ADR-0290)
        if let (Some(fields), Json::Array(entries)) = (spec.get("entries"), v) {
            let mut out = Vec::new();
            for entry in entries {
                let Json::Object(given) = entry else {
                    out.push(entry.clone());
                    continue;
                };
                let mut one = serde_json::Map::new();
                for (f, x) in given {
                    one.insert(f.clone(), self.wire_value(x, fields.get(f))?);
                }
                out.push(Json::Object(one));
            }
            return Ok(Json::Array(out));
        }
        let typ = spec.get("type").map(py_str).unwrap_or_default();
        // a value of several fields, written as a mapping of its fields, each
        // as its own type (ADR-0254)
        if let (Some(vt), Json::Object(given)) = (self.store.lib.values.get(&typ), v) {
            let fields = vt.source.get("attributes").cloned().unwrap_or(Json::Null);
            let mut out = serde_json::Map::new();
            for (f, x) in given {
                out.insert(f.clone(), self.wire_value(x, fields.get(f))?);
            }
            return Ok(Json::Object(out));
        }
        if let Some(item) = typ.strip_suffix("[]") {
            let mut one = spec.clone();
            if let Some(o) = one.as_object_mut() {
                o.insert("type".into(), json!(item));
            }
            let items = v.as_array().map(Vec::as_slice).unwrap_or_default();
            return items
                .iter()
                .map(|x| self.wire_value(x, Some(&one)))
                .collect::<Played<Vec<_>>>()
                .map(Json::Array);
        }
        if typ == "timestamp" {
            return self.instant(v).map(Json::from);
        }
        // a file written by its name is a file whose content is the name
        // (`flow-format.md` §11.3, ADR-0173 decision 11)
        if typ == "file"
            && let Some(name) = v.as_str()
        {
            return Ok(named_file(name));
        }
        // a decimal is a string on the wire
        if typ.starts_with("decimal") && v.is_number() {
            return Ok(json!(py_str(v)));
        }
        // an enumeration member, written qualified
        if let Some(s) = v.as_str()
            && typ.starts_with(|c: char| c.is_ascii_uppercase())
            && let Some((_, member)) = s.split_once('.')
        {
            return Ok(json!(member));
        }
        Ok(v.clone())
    }

    // ── a step ───────────────────────────────────────────────────────────
    fn advance(&mut self, after: Option<&Json>) -> Played<()> {
        let Some(after) = after.filter(|a| !a.is_null()) else {
            return Ok(());
        };
        match parse_duration(&py_str(after)) {
            Some(s) if s >= 0 => {
                self.store.now += s;
                Ok(())
            }
            _ => failed(format!(
                "advance takes a duration such as '1 h': {}",
                py_str(after)
            )),
        }
    }

    /// The type a family's legacy keys are qualified by: its farthest base,
    /// or itself (ADR-0154, C23).
    fn root(&self, tn: &str) -> Played<String> {
        let mut tn = tn.to_string();
        let mut seen = std::collections::BTreeSet::new();
        while seen.insert(tn.clone()) {
            match self.decl(&tn)?.get("extends").filter(|e| !e.is_null()) {
                Some(base) => tn = py_str(base),
                None => break,
            }
        }
        Ok(tn)
    }

    /// An import step: a one-object batch, its legacy key the step's alias,
    /// admitting nothing; the object is then found by its legacy key
    /// (ADR-0154).
    fn imported(&mut self, im: &Json) -> Played<()> {
        self.advance(im.get("after"))?;
        let (tn, key) = (str_or(im, "type", ""), str_or(im, "as", ""));
        let specs = obj(&self.decl(&tn)?, "attributes").clone();
        let mut attributes = BTreeMap::new();
        for (k, v) in obj(im, "values") {
            let spec = specs.get(k);
            // a reference names another imported object by its legacy key,
            // which is its alias
            let value = if spec.is_some_and(|s| s.get("reference").is_some()) {
                v.clone()
            } else {
                self.wire_value(v, spec)?
            };
            attributes.insert(k.clone(), value);
        }
        // each sequence raised past the legacy system's last number, in the
        // scope written as its attribute's value is, a reference by its alias
        // (`flow-format.md` §11.3, ADR-0173 decision 6)
        let mut sequences = Vec::new();
        for rs in list(im, "sequences") {
            let sequence = str_or(rs, "sequence", "");
            let scope = match rs.get("scope") {
                None => String::new(),
                Some(v) => match self.wire_value(v, self.scope_spec(&sequence).as_ref())? {
                    Json::String(s) => s,
                    other => other.to_string(),
                },
            };
            sequences.push(Raise {
                sequence,
                scope,
                last: rs.get("last").and_then(Json::as_i64).unwrap_or_default(),
            });
        }
        let batch = ImportBatch {
            objects: vec![ImportedObject {
                type_: tn.clone(),
                legacy_key: key.clone(),
                state: str_or(im, "state", ""),
                attributes,
                ..ImportedObject::default()
            }],
            sequences,
            legacy_kinds: BTreeMap::new(),
        };
        let report = import_batch(&mut self.store, OPERATOR, &batch, &[], false)??;
        if let Some(r) = report.refusal {
            return failed(format!("the import of {key} is refused: {}", r.reason));
        }
        let root = self.root(&tn)?;
        let world = self.store.snapshot()?;
        let Some(id) = world.external_id("legacy", &format!("{root}:{key}"))? else {
            return failed(format!("the import of {key} wrote nothing lookup finds"));
        };
        let t = world.get(&id)?.map(|o| o.type_.clone()).unwrap_or(tn);
        drop(world);
        self.aliases.insert(key, id.clone());
        self.types.insert(id, t);
        Ok(())
    }

    /// The attribute a sequence is scoped by, where an identifier minted from
    /// it is scoped (`flow-format.md` §4.12).
    fn scope_spec(&self, sequence: &str) -> Option<Json> {
        self.store.lib.types.values().find_map(|t| {
            let attributes = obj(&t.source, "attributes");
            attributes.values().find_map(|spec| {
                let ident = spec.get("identifier")?;
                let scope = str_or(ident, "scope", "");
                (str_or(ident, "sequence", "") == sequence && !scope.is_empty())
                    .then(|| attributes.get(&scope).cloned())
                    .flatten()
            })
        })
    }

    /// A `publish` step: a change drafted with the files it names, each
    /// keyed by the name it declares and its source reference the examples
    /// file's, submitted and approved as its actor; a refusal at any of the
    /// three fails the example, and the steps after it run under the
    /// version it installs (`flow-format.md` §11.3, ADR-0166 decision 3).
    /// `version: change` names the version under publish, its modules alone,
    /// since its examples are the ones running (ADR-0232 decision 3).
    fn published(&mut self, pb: &Json) -> Played<()> {
        self.advance(pb.get("after"))?;
        let source: serde_json::Map<String, Json> = if pb.get("version").is_some() {
            self.change
                .iter()
                .filter(|(n, _)| !crate::source::is_examples(n))
                .map(|(n, t)| (n.clone(), Json::String(t.clone())))
                .collect()
        } else {
            files_of(self.read, pb, "the publish step's")?
                .into_iter()
                .map(|(n, t)| (n, Json::String(t)))
                .collect()
        };
        let actor = self.alias(&str_or(pb, "actor", OPERATOR))?;
        let mut req = Request {
            transition: "draft".into(),
            actor: actor.clone(),
            object_id: None,
            type_: Some(DECLARATION_CHANGE.into()),
            inputs: BTreeMap::from([
                ("source".to_string(), Json::Object(source)),
                (
                    "source_ref".to_string(),
                    Json::String(format!("example:{}", self.file)),
                ),
            ]),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let Verdict::Satisfied {
            object_id: change, ..
        } = request(&mut self.store, &req)??
        else {
            return failed("the publish's change is not drafted");
        };
        req.transition = "submit".into();
        req.type_ = None;
        req.object_id = Some(change.clone());
        req.inputs = BTreeMap::new();
        let v = request(&mut self.store, &req)??;
        if !matches!(v, Verdict::Satisfied { .. }) {
            return failed(format!(
                "the publish is refused at submission as {}",
                v.kind()
            ));
        }
        let world = self.store.snapshot()?;
        let version = world.whole(&change)?.map_or(0, |c| c.version);
        drop(world);
        let (v, _report) = self.store.publish(&actor, &change, version)??;
        if !matches!(v, Verdict::Satisfied { .. }) {
            return failed(format!(
                "the publish is refused at approval as {}",
                v.kind()
            ));
        }
        Ok(())
    }

    fn play(&mut self, st: &Json) -> Played<Option<Verdict>> {
        if let Some(im) = st.get("import") {
            self.imported(im)?;
            return Ok(None);
        }
        if let Some(pb) = st.get("publish") {
            self.published(pb)?;
            return Ok(None);
        }
        let Some(verb) = VERBS.iter().copied().find(|v| st.get(*v).is_some()) else {
            return failed("a step is a request, a decision on a proposal or an import");
        };
        let r = &st[verb];
        self.advance(r.get("after"))?;
        let actor = self.alias(&str_or(r, "actor", OPERATOR))?;
        let mut req = Request {
            transition: verb.to_string(),
            actor,
            object_id: None,
            type_: None,
            inputs: BTreeMap::new(),
            occurred_at: None,
            propose: verb == "propose",
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        if matches!(verb, "approve" | "reject" | "withdraw") {
            req.object_id = Some(self.alias(&str_or(r, "proposal", ""))?);
            return Ok(Some(request(&mut self.store, &req)??));
        }
        req.transition = str_or(r, "transition", "");
        let tn = if let Some(t) = r.get("type") {
            req.type_ = Some(py_str(t));
            py_str(t)
        } else {
            let id = self.alias(&str_or(r, "object", ""))?;
            req.object_id = Some(id.clone());
            self.type_of(&id)?
        };
        let d = self.decl(&tn)?;
        let x = obj(&d, "transitions")
            .get(&req.transition)
            .cloned()
            .unwrap_or(Json::Null);
        let mut specs = obj(&d, "attributes").clone();
        specs.extend(obj(&x, "inputs").clone());
        for (k, v) in obj(r, "inputs") {
            req.inputs
                .insert(k.clone(), self.wire_value(v, specs.get(k))?);
        }
        if let Some(at) = r.get("occurred_at").filter(|a| super::doc::truthy(Some(a))) {
            let text = self.instant(at)?;
            req.occurred_at = parse_timestamp(&text);
        }
        let v = request(&mut self.store, &req)??;
        if let Verdict::Satisfied { object_id, .. } = &v {
            if verb == "propose" {
                self.aliases
                    .insert(str_or(r, "proposal", ""), object_id.clone());
            } else if let Some(alias) = r.get("as") {
                self.aliases.insert(py_str(alias), object_id.clone());
                self.types.insert(object_id.clone(), tn.clone());
            }
            if let Some(Json::Object(named)) = r.get("creates") {
                self.name_created_by_type(named, &v)?;
            }
            let names: Vec<String> = list(r, "creates").iter().map(py_str).collect();
            if !names.is_empty() {
                self.name_created(&names, &v)?;
            }
        }
        Ok(Some(v))
    }

    /// The events a satisfied request appended, read by position (ADR-0151).
    fn appended(&self, v: &Verdict) -> Played<Vec<Option<Event>>> {
        match v {
            Verdict::Satisfied { events, .. } => Ok(self.store.events(events)?),
            _ => Ok(Vec::new()),
        }
    }

    /// Alias the objects the request created, other than its own, in the
    /// order it created them: its creation events after the first
    /// (`flow-format.md` §11.3).
    fn name_created(&mut self, names: &[String], v: &Verdict) -> Played<()> {
        let made = self.created(v)?;
        if names.len() > made.len() {
            return failed(format!(
                "a step names {} objects its request creates, and it creates {}",
                names.len(),
                made.len()
            ));
        }
        let mut kinds = std::collections::BTreeSet::new();
        for m in &made[..names.len()] {
            kinds.insert(self.type_of(m)?);
        }
        if kinds.len() > 1 {
            return failed(
                "a step names objects its request creates, and they are of more than one type",
            );
        }
        for (alias, oid) in names.iter().zip(made) {
            self.aliases.insert(alias.clone(), oid);
        }
        Ok(())
    }

    /// The objects a request created, other than its own, in the order it
    /// created them: its creation events after the first.
    fn created(&self, v: &Verdict) -> Played<Vec<String>> {
        Ok(self
            .appended(v)?
            .into_iter()
            .skip(1)
            .flatten()
            .filter(|e| e.from_state.is_none())
            .map(|e| e.object_id)
            .collect())
    }

    /// Alias the objects of each type the request created, in the order it
    /// created them (`flow-format.md` §11.3, ADR-0173 decision 6).
    fn name_created_by_type(
        &mut self,
        named: &serde_json::Map<String, Json>,
        v: &Verdict,
    ) -> Played<()> {
        let made = self.created(v)?;
        for (ct, aliases) in named {
            let mut of = Vec::new();
            for m in &made {
                if self.type_of(m)? == *ct {
                    of.push(m.clone());
                }
            }
            let names: Vec<String> = aliases
                .as_array()
                .into_iter()
                .flatten()
                .map(py_str)
                .collect();
            if names.len() > of.len() {
                return failed(format!(
                    "a step names {} objects of {ct} its request creates, and it creates {}",
                    names.len(),
                    of.len()
                ));
            }
            for (alias, oid) in names.into_iter().zip(of) {
                self.aliases.insert(alias, oid);
            }
        }
        Ok(())
    }

    /// The transitions a request caused, in the order each began: its events
    /// after the first, a redaction left out (`flow-format.md` §11.4).
    fn caused(&mut self, v: &Verdict) -> Played<Vec<String>> {
        // a proposal's own events, an approval's and an invalidation's, are
        // not transitions the request took (flow-format.md §11.4)
        let mut taken = Vec::new();
        for e in self.appended(v)?.into_iter().flatten() {
            let t = self.type_of(&e.object_id)?;
            if t != "Proposal" {
                taken.push((t, e.transition));
            }
        }
        Ok(taken
            .into_iter()
            .skip(1)
            .filter(|(_, x)| x != "redact")
            .map(|(t, x)| format!("{t}.{x}"))
            .collect())
    }

    // ── an expectation ───────────────────────────────────────────────────
    fn requested_type(&mut self, tested: &Json) -> Played<Option<String>> {
        let Some(verb) = VERBS.iter().copied().find(|v| tested.get(*v).is_some()) else {
            return Ok(None);
        };
        let r = &tested[verb];
        if verb == "approve" {
            let proposal = self.object(&self.alias(&str_or(r, "proposal", ""))?)?;
            return match proposal["attributes"].get("target").and_then(Json::as_str) {
                Some(target) => Ok(Some(self.type_of(target)?)),
                None => Ok(None),
            };
        }
        if let Some(t) = r.get("type") {
            return Ok(Some(py_str(t)));
        }
        let id = self.alias(&str_or(r, "object", ""))?;
        Ok(Some(self.type_of(&id)?))
    }

    fn compare(&mut self, want: &Json, v: &Verdict, tested: &Json) -> Played<Option<String>> {
        let wanted = str_or(want, "verdict", "");
        let text = |r: Option<crate::model::Remedy>| {
            r.map_or("None".to_string(), |r| r.text().to_string())
        };
        let Verdict::Satisfied {
            object_id,
            events,
            flags,
            ..
        } = v
        else {
            let got = v.kind();
            if wanted == "applied" {
                return Ok(Some(format!(
                    "expected it to apply, and it is refused as {got}"
                )));
            }
            if got != wanted {
                return Ok(Some(format!("expected {wanted}, and it is {got}")));
            }
            let (clause, remedy) = match v {
                Verdict::Unsatisfied { clause, remedy } => (Some(clause.clone()), text(*remedy)),
                Verdict::InvariantViolated { failures, remedy } => {
                    let Some(first) = failures.first() else {
                        return Ok(Some(
                            "an invariant fails, and the verdict names none".to_string(),
                        ));
                    };
                    let owner = first.type_.clone();
                    let clause = if Some(&owner) == self.requested_type(tested)?.as_ref() {
                        first.invariant.clone()
                    } else {
                        format!("{owner}.{}", first.invariant)
                    };
                    (Some(clause), text(*remedy))
                }
                Verdict::CallRefused { clause, .. } => (clause.clone(), text(v.remedy())),
                _ => (None, text(v.remedy())),
            };
            for (k, have) in [
                ("clause", clause.unwrap_or_else(|| "None".to_string())),
                ("remedy", remedy),
            ] {
                if let Some(w) = want.get(k).map(py_str)
                    && have != w
                {
                    return Ok(Some(format!("expected the {k} {w}, and it is {have}")));
                }
            }
            return Ok(None);
        };
        if wanted != "applied" {
            return Ok(Some(format!("expected {wanted}, and the request applies")));
        }
        let o = self.object(object_id)?;
        if let Some(state) = want.get("state").map(py_str)
            && o["state"].as_str() != Some(state.as_str())
        {
            return Ok(Some(format!(
                "expected the state {state}, and it is {}",
                py_str(&o["state"])
            )));
        }
        for (k, expected) in obj(want, "values") {
            if let Some(problem) = self.value_differs(&o, k, expected)? {
                return Ok(Some(problem));
            }
        }
        if let Some(at) = want.get("occurred_at") {
            let first = events.first().copied();
            let mine = self
                .store
                .history(object_id)?
                .into_iter()
                .find(|e| Some(e.position) == first);
            let expected = self.instant(at)?;
            if mine.and_then(|e| e.occurred_at).map(timestamp_text) != Some(expected) {
                return Ok(Some("the occurred time differs".to_string()));
            }
        }
        if let Some(cascaded) = want.get("cascaded") {
            let expected: Vec<String> = cascaded
                .as_array()
                .map(|a| a.iter().map(py_str).collect())
                .unwrap_or_default();
            let caused = self.caused(v)?;
            if expected != caused {
                return Ok(Some(format!(
                    "expected the request to cause {expected:?}, and it causes {caused:?}"
                )));
            }
        }
        if let Some(warned) = want.get("warned") {
            let expected: Vec<String> = warned
                .as_array()
                .map(|a| a.iter().map(py_str).collect())
                .unwrap_or_default();
            let got: Vec<String> = flags.iter().map(|f| f.clause.clone()).collect();
            if expected != got {
                return Ok(Some(format!(
                    "expected warnings {expected:?}, and they are {got:?}"
                )));
            }
        }
        Ok(None)
    }

    fn value_differs(&self, o: &Json, k: &str, expected: &Json) -> Played<Option<String>> {
        let tn = py_str(&o["type"]);
        let d = self.decl(&tn)?;
        let mut spec = obj(&d, "attributes").get(k).cloned();
        let got = if let Some(g) = o["attributes"].get(k) {
            g.clone()
        } else if let Some((_, kind)) = BUILT_IN.iter().find(|(n, _)| *n == k) {
            spec = Some(json!({ "type": kind }));
            o.get(k).cloned().unwrap_or(Json::Null)
        } else {
            return Ok(Some(format!("{tn} has no member {k} the wire reports")));
        };
        let same = match &spec {
            None => derived_equal(expected, &got), // a derived attribute
            Some(spec) => self.same(expected, &got, spec)?,
        };
        Ok((!same).then(|| {
            format!(
                "expected {k} to hold {}, and it holds {}",
                py_str(expected),
                py_str(&got)
            )
        }))
    }

    /// What differs between a metric an example expects and what a reader
    /// reads after the request: its value over every row, keeping no
    /// dimension, or its rows by every dimension it declares, all of them in
    /// any order (`flow-format.md` §11.4, ADR-0173 decision 6).
    fn metric_differs(&self, name: &str, want: &Json) -> Played<Option<String>> {
        let by_rows = want.is_array();
        let keep: Vec<String> = Vec::new();
        let world = self.store.snapshot()?;
        let page = crate::metric::page(
            &world,
            Some(&self.store.answers),
            name,
            &BTreeMap::new(),
            if by_rows { None } else { Some(keep.as_slice()) },
            None,
            None,
        )?;
        let page = crate::metric::page_json(&page);
        drop(world);
        if let Some(why) = page.get("refused").filter(|r| !r.is_null()) {
            return Ok(Some(format!(
                "expected the metric {name} to read {}, and the read is refused as {}",
                py_str(want),
                py_str(why)
            )));
        }
        let rows = list(&page, "rows");
        if !by_rows {
            let got = rows.first().map_or(Json::Null, |r| r["value"].clone());
            return Ok((!self.metric_value_is(want, &got)).then(|| {
                format!(
                    "expected the metric {name} to read {}, and it reads {}",
                    py_str(want),
                    py_str(&got)
                )
            }));
        }
        let mut left: Vec<&Json> = rows.iter().collect();
        for w in want.as_array().into_iter().flatten() {
            let dims: Vec<(&String, &Json)> = w
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(d, _)| d.as_str() != "value")
                .collect();
            let hit = left.iter().position(|r| {
                let have = obj(r, "dimensions");
                have.len() == dims.len()
                    && dims
                        .iter()
                        .all(|(d, v)| have.get(*d).is_some_and(|g| self.metric_value_is(v, g)))
                    && self.metric_value_is(w.get("value").unwrap_or(&Json::Null), &r["value"])
            });
            let Some(i) = hit else {
                return Ok(Some(format!(
                    "expected the metric {name} to read a row {}, and it reads {}",
                    py_str(w),
                    py_str(&Json::Array(rows.to_vec()))
                )));
            };
            left.remove(i);
        }
        Ok((!left.is_empty()).then(|| {
            format!(
                "expected the metric {name} to read {} rows, and it reads {}",
                want.as_array().map_or(0, Vec::len),
                rows.len()
            )
        }))
    }

    /// A metric's value or a dimension's, which no declaration types: typed
    /// by the wire's notation of it, an object by its alias and a state or
    /// an enumeration member by its name, qualified or not.
    fn metric_value_is(&self, expected: &Json, got: &Json) -> bool {
        if expected.is_null() || got.is_null() {
            return expected.is_null() && got.is_null();
        }
        if let Some(e) = expected.as_str() {
            // an object by its alias, or a text that reads as one, such as
            // an identity (D568)
            if let Some(id) = self.aliases.get(e)
                && got.as_str() == Some(id.as_str())
            {
                return true;
            }
            if let Some(g) = got.as_str() {
                if QUALIFIED.is_match(e) && e.split_once('.').map(|(_, m)| m) == Some(g) {
                    return true;
                }
                if let (Some(a), Some(b)) = (parse_duration(e), parse_duration(g)) {
                    return a == b;
                }
            }
        }
        derived_equal(expected, got)
    }

    fn same(&self, expected: &Json, got: &Json, spec: &Json) -> Played<bool> {
        if expected.is_null() || got.is_null() {
            return Ok(expected.is_null() && got.is_null());
        }
        let typ = spec.get("type").map(py_str).unwrap_or_default();
        if spec.get("reference").is_some() || typ.ends_with("[]") {
            return Ok(self.wire_value(expected, Some(spec))? == *got);
        }
        // a value of several fields is its fields, each the same as its own
        // type holds it, a field left out of the expectation absent (ADR-0254)
        if let Some(vt) = self.store.lib.values.get(&typ) {
            let (Json::Object(want), Json::Object(have)) = (expected, got) else {
                return Ok(false);
            };
            if want.keys().any(|k| vt.field(k).is_none()) {
                return Ok(false);
            }
            let fields = vt.source.get("attributes").cloned().unwrap_or(Json::Null);
            for (f, _) in &vt.fields {
                let e = want.get(f).unwrap_or(&Json::Null);
                let g = have.get(f).unwrap_or(&Json::Null);
                if !self.same(e, g, fields.get(f).unwrap_or(&Json::Null))? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if typ == "timestamp" {
            let at = parse_timestamp(&self.instant(expected)?);
            return Ok(at.is_some() && at == got.as_str().and_then(parse_timestamp));
        }
        if typ == "duration" {
            let d = parse_duration(&py_str(expected));
            return Ok(d.is_some() && d == got.as_str().and_then(parse_duration));
        }
        if typ.starts_with("decimal") || typ.starts_with("money") {
            let currency = typ.strip_prefix("money(").and_then(|t| t.strip_suffix(')'));
            return Ok(amounts_equal(expected, got, currency));
        }
        if typ == "date" {
            return Ok(Some(py_str(expected).as_str()) == got.as_str());
        }
        Ok(self.wire_value(expected, Some(spec))? == *got)
    }
}

/// The file an example names: its content the name's UTF-8 bytes, of
/// media type `application/octet-stream` (`flow-format.md` §11.3).
pub fn named_file(name: &str) -> Json {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(name.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    json!({"hash": format!("sha256:{hex}"), "size": name.len(), "media_type": "application/octet-stream"})
}

/// An amount or a decimal written in an example, the same number as the
/// value's at any scale, and of the attribute's currency where one is written
/// (D548).
fn amounts_equal(expected: &Json, got: &Json, currency: Option<&str>) -> bool {
    let text = py_str(expected);
    let written: Vec<&str> = text.split_whitespace().collect();
    let code_ok = match written.as_slice() {
        [_] => true,
        [code, _] => Some(*code) == currency,
        _ => false,
    };
    let amount = |v: &str| v.split_whitespace().last().and_then(Rat::parse);
    let a = amount(&text);
    code_ok && a.is_some() && a == amount(&py_str(got))
}

static QUALIFIED: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z][A-Za-z0-9]*\.[A-Z][A-Z0-9_]*$"));
static MONEY_TEXT: LazyLock<Regex> = LazyLock::new(|| re(r"^([A-Z]{3}) -?[0-9]+(\.[0-9]+)?$"));
static DECIMAL_TEXT: LazyLock<Regex> = LazyLock::new(|| re(r"^-?[0-9]+(\.[0-9]+)?$"));

/// A derived attribute's value, typed by the wire's notation of it: an amount
/// by its currency and number, a decimal by value at any scale, as a stored
/// one is (D548).
fn derived_equal(expected: &Json, got: &Json) -> bool {
    if let Some(g) = got.as_str()
        && !expected.is_boolean()
    {
        if let Some(m) = MONEY_TEXT.captures(g) {
            return amounts_equal(expected, got, m.get(1).map(|c| c.as_str()));
        }
        if DECIMAL_TEXT.is_match(g) {
            return amounts_equal(expected, got, None);
        }
    }
    loose_equal(expected, got)
}

/// A derived attribute's value, which no declaration types: compared as the
/// reference runner compares it, a number exactly.
fn loose_equal(expected: &Json, got: &Json) -> bool {
    if expected.is_boolean() || got.is_boolean() {
        return expected == got;
    }
    if expected.is_number() && (got.is_i64() || got.is_u64() || got.is_string()) {
        let (a, b) = (Rat::parse(&py_str(expected)), Rat::parse(&py_str(got)));
        return a.is_some() && a == b;
    }
    expected == got
}

/// The files a `publish` step or a `before` names under `source`, read
/// through `read` and each keyed by the name it declares; one no reader gives
/// leaves the example not run (ADR-0166 decision 3, ADR-0232 decision 2).
fn files_of(read: Reader<'_>, node: &Json, whose: &str) -> Played<Vec<(String, String)>> {
    let mut out = Vec::new();
    for f in list(node, "source").iter().map(py_str) {
        let Some(text) = read(&f) else {
            return Err(Stop::NotRun(format!(
                "{whose} file {f}, which no directory beside the examples file gives"
            )));
        };
        let name = crate::source::name_of(&text).unwrap_or_else(|| f.clone());
        out.push((name, text));
    }
    Ok(out)
}

/// The setups an example or a setup is given, the farthest first.
fn chain<'a>(
    setups: &'a serde_json::Map<String, Json>,
    name: &str,
    seen: &mut Vec<String>,
) -> Vec<&'a Json> {
    let Some(s) = setups.get(name) else {
        return Vec::new();
    };
    if seen.iter().any(|n| n == name) {
        return Vec::new();
    }
    seen.push(name.to_string());
    let mut out = match s.get("given") {
        Some(g) => chain(setups, &py_str(g), seen),
        None => Vec::new(),
    };
    out.push(s);
    out
}

fn run_one(
    lib: &Library,
    now: i64,
    setups: &serde_json::Map<String, Json>,
    ex: &Json,
    file: &str,
    read: Reader<'_>,
) -> Played<Option<String>> {
    // an example starting at the version before holds it as any other holds
    // the version under publish, its setups and steps run under it until it
    // publishes the change (ADR-0232 decision 2)
    let start = match ex.get("before") {
        Some(before) => {
            let files = files_of(read, before, "the version before's")?;
            match Library::load(&files) {
                Ok(lib) => lib,
                Err(e) => {
                    return failed(format!(
                        "the version before does not load: {}:{}: {}",
                        e.file, e.line, e.message
                    ));
                }
            }
        }
        None => lib.clone(),
    };
    let store = Store::sandbox(start, now)?;
    let mut p = Player {
        store,
        aliases: BTreeMap::from([(OPERATOR.to_string(), OPERATOR.to_string())]),
        types: BTreeMap::new(),
        file,
        read,
        change: &lib.source,
    };
    let mut parts = match ex.get("given") {
        Some(g) => chain(setups, &py_str(g), &mut Vec::new()),
        None => Vec::new(),
    };
    parts.push(ex);
    let mut answers = BTreeMap::new();
    for part in parts {
        // the store asks its evaluators through these answers (PRD F13)
        for (k, a) in obj(part, "evaluators") {
            if let Some(a) = a.as_str() {
                answers.insert(k.clone(), a.to_string());
            }
        }
        p.store.answers = answers.clone();
        for (i, st) in list(part, "steps").iter().enumerate() {
            if let Some(v) = p.play(st)?
                && !matches!(v, Verdict::Satisfied { .. })
            {
                return failed(format!("step {} is refused as {}", i + 1, v.kind()));
            }
        }
    }
    let tested = match ex.get("approve") {
        Some(a) => json!({ "approve": a }),
        None => json!({ "request": ex.get("request").cloned().unwrap_or(Json::Null) }),
    };
    let Some(v) = p.play(&tested)? else {
        return failed("the example requests nothing");
    };
    let want = ex.get("expect").cloned().unwrap_or(Json::Null);
    let mut problem = p.compare(&want, &v, &tested)?;
    for (name, expected) in obj(&want, "metrics") {
        if problem.is_none() {
            problem = p.metric_differs(name, expected)?;
        }
    }
    if problem.is_none()
        && let Some(expected) = want.get("proposal").map(py_str)
    {
        let id = p.alias(&str_or(&ex["approve"], "proposal", ""))?;
        let state = py_str(&p.object(&id)?["state"]);
        // the format writes the state in lower case (§11.4, D521)
        if state.to_lowercase() != expected {
            problem = Some(format!(
                "expected the proposal {expected}, and it is {state}"
            ));
        }
    }
    Ok(problem)
}

/// Each example of an examples file, in the order written, with its outcome,
/// run against the library the modules checked load into; `file` is the
/// examples file's name, and `read` reads a file beside it.
pub fn run_examples(
    lib: &Library,
    doc: &Json,
    file: &str,
    read: Reader<'_>,
) -> Vec<(String, Outcome)> {
    let now = parse_timestamp(CLOCK_START).unwrap_or(0);
    let setups = obj(doc, "setups").clone();
    obj(doc, "examples")
        .iter()
        .map(|(name, ex)| {
            let outcome = match run_one(lib, now, &setups, ex, file, read) {
                Ok(None) => Outcome::Passed,
                Ok(Some(problem)) | Err(Stop::Failed(problem)) => Outcome::Failed(problem),
                Err(Stop::NotRun(what)) => Outcome::NotRun(what),
            };
            (name.clone(), outcome)
        })
        .collect()
}
