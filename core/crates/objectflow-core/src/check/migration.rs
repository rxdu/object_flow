//! A module's migration, checked against this version and the one before
//! it (`check-flows.py`'s `migration_errors`, `final_admission_notes` and
//! `migration_pair_errors`; `declaration-syntax.md` §6.6).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::doc::{
    Found, Obj, Path, as_obj, ext, finding, flag, has, keys, list, obj, optional, py_str, re,
    reads, segs, str_or,
};
use super::names::invariant_names;
use super::notices::{kinds_named, taken_kinds};
use super::raw::imported;
use super::steps::sources;
use super::view::{View, bases, types};

/// A backfill reads the object's own members, those every object has among
/// them, and literals (`flow-format.md` §4.16, D716).
pub(crate) const BACKFILL_READS: &[&str] = &[
    "state",
    "this",
    "id",
    "open",
    "created_at",
    "created_by_kind",
    "recorded_from",
    "declaration_version",
];

/// Whether an attribute's change of type is a reference following a moved
/// type, which keeps its values (`check-flows.py`'s `follows_move`,
/// ADR-0229 decision 5). `moved` is every type a module of the version
/// moves, since a reference follows another module's move as the publish
/// carries it (`flow-format.md` §4.16, issue #60).
fn follows_move(moved: &BTreeSet<String>, was: &Value, now: &Value) -> bool {
    let (before, after) = (str_or(was, "reference", ""), str_or(now, "reference", ""));
    !before.is_empty()
        && !after.is_empty()
        && before.ends_with("[]") == after.ends_with("[]")
        && moved.contains(before.trim_end_matches(['[', ']']))
}

/// Every type the modules of a version move, read from each before any is
/// checked, so a reference follows a move whichever module is checked first
/// (issue #60). A source that does not parse moves nothing here; the check
/// of it says why.
pub fn moved_types(files: &[(String, String)]) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|(_, text)| crate::yaml::load(text).ok())
        .map(|node| super::schema::typed(&node))
        .filter(|doc| doc.get("module").is_some() && doc.get("examples_for").is_none())
        .flat_map(|doc| {
            obj(doc.get("migration").unwrap_or(&Value::Null), "moved_types")
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether an attribute's change of type is an enumeration a module of the
/// version renames, which keeps its values, each member by its name
/// (`check-flows.py`'s `follows_rename`, ADR-0247 decision 1). `renamed`
/// maps each old name to its new one.
fn follows_rename(renamed: &BTreeMap<String, String>, was: &Value, now: &Value) -> bool {
    let (before, after) = (str_or(was, "type", ""), str_or(now, "type", ""));
    !before.is_empty()
        && !after.is_empty()
        && before != after
        && before.ends_with("[]") == after.ends_with("[]")
        && renamed
            .get(before.trim_end_matches(['[', ']']))
            .is_some_and(|n| n == after.trim_end_matches(['[', ']']))
}

/// The modules of a version that parse, each with its file.
fn modules_of(files: &[(String, String)]) -> Vec<(String, Value)> {
    files
        .iter()
        .filter_map(|(f, text)| crate::yaml::load(text).ok().map(|n| (f.clone(), n)))
        .map(|(f, node)| (f, super::schema::typed(&node)))
        .filter(|(_, doc)| doc.get("module").is_some() && doc.get("examples_for").is_none())
        .collect()
}

/// Each enumeration a module of the version renames, as (file, old, new),
/// read from each before any is checked, so an attribute in any module
/// follows the rename (`check-flows.py`'s `renamed_enumerations`, ADR-0247
/// decision 1). A source that does not parse renames nothing here; the check
/// of it says why.
pub fn renamed_enumerations(files: &[(String, String)]) -> Vec<(String, String, String)> {
    modules_of(files)
        .into_iter()
        .flat_map(|(f, doc)| {
            obj(
                doc.get("migration").unwrap_or(&Value::Null),
                "renamed_enumerations",
            )
            .iter()
            .map(|(old, new)| (f.clone(), old.clone(), py_str(new)))
            .collect::<Vec<_>>()
        })
        .collect()
}

/// Each attribute a module of the version renames, as (type, old, new), so
/// an each deriving a field in any module meets the rename (ADR-0290
/// decision 7), as `check-flows.py`'s `renamed_attributes`.
pub fn renamed_attributes(files: &[(String, String)]) -> Vec<(String, String, String)> {
    modules_of(files)
        .into_iter()
        .flat_map(|(_, doc)| {
            obj(
                doc.get("migration").unwrap_or(&Value::Null),
                "renamed_attributes",
            )
            .iter()
            .flat_map(|(tn, maps)| {
                as_obj(maps)
                    .iter()
                    .map(|(old, new)| (tn.clone(), old.clone(), py_str(new)))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
        })
        .collect()
}

/// Every type a module of a version declares, so a type gone from one module
/// that another declares is not gone from the version (ADR-0229 decision 7).
pub fn version_types(files: &[(String, String)]) -> BTreeSet<String> {
    modules_of(files)
        .into_iter()
        .flat_map(|(_, doc)| keys(&doc, "types"))
        .collect()
}

/// Each module of a version and the enumerations it declares, as (file,
/// module, names).
pub fn version_enumerations(files: &[(String, String)]) -> Vec<(String, String, BTreeSet<String>)> {
    modules_of(files)
        .into_iter()
        .map(|(f, doc)| {
            let module = doc.get("module").map(py_str).unwrap_or_default();
            (f, module, keys(&doc, "enumerations").into_iter().collect())
        })
        .collect()
}

/// An enumeration rename against the other modules of the version: the old
/// enumeration declared by none, and no other module renaming it or renaming
/// another to the same name, since a rename does not merge two enumerations
/// (`check-flows.py`'s `renamed_enumeration_errors`, ADR-0247 decision 1).
pub fn renamed_enumeration_errors(
    file: &str,
    renames: &[(String, String, String)],
    declared: &[(String, String, BTreeSet<String>)],
) -> Found {
    let mut out = Found::new();
    for (g, old, new) in renames {
        if g != file {
            continue;
        }
        let here = segs!["migration", "renamed_enumerations", old];
        for (h, module, names) in declared {
            if h != file && names.contains(old) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the migration renames the enumeration {old}, which the module {module} still declares"),
                ));
            }
        }
        for (h, o, n) in renames {
            if h == file {
                continue;
            }
            if o == old {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the migration renames the enumeration {old}, which another module's migration renames too"),
                ));
            } else if n == new {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the migration renames {old} to {new}, as another module's migration renames {o}; a rename does not merge two enumerations"),
                ));
            }
        }
    }
    out
}

/// Every enumeration a module of the version before declares, with its
/// members.
pub fn previous_enumerations(
    previous: &BTreeMap<String, String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for text in previous.values() {
        let Ok(doc) = crate::yaml::load(text) else {
            continue;
        };
        let doc = super::schema::typed(&doc);
        if doc.get("module").is_none() || doc.get("examples_for").is_some() {
            continue;
        }
        out.extend(enums_of(&doc));
    }
    out
}

/// Each type and enumeration of the version before, with the file of the
/// module that declared it. A module that now declares one another module
/// declared moved it under its own name, and is checked against it there
/// (ADR-0229 decision 7).
pub fn previous_homes(previous: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (file, text) in previous {
        let Ok(doc) = crate::yaml::load(text) else {
            continue;
        };
        let doc = super::schema::typed(&doc);
        if doc.get("module").is_none() || doc.get("examples_for").is_some() {
            continue;
        }
        for name in keys(&doc, "types")
            .into_iter()
            .chain(keys(&doc, "enumerations"))
        {
            out.insert(name, file.clone());
        }
    }
    out
}

/// The attribute an actor's type names its actors by, its name, its
/// `actor_kind` and whether it is `unique`; none for another type.
fn actor_identity(t: &Value) -> Option<(String, String, bool)> {
    obj(t, "attributes").iter().find_map(|(a, sp)| {
        super::doc::text(sp, "actor_kind").map(|k| (a.clone(), k.to_string(), flag(sp, "unique")))
    })
}

/// Why a move of an actor's type, from `tn` to `to`, is not a rename: an
/// actor's type moves whole into a type new in the version that no other
/// type moves into, its identity attribute kept by name, kind and
/// uniqueness and carried, so each actor resolves as before and no event
/// changes (ADR-0253). `entries` are `tn`'s, `e` the one to `to`, `t` the
/// target, and `merges` whether the version before declared it or another
/// type of the version moves into it too.
fn actor_move_errors(
    tn: &str,
    ot: &Value,
    entries: &[Value],
    e: &Value,
    to: &str,
    t: &Value,
    merges: bool,
) -> Vec<String> {
    let (was, now) = (actor_identity(ot), actor_identity(t));
    let mut out = Vec::new();
    let (Some((wa, wk, _)), Some((na, nk, unique))) = (&was, &now) else {
        if was.is_some() {
            out.push(format!("the migration moves {tn}, an actor's type, to {to}, which is not one, so its actors would resolve to no object (ADR-0253)"));
        } else if now.is_some() {
            out.push(format!("the migration moves {tn} to {to}, an actor's type, which takes the objects of an actor's type alone (ADR-0253)"));
        }
        return out;
    };
    if entries.len() > 1 || super::doc::has(e, "where") {
        out.push(format!("the migration splits {tn}, an actor's type; an actor's type moves whole, by one entry without a where (ADR-0253)"));
    }
    if merges {
        out.push(format!("the migration merges {tn} into {to}; an actor's type moves into a type new in this version that no other type moves into (ADR-0253)"));
    }
    if wa != na {
        out.push(format!("the migration moves {tn} to {to}, whose actors' identity is {to}.{na} where it was {tn}.{wa}; a move keeps the identity's name (ADR-0253)"));
    }
    if wk != nk {
        out.push(format!("the migration moves {tn}'s {wk} actors to {to}, whose actors are {nk}; a move keeps the actors' kind (ADR-0253)"));
    }
    if !unique {
        out.push(format!("the migration moves {tn} to {to}, whose identity {to}.{na} is not unique; an actor's identity moves into a unique one (ADR-0253)"));
    }
    if obj(e, "attributes").contains_key(na) {
        out.push(format!("the move of {tn} to {to} gives {to}.{na}, the identity each event names its actor by; a move carries it (ADR-0253)"));
    }
    out
}

/// Why a type does not move, or take moved objects, yet, or none
/// (`check-flows.py`'s `unmovable`, ADR-0229 decision 6). An actor's type
/// moves by [`actor_move_errors`]'s rules (ADR-0253).
fn unmovable(tn: &str, t: &Value, kinds: &Obj) -> Option<&'static str> {
    let attrs = obj(t, "attributes");
    let composite = |sp: &Value| super::doc::text(sp, "aggregation") == Some("composite");
    if flag(t, "mirror") {
        return Some("a mirror, which only the import writes");
    }
    if flag(t, "abstract") {
        return Some("an abstract type");
    }
    if flag(t, "inherited_parts") || attrs.values().any(composite) {
        return Some("a whole in a composition, whose parts follow it");
    }
    if kinds.values().any(|k| {
        obj(k, "attributes").values().any(|sp| {
            composite(sp) && str_or(sp, "reference", "").trim_end_matches(['[', ']']) == tn
        })
    }) {
        return Some("a part in a composition, which follows its whole");
    }
    if obj(t, "states").values().any(|st| flag(st, "superseding")) {
        return Some(
            "a type with a superseding state, whose objects a supersession chain joins for erasure",
        );
    }
    if flag(t, "observations") {
        return Some("a type observations are recorded against, whose kinds it declares");
    }
    None
}

static QUALIFIED: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b([A-Z][A-Za-z0-9]*)\.([A-Z][A-Z0-9_]*)\b"));
static FAILS_ONLY_IN: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*state\s*!=\s*([A-Z][A-Z0-9_]*)\s+or\b"));
static GENERATED: LazyLock<Regex> = LazyLock::new(|| re(r"^([a-z0-9_]+)_invariant$"));
static ROUTED: LazyLock<Regex> =
    LazyLock::new(|| re(r"\.(from_state|to_state)\s*==\s*(\w+)\.(\w+)"));

fn mapping(m: &Value, k: &str) -> Vec<(String, Vec<(String, String)>)> {
    obj(m, k)
        .iter()
        .map(|(n, maps)| {
            (
                n.clone(),
                super::doc::as_obj(maps)
                    .iter()
                    .map(|(a, b)| (a.clone(), py_str(b)))
                    .collect(),
            )
        })
        .collect()
}

fn enums_of(doc: &Value) -> BTreeMap<String, BTreeSet<String>> {
    obj(doc, "enumerations")
        .iter()
        .map(|(n, x)| {
            (
                n.clone(),
                match x {
                    Value::Array(a) => a.iter().map(py_str).collect(),
                    _ => BTreeSet::new(),
                },
            )
        })
        .collect()
}

/// What a migration maps is checked against this version (§6.6).
pub fn migration_errors(doc: &Value, v: &Value) -> Found {
    let Some(m) = doc.get("migration").filter(|m| super::doc::truthy(Some(m))) else {
        return Found::new();
    };
    let machines = obj(doc, "machines");
    let kinds: Obj = types(v)
        .into_iter()
        .filter(|(tn, _)| !machines.contains_key(tn))
        .map(|(n, t)| (n, t.clone()))
        .collect();
    let enums = enums_of(doc);
    let imported = imported(doc);
    let mut out = Found::new();
    for (tn, maps) in mapping(m, "removed_states") {
        let at = segs!["migration", "removed_states", &tn];
        let Some(t) = kinds.get(&tn) else {
            out.push(finding(
                at,
                "names",
                format!("the migration moves objects of {tn}, which this module does not declare"),
            ));
            continue;
        };
        let states = obj(t, "states");
        for (old, new) in maps {
            let here = ext(&at, segs![&old]);
            if states.contains_key(&old) {
                out.push(finding(here.clone(), "names", format!("the migration maps {tn}.{old}, which this version still has; a mapping is for a state it removes")));
            }
            match states.get(&new) {
                None => out.push(finding(here, "names", format!("the migration moves {tn}.{old} to {new}, which is not a state of {tn}"))),
                Some(s) if flag(s, "superseding") => out.push(finding(
                    here,
                    "names",
                    format!("the migration moves {tn}.{old} to {new}, a superseding state, which would leave its objects superseded by nothing (ADR-0146)"),
                )),
                Some(_) => {}
            }
        }
    }
    for (en, maps) in mapping(m, "removed_members") {
        let at = segs!["migration", "removed_members", &en];
        let Some(members) = enums.get(&en) else {
            out.push(finding(
                at,
                "names",
                format!("the migration maps members of {en}, which this module does not declare"),
            ));
            continue;
        };
        for (old, new) in maps {
            let here = ext(&at, segs![&old]);
            if members.contains(&old) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the migration maps {en}.{old}, which this version still has"),
                ));
            }
            if !members.contains(&new) {
                out.push(finding(
                    here,
                    "names",
                    format!(
                        "the migration maps {en}.{old} to {new}, which is not a member of {en}"
                    ),
                ));
            }
        }
    }
    let mut targets: BTreeSet<String> = BTreeSet::new();
    for (old, new) in obj(m, "renamed_enumerations") {
        let (here, new) = (segs!["migration", "renamed_enumerations", old], py_str(new));
        if !enums.contains_key(&new) {
            out.push(finding(
                here.clone(),
                "names",
                format!("the migration renames the enumeration {old} to {new}, which this module does not declare"),
            ));
        }
        if enums.contains_key(old) {
            out.push(finding(
                here.clone(),
                "names",
                format!(
                    "the migration renames the enumeration {old}, which this version still declares"
                ),
            ));
        }
        if !targets.insert(new.clone()) {
            out.push(finding(
                here,
                "names",
                format!("the migration renames two enumerations to {new}; a rename does not merge two enumerations"),
            ));
        }
    }
    for (tn, maps) in mapping(m, "renamed_attributes") {
        let at = segs!["migration", "renamed_attributes", &tn];
        let Some(t) = kinds.get(&tn) else {
            out.push(finding(
                at,
                "names",
                format!(
                    "the migration renames attributes of {tn}, which this module does not declare"
                ),
            ));
            continue;
        };
        let attrs = obj(t, "attributes");
        for (old, new) in maps {
            let here = ext(&at, segs![&old]);
            if !attrs.contains_key(&new) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!(
                        "the migration renames {tn}.{old} to {new}, which {tn} does not declare"
                    ),
                ));
            }
            if attrs.contains_key(&old) {
                out.push(finding(
                    here,
                    "names",
                    format!("the migration renames {tn}.{old}, which this version still has"),
                ));
            }
        }
    }
    for (tn, maps) in mapping(m, "backfill") {
        let at = segs!["migration", "backfill", &tn];
        let Some(t) = kinds.get(&tn) else {
            out.push(finding(
                at,
                "names",
                format!("the migration backfills {tn}, which this module does not declare"),
            ));
            continue;
        };
        let mut members: BTreeSet<String> = keys(t, "attributes").into_iter().collect();
        members.extend(keys(t, "derived_attributes"));
        members.extend(BACKFILL_READS.iter().map(|s| s.to_string()));
        for (a, expr) in maps {
            let here = ext(&at, segs![&a]);
            if !obj(t, "attributes").contains_key(&a) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!(
                        "the migration backfills {tn}.{a}, which is not a stored attribute of {tn}"
                    ),
                ));
            }
            for r in reads(&expr).difference(&members) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the backfill of {tn}.{a} reads '{r}'; a backfill reads the object's own members and literals"),
                ));
            }
            for c in QUALIFIED.captures_iter(&expr) {
                let (owner, value) = (&c[1], &c[2]);
                if enums.get(owner).is_some_and(|e| !e.contains(value)) {
                    out.push(finding(here.clone(), "names", format!("the backfill of {tn}.{a} names {owner}.{value}, and {owner} has no {value}")));
                }
            }
        }
    }
    // a clear gives no value where its condition holds, clearing what
    // `clear` may: an optional, singular attribute or stored reference that
    // is no composite end, its condition reading what a backfill reads
    // (ADR-0268, the model's check 17)
    for (tn, maps) in mapping(m, "clear") {
        let at = segs!["migration", "clear", &tn];
        let Some(t) = kinds.get(&tn) else {
            out.push(finding(
                at,
                "names",
                format!("the migration clears {tn}, which this module does not declare"),
            ));
            continue;
        };
        let mut members: BTreeSet<String> = keys(t, "attributes").into_iter().collect();
        members.extend(keys(t, "derived_attributes"));
        members.extend(BACKFILL_READS.iter().map(|s| s.to_string()));
        let attrs = obj(t, "attributes");
        for (a, expr) in maps {
            let here = ext(&at, segs![&a]);
            match attrs.get(&a) {
                None => out.push(finding(
                    here.clone(),
                    "names",
                    format!(
                        "the migration clears {tn}.{a}, which is not a stored attribute of {tn}"
                    ),
                )),
                Some(spec)
                    if !flag(spec, "optional")
                        || str_or(spec, "reference", "").ends_with("[]")
                        || str_or(spec, "type", "").ends_with("[]")
                        || str_or(spec, "aggregation", "") == "composite" =>
                {
                    out.push(finding(
                        here.clone(),
                        "names",
                        format!("the migration clears {tn}.{a}, which is not an optional, singular attribute or reference that clear may clear (the model's check 17)"),
                    ));
                }
                Some(_) => {}
            }
            for r in reads(&expr).difference(&members) {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("the clear of {tn}.{a} reads '{r}'; a clear's condition reads the object's own members and literals"),
                ));
            }
            for c in QUALIFIED.captures_iter(&expr) {
                let (owner, value) = (&c[1], &c[2]);
                if enums.get(owner).is_some_and(|e| !e.contains(value)) {
                    out.push(finding(here.clone(), "names", format!("the clear of {tn}.{a} names {owner}.{value}, and {owner} has no {value}")));
                }
            }
        }
    }
    let moved = obj(m, "moved_types");
    let retired = obj(m, "retired_types");
    let mut both: Vec<&String> = moved
        .keys()
        .filter(|tn| retired.contains_key(*tn))
        .collect();
    both.sort();
    for tn in both {
        out.push(finding(
            segs!["migration", "retired_types", tn],
            "names",
            format!("the migration both moves and retires {tn}; its objects are moved or retired, not both"),
        ));
    }
    for (section, verb, names) in [
        ("moved_types", "moves", moved),
        ("retired_types", "retires", retired),
    ] {
        for tn in names.keys() {
            if kinds.contains_key(tn) {
                out.push(finding(
                    segs!["migration", section, tn],
                    "names",
                    format!("the migration {verb} {tn}, which this version still has; a type it removes is moved or retired (ADR-0229)"),
                ));
            }
        }
    }
    for (tn, entries) in moved {
        let entries = match entries {
            Value::Array(a) => a.as_slice(),
            _ => &[],
        };
        for (i, e) in entries.iter().enumerate() {
            let here = segs!["migration", "moved_types", tn, i];
            let to = str_or(e, "to", "");
            if entries.len() > 1 && !super::doc::has(e, "where") {
                out.push(finding(
                    here.clone(),
                    "names",
                    format!("an entry of {tn}'s moves without a where takes every object, so it is its type's only entry (ADR-0229)"),
                ));
            }
            let Some(t) = kinds.get(&to) else {
                out.push(finding(
                    ext(&here, segs!["to"]),
                    "names",
                    format!("the migration moves {tn} to {to}, which this module does not declare"),
                ));
                continue;
            };
            if let Some(why) = unmovable(&to, t, &kinds) {
                out.push(finding(
                    ext(&here, segs!["to"]),
                    "names",
                    format!("the migration moves {tn} to {to}, {why}; such a type takes no moved objects yet (ADR-0229)"),
                ));
            }
            for a in obj(e, "attributes").keys() {
                if !obj(t, "attributes").contains_key(a) {
                    out.push(finding(
                        ext(&here, segs!["attributes", a]),
                        "names",
                        format!("the move of {tn} to {to} gives {to}.{a}, which is not a stored attribute of {to}"),
                    ));
                }
            }
            let states = obj(t, "states");
            for (old, new) in obj(e, "states") {
                let new = py_str(new);
                match states.get(&new) {
                    None => out.push(finding(
                        ext(&here, segs!["states", old]),
                        "names",
                        format!("the move of {tn} to {to} maps {old} to {new}, which is not a state of {to}"),
                    )),
                    Some(st) if flag(st, "superseding") => out.push(finding(
                        ext(&here, segs!["states", old]),
                        "names",
                        format!("the move of {tn} to {to} maps {old} to {new}, a superseding state, which would leave its objects superseded by nothing (ADR-0146)"),
                    )),
                    Some(_) => {}
                }
            }
            for expr in e
                .get("where")
                .into_iter()
                .chain(obj(e, "attributes").values())
            {
                for c in QUALIFIED.captures_iter(&py_str(expr)) {
                    let (owner, value) = (&c[1], &c[2]);
                    if enums.get(owner).is_some_and(|en| !en.contains(value)) {
                        out.push(finding(
                            here.clone(),
                            "names",
                            format!("the move of {tn} to {to} names {owner}.{value}, and {owner} has no {value}"),
                        ));
                    }
                }
            }
        }
    }
    let observed: BTreeSet<String> = types(v)
        .into_iter()
        .flat_map(|(_, t)| {
            obj(t, "observations")
                .values()
                .map(|ob| str_or(ob, "kind", ""))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut admitted = BTreeSet::new();
    for (i, adm) in list(m, "admit").iter().enumerate() {
        let at = segs!["migration", "admit", i];
        let invariant = str_or(adm, "invariant", "");
        let (tn, inv) = invariant.split_once('.').unwrap_or((&invariant, ""));
        if admitted.contains(&invariant) {
            out.push(finding(at.clone(), "names", format!("the migration admits {invariant} twice; one change admits an invariant once (ADR-0147)")));
        }
        admitted.insert(invariant.clone());
        if observed.contains(tn) {
            out.push(finding(
                at.clone(),
                "names",
                format!("the migration admits {invariant}, an observation kind's invariant, which no migration reaches; its recorded observations are reported as a notice (ADR-0147)"),
            ));
        } else if let Some(t) = kinds.get(tn) {
            if !invariant_names(doc, tn, t).contains(inv) {
                out.push(finding(
                    at.clone(),
                    "names",
                    format!("the migration admits {invariant}, which is not an invariant of {tn}"),
                ));
            }
        } else {
            out.push(finding(
                at.clone(),
                "names",
                format!("the migration admits {invariant}, and this module declares no type {tn}"),
            ));
        }
        let reason = str_or(adm, "reason", "");
        let (en, member) = reason.split_once('.').unwrap_or((&reason, ""));
        match enums.get(en) {
            Some(members) if !members.contains(member) => out.push(finding(
                at,
                "names",
                format!("the migration admits {invariant} because {reason}, and {en} has no {member}"),
            )),
            Some(_) => {}
            None if !imported.contains(en) => out.push(finding(
                at,
                "names",
                format!("the migration's reason {reason} names {en}, which is not an enumeration of this module"),
            )),
            None => {}
        }
    }
    out
}

/// An admission of an invariant that can fail only in a final state can
/// never be discharged (ADR-0146).
pub fn final_admission_notes(doc: &Value, v: &Value) -> Found {
    let kinds = obj(v, "types");
    let mut out = Found::new();
    for (i, adm) in list(doc.get("migration").unwrap_or(&Value::Null), "admit")
        .iter()
        .enumerate()
    {
        let invariant = str_or(adm, "invariant", "");
        let (tn, inv) = invariant.split_once('.').unwrap_or((&invariant, ""));
        let t = kinds.get(tn).unwrap_or(&super::doc::NULL);
        let states = obj(t, "states");
        let expr = obj(t, "invariants")
            .get(inv)
            .map(|i| str_or(i, "expression", ""))
            .unwrap_or_default();
        let only = match FAILS_ONLY_IN.captures(&expr) {
            Some(c) => Some(c[1].to_string()),
            None => GENERATED
                .captures(inv)
                .map(|g| g[1].to_uppercase())
                .filter(|s| states.contains_key(s)),
        };
        if let Some(only) = only
            && states.get(&only).is_some_and(|s| flag(s, "final"))
        {
            out.push(finding(
                segs!["migration", "admit", i],
                "migration",
                format!("the migration admits {invariant}, which fails only in {only}, a final state no transition leaves: nothing can ever discharge the admission"),
            ));
        }
    }
    out
}

/// The transitions a filter comparing a field to a state can match.
fn route(kinds: &Obj, tn: &str, field: &str, st: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(t) = kinds.get(tn) else { return out };
    for (xn, x) in obj(t, "transitions") {
        let frm = sources(x);
        let to = x
            .get("to")
            .filter(|t| super::doc::truthy(Some(t)))
            .map(py_str);
        let into = field == "to_state" && to.as_deref() == Some(st);
        let leaving = field == "from_state"
            && to.as_deref().is_some_and(|to| to != st)
            && (frm.iter().any(|f| f == st) || frm.iter().any(|f| f == "any"));
        if into || leaving {
            out.insert(xn.clone());
        }
    }
    out
}

/// The types this module declares that its previous text lacks and another
/// module of the version before declared: each moved here under its own
/// name, the same type, so it is checked against what it was there
/// (ADR-0229 decision 7).
fn before_here(old: &Obj, new: &Obj, before: &Obj, machines: &BTreeSet<String>) -> Obj {
    new.keys()
        .filter(|tn| !old.contains_key(*tn) && !machines.contains(*tn))
        .filter_map(|tn| before.get(tn).map(|t| (tn.clone(), t.clone())))
        .collect()
}

/// The types of the version before in every module but `file`'s, as each
/// module's view gave them, its machines left out: a move of a type another
/// module declared is checked against it there (`check-flows.py`'s
/// `previous_types`, ADR-0229 decision 7).
pub fn previous_types(previous: &BTreeMap<String, String>, file: &str, library: &Obj) -> Obj {
    let mut out = Obj::new();
    for (name, text) in previous {
        if name == file {
            continue;
        }
        let Ok(doc) = crate::yaml::load(text) else {
            continue;
        };
        let doc = super::schema::typed(&doc);
        if doc.get("module").is_none() || doc.get("examples_for").is_some() {
            continue;
        }
        let machines = keys(&doc, "machines");
        let v = View::new(&doc, library);
        for (tn, t) in obj(&v.doc, "types") {
            if !machines.contains(tn) {
                out.insert(tn.clone(), t.clone());
            }
        }
    }
    out
}

/// A value's fields as a version declares them: each field's type and
/// whether it is optional, a description aside.
fn field_shapes(v: &Value) -> Vec<(String, String, bool)> {
    obj(v, "attributes")
        .iter()
        .map(|(f, s)| (f.clone(), str_or(s, "type", ""), flag(s, "optional")))
        .collect()
}

/// What does not change between versions in this release (ADR-0254
/// decision 9): a published value's fields, and an attribute's type to or
/// from a value, which no store's table change yet carries
/// (`check-flows.py`'s `value_pair_errors`).
fn value_pair_errors(prev: &Value, doc: &Value, old: &Obj, new: &Obj) -> Found {
    let (was, now) = (obj(prev, "values"), obj(doc, "values"));
    let mut out = Found::new();
    for (vn, v) in now {
        if let Some(w) = was.get(vn)
            && field_shapes(w) != field_shapes(v)
        {
            out.push(finding(
                segs!["values", vn, "attributes"],
                "names",
                format!("the value {vn} changes its fields, as the version before declared them; a published value's fields do not change in this release (ADR-0254)"),
            ));
        }
    }
    for (tn, t) in new {
        let Some(ot) = old.get(tn) else { continue };
        for (a, spec) in obj(t, "attributes") {
            let Some(ospec) = obj(ot, "attributes").get(a) else {
                continue;
            };
            let (o, n) = (str_or(ospec, "type", ""), str_or(spec, "type", ""));
            let valued = |typ: &str, values: &Obj| values.contains_key(typ.trim_end_matches("[]"));
            if o != n && (valued(&o, was) || valued(&n, now)) {
                out.push(finding(
                    segs!["types", tn, "attributes", a, "type"],
                    "names",
                    format!("{tn}.{a} changes its type from {o} to {n}; an attribute's type does not change to or from a value in this release (ADR-0254)"),
                ));
            }
        }
    }
    out
}

/// A type's history against the version before (ADR-0272 decision 5): it
/// opens only where its type becomes owned, new or a mirror cut over, so one
/// closed stays closed; its freeze is fixed while it is open; and no move
/// takes objects into a type whose history is open. A root the store
/// records closed is the publish's to refuse.
fn history_pair_errors(old: &Obj, new: &Obj, m: &Value) -> Found {
    let mut out = Found::new();
    let before = |t: &Value| {
        t.get("history")
            .and_then(|h| h.get("before"))
            .map(py_str)
            .unwrap_or_else(|| "None".into())
    };
    for (tn, t) in new {
        if !has(t, "history") {
            continue;
        }
        let Some(ot) = old.get(tn) else {
            continue;
        };
        if flag(ot, "mirror") {
            continue;
        }
        if !has(ot, "history") {
            out.push(finding(
                segs!["types", tn, "history"],
                "names",
                format!(
                    "{tn} opens its history, where the version before owned it without one: a history opens only where a type becomes owned, new or a mirror cut over, and once closed stays closed (ADR-0272)"
                ),
            ));
        } else if super::raw::history_instant(ot) != super::raw::history_instant(t) {
            out.push(finding(
                segs!["types", tn, "history", "before"],
                "names",
                format!(
                    "{tn}'s history moves its freeze from {} to {}: a freeze is fixed while its history is open (ADR-0272)",
                    before(ot),
                    before(t)
                ),
            ));
        }
    }
    for (was, entries) in obj(m, "moved_types") {
        for (i, e) in entries.as_array().into_iter().flatten().enumerate() {
            let to = e.get("to").map(py_str).unwrap_or_default();
            if new.get(&to).is_some_and(|t| has(t, "history")) {
                out.push(finding(
                    segs!["migration", "moved_types", was, i, "to"],
                    "names",
                    format!(
                        "the migration moves {was}'s objects into {to}, whose history is open: a history's objects arrive by its import alone (ADR-0272)"
                    ),
                ));
            }
        }
    }
    out
}

/// This version against the one before it (the model's checks 22 and 23),
/// as fatal findings and notices. `before` holds the version before's types
/// in its other modules, where a type this version moves is read when this
/// module's previous text lacks it, and so is a type this module declares
/// that another module declared, which moved under its own name and is the
/// same type (ADR-0229 decision 7). Where `prev` is a store's installed
/// version, `installed`, a mapping naming a state, a member or an attribute
/// it lacks is left to the publish, which notices it (ADR-0230 decision 2),
/// a move's state map's included (ADR-0252).
/// `moved` is every type a module of the version moves ([`moved_types`]),
/// one gone from this module that is not gone from the version (issue
/// #117); `enum_renames` maps each enumeration a module of the version renames to
/// its new name ([`renamed_enumerations`]), and `enums_before` holds every
/// enumeration of the version before with its members (ADR-0247 decision 1),
/// one this module now declares read there when this module's previous text
/// lacks it. `declared` is every type a module checked declares
/// ([`version_types`]): one gone from this module that another declares is
/// not gone from the version.
#[allow(clippy::too_many_arguments)]
pub fn migration_pair_errors(
    prev: &Value,
    doc: &Value,
    library: &Obj,
    before: &Obj,
    installed: bool,
    moved: &BTreeSet<String>,
    enum_renames: &BTreeMap<String, String>,
    enums_before: &BTreeMap<String, BTreeSet<String>>,
    declared: &BTreeSet<String>,
) -> (Found, Found) {
    let pv = View::new(prev, library);
    let v = View::new(doc, library);
    let machines: BTreeSet<String> = keys(doc, "machines")
        .into_iter()
        .chain(keys(prev, "machines"))
        .collect();
    let mut old = obj(&pv.doc, "types").clone();
    let new = obj(&v.doc, "types").clone();
    for (tn, t) in &before_here(&old, &new, before, &machines) {
        old.insert(tn.clone(), t.clone());
    }
    let m = doc.get("migration").cloned().unwrap_or(Value::Null);
    let (mut fatal, mut notes) = (Found::new(), Found::new());
    fatal.extend(value_pair_errors(prev, doc, &old, &new));
    fatal.extend(history_pair_errors(&old, &new, &m));
    let own: BTreeMap<String, String> = obj(&m, "renamed_enumerations")
        .iter()
        .map(|(o, n)| (o.clone(), py_str(n)))
        .collect();
    // an enumeration renamed: one the version before had, into a name it did
    // not, since a rename does not merge two enumerations (ADR-0247 decision 1)
    for (old, new) in &own {
        let here = segs!["migration", "renamed_enumerations", old];
        if !enums_before.contains_key(old) {
            if !installed {
                fatal.push(finding(
                    here,
                    "names",
                    format!("the migration renames the enumeration {old}, which the previous version did not have"),
                ));
            }
        } else if enums_before.contains_key(new) {
            fatal.push(finding(
                here,
                "names",
                format!("the migration renames the enumeration {old} to {new}, which the previous version declares already; a rename does not merge two enumerations"),
            ));
        }
    }
    // `(m.get(section) or {}).get(name, {})`, its values as text
    let as_map = |section: &str, name: &str| -> BTreeMap<String, String> {
        super::doc::as_obj(obj(&m, section).get(name).unwrap_or(&Value::Null))
            .iter()
            .map(|(a, b)| (a.clone(), py_str(b)))
            .collect()
    };
    for (tn, t) in &new {
        if machines.contains(tn) {
            continue;
        }
        let Some(ot) = old.get(tn) else { continue };
        let here = segs!["types", tn];
        let abstract_ = flag(t, "abstract");
        // a base has no states (flow-format.md §4.14), and its renames are
        // checked here, at the base
        if !abstract_ {
            let mapped = as_map("removed_states", tn);
            let old_states: BTreeSet<String> = keys(ot, "states").into_iter().collect();
            let new_states: BTreeSet<String> = keys(t, "states").into_iter().collect();
            for st in &old_states {
                if !new_states.contains(st) && !mapped.contains_key(st) {
                    fatal.push(finding(
                        here.clone(),
                        "names",
                        format!("{tn} no longer has the state {st}, and the migration maps it nowhere; its objects need a state to move to"),
                    ));
                }
            }
            for st in mapped.keys() {
                if !old_states.contains(st) && !installed {
                    fatal.push(finding(
                        segs!["migration", "removed_states", tn, st],
                        "names",
                        format!(
                            "the migration maps {tn}.{st}, which the previous version did not have"
                        ),
                    ));
                }
            }
        }
        let renamed = as_map("renamed_attributes", tn);
        let old_attrs = obj(ot, "attributes");
        let new_attrs = obj(t, "attributes");
        for a in renamed.keys() {
            if !old_attrs.contains_key(a) && !installed {
                fatal.push(finding(
                    segs!["migration", "renamed_attributes", tn, a],
                    "names",
                    format!(
                        "the migration renames {tn}.{a}, which the previous version did not have"
                    ),
                ));
            }
        }
        let sig = |s: &Value| {
            let k = match s.get("type") {
                Some(t) => py_str(t),
                None => s
                    .get("reference")
                    .map_or_else(|| "None".to_string(), py_str),
            };
            (k, optional(s))
        };
        for (a, b) in &renamed {
            let (Some(before), Some(after)) = (
                old_attrs.get(a).filter(|x| super::doc::truthy(Some(x))),
                new_attrs.get(b).filter(|x| super::doc::truthy(Some(x))),
            ) else {
                continue;
            };
            // a change of type the publish carries, a reference following a
            // moved type or an enumeration renamed, is still a rename
            // (ADR-0247 decision 2)
            let (was, now) = (sig(before), sig(after));
            if was.1 != now.1
                || (was.0 != now.0
                    && !follows_move(moved, before, after)
                    && !follows_rename(enum_renames, before, after))
            {
                fatal.push(finding(
                    segs!["migration", "renamed_attributes", tn, a],
                    "names",
                    format!("the migration renames {tn}.{a} to {b}, which changes its type or whether it is optional; a rename carries the values and their history unchanged (ADR-0146)"),
                ));
            }
        }
        if abstract_ {
            // a base has no objects: each type of its family is noticed for
            // what the version changes
            continue;
        }
        // a rename or a backfill keyed by an abstract base reaches every
        // type of its family (ADR-0147)
        let mut reached = renamed.clone();
        let mut filled = as_map("backfill", tn);
        for base in bases(tn, &new) {
            for (a, b) in as_map("renamed_attributes", &base) {
                if renamed.contains_key(&a) {
                    fatal.push(finding(
                        segs!["migration", "renamed_attributes", tn, &a],
                        "names",
                        format!("the migration renames {tn}.{a}, which the rename of {base}.{a} reaches already"),
                    ));
                }
                reached.entry(a).or_insert(b);
            }
            for (a, x) in as_map("backfill", &base) {
                filled.entry(a).or_insert(x);
            }
        }
        let renamed_to: BTreeSet<String> = reached.values().cloned().collect();
        let added: BTreeSet<String> = new_attrs
            .keys()
            .filter(|a| !old_attrs.contains_key(*a) && !renamed_to.contains(*a))
            .cloned()
            .collect();
        let dropped: BTreeSet<String> = old_attrs
            .keys()
            .filter(|a| !new_attrs.contains_key(*a) && !reached.contains_key(*a))
            .cloned()
            .collect();
        for a in &added {
            let spec = &new_attrs[a];
            let k = match spec.get("reference") {
                Some(r) => py_str(r),
                None => str_or(spec, "type", ""),
            };
            if optional(spec) || flag(spec, "identifier") || k.ends_with("[]") || k == "counter" {
                continue;
            }
            if super::doc::text(spec, "aggregation") == Some("composite") {
                notes.push(finding(
                    ext(&here, segs!["attributes", a]),
                    "migration",
                    format!("{tn}.{a} is a new required part: a publish over live objects of {tn} is refused, so declare it optional or a set"),
                ));
            } else if !filled.contains_key(a) {
                notes.push(finding(
                    ext(&here, segs!["attributes", a]),
                    "migration",
                    format!("{tn}.{a} is new and required: a publish over live objects of {tn} needs a backfill for it"),
                ));
            }
        }
        let type_of = |s: &Value| match s.get("type") {
            Some(t) => py_str(t),
            None => s
                .get("reference")
                .map_or_else(|| "None".to_string(), py_str),
        };
        for a in new_attrs
            .keys()
            .filter(|a| old_attrs.contains_key(*a))
            .collect::<BTreeSet<_>>()
        {
            let (now_spec, was_spec) = (&new_attrs[a], &old_attrs[a]);
            if type_of(now_spec) != type_of(was_spec)
                && !follows_move(moved, was_spec, now_spec)
                && !follows_rename(enum_renames, was_spec, now_spec)
            {
                notes.push(finding(
                    ext(&here, segs!["attributes", a]),
                    "migration",
                    format!("{tn}.{a} changed its type: that is a drop and an add of the same name, every object's value starting absent (ADR-0147)"),
                ));
            } else if optional(was_spec)
                && !optional(now_spec)
                && !filled.contains_key(a)
                && !now_spec
                    .get("reference")
                    .map(py_str)
                    .unwrap_or_default()
                    .ends_with("[]")
            {
                notes.push(finding(
                    ext(&here, segs!["attributes", a]),
                    "migration",
                    format!("{tn}.{a} is now required, which counts as a new required attribute: a publish over objects lacking it needs a backfill (ADR-0147)"),
                ));
            }
        }
        for d in &dropped {
            for a in &added {
                let pair = |s: &Value| (s.get("type").cloned(), s.get("reference").cloned());
                if pair(&old_attrs[d]) == pair(&new_attrs[a]) {
                    notes.push(finding(
                        ext(&here, segs!["attributes", a]),
                        "migration",
                        format!("{tn}.{d} is gone and {tn}.{a} is new, of the same type: if it is a rename, map it, or its values stay behind"),
                    ));
                }
            }
        }
        let held_personal = old_attrs.values().any(|sp| flag(sp, "personal"))
            || obj(ot, "transitions")
                .values()
                .any(|x| obj(x, "inputs").values().any(|sp| flag(sp, "personal")));
        if held_personal
            && !obj(t, "transitions")
                .values()
                .any(|x| super::steps::kind(x) == "erasure")
        {
            fatal.push(finding(
                here.clone(),
                "names",
                format!("{tn} held personal data in the version before and now declares no erasure; a type keeps its erasure once it has needed one, so the values written then can be erased (the model's check 60, ADR-0147)"),
            ));
        }
        for (o, ob) in obj(t, "observations") {
            let Some(before) = obj(ot, "observations")
                .get(o)
                .and_then(|b| b.get("attributes"))
                .filter(|b| !b.is_null())
            else {
                continue;
            };
            for (fld, spec) in obj(ob, "attributes") {
                if !super::doc::as_obj(before).contains_key(fld) && !optional(spec) {
                    fatal.push(finding(
                        ext(&here, segs!["observations", o, "attributes", fld]),
                        "names",
                        format!("{o}.{fld} is added to an observation kind and is required; an observation is born final, so nothing could fill it"),
                    ));
                }
            }
        }
    }
    // every type a module of the version moves, which a reference follows
    let every_moved = moved;
    // a type the version removes: moved, retired, or noticed (ADR-0229); one
    // another module declares, or moves under a new name, is not removed from
    // the version (issue #117)
    let moved = obj(&m, "moved_types").clone();
    let retired = obj(&m, "retired_types").clone();
    let mut gone: Vec<&String> = old
        .keys()
        .filter(|tn| !new.contains_key(*tn) && !machines.contains(*tn))
        .collect();
    gone.sort();
    for tn in gone {
        if !moved.contains_key(tn)
            && !retired.contains_key(tn)
            && !declared.contains(tn)
            && !every_moved.contains(tn)
            && !flag(&old[tn], "abstract")
        {
            notes.push(finding(
                segs!["types"],
                "migration",
                format!("{tn} is gone from this module: unless another module declares it, a publish over its objects not in a final state needs moved_types or retired_types for it (ADR-0229)"),
            ));
        }
    }
    for (section, names) in [("moved_types", &moved), ("retired_types", &retired)] {
        for tn in names.keys() {
            if !old.contains_key(tn) && !before.contains_key(tn) {
                notes.push(finding(
                    segs!["migration", section, tn],
                    "migration",
                    format!("{tn} is not a type of this module's previous version, so the publish checks it against every module of the version before (ADR-0229)"),
                ));
            }
        }
    }
    let kinds: Obj = if moved.is_empty() {
        Obj::new()
    } else {
        before
            .iter()
            .chain(&old)
            .map(|(k, t)| (k.clone(), t.clone()))
            .collect()
    };
    for (tn, entries) in &moved {
        let Some(ot) = old.get(tn).or_else(|| before.get(tn)) else {
            continue;
        };
        if let Some(why) = unmovable(tn, ot, &kinds) {
            fatal.push(finding(
                segs!["migration", "moved_types", tn],
                "names",
                format!(
                    "the migration moves {tn}, {why}; such a type does not move yet (ADR-0229)"
                ),
            ));
        }
        let oattrs = obj(ot, "attributes");
        let mut members: BTreeSet<String> = oattrs.keys().cloned().collect();
        members.extend(keys(ot, "derived_attributes"));
        members.extend(BACKFILL_READS.iter().map(|r| r.to_string()));
        let personal: BTreeSet<String> = oattrs
            .iter()
            .filter(|(_, sp)| flag(sp, "personal"))
            .map(|(a, _)| a.clone())
            .collect();
        let entries = match entries {
            Value::Array(a) => a.as_slice(),
            _ => &[],
        };
        for (i, e) in entries.iter().enumerate() {
            let here = segs!["migration", "moved_types", tn, i];
            let to = str_or(e, "to", "");
            if let Some(t) = new.get(&to) {
                let merged = moved.iter().any(|(other, es)| {
                    other != tn
                        && es
                            .as_array()
                            .is_some_and(|es| es.iter().any(|x| str_or(x, "to", "") == to))
                });
                let merges = merged || old.contains_key(&to) || before.contains_key(&to);
                for why in actor_move_errors(tn, ot, entries, e, &to, t, merges) {
                    fatal.push(finding(ext(&here, segs!["to"]), "names", why));
                }
            }
            let given = obj(e, "attributes");
            // a `where` decides which entry takes an object, so it reads what
            // the old type has over any store; an attribute's expression
            // reading what a store's installed version lacks is the publish's
            // notice, the attribute carried by its name (ADR-0256)
            let unread = e
                .get("where")
                .into_iter()
                .chain(given.values().filter(|_| !installed));
            for expr in unread {
                for r in super::doc::reads(&py_str(expr)).difference(&members) {
                    fatal.push(finding(
                        here.clone(),
                        "names",
                        format!("the move of {tn} to {to} reads '{r}'; a move reads the old object's own members and literals"),
                    ));
                }
            }
            // over a store's installed version, a state it lacks is the
            // publish's notice, as a removed state's is (ADR-0252)
            let ostates = obj(ot, "states");
            let mut unknown: Vec<String> = keys(e, "states")
                .into_iter()
                .filter(|st| !ostates.contains_key(st) && !installed)
                .collect();
            unknown.sort();
            for st in unknown {
                fatal.push(finding(
                    ext(&here, segs!["states", &st]),
                    "names",
                    format!("the move of {tn} to {to} maps {tn}.{st}, which the previous version did not have"),
                ));
            }
            let Some(t) = new.get(&to) else { continue };
            let (was, now) = (
                str_or(ot, "tracking", "None"),
                str_or(t, "tracking", "None"),
            );
            if was != now {
                fatal.push(finding(
                    ext(&here, segs!["to"]),
                    "names",
                    format!("the migration moves {tn}, tracked by {was}, to {to}, tracked by {now}; a move keeps its tracking (ADR-0229)"),
                ));
            }
            let tattrs = obj(t, "attributes");
            let mut gives: Vec<(&String, &Value)> = given.iter().collect();
            gives.sort_by(|x, y| x.0.cmp(y.0));
            for (a, x) in gives {
                let leaked: Vec<String> = super::doc::reads(&py_str(x))
                    .intersection(&personal)
                    .cloned()
                    .collect();
                if !leaked.is_empty() && !tattrs.get(a).is_some_and(|sp| flag(sp, "personal")) {
                    fatal.push(finding(
                        ext(&here, segs!["attributes", a]),
                        "names",
                        format!("the move of {tn} to {to} gives {to}.{a}, which is not personal, from {}, personal in {tn}; a personal value reaches no attribute that is not (the model's check 10)", leaked.join(", ")),
                    ));
                }
            }
            let mut targets: Vec<(&String, &Value)> = tattrs.iter().collect();
            targets.sort_by(|x, y| x.0.cmp(y.0));
            let pair = |sp: &Value| (sp.get("type").cloned(), sp.get("reference").cloned());
            for (a, spec) in targets {
                let Some(was) = oattrs.get(a).filter(|w| super::doc::truthy(Some(w))) else {
                    continue;
                };
                if given.contains_key(a) {
                    continue;
                }
                if pair(was) == pair(spec) && flag(was, "personal") && !flag(spec, "personal") {
                    fatal.push(finding(
                        here.clone(),
                        "names",
                        format!("the move of {tn} to {to} carries {a}, personal in {tn}, into {to}.{a}, which is not; a personal value reaches no attribute that is not (the model's check 10)"),
                    ));
                }
            }
            // an old attribute the entry carries into no attribute of the
            // target and gives none from, where the target has one of its
            // type that takes nothing, is noticed as the same drop in place
            // is, which may be a rename (ADR-0256 decision 4)
            let read: BTreeSet<String> = given
                .values()
                .flat_map(|x| super::doc::reads(&py_str(x)))
                .collect();
            let carried = |a: &str, spec: &Value| {
                oattrs.get(a).is_some_and(|was| {
                    pair(was) == pair(spec)
                        || follows_move(every_moved, was, spec)
                        || follows_rename(enum_renames, was, spec)
                })
            };
            let takes_nothing: Vec<(&String, &Value)> = tattrs
                .iter()
                .filter(|(a, spec)| !given.contains_key(*a) && !carried(a, spec))
                .collect();
            let mut behind: Vec<(&String, &Value)> = oattrs
                .iter()
                .filter(|(d, _)| {
                    !read.contains(*d) && !tattrs.get(*d).is_some_and(|spec| carried(d, spec))
                })
                .collect();
            behind.sort_by(|x, y| x.0.cmp(y.0));
            for (d, was) in behind {
                let mut alike: Vec<&String> = takes_nothing
                    .iter()
                    .filter(|(_, spec)| pair(spec) == pair(was))
                    .map(|(a, _)| *a)
                    .collect();
                alike.sort();
                for a in alike {
                    notes.push(finding(
                        ext(&here, segs!["attributes", a]),
                        "migration",
                        format!("the move of {tn} to {to} leaves {tn}.{d} behind, and {to}.{a}, of its type, takes nothing: if it is the same, give it in the move's attributes, or its values stay behind"),
                    ));
                }
            }
            let (tstates, mapped) = (obj(t, "states"), obj(e, "states"));
            let mut left: Vec<String> = ostates
                .keys()
                .filter(|st| !mapped.contains_key(*st) && !tstates.contains_key(*st))
                .cloned()
                .collect();
            left.sort();
            for st in left {
                notes.push(finding(
                    here.clone(),
                    "migration",
                    format!("{tn}.{st} has no state of its name in {to}, and the entry maps it nowhere: a publish over objects of {tn} in it is refused"),
                ));
            }
        }
    }
    let mut declared: Vec<(Path, Value)> = Vec::new();
    for (tn, t) in &new {
        for (mn, mm) in obj(t, "metrics") {
            declared.push((segs!["types", tn, "metrics", mn], mm.clone()));
        }
    }
    for (mn, mm) in obj(doc, "metrics") {
        declared.push((segs!["metrics", mn], mm.clone()));
    }
    for (at, mm) in declared {
        if str_or(&mm, "source", "") != "transitions" {
            continue;
        }
        let filter = mm
            .get("filter")
            .filter(|f| super::doc::truthy(Some(f)))
            .map(py_str)
            .unwrap_or_default();
        let found: BTreeSet<(String, String, String)> = ROUTED
            .captures_iter(&filter)
            .map(|c| (c[1].to_string(), c[2].to_string(), c[3].to_string()))
            .collect();
        for (field, owner, st) in found {
            if old.contains_key(&owner)
                && new.contains_key(&owner)
                && route(&old, &owner, &field, &st) != route(&new, &owner, &field, &st)
            {
                let way = if field == "to_state" {
                    "into"
                } else {
                    "out of"
                };
                let name = match at.last() {
                    Some(crate::yaml::Seg::Key(k)) => k.clone(),
                    _ => String::new(),
                };
                notes.push(finding(
                    at.clone(),
                    "metric",
                    format!("{name}'s filter counts transitions {way} {owner}.{st}, and this version changes which transitions those are, so what the metric counts changes from this version on"),
                ));
            }
        }
    }
    let mut old_enums = enums_of(prev);
    let new_enums = enums_of(doc);
    // a renamed enumeration's members against the old one's, mapped under
    // the new name (ADR-0247 decision 1)
    for (o, n) in &own {
        if let Some(members) = old_enums.get(o).cloned()
            && !old_enums.contains_key(n)
        {
            old_enums.insert(n.clone(), members);
        }
    }
    // an enumeration another module declared, moved here under its own name
    // (ADR-0229 decision 7)
    for en in new_enums.keys() {
        if !old_enums.contains_key(en)
            && let Some(members) = enums_before.get(en)
        {
            old_enums.insert(en.clone(), members.clone());
        }
    }
    for (en, members) in &new_enums {
        let Some(was) = old_enums.get(en) else {
            continue;
        };
        let mapped = as_map("removed_members", en);
        for x in was {
            if !members.contains(x) && !mapped.contains_key(x) {
                notes.push(finding(
                    segs!["enumerations", en],
                    "migration",
                    format!("{en}.{x} is gone: a publish needs a mapping for it if live objects hold it, and is refused if an observation does"),
                ));
            }
        }
        for x in mapped.keys() {
            if !was.contains(x) && !installed {
                fatal.push(finding(
                    segs!["migration", "removed_members", en, x],
                    "names",
                    format!("the migration maps {en}.{x}, which the previous version did not have"),
                ));
            }
        }
    }
    // who may take a transition, or approve a version, named no longer or
    // widened (ADR-0189 decision 1)
    for (tn, t) in &new {
        if machines.contains(tn) || flag(t, "abstract") {
            continue;
        }
        let Some(ot) = old.get(tn) else { continue };
        for (xn, ox) in obj(ot, "transitions") {
            let Some(x) = obj(t, "transitions").get(xn) else {
                continue;
            };
            if !x.is_object() || !ox.is_object() {
                continue;
            }
            let (was, now) = (taken_kinds(ox, ot), taken_kinds(x, t));
            if let Some(message) = narrowed_no_longer(&format!("{tn}.{xn}"), &was, &now, true) {
                notes.push(finding(
                    segs!["types", tn.as_str(), "transitions", xn.as_str()],
                    "taken_by_dropped",
                    message,
                ));
            }
        }
    }
    // an attribute no longer personal, whose values an erasure then no longer
    // reaches (ninth production review N-11, ADR-0196 decision 6)
    for (tn, t) in &new {
        if machines.contains(tn) || flag(t, "abstract") {
            continue;
        }
        let Some(ot) = old.get(tn) else { continue };
        for (an, oa) in obj(ot, "attributes") {
            let Some(a) = obj(t, "attributes").get(an) else {
                continue;
            };
            let personal = |v: &Value| v.get("personal") == Some(&Value::Bool(true));
            if oa.is_object() && a.is_object() && personal(oa) && !personal(a) {
                notes.push(finding(
                    segs!["types", tn.as_str(), "attributes", an.as_str()],
                    "personal_dropped",
                    format!(
                        "{tn}.{an} was personal, and this version drops it: an erasure no longer reaches its values, which stay where they are (ADR-0196)"
                    ),
                ));
            }
        }
    }
    // the rules a version removes or rewrites, named to whoever approves it,
    // so a draft making a guard always true is seen (fifth production review
    // REVIEW-GAP, ADR-0191 decision 2)
    for (tn, t) in &new {
        if machines.contains(tn) || flag(t, "abstract") {
            continue;
        }
        let Some(ot) = old.get(tn) else { continue };
        let said = rules_changed(ot, t);
        if !said.is_empty() {
            notes.push(finding(
                segs!["types", tn.as_str()],
                "rule_changed",
                format!(
                    "{tn}'s rules change against the previous version: {}; read each before approving (ADR-0191)",
                    said.join("; ")
                ),
            ));
        }
    }
    let approving = |d: &Value| {
        let mut kinds = kinds_named(d.get("publishing").and_then(|p| p.get("taken_by")));
        kinds.sort();
        kinds
    };
    let (was, now) = (approving(prev), approving(doc));
    if let Some(message) = narrowed_no_longer("publishing.taken_by", &was, &now, false) {
        notes.push(finding(segs!["publishing"], "taken_by_dropped", message));
    } else if was.is_empty() && now.iter().any(|k| k == "agent") {
        // named where none was, the default refusing agents (ninth production
        // review N-1, ADR-0196 decision 5)
        notes.push(finding(
            segs!["publishing"],
            "taken_by_dropped",
            format!(
                "publishing.taken_by is [{}], where the previous version declared none, under which no agent approves: once it is installed an agent may approve the next (ADR-0196)",
                now.join(", ")
            ),
        ));
    }
    (fatal, notes)
}

/// What a type's rules lose against the previous version, each a phrase:
/// its conditions and invariants removed or rewritten, and its transitions'
/// guards that refused and no longer do; none where nothing changes. What
/// `taken_by` generates is `taken_by_dropped`'s to say.
fn rules_changed(ot: &Value, t: &Value) -> Vec<String> {
    let text = |spec: &Value| -> String {
        if !spec.is_object() {
            return String::new();
        }
        spec.get("expression")
            .filter(|e| !e.is_null())
            .map(py_str)
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let own = |d: &Value, key: &str| -> BTreeMap<String, Value> {
        obj(d, key)
            .iter()
            .filter(|(_, x)| x.get(super::view::TAKEN).is_none())
            .map(|(n, x)| (n.clone(), x.clone()))
            .collect()
    };
    let mut out = Vec::new();
    for key in ["conditions", "invariants"] {
        let (before, after) = (own(ot, key), own(t, key));
        let gone: Vec<&str> = before
            .keys()
            .filter(|n| !after.contains_key(*n))
            .map(String::as_str)
            .collect();
        let rewritten: Vec<&str> = before
            .iter()
            .filter(|(n, x)| after.get(*n).is_some_and(|y| text(x) != text(y)))
            .map(|(n, _)| n.as_str())
            .collect();
        if !gone.is_empty() {
            out.push(format!("{key} removed: {}", gone.join(", ")));
        }
        if !rewritten.is_empty() {
            out.push(format!("{key} rewritten: {}", rewritten.join(", ")));
        }
    }
    let mut lowered = Vec::new();
    let transitions: BTreeMap<&String, &Value> = obj(ot, "transitions").iter().collect();
    for (xn, ox) in transitions {
        let Some(x) = obj(t, "transitions").get(xn.as_str()) else {
            continue;
        };
        if !ox.is_object() || !x.is_object() {
            continue;
        }
        let guards: BTreeMap<&String, &Value> = obj(ox, "guards").iter().collect();
        for (g, mode) in guards {
            if mode.as_str() == Some("deny")
                && obj(x, "guards").get(g.as_str()).and_then(Value::as_str) != Some("deny")
            {
                lowered.push(format!("{xn}.{g}"));
            }
        }
    }
    if !lowered.is_empty() {
        out.push(format!("guards no longer refusing: {}", lowered.join(", ")));
    }
    out
}

/// What a version says of who may act, where the previous one named kinds
/// and this one names none or adds one: of a transition, who may take it, or
/// of `publishing`, who may approve the next version (ADR-0189 decision 1).
fn narrowed_no_longer(what: &str, was: &[String], now: &[String], taking: bool) -> Option<String> {
    if was.is_empty() {
        return None;
    }
    if now.is_empty() {
        let after = if taking {
            "every kind of actor may take it"
        } else {
            "once it is installed any kind but agent may approve the next"
        };
        let verb = if taking { " was taken by" } else { " was" };
        return Some(format!(
            "{what}{verb} [{}], and this version names no kind, so {after} (ADR-0189)",
            was.join(", ")
        ));
    }
    if now.iter().any(|k| !was.contains(k)) {
        let verb = if taking { " is taken by" } else { " is" };
        return Some(format!(
            "{what}{verb} [{}], where the previous version allowed [{}] (ADR-0189)",
            now.join(", "),
            was.join(", ")
        ));
    }
    None
}
