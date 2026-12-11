//! A request on one object, in the order of refusals `DESIGN.md` §6 gives
//! (ADR-0122): the actor and its principal; the object, its transition and
//! the version its caller read; the transition's requestability and the
//! object's state; the inputs; the guards, a `deny` refusing, a `warn` told
//! as a flag and an `audit` recorded; the outcome, with its effect, cascades
//! and followers; and the invariants the writes could violate, on each object
//! in ascending id order. The reference runner takes the same order
//! (`scripts/flowrun.py`, `Runner.attempt`), but it never has a principal or
//! a version read.
//!
//! A key its actor applied before replays the request it was applied to
//! (`request_told`, `DESIGN.md` §6 step 2). The reference runner keeps no
//! keys.
//!
//! What the core does not run is answered as [`NotRun`] where the request
//! reaches it, so every refusal decided before it is still decided
//! (ADR-0153 decision 3).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value as Json, json};

use crate::eval::{Evaluator, NotRun, Reading, Who, truth};
use crate::expr::{BinOp, Expr};
use crate::model::{
    DECLARATION_CHANGE, Declared, Enforce, Followed, From, Kind, Library, PROPOSAL, Remedy, Step,
    Transition, Type, Unique,
};
use crate::store::{Allocator, Change, Event};
use crate::value::{Decimal, Value, parse_duration};
use crate::verdict::{EntryFault, Flag, InputReason, InvariantFailure, Told, Verdict};
use crate::wire;
use crate::world::{Object, Span, World};

/// A request, as the library takes it (`library-api.md` §3).
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub transition: String,
    /// The actor: an object's id, or the identity an actor's object holds.
    pub actor: String,
    pub object_id: Option<String>,
    /// The type to create, for an initial transition.
    pub type_: Option<String>,
    /// The inputs as the wire carries them (ADR-0150).
    pub inputs: BTreeMap<String, Json>,
    pub occurred_at: Option<i64>,
    /// File it as a proposal instead of executing it (`DESIGN.md` §9).
    pub propose: bool,
    /// A proposal's expiry, with `propose` only.
    pub expires_at: Option<i64>,
    /// The version of the object its caller read, the optimistic check of
    /// ADR-0023: a request finding it moved is refused as `stale`.
    pub expected_version: Option<i64>,
    /// For a proposal's approval, the version of the proposed object its
    /// approver read: an approval finding it moved is refused as `stale`
    /// (tenth production review). Read by no other request.
    pub target_version: Option<i64>,
    /// The principal its actor acts for, an object's id or the identity it
    /// holds, recorded and never read by a rule (`DESIGN.md` §5.8).
    pub principal: Option<String>,
    /// The key that makes a retry safe: a request its actor applied before
    /// under it is replayed, not applied again (`DESIGN.md` §6 step 2,
    /// ADR-0041, ADR-0077).
    pub idempotency_key: Option<String>,
    /// Why the request was sent and by which route, the caller's reason,
    /// recorded on every event and attempt row it makes and read by no rule
    /// (`DESIGN.md` §6, ADR-0105 §8).
    pub context: Option<String>,
}

/// Why a request gets no verdict: what the core did not run ([`NotRun`]), or a
/// key its actor applied before to a different request, a fault in the
/// caller's key generation (`library-api.md` §7, ADR-0077).
#[derive(Clone, Debug, PartialEq)]
pub enum NoVerdict {
    NotRun(NotRun),
    KeyReused { key: String },
}

impl std::convert::From<NotRun> for NoVerdict {
    fn from(e: NotRun) -> NoVerdict {
        NoVerdict::NotRun(e)
    }
}

/// A request's digest, over everything it carries but its key and the
/// version it names: a retry is the original request re-sent, its occurred
/// time among what the key identifies, and it replays whatever version it
/// carries, a body's difference being the digest's to find and not the
/// version's (`DESIGN.md` §6 step 2, ADR-0076). It is two digests, as
/// `masked/personal`: an input marked personal, by name in any type as a
/// consulted reference masks it, counts in the first by its name alone, and
/// its value in the second, which an erasure of what it sent replaces with
/// `erased`, so the key then replays nothing and confirms no guess; one
/// masked digest would replay a request differing only in a personal value
/// (fourteenth production review N2, ADR-0201; the audit's write path K-01
/// and K-02, ADR-0205 decision 3). The actor and the principal count as
/// resolved, so a request naming either by its object, its identity or
/// another case is one request (ADR-0192 decision 7, K-04).
fn request_digest(
    lib: &Library,
    req: &Request,
    actor: Option<&str>,
    principal: Option<&str>,
) -> String {
    use sha2::{Digest, Sha256};
    let hex = |body: &Json| -> String {
        Sha256::digest(body.to_string().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    let personal = crate::eval::personal_names(lib);
    let mut held: BTreeMap<&String, Json> = BTreeMap::new();
    let inputs: BTreeMap<&String, Json> = req
        .inputs
        .iter()
        .map(|(n, v)| {
            let v = if personal.contains(n) {
                held.insert(n, v.clone());
                json!(crate::eval::PERSONAL)
            } else {
                v.clone()
            };
            (n, v)
        })
        .collect();
    let body = json!({
        "transition": req.transition,
        "actor": actor.unwrap_or(&req.actor),
        "object_id": req.object_id,
        "type": req.type_,
        "inputs": inputs,
        "occurred_at": req.occurred_at,
        "propose": req.propose,
        "expires_at": req.expires_at,
        "principal": principal.or(req.principal.as_deref()),
        "context": req.context,
    });
    let masked = format!("{}{}", crate::store::MASKED_DIGEST, hex(&body));
    if held.is_empty() {
        masked
    } else {
        format!("{masked}/{}", hex(&json!(held)))
    }
}

/// The inputs a subscription is refused for (D689, ADR-0205 decision 10):
/// `target_type` naming no type of the installed version, by its exact name;
/// `transitions` naming one no type it selects declares; a `lagging_after`
/// or `dead_after` that is not positive; and a `dead_after` before its
/// `lagging_after`.
fn subscription_inputs(
    lib: &Library,
    inputs: &BTreeMap<String, Value>,
) -> Vec<(String, InputReason)> {
    let mut wrong = Vec::new();
    let target = match inputs.get("target_type") {
        Some(Value::Text(t)) if lib.types.contains_key(t) => Some(t.clone()),
        _ => {
            wrong.push(("target_type".to_string(), InputReason::NotAllowed));
            None
        }
    };
    if let (Some(target), Some(Value::Set(names))) = (&target, inputs.get("transitions")) {
        let family = inputs.get("target_family") == Some(&Value::Bool(true));
        let declared: BTreeSet<&String> = lib
            .types
            .iter()
            .filter(|(n, _)| {
                if family {
                    lib.is_a(n, target)
                } else {
                    *n == target
                }
            })
            .flat_map(|(_, t)| t.transitions.iter().map(|(xn, _)| xn))
            .collect();
        if names
            .iter()
            .any(|n| !matches!(n, Value::Text(xn) if declared.contains(xn)))
        {
            wrong.push(("transitions".to_string(), InputReason::NotAllowed));
        }
    }
    let duration = |k: &str| match inputs.get(k) {
        Some(Value::Duration(d)) => Some(*d),
        _ => None,
    };
    for k in ["lagging_after", "dead_after"] {
        if duration(k).is_some_and(|d| d <= 0) {
            wrong.push((k.to_string(), InputReason::NotAllowed));
        }
    }
    if let (Some(lagging), Some(dead)) = (duration("lagging_after"), duration("dead_after"))
        && lagging > 0
        && dead > 0
        && dead < lagging
    {
        wrong.push(("dead_after".to_string(), InputReason::NotAllowed));
    }
    wrong
}

/// Whether a key's recorded digest replays a request of this digest: the
/// same digest, both halves alike (ADR-0205 decision 3). A digest an erasure
/// marked, whole as 0.2.0 did or its personal half as later releases do,
/// equals none a request makes, so it replays nothing and a key confirms no
/// guess of what was erased (the audit's write path K-03).
fn replays(recorded: &str, digest: &str) -> bool {
    recorded == digest
}

/// A satisfied verdict as `of_idempotency` records it, and back.
fn recorded_verdict(v: &Verdict) -> Json {
    match v {
        Verdict::Satisfied {
            object_id,
            version,
            events,
            flags,
            ..
        } => json!({
            "object_id": object_id,
            "version": version,
            "events": events,
            "flags": flags.iter().map(Flag::record).collect::<Vec<_>>(),
        }),
        _ => Json::Null,
    }
}

fn replayed_verdict(recorded: &Json) -> Result<Verdict, NotRun> {
    let text = |k: &str| recorded[k].as_str().map(str::to_string);
    let (Some(object_id), Some(version), Some(events), Some(flags)) = (
        text("object_id"),
        recorded["version"].as_i64(),
        recorded["events"].as_array(),
        recorded["flags"].as_array(),
    ) else {
        return not_run(format!(
            "a recorded verdict the core cannot read: {recorded}"
        ));
    };
    Ok(Verdict::Satisfied {
        object_id,
        version,
        events: events.iter().filter_map(Json::as_i64).collect(),
        // what it created, read from its events where it replays
        created: Vec::new(),
        flags: flags
            .iter()
            .map(|f| Flag {
                clause: f["clause"].as_str().unwrap_or_default().to_string(),
                remedy: f["remedy"].as_str().and_then(Remedy::parse),
                unknown: f["unknown"].as_bool().unwrap_or(false),
                objects: f["objects"]
                    .as_array()
                    .map(|o| {
                        o.iter()
                            .filter_map(|i| i.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect(),
        replayed: true,
    })
}

fn not_run<T>(what: impl Into<String>) -> Result<T, NotRun> {
    Err(NotRun::Unsupported(what.into()))
}

/// The kind of actor a name resolves to, none where it names none: what a
/// deployment admits a read by (ADR-0192 decision 3).
pub fn actor_kind(world: &World<'_>, actor: &str) -> Result<Option<String>, NotRun> {
    Ok(resolve_actor(world, actor)?.map(|w| w.kind))
}

/// Who acts, resolved from a request's actor: an object of a type that marks
/// an actor identity (`DESIGN.md` §6 step 1), named by its id or by its
/// identity, the earliest created where several hold it. Only the types that
/// mark an identity are read.
pub(crate) fn resolve_actor(world: &World<'_>, actor: &str) -> Result<Option<Who>, NotRun> {
    let identity = |o: &Object| -> Option<Who> {
        let t = world.lib.type_(&o.type_)?;
        let (attr, kind) = t.actor_identity()?;
        let id = match o.attr(attr) {
            Value::Text(s) => s,
            _ => return None,
        };
        Some(Who {
            id,
            kind: kind.to_string(),
            principal: None,
            acts: t.state(&o.state).is_none_or(|s| s.acts),
        })
    };
    if let Some(o) = world.get(actor)? {
        // an id that is also an identity another actor holds, in any case,
        // names neither, since which was meant cannot be told (the audit's
        // write path I-02, D669)
        for (tn, t) in &world.lib.types {
            let Some((attr, _)) = t.actor_identity() else {
                continue;
            };
            if world
                .with_folded(tn, attr, actor)?
                .iter()
                .any(|h| h.type_ == *tn && h.id != o.id)
            {
                return Ok(None);
            }
        }
        return Ok(identity(o));
    }
    // by the identity's column and its index, never every object of each
    // actor type, since a dry run resolves its submitter for each object,
    // and reading every actor for each grows with the store's actors times
    // its objects (DRYRUN-ACTOR); every actor type's read in one statement,
    // which each `with_key` below then reads nothing more of, since on
    // PostgreSQL each read is a round trip of its own
    // (`research/write-throughput.md` §6)
    let named = Value::Text(actor.to_string());
    let identities: Vec<(&str, &str, &Value)> = world
        .lib
        .types
        .iter()
        .filter_map(|(tn, t)| t.actor_identity().map(|(a, _)| (tn.as_str(), a, &named)))
        .collect();
    world.read_by_keys(&identities)?;
    let mut found: Option<(i64, Who)> = None;
    for (tn, t) in &world.lib.types {
        let Some((attr, _)) = t.actor_identity() else {
            continue;
        };
        for o in world.with_key(
            tn,
            std::slice::from_ref(&attr.to_string()),
            std::slice::from_ref(&named),
        )? {
            if o.type_ == *tn
                && let Some(w) = identity(o)
                && w.id == actor
                && found.as_ref().is_none_or(|(n, _)| o.order < *n)
            {
                found = Some((o.order, w));
            }
        }
    }
    // an identity named in another case than it is held in names that actor,
    // as uniqueness compares them, recorded under the identity it holds, so
    // an erasure's renaming reaches what it sent (seventh production review,
    // ADR-0194 decision 5)
    if found.is_none() {
        for (tn, t) in &world.lib.types {
            let Some((attr, _)) = t.actor_identity() else {
                continue;
            };
            for o in world.with_folded(tn, attr, actor)? {
                if o.type_ == *tn
                    && let Some(w) = identity(o)
                    && found.as_ref().is_none_or(|(n, _)| o.order < *n)
                {
                    found = Some((o.order, w));
                }
            }
        }
    }
    Ok(found.map(|(_, w)| w))
}

/// The states a transition may be taken from (`flow-format.md` §4.8).
pub(crate) fn takes_from(t: &Type, x: &Transition, state: &str) -> bool {
    match &x.from {
        None => false,
        Some(From::States(states)) => states.iter().any(|s| s == state),
        // every state that is not final, and for an external transition
        // every one but its target, so no transition leaves a state for
        // itself (ADR-0122)
        Some(From::Any) => {
            t.state(state).is_some_and(|s| !s.is_final)
                && !(x.kind == Kind::External && x.to.first().is_some_and(|to| to == state))
        }
    }
}

/// What a refusal tells the attempt log beyond its verdict (`DESIGN.md`
/// §6, §9).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refusal {
    /// Its clause was unknown rather than false (§8.2).
    pub unknown: bool,
    /// For an approval its request refused, the proposal and the request it
    /// held, whose transition the row is of.
    pub approving: Option<Box<(String, Request)>>,
    /// Everything the request had read when refused, the objects its
    /// outcome and cascades reached included, and what the failing clause
    /// consulted (`DESIGN.md` §7, ADR-0088): null where it read nothing.
    pub reads: Json,
    pub consulted: Json,
    /// The objects its remedy points at: those its failing clause names, a
    /// generated guard's stated ones, or an invariant violation's
    /// conflicting objects, in ascending id order (`DESIGN.md` §5.5).
    pub objects: Vec<String>,
    /// For a creation an `each` made, refused by a guard of the transition
    /// it creates by: the entry's fields that guard reads, which its
    /// `call_refused` tells (ADR-0294).
    pub entry_inputs: Vec<String>,
}

/// Why a request stops before it applies: a refusal, or what the core did
/// not run ([`NotRun`]).
enum Stop {
    /// Boxed, since what a refusal read makes it large beside the rest.
    Refused(Verdict, Box<Refusal>),
    NotRun(NotRun),
}

impl std::convert::From<NotRun> for Stop {
    /// A value past its type's range, in a guard, an invariant, a loop's
    /// filter or an effect, refuses the request as the generated guard
    /// `value_in_range`, naming the object (ADR-0205 decision 2).
    fn from(e: NotRun) -> Stop {
        match e {
            NotRun::OutOfRange(id) => Stop::Refused(
                Verdict::Unsatisfied {
                    clause: "value_in_range".into(),
                    remedy: Some(Remedy::UnreachableFromHere),
                },
                Box::new(Refusal {
                    objects: if id.is_empty() { Vec::new() } else { vec![id] },
                    ..Refusal::default()
                }),
            ),
            e => Stop::NotRun(e),
        }
    }
}

fn refused<T>(v: Verdict) -> Result<T, Stop> {
    Err(Stop::Refused(v, Box::default()))
}

/// A generated guard's refusal, naming the objects it states (`DESIGN.md`
/// §5.5): its subject, the correction already recorded, its successor, the
/// destination whole or the proposal pending.
fn refused_naming<T>(v: Verdict, object: &str) -> Result<T, Stop> {
    Err(Stop::Refused(
        v,
        Box::new(Refusal {
            objects: vec![object.to_string()],
            ..Refusal::default()
        }),
    ))
}

/// Objects by id, in ascending id order, which is creation order
/// (`DESIGN.md` §5.1).
pub(crate) fn in_id_order(
    world: &World<'_>,
    ids: impl IntoIterator<Item = String>,
) -> Result<Vec<String>, NotRun> {
    let mut out = Vec::new();
    for id in ids {
        let order = world.get(&id)?.map_or(i64::MAX, |o| o.order);
        out.push((order, id));
    }
    out.sort();
    Ok(out.into_iter().map(|(_, id)| id).collect())
}

/// The objects in conflict where an invariant fails on an object, as an
/// unsatisfied clause's are chosen, the object excluded: what a declared
/// invariant's references evaluate to, and the other holders of a value a
/// uniqueness requires be one's own (`DESIGN.md` §5.5, ADR-0122).
fn invariant_objects(world: &World<'_>, o: &Object, n: &str) -> Result<BTreeSet<String>, NotRun> {
    let Some(t) = world.lib.type_(&o.type_) else {
        return Ok(BTreeSet::new());
    };
    if let Some((_, e)) = t.invariants.iter().find(|(i, _)| i == n) {
        let named = crate::eval::Named::on(Some(&o.id));
        Evaluator::new(world, Some(t), Some(&o.id))
            .with_naming(&named)
            .eval(e)?;
        return Ok(named.into_inner().objects);
    }
    if n == IDENTITY_TAKEN {
        return Ok(identity_holders(world, o)?.into_iter().collect());
    }
    if n.ends_with("_unique") {
        let reading = std::cell::RefCell::new(Reading::default());
        failing_invariants_reading(world, o, Some(&reading))?;
        return Ok(reading
            .into_inner()
            .scans
            .get(n)
            .map(|by_type| {
                by_type
                    .values()
                    .flatten()
                    .filter(|id| **id != o.id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default());
    }
    Ok(BTreeSet::new())
}

/// A value written to an attribute, as its declared type holds it, or why
/// it cannot be:
/// - an integer is written to a decimal at its scale, and a decimal to a
///   decimal rounded half to even to its scale, as §8.3 says a product or
///   quotient is (F4);
/// - a decimal is written to an integer only where it is whole;
/// - an amount keeps its currency at its minor unit;
/// - text stays within what a request can send;
/// - every other kind is written only to an attribute of its own kind.
///
/// Past the store's 18 digits nothing is written (the audit's values,
/// ADR-0205 decision 1).
pub(crate) fn fit_value(declared: &Declared, many: bool, v: Value) -> Result<Value, String> {
    if v.is_absent() {
        return Ok(v);
    }
    if many {
        let Value::Set(items) = v else {
            return Err(format!("{} where a set is held", v.kind()));
        };
        return items
            .into_iter()
            .map(|i| fit_value(declared, false, i))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Set);
    }
    let kind = v.kind();
    // the kind carries its article, and the type is written as a module
    // writes it
    let wrong = || {
        Err(format!(
            "{kind} where {} is held",
            crate::reads::written(declared, false)
        ))
    };
    let digits = |d: Decimal| -> Result<Decimal, String> {
        if d.units().abs() <= 999_999_999_999_999_999 {
            Ok(d)
        } else {
            Err(format!("{d} is past the 18 digits a value holds"))
        }
    };
    let ty = match declared {
        Declared::Reference(_) => {
            return if matches!(v, Value::Object(_)) {
                Ok(v)
            } else {
                wrong()
            };
        }
        // a value is written whole, of its own value, its fields each fitted
        // when it was decoded (ADR-0254)
        Declared::Value(vt) => {
            return match &v {
                Value::Record { value_type, .. } if value_type == vt => Ok(v),
                _ => wrong(),
            };
        }
        // no write holds a list of entries, which only a request gives
        // (ADR-0290)
        Declared::Entries(_) => return wrong(),
        Declared::Scalar(ty) => ty.as_str(),
    };
    if let Some(rest) = ty.strip_prefix("decimal(") {
        let scale = rest
            .trim_end_matches(')')
            .rsplit(',')
            .next()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(0);
        let p = rest
            .split(',')
            .next()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(18);
        let d = match &v {
            Value::Int(n) => Decimal::from_int(*n),
            Value::Decimal(d) => *d,
            _ => return wrong(),
        };
        let held = d
            .rescale(scale)
            .ok_or_else(|| format!("{d} has no value at {scale} places"))?;
        if held.units().abs() > 10i128.saturating_pow(p).saturating_sub(1) {
            return Err(format!("{held} has more than {p} digits"));
        }
        return digits(held).map(Value::Decimal);
    }
    if let Some(ccy) = ty.strip_prefix("money(").map(|c| c.trim_end_matches(')')) {
        let Value::Money { currency, amount } = &v else {
            return wrong();
        };
        if currency != ccy {
            return Err(format!("an amount in {currency} where {ccy} is held"));
        }
        let minor = crate::value::minor_unit(ccy).unwrap_or(2);
        let held = amount
            .rescale(minor)
            .ok_or_else(|| format!("{amount} has no value at {minor} places"))?;
        return digits(held).map(|amount| Value::Money {
            currency: currency.clone(),
            amount,
        });
    }
    match (ty, &v) {
        ("int" | "counter" | "event", Value::Int(_)) => Ok(v),
        // a decimal to an integer only where it is whole, never rounded
        ("int" | "counter", Value::Decimal(d)) => d
            .rescale(0)
            .filter(|w| w == d)
            .and_then(|w| w.to_int())
            .map(Value::Int)
            .ok_or_else(|| format!("{d} has no integer value")),
        ("string" | "text" | "identity" | "actor_kind", Value::Text(s)) => {
            if s.len() > crate::wire::TEXT_BYTES {
                Err(format!(
                    "a string of {} bytes, past the {} a value holds",
                    s.len(),
                    crate::wire::TEXT_BYTES
                ))
            } else {
                Ok(v)
            }
        }
        // a date or a time past the calendar, which no read takes back
        // (fifth production review BRICK, ADR-0190 decision 1)
        ("date", Value::Date(d)) if !crate::value::in_calendar(*d) => {
            Err("a date past the calendar".to_string())
        }
        ("timestamp", Value::Timestamp(s))
            if !(crate::value::FIRST_SECOND..=crate::value::LAST_SECOND).contains(s) =>
        {
            Err("a time past the calendar".to_string())
        }
        ("bool", Value::Bool(_))
        | ("date", Value::Date(_))
        | ("timestamp", Value::Timestamp(_))
        | ("duration", Value::Duration(_))
        | ("file", Value::File { .. }) => Ok(v),
        // an enumeration's member, of that enumeration and no other
        (e, Value::Member { enumeration, .. }) if enumeration == e => Ok(v),
        _ => wrong(),
    }
}

/// The scale of a declared `decimal(p,s)`, none for any other type.
fn decimal_scale(declared: &Declared) -> Option<u8> {
    let Declared::Scalar(ty) = declared else {
        return None;
    };
    ty.strip_prefix("decimal(")
        .and_then(|r| r.trim_end_matches(')').rsplit(',').next())
        .and_then(|s| s.trim().parse::<u8>().ok())
}

/// A value written to an attribute, fitted to its declared type
/// (`fit_value`); one it cannot hold refuses the request `value_in_range`,
/// as arithmetic past its bound does.
fn at_declared_scale(t: &Type, name: &str, v: Value, id: &str) -> Result<Value, Stop> {
    let Some(a) = t.attribute(name) else {
        return Ok(v);
    };
    match fit_value(&a.declared, a.many, v) {
        // a file of a media type its list does not take is no value it
        // holds (ADR-0239)
        Ok(v) if media_taken(&a.media_types, &v) => Ok(v),
        _ => refused_naming(
            Verdict::Unsatisfied {
                clause: "value_in_range".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            },
            id,
        ),
    }
}

/// What refuses an actor, resolved or not: one the store holds no actor
/// for, as `actor_known`, and one whose object is in a state it does not
/// act in, a final one, a person who left or an agent retired, or one
/// declaring `acts: false`, a person away, as `actor_active`, each
/// `dependent` (`DESIGN.md` §5.8, §6 step 1, ADR-0182 decision 6,
/// ADR-0241).
pub(crate) fn active(who: Option<Who>) -> Result<Who, Verdict> {
    let clause = match who {
        None => "actor_known",
        Some(w) if !w.acts => "actor_active",
        Some(w) => return Ok(w),
    };
    Err(Verdict::Unsatisfied {
        clause: clause.into(),
        remedy: Some(Remedy::Dependent),
    })
}

/// Who a request acts as: its actor, and the principal it names, each an
/// object of a type that marks an actor identity, or the request is refused
/// as `actor_known`, and each in a state it acts in, or it is refused as
/// `actor_active` (`DESIGN.md` §6 step 1, ADR-0241). The kind is the
/// actor's.
fn request_who(world: &World<'_>, req: &Request) -> Result<Who, Stop> {
    let mut who = match active(resolve_actor(world, &req.actor)?) {
        Ok(who) => who,
        Err(v) => return refused(v),
    };
    if let Some(p) = &req.principal {
        match active(resolve_actor(world, p)?) {
            Ok(principal) => who.principal = Some(principal.id),
            Err(v) => return refused(v),
        }
    }
    Ok(who)
}

/// The actor and the principal a request names, each by its id, where both
/// pass `DESIGN.md` §6 step 1: none where either is one the store does not
/// know, or in a state it does not act in, which [`request_who`] refuses.
/// Only a request that passes step 1 replays (step 2, ADR-0182 decision 6).
fn acting(
    world: &World<'_>,
    actor: &str,
    principal: Option<&str>,
) -> Result<Option<(String, Option<String>)>, NotRun> {
    let Ok(who) = active(resolve_actor(world, actor)?) else {
        return Ok(None);
    };
    let principal = match principal {
        Some(p) => match active(resolve_actor(world, p)?) {
            Ok(w) => Some(w.id),
            Err(_) => return Ok(None),
        },
        None => None,
    };
    Ok(Some((who.id, principal)))
}

/// The optimistic check of ADR-0023: a request naming the version of its
/// object that its caller read is refused as `stale` where the object has
/// moved since, after its transition is found and before anything else of it
/// is checked (`DESIGN.md` §6 step 3). A creation names no object, and so has
/// no version to find moved.
fn stale(world: &World<'_>, req: &Request) -> Result<(), Stop> {
    if let (Some(expected), Some(o)) = (
        req.expected_version,
        world.get_if(req.object_id.as_deref())?,
    ) && o.version != expected
    {
        return refused(Verdict::Stale {
            expected,
            actual: o.version,
        });
    }
    Ok(())
}

fn stop_not_run<T>(what: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::NotRun(NotRun::Unsupported(what.into())))
}

/// A clause qualified by the type it is of, unless it names one already.
fn qualified(clause: &str, type_: &str) -> String {
    if clause.contains('.') {
        clause.to_string()
    } else {
        format!("{type_}.{clause}")
    }
}

/// A refused call or creation refuses the request, naming the step, the
/// object it targeted and its own refusal, whose clause is qualified by the
/// type it targeted (ADR-0122 decision 35).
fn call_refused(stop: Stop, step: String, type_: &str, target: Option<String>) -> Stop {
    entry_refused(stop, step, type_, target, None)
}

/// A refused call or creation, as `call_refused`, naming the entry a
/// creation an each made was for (ADR-0290 decision 6).
fn entry_refused(
    stop: Stop,
    step: String,
    type_: &str,
    target: Option<String>,
    entry: Option<usize>,
) -> Stop {
    match stop {
        Stop::Refused(v, r) => {
            let clause = match &v {
                Verdict::CallRefused { clause, .. } => clause.clone(),
                other => other.clause().map(|c| qualified(&c, type_)),
            };
            Stop::Refused(
                Verdict::CallRefused {
                    step,
                    object_id: target,
                    verdict: Box::new(v),
                    clause,
                    entry,
                },
                r,
            )
        }
        other => other,
    }
}

/// A refusal of a creation an `each` made for an entry, with the entry's
/// fields its clause reads where a guard of the transition it creates by
/// refused it, a form's fields to mark in that entry (ADR-0294): each input
/// `clause_inputs` names that the entry holds, never one the step names.
/// Any other refusal, a deeper object's guard among them, names none, as
/// ADR-0224 decision 2 says of a call's.
fn entry_inputs_read(
    lib: &Library,
    stop: Stop,
    type_: &str,
    transition: &str,
    step_inputs: &[(String, Expr)],
) -> Stop {
    match stop {
        Stop::Refused(v, mut r) => {
            if let Verdict::Unsatisfied { clause, .. } = &v
                && let Some(k) = lib.type_(type_)
                && let Some(y) = k.transition(transition)
            {
                r.entry_inputs = clause_inputs(k, y, clause)
                    .into_iter()
                    .filter(|j| crate::model::entry_holds(k, step_inputs, j))
                    .collect();
            }
            Stop::Refused(v, r)
        }
        other => other,
    }
}

/// A refusal of a follower a follow drives, its clause qualified by the
/// follower's type (`flow-format.md` §11.4, ADR-0292).
fn as_part(stop: Stop, type_: &str) -> Stop {
    match stop {
        Stop::Refused(Verdict::Unsatisfied { clause, remedy }, r) => Stop::Refused(
            Verdict::Unsatisfied {
                clause: qualified(&clause, type_),
                remedy,
            },
            r,
        ),
        other => other,
    }
}

/// One request's working copy of the store, and what it has done so far.
struct Ctx<'w> {
    work: World<'w>,
    /// The store as the request found it.
    before: World<'w>,
    who: Who,
    /// The requested transition's type, whose own clauses go unqualified.
    requested: String,
    occurred: Option<i64>,
    /// For an approved proposal, when it was filed, from which its occurred
    /// time's bound is measured (ADR-0147).
    filed_at: Option<i64>,
    /// The occurred time every transition the request takes records: the
    /// request's own, or now (`DESIGN.md` §6).
    at: i64,
    answers: BTreeMap<String, String>,
    flags: Vec<Flag>,
    /// The `warn` and `audit` guards of the transition being taken that
    /// failed: each clause, whether it raises a flag, its remedy and whether
    /// it was unknown, linked to its event once its position is allocated.
    failed: Vec<(String, bool, Option<Remedy>, bool, Reading)>,
    /// The flags of the transition being taken, its clauses unqualified,
    /// which its event names once its position is allocated (ADR-0288).
    raised: Vec<Flag>,
    /// Their rows of the attempt log, written with the events (§7).
    observed: Vec<crate::store::Attempt>,
    /// For a check, where it names each guard it did not evaluate, one that
    /// asks an evaluator, which a check never asks (ADR-0054).
    checking: Checking,
    /// The positions of the transitions taking place, the innermost last:
    /// each event's cause is the one below its own (`DESIGN.md` §6 step 8).
    causes: Vec<i64>,
    /// The transitions being taken, outermost first, by type and name,
    /// which `only_via` reads its caller from.
    taking: Vec<(String, String)>,
    /// The entry the creation about to be taken is made for, by an each,
    /// which its event records and no transition it causes (ADR-0290).
    entry: Option<usize>,
    /// The spans a correction merged into the one before them: an object,
    /// a dimension, the span's entered position and time, and the
    /// correcting event's position.
    merged: Vec<(String, String, i64, i64, i64)>,
    /// For each object, what its current transition wrote by an input or an
    /// effect, whatever the value.
    wrote: BTreeMap<String, BTreeSet<String>>,
    /// The write index's rows the request sets, in the order set.
    index: Vec<(String, String, i64)>,
    /// The object an assertion set, and the invariants it admits (§4.13).
    asserted: Option<String>,
    admits: BTreeSet<String>,
    /// The objects this request erased, and the labels and proposals its
    /// erasure redacted, each with what it cleared: an erased object's
    /// personal attributes, a label's `note`, and a proposal's `inputs` with
    /// each input name it redacted there.
    erased: BTreeMap<String, BTreeSet<String>>,
    /// Each erased actor's identity, with its object's id, which replaces
    /// it wherever the store keeps it (ADR-0192 decision 4).
    renamed: Vec<(String, String)>,
    /// Whether a group erasure is walking its group, which a member's own
    /// erasure then does not walk again (ADR-0192 decision 7).
    in_group: bool,
    /// Each past event's personal input an erasure redacts, by the event's
    /// position and the input's name.
    redacted_inputs: Vec<(i64, String)>,
    /// Each personal field of an entry of a past event's list an erasure
    /// redacts: the event's position, the list, the entry and the field
    /// (ADR-0290 decision 3).
    redacted_entries: Vec<(i64, String, usize, String)>,
    /// What an erasure's walk down clears on another object: the object,
    /// the attribute, and the event that carried the erased value in.
    cleared: Vec<(String, String, i64)>,
    /// Each past event's write of a copy an erasure clears, by the event's
    /// position and the attribute (ADR-0209 decision 2).
    redacted_writes: Vec<(i64, String)>,
    /// What the request's effects read, which a refusal's read set holds
    /// besides its rules' reads, so a refusal an effect causes replays over
    /// its record (ADR-0210 decision 5).
    effect_read: std::cell::RefCell<Reading>,
    /// The interval spans an erasure redacts: the object, the dimension, and
    /// the position the span was entered at.
    redacted_spans: Vec<(String, String, i64)>,
    /// The external identifiers it writes, and those it no longer holds:
    /// source, value and object, with the attribute of a written one.
    external: Vec<(String, String, String, String)>,
    external_removed: Vec<(String, String, String)>,
    /// Every event, in the order recorded.
    events: Vec<Event>,
    created: BTreeSet<String>,
    /// Why the request was sent, which every event and row it makes records.
    context: Option<String>,
    /// Everything the request's rules have read, for a refusal's row.
    read: Reading,
    /// What the rules evaluated for each event read, by its position: its
    /// transition's guards, and the invariants of its object if it is the
    /// object's last (ADR-0088).
    readings: BTreeMap<i64, Reading>,
}

/// What the request answers: its verdict, and what it writes if it applies.
pub fn decide(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
    answers: &BTreeMap<String, String>,
) -> Result<(Verdict, Option<Change>, Refusal), NotRun> {
    decide_as(world, alloc, req, answers, &None, None)
}

/// A check's collector of the guards it leaves unevaluated; none for a
/// request.
type Checking = Option<std::rc::Rc<std::cell::RefCell<Vec<String>>>>;

/// What a request decides, or, with a collector, what a check of it would
/// answer, its evaluator guards named and not asked.
fn decide_as(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
    answers: &BTreeMap<String, String>,
    checking: &Checking,
    prepared: Option<&crate::publish::Prepared>,
) -> Result<(Verdict, Option<Change>, Refusal), NotRun> {
    // a request filed for approval, and one deciding a proposal, are the
    // store's own (DESIGN.md §9)
    let target = world.get_if(req.object_id.as_deref())?;
    let deciding = target.is_some_and(|o| o.type_ == PROPOSAL);
    let changing = target.is_some_and(|o| o.type_ == DECLARATION_CHANGE)
        || (req.object_id.is_none() && req.type_.as_deref() == Some(DECLARATION_CHANGE));
    // a proposal of a change's transition or of a proposal's is refused
    // `not_proposable` (the audit's write path R-06)
    let answer = if req.propose && (changing || deciding) {
        // after its actor, as every refusal is
        request_who(world, req).and_then(|_| refused(Verdict::NotProposable))
    } else if req.propose {
        file(world, alloc, req)
    } else if changing {
        decide_change(world, alloc, req, answers, prepared)
    } else if deciding {
        decide_proposal(world, alloc, req, answers, checking)
    } else {
        decide_or_stop(world, alloc, req, answers, None, checking, None)
    };
    match answer {
        Ok((v, change)) => {
            let created = change.as_ref().map(|c| {
                let mut made: Vec<(i64, String)> = c
                    .writes
                    .iter()
                    .filter(|(_, _, e)| e.object_seq == 1)
                    .map(|(o, _, e)| (e.position, o.id.clone()))
                    .collect();
                made.sort();
                made.into_iter().map(|(_, id)| id).collect()
            });
            Ok((with_created(v, created), change, Refusal::default()))
        }
        Err(Stop::Refused(v, r)) => Ok((v, None, *r)),
        Err(Stop::NotRun(e)) => Err(e),
    }
}

/// A satisfied verdict naming what its request created: each object whose
/// first event it appended, in the order of those events, which puts its
/// own first where it is a creation (E16, ADR-0211 decision 3).
fn with_created(v: Verdict, made: Option<Vec<String>>) -> Verdict {
    match (v, made) {
        (
            Verdict::Satisfied {
                object_id,
                version,
                events,
                flags,
                replayed,
                ..
            },
            Some(created),
        ) => Verdict::Satisfied {
            object_id,
            version,
            events,
            created,
            flags,
            replayed,
        },
        (v, _) => v,
    }
}

fn decide_or_stop(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
    answers: &BTreeMap<String, String>,
    filed_at: Option<i64>,
    checking: &Checking,
    cause: Option<i64>,
) -> Result<(Verdict, Option<Change>), Stop> {
    let lib = world.lib;
    // `DESIGN.md` §6 step 1: the actor and its principal
    let who = request_who(world, req)?;
    // `DESIGN.md` §6 step 3: the object, its transition and the version its
    // caller read
    let (tn, oid) = match &req.object_id {
        Some(id) => match world.get(id)? {
            None => return refused(Verdict::NotFound),
            // an object named beside a type is found only as one of that
            // type's family, so a tool bound to a type takes no other type's
            // object of the id it is given (D644)
            Some(o) if req.type_.as_deref().is_some_and(|t| !lib.is_a(&o.type_, t)) => {
                return refused(Verdict::NotFound);
            }
            Some(o) => (o.type_.clone(), Some(id.clone())),
        },
        None => match &req.type_ {
            Some(t) => (t.clone(), None),
            None => {
                return refused(Verdict::UnknownTransition {
                    transition: req.transition.clone(),
                });
            }
        },
    };
    let Some(t) = lib.type_(&tn) else {
        // a creation naming no type of the installed version, as the reads
        // answer it: only the operator's publish helps where none is
        // installed (ADR-0210 decision 6)
        if oid.is_none() {
            return refused(Verdict::UnknownType {
                type_: tn.clone(),
                remedy: Some(if lib.version == 0 {
                    Remedy::UnreachableFromHere
                } else {
                    Remedy::SelfServiceable
                }),
            });
        }
        return refused(Verdict::UnknownTransition {
            transition: req.transition.clone(),
        });
    };
    if let Some(what) = t.beyond.first() {
        return stop_not_run(what.clone());
    }
    let x = match t.transition(&req.transition) {
        Some(x) if (x.kind == Kind::Initial) == oid.is_none() => x,
        _ => {
            return refused(Verdict::UnknownTransition {
                transition: req.transition.clone(),
            });
        }
    };
    stale(world, req)?;
    // not requestable, and unavailable: the operator's creation is taken
    // only by creating the store (ADR-0126), and its retirement by nothing,
    // since it is irreversible and would leave the store with no operator,
    // reading no one's kind (ADR-0184 decision 1)
    if t.name == crate::model::OPERATOR_TYPE {
        return refused(Verdict::NotRequestable {
            parents: Vec::new(),
        });
    }
    if !x.only_via.is_empty() {
        return refused(Verdict::NotRequestable {
            parents: x.only_via.clone(),
        });
    }
    // an assertion runs from any state but a final one, an erasure at any
    if let Some(o) = world.get_if(oid.as_deref())?
        && !(match x.kind {
            Kind::Assertion => t.state(&o.state).is_some_and(|s| !s.is_final),
            Kind::Erasure => true,
            _ => takes_from(t, x, &o.state),
        })
    {
        return refused(Verdict::Unavailable {
            state: o.state.clone(),
        });
    }
    // the inputs it does not take, and those not of their type
    let unknown: Vec<String> = req
        .inputs
        .keys()
        .filter(|k| !takes(x, k))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return refused(Verdict::invalid_input(
            unknown.into_iter().map(|k| (k, InputReason::UnknownInput)),
        ));
    }
    let mut inputs: BTreeMap<String, Value> = BTreeMap::new();
    let mut wrong: Vec<(String, InputReason)> = Vec::new();
    // each entry's faults of a list an each takes, and a list past its limit
    // (ADR-0290)
    let mut faults: Vec<EntryFault> = Vec::new();
    let mut over: Option<(String, i64)> = None;
    for (k, raw) in &req.inputs {
        // an assertion's own: a state, and invariants, by name (§4.13)
        if x.kind == Kind::Assertion && (k == "to" || k == "admits") {
            match (k.as_str(), raw) {
                ("to", Json::String(s)) => {
                    inputs.insert(k.clone(), Value::Text(s.clone()));
                }
                ("admits", Json::Array(items)) if items.iter().all(Json::is_string) => {
                    let names = items
                        .iter()
                        .filter_map(|i| i.as_str().map(|s| Value::Text(s.to_string())))
                        .collect();
                    inputs.insert(k.clone(), Value::Set(names));
                }
                _ => wrong.push((k.clone(), InputReason::WrongType)),
            }
            continue;
        }
        let Some((declared, many, media)) = input_type(t, x, k) else {
            return stop_not_run(format!("the input {k}, which names no attribute of {tn}"));
        };
        // a list an each takes, read entry by entry (ADR-0290)
        if let Declared::Entries(e) = declared {
            match read_entries(raw, e, world, true)? {
                EntriesRead::Absent => {}
                EntriesRead::Read(v) => {
                    inputs.insert(k.clone(), v);
                }
                EntriesRead::Wrong(reason, at) => {
                    wrong.push((k.clone(), reason));
                    faults.extend(at);
                }
                EntriesRead::Over => {
                    over.get_or_insert((k.clone(), e.limit));
                }
            }
            continue;
        }
        match wire::decode(raw, declared, many, lib) {
            // a null is not supplied, but where the transition lists the
            // input clearable, which clears its attribute (ADR-0262)
            Ok(Value::Absent) => {
                if x.clearable_inputs.iter().any(|n| n == k) {
                    inputs.insert(k.clone(), Value::Absent);
                }
            }
            // a file of a media type its list does not take (ADR-0239)
            Ok(v) if !media_taken(media, &v) => {
                wrong.push((k.clone(), InputReason::WrongMediaType));
            }
            Ok(v) => {
                inputs.insert(k.clone(), v);
            }
            Err(e) => wrong.push((k.clone(), e.1)),
        }
    }
    if !wrong.is_empty() {
        let (inputs, reasons) = wrong.into_iter().unzip();
        return refused(Verdict::InvalidInput {
            inputs,
            reasons,
            entries: faults,
        });
    }
    // more entries than the step's limit, refused whole and never
    // truncated, once the inputs are of their types (ADR-0290 decision 4)
    if let Some((k, limit)) = over {
        return refused(Verdict::OverLimit {
            loop_: format!("each {k}"),
            bound: limit,
        });
    }
    let mut ctx = Ctx {
        work: world.clone(),
        before: world.clone(),
        who,
        requested: tn.clone(),
        occurred: req.occurred_at,
        filed_at,
        at: req.occurred_at.unwrap_or(world.now),
        answers: answers.clone(),
        flags: Vec::new(),
        failed: Vec::new(),
        raised: Vec::new(),
        observed: Vec::new(),
        checking: checking.clone(),
        causes: cause.into_iter().collect(),
        taking: Vec::new(),
        entry: None,
        merged: Vec::new(),
        wrote: BTreeMap::new(),
        index: Vec::new(),
        asserted: None,
        admits: BTreeSet::new(),
        erased: BTreeMap::new(),
        renamed: Vec::new(),
        in_group: false,
        redacted_inputs: Vec::new(),
        redacted_entries: Vec::new(),
        external: Vec::new(),
        external_removed: Vec::new(),
        cleared: Vec::new(),
        redacted_writes: Vec::new(),
        effect_read: std::cell::RefCell::new(Reading::default()),
        redacted_spans: Vec::new(),
        context: req.context.clone(),
        events: Vec::new(),
        created: BTreeSet::new(),
        read: Reading::default(),
        readings: BTreeMap::new(),
    };
    // an admission records the request's reason (ADR-0054), unless it is
    // personal, which nothing then erases (the audit's personal data S29)
    let reason = match lib.type_(&tn).and_then(|t| {
        t.transition(&req.transition)
            .map(|_| input_personal(lib, t, &req.transition, "reason"))
    }) {
        Some(true) => crate::eval::PERSONAL.to_string(),
        _ => inputs.get("reason").map(text_of).unwrap_or_default(),
    };
    let root = match take(&mut ctx, alloc, &tn, &req.transition, oid, inputs, 0) {
        Ok(root) => root,
        Err(Stop::Refused(v, mut r)) => {
            r.reads = refused_reads(&ctx)?;
            return Err(Stop::Refused(v, r));
        }
        Err(stop) => return Err(stop),
    };
    // `DESIGN.md` §6 step 7: the invariants the writes could violate, in
    // ascending id order of the object each is on (DESIGN.md §5.6,
    // ADR-0045), except a violation an admission lets stand, which is
    // discharged once the invariant holds again (ADR-0054); an assertion
    // admits what it names
    let first = ctx.events.iter().map(|e| e.position).min().unwrap_or(0);
    let mut admitted = Vec::new();
    // every failing invariant on every object, by object id, then in the
    // order the type declares them (library-api.md §4, InvariantViolated)
    let mut violated: Vec<InvariantFailure> = Vec::new();
    let mut discharged = Vec::new();
    // the requested object's type, which a uniqueness's remedy reads
    let requested_type = ctx
        .work
        .get(&root)?
        .map(|o| o.type_.clone())
        .unwrap_or_default();
    let ids = affected_by_writes(&ctx.work, &ctx.before)?;
    // the objects this request is creating, which a refusal names by no id,
    // since none exists and a later object may take it (D581)
    let mut creating = BTreeSet::new();
    // each failure's object, which its conflicting objects are read from
    let mut failing_on: Vec<(String, String)> = Vec::new();
    for id in ids {
        let Some(obj) = ctx.work.get(&id)? else {
            continue;
        };
        let existed = ctx.before.get(&id)?.is_some();
        if !existed {
            creating.insert(id.clone());
            // a creation leaving a required attribute absent, the store's
            // NOT NULL as `store.rs` declares it, a counter holding 0 from
            // its creation, refuses as an absent value assigned does, naming
            // no object, since the store's constraint would otherwise fail
            // the write (ADR-0201 decision 7)
            if let Some(t) = ctx.work.lib.type_(&obj.type_)
                && t.attributes.iter().any(|(a, spec)| {
                    !spec.optional
                        && !spec.many
                        && spec.default.is_none()
                        && obj.attr(a).is_absent()
                })
            {
                return Err(NotRun::OutOfRange(String::new()).into());
            }
        }
        // what an object's invariants read is recorded on its last event,
        // for an object the request wrote
        let last = ctx
            .events
            .iter()
            .filter(|e| e.object_id == id)
            .map(|e| e.position)
            .max();
        let reading = std::cell::RefCell::new(Reading::default());
        let failing = failing_invariants_reading(&ctx.work, obj, last.map(|_| &reading))?;
        let read = reading.into_inner();
        ctx.read.merge(read.clone());
        if let Some(position) = last {
            ctx.readings.entry(position).or_default().merge(read);
        }
        let standing = &ctx.work.parts(obj)?.admissions;
        let holding: Vec<String> = standing
            .iter()
            .filter(|n| !failing.contains(n))
            .cloned()
            .collect();
        let mut admit = Vec::new();
        let mut refusing = Vec::new();
        for n in failing {
            if standing.contains(&n) {
                continue;
            }
            // an assertion admits what it names, `<Type>.<invariant>` on that
            // type's family as a migration's `admit` does (flow-format.md
            // §4.13, D726); an erasure what it leaves violated, on that
            // object (§4.13)
            let named = (ctx.asserted.as_deref() == Some(id.as_str()) && ctx.admits.contains(&n))
                || ctx.admits.iter().any(|a| {
                    a.rsplit_once('.')
                        .is_some_and(|(t, inv)| inv == n && ctx.work.lib.is_a(&obj.type_, t))
                })
                || erasure_broke(&ctx, obj, &n);
            if named { &mut admit } else { &mut refusing }.push(n);
        }
        if !refusing.is_empty() {
            failing_on.extend(refusing.iter().map(|n| (obj.id.clone(), n.clone())));
            violated.extend(refusing.iter().map(|n| InvariantFailure {
                object_id: existed.then(|| obj.id.clone()),
                type_: obj.type_.clone(),
                invariant: n.clone(),
                remedy: invariant_remedy(
                    &ctx.work,
                    x,
                    &req.transition,
                    obj,
                    n,
                    &root,
                    &requested_type,
                ),
            }));
            continue;
        }
        if let Some(o) = ctx.work.get_mut(&id)? {
            let o = o.parts_mut()?;
            for n in holding {
                o.admissions.remove(&n);
                discharged.push((id.clone(), n, first));
            }
            for n in admit {
                o.admissions.insert(n.clone());
                admitted.push((id.clone(), n, first, reason.clone()));
            }
        }
    }
    if !violated.is_empty() {
        let remedy = violated.first().and_then(|f| f.remedy);
        // each failure's conflicting objects, the object it fails on
        // excluded (DESIGN.md §5.5)
        let mut conflicting = BTreeSet::new();
        for (id, n) in &failing_on {
            if let Some(o) = ctx.work.get(id)? {
                conflicting.extend(invariant_objects(&ctx.work, o, n)?);
            }
        }
        conflicting.retain(|id| !creating.contains(id));
        return Err(Stop::Refused(
            Verdict::InvariantViolated {
                failures: violated,
                remedy,
            },
            Box::new(Refusal {
                reads: refused_reads(&ctx)?,
                objects: in_id_order(&ctx.work, conflicting)?,
                ..Refusal::default()
            }),
        ));
    }
    // each event's read set, its own object's entry left to its order
    // (DESIGN.md §6)
    for e in &mut ctx.events {
        if let Some(r) = ctx.readings.get(&e.position) {
            e.reads = r.record(ctx.work.now, Some(&e.object_id));
        }
    }
    // the events in position order, the order they were allocated in: a
    // cause before what it caused, which names it, and an object's creation
    // before its other events (storage-schema.md §2)
    ctx.events.sort_by_key(|e| e.position);
    let mut seen = BTreeSet::new();
    let mut writes = Vec::new();
    for e in &ctx.events {
        let Some(o) = ctx.work.get(&e.object_id)? else {
            return stop_not_run(format!(
                "an event on {}, which the request did not keep",
                e.object_id
            ));
        };
        let first = seen.insert(e.object_id.clone());
        writes.push((
            o.clone(),
            first && ctx.created.contains(&e.object_id),
            e.clone(),
        ));
    }
    let mut positions: Vec<i64> = ctx.events.iter().map(|e| e.position).collect();
    positions.sort_unstable();
    let version = ctx.work.get(&root)?.map_or(0, |o| o.version);
    // a row of a creation names the object its event made
    let mut observed = std::mem::take(&mut ctx.observed);
    for a in &mut observed {
        if a.object_id.is_none() {
            a.object_id = ctx
                .events
                .iter()
                .find(|e| Some(e.position) == a.applied_position)
                .map(|e| e.object_id.clone());
        }
    }
    Ok((
        Verdict::Satisfied {
            object_id: root,
            version,
            events: positions,
            created: Vec::new(),
            flags: ctx.flags,
            replayed: false,
        },
        Some(Change {
            writes,
            index: ctx.index,
            admitted,
            discharged,
            redacted_writes: ctx.redacted_writes,
            redacted: ctx
                .erased
                .iter()
                .map(|(id, attrs)| (id.clone(), attrs.iter().cloned().collect()))
                .collect(),
            attempts: observed,
            merged: ctx.merged,
            redacted_inputs: ctx.redacted_inputs,
            redacted_entries: ctx.redacted_entries,
            external: ctx.external,
            external_removed: ctx.external_removed,
            redacted_spans: ctx.redacted_spans,
            renamed_actors: ctx.renamed,
            ..Change::default()
        }),
    ))
}

/// A list an each takes, as a request gives it (ADR-0290).
pub(crate) enum EntriesRead {
    /// `null`: not supplied, the empty list.
    Absent,
    /// The entries, each the fields it gives, as `Value::Entries`.
    Read(Value),
    /// Not a list, its reason alone; or entries at fault, the first fault's
    /// reason and each fault, by entry and then by field.
    Wrong(InputReason, Vec<EntryFault>),
    /// More entries than the step's limit, read no further.
    Over,
}

/// The entries of a list an each takes, each read as its target's inputs
/// the step does not name, as `flowrun.py`'s `entries_value` (ADR-0290
/// decision 2): a field no input of the target, one not of its type, one
/// required and left out, a reference naming no object of its type, where
/// `world` is read for it, and a text marked `not_blank` empty once trimmed,
/// are each its entry's fault; an entry that is no object is one with no
/// field. A list of more entries than the limit is read no further.
pub(crate) fn read_entries(
    raw: &Json,
    e: &crate::model::Entries,
    world: &World<'_>,
    objects: bool,
) -> Result<EntriesRead, NotRun> {
    let lib = world.lib;
    let items = match raw {
        Json::Null => return Ok(EntriesRead::Absent),
        Json::Array(items) => items,
        _ => return Ok(EntriesRead::Wrong(InputReason::WrongType, Vec::new())),
    };
    if i64::try_from(items.len()).unwrap_or(i64::MAX) > e.limit {
        return Ok(EntriesRead::Over);
    }
    let mut out = Vec::new();
    let mut faults = Vec::new();
    for (n, item) in items.iter().enumerate() {
        let Json::Object(given) = item else {
            faults.push(EntryFault {
                entry: n,
                input: None,
                reason: InputReason::WrongType,
            });
            continue;
        };
        let names: BTreeSet<&String> = given
            .keys()
            .chain(e.fields.iter().map(|(f, _)| f))
            .collect();
        let mut values = BTreeMap::new();
        for f in names {
            let fault = |reason| EntryFault {
                entry: n,
                input: Some(f.clone()),
                reason,
            };
            let Some(spec) = e.field(f) else {
                faults.push(fault(InputReason::UnknownInput));
                continue;
            };
            let v = given.get(f).unwrap_or(&Json::Null);
            if v.is_null() {
                if !spec.optional && spec.default.is_none() {
                    faults.push(fault(InputReason::Missing));
                }
                continue;
            }
            let held = match wire::decode(v, &spec.declared, spec.many, lib) {
                Ok(held) => held,
                Err(why) => {
                    faults.push(fault(why.1));
                    continue;
                }
            };
            if let (Declared::Reference(target), true) = (&spec.declared, objects) {
                let ids: Vec<&Value> = match &held {
                    Value::Set(items) => items.iter().collect(),
                    one => vec![one],
                };
                let mut fits = true;
                for i in ids {
                    fits &= match i {
                        Value::Object(id) => world.get(id)?.is_some_and(|o| {
                            target == crate::model::ANY_TYPE || lib.is_a(&o.type_, target)
                        }),
                        _ => false,
                    };
                }
                if !fits {
                    faults.push(fault(InputReason::NoSuchObject));
                    continue;
                }
            }
            if spec.not_blank && matches!(&held, Value::Text(s) if s.trim().is_empty()) {
                faults.push(fault(InputReason::Malformed));
                continue;
            }
            values.insert(f.clone(), held);
        }
        out.push(values);
    }
    Ok(match faults.first() {
        Some(first) => EntriesRead::Wrong(first.reason, faults),
        None => EntriesRead::Read(Value::Entries(out)),
    })
}

/// Whether a transition takes an input of a name.
pub(crate) fn takes(x: &Transition, k: &str) -> bool {
    (x.kind == Kind::Assertion && (k == "to" || k == "admits"))
        || x.required_inputs
            .iter()
            .chain(&x.optional_inputs)
            .any(|n| n == k)
        || x.inputs.iter().any(|(n, _)| n == k)
}

/// The type an input is declared of: the transition's own input, or the
/// attribute it writes.
fn input_type<'t>(
    t: &'t Type,
    x: &'t Transition,
    k: &str,
) -> Option<(&'t Declared, bool, &'t [String])> {
    match x.inputs.iter().find(|(n, _)| n == k) {
        Some((_, spec)) => Some((&spec.declared, spec.many, &spec.media_types)),
        None => t
            .attribute(k)
            .map(|a| (&a.declared, a.many, a.media_types.as_slice())),
    }
}

/// Whether an input is marked `not_blank`, by its own declaration or, an
/// input named after an attribute, by the attribute's (ADR-0257).
fn not_blank_input(t: &Type, x: &Transition, k: &str) -> bool {
    match x.inputs.iter().find(|(n, _)| n == k) {
        Some((_, spec)) => spec.not_blank,
        None => t.attribute(k).is_some_and(|a| a.not_blank),
    }
}

/// A value an offer is given for an input its transition takes, read as a
/// request reads it (ADR-0296 decision 4).
pub(crate) enum Given {
    /// The value; a null given a clearable input reads absent (ADR-0262).
    Value(Value),
    /// Nothing: a null given any other input, which is not supplied.
    Nothing,
    /// A list past its step's limit, which the request refuses `over_limit`
    /// and an offer leaves to it (ADR-0296 decision 8).
    Over,
    /// Why the request would refuse it `invalid_input`.
    Refused(InputReason),
}

/// An input given an offer of `t`'s transition `xn`, read as the request
/// reads it before its generated guards: decoded to its type, a file of a
/// media type its list takes, a reference naming an object of its type, and
/// a text marked `not_blank`, or a label's name, not blank once trimmed. An
/// assertion's `to` and `admits` are read as their kinds alone, since what
/// the assertion lists only the request checks (ADR-0296 decision 8).
pub(crate) fn given_input(
    world: &World<'_>,
    t: &Type,
    xn: &str,
    x: &Transition,
    k: &str,
    raw: &Json,
) -> Result<Given, NotRun> {
    let lib = world.lib;
    if x.kind == Kind::Assertion && (k == "to" || k == "admits") {
        return Ok(match (k, raw) {
            ("to", Json::String(s)) => Given::Value(Value::Text(s.clone())),
            ("admits", Json::Array(items)) if items.iter().all(Json::is_string) => {
                Given::Value(Value::Set(
                    items
                        .iter()
                        .filter_map(|i| i.as_str().map(|s| Value::Text(s.to_string())))
                        .collect(),
                ))
            }
            _ => Given::Refused(InputReason::WrongType),
        });
    }
    let Some((declared, many, media)) = input_type(t, x, k) else {
        return Err(NotRun::Unsupported(format!(
            "the input {k}, which names no attribute of {}",
            t.name
        )));
    };
    if let Declared::Entries(e) = declared {
        return Ok(match read_entries(raw, e, world, true)? {
            EntriesRead::Absent => Given::Nothing,
            EntriesRead::Read(v) => Given::Value(v),
            EntriesRead::Wrong(reason, _) => Given::Refused(reason),
            EntriesRead::Over => Given::Over,
        });
    }
    let v = match wire::decode(raw, declared, many, lib) {
        Ok(Value::Absent) if x.clearable_inputs.iter().any(|n| n == k) => {
            return Ok(Given::Value(Value::Absent));
        }
        Ok(Value::Absent) => return Ok(Given::Nothing),
        Ok(v) => v,
        Err(e) => return Ok(Given::Refused(e.1)),
    };
    if !media_taken(media, &v) {
        return Ok(Given::Refused(InputReason::WrongMediaType));
    }
    // a label's name is normalised by trimming, and refused empty
    // (ADR-0161)
    let label_name = t.name == crate::model::LABEL && xn == "record" && k == "name";
    if matches!(&v, Value::Text(s) if s.trim().is_empty())
        && (label_name || not_blank_input(t, x, k))
    {
        return Ok(Given::Refused(InputReason::Malformed));
    }
    if let Declared::Reference(target) = declared {
        let ids: Vec<&Value> = match &v {
            Value::Set(items) => items.iter().collect(),
            one => vec![one],
        };
        for i in ids {
            // a label's subject may be of any type (declaration-syntax.md §6.8)
            let fits = match i {
                Value::Object(id) => world.get(id)?.is_some_and(|o| {
                    target == crate::model::ANY_TYPE || lib.is_a(&o.type_, target)
                }),
                _ => false,
            };
            if !fits {
                return Ok(Given::Refused(InputReason::NoSuchObject));
            }
        }
    }
    Ok(Given::Value(v))
}

/// Whether a transition of the type may write a blank text into the
/// attribute: by an input of its name, or an `assign` of an input, that
/// `not_blank_input` does not refuse blank, or by an `assign` of any other
/// value. An object's attribute is written by its own type's transitions
/// alone, by its input or an `assign` to it, so where none may, the
/// attribute's `<attribute>_not_blank` decides no answer by a value an
/// object holds (ADR-0259).
pub(crate) fn may_write_blank(t: &Type, attribute: &str) -> bool {
    fn assigns(steps: &[Step], t: &Type, x: &Transition, a: &str) -> bool {
        steps.iter().any(|st| match st {
            Step::Assign { location, expr } if location == a => !matches!(
                expr,
                Expr::Path(base, n)
                    if matches!(base.as_ref(), Expr::Name(i) if i == "inputs")
                        && not_blank_input(t, x, n)
            ),
            Step::Foreach { steps, .. } => assigns(steps, t, x, a),
            _ => false,
        })
    }
    t.transitions.iter().any(|(_, x)| {
        (x.required_inputs
            .iter()
            .chain(&x.optional_inputs)
            .any(|n| n == attribute)
            && !not_blank_input(t, x, attribute))
            || assigns(&x.effect, t, x, attribute)
    })
}

/// Whether an input is always given before an effect runs: a declared
/// input neither optional nor defaulted, refused `missing` where it is left
/// out, or an attribute input the transition requires, refused by its
/// `<attribute>_provided` (`take_unwound`).
fn always_given(x: &Transition, k: &str) -> bool {
    match x.inputs.iter().find(|(n, _)| n == k) {
        Some((_, spec)) => !spec.optional && spec.default.is_none(),
        None => x.required_inputs.iter().any(|n| n == k),
    }
}

/// Whether a value of its declared kind always fits: one string, integer,
/// boolean, date, timestamp or enumeration member, which a plain read of a
/// value of that kind gives whole. A reference, a file, a decimal, money, a
/// value of several fields and a set may each refuse one, by its object,
/// its media type, its digits, its fields or its elements (ADR-0263).
fn takes_every(lib: &Library, declared: &Declared, many: bool) -> bool {
    !many
        && matches!(declared, Declared::Scalar(ty)
            if matches!(ty.as_str(), "string" | "int" | "bool" | "date" | "timestamp")
                || lib.enumerations.contains_key(ty))
}

/// Whether an input may refuse a value a call, a creation or a cascade
/// passes it read from a personal member, so that the refusal tells the
/// value: every input but an optional one, not marked `not_blank`, of a
/// kind every value fits (`takes_every`), the checker holding the passed
/// value's kind to the input's (ADR-0263 decision 2). It fails closed.
pub(crate) fn refused_by_value(lib: &Library, t: &Type, x: &Transition, k: &str) -> bool {
    if always_given(x, k) || not_blank_input(t, x, k) {
        return true;
    }
    input_type(t, x, k).is_none_or(|(declared, many, _)| !takes_every(lib, declared, many))
}

/// Whether an attribute takes every value a plain read of its kind assigns
/// it: optional, so an absent one clears it, and of a kind every value fits
/// (ADR-0263 decision 5).
pub(crate) fn takes_every_read(lib: &Library, t: &Type, a: &str) -> bool {
    t.attribute(a).is_some_and(|spec| {
        spec.optional && !spec.not_blank && takes_every(lib, &spec.declared, spec.many)
    })
}

/// Whether a transition writes the attribute from the input: the input of
/// its name, or an `assign` of it, a `foreach`'s steps included.
pub(crate) fn writes_from_input(x: &Transition, k: &str, a: &str) -> bool {
    fn assigns(steps: &[Step], k: &str, a: &str) -> bool {
        steps.iter().any(|st| match st {
            Step::Assign { location, expr } => {
                location == a
                    && matches!(expr, Expr::Path(base, n)
                        if n == k && matches!(base.as_ref(), Expr::Name(i) if i == "inputs"))
            }
            Step::Foreach { steps, .. } => assigns(steps, k, a),
            _ => false,
        })
    }
    (k == a
        && x.required_inputs
            .iter()
            .chain(&x.optional_inputs)
            .any(|n| n == a))
        || assigns(&x.effect, k, a)
}

/// Whether a transition of the type may write the attribute absent from a
/// value an object holds: by a `clear` of it, by a clearable input of it
/// (ADR-0262), or by an `assign` to it of anything but an input always
/// given, a `foreach`'s steps included; on a creation, by an `assign` of
/// anything but an input, since a creation's inputs are its caller's. No
/// other input writes an attribute absent, one sent null not being
/// supplied and a call passing no absent value, and an erasure admits the
/// invariants it breaks, so where none may, the attribute's
/// `<attribute> is not null` decides no answer by a value an object holds
/// (ADR-0261).
pub(crate) fn may_write_absent(t: &Type, attribute: &str) -> bool {
    fn writes(steps: &[Step], x: &Transition, a: &str) -> bool {
        steps.iter().any(|st| match st {
            Step::Clear(locations) => locations.iter().any(|l| l == a),
            Step::Assign { location, expr } if location == a => !matches!(
                expr,
                Expr::Path(base, n)
                    if matches!(base.as_ref(), Expr::Name(i) if i == "inputs")
                        && (x.kind == Kind::Initial || always_given(x, n))
            ),
            Step::Foreach { steps, .. } => writes(steps, x, a),
            _ => false,
        })
    }
    t.transitions.iter().any(|(_, x)| {
        writes(&x.effect, x, attribute) || x.clearable_inputs.iter().any(|n| n == attribute)
    })
}

/// Whether a value is one a list of media types takes (ADR-0239): a file
/// by its media type, a set by each of its elements, any other value as it
/// is.
pub(crate) fn media_taken(types: &[String], v: &Value) -> bool {
    match v {
        Value::File { media_type, .. } => crate::model::takes_media(types, media_type),
        Value::Set(items) => items.iter().all(|i| media_taken(types, i)),
        _ => true,
    }
}

/// The most transitions one request takes each caused by the one before,
/// past which it is not run: a transition calling itself down a reference
/// chain, which both checkers refuse and an unchecked load may hold,
/// recurses once a link and would overflow the stack past a few thousand
/// (twelfth production review). A supersession group's members are each
/// one deeper than the erasure that walks it, never one another.
pub const CALL_DEPTH: usize = 64;

/// One transition, the requested one or one it causes: its checks, its
/// guards, its outcome, its effect and its cascades, depth-first, and its
/// event (`DESIGN.md` §6). Returns the object's id.
fn take(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    tn: &str,
    xn: &str,
    oid: Option<String>,
    inputs: BTreeMap<String, Value>,
    depth: usize,
) -> Result<String, Stop> {
    // only_via holds through a call, a creation and a cascade, as for a
    // request: the transition taking this one is one it names (the audit's
    // write path R-05)
    let lib = ctx.work.lib;
    if depth > 0
        && let Some(x) = lib.type_(tn).and_then(|t| t.transition(xn))
        && !x.only_via.is_empty()
    {
        // `any`: taken by every transition of any type, where only those it
        // named could, so a module imported may say so without naming its
        // importers (issue #25, ADR-0217)
        let named = ctx.taking.last().is_some_and(|(pt, px)| {
            x.only_via.iter().any(|v| {
                v == "any"
                    || v.split_once('.')
                        .is_some_and(|(vt, vx)| vx == px && lib.is_a(pt, vt))
            })
        });
        if !named {
            return refused(Verdict::NotRequestable {
                parents: x.only_via.clone(),
            });
        }
    }
    ctx.taking.push((tn.to_string(), xn.to_string()));
    let taken = take_unwound(ctx, alloc, tn, xn, oid, inputs, depth);
    ctx.taking.pop();
    taken
}

fn take_unwound(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    tn: &str,
    xn: &str,
    oid: Option<String>,
    mut inputs: BTreeMap<String, Value>,
    depth: usize,
) -> Result<String, Stop> {
    // the entry an each makes this creation for, which its event records,
    // and no transition it causes (ADR-0290 decision 3)
    let entry = ctx.entry.take();
    if depth > CALL_DEPTH {
        return stop_not_run(format!(
            "a chain of transitions each caused by the one before, deeper than {CALL_DEPTH} ({tn}.{xn})"
        ));
    }
    let lib = ctx.work.lib;
    let Some(t) = lib.type_(tn) else {
        return stop_not_run(format!("the type {tn}"));
    };
    if let Some(what) = t.beyond.first() {
        return stop_not_run(what.clone());
    }
    let x = match t.transition(xn) {
        Some(x) if (x.kind == Kind::Initial) == oid.is_none() => x,
        _ => {
            return refused(Verdict::UnknownTransition {
                transition: xn.to_string(),
            });
        }
    };
    if x.kind == Kind::Assertion && depth > 0 {
        return stop_not_run(format!("a caused assertion ({tn}.{xn})"));
    }
    if depth > 0 {
        if let Some(o) = ctx.work.get_if(oid.as_deref())?
            && x.kind != Kind::Erasure
            && !takes_from(t, x, &o.state)
        {
            return refused(Verdict::Unavailable {
                state: o.state.clone(),
            });
        }
        let unknown: Vec<String> = inputs.keys().filter(|k| !takes(x, k)).cloned().collect();
        if !unknown.is_empty() {
            return refused(Verdict::invalid_input(
                unknown.into_iter().map(|k| (k, InputReason::UnknownInput)),
            ));
        }
    }
    // a reference names an object of its type; and a caused transition's
    // file is of a media type its list takes, as a request's was when the
    // wire decoded it (ADR-0239)
    let mut wrong = Vec::new();
    for (k, v) in &inputs {
        // a clearable input given null names nothing: it clears (ADR-0262)
        if v.is_absent() {
            continue;
        }
        if depth > 0
            && let Some((_, _, media)) = input_type(t, x, k)
            && !media_taken(media, v)
        {
            wrong.push((k.clone(), InputReason::WrongMediaType));
        }
        if let Some((Declared::Reference(target), _, _)) = input_type(t, x, k) {
            let ids: Vec<&Value> = match v {
                Value::Set(items) => items.iter().collect(),
                one => vec![one],
            };
            let mut fits = true;
            for i in &ids {
                fits &= match i {
                    // a label's subject may be of any type (declaration-syntax.md §6.8)
                    Value::Object(id) => ctx.work.get(id)?.is_some_and(|o| {
                        target == crate::model::ANY_TYPE || lib.is_a(&o.type_, target)
                    }),
                    _ => false,
                };
            }
            if !fits {
                wrong.push((k.clone(), InputReason::NoSuchObject));
            }
        }
    }
    if !wrong.is_empty() {
        return refused(Verdict::invalid_input(wrong));
    }
    let left_out: Vec<String> = x
        .required_inputs
        .iter()
        .filter(|k| !inputs.contains_key(*k))
        .filter(|k| {
            t.attribute(k)
                .is_none_or(|a| !a.optional && a.default.is_none())
        })
        .cloned()
        .collect();
    if !left_out.is_empty() {
        return refused(Verdict::invalid_input(
            left_out.into_iter().map(|k| (k, InputReason::Missing)),
        ));
    }
    let mut missing = Vec::new();
    for (k, spec) in &x.inputs {
        if inputs.contains_key(k) {
            continue;
        }
        if let Some(d) = &spec.default {
            let v = Evaluator::new(&ctx.work, Some(t), oid.as_deref())
                .with_committed(&ctx.before)
                .with_inputs(&inputs)
                .with_actor(&ctx.who)
                .eval(d)?;
            inputs.insert(k.clone(), v);
        } else if !spec.optional {
            missing.push(k.clone());
        }
    }
    if !missing.is_empty() {
        return refused(Verdict::invalid_input(
            missing.into_iter().map(|k| (k, InputReason::Missing)),
        ));
    }
    // a text marked `not_blank`, its own or its attribute's, is refused
    // empty once trimmed, as `trim` reads white space, whether a request
    // sent it, a caller passed it or a default gave it; it is written as
    // sent where it is not (ADR-0257 decisions 2 and 4)
    let blank: Vec<String> = inputs
        .iter()
        .filter(|(k, v)| {
            matches!(v, Value::Text(s) if s.trim().is_empty()) && not_blank_input(t, x, k)
        })
        .map(|(k, _)| k.clone())
        .collect();
    if !blank.is_empty() {
        return refused(Verdict::invalid_input(
            blank.into_iter().map(|k| (k, InputReason::Malformed)),
        ));
    }
    // an assertion's `to` is a state it lists, other than the one the object
    // is in, and its `admits` only invariants it may admit (§4.13)
    if x.kind == Kind::Assertion {
        let current = ctx.work.get_if(oid.as_deref())?.map(|o| o.state.clone());
        let to = match inputs.get("to") {
            Some(Value::Text(s)) if x.to.contains(s) && current.as_ref() != Some(s) => s.clone(),
            _ => {
                return refused(Verdict::invalid_input([(
                    "to".to_string(),
                    InputReason::NotAllowed,
                )]));
            }
        };
        let admits: BTreeSet<String> = match inputs.get("admits") {
            Some(Value::Set(items)) => items.iter().map(text_of).collect(),
            _ => BTreeSet::new(),
        };
        if !admits.iter().all(|a| x.may_admit.contains(a)) {
            return refused(Verdict::invalid_input([(
                "admits".to_string(),
                InputReason::NotAllowed,
            )]));
        }
        let _ = to;
        ctx.asserted = oid.clone();
        ctx.admits = admits;
    }
    // a subscription selects what the installed version declares, and its
    // durations are positive, since one naming no type, a type in another
    // case or transitions no type has would deliver nothing for good, and a
    // negative `dead_after` would be dead at once (D689, ADR-0205 decision
    // 10); checked here, not as a condition of the built-in type,
    // so the built-ins, and the fingerprint a store upgrades by, stay
    if tn == crate::model::SUBSCRIPTION && x.kind == Kind::Initial {
        let wrong = subscription_inputs(lib, &inputs);
        if !wrong.is_empty() {
            return refused(Verdict::invalid_input(wrong));
        }
    }
    // the generated guards, in the order flow-format.md §4.8 states,
    // then the transition's own. occurred_within: the requested transition's
    // bound, its backdating_limit or its kind's max_recording_delay, takes an
    // occurred time no further back than the bound and not after now; one
    // with no bound, or a correction, which keeps the corrected fact's, takes
    // none (§4.4)
    let occurred_within = || Verdict::Unsatisfied {
        clause: "occurred_within".into(),
        remedy: Some(Remedy::SelfServiceable),
    };
    if depth == 0
        && let Some(occurred) = ctx.occurred
    {
        let now = ctx.filed_at.unwrap_or(ctx.work.now);
        let within = x
            .backdating_limit
            .as_deref()
            .and_then(parse_duration)
            .is_some_and(|limit| now - limit <= occurred && occurred <= now);
        if inputs.contains_key("corrects") || !within {
            return refused(occurred_within());
        }
    }
    // and no transition the request takes precedes the current interval of
    // what it changes on its object, an attribute a correction lists, whose
    // interval it relabels and opens none, not among it (ADR-0299)
    if let Some(o) = ctx.work.get_if(oid.as_deref())? {
        let spans = &ctx.work.parts(o)?.spans;
        let mut changing: Vec<String> = lib
            .tracked(t)
            .into_iter()
            .filter(|m| !x.corrects.contains(m))
            .filter(|m| inputs.get(m).is_some_and(|v| *v != o.attr(m)))
            .collect();
        let asserted_elsewhere = x.kind == Kind::Assertion
            && !matches!(inputs.get("to"), Some(Value::Text(s)) if *s == o.state);
        if x.kind == Kind::External || asserted_elsewhere {
            changing.push("state".into());
        }
        if changing.iter().any(|m| {
            spans
                .get(m.as_str())
                .and_then(|s| s.last())
                .is_some_and(|last| ctx.at < last.entered_at)
        }) {
            return refused(occurred_within());
        }
    }
    // whole_open: a part is not moved into a whole that is finished
    if let Some(o) = ctx.work.get_if(oid.as_deref())? {
        for k in x.required_inputs.iter().chain(&x.optional_inputs) {
            let (Some(Value::Object(whole)), Some(a)) = (inputs.get(k), t.attribute(k)) else {
                continue;
            };
            let owner = match (&a.declared, &a.opposite) {
                (Declared::Reference(target), Some(back)) => lib
                    .type_(target)
                    .and_then(|tt| tt.attribute(back))
                    .is_some_and(|b| b.composite),
                _ => false,
            };
            let moved = o.attr(k) != Value::Object(whole.clone());
            let finished = ctx.work.get(whole)?.is_some_and(|w| {
                lib.type_(&w.type_)
                    .and_then(|wt| wt.state(&w.state))
                    .is_some_and(|s| s.is_final)
            });
            if owner && moved && finished {
                return refused_naming(
                    Verdict::Unsatisfied {
                        clause: "whole_open".into(),
                        remedy: Some(Remedy::SelfServiceable),
                    },
                    whole,
                );
            }
        }
    }
    // not_erased: an erased object's personal attributes are not written
    // again, by an input or by a step that assigns or adds; a clear writes
    // absence and passes (ADR-0147)
    if x.kind != Kind::Erasure
        && let Some(o) = ctx.work.get_if(oid.as_deref())?
        && ctx.work.parts(o)?.erased
    {
        // an input given a value; a clearable one given null writes
        // absence, as a `clear` does, and passes (ADR-0262, D723)
        let by_input = x
            .required_inputs
            .iter()
            .chain(&x.optional_inputs)
            .filter(|k| inputs.get(*k).is_some_and(|v| !v.is_absent()));
        // a step at any depth, a loop's among them (the audit's write path
        // R-02)
        fn written(steps: &[Step], out: &mut Vec<String>) {
            for st in steps {
                match st {
                    Step::Assign { location, .. } | Step::Add { location, .. } => {
                        out.push(location.clone());
                    }
                    Step::Foreach { steps, .. } => written(steps, out),
                    _ => {}
                }
            }
        }
        let mut by_step = Vec::new();
        written(&x.effect, &mut by_step);
        if by_input
            .cloned()
            .chain(by_step)
            .any(|a| t.attribute(&a).is_some_and(|spec| spec.personal))
        {
            return refused(Verdict::Unsatisfied {
                clause: "not_erased".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            });
        }
    }
    // a successor an input names is neither this object nor one already
    // superseded, so no supersession chain closes on itself (ADR-0144)
    for step in &x.effect {
        if let Step::Supersede(Expr::Path(base, k)) = step
            && matches!(&**base, Expr::Name(n) if n == "inputs")
            && let Some(Value::Object(successor)) = inputs.get(k)
        {
            let superseded = ctx.work.get(successor)?.is_some_and(|s| {
                lib.type_(&s.type_)
                    .and_then(|st| st.state(&s.state))
                    .is_some_and(|state| state.superseding)
            });
            if Some(successor.as_str()) == oid.as_deref() || superseded {
                return refused_naming(
                    Verdict::Unsatisfied {
                        clause: "successor_not_superseded".into(),
                        remedy: Some(Remedy::SelfServiceable),
                    },
                    successor,
                );
            }
        }
    }
    // a recording's: a correction names an observation of its subject that
    // nothing has corrected yet; a new fact is not added to a finished
    // subject, read as the request found it (declaration-syntax.md §6.8)
    // what the checks before the guards read, recorded as the guards'
    // reads are (D694)
    let checked = std::cell::RefCell::new(Reading::default());
    if t.observation_on.is_some()
        && xn == "record"
        && let Some(Value::Object(subject)) = inputs.get("subject")
    {
        if let Some(Value::Object(corrected)) = inputs.get("corrects") {
            let named = Value::Object(corrected.clone());
            if ctx.work.get(corrected)?.map(|c| c.attr("subject"))
                != Some(Value::Object(subject.clone()))
            {
                return refused(Verdict::invalid_input([(
                    "corrects".to_string(),
                    InputReason::NotAllowed,
                )]));
            }
            // the observations that correct another, of the types that can:
            // the correction already recorded, each such kind read as a
            // scan by its column, its match recorded, so its refusal
            // replays over its read set (D694)
            let mut current: Option<String> = None;
            for (kn, k) in &lib.types {
                if k.attribute("corrects").is_none() {
                    continue;
                }
                // by the column, never the kind whole (the audit's cost B10)
                let found =
                    ctx.work
                        .of_type_where(kn, None, &[("corrects".to_string(), named.clone())])?;
                let matched: Vec<&Object> = found
                    .iter()
                    .copied()
                    .filter(|other| other.attr("corrects") == named)
                    .collect();
                record_scan(Some(&checked), "corrects_current", kn, &matched);
                if current.is_none() {
                    current = matched.first().map(|other| other.id.clone());
                }
            }
            ctx.read.merge(checked.borrow().clone());
            if let Some(recorded) = current {
                return refused_naming(
                    Verdict::Unsatisfied {
                        clause: "corrects_current".into(),
                        remedy: Some(Remedy::SelfServiceable),
                    },
                    &recorded,
                );
            }
        } else if let Some(s) = ctx.before.get(subject)?
            && lib
                .type_(&s.type_)
                .and_then(|st| st.state(&s.state))
                .is_some_and(|state| state.is_final)
        {
            return refused_naming(
                Verdict::Unsatisfied {
                    clause: "subject_open".into(),
                    remedy: Some(Remedy::UnreachableFromHere),
                },
                subject,
            );
        }
        // a mirror's observations are the import's to write (ADR-0101)
        if ctx
            .work
            .get(subject)?
            .and_then(|s| lib.type_(&s.type_))
            .is_some_and(|st| st.mirror)
        {
            return refused_naming(
                Verdict::Unsatisfied {
                    clause: "subject_owned".into(),
                    remedy: Some(Remedy::UnreachableFromHere),
                },
                subject,
            );
        }
    }
    for k in &x.required_inputs {
        if !inputs.contains_key(k) {
            return refused(Verdict::Unsatisfied {
                clause: format!("{k}_provided"),
                remedy: Some(Remedy::SelfServiceable),
            });
        }
    }
    // a label's name is vocabulary, normalised to lower case and trimmed, and
    // a name empty once normalised is no name (declaration-syntax.md §6.8,
    // ADR-0161)
    if tn == crate::model::LABEL
        && xn == "record"
        && let Some(Value::Text(name)) = inputs.get_mut("name")
    {
        *name = name.trim().to_lowercase();
        if name.is_empty() {
            return refused(Verdict::invalid_input([(
                "name".to_string(),
                InputReason::Malformed,
            )]));
        }
    }
    // what the transition's guards read, each guard's under its name, after
    // what the checks before them read
    let mut read = checked.into_inner();
    // the attributes a creation takes as inputs, which its guards read as
    // supplied (ADR-0251)
    let taken: BTreeSet<String> = x
        .required_inputs
        .iter()
        .chain(&x.optional_inputs)
        .filter(|i| t.attribute(i).is_some())
        .cloned()
        .collect();
    for (g, mode) in &x.guards {
        let Some(c) = t.condition(g) else {
            return stop_not_run(format!("the guard {g}, which {tn} does not declare"));
        };
        let reading = std::cell::RefCell::new(Reading::default());
        let named = crate::eval::Named::on(oid.as_deref());
        let (ok, unanswered) = {
            let asking = Evaluator::new(&ctx.work, Some(t), oid.as_deref())
                .with_committed(&ctx.before)
                .with_inputs(&inputs);
            // a creation's guards read a member it takes as an input as the
            // value supplied, its object having none before it (ADR-0251)
            let asking = if oid.is_none() {
                asking.with_creation(&taken)
            } else {
                asking
            };
            let asking = asking
                .with_actor(&ctx.who)
                .with_reading(&reading, g)
                .with_naming(&named);
            // a check asks no evaluator: a guard left unanswered is named,
            // and decides nothing (ADR-0054)
            let asking = if ctx.checking.is_some() {
                asking
            } else {
                asking.with_answers(&ctx.answers)
            };
            (
                truth(&asking.eval(&c.expression)?)?,
                asking.unanswered.get(),
            )
        };
        let guard_read = reading.into_inner();
        ctx.read.merge(guard_read.clone());
        read.merge(guard_read.clone());
        if let Some(named) = &ctx.checking
            && unanswered
        {
            named.borrow_mut().push(if tn == ctx.requested {
                g.clone()
            } else {
                qualified(g, tn)
            });
            continue;
        }
        if ok != Some(true) {
            match mode {
                Enforce::Deny => {
                    // an evaluator that did not answer leaves the guard
                    // unknown, and the caller may try again (ADR-0138)
                    return Err(Stop::Refused(
                        Verdict::Unsatisfied {
                            clause: g.clone(),
                            remedy: if unanswered {
                                Some(Remedy::Temporal)
                            } else {
                                c.remedy
                            },
                        },
                        Box::new(Refusal {
                            unknown: ok.is_none(),
                            consulted: guard_read
                                .consulted_record(ctx.work.now)
                                .unwrap_or(Json::Null),
                            objects: in_id_order(&ctx.work, named.into_inner().objects)?,
                            ..Refusal::default()
                        }),
                    ));
                }
                Enforce::Warn => {
                    // its event names it as its transition does, the
                    // verdict qualified where another type's clause raised
                    // it (ADR-0288)
                    let flag = Flag {
                        clause: g.clone(),
                        remedy: c.remedy,
                        unknown: ok.is_none(),
                        objects: in_id_order(&ctx.work, named.into_inner().objects)?,
                    };
                    if tn != ctx.requested {
                        ctx.flags.push(Flag {
                            clause: qualified(g, tn),
                            ..flag.clone()
                        });
                    } else {
                        ctx.flags.push(flag.clone());
                    }
                    ctx.raised.push(flag);
                    ctx.failed
                        .push((g.clone(), true, c.remedy, ok.is_none(), guard_read));
                }
                // an observing clause's would-be refusal is recorded, and
                // refuses nothing (DESIGN.md §5.5)
                Enforce::Audit => {
                    ctx.failed
                        .push((g.clone(), false, c.remedy, ok.is_none(), guard_read));
                }
            }
        }
    }
    // the attributes as the transition finds them, what it changed measured
    // against them
    let before_attrs = ctx
        .work
        .get_if(oid.as_deref())?
        .map(|o| o.attrs.clone())
        .unwrap_or_default();
    // the tracked values as the transition finds them, its spans' baseline
    let before = ctx
        .work
        .get_if(oid.as_deref())?
        .map(|o| tracked_values(lib, t, o));
    // the outcome, its position allocated as it begins applying; its
    // cause is the transition taking place below it, and it is the cause of
    // every one it takes (DESIGN.md §6 step 8)
    let position = alloc.position();
    let cause = ctx.causes.last().copied();
    ctx.causes.push(position);
    let consulted = read.consulted_record(ctx.work.now);
    ctx.readings.insert(position, read);
    // the flags its event names, taken before its effect takes any other
    // transition, whose own its event names
    let raised = std::mem::take(&mut ctx.raised);
    // each flag raised, and each audit's would-be refusal, a row of the type
    // whose clause failed, linked to this event (DESIGN.md §5.5, §7)
    for (clause, flagged, remedy, unknown, clause_read) in std::mem::take(&mut ctx.failed) {
        ctx.observed.push(crate::store::Attempt {
            at: ctx.work.now,
            actor_id: ctx.who.id.clone(),
            actor_kind: ctx.who.kind.clone(),
            principal: ctx.who.principal.clone(),
            type_: Some(tn.to_string()),
            object_id: oid.clone(),
            transition: Some(xn.to_string()),
            verdict: "unsatisfied".into(),
            clause: Some(clause),
            remedy: remedy.map_or_else(String::new, |r| r.text().to_string()),
            unknown,
            enforced: false,
            flagged,
            applied_position: Some(position),
            context: ctx.context.clone(),
            request_values: Json::Null,
            withheld: Vec::new(),
            declaration_version: lib.version,
            // an observing clause's would-be refusal carries what it read
            // and consulted (ADR-0088 §3)
            reads: clause_read.record(ctx.work.now, None),
            consulted: clause_read
                .consulted_record(ctx.work.now)
                .unwrap_or(Json::Null),
            txn: 0,
            call: Json::Null,
            proposal: None,
            batch_index: None,
        });
    }
    alloc.txn();
    let (mut o, from_state) = match ctx.work.get_if(oid.as_deref())? {
        // the object as it stands, the rest of its record read, which the
        // transition extends
        Some(o) => {
            ctx.work.parts(o)?;
            (o.clone(), Some(o.state.clone()))
        }
        None => {
            let Some(to) = x.to.first() else {
                return stop_not_run(format!("an initial transition with no target ({tn}.{xn})"));
            };
            let id = alloc.object_id(tn);
            let mut o = Object {
                id: id.clone(),
                type_: tn.to_string(),
                state: to.clone(),
                version: 0,
                attrs: BTreeMap::new(),
                created_at: ctx.at,
                created_by_kind: ctx.who.kind.clone(),
                order: ctx.work.next_order()?,
                superseded_by: None,
                parts: crate::world::Parts::default().held(),
                created_dated: true,
                recorded_from: ctx.at,
                state_source: None,
            };
            for (a, spec) in &t.attributes {
                // a set is never absent: created empty unless given, a derived
                // end excepted, which its opposite computes (flow-format.md §4.3)
                if spec.stored_set() {
                    o.attrs.insert(a.clone(), Value::Set(Vec::new()));
                } else if matches!(&spec.declared, Declared::Scalar(s) if s == "counter") {
                    o.attrs.insert(a.clone(), Value::Int(0));
                }
            }
            ctx.work.insert(o.clone())?;
            for (a, spec) in &t.attributes {
                if let Some(d) = &spec.default {
                    let v = Evaluator::new(&ctx.work, Some(t), Some(&id))
                        .with_committed(&ctx.before)
                        .with_inputs(&inputs)
                        .with_actor(&ctx.who)
                        .eval(d)?;
                    if !v.is_absent() {
                        o.attrs.insert(a.clone(), at_declared_scale(t, a, v, &id)?);
                    }
                }
            }
            ctx.created.insert(id);
            (o, None)
        }
    };
    if x.kind == Kind::External
        && let Some(to) = x.to.first()
    {
        o.state = to.clone();
    }
    // an erasure makes every personal attribute absent, a personal set
    // empty, and its values leave the interval index (DESIGN.md §8)
    if x.kind == Kind::Erasure {
        let mut erased = BTreeSet::new();
        // an actor's identity, which the store keeps beside the actor's
        // object, its events' actor among it, taken before it is cleared
        // (sixth production review ERASED-IDENTITY, ADR-0192 decision 4)
        let identity = t.actor_identity().and_then(|(a, _)| match o.attrs.get(a) {
            Some(Value::Text(v)) => Some((a.to_string(), v.clone())),
            _ => None,
        });
        // personal under the installed version, or under the version of
        // the event or migration that last wrote it, an attribute a later
        // version no longer marks keeping what it was written as (ADR-0146
        // decision 2)
        // the events the erasure and its walks read, each by the log's
        // indexes, this request's own among them, never the whole log, which
        // would be read under the writer (ADR-0162 step 1, fourth production
        // review)
        let writes = o.held_parts()?.writes.clone();
        // its own events, each judged under the type it was of then, which
        // a move changed (ADR-0229 decision 3)
        let own: Vec<Event> = ctx.work.events_of(&o.id)?;
        let then = |version: i64| type_then(&own, &o.type_, version);
        for (a, spec) in &t.attributes {
            if !o.attrs.contains_key(a) {
                continue;
            }
            let personal = spec.personal
                || match declared_under(
                    &ctx.work,
                    &own,
                    writes.get(a.as_str()).copied(),
                    &o.type_,
                    a,
                )? {
                    Some(version) => ctx.work.personal_under(version, &then(version), a),
                    None => false,
                };
            if !personal {
                continue;
            }
            if spec.stored_set() {
                o.attrs.insert(a.clone(), Value::Set(Vec::new()));
            } else {
                o.attrs.remove(a);
            }
            erased.insert(a.clone());
        }
        // each span personal under the installed version or the version it
        // was written under
        let (id, type_) = (o.id.clone(), o.type_.clone());
        for (a, spans) in o.parts_mut()?.spans.iter_mut() {
            let now_personal = t.attribute(a).is_some_and(|spec| spec.personal);
            for sp in spans {
                if now_personal
                    || ctx.work.personal_under(
                        sp.declaration_version,
                        &type_then(&own, &type_, sp.declaration_version),
                        a,
                    )
                {
                    sp.value = Value::Absent;
                    // written by the store, which writes only the spans an
                    // event opens or closes, as the walk down's are
                    ctx.redacted_spans
                        .push((id.clone(), a.to_string(), sp.entered_position));
                }
            }
        }
        o.parts_mut()?.erased = true;
        let redacted_since = ctx.redacted_inputs.len();
        let entries_since = ctx.redacted_entries.len();
        // what the erased object holds that is personal, the source of
        // every value the walks follow
        let own_versions: BTreeSet<i64> = own.iter().map(|e| e.declaration_version).collect();
        let holding: BTreeSet<String> = t
            .attributes
            .iter()
            .filter(|(a, spec)| {
                spec.personal
                    || own_versions.iter().any(|v| {
                        ctx.work
                            .personal_under(*v, &type_then(&own, &o.type_, *v), a)
                    })
            })
            .map(|(a, _)| a.clone())
            .collect();
        // each input personal under the transition its event recorded,
        // redacted there alone, since an input personal in one transition
        // may not be in another (storage-schema.md §9 step 8)
        for e in &own {
            // the transition as the version its event was written under
            // declared it (storage-schema.md §9 step 2, per version)
            let was = type_then(&own, &o.type_, e.declaration_version);
            let tv = ctx.work.type_at(e.declaration_version, &was).unwrap_or(t);
            // what it wrote that was personal as the version it was written
            // under declared it, an attribute a later version dropped,
            // retyped or left behind in a move among it, which the erased
            // attributes, the installed version's, do not name (ADR-0209
            // decision 2); a migration's under the version it installed
            let under = written_under(e);
            let then = type_then(&own, &o.type_, under);
            let declared = ctx.work.type_at(under, &then).unwrap_or(t);
            // and what the installed version marks personal, named as a
            // later version's rename found it, which the erased attributes'
            // installed names do not reach (ADR-0146 decision 2): each such
            // name, and the installed one, which the walk down reads
            let renamed: BTreeMap<String, String> = t
                .attributes
                .iter()
                .filter(|(_, spec)| spec.personal)
                .map(|(a, _)| (ctx.work.named_under(under, &then, a), a.clone()))
                .filter(|(k, a)| k != a)
                .collect();
            // each value it wrote, and each a correction recorded replacing
            // and writing, which go with it
            let held: BTreeSet<&String> = e.payload["wrote"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, v)| !v.is_null())
                .map(|(n, _)| n)
                .chain(
                    e.payload["corrected"]
                        .as_object()
                        .into_iter()
                        .flatten()
                        .map(|(n, _)| n),
                )
                .collect();
            for name in held {
                if !erased.contains(name)
                    && (renamed.contains_key(name)
                        || declared.attribute(name).is_some_and(|a| a.personal))
                {
                    ctx.redacted_writes.push((e.position, name.clone()));
                }
            }
            let Some(ex) = tv
                .transition(&e.transition)
                .or_else(|| t.transition(&e.transition))
            else {
                continue;
            };
            let mut tainted = BTreeSet::new();
            // personal by the event's own transition, what the walk follows;
            // and one passed into another object's personal attribute,
            // redacted on the caller's own event and followed no further,
            // the value it reached being that object's to erase (ADR-0210
            // decision 4)
            let lib = ctx.work.lib;
            if let Some(recorded) = e.payload["inputs"].as_object() {
                for name in recorded.keys() {
                    // a list an each takes: each personal field of each entry,
                    // as the version its event was written under or the
                    // installed one declares it, the list itself kept
                    // (ADR-0290 decision 3)
                    match entry_fields_personal(
                        ctx.work.library_at(e.declaration_version),
                        tv.transition(&e.transition),
                        lib,
                        t,
                        &e.transition,
                        name,
                        &recorded[name],
                    ) {
                        EntryRedaction::Fields(fields) => {
                            for (n, f) in fields {
                                ctx.redacted_entries.push((e.position, name.clone(), n, f));
                            }
                            continue;
                        }
                        EntryRedaction::Whole => {
                            ctx.redacted_inputs.push((e.position, name.clone()));
                            continue;
                        }
                        EntryRedaction::Input => {}
                    }
                    if personal_by_own(tv, ex, name)
                        || tv.attribute(name).is_some_and(|a| a.personal)
                        || personal_by_own(t, ex, name)
                        || t.attribute(name).is_some_and(|a| a.personal)
                        || renamed.contains_key(name)
                    {
                        ctx.redacted_inputs.push((e.position, name.clone()));
                        tainted.insert(name.clone());
                    } else if input_personal_then(
                        ctx.work.library_at(e.declaration_version),
                        tv,
                        lib,
                        &e.transition,
                        name,
                    ) || input_personal(lib, t, &e.transition, name)
                    {
                        ctx.redacted_inputs.push((e.position, name.clone()));
                    }
                }
            }
            // and what flowed down from it into other objects (§9 step 12),
            // its step read as its version declared it, so what it holds is
            // named as that version named it
            let held_then: BTreeSet<String> = holding
                .iter()
                .map(|a| ctx.work.named_under(e.declaration_version, &was, a))
                .collect();
            let mut taint = Taint::default();
            walk_down(&ctx.work, &mut taint, e, &tainted, &held_then)?;
            // and the callers that passed one on (§9 step 3)
            caller_taint(&ctx.work, &mut taint, e, tainted)?;
            ctx.taken(taint);
        }
        // every other object whose value it redacted gets an event
        // (DESIGN.md §8)
        redact_others(ctx, alloc, &o.id, redacted_since, entries_since)?;
        if let Some((a, v)) = identity
            && erased.contains(&a)
        {
            ctx.renamed.push((v, o.id.clone()));
        }
        ctx.erased.entry(o.id.clone()).or_default().extend(erased);
        invalidate_proposals(ctx, alloc, &o.id)?;
    }
    // an assertion puts the object into the state the request names
    if x.kind == Kind::Assertion
        && let Some(Value::Text(to)) = inputs.get("to")
    {
        o.state = to.clone();
    }
    for k in x.required_inputs.iter().chain(&x.optional_inputs) {
        match inputs.get(k) {
            // a clearable input given as null clears its attribute, as
            // `clear` does, a write the event records (ADR-0262)
            Some(Value::Absent) => {
                o.attrs.remove(k);
            }
            Some(v) => {
                o.attrs
                    .insert(k.clone(), at_declared_scale(t, k, v.clone(), &o.id)?);
            }
            None => {}
        }
    }
    // the event records every input the transition took, those that write
    // an attribute and its declared ones alike, personal ones until an
    // erasure redacts them (storage-schema.md §4, §9 step 8)
    let written: serde_json::Map<String, Json> = inputs
        .iter()
        .map(|(k, v)| (k.clone(), wire::encode(v)))
        .collect();
    let id = o.id.clone();
    ctx.wrote.insert(
        id.clone(),
        x.required_inputs
            .iter()
            .chain(&x.optional_inputs)
            .filter(|k| inputs.contains_key(*k))
            .cloned()
            .collect(),
    );
    if from_state.is_none() {
        mint(&mut ctx.work, alloc, t, &mut o)?;
    }
    // a recording is dated as it is recorded; a correction keeps the
    // occurred time of the fact it replaces (ADR-0146)
    if t.observation_on.is_some() && xn == "record" {
        let now = ctx.work.now;
        o.attrs.insert("recorded_at".into(), Value::Timestamp(now));
        let occurred = match inputs.get("corrects") {
            Some(Value::Object(c)) => ctx
                .work
                .get(c)?
                .map_or(Value::Timestamp(now), |c| c.attr("occurred_at")),
            _ => Value::Timestamp(ctx.at),
        };
        o.attrs.insert("occurred_at".into(), occurred);
        // a label holds its subject's state when it was applied (DESIGN.md
        // §5.11); a label is requested, never created by an outcome, so
        // nothing has changed the subject in the request before it
        if tn == crate::model::LABEL
            && let Some(Value::Object(subject)) = inputs.get("subject")
            && let Some(s) = ctx.work.get(subject)?
        {
            o.attrs
                .insert("subject_state".into(), Value::Text(s.state.clone()));
        }
    }
    ctx.work.insert(o)?;
    // the effect, then the cascades to the parts, then the followers,
    // depth-first (ADR-0038, ADR-0292 decision 7)
    effects(
        ctx,
        alloc,
        t,
        &id,
        &x.effect,
        &inputs,
        &BTreeMap::new(),
        depth,
        position,
    )?;
    cascades(ctx, alloc, t, xn, &id, &inputs, depth)?;
    // then the objects following it, as its parts are driven (ADR-0292)
    follows(ctx, alloc, t, xn, &id, &inputs, depth)?;
    // whole_open after the effect as well: a part an effect moved, or a
    // creation placed, into a whole already finished (the audit's write path
    // R-03)
    for (a, spec) in &t.attributes {
        let (Declared::Reference(target), Some(back)) = (&spec.declared, &spec.opposite) else {
            continue;
        };
        if !lib
            .type_(target)
            .and_then(|tt| tt.attribute(back))
            .is_some_and(|b| b.composite)
        {
            continue;
        }
        let Some(Value::Object(whole)) = ctx.work.get(&id)?.map(|o| o.attr(a)) else {
            continue;
        };
        let was = ctx.before.get(&id)?.map(|o| o.attr(a));
        if was == Some(Value::Object(whole.clone())) {
            continue;
        }
        let finished = ctx.before.get(&whole)?.is_some_and(|w| {
            lib.type_(&w.type_)
                .and_then(|wt| wt.state(&w.state))
                .is_some_and(|st| st.is_final)
        });
        if finished {
            return refused_naming(
                Verdict::Unsatisfied {
                    clause: "whole_open".into(),
                    remedy: Some(Remedy::SelfServiceable),
                },
                &whole,
            );
        }
    }
    // identity_unchanged: an actor's identity is written only at its
    // creation, since the record names actors by it (the audit's write path
    // I-01, ADR-0205 decision 5); an erasure renames it, as the record does
    if x.kind != Kind::Erasure
        && let Some((attr, _)) = t.actor_identity()
        && let Some(was) = ctx.before.get(&id)?
        && ctx
            .work
            .get(&id)?
            .is_some_and(|now| now.attr(attr) != was.attr(attr))
    {
        return refused_naming(
            Verdict::Unsatisfied {
                clause: "identity_unchanged".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            },
            &id,
        );
    }
    // an erasure reaches its observations through each one's forget, then
    // every member of its supersession chain, after its own steps and
    // cascades (DESIGN.md §8, ADR-0087, ADR-0147)
    if x.kind == Kind::Erasure {
        forget_observations(ctx, alloc, t, &id, &inputs, depth)?;
        erase_chain(ctx, alloc, &id, &inputs, depth)?;
    }
    // the event, recorded as the transition ends, with the spans it opens
    let imported = if x.corrects.is_empty() {
        BTreeSet::new()
    } else {
        ctx.work.imported()?.clone()
    };
    let Some(o) = ctx.work.get_mut(&id)? else {
        return stop_not_run(format!("the object {id}, which its own effect removed"));
    };
    // a correction replaces the wrong value for the span it was held,
    // explicitly: a tracked member's current interval is relabelled, and
    // opens no interval of its own, so its spans see no change; its event
    // names each attribute, the value it replaces, the new value and the
    // span it corrects (declaration-syntax.md §6.4)
    let mut before = before;
    let mut corrections = serde_json::Map::new();
    let tracked = lib.tracked(t);
    for m in &x.corrects {
        let value = o.attr(m);
        let was = before_attrs.get(m).cloned().unwrap_or(Value::Absent);
        let mut span = Json::Null;
        if was != value
            && tracked.contains(m)
            && let Some((since, gone)) =
                correct_span(lib, t, o.parts_mut()?, m, &value, position, &imported)
        {
            span = json!(since);
            if let Some((p, at)) = gone {
                ctx.merged.push((id.clone(), m.clone(), p, at, position));
            }
            if let Some(b) = before.as_mut() {
                for (_, v) in b.iter_mut().filter(|(n, _)| n == m) {
                    *v = value.clone();
                }
            }
        }
        corrections.insert(
            m.clone(),
            json!({ "replaced": wire::encode(&was), "value": wire::encode(&value), "span": span }),
        );
    }
    if !record_spans(lib, t, o, before.as_ref(), position, ctx.at, &ctx.who)? {
        // what an effect changed, which no guard could see, precedes its
        // current interval
        return refused(occurred_within());
    }
    o.version += 1;
    // what it wrote, by an input or an effect or by changing a value, in the
    // write index; a part's transition writes its whole's part relationship,
    // and a recording its subject's collection (storage-schema.md §2)
    let mut touched = ctx.wrote.remove(&id).unwrap_or_default();
    for (a, v) in &o.attrs {
        if before_attrs.get(a) != Some(v) {
            touched.insert(a.clone());
        }
    }
    touched.extend(
        before_attrs
            .keys()
            .filter(|a| !o.attrs.contains_key(*a))
            .cloned(),
    );
    let mut index: Vec<(String, String)> = touched.into_iter().map(|a| (id.clone(), a)).collect();
    for (a, spec) in &t.attributes {
        if let (Declared::Reference(target), Some(back), Value::Object(whole)) =
            (&spec.declared, &spec.opposite, o.attr(a))
            && lib
                .type_(target)
                .and_then(|tt| tt.attribute(back))
                .is_some_and(|b| b.composite)
        {
            index.push((whole, back.clone()));
        }
    }
    if t.observation_on.is_some()
        && xn == "record"
        && let Value::Object(subject) = o.attr("subject")
        && let Some(st) = ctx.work.get(&subject)?.and_then(|s| lib.type_(&s.type_))
    {
        for (collection, kind) in &st.observations {
            if *kind == t.name {
                index.push((subject.clone(), collection.clone()));
            }
        }
        if t.name == crate::model::LABEL {
            index.push((subject.clone(), "labels".into()));
        }
    }
    for (object, attribute) in index {
        if let Some(target) = ctx.work.get_mut(&object)? {
            target
                .parts_mut()?
                .writes
                .insert(attribute.as_str().into(), position);
        }
        ctx.index.push((object, attribute, position));
    }
    // what it wrote, which a fold of the log reproduces the row by (ADR-0209
    // decision 1)
    let wrote = ctx.work.wrote(&id)?;
    let Some(o) = ctx.work.get(&id)? else {
        return stop_not_run(format!("the object {id}, which its own effect removed"));
    };
    // an external identifier it wrote: `lookup` finds the object by the new
    // value, and no longer by the old (declaration-syntax.md §4, DESIGN.md §10)
    for (a, spec) in &t.attributes {
        let Some(source) = &spec.external else {
            continue;
        };
        let was = before_attrs.get(a).cloned().unwrap_or(Value::Absent);
        let now = o.attr(a);
        if was == now {
            continue;
        }
        if let Some(v) = external_text(&was) {
            ctx.external_removed.push((source.clone(), v, id.clone()));
        }
        if let Some(v) = external_text(&now) {
            ctx.external
                .push((source.clone(), v, id.clone(), a.clone()));
        }
    }
    let mut event = Event {
        position,
        retries: 0,
        batch: None,
        object_id: id.clone(),
        object_seq: o.version,
        transition: xn.to_string(),
        from_state: from_state.clone(),
        to_state: o.state.clone(),
        changes_state: from_state.as_deref() != Some(o.state.as_str()),
        source: match x.kind {
            Kind::Assertion => "asserted",
            Kind::Erasure => "erased",
            _ if !x.corrects.is_empty() => "corrected",
            _ => "observed",
        }
        .into(),
        actor_id: ctx.who.id.clone(),
        actor_kind: ctx.who.kind.clone(),
        principal: ctx.who.principal.clone(),
        cause,
        declaration_version: ctx.work.lib.version,
        recorded_at: ctx.work.now,
        occurred_at: Some(ctx.at),
        context: ctx.context.clone(),
        imported: false,
        // an erasure names what it erased, and never the values
        payload: if x.kind == Kind::Erasure {
            {
                let mut p = json!({ "erased": ctx.erased.get(&id).cloned().unwrap_or_default() });
                // and how many legacy entries it redacted (§9 step 6, ADR-0078)
                let entries = ctx.work.legacy_of(&id)?.len();
                if entries > 0 {
                    p["legacy_entries"] = json!(entries);
                }
                crate::world::with_wrote(p, wrote)
            }
        } else {
            let mut p = crate::world::with_wrote(json!({ "inputs": written }), wrote);
            if !corrections.is_empty() {
                p["corrected"] = Json::Object(corrections);
            }
            // the entry an each made it for, counted from 0, by which an
            // erasure finds the entry in its act's event (ADR-0290 decision 3)
            if let Some(n) = entry {
                p["entry"] = json!(n);
            }
            // an override's reason, by which overrides are counted, and a
            // correction's, unless the reason is personal (flow-format.md
            // §4.8, declaration-syntax.md §6.4)
            if (x.kind == Kind::Assertion || !x.corrects.is_empty())
                && !input_personal(ctx.work.lib, t, xn, "reason")
                && let Some(r) = inputs.get("reason")
            {
                p["reason"] = wire::encode(r);
            }
            // what its guards consulted, by guard and reference (ADR-0158)
            if let Some(c) = consulted {
                p["consulted"] = c;
            }
            p
        },
        reads: json!({}),
    };
    // each flag its transition raised, in the shape a verdict tells a
    // flag, so which warning it passed outlives the prune of its attempt
    // rows (DESIGN.md §5.5, ADR-0288); none where it raised none
    if !raised.is_empty() {
        event.payload["flags"] = raised.iter().map(Flag::record).collect();
    }
    ctx.work.appended.push(event.clone());
    ctx.events.push(event);
    ctx.causes.pop();
    Ok(id)
}

/// An external identifier's value as `of_external_id` keeps it: text, or a
/// number written out; none where it is absent.
pub(crate) fn external_text(v: &Value) -> Option<String> {
    match v {
        Value::Absent => None,
        Value::Text(t) => Some(t.clone()),
        other => Some(match wire::encode(other) {
            Json::String(s) => s,
            j => j.to_string(),
        }),
    }
}

/// What an erasure's walks along the log redact and clear, which a publish
/// redacting a newly personal value walks too (`storage-schema.md` §9 steps
/// 3 and 12, ADR-0299): each event's input, entry's field and write, by its
/// position, and each object's attribute still holding what flowed in.
#[derive(Default)]
pub(crate) struct Taint {
    pub(crate) inputs: Vec<(i64, String)>,
    pub(crate) entries: Vec<(i64, String, usize, String)>,
    pub(crate) writes: Vec<(i64, String)>,
    pub(crate) cleared: Vec<(String, String, i64)>,
}

impl Ctx<'_> {
    /// What an erasure's walks found, redacted and cleared with the
    /// request.
    fn taken(&mut self, taint: Taint) {
        self.redacted_inputs.extend(taint.inputs);
        self.redacted_entries.extend(taint.entries);
        self.redacted_writes.extend(taint.writes);
        self.cleared.extend(taint.cleared);
    }
}

/// The callers that passed a personal value on (`storage-schema.md` §9 step
/// 3): up an event's cause chain, each caller's inputs that the step taking
/// the event's transition mapped into one of its tainted inputs, redacted in
/// the caller's event and tainted in turn, until a level passes none on. A
/// call's step is matched by the transition it takes, its target's type not
/// inferred, so two calls of one transition name on different types taint
/// both, which redacts more and never less; each step read as the version
/// its caller's event was written under declared it.
pub(crate) fn caller_taint(
    work: &World<'_>,
    out: &mut Taint,
    from: &Event,
    mut tainted: BTreeSet<String>,
) -> Result<(), NotRun> {
    let mut callee = from.clone();
    while !tainted.is_empty() {
        let Some(caller) = (match callee.cause {
            Some(c) => work.event_at(c)?,
            None => None,
        }) else {
            break;
        };
        let Some(co) = work.get(&caller.object_id)? else {
            break;
        };
        let version = written_under(&caller);
        let lib = work.library_at(version);
        let Some((ct, cx)) = lib
            .type_(&object_type_then(work, co, version)?)
            .and_then(|t| t.transition(&caller.transition).map(|x| (t, x)))
        else {
            break;
        };
        let callee_type = match work.get(&callee.object_id)? {
            Some(o) => Some(object_type_then(work, o, written_under(&callee))?),
            None => None,
        };
        let mut passed = BTreeSet::new();
        for tk in taking(
            lib,
            ct,
            &caller.transition,
            cx,
            &callee.transition,
            callee_type.as_deref(),
        ) {
            if tainted.contains(tk.input) {
                for e in tk.exprs {
                    e.inputs_read(&mut passed);
                }
            }
        }
        let recorded = caller.payload["inputs"].as_object();
        for n in &passed {
            if recorded.is_some_and(|r| r.contains_key(n)) {
                out.inputs.push((caller.position, n.clone()));
            }
        }
        // an entry's field the callee took from the entry an each made it
        // for, held in the caller's list, which the caller had from its
        // request and passed no further (ADR-0290 decision 3)
        if let (Some(n), Some(t)) = (callee.payload["entry"].as_u64(), callee_type.as_deref())
            && let Some((list, named)) = each_taking(lib, &cx.effect, &callee.transition, t)
            && let Some(entry) = caller.payload["inputs"][list.as_str()]
                .get(usize::try_from(n).unwrap_or(usize::MAX))
                .and_then(Json::as_object)
        {
            for f in &tainted {
                if !named.contains(f) && entry.contains_key(f) {
                    out.entries.push((
                        caller.position,
                        list.clone(),
                        usize::try_from(n).unwrap_or(usize::MAX),
                        f.clone(),
                    ));
                }
            }
        }
        tainted = passed;
        callee = caller;
    }
    Ok(())
}

/// What flowed down from an erased value (`storage-schema.md` §9 step 12,
/// ADR-0160): each event the given one caused on another object, the inputs
/// its step filled from what carries the erased value, the event's tainted
/// inputs or an attribute holding it, redacted in the caused event, marked
/// personal or not, since a copy there is none of the limits `DESIGN.md` §8
/// lists; each personal attribute such an input writes cleared on the object
/// while the object still holds what flowed in, its last write being that
/// event; and so on down.
pub(crate) fn walk_down(
    work: &World<'_>,
    out: &mut Taint,
    from: &Event,
    tainted: &BTreeSet<String>,
    holding: &BTreeSet<String>,
) -> Result<(), NotRun> {
    // the step as the version its event was written under declared it, of
    // the type its object was then, which a later version may have changed
    // or removed, or a move left behind under another name; its inputs and
    // the attributes it read named as that version named them
    let version = written_under(from);
    let Some(fo) = work.get(&from.object_id)? else {
        return Ok(());
    };
    let lib = work.library_at(version);
    let Some((ft, fx)) = lib
        .type_(&object_type_then(work, fo, version)?)
        .and_then(|t| t.transition(&from.transition).map(|x| (t, x)))
    else {
        return Ok(());
    };
    let caused: Vec<Event> = work
        .caused_by(from.position)?
        .into_iter()
        .filter(|f| f.object_id != from.object_id)
        .collect();
    for f in caused {
        let Some(p) = work.get(&f.object_id)? else {
            continue;
        };
        work.parts(p)?;
        let p = p.clone();
        let under = written_under(&f);
        let then = object_type_then(work, &p, under)?;
        let Some(pt) = work.type_at(under, &then) else {
            continue;
        };
        let Some(px) = pt.transition(&f.transition) else {
            continue;
        };
        let mut passed = BTreeSet::new();
        for tk in taking(lib, ft, &from.transition, fx, &f.transition, Some(&then)) {
            let carried = tk.exprs.iter().any(|e| match tk.through {
                None => carries(e, tainted, holding),
                Some(r) => carries_through(e, r, tainted, holding),
            });
            if carried {
                passed.insert(tk.input.clone());
            }
        }
        // each attribute the installed version declares, by the name `under`
        // gave it, so the row and the write index, which hold installed
        // names, are read by what the step wrote
        let installed: BTreeMap<String, String> = work
            .lib
            .type_(&p.type_)
            .into_iter()
            .flat_map(|t| t.attributes.iter())
            .map(|(a, _)| (work.named_under(under, &then, a), a.clone()))
            .collect();
        let recorded = f.payload["inputs"].as_object();
        let mut next_inputs = BTreeSet::new();
        let mut next_holding = BTreeSet::new();
        for n in &passed {
            if recorded.is_some_and(|r| r.contains_key(n)) {
                out.inputs.push((f.position, n.clone()));
            }
            next_inputs.insert(n.clone());
            for a in attributes_written(pt, px, n) {
                if !pt.attribute(&a).is_some_and(|s| s.personal) {
                    continue;
                }
                // the copy the event recorded, under the name it wrote,
                // which a later version may have renamed or dropped
                // (ADR-0209 decision 2)
                if f.payload["wrote"].get(&a).is_some_and(|v| !v.is_null()) {
                    out.writes.push((f.position, a.clone()));
                }
                if let Some(now) = installed.get(&a)
                    && p.held_parts()?.writes.get(now.as_str()) == Some(&f.position)
                {
                    out.cleared.push((p.id.clone(), now.clone(), f.position));
                }
                next_holding.insert(a);
            }
        }
        if !next_inputs.is_empty() {
            walk_down(work, out, &f, &next_inputs, &next_holding)?;
        }
    }
    Ok(())
}

/// Whether an expression carries a tainted value: it reads a tainted input,
/// or an attribute holding one, bare or through `this`.
fn carries(e: &Expr, inputs: &BTreeSet<String>, attributes: &BTreeSet<String>) -> bool {
    let mut read = BTreeSet::new();
    e.inputs_read(&mut read);
    read.iter().any(|n| inputs.contains(n)) || reads_attribute(e, attributes)
}

fn reads_attribute(e: &Expr, attributes: &BTreeSet<String>) -> bool {
    match e {
        Expr::Name(n) => attributes.contains(n),
        Expr::Path(b, m) if matches!(b.as_ref(), Expr::Name(t) if t == "this") => {
            attributes.contains(m)
        }
        _ => e
            .children()
            .into_iter()
            .any(|c| reads_attribute(c, attributes)),
    }
}

/// Whether a follows clause's argument, read over the follower, carries a
/// tainted value: it reads a tainted input of the transition it follows, or
/// an attribute holding one of the object it follows, through the
/// reference `r`, bare or through `this` (ADR-0292 decision 6).
fn carries_through(
    e: &Expr,
    r: &str,
    inputs: &BTreeSet<String>,
    attributes: &BTreeSet<String>,
) -> bool {
    let mut read = BTreeSet::new();
    e.inputs_read(&mut read);
    read.iter().any(|n| inputs.contains(n)) || reads_through(e, r, attributes)
}

fn reads_through(e: &Expr, r: &str, attributes: &BTreeSet<String>) -> bool {
    match e {
        Expr::Path(b, m)
            if attributes.contains(m)
                && match b.as_ref() {
                    Expr::Name(n) => n == r,
                    Expr::Path(t, n) => {
                        n == r && matches!(t.as_ref(), Expr::Name(x) if x == "this")
                    }
                    _ => false,
                } =>
        {
            true
        }
        _ => e
            .children()
            .into_iter()
            .any(|c| reads_through(c, r, attributes)),
    }
}

/// The attributes an input writes: itself where it is an attribute's input,
/// and each location an effect step assigns or adds it to.
fn attributes_written(t: &Type, x: &Transition, input: &str) -> BTreeSet<String> {
    fn walk(steps: &[Step], input: &str, out: &mut BTreeSet<String>) {
        for st in steps {
            match st {
                Step::Assign { location, expr } | Step::Add { location, expr } => {
                    let mut read = BTreeSet::new();
                    expr.inputs_read(&mut read);
                    if read.contains(input) {
                        out.insert(location.clone());
                    }
                }
                Step::Foreach { steps, .. } => walk(steps, input, out),
                _ => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    if x.required_inputs
        .iter()
        .chain(&x.optional_inputs)
        .any(|k| k == input)
        && t.attribute(input).is_some()
    {
        out.insert(input.to_string());
    }
    walk(&x.effect, input, &mut out);
    out
}

/// A `redact` event on every object other than the erased one whose value
/// the erasure redacted, an attribute it held or a value in a past event
/// (`DESIGN.md` §7, §8, ADR-0147): source `erased`, caused by the erasure's
/// event, naming what it redacted and never the values; the object's version
/// advances, and the object is not itself erased. One already erased holds
/// nothing personal to redact, and records none.
fn redact_others(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    erased: &str,
    since: usize,
    entries_since: usize,
) -> Result<(), NotRun> {
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // an entry's field is named by its list, the input the event holds
    // (ADR-0290)
    let lists: Vec<(i64, String)> = ctx.redacted_entries[entries_since..]
        .iter()
        .map(|(p, list, _, _)| (*p, list.clone()))
        .collect();
    for (position, n) in ctx.redacted_inputs[since..].iter().chain(&lists) {
        if let Some(e) = ctx.work.event_at(*position)?
            && e.object_id != erased
        {
            names
                .entry(e.object_id.clone())
                .or_default()
                .insert(n.clone());
        }
    }
    let cleared = std::mem::take(&mut ctx.cleared);
    for (id, a, _) in &cleared {
        if id != erased {
            names.entry(id.clone()).or_default().insert(a.clone());
        }
    }
    for (id, redacted) in names {
        let Some(held) = ctx.work.get(&id)? else {
            continue;
        };
        ctx.work.parts(held)?;
        let mut p = held.clone();
        let was = p.attrs.clone();
        // an object erased before holds nothing personal to clear, and still
        // gets the event naming the inputs redacted in its history (the
        // audit's write path A-03)
        let erased_before = p.held_parts()?.erased;
        // one this request erases has its erasure's own event
        if erased_before && ctx.erased.contains_key(&id) {
            continue;
        }
        let stored_set = |a: &str| {
            ctx.work
                .lib
                .type_(&p.type_)
                .and_then(|t| t.attribute(a))
                .is_some_and(|s| s.stored_set())
        };
        for (_, a, flowed) in cleared
            .iter()
            .filter(|(o, _, _)| *o == id && !erased_before)
        {
            if stored_set(a) {
                p.attrs.insert(a.clone(), Value::Set(Vec::new()));
            } else {
                p.attrs.remove(a);
            }
            // an external identifier it held, which `lookup` no longer finds
            // it by (`DESIGN.md` §10)
            if let Some(source) = ctx
                .work
                .lib
                .type_(&p.type_)
                .and_then(|t| t.attribute(a))
                .and_then(|s| s.external.clone())
                && let Some(v) = was.get(a).and_then(external_text)
            {
                ctx.external.retain(|(_, _, o, at)| !(*o == id && at == a));
                ctx.external_removed.push((source, v, id.clone()));
            }
            // and the copy the event that wrote it recorded (ADR-0209
            // decision 2)
            ctx.redacted_writes.push((*flowed, a.clone()));
            // the parts alone, beside the type the closure above reads
            let Some(parts) = p.parts.get_mut() else {
                return Err(NotRun::Unsupported(format!(
                    "the record of {id}, which was not read"
                )));
            };
            if let Some(spans) = parts.spans.get_mut(a.as_str()) {
                for sp in spans.iter_mut().filter(|sp| sp.entered_position == *flowed) {
                    sp.value = Value::Absent;
                    ctx.redacted_spans.push((id.clone(), a.clone(), *flowed));
                }
            }
        }
        let position = alloc.position();
        p.version += 1;
        let wrote = ctx.work.wrote_apart(&id, &was, &p.attrs);
        let event = redact_event(
            ctx,
            &p,
            position,
            crate::world::with_wrote(json!({ "redacted": redacted }), wrote),
        );
        ctx.work.appended.push(event.clone());
        ctx.events.push(event);
        ctx.work.insert(p)?;
    }
    Ok(())
}

/// The inputs each step that takes a transition maps, a loop's steps
/// included: a creation of the type, or a call of the transition; each with
/// the expressions its value comes from, its own and, where it reads a
/// loop's item, the loop's array, whose element it is.
fn steps_taking<'s>(
    lib: &Library,
    steps: &'s [Step],
    transition: &str,
    type_: Option<&str>,
) -> Vec<(&'s String, Vec<&'s Expr>)> {
    let mut out = Vec::new();
    for st in steps {
        match st {
            Step::Create {
                type_: created,
                transition: tr,
                inputs,
                ..
            } if tr == transition && type_.is_none_or(|t| lib.is_a(t, created)) => {
                out.extend(inputs.iter().map(|(n, e)| (n, vec![e])));
            }
            Step::Call {
                transition: tr,
                inputs,
                ..
            } if tr == transition => {
                out.extend(inputs.iter().map(|(n, e)| (n, vec![e])));
            }
            Step::Foreach {
                item, array, steps, ..
            } => {
                for (n, mut exprs) in steps_taking(lib, steps, transition, type_) {
                    let mut read = BTreeSet::new();
                    for e in &exprs {
                        names_read(e, &mut read);
                    }
                    if read.contains(item)
                        && let Some(a) = array
                    {
                        exprs.push(a);
                    }
                    out.push((n, exprs));
                }
            }
            _ => {}
        }
    }
    out
}

/// An argument a caused transition takes, with the expressions its value
/// comes from, and the reference a follows clause reads its cause's object
/// through; none where the expressions are read over the cause's object.
struct Taking<'s> {
    input: &'s String,
    exprs: Vec<&'s Expr>,
    through: Option<&'s str>,
}

/// Each argument the cause's transition passes the transition it caused on
/// another object (`storage-schema.md` §9 steps 3 and 12): a step of its
/// effect taking it, a create's or a call's (`steps_taking`); a cascade
/// clause of the cause's composite ends on it, read over the cause's
/// object; and a follows clause on it of the caused object's type, read
/// over the follower, the cause's object through the reference (ADR-0292
/// decision 6).
fn taking<'s>(
    lib: &'s Library,
    cause_type: &'s Type,
    cause_transition: &str,
    cause_x: &'s Transition,
    transition: &str,
    type_: Option<&str>,
) -> Vec<Taking<'s>> {
    let mut out: Vec<Taking<'s>> = steps_taking(lib, &cause_x.effect, transition, type_)
        .into_iter()
        .map(|(input, exprs)| Taking {
            input,
            exprs,
            through: None,
        })
        .collect();
    for (_, end) in &cause_type.attributes {
        let Declared::Reference(part) = &end.declared else {
            continue;
        };
        if !end.composite || type_.is_some_and(|t| !lib.is_a(t, part)) {
            continue;
        }
        for c in end
            .cascade
            .iter()
            .filter(|c| c.transition == transition && c.on.iter().any(|o| o == cause_transition))
        {
            out.extend(c.inputs.iter().map(|(n, e)| Taking {
                input: n,
                exprs: vec![e],
                through: None,
            }));
        }
    }
    for f in lib
        .followed
        .get(cause_type.name.as_str())
        .and_then(|by| by.get(cause_transition))
        .into_iter()
        .flatten()
        .filter(|f| type_.is_none_or(|t| t == f.type_))
    {
        let Some(c) = lib
            .type_(&f.type_)
            .and_then(|ft| ft.attribute(&f.reference))
            .and_then(|a| a.follows.get(f.clause))
            .filter(|c| c.transition == transition)
        else {
            continue;
        };
        out.extend(c.inputs.iter().map(|(n, e)| Taking {
            input: n,
            exprs: vec![e],
            through: Some(f.reference.as_str()),
        }));
    }
    out
}

/// The each step of `steps` creating by `transition` an object of `type_`,
/// its list's name and the inputs the step names, which no entry holds
/// (ADR-0290); none where no such step is.
fn each_taking(
    lib: &Library,
    steps: &[Step],
    transition: &str,
    type_: &str,
) -> Option<(String, BTreeSet<String>)> {
    steps.iter().find_map(|st| match st {
        Step::Create {
            type_: created,
            transition: tr,
            inputs,
            each: Some((list, _)),
            ..
        } if tr == transition && lib.is_a(type_, created) => Some((
            list.clone(),
            inputs.iter().map(|(n, _)| n.clone()).collect(),
        )),
        _ => None,
    })
}

/// Whether a field of an entry of a list `x` takes is personal under the
/// library given: marked so, its target's attribute of its name marked so,
/// or written by the target's effect into a personal attribute (check 10);
/// none where `list` is no list an each takes (ADR-0290 decision 3).
pub(crate) fn entry_field_personal(
    lib: &Library,
    x: &Transition,
    list: &str,
    field: &str,
) -> Option<bool> {
    let e = x.inputs.iter().find_map(|(n, i)| match &i.declared {
        Declared::Entries(e) if n == list => Some(e),
        _ => None,
    })?;
    let target = lib.type_(&e.type_);
    Some(
        e.field(field).is_some_and(|f| f.personal)
            || target.is_some_and(|tt| {
                tt.attribute(field).is_some_and(|a| a.personal)
                    || tt.transition(&e.transition).is_some()
                        && input_personal(lib, tt, &e.transition, field)
            }),
    )
}

/// How an erasure redacts what an event recorded under a name that may be a
/// list an each takes (ADR-0290 decision 3).
pub(crate) enum EntryRedaction {
    /// No list the event's own version took, or no array recorded: the
    /// input's own rules judge it whole, as any input.
    Input,
    /// A list the event's version took, which the installed version takes
    /// as another kind of input it holds personal: redacted whole, since
    /// what is unclear is redacted (fail closed).
    Whole,
    /// Each personal field of each entry, by entry and field, as the
    /// version its event was written under or the installed one declares
    /// it.
    Fields(Vec<(usize, String)>),
}

/// What an erasure redacts of a value an event recorded under `list`,
/// judged under the event's version (`then`, its transition `then_x`) and
/// the installed one (`now`, its type's transition named `xn`):
/// its entries' fields only where the event's own version took `list` as a
/// list an each takes and the value is an array (ADR-0290 decision 3).
pub(crate) fn entry_fields_personal(
    then: &Library,
    then_x: Option<&Transition>,
    now: &Library,
    now_t: &Type,
    xn: &str,
    list: &str,
    recorded: &Json,
) -> EntryRedaction {
    let now_x = now_t.transition(xn);
    let takes = |lib: &Library, x: Option<&Transition>| {
        x.is_some_and(|x| entry_field_personal(lib, x, list, "").is_some())
    };
    let Some(entries) = recorded.as_array().filter(|_| takes(then, then_x)) else {
        return EntryRedaction::Input;
    };
    if !takes(now, now_x)
        && (now_t.attribute(list).is_some_and(|a| a.personal)
            || (now_x.is_some() && input_personal(now, now_t, xn, list)))
    {
        return EntryRedaction::Whole;
    }
    let personal = |f: &str| {
        let at = |lib: &Library, x: Option<&Transition>| {
            x.and_then(|x| entry_field_personal(lib, x, list, f))
        };
        at(then, then_x).unwrap_or(false) || at(now, now_x).unwrap_or(false)
    };
    let mut out = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        for f in entry.as_object().into_iter().flat_map(|o| o.keys()) {
            if personal(f) {
                out.push((n, f.clone()));
            }
        }
    }
    EntryRedaction::Fields(out)
}

/// Whether an input of the transition named is personal
/// (`declaration-syntax.md` §10, check 10): marked so, or written by the
/// transition's effect into a personal attribute, which makes it personal
/// without the marking; or passed, one hop on, into another object's
/// personal attribute by a step of the effect, a cascade clause on the
/// transition or a follows clause on it; or derived by `rest: inputs` from
/// a target transition that holds it personal so. The transition is read by
/// its name in `t`, and the clauses in `lib`, which is to be the library
/// `t` belongs to; one `t` does not declare passes nothing.
pub(crate) fn input_personal(lib: &Library, t: &Type, xn: &str, name: &str) -> bool {
    input_personal_at(lib, t, xn, name, 0)
}

/// `input_personal`, `depth` derivations down.
fn input_personal_at(lib: &Library, t: &Type, xn: &str, name: &str, depth: usize) -> bool {
    let Some(x) = t.transition(xn) else {
        return false;
    };
    personal_by_own(t, x, name)
        || hops_pass(lib, t, x, xn, name, &marked)
        || derived_through(t, x, xn, name).is_some_and(|(k, y)| {
            depth >= CALL_DEPTH
                || lib
                    .type_(k)
                    .is_none_or(|kt| input_personal_at(lib, kt, y, name, depth + 1))
        })
}

/// Whether an input an event recorded is personal as an erasure and an
/// export judge it: by the transition and the hops that ran, as the
/// event's version declared them, read in its library (`then`), each hop's
/// target personal where that version or the installed one (`now`) marks
/// it so, and a derivation by `rest: inputs` judged alike. A target type,
/// or an argument, the installed library cannot resolve errs to personal.
/// The installed type's own hops are `input_personal`'s, which a caller
/// asks beside this.
pub(crate) fn input_personal_then(
    then: &Library,
    t: &Type,
    now: &Library,
    xn: &str,
    name: &str,
) -> bool {
    input_personal_then_at(then, t, now, xn, name, 0)
}

/// `input_personal_then`, `depth` derivations down.
fn input_personal_then_at(
    then: &Library,
    t: &Type,
    now: &Library,
    xn: &str,
    name: &str,
    depth: usize,
) -> bool {
    let Some(x) = t.transition(xn) else {
        return false;
    };
    personal_by_own(t, x, name)
        || hops_pass(then, t, x, xn, name, &|tt, txn, arg| {
            marked(tt, txn, arg) || marked_now(now, &tt.name, txn, arg)
        })
        || derived_through(t, x, xn, name).is_some_and(|(k, y)| {
            depth >= CALL_DEPTH
                || then
                    .type_(k)
                    .is_none_or(|kt| input_personal_then_at(then, kt, now, y, name, depth + 1))
        })
}

/// The type and transition an input of `t`'s `xn` was derived from by
/// `rest: inputs`, as the declaration served names it (`derived_from`);
/// none for one the transition declares itself, or an `each` list, whose
/// fields its marking judges (`Library::load`). The step passes it to the
/// target by its name, so what the target transition holds personal of it,
/// one hop on included, it carries on: a hop past the step's (issue #102).
fn derived_through<'t>(
    t: &'t Type,
    x: &Transition,
    xn: &str,
    name: &str,
) -> Option<(&'t str, &'t str)> {
    if x.inputs
        .iter()
        .any(|(n, i)| n == name && matches!(i.declared, Declared::Entries(_)))
    {
        return None;
    }
    t.source
        .get("transitions")?
        .get(xn)?
        .get("inputs")?
        .get(name)?
        .get("derived_from")?
        .as_str()?
        .split_once('.')
}

/// Whether an argument a hop passes to `xn` on `tt` is personal there: the
/// attribute it names marked so, or the input personal by `xn` itself.
fn marked(tt: &Type, xn: &str, arg: &str) -> bool {
    tt.attribute(arg).is_some_and(|a| a.personal)
        || tt
            .transition(xn)
            .is_some_and(|tx| personal_by_own(tt, tx, arg))
}

/// Whether the installed library marks an argument a hop passed to `xn` on
/// the type named personal; a type it does not hold, or an argument that
/// names neither an attribute of the type nor an input of its `xn`, errs to
/// personal.
fn marked_now(now: &Library, type_: &str, xn: &str, arg: &str) -> bool {
    let Some(nt) = now.type_(type_) else {
        return true;
    };
    let takes = nt.transition(xn).is_some_and(|tx| {
        tx.required_inputs
            .iter()
            .chain(&tx.optional_inputs)
            .chain(tx.inputs.iter().map(|(n, _)| n))
            .any(|n| n == arg)
    });
    !(nt.attribute(arg).is_some() || takes) || marked(nt, xn, arg)
}

/// Whether a transition passes an input, one hop on, into an argument
/// `judge` holds personal on the type it reaches: by a step of its effect,
/// a cascade clause of `t` on it or a follows clause on it, each read in
/// `lib`.
fn hops_pass(
    lib: &Library,
    t: &Type,
    x: &Transition,
    xn: &str,
    name: &str,
    judge: &dyn Fn(&Type, &str, &str) -> bool,
) -> bool {
    type Judge<'j> = &'j dyn Fn(&Type, &str, &str) -> bool;
    // what a create or a call passes it into, one hop on, as `writes_of`
    // reads a step (D547): an argument the taken transition holds personal
    // (the caller taint found probing the write path audit's last minor). A
    // call's target is read by every type taking a transition of its name,
    // so it errs to holding the input personal
    fn passes(lib: &Library, steps: &[Step], name: &str, judge: Judge<'_>) -> bool {
        steps.iter().any(|st| match st {
            Step::Create {
                type_,
                transition,
                inputs,
                ..
            } => lib
                .type_(type_)
                .is_some_and(|tt| into(tt, transition, inputs, name, judge)),
            Step::Call {
                transition, inputs, ..
            } => lib
                .types
                .values()
                .any(|tt| into(tt, transition, inputs, name, judge)),
            Step::Foreach { steps, .. } => passes(lib, steps, name, judge),
            _ => false,
        })
    }
    fn into(tt: &Type, xn: &str, inputs: &[(String, Expr)], name: &str, judge: Judge<'_>) -> bool {
        tt.transition(xn).is_some()
            && inputs
                .iter()
                .any(|(arg, e)| reads(e, name) && judge(tt, xn, arg))
    }
    fn reads(e: &Expr, name: &str) -> bool {
        let mut read = BTreeSet::new();
        e.inputs_read(&mut read);
        read.contains(name)
    }
    // a clause's argument, passed to the transition it takes on each type
    // it may reach: an argument reading the input errs to holding it
    // personal where no type it reaches takes the transition, which only a
    // library loaded without the checker holds
    fn clause_passes(
        types: &[&Type],
        xn: &str,
        inputs: &[(String, Expr)],
        name: &str,
        judge: Judge<'_>,
    ) -> bool {
        let takers: Vec<&&Type> = types
            .iter()
            .filter(|tt| tt.transition(xn).is_some())
            .collect();
        if takers.is_empty() {
            return inputs.iter().any(|(_, e)| reads(e, name));
        }
        takers.iter().any(|tt| into(tt, xn, inputs, name, judge))
    }
    // and what a cascade clause of its type, or a follows clause, on the
    // transition passes, one hop on as a step's: a part's type read through
    // its family, an abstract part's every subtype, as a call's target is
    // read through every type (#103)
    let cascaded = || {
        t.attributes.iter().any(|(_, end)| {
            let Declared::Reference(part) = &end.declared else {
                return false;
            };
            if !end.composite {
                return false;
            }
            // the family read only for a clause on this transition, since
            // it walks every type (issue #116)
            end.cascade
                .iter()
                .filter(|c| c.on.iter().any(|o| o == xn))
                .any(|c| {
                    let family: Vec<&Type> = lib
                        .types
                        .values()
                        .filter(|tt| lib.is_a(&tt.name, part))
                        .collect();
                    clause_passes(&family, &c.transition, &c.inputs, name, judge)
                })
        })
    };
    let followed = || {
        lib.followed
            .get(t.name.as_str())
            .and_then(|by| by.get(xn))
            .into_iter()
            .flatten()
            .any(|f| {
                match lib.type_(&f.type_).and_then(|ft| {
                    ft.attribute(&f.reference)
                        .and_then(|a| a.follows.get(f.clause))
                        .map(|c| (ft, c))
                }) {
                    Some((ft, c)) => clause_passes(&[ft], &c.transition, &c.inputs, name, judge),
                    // a clause the index names that the library does not
                    // hold errs to holding the input personal
                    None => true,
                }
            })
    };
    passes(lib, &x.effect, name, judge) || cascaded() || followed()
}

/// The type an object was of under a version: its own, or the one a later
/// move took it from, read from its own events, a move's naming the type it
/// left, the version before the move its `declaration_version` (ADR-0229
/// decision 3).
pub(crate) fn type_then(own: &[Event], current: &str, version: i64) -> String {
    let mut was = current;
    for e in own.iter().rev() {
        if version <= e.declaration_version
            && let Some(from) = e.payload["moved"]["from"].as_str()
        {
            was = from;
        }
    }
    was.to_string()
}

/// The type an object was of under a version, as `type_then` reads it, its
/// move events read only where some version moved a type into its current
/// one.
fn object_type_then(work: &World<'_>, o: &Object, version: i64) -> Result<String, NotRun> {
    if !work.moved_into(&o.type_) {
        return Ok(o.type_.clone());
    }
    Ok(type_then(&work.moves_of(&o.id)?, &o.type_, version))
}

/// The version an event's writes were declared by: its own, or a
/// migration's, whose event names the version before the publish, the one
/// it installed, a publish installing the version after
/// (`store.rs::publish_decided`).
pub(crate) fn written_under(e: &Event) -> i64 {
    if e.source == "migrated" {
        e.declaration_version + 1
    } else {
        e.declaration_version
    }
}

/// The version that declared what an object holds of an attribute, named as
/// the installed version names it: that of the last migration of its own
/// events to write a value of it after the event the write index names,
/// read from the migration's `wrote`, since the index records no migration
/// (`changed_since` reads it); else that event's; else none. A migration
/// writes a value where it differs from what the object held before it,
/// which its earlier events' `wrote` give, so a rename carrying a value,
/// which `wrote` names to fold the row, writes none.
pub(crate) fn declared_under(
    work: &World<'_>,
    own: &[Event],
    indexed: Option<i64>,
    current: &str,
    attribute: &str,
) -> Result<Option<i64>, NotRun> {
    // the value an event wrote of the attribute, named as its version did
    fn wrote<'e>(
        work: &World<'_>,
        own: &[Event],
        current: &str,
        a: &str,
        e: &'e Event,
    ) -> Option<&'e Json> {
        let under = written_under(e);
        e.payload["wrote"].get(work.named_under(under, &type_then(own, current, under), a))
    }
    let wrote = |e| wrote(work, own, current, attribute, e);
    let migrated = own.iter().enumerate().rev().find_map(|(i, e)| {
        if e.source != "migrated" || indexed.is_some_and(|p| e.position <= p) {
            return None;
        }
        let value = wrote(e).filter(|v| !v.is_null())?;
        let before = own[..i].iter().rev().find_map(wrote);
        (before != Some(value)).then(|| written_under(e))
    });
    Ok(match (migrated, indexed) {
        (Some(under), _) => Some(under),
        (None, Some(position)) => work.event_at(position)?.map(|e| e.declaration_version),
        (None, None) => None,
    })
}

/// Whether an input is personal by its own transition alone: marked so, or
/// written by its effect into a personal attribute (check 10).
pub(crate) fn personal_by_own(t: &Type, x: &Transition, name: &str) -> bool {
    fn writes(steps: &[Step], t: &Type, name: &str) -> bool {
        steps.iter().any(|st| match st {
            Step::Assign { location, expr } | Step::Add { location, expr } => {
                let mut read = BTreeSet::new();
                expr.inputs_read(&mut read);
                read.contains(name) && t.attribute(location).is_some_and(|a| a.personal)
            }
            Step::Foreach { steps, .. } => writes(steps, t, name),
            _ => false,
        })
    }
    x.inputs.iter().any(|(n, i)| n == name && i.personal) || writes(&x.effect, t, name)
}

/// A correction of a tracked member: its current interval relabelled with
/// the corrected value and opening none of its own, a relabelled interval
/// equal in value to the one before it merging with it unless that one is
/// legacy, which stays as imported (ADR-0299), and every interval
/// row whose value or `.held` it changes, read as a read derives it,
/// carrying the correction (`declaration-syntax.md` §6.4, §6.9, ADR-0146,
/// ADR-0147). Returns the corrected span's entered position and the entry of
/// a span it merged away; none where the member has no current interval.
fn correct_span(
    lib: &Library,
    t: &Type,
    o: &mut crate::world::Parts,
    m: &str,
    value: &Value,
    position: i64,
    imported: &BTreeSet<i64>,
) -> Option<(i64, Option<(i64, i64)>)> {
    type Rows = BTreeMap<(crate::world::Name, i64, i64), Value>;
    let held_of = |o: &crate::world::Parts| -> Rows {
        let mut out = Rows::new();
        for (d, spans) in &o.spans {
            for sp in spans {
                let row = if sp.legacy || imported.contains(&sp.entered_position) {
                    crate::eval::held_at(lib, t, &o.spans, sp.entered_at)
                } else {
                    crate::eval::held(lib, t, &o.spans, sp.entered_position, true)
                };
                let v = match row {
                    Value::Row(f) => f.get(m).cloned().unwrap_or(Value::Absent),
                    _ => Value::Absent,
                };
                out.insert((d.clone(), sp.entered_position, sp.entered_at), v);
            }
        }
        out
    };
    let was = held_of(o);
    let spans = o.spans.get_mut(m)?;
    let last = spans.last_mut().filter(|l| l.left_position.is_none())?;
    let since = last.entered_position;
    last.value = value.clone();
    last.corrected_by = Some(position);
    let mut merged = None;
    if spans.len() > 1
        && spans
            .get(spans.len() - 2)
            .is_some_and(|p| p.value == *value && !p.legacy)
    {
        merged = spans
            .pop()
            .map(|gone| (gone.entered_position, gone.entered_at));
        if let Some(prev) = spans.last_mut() {
            prev.left_position = None;
            prev.left_at = None;
            prev.corrected_by = Some(position);
        }
    }
    let now = held_of(o);
    for (d, spans) in &mut o.spans {
        for sp in spans {
            let key = (d.clone(), sp.entered_position, sp.entered_at);
            if was.get(&key) != now.get(&key) {
                sp.corrected_by = Some(position);
            }
        }
    }
    Some((since, merged))
}

/// The value of the state and of each tracked member (`DESIGN.md` §7).
fn tracked_values(lib: &Library, t: &Type, o: &Object) -> Vec<(String, Value)> {
    lib.tracked(t)
        .into_iter()
        .map(|m| {
            let v = if m == "state" {
                Value::State {
                    type_: o.type_.clone(),
                    name: o.state.clone(),
                }
            } else {
                o.attr(&m)
            };
            (m, v)
        })
        .collect()
}

/// The spans a transition opens at its occurred time: on a creation, one for
/// the state and for every tracked member, absent ones included; otherwise
/// one for each whose value it changed, ending the current one. A write that
/// leaves a value as it was opens nothing (`storage-schema.md`, ADR-0101,
/// ADR-0106). False, and nothing opened, where a change would precede the
/// current interval it ends (§4.4).
fn record_spans(
    lib: &Library,
    t: &Type,
    o: &mut Object,
    before: Option<&Vec<(String, Value)>>,
    position: i64,
    now: i64,
    who: &Who,
) -> Result<bool, NotRun> {
    let tracked = tracked_values(lib, t, o);
    let parts = o.parts_mut()?;
    let changed: Vec<(String, Value)> = tracked
        .into_iter()
        .filter(|(m, v)| {
            let was = before.and_then(|b| b.iter().find(|(n, _)| n == m).map(|(_, w)| w));
            let spans = parts.spans.get(m.as_str()).map_or(0, Vec::len);
            before.is_none() || spans == 0 || was != Some(v)
        })
        .collect();
    if before.is_some()
        && changed.iter().any(|(m, _)| {
            parts
                .spans
                .get(m.as_str())
                .and_then(|s| s.last())
                .is_some_and(|last| now < last.entered_at)
        })
    {
        return Ok(false);
    }
    for (m, v) in changed {
        let spans = parts.spans.entry(m.into()).or_default();
        if let Some(last) = spans.last_mut()
            && last.left_position.is_none()
        {
            last.left_position = Some(position);
            last.left_at = Some(now);
        }
        spans.push(Span {
            value: v,
            entered_position: position,
            left_position: None,
            entered_at: now,
            left_at: None,
            entered_by: Some(who.id.as_str().into()),
            entered_by_kind: who.kind.as_str().into(),
            migrated: false,
            declaration_version: lib.version,
            legacy: false,
            corrected_by: None,
        });
    }
    Ok(true)
}

/// Every proposal still pending on an erased object is invalidated, its
/// inputs redacted, the two one event, which is no transition the request
/// took (`DESIGN.md` §8, `storage-schema.md` §9 steps 7 and 11); and every
/// one decided on it loses the inputs personal to its transition, one
/// `redact` event each.
fn invalidate_proposals(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    erased: &str,
) -> Result<(), Stop> {
    let lib = ctx.work.lib;
    let Some(pt) = lib.type_(PROPOSAL) else {
        return Ok(());
    };
    let target = Value::Text(erased.to_string());
    // the proposals on it by their target's column, never every proposal
    // (the audit's cost B10)
    let on_it = [("target".to_string(), target.clone())];
    let pending: Vec<String> = ctx
        .work
        .of_type_where(PROPOSAL, None, &on_it)?
        .iter()
        .filter(|p| p.state == "PENDING" && p.attr("target") == target)
        .map(|p| p.id.clone())
        .collect();
    for id in pending {
        let Some(mut p) = ctx.work.whole(&id)?.cloned() else {
            continue;
        };
        let names: BTreeSet<String> = match p.attr("inputs") {
            Value::Text(t) => serde_json::from_str::<serde_json::Map<String, Json>>(&t)
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        };
        let position = alloc.position();
        let before = tracked_values(lib, pt, &p);
        let was = p.attrs.clone();
        p.state = "INVALIDATED".into();
        p.attrs.insert("inputs".into(), Value::Text("{}".into()));
        record_spans(lib, pt, &mut p, Some(&before), position, ctx.at, &ctx.who)?;
        p.version += 1;
        let wrote = ctx.work.wrote_apart(&id, &was, &p.attrs);
        let invalidated = Event {
            position,
            retries: 0,
            batch: None,
            object_id: id.clone(),
            object_seq: p.version,
            transition: "invalidate".into(),
            from_state: Some("PENDING".into()),
            to_state: "INVALIDATED".into(),
            changes_state: true,
            source: "erased".into(),
            actor_id: ctx.who.id.clone(),
            actor_kind: ctx.who.kind.clone(),
            principal: ctx.who.principal.clone(),
            // an invalidation is caused by the erasure that made it
            cause: ctx.causes.last().copied(),
            declaration_version: ctx.work.lib.version,
            recorded_at: ctx.work.now,
            occurred_at: Some(ctx.at),
            context: ctx.context.clone(),
            imported: false,
            payload: crate::world::with_wrote(json!({ "redacted": ["inputs"] }), wrote),
            reads: json!({}),
        };
        ctx.work.appended.push(invalidated.clone());
        ctx.events.push(invalidated);
        // the inputs leave the proposal's own creation event too, and the
        // proposal's `inputs` each event before this one wrote
        ctx.erased.entry(id.clone()).or_default().extend(names);
        ctx.erased
            .entry(id.clone())
            .or_default()
            .insert("inputs".into());
        ctx.work.insert(p)?;
    }
    // and every one decided on it, approved, rejected or withdrawn, keeps its
    // inputs but those personal to the transition it proposed (thirteenth
    // production review A)
    let decided: Vec<String> = ctx
        .work
        .of_type_where(PROPOSAL, None, &on_it)?
        .iter()
        .filter(|p| p.state != "PENDING" && p.attr("target") == target)
        .map(|p| p.id.clone())
        .collect();
    for id in decided {
        let Some(mut p) = ctx.work.whole(&id)?.cloned() else {
            continue;
        };
        let (Value::Text(tt), Value::Text(xn), Value::Text(held)) = (
            p.attr("target_type"),
            p.attr("transition"),
            p.attr("inputs"),
        ) else {
            continue;
        };
        let (Some(t), Ok(mut inputs)) = (
            lib.type_(&tt),
            serde_json::from_str::<serde_json::Map<String, Json>>(&held),
        ) else {
            continue;
        };
        let Some(x) = t.transition(&xn) else {
            continue;
        };
        let personal: BTreeSet<String> = inputs
            .keys()
            .filter(|k| personal_by_own(t, x, k))
            .cloned()
            .collect();
        if personal.is_empty() {
            continue;
        }
        inputs.retain(|k, _| !personal.contains(k));
        let position = alloc.position();
        let before = tracked_values(lib, pt, &p);
        let was = p.attrs.clone();
        p.attrs.insert(
            "inputs".into(),
            Value::Text(Json::Object(inputs).to_string()),
        );
        record_spans(lib, pt, &mut p, Some(&before), position, ctx.at, &ctx.who)?;
        p.version += 1;
        let wrote = ctx.work.wrote_apart(&id, &was, &p.attrs);
        let redacted = Event {
            position,
            retries: 0,
            batch: None,
            object_id: id.clone(),
            object_seq: p.version,
            transition: "redact".into(),
            from_state: Some(p.state.clone()),
            to_state: p.state.clone(),
            changes_state: false,
            source: "erased".into(),
            actor_id: ctx.who.id.clone(),
            actor_kind: ctx.who.kind.clone(),
            principal: ctx.who.principal.clone(),
            cause: ctx.causes.last().copied(),
            declaration_version: ctx.work.lib.version,
            recorded_at: ctx.work.now,
            occurred_at: Some(ctx.at),
            context: ctx.context.clone(),
            imported: false,
            payload: crate::world::with_wrote(
                json!({ "redacted": personal.iter().collect::<Vec<_>>() }),
                wrote,
            ),
            reads: json!({}),
        };
        ctx.work.appended.push(redacted.clone());
        ctx.events.push(redacted);
        ctx.erased.entry(id.clone()).or_default().extend(personal);
        ctx.erased
            .entry(id.clone())
            .or_default()
            .insert("inputs".into());
        ctx.work.insert(p)?;
    }
    // and every one on another object whose call passes an input into the
    // erased object's personal attributes loses those inputs, invalidated if
    // pending: only the proposals of the transitions whose effect can so
    // pass one are read (`DESIGN.md` §8, ADR-0299, ADR-0300)
    let Some(eo) = ctx.work.get(erased)?.cloned() else {
        return Ok(());
    };
    let reach = reach_of(&ctx.work, &eo)?;
    let routes: BTreeSet<(&str, &str)> = reach.values().flat_map(|by| by.keys().copied()).collect();
    for (tn, xn) in routes {
        let named = [
            ("target_type".to_string(), Value::Text(tn.to_string())),
            ("transition".to_string(), Value::Text(xn.to_string())),
        ];
        let held: Vec<String> = ctx
            .work
            .of_type_where(PROPOSAL, None, &named)?
            .iter()
            .filter(|p| {
                p.attr("target") != target && named.iter().all(|(column, v)| p.attr(column) == *v)
            })
            .map(|p| p.id.clone())
            .collect();
        for id in held {
            let Some(mut p) = ctx.work.whole(&id)?.cloned() else {
                continue;
            };
            let Value::Text(raw) = p.attr("inputs") else {
                continue;
            };
            let Ok(mut recorded) = serde_json::from_str::<serde_json::Map<String, Json>>(&raw)
            else {
                continue;
            };
            let redacted = reached_inputs(&ctx.work, &reach, &p, (tn, xn), &recorded, erased)?;
            if redacted.is_empty() {
                continue;
            }
            recorded.retain(|k, _| !redacted.contains(k));
            let pending = p.state == "PENDING";
            let position = alloc.position();
            let before = tracked_values(lib, pt, &p);
            let was = p.attrs.clone();
            let from = p.state.clone();
            if pending {
                p.state = "INVALIDATED".into();
            }
            p.attrs.insert(
                "inputs".into(),
                Value::Text(Json::Object(recorded).to_string()),
            );
            record_spans(lib, pt, &mut p, Some(&before), position, ctx.at, &ctx.who)?;
            p.version += 1;
            let wrote = ctx.work.wrote_apart(&id, &was, &p.attrs);
            let event = Event {
                position,
                retries: 0,
                batch: None,
                object_id: id.clone(),
                object_seq: p.version,
                transition: if pending { "invalidate" } else { "redact" }.into(),
                from_state: Some(from),
                to_state: p.state.clone(),
                changes_state: pending,
                source: "erased".into(),
                actor_id: ctx.who.id.clone(),
                actor_kind: ctx.who.kind.clone(),
                principal: ctx.who.principal.clone(),
                cause: ctx.causes.last().copied(),
                declaration_version: ctx.work.lib.version,
                recorded_at: ctx.work.now,
                occurred_at: Some(ctx.at),
                context: ctx.context.clone(),
                imported: false,
                payload: crate::world::with_wrote(
                    json!({ "redacted": redacted.iter().collect::<Vec<_>>() }),
                    wrote,
                ),
                reads: json!({}),
            };
            ctx.work.appended.push(event.clone());
            ctx.events.push(event);
            ctx.erased.entry(id.clone()).or_default().extend(redacted);
            ctx.erased
                .entry(id.clone())
                .or_default()
                .insert("inputs".into());
            ctx.work.insert(p)?;
        }
    }
    Ok(())
}

/// A call an effect makes that can pass an input into a personal attribute
/// of a type: its target, the loops around it, each by its item and array,
/// and the inputs of the transition its personal arguments read
/// (`DESIGN.md` §8, ADR-0299, D715).
struct Reaching<'l> {
    target: &'l Expr,
    loops: Vec<(&'l str, &'l Expr)>,
    inputs: BTreeSet<String>,
}

/// By version, each proposable transition, by its type and name, with the
/// calls its effect makes that can pass an input into a personal attribute.
type ProposalReach<'l> = BTreeMap<i64, BTreeMap<(&'l str, &'l str), Vec<Reaching<'l>>>>;

/// What can reach an object's personal attributes through a proposal, under
/// the installed version and every earlier one the store holds, each read
/// with the type the object was under it, a move's included (ADR-0229).
fn reach_of<'l>(work: &World<'l>, o: &Object) -> Result<ProposalReach<'l>, NotRun> {
    let mut out = ProposalReach::new();
    let installed = work.lib.type_(&o.type_);
    let versions = std::iter::once((work.lib.version, work.lib))
        .chain(work.earlier.iter().map(|(v, l)| (*v, l)));
    for (version, l) in versions {
        let Some(t) = l.type_(&object_type_then(work, o, version)?) else {
            continue;
        };
        // what the installed version marks personal, by the names that
        // version gave it (ADR-0146 decision 2)
        let mut personal = BTreeSet::new();
        for (a, _) in installed
            .into_iter()
            .flat_map(|it| it.attributes.iter())
            .filter(|(_, a)| a.personal)
        {
            personal.insert(name_then(work, o, version, work.lib.version, a)?);
        }
        let calls = reaching_calls(l, t, installed, &personal);
        if !calls.is_empty() {
            out.insert(version, calls);
        }
    }
    Ok(out)
}

/// Each proposable transition, by its type and name, whose effect makes
/// calls that can pass an input into a personal attribute of `erased`, or
/// into one of `personal`, found from the declarations alone. A call is
/// matched by the transition it takes, its target's type not inferred, as
/// `caller_taint` matches one, and its target decides when a proposal is
/// read.
fn reaching_calls<'l>(
    lib: &'l Library,
    erased: &Type,
    installed: Option<&Type>,
    personal: &BTreeSet<String>,
) -> BTreeMap<(&'l str, &'l str), Vec<Reaching<'l>>> {
    // an argument the callee holds personal, as its version declares it or
    // the installed one does, or which names or is written into an attribute
    // either marks personal
    let into = |callee: &str, arg: &str| {
        let marked =
            |a: &str| personal.contains(a) || erased.attribute(a).is_some_and(|a| a.personal);
        marked(arg)
            || erased.transition(callee).is_some_and(|x| {
                personal_by_own(erased, x, arg) || written_into(&x.effect, arg, &marked)
            })
            || installed.is_some_and(|t| {
                t.transition(callee)
                    .is_some_and(|x| personal_by_own(t, x, arg))
            })
    };
    fn walk<'l>(
        steps: &'l [Step],
        erased: &Type,
        into: &dyn Fn(&str, &str) -> bool,
        loops: &mut Vec<(&'l str, &'l Expr)>,
        out: &mut Vec<Reaching<'l>>,
    ) {
        for st in steps {
            match st {
                Step::Call {
                    target,
                    transition,
                    inputs,
                } if erased.transition(transition).is_some() => {
                    let mut read = BTreeSet::new();
                    for (_, e) in inputs.iter().filter(|(arg, _)| into(transition, arg)) {
                        e.inputs_read(&mut read);
                        // one reading a loop's item carries what the loops'
                        // arrays read
                        if loops.iter().any(|(item, _)| reads_name(e, item)) {
                            for (_, array) in loops.iter() {
                                array.inputs_read(&mut read);
                            }
                        }
                    }
                    if !read.is_empty() {
                        out.push(Reaching {
                            target,
                            loops: loops.clone(),
                            inputs: read,
                        });
                    }
                }
                Step::Foreach {
                    item,
                    array: Some(a),
                    steps,
                    ..
                } => {
                    loops.push((item.as_str(), a));
                    walk(steps, erased, into, loops, out);
                    loops.pop();
                }
                // a range's item is a number, which names no object
                Step::Foreach { steps, .. } => walk(steps, erased, into, loops, out),
                _ => {}
            }
        }
    }
    let mut out = BTreeMap::new();
    for (tn, t) in &lib.types {
        for (xn, x) in t.transitions.iter().filter(|(_, x)| x.proposable) {
            let mut calls = Vec::new();
            walk(&x.effect, erased, &into, &mut Vec::new(), &mut calls);
            if !calls.is_empty() {
                out.insert((tn.as_str(), xn.as_str()), calls);
            }
        }
    }
    out
}

/// An object's attribute, named as the version `from` names it, as an
/// earlier version named it: each later version's renames and the moves the
/// object took undone in turn, each read by the type it was then
/// (ADR-0229, ADR-0246). `World::named_under` reads one type throughout.
fn name_then(
    work: &World<'_>,
    o: &Object,
    version: i64,
    from: i64,
    a: &str,
) -> Result<String, NotRun> {
    let mut name = a.to_string();
    for k in (version + 1..=from).rev() {
        let lib = if k == work.lib.version {
            work.lib
        } else if let Some(l) = work.earlier.get(&k) {
            l
        } else {
            continue;
        };
        let (was, is) = (
            object_type_then(work, o, k - 1)?,
            object_type_then(work, o, k)?,
        );
        let given = |name: &str| {
            lib.migration
                .moved_types
                .iter()
                .filter(|(from, _)| was != is && *from == was)
                .flat_map(|(_, entries)| entries)
                .filter(|e| e.to == is)
                .flat_map(|e| &e.attributes)
                .find_map(|(to, e)| match e {
                    Expr::Name(from) if to == name => Some(from.clone()),
                    _ => None,
                })
        };
        if let Some(from) = given(&name) {
            name = from;
            continue;
        }
        if let Some((_, from, _)) = lib
            .migration
            .renamed_attributes
            .iter()
            .find(|(t, _, to)| lib.is_a(&is, t) && *to == name)
        {
            name.clone_from(from);
            name = given(&name).unwrap_or(name);
        }
    }
    Ok(name)
}

/// Whether an effect writes an input into an attribute `marked` holds.
fn written_into(steps: &[Step], input: &str, marked: &dyn Fn(&str) -> bool) -> bool {
    steps.iter().any(|st| match st {
        Step::Assign { location, expr } | Step::Add { location, expr } => {
            let mut read = BTreeSet::new();
            expr.inputs_read(&mut read);
            read.contains(input) && marked(location)
        }
        Step::Foreach { steps, .. } => written_into(steps, input, marked),
        _ => false,
    })
}

/// Whether an expression reads a name, bare or at the head of a path.
fn reads_name(e: &Expr, n: &str) -> bool {
    match e {
        Expr::Name(m) => m == n,
        _ => e.children().into_iter().any(|c| reads_name(c, n)),
    }
}

/// The inputs of a proposal on another object that flow into the erased
/// object's personal attributes (ADR-0300): those a call reads that names
/// it, under a version from the one the proposal was filed under to the one
/// that decided it, or the installed one while it is pending. A version
/// before or after neither filed nor ran it. A target that cannot be read
/// any more names the erased object where the proposal's object or one of
/// its inputs does, so another person's values are left.
fn reached_inputs(
    work: &World<'_>,
    reach: &ProposalReach<'_>,
    p: &Object,
    route: (&str, &str),
    recorded: &serde_json::Map<String, Json>,
    erased: &str,
) -> Result<BTreeSet<String>, NotRun> {
    let own = work.events_of(&p.id)?;
    let filed = own.first().map_or(1, |e| e.declaration_version);
    let last = own
        .iter()
        .filter(|_| p.state != "PENDING")
        .find(|e| e.changes_state && e.from_state.as_deref() == Some("PENDING"))
        .map_or(work.lib.version, |e| e.declaration_version);
    // its inputs, as the version it was filed under read them
    let lib = work.library_at(filed);
    let declared = lib
        .type_(route.0)
        .and_then(|t| t.transition(route.1).map(|x| (t, x)));
    let mut inputs = BTreeMap::new();
    let mut unread = BTreeSet::new();
    for (k, v) in recorded {
        match declared
            .and_then(|(t, x)| input_type(t, x, k))
            .map(|(declared, many, _)| wire::decode(v, declared, many, lib))
        {
            Some(Ok(v)) => {
                inputs.insert(k.clone(), v);
            }
            _ => {
                unread.insert(k.clone());
            }
        }
    }
    // a proposed creation names no object
    let on = match p.attr("target") {
        Value::Text(id) => work.get(&id)?,
        _ => None,
    };
    let linked = on.is_some_and(|o| o.attrs.values().any(|v| names(v, erased)))
        || inputs.values().any(|v| names(v, erased))
        || unread.iter().any(|k| names_id(&recorded[k], erased));
    let mut out = BTreeSet::new();
    for (version, by) in reach.range(filed..=last.max(filed)) {
        let then = Then {
            work,
            version: *version,
            on,
            inputs: &inputs,
            unread: &unread,
            created: work.lib.type_(route.0),
        };
        for c in by.get(&route).into_iter().flatten() {
            if then
                .reaches(&c.loops, c.target, &BTreeMap::new(), erased)?
                .unwrap_or(linked)
            {
                out.extend(c.inputs.iter().cloned());
            }
        }
    }
    out.retain(|k| recorded.contains_key(k));
    Ok(out)
}

/// Whether a value names an object by its id.
fn names(v: &Value, id: &str) -> bool {
    match v {
        Value::Object(o) => o == id,
        Value::Set(xs) => xs.iter().any(|x| names(x, id)),
        _ => false,
    }
}

/// Whether a wire value names an object by its id.
fn names_id(v: &Json, id: &str) -> bool {
    match v {
        Json::String(s) => s == id,
        Json::Array(xs) => xs.iter().any(|x| names_id(x, id)),
        Json::Object(m) => m.values().any(|x| names_id(x, id)),
        _ => false,
    }
}

/// A proposal's object and inputs, read as a version's expression reads
/// them over the store as it stands: each member by the name that version
/// gave it, and one a later version dropped or retyped as the log last held
/// it (ADR-0300).
struct Then<'a, 'w> {
    work: &'a World<'w>,
    version: i64,
    /// The proposal's object, none of a proposed creation.
    on: Option<&'a Object>,
    inputs: &'a BTreeMap<String, Value>,
    /// The inputs no longer read as their version wrote them.
    unread: &'a BTreeSet<String>,
    /// The type a proposed creation makes one of.
    created: Option<&'a Type>,
}

impl Then<'_, '_> {
    /// Whether a call's target names an object, each loop around it run
    /// over each element of its array; none where it cannot be read.
    fn reaches(
        &self,
        loops: &[(&str, &Expr)],
        target: &Expr,
        env: &BTreeMap<String, Value>,
        id: &str,
    ) -> Result<Option<bool>, NotRun> {
        let Some(((item, array), rest)) = loops.split_first() else {
            return Ok(self.value(self.on, target, env, 0)?.map(|v| names(&v, id)));
        };
        let each = match self.value(self.on, array, env, 0)? {
            None => return Ok(None),
            Some(Value::Absent) => Vec::new(),
            Some(Value::Set(xs)) => xs,
            Some(x) => vec![x],
        };
        let mut found = Some(false);
        for x in each {
            let mut inner = env.clone();
            inner.insert((*item).to_string(), x);
            match self.reaches(rest, target, &inner, id)? {
                Some(true) => return Ok(Some(true)),
                Some(false) => {}
                None => found = None,
            }
        }
        Ok(found)
    }

    /// The value of a path, the form a call's target and nearly every loop's
    /// array take, read a step at a time; of any other form the value the
    /// installed version reads, and none of an earlier one's, or of one that
    /// cannot be read.
    fn value(
        &self,
        on: Option<&Object>,
        e: &Expr,
        env: &BTreeMap<String, Value>,
        depth: usize,
    ) -> Result<Option<Value>, NotRun> {
        match e {
            Expr::Name(n) if env.contains_key(n) => Ok(env.get(n).cloned()),
            Expr::Name(n) if n == "this" => Ok(Some(
                on.map_or(Value::Absent, |o| Value::Object(o.id.clone())),
            )),
            Expr::Name(n) => match on {
                Some(o) => self.member(o, n, depth),
                // a creation's member it takes as an input reads the value
                // supplied, as its guards read it (ADR-0251)
                None => Ok(self.input(n)),
            },
            Expr::Path(b, k) if matches!(b.as_ref(), Expr::Name(i) if i == "inputs") => {
                Ok(self.input(k))
            }
            Expr::Path(b, m) => match self.value(on, b, env, depth)? {
                Some(Value::Object(id)) => match self.work.get(&id)? {
                    Some(o) => self.member(o, m, depth),
                    None => Ok(None),
                },
                Some(Value::Set(xs)) => {
                    let mut all = Vec::new();
                    for x in xs {
                        let Value::Object(id) = x else {
                            return Ok(None);
                        };
                        let Some(o) = self.work.get(&id)? else {
                            return Ok(None);
                        };
                        match self.member(o, m, depth)? {
                            Some(Value::Set(xs)) => all.extend(xs),
                            Some(Value::Absent) => {}
                            Some(x) => all.push(x),
                            None => return Ok(None),
                        }
                    }
                    Ok(Some(Value::Set(all)))
                }
                Some(Value::Absent) => Ok(Some(Value::Absent)),
                _ => Ok(None),
            },
            _ if self.version == self.work.lib.version => {
                let mut read = BTreeSet::new();
                e.inputs_read(&mut read);
                if read.iter().any(|k| self.unread.contains(k)) {
                    return Ok(None);
                }
                let taken: BTreeSet<String> = self.inputs.keys().cloned().collect();
                let ev = match on {
                    Some(o) => {
                        Evaluator::new(self.work, self.work.lib.type_(&o.type_), Some(&o.id))
                    }
                    None => Evaluator::new(self.work, self.created, None).with_creation(&taken),
                };
                Ok(ev.with_inputs(self.inputs).eval_in(e, env).ok())
            }
            _ => Ok(None),
        }
    }

    fn input(&self, k: &str) -> Option<Value> {
        (!self.unread.contains(k)).then(|| self.inputs.get(k).cloned().unwrap_or(Value::Absent))
    }

    /// A member of an object, as the version's type named it.
    fn member(&self, o: &Object, n: &str, depth: usize) -> Result<Option<Value>, NotRun> {
        let work = self.work;
        let now = work.lib.type_(&o.type_);
        let read = |n: &str| {
            Evaluator::new(work, now, Some(&o.id))
                .eval(&Expr::Name(n.to_string()))
                .ok()
        };
        if self.version == work.lib.version {
            return Ok(read(n));
        }
        let type_ = object_type_then(work, o, self.version)?;
        let Some(then) = work.library_at(self.version).type_(&type_) else {
            return Ok(None);
        };
        if let Some((_, e)) = then.derived.iter().find(|(d, _)| d == n) {
            if depth >= CALL_DEPTH {
                return Ok(None);
            }
            return self.value(Some(o), e, &BTreeMap::new(), depth + 1);
        }
        let Some(was) = then.attribute(n) else {
            return Ok(read(n));
        };
        // the installed attribute it is, one renamed from it before one
        // declared since under the name the rename freed
        let mut is = None;
        for (a, spec) in now.into_iter().flat_map(|t| t.attributes.iter()) {
            let alike = match (&was.declared, &spec.declared) {
                // a reference follows its type's rename or move
                (Declared::Reference(_), Declared::Reference(_)) => true,
                (was, is) => was == is,
            };
            if alike
                && was.many == spec.many
                && name_then(work, o, self.version, work.lib.version, a)? == n
                && (a != n || is.is_none())
            {
                is = Some(a);
            }
        }
        match is {
            Some(a) => Ok(read(a)),
            None => Ok(Some(held_last(work, o, (n, was), self.version)?)),
        }
    }
}

/// What an object last held of an attribute, as a version declared it,
/// which a later one drops or retypes: the last value its events wrote of
/// it, by the name each one's version gave it.
fn held_last(
    work: &World<'_>,
    o: &Object,
    (a, spec): (&str, &crate::model::Attribute),
    version: i64,
) -> Result<Value, NotRun> {
    let declares = |k: i64| -> Result<bool, NotRun> {
        Ok(work
            .library_at(k)
            .type_(&object_type_then(work, o, k)?)
            .and_then(|t| t.attribute(a))
            .is_some_and(|s| s.declared == spec.declared && s.many == spec.many))
    };
    for e in work.events_of(&o.id)?.iter().rev() {
        let under = written_under(e);
        let name = if under <= version {
            name_then(work, o, under, version, a)?
        } else {
            let mut kept = true;
            for k in version + 1..=under {
                kept = kept && declares(k)?;
            }
            if !kept {
                continue;
            }
            a.to_string()
        };
        if let Some(v) = e.payload["wrote"].get(&name).filter(|v| !v.is_null())
            && let Ok(v) = wire::decode(v, &spec.declared, spec.many, work.library_at(version))
        {
            return Ok(v);
        }
    }
    Ok(Value::Absent)
}

/// A request filed for approval instead of executed (`DESIGN.md` §9): it is
/// checked as a request is short of the object's state and the guards, its
/// occurred time held to the transition's bound now, when the store is
/// told; it creates a proposal, `PENDING`, which `Satisfied` names.
fn file(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
) -> Result<(Verdict, Option<Change>), Stop> {
    let lib = world.lib;
    let who = request_who(world, req)?;
    let (tn, oid) = match &req.object_id {
        Some(id) => match world.get(id)? {
            None => return refused(Verdict::NotFound),
            // an object named beside a type is found only as one of that
            // type's family, so a tool bound to a type takes no other type's
            // object of the id it is given (D644)
            Some(o) if req.type_.as_deref().is_some_and(|t| !lib.is_a(&o.type_, t)) => {
                return refused(Verdict::NotFound);
            }
            Some(o) => (o.type_.clone(), Some(id.clone())),
        },
        None => match &req.type_ {
            Some(t) => (t.clone(), None),
            None => {
                return refused(Verdict::UnknownTransition {
                    transition: req.transition.clone(),
                });
            }
        },
    };
    let unknown = || Verdict::UnknownTransition {
        transition: req.transition.clone(),
    };
    let Some(t) = lib.type_(&tn) else {
        return refused(unknown());
    };
    if let Some(what) = t.beyond.first() {
        return stop_not_run(what.clone());
    }
    let x = match t.transition(&req.transition) {
        Some(x) if (x.kind == Kind::Initial) == oid.is_none() => x,
        _ => return refused(unknown()),
    };
    stale(world, req)?;
    if !x.proposable {
        return refused(Verdict::NotProposable);
    }
    // its inputs as a request checks them: taken, of their type, naming
    // what exists, and none left out
    let mut wrong: Vec<(String, InputReason)> = req
        .inputs
        .keys()
        .filter(|k| !takes(x, k))
        .map(|k| (k.clone(), InputReason::UnknownInput))
        .collect();
    // whether an input the transition does not take, or one not of its type,
    // is among them, which the request refuses before a list past its limit;
    // a reference naming nothing, a blank text and an input left out it
    // refuses after (`DESIGN.md` §6)
    let mut early = !wrong.is_empty();
    // each entry's faults of a list an each takes, and a list past its limit,
    // as a request reads them (ADR-0290)
    let mut faults: Vec<EntryFault> = Vec::new();
    let mut over: Option<(String, i64)> = None;
    for (k, raw) in &req.inputs {
        if wrong.iter().any(|(w, _)| w == k) {
            continue;
        }
        let Some((declared, many, media)) = input_type(t, x, k) else {
            continue;
        };
        if let Declared::Entries(e) = declared {
            match read_entries(raw, e, world, true)? {
                EntriesRead::Absent | EntriesRead::Read(_) => {}
                EntriesRead::Wrong(reason, at) => {
                    wrong.push((k.clone(), reason));
                    faults.extend(at);
                    early = true;
                }
                EntriesRead::Over => {
                    over.get_or_insert((k.clone(), e.limit));
                }
            }
            continue;
        }
        match wire::decode(raw, declared, many, lib) {
            Ok(v) if !media_taken(media, &v) => {
                wrong.push((k.clone(), InputReason::WrongMediaType));
                early = true;
            }
            // a text marked `not_blank` is refused blank as the request would
            // be (ADR-0257)
            Ok(Value::Text(s)) if s.trim().is_empty() && not_blank_input(t, x, k) => {
                wrong.push((k.clone(), InputReason::Malformed));
            }
            Ok(v) => {
                if let Declared::Reference(target) = declared {
                    let ids: Vec<&Value> = match &v {
                        Value::Set(items) => items.iter().collect(),
                        Value::Absent => Vec::new(),
                        one => vec![one],
                    };
                    let mut fits = true;
                    for i in &ids {
                        fits &= match i {
                            Value::Object(id) => {
                                world.get(id)?.is_some_and(|o| lib.is_a(&o.type_, target))
                            }
                            _ => false,
                        };
                    }
                    if !fits {
                        wrong.push((k.clone(), InputReason::NoSuchObject));
                    }
                }
            }
            Err(e) => {
                wrong.push((k.clone(), e.1));
                early = true;
            }
        }
    }
    let given = |k: &String| req.inputs.get(k).is_some_and(|v| !v.is_null());
    let mut missing: Vec<(String, InputReason)> = x
        .required_inputs
        .iter()
        .filter(|k| !given(k))
        .filter(|k| {
            t.attribute(k)
                .is_none_or(|a| !a.optional && a.default.is_none())
        })
        .map(|k| (k.clone(), InputReason::Missing))
        .collect();
    missing.extend(
        x.inputs
            .iter()
            .filter(|(k, spec)| !given(k) && !spec.optional && spec.default.is_none())
            .map(|(k, _)| (k.clone(), InputReason::Missing)),
    );
    // in the order the request refuses them (`DESIGN.md` §6): an input the
    // transition does not take or not of its type, every other input at
    // fault named with it; then a list past its limit (ADR-0290 decision 4);
    // then a reference naming nothing, a blank text or an input left out
    let refuse = |wrong: Vec<(String, InputReason)>, entries: Vec<EntryFault>| {
        let (inputs, reasons) = wrong.into_iter().unzip();
        refused(Verdict::InvalidInput {
            inputs,
            reasons,
            entries,
        })
    };
    if !early && let Some((k, limit)) = over {
        return refused(Verdict::OverLimit {
            loop_: format!("each {k}"),
            bound: limit,
        });
    }
    wrong.extend(missing);
    if !wrong.is_empty() {
        return refuse(wrong, faults);
    }
    if let Some(occurred) = req.occurred_at {
        let within = x
            .backdating_limit
            .as_deref()
            .and_then(parse_duration)
            .is_some_and(|limit| world.now - limit <= occurred && occurred <= world.now);
        if !within {
            return refused(Verdict::Unsatisfied {
                clause: "occurred_within".into(),
                remedy: Some(Remedy::SelfServiceable),
            });
        }
    }
    // a second pending proposal from the same proposer, of the same
    // transition on the same object, refused naming the pending one, which a
    // reviewer's queue filled with (E32, ADR-0211 decision 5); another
    // proposer's is taken, each proposal its proposer's record, and one past
    // its expiry pending no longer
    if let Some(target) = &oid {
        let pending = BTreeSet::from(["PENDING".to_string()]);
        let on = [("target".to_string(), Value::Text(target.clone()))];
        let same = world
            .of_type_where(PROPOSAL, Some(&pending), &on)?
            .into_iter()
            .find(|p| {
                p.attr("target") == Value::Text(target.clone())
                    && p.attr("transition") == Value::Text(req.transition.clone())
                    && p.attr("proposer") == Value::Text(who.id.clone())
                    && !matches!(p.attr("expires_at"), Value::Timestamp(e) if e <= world.now)
            })
            .map(|p| p.id.clone());
        if let Some(pending) = same {
            return refused_naming(
                Verdict::Unsatisfied {
                    clause: "proposal_pending".into(),
                    remedy: Some(Remedy::Dependent),
                },
                &pending,
            );
        }
    }
    let Some(pt) = lib.type_(PROPOSAL) else {
        return stop_not_run("a store without the built-in Proposal");
    };
    let position = alloc.position();
    alloc.txn();
    let id = alloc.object_id(PROPOSAL);
    let mut attrs = BTreeMap::new();
    if let Some(target) = &oid {
        attrs.insert("target".to_string(), Value::Text(target.clone()));
    }
    attrs.insert("target_type".into(), Value::Text(tn.clone()));
    attrs.insert("transition".into(), Value::Text(req.transition.clone()));
    attrs.insert(
        "inputs".into(),
        Value::Text(Json::Object(req.inputs.clone().into_iter().collect()).to_string()),
    );
    // the proposer by its identity, as every event names its actor, however
    // the request named it (D611)
    attrs.insert("proposer".into(), Value::Text(who.id.clone()));
    if let Some(c) = &req.context {
        attrs.insert("context".into(), Value::Text(c.clone()));
    }
    if let Some(occurred) = req.occurred_at {
        attrs.insert("occurred".into(), Value::Timestamp(occurred));
    }
    attrs.insert("filed_at".into(), Value::Timestamp(world.now));
    if let Some(expiry) = req.expires_at {
        attrs.insert("expires_at".into(), Value::Timestamp(expiry));
    }
    let mut o = Object {
        id: id.clone(),
        type_: PROPOSAL.into(),
        state: "PENDING".into(),
        version: 0,
        attrs,
        created_at: world.now,
        created_by_kind: who.kind.clone(),
        order: world.next_order()?,
        superseded_by: None,
        parts: crate::world::Parts::default().held(),
        state_source: None,
        created_dated: true,
        recorded_from: world.now,
    };
    record_spans(lib, pt, &mut o, None, position, world.now, &who)?;
    o.version = 1;
    let event = Event {
        position,
        retries: 0,
        batch: None,
        object_id: id.clone(),
        object_seq: 1,
        transition: "propose".into(),
        from_state: None,
        to_state: "PENDING".into(),
        changes_state: true,
        source: "observed".into(),
        actor_id: who.id.clone(),
        actor_kind: who.kind.clone(),
        principal: who.principal.clone(),
        cause: None,
        declaration_version: world.lib.version,
        recorded_at: world.now,
        occurred_at: Some(world.now),
        context: req.context.clone(),
        imported: false,
        // what it wrote, its whole record, which it makes (ADR-0209
        // decision 1)
        payload: crate::world::with_wrote(
            json!({ "inputs": req.inputs }),
            crate::world::wrote_between(&BTreeMap::new(), &o.attrs),
        ),
        reads: json!({}),
    };
    Ok((
        Verdict::Satisfied {
            object_id: id,
            version: 1,
            events: vec![position],
            created: Vec::new(),
            flags: Vec::new(),
            replayed: false,
        },
        Some(Change {
            writes: vec![(o, true, event)],
            index: Vec::new(),
            admitted: Vec::new(),
            discharged: Vec::new(),
            redacted: Vec::new(),
            ..Change::default()
        }),
    ))
}

/// A built-in object's event as the store records it: its spans, its
/// version, and the event itself, by the actor asking now.
#[allow(clippy::too_many_arguments)]
fn store_event(
    lib: &Library,
    t: &Type,
    o: &mut Object,
    before: Option<&Vec<(String, Value)>>,
    was: &BTreeMap<String, Value>,
    from_state: Option<String>,
    transition: &str,
    position: i64,
    now: i64,
    who: &Who,
    mut payload: Json,
) -> Result<Event, NotRun> {
    record_spans(lib, t, o, before, position, now, who)?;
    o.version += 1;
    // what it wrote (ADR-0209 decision 1)
    payload = crate::world::with_wrote(payload, crate::world::wrote_between(was, &o.attrs));
    Ok(Event {
        position,
        retries: 0,
        batch: None,
        object_id: o.id.clone(),
        object_seq: o.version,
        transition: transition.to_string(),
        changes_state: from_state.as_deref() != Some(o.state.as_str()),
        from_state,
        to_state: o.state.clone(),
        source: "observed".into(),
        actor_id: who.id.clone(),
        actor_kind: who.kind.clone(),
        principal: who.principal.clone(),
        cause: None,
        declaration_version: lib.version,
        recorded_at: now,
        occurred_at: Some(now),
        context: None,
        imported: false,
        payload,
        reads: json!({}),
    })
}

/// A change's source, its reference and its digest.
struct ChangeSource {
    files: Vec<(String, String)>,
    reference: String,
    digest: String,
    /// The references it cites, where it gives them (ADR-0159).
    evidence: Option<Vec<Json>>,
}

/// Whether a cited reference is of its form (`library-api.md` §5,
/// `EvidenceRef`, ADR-0159): a metric read's arguments, `{metric, bind?,
/// keep?, over?, filter?}`, or a diagnostics read's, `{diagnostics, over}`,
/// the window as `over`, each duration one the reads take.
fn reference_formed(r: &Json) -> bool {
    let Some(r) = r.as_object() else {
        return false;
    };
    let text = |k: &str| r.get(k).and_then(Json::as_str);
    let named = |k: &str| text(k).is_some_and(|n| !n.trim().is_empty());
    let duration = |k: &str| text(k).is_some_and(|d| crate::value::parse_duration(d).is_some());
    if r.contains_key("metric") {
        named("metric")
            && r.keys()
                .all(|k| ["metric", "bind", "keep", "over", "filter"].contains(&k.as_str()))
            && r.get("bind").is_none_or(Json::is_object)
            && r.get("keep").is_none_or(|k| {
                k.as_array()
                    .is_some_and(|ds| ds.iter().all(|d| d.as_str().is_some_and(|d| !d.is_empty())))
            })
            && (!r.contains_key("over") || duration("over"))
            && (!r.contains_key("filter") || text("filter").is_some())
    } else {
        named("diagnostics")
            && duration("over")
            && r.keys()
                .all(|k| ["diagnostics", "over"].contains(&k.as_str()))
    }
}

/// A change's source from the wire: each file's name to its text, and its
/// reference, refused where empty, longer than 512 characters, or holding a
/// control character (ADR-0135).
fn change_source(req: &Request) -> Result<ChangeSource, Stop> {
    // each input wrong, missing where it was not sent, as any input is (the
    // guides' audit G-44)
    let mut wrong: Vec<(String, InputReason)> = Vec::new();
    let why = |k: &str| match req.inputs.get(k) {
        None | Some(Json::Null) => InputReason::Missing,
        Some(_) => InputReason::Malformed,
    };
    let source: Vec<(String, String)> = match req.inputs.get("source") {
        // each file under the name it declares, a module's or its examples',
        // which the digest is computed over (ADR-0135, ADR-0155), or a file
        // its examples read under its file name, at least one of the version's
        // own (ADR-0232 decision 1); a file that does not parse is the dry
        // run's to report
        Some(Json::Object(files))
            if files.keys().any(|n| !crate::source::is_carried(n))
                && files.iter().all(|(n, t)| {
                    t.as_str().is_some_and(|t| {
                        crate::source::is_carried(n)
                            || crate::source::name_of(t).is_none_or(|declared| declared == *n)
                    })
                }) =>
        {
            files
                .iter()
                .map(|(n, t)| (n.clone(), t.as_str().unwrap_or_default().to_string()))
                .collect()
        }
        _ => {
            wrong.push(("source".to_string(), why("source")));
            Vec::new()
        }
    };
    let reference = match req.inputs.get("source_ref") {
        Some(Json::String(r))
            if (1..=512).contains(&r.chars().count()) && !r.chars().any(char::is_control) =>
        {
            r.clone()
        }
        _ => {
            wrong.push(("source_ref".to_string(), why("source_ref")));
            String::new()
        }
    };
    let evidence = match req.inputs.get("evidence") {
        None => None,
        Some(Json::Array(refs)) if refs.iter().all(reference_formed) => Some(refs.clone()),
        Some(_) => {
            wrong.push(("evidence".to_string(), InputReason::Malformed));
            None
        }
    };
    let unknown: Vec<String> = req
        .inputs
        .keys()
        .filter(|k| !["source", "source_ref", "evidence"].contains(&k.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return refused(Verdict::invalid_input(
            unknown.into_iter().map(|k| (k, InputReason::UnknownInput)),
        ));
    }
    if !wrong.is_empty() {
        return refused(Verdict::invalid_input(wrong));
    }
    let Some(digest) = crate::source::digest(&source) else {
        return refused(Verdict::invalid_input([(
            "source".to_string(),
            InputReason::Malformed,
        )]));
    };
    Ok(ChangeSource {
        files: source,
        reference,
        digest,
        evidence,
    })
}

/// A request on a change to the declaration (`DESIGN.md` §9, ADR-0155):
/// `draft` and `revise` take the source and its reference; `submit` and
/// `refresh` run the dry run and attach its report, refused while it finds
/// anything fatal; `reopen`, `reject` and `withdraw` move it on; and
/// `supersede` and `publish`, the approval, are refused `not requestable`,
/// each the `publish` operation's (ADR-0196 decision 7).
fn decide_change(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
    answers: &BTreeMap<String, String>,
    prepared: Option<&crate::publish::Prepared>,
) -> Result<(Verdict, Option<Change>), Stop> {
    let lib = world.lib;
    let who = request_who(world, req)?;
    let Some(t) = lib.type_(DECLARATION_CHANGE) else {
        return stop_not_run("a store without the built-in DeclarationChange");
    };
    let xn = req.transition.as_str();
    let held = world.get_if(req.object_id.as_deref())?;
    // a type named beside the id holds a change as it holds a declared
    // type's object, so a tool bound to another type decides none (the
    // audit's write path R-01)
    if held.is_some()
        && req
            .type_
            .as_deref()
            .is_some_and(|tn| !lib.is_a(DECLARATION_CHANGE, tn))
    {
        return refused(Verdict::NotFound);
    }
    // the change's own record, which its event extends
    if let Some(h) = held {
        world.parts(h)?;
    }
    let unknown = || Verdict::UnknownTransition {
        transition: req.transition.clone(),
    };
    let (from, to): (&[&str], &str) = match (xn, held.is_some()) {
        ("draft", false) => (&[], "DRAFTED"),
        ("revise", true) => (&["DRAFTED"], "DRAFTED"),
        ("reopen", true) => (&["SUBMITTED"], "DRAFTED"),
        ("submit", true) => (&["DRAFTED"], "SUBMITTED"),
        ("refresh", true) => (&["SUBMITTED"], "SUBMITTED"),
        ("reject", true) => (&["SUBMITTED"], "REJECTED"),
        ("withdraw", true) => (&["DRAFTED", "SUBMITTED"], "WITHDRAWN"),
        ("supersede", true) => {
            stale(world, req)?;
            return refused(Verdict::NotRequestable {
                parents: vec!["publish".into()],
            });
        }
        // the approval is its own operation, `publish`, as a supersession
        // is a publish's (ninth production review N-2, ADR-0196 decision 7)
        ("publish", true) => {
            stale(world, req)?;
            return refused(Verdict::NotRequestable {
                parents: vec!["publish".into()],
            });
        }
        _ => return refused(unknown()),
    };
    stale(world, req)?;
    if let Some(h) = held
        && !from.contains(&h.state.as_str())
    {
        return refused(Verdict::Unavailable {
            state: h.state.clone(),
        });
    }
    // a change another actor drafted is moved on only by one that may approve
    // the next version, as approving it is refused (ninth production review
    // N-1, ADR-0196 decision 5)
    if let Some(h) = held
        && matches!(
            xn,
            "revise" | "submit" | "reopen" | "refresh" | "withdraw" | "reject"
        )
        && h.attr("drafted_by") != Value::Text(who.id.clone())
        && !crate::store::may_approve(lib, &who.kind)
        && !crate::store::is_the_operator(world, &req.actor)?
    {
        return refused_naming(
            Verdict::InvariantViolated {
                failures: vec![crate::verdict::InvariantFailure {
                    object_id: Some(h.id.clone()),
                    type_: DECLARATION_CHANGE.to_string(),
                    invariant: "publish_taken_by".to_string(),
                    remedy: Some(Remedy::Delegable),
                }],
                remedy: Some(Remedy::Delegable),
            },
            &h.id,
        );
    }
    let now = world.now;
    let mut o = match held {
        Some(h) => h.clone(),
        None => Object {
            id: String::new(),
            type_: DECLARATION_CHANGE.into(),
            state: to.into(),
            version: 0,
            attrs: BTreeMap::new(),
            created_at: now,
            created_by_kind: who.kind.clone(),
            order: world.next_order()?,
            superseded_by: None,
            parts: crate::world::Parts::default().held(),
            state_source: None,
            created_dated: true,
            recorded_from: now,
        },
    };
    let before = held.map(|h| tracked_values(lib, t, h));
    let from_state = held.map(|h| h.state.clone());
    let was = held.map(|h| h.attrs.clone()).unwrap_or_default();
    let mut payload = json!({});
    match xn {
        "draft" | "revise" => {
            let ChangeSource {
                files: source,
                reference,
                digest,
                evidence,
            } = change_source(req)?;
            let files: serde_json::Map<String, Json> = source
                .into_iter()
                .map(|(n, t)| (n, Json::String(t)))
                .collect();
            o.attrs.insert(
                "source".into(),
                Value::Text(Json::Object(files).to_string()),
            );
            o.attrs
                .insert("source_ref".into(), Value::Text(reference.clone()));
            o.attrs
                .insert("source_digest".into(), Value::Text(digest.clone()));
            o.attrs
                .insert("base_version".into(), Value::Int(lib.version));
            if xn == "draft" {
                o.attrs
                    .insert("drafted_by".into(), Value::Text(who.id.clone()));
                o.attrs
                    .insert("drafted_by_kind".into(), Value::Text(who.kind.clone()));
            }
            payload = json!({ "source_ref": reference, "source_digest": digest });
            // the references it cites, replaced where it gives them and kept
            // where it does not (DESIGN.md §5.4); what a submission read
            // goes with the submission (ADR-0159)
            let cites = match &evidence {
                Some(refs) => Some(refs.clone()),
                None => match o.attr("evidence") {
                    Value::Text(t) => serde_json::from_str::<Json>(&t)
                        .ok()
                        .and_then(|e| e["cites"].as_array().cloned()),
                    _ => None,
                },
            };
            match cites {
                Some(refs) => {
                    o.attrs.insert(
                        "evidence".into(),
                        Value::Text(json!({ "cites": refs }).to_string()),
                    );
                }
                None => {
                    o.attrs.remove("evidence");
                }
            }
            if let Some(refs) = evidence {
                payload["evidence"] = Json::Array(refs);
            }
        }
        "submit" | "refresh" => {
            // the dry run prepared on a read beside the writes, where the
            // change and the store's version are what that read saw, and
            // computed here otherwise (DRYRUN-LOCK)
            let report = match prepared.filter(|p| {
                p.change == o.id
                    && Some(p.change_version) == held.map(|h| h.version)
                    && p.at == world.lib.version
            }) {
                Some(p) => p.report.clone(),
                None => {
                    let (source, source_ref, source_digest) = crate::publish::draft_of(&o);
                    crate::publish::dry_run(
                        world,
                        &crate::publish::Draft {
                            change_id: Some(&o.id),
                            source: &source,
                            source_ref: Some(&source_ref),
                            source_digest: Some(&source_digest),
                            actor: &req.actor,
                        },
                    )?
                }
            };
            if report.fatal() {
                return refused(Verdict::Unsatisfied {
                    clause: "dry_run_clean".into(),
                    remedy: Some(Remedy::UnreachableFromHere),
                });
            }
            o.attrs.insert(
                "report".into(),
                Value::Text(crate::publish::report_json(&report).to_string()),
            );
            // each reference it cites, read as the store stands, kept as it
            // answered, a refusal as the value it is (ADR-0097 §5, ADR-0159)
            if let Value::Text(t) = o.attr("evidence")
                && let Some(cites) = serde_json::from_str::<Json>(&t)
                    .ok()
                    .and_then(|e| e["cites"].as_array().cloned())
            {
                let mut read = Vec::new();
                for r in &cites {
                    read.push(evidence_read(world, answers, r)?);
                }
                o.attrs.insert(
                    "evidence".into(),
                    Value::Text(json!({ "cites": cites, "read": read }).to_string()),
                );
            }
        }
        _ => {}
    }
    let position = alloc.position();
    alloc.txn();
    if held.is_none() {
        o.id = alloc.object_id(DECLARATION_CHANGE);
    }
    o.state = to.into();
    let mut event = store_event(
        lib,
        t,
        &mut o,
        before.as_ref(),
        &was,
        from_state,
        xn,
        position,
        now,
        &who,
        payload,
    )?;
    event.context = req.context.clone();
    let id = o.id.clone();
    let version = o.version;
    Ok((
        Verdict::Satisfied {
            object_id: id,
            version,
            events: vec![position],
            created: Vec::new(),
            flags: Vec::new(),
            replayed: false,
        },
        Some(Change {
            writes: vec![(o, held.is_none(), event)],
            ..Change::default()
        }),
    ))
}

/// One cited reference read as the store stands, with its as-of time: a
/// metric's page or a type's diagnostics, or the refusal of either, a value
/// (ADR-0159, ADR-0160).
fn evidence_read(
    world: &World<'_>,
    answers: &BTreeMap<String, String>,
    reference: &Json,
) -> Result<Json, Stop> {
    // a diagnostics read, its window as `over` (ADR-0159, ADR-0160)
    if let Some(type_) = reference["diagnostics"].as_str() {
        let window = reference["over"]
            .as_str()
            .and_then(crate::value::parse_duration)
            .unwrap_or(0);
        let mut out = match crate::diagnostics::diagnostics(world, type_, window)
            .map_err(Stop::NotRun)?
        {
            Ok(found) => json!({
                "diagnostics": found.iter().map(crate::diagnostics::Diagnostic::json).collect::<Vec<_>>(),
                "refused": Json::Null,
            }),
            Err(why) => json!({ "diagnostics": [], "refused": why }),
        };
        out["reference"] = reference.clone();
        out["as_of"] = json!(crate::value::timestamp_text(world.now));
        return Ok(out);
    }
    let Some(name) = reference["metric"].as_str() else {
        return stop_not_run("a cited reference that names neither a metric nor diagnostics");
    };
    let bind: BTreeMap<String, Json> = reference["bind"]
        .as_object()
        .map(|b| b.clone().into_iter().collect())
        .unwrap_or_default();
    let keep: Option<Vec<String>> = reference["keep"].as_array().map(|ds| {
        ds.iter()
            .filter_map(|d| d.as_str().map(str::to_string))
            .collect()
    });
    let over = reference["over"]
        .as_str()
        .and_then(crate::value::parse_duration);
    let page = crate::metric::page(
        world,
        Some(answers),
        name,
        &bind,
        keep.as_deref(),
        over,
        reference["filter"].as_str(),
    )
    .map_err(Stop::NotRun)?;
    let mut out = crate::metric::page_json(&page);
    out["reference"] = reference.clone();
    out["as_of"] = json!(crate::value::timestamp_text(world.now));
    Ok(out)
}

/// A decision on a proposal (`DESIGN.md` §9): `reject` and `withdraw` end
/// it; `approve` executes the request it holds as the approver, every guard
/// evaluated now under the rules in force, its occurred time's bound
/// measured from the filing. A refused approval returns the request's
/// verdict and leaves the proposal pending; an applied one records the
/// proposal's `approve` first, then the target's event and what it causes,
/// and `Satisfied` names the target. A decision on a proposal no longer
/// pending is refused as `unavailable`, and so is an approval from its
/// expiry on, naming the state `expired`.
fn decide_proposal(
    world: &World<'_>,
    alloc: &mut Allocator,
    req: &Request,
    answers: &BTreeMap<String, String>,
    checking: &Checking,
) -> Result<(Verdict, Option<Change>), Stop> {
    let lib = world.lib;
    let who = request_who(world, req)?;
    let Some(p) = world.get_if(req.object_id.as_deref())? else {
        return refused(Verdict::NotFound);
    };
    // a type named beside the id holds a proposal as it holds a declared
    // type's object (the audit's write path R-01)
    if req
        .type_
        .as_deref()
        .is_some_and(|tn| !lib.is_a(PROPOSAL, tn))
    {
        return refused(Verdict::NotFound);
    }
    let Some(pt) = lib.type_(PROPOSAL) else {
        return stop_not_run("a store without the built-in Proposal");
    };
    let to = match req.transition.as_str() {
        "approve" => "EXECUTED",
        "reject" => "REJECTED",
        "withdraw" => "WITHDRAWN",
        // only a publish or an erasure invalidates a proposal
        "invalidate" => {
            stale(world, req)?;
            return refused(Verdict::NotRequestable {
                parents: Vec::new(),
            });
        }
        _ => {
            return refused(Verdict::UnknownTransition {
                transition: req.transition.clone(),
            });
        }
    };
    stale(world, req)?;
    if p.state != "PENDING" {
        return refused(Verdict::Unavailable {
            state: p.state.clone(),
        });
    }
    // a proposal is decided by those who may take its transition: a
    // rejection, and a withdrawal by another than its proposer, by a kind its
    // transition's `taken_by` does not name is refused as approving it would
    // be (fifth production review, ADR-0191 decision 1)
    if to != "EXECUTED" {
        let text = |a: &str| match p.attr(a) {
            Value::Text(t) => Some(t),
            _ => None,
        };
        let (tn, xn) = (
            text("target_type").unwrap_or_default(),
            text("transition").unwrap_or_default(),
        );
        let own = to == "WITHDRAWN"
            && text("proposer")
                .map(|by| resolve_actor(world, &by))
                .transpose()?
                .flatten()
                .is_some_and(|by| by.id == who.id);
        if !own
            && let Some(x) = lib.type_(&tn).and_then(|t| t.transition(&xn))
            && !x.taken_by.is_empty()
            && !x.taken_by.contains(&who.kind)
        {
            let remedy = Some(Remedy::Delegable);
            return refused(Verdict::InvariantViolated {
                failures: vec![InvariantFailure {
                    object_id: text("target"),
                    type_: tn,
                    invariant: crate::model::taken_by_names(&xn).1,
                    remedy,
                }],
                remedy,
            });
        }
    }
    if to == "EXECUTED"
        && let Value::Timestamp(expiry) = p.attr("expires_at")
        && world.now >= expiry
    {
        return refused(Verdict::Unavailable {
            state: "expired".into(),
        });
    }
    // the proposed object as its approver read it: one moved since is
    // refused `stale`, so what a person approves is what runs (tenth
    // production review)
    if to == "EXECUTED"
        && let Some(read) = req.target_version
        && let Value::Text(target) = p.attr("target")
        && let Some(now) = world.get(&target)?.map(|o| o.version)
        && now != read
    {
        return refused(Verdict::Stale {
            expected: read,
            actual: now,
        });
    }
    // the proposal's own event, first
    let position = alloc.position();
    alloc.txn();
    // the proposal's own record, which its decision extends
    world.parts(p)?;
    let mut decided = p.clone();
    let before = tracked_values(lib, pt, &decided);
    decided.state = to.into();
    let wrote = crate::world::wrote_between(&p.attrs, &decided.attrs);
    record_spans(
        lib,
        pt,
        &mut decided,
        Some(&before),
        position,
        world.now,
        &who,
    )?;
    decided.version += 1;
    let event = Event {
        position,
        retries: 0,
        batch: None,
        object_id: p.id.clone(),
        object_seq: decided.version,
        transition: req.transition.clone(),
        from_state: Some("PENDING".into()),
        to_state: to.into(),
        changes_state: true,
        source: "observed".into(),
        actor_id: who.id.clone(),
        actor_kind: who.kind.clone(),
        principal: who.principal.clone(),
        cause: None,
        declaration_version: world.lib.version,
        recorded_at: world.now,
        occurred_at: Some(world.now),
        context: req.context.clone(),
        imported: false,
        payload: crate::world::with_wrote(json!({}), wrote),
        reads: json!({}),
    };
    if to != "EXECUTED" {
        return Ok((
            Verdict::Satisfied {
                object_id: p.id.clone(),
                version: decided.version,
                events: vec![position],
                created: Vec::new(),
                flags: Vec::new(),
                replayed: false,
            },
            Some(Change {
                writes: vec![(decided, false, event)],
                index: Vec::new(),
                admitted: Vec::new(),
                discharged: Vec::new(),
                redacted: Vec::new(),
                ..Change::default()
            }),
        ));
    }
    let text = |a: &str| match p.attr(a) {
        Value::Text(t) => Some(t),
        _ => None,
    };
    let held = Request {
        transition: text("transition").unwrap_or_default(),
        actor: req.actor.clone(),
        object_id: text("target"),
        type_: if text("target").is_some() {
            None
        } else {
            text("target_type")
        },
        inputs: text("inputs")
            .and_then(|i| serde_json::from_str::<BTreeMap<String, Json>>(&i).ok())
            .unwrap_or_default(),
        occurred_at: match p.attr("occurred") {
            Value::Timestamp(t) => Some(t),
            _ => None,
        },
        propose: false,
        expires_at: None,
        expected_version: None,
        target_version: None,
        principal: req.principal.clone(),
        idempotency_key: None,
        // the proposer's reason, which its execution records
        context: text("context"),
    };
    let filed_at = match p.attr("filed_at") {
        Value::Timestamp(t) => Some(t),
        _ => None,
    };
    let (verdict, change) = decide_or_stop(
        world,
        alloc,
        &held,
        answers,
        filed_at,
        checking,
        Some(position),
    )
    .map_err(|stop| match stop {
        Stop::Refused(v, mut r) => {
            r.approving = Some(Box::new((p.id.clone(), held.clone())));
            Stop::Refused(v, r)
        }
        other => other,
    })?;
    let Some(mut change) = change else {
        return Ok((verdict, None));
    };
    change.writes.insert(0, (decided, false, event));
    Ok((
        match verdict {
            Verdict::Satisfied {
                object_id,
                version,
                mut events,
                flags,
                ..
            } => {
                events.push(position);
                events.sort_unstable();
                Verdict::Satisfied {
                    object_id,
                    version,
                    events,
                    created: Vec::new(),
                    flags,
                    replayed: false,
                }
            }
            other => other,
        },
        Some(change),
    ))
}

/// Each observation in the subject's collections whose kind has a personal
/// field, corrected ones included, forgotten in ascending id order, passing
/// the erasure's reason (`declaration-syntax.md` §6.8).
fn forget_observations(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    t: &Type,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(), Stop> {
    for (_, kind) in &t.observations {
        if ctx
            .work
            .lib
            .type_(kind)
            .and_then(|k| k.transition("forget"))
            .is_none()
        {
            continue; // a kind with no personal field has nothing to forget
        }
        let subject = Value::Object(id.to_string());
        // its observations by their subject's column, never the kind whole
        // (the audit's cost B10)
        let ids: Vec<String> = ctx
            .work
            .of_type_where(kind, None, &[("subject".to_string(), subject.clone())])?
            .iter()
            .filter(|x| x.attr("subject") == subject)
            .map(|x| x.id.clone())
            .collect();
        let reason = inputs
            .get("reason")
            .cloned()
            .unwrap_or_else(|| Value::Text("erasure".into()));
        for x in ids {
            take(
                ctx,
                alloc,
                kind,
                "forget",
                Some(x),
                [("reason".to_string(), reason.clone())].into(),
                depth + 1,
            )?;
        }
    }
    // and its labels' notes, corrected ones included, on its own event as
    // no transition (declaration-syntax.md §6.8)
    let subject = Value::Object(id.to_string());
    // its labels by their subject's column, never every label (the audit's
    // cost B10)
    let labels: Vec<String> = ctx
        .work
        .of_type_where(
            crate::model::LABEL,
            None,
            &[("subject".to_string(), subject.clone())],
        )?
        .iter()
        .filter(|l| l.attr("subject") == subject && l.attr("note") != Value::Absent)
        .map(|l| l.id.clone())
        .collect();
    for l in labels {
        // each with a `redact` event of its own, caused by the erasure, its
        // version advanced, as every object whose value an erasure redacts
        // (DESIGN.md §8, the audit's write path A-01)
        let Some(held) = ctx.work.get(&l)? else {
            continue;
        };
        ctx.work.parts(held)?;
        let mut label = held.clone();
        let was = label.attrs.clone();
        label.attrs.remove("note");
        label.version += 1;
        let position = alloc.position();
        let wrote = ctx.work.wrote_apart(&l, &was, &label.attrs);
        let event = redact_event(
            ctx,
            &label,
            position,
            crate::world::with_wrote(json!({ "redacted": ["note"] }), wrote),
        );
        ctx.work.appended.push(event.clone());
        ctx.events.push(event);
        ctx.work.insert(label)?;
        ctx.erased.entry(l).or_default().insert("note".into());
    }
    Ok(())
}

/// The event an erasure records on another object whose value it redacts:
/// source `erased`, caused by the erasure, its state unchanged
/// (`DESIGN.md` §8, ADR-0147).
fn redact_event(ctx: &Ctx<'_>, o: &Object, position: i64, payload: Json) -> Event {
    Event {
        position,
        retries: 0,
        batch: None,
        object_id: o.id.clone(),
        object_seq: o.version,
        transition: "redact".into(),
        from_state: Some(o.state.clone()),
        to_state: o.state.clone(),
        changes_state: false,
        source: "erased".into(),
        actor_id: ctx.who.id.clone(),
        actor_kind: ctx.who.kind.clone(),
        principal: ctx.who.principal.clone(),
        cause: ctx.causes.last().copied(),
        declaration_version: ctx.work.lib.version,
        recorded_at: ctx.work.now,
        occurred_at: Some(ctx.at),
        context: ctx.context.clone(),
        imported: false,
        payload,
        reads: json!({}),
    }
}

/// Every other member of the object's supersession chain, predecessors and
/// successors, each through its own type's erasure, given the inputs it
/// takes of the requested erasure's; a member with nothing personal declares
/// no erasure and is passed over, and a member's refusal refuses the request
/// as a group erasure (ADR-0087, ADR-0146, ADR-0147).
fn erase_chain(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(), Stop> {
    // the group walked once, by the erasure that began it, since each
    // member's erasure walking it again holds the writer (sixth production
    // review, ADR-0192 decision 7)
    if ctx.in_group {
        return Ok(());
    }
    ctx.in_group = true;
    #[cfg(test)]
    GROUP_WALKS.with(|n| n.set(n.get() + 1));
    let mut chain = BTreeSet::new();
    let mut todo = vec![id.to_string()];
    while let Some(cur) = todo.pop() {
        if !chain.insert(cur.clone()) {
            continue;
        }
        if let Some(next) = ctx.work.get(&cur)?.and_then(|o| o.superseded_by.clone()) {
            todo.push(next);
        }
        // its predecessors, of the types whose states supersede, the only
        // ones that hold a successor
        // by the index on the successor's column, never each type whole,
        // since reading the types whole for each member holds the writer
        // (fifth production review, ADR-0191 decision 5)
        for (tn, t) in &ctx.work.lib.types {
            if t.states.iter().any(|(_, s)| s.superseding) {
                todo.extend(
                    ctx.work
                        .superseded_into(tn, &cur)?
                        .iter()
                        .map(|p| p.id.clone()),
                );
            }
        }
    }
    let mut members: Vec<(i64, String, String)> = Vec::new();
    for m in chain.iter().filter(|m| m.as_str() != id) {
        if let Some(o) = ctx.work.get(m)? {
            members.push((o.order, o.id.clone(), o.type_.clone()));
        }
    }
    members.sort();
    for (_, member, type_) in members {
        let member_erased = match ctx.work.get(&member)? {
            Some(o) => ctx.work.parts(o)?.erased,
            None => false,
        };
        if ctx.erased.contains_key(&member) && member_erased {
            continue;
        }
        let Some((xn, x)) = ctx
            .work
            .lib
            .type_(&type_)
            .and_then(|mt| mt.transitions.iter().find(|(_, x)| x.kind == Kind::Erasure))
        else {
            continue;
        };
        let (xn, given) = (
            xn.clone(),
            inputs
                .iter()
                .filter(|(k, _)| x.inputs.iter().any(|(n, _)| n == *k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        take(
            ctx,
            alloc,
            &type_,
            &xn,
            Some(member.clone()),
            given,
            depth + 1,
        )
        .map_err(|s| call_refused(s, "group erasure".into(), &type_, Some(member.clone())))?;
    }
    ctx.in_group = false;
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// How many groups this thread's erasures walked (ADR-0192 decision 7).
    static GROUP_WALKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many supersession groups this thread's erasures walked.
#[cfg(test)]
pub fn group_walks() -> u64 {
    GROUP_WALKS.with(std::cell::Cell::get)
}

/// Whether an invariant fails on an object because this request erased what
/// it reads: the object's own attribute, or, one hop away, an object a
/// reference it reads names (§4.13, ADR-0147). `Ctx::erased` also holds the
/// labels and proposals an erasure redacted, which no reference names: a
/// reference names a type a module declares or imports (`flow-format.md`
/// §4.3), and no module declares the built-in `Proposal`.
fn erasure_broke(ctx: &Ctx<'_>, obj: &Object, n: &str) -> bool {
    let Some(t) = ctx.work.lib.type_(&obj.type_) else {
        return false;
    };
    let read = invariant_reads(t, n);
    if ctx
        .erased
        .get(&obj.id)
        .is_some_and(|e| e.iter().any(|a| read.contains(a)))
    {
        return true;
    }
    read.iter()
        .any(|r| matches!(obj.attr(r), Value::Object(other) if ctx.erased.contains_key(&other)))
}

/// The attributes an invariant reads, generated ones included: an
/// attribute's uniqueness, a state's requirement.
pub(crate) fn invariant_reads(t: &Type, n: &str) -> BTreeSet<String> {
    if n == IDENTITY_TAKEN {
        return t
            .actor_identity()
            .map(|(a, _)| BTreeSet::from([a.to_string()]))
            .unwrap_or_default();
    }
    if let Some(a) = n.strip_suffix("_unique") {
        return [a.to_string()].into();
    }
    if let Some(s) = n.strip_suffix("_invariant") {
        return t
            .states
            .iter()
            .find(|(name, _)| name.to_lowercase() == s)
            .map(|(_, st)| st.required_attributes.iter().cloned().collect())
            .unwrap_or_default();
    }
    let mut read = BTreeSet::new();
    if let Some((_, e)) = t.invariants.iter().find(|(name, _)| name == n) {
        names_read(e, &mut read);
    }
    read
}

/// A write whose right-hand side is an unsupplied optional input is skipped
/// (`DESIGN.md` §5.4).
fn unsupplied(e: &Expr, inputs: &BTreeMap<String, Value>, principal: Option<&str>) -> bool {
    // and the principal where the request names none, since no request need
    // name one (D687)
    match e {
        Expr::Path(base, k) => match &**base {
            Expr::Name(n) if n == "inputs" => !inputs.contains_key(k),
            Expr::Name(n) if n == "actor" => k == "principal" && principal.is_none(),
            _ => false,
        },
        _ => false,
    }
}

/// An expression as a step writes it, for naming a call.
fn dotted(e: &Expr) -> String {
    match e {
        Expr::Name(n) => n.clone(),
        Expr::Path(b, m) => format!("{}.{m}", dotted(b)),
        _ => "…".to_string(),
    }
}

/// The rule an effect's reads are recorded under in a refusal's read set
/// (ADR-0210 decision 5).
const EFFECT: &str = "effect";

/// How an effect's expression is evaluated: as a value, as a loop's filter,
/// or as a value written to a decimal of the scale given, whose quotient is
/// computed exactly and rounded once at that scale, half to even (§8.3, the
/// audit's values W4, ADR-0205 decision 1).
#[derive(Clone, Copy)]
enum Evaluated {
    Plain,
    Filtering,
    WrittenAt(u8),
}

#[allow(clippy::too_many_arguments)]
fn effect_value(
    ctx: &Ctx<'_>,
    t: &Type,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    env: &BTreeMap<String, Value>,
    position: i64,
    e: &Expr,
    how: Evaluated,
) -> Result<Value, Stop> {
    let ev = Evaluator::new(&ctx.work, Some(t), Some(id))
        .with_committed(&ctx.before)
        .with_inputs(inputs)
        .with_actor(&ctx.who)
        .with_answers(&ctx.answers)
        .with_event(position)
        .with_reading(&ctx.effect_read, EFFECT);
    let v = match (how, e) {
        (Evaluated::Filtering, _) => return Ok(ev.filtering().eval_in(e, env)?),
        // a quotient written to a decimal is divided once at its scale
        (Evaluated::WrittenAt(scale), Expr::Bin(BinOp::Div, l, r)) => {
            ev.quotient_at(l, r, env, scale)?
        }
        _ => ev.eval_in(e, env)?,
    };
    // an effect's value an arithmetic left with none, past its bound or a
    // division by zero, refuses the request, naming its object (production
    // review F5, ADR-0185)
    if v.is_absent() && ev.failed_arithmetic.get() {
        return refused_naming(
            Verdict::Unsatisfied {
                clause: "value_in_range".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            },
            id,
        );
    }
    Ok(v)
}

/// The place in creation order of each object among a loop's items, read
/// before they are sorted, since a comparison cannot stop the read.
fn places_of(world: &World<'_>, items: &[Value]) -> Result<BTreeMap<String, i64>, NotRun> {
    let mut places = BTreeMap::new();
    for i in items {
        if let Value::Object(id) = i
            && !places.contains_key(id)
            && let Some(o) = world.get(id)?
        {
            places.insert(id.clone(), o.order);
        }
    }
    Ok(places)
}

/// The order a loop takes its items in: objects by ascending id, enumeration
/// members in declaration order, other values ascending (`DESIGN.md` §6,
/// ADR-0147), each object's place read before, in `places`.
fn loop_order(
    world: &World<'_>,
    places: &BTreeMap<String, i64>,
    a: &Value,
    b: &Value,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let rank = |v: &Value| -> (u8, i64) {
        match v {
            Value::Object(id) => (0, places.get(id).copied().unwrap_or(i64::MAX)),
            Value::Member {
                enumeration,
                member,
            } => (
                1,
                world
                    .lib
                    .enumerations
                    .get(enumeration)
                    .and_then(|ms| ms.iter().position(|m| m == member))
                    .and_then(|p| i64::try_from(p).ok())
                    .unwrap_or(i64::MAX),
            ),
            _ => (2, 0),
        }
    };
    let (ra, rb) = (rank(a), rank(b));
    if ra.0 != 2 || rb.0 != 2 {
        return ra.cmp(&rb);
    }
    a.compare(b).unwrap_or(Ordering::Equal)
}

/// An effect's steps, in order (`DESIGN.md` §6 step 6).
#[allow(clippy::too_many_arguments)]
fn effects(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    t: &Type,
    id: &str,
    steps: &[Step],
    inputs: &BTreeMap<String, Value>,
    env: &BTreeMap<String, Value>,
    depth: usize,
    position: i64,
) -> Result<(), Stop> {
    let mut env = env.clone();
    for step in steps {
        match step {
            Step::Assign { location, expr } => {
                if unsupplied(expr, inputs, ctx.who.principal.as_deref()) {
                    continue;
                }
                let how = t
                    .attribute(location)
                    .and_then(|a| decimal_scale(&a.declared))
                    .map_or(Evaluated::Plain, Evaluated::WrittenAt);
                let v = effect_value(ctx, t, id, inputs, &env, position, expr, how)?;
                // a write that would round a decimal to its target's scale
                // loses what it holds, which §8.3 permits a product or a
                // quotient alone (the audit's values W5)
                if let (Evaluated::WrittenAt(scale), Value::Decimal(d)) = (how, &v)
                    && !matches!(expr, Expr::Bin(BinOp::Mul | BinOp::Div, ..))
                    && d.rescale(scale).is_none_or(|r| r != *d)
                {
                    return refused_naming(
                        Verdict::Unsatisfied {
                            clause: "value_in_range".into(),
                            remedy: Some(Remedy::UnreachableFromHere),
                        },
                        id,
                    );
                }
                // a plain read of an absent value, a name or a path, clears
                // an optional attribute as `clear` does, so an optional
                // value can be moved where there may be none (ADR-0209
                // decision 5)
                if v.is_absent()
                    && matches!(expr, Expr::Name(_) | Expr::Path(..))
                    && t.attribute(location).is_some_and(|a| a.optional)
                {
                    if let Some(o) = ctx.work.get_mut(id)? {
                        o.attrs.remove(location);
                    }
                    ctx.wrote
                        .entry(id.to_string())
                        .or_default()
                        .insert(location.clone());
                    continue;
                }
                // an assignment's arithmetic on an absent operand has no
                // value, which refuses the request as one past its bound
                // does (fourteenth production review N5)
                if v.is_absent() {
                    return refused_naming(
                        Verdict::Unsatisfied {
                            clause: "value_in_range".into(),
                            remedy: Some(Remedy::UnreachableFromHere),
                        },
                        id,
                    );
                }
                // a date or a time past the calendar refuses the request, as
                // an arithmetic past its bound does (`fit_value`)
                let v = at_declared_scale(t, location, v, id)?;
                // a decimal written past its `p` digits refuses the request,
                // as an arithmetic past its bound does (ADR-0185, third
                // production review, minor)
                if let Value::Decimal(d) = &v
                    && let Some(Declared::Scalar(ty)) = t.attribute(location).map(|a| &a.declared)
                    && let Some((digits, _)) = crate::wire::precision_and_scale(ty)
                    && d.units().abs() > 10i128.pow(digits) - 1
                {
                    return refused_naming(
                        Verdict::Unsatisfied {
                            clause: "value_in_range".into(),
                            remedy: Some(Remedy::UnreachableFromHere),
                        },
                        id,
                    );
                }
                // money written past what an input holds, eighteen digits at
                // its currency's minor unit, refuses the request, so what a
                // read answers a request can send (fifth production review,
                // ADR-0191 decision 3)
                if let Value::Money { currency, amount } = &v
                    && amount
                        .rescale(crate::value::minor_unit(currency).unwrap_or(2))
                        .is_none_or(|held| held.units().abs() > crate::wire::INPUT_UNITS)
                {
                    return refused_naming(
                        Verdict::Unsatisfied {
                            clause: "value_in_range".into(),
                            remedy: Some(Remedy::UnreachableFromHere),
                        },
                        id,
                    );
                }
                if let Some(o) = ctx.work.get_mut(id)? {
                    o.attrs.insert(location.clone(), v);
                }
                ctx.wrote
                    .entry(id.to_string())
                    .or_default()
                    .insert(location.clone());
            }
            Step::Clear(names) => {
                if let Some(o) = ctx.work.get_mut(id)? {
                    for n in names {
                        o.attrs.remove(n);
                    }
                }
                ctx.wrote
                    .entry(id.to_string())
                    .or_default()
                    .extend(names.iter().cloned());
            }
            Step::Add { location, expr } | Step::Remove { location, expr } => {
                if unsupplied(expr, inputs, ctx.who.principal.as_deref()) {
                    continue;
                }
                let v = effect_value(ctx, t, id, inputs, &env, position, expr, Evaluated::Plain)?;
                // an absent element, or one of another kind than the set
                // holds, refuses the request as an assignment of one does
                // (the audit's values W6, ADR-0205 decision 1)
                let adding = matches!(step, Step::Add { .. });
                let fitted = t.attribute(location).map_or(Ok(v.clone()), |a| {
                    // a file added of a media type the set does not take;
                    // one removed may be one it held before (ADR-0239)
                    fit_value(&a.declared, false, v).and_then(|v| {
                        if adding && !media_taken(&a.media_types, &v) {
                            Err(format!("a file of a media type {location} does not take"))
                        } else {
                            Ok(v)
                        }
                    })
                });
                let v = match fitted {
                    Ok(v) if !v.is_absent() => v,
                    _ => {
                        return refused_naming(
                            Verdict::Unsatisfied {
                                clause: "value_in_range".into(),
                                remedy: Some(Remedy::UnreachableFromHere),
                            },
                            id,
                        );
                    }
                };
                ctx.wrote
                    .entry(id.to_string())
                    .or_default()
                    .insert(location.clone());
                if let Some(o) = ctx.work.get_mut(id)? {
                    let mut items = match o.attr(location) {
                        Value::Set(items) => items,
                        _ => Vec::new(),
                    };
                    let present = items.iter().any(|i| i.equals(&v));
                    match step {
                        Step::Add { .. } if !present => items.push(v),
                        Step::Remove { .. } if present => items.retain(|i| !i.equals(&v)),
                        _ => {}
                    }
                    o.attrs.insert(location.clone(), Value::Set(items));
                }
            }
            // one creation for each entry, in the order given, the step's own
            // inputs, the same for every entry, evaluated once before the
            // first; an empty list creates nothing and evaluates nothing
            // (ADR-0290 decisions 1 and 4)
            Step::Create {
                type_,
                transition,
                inputs: binds,
                each: Some((name, limit)),
                ..
            } => {
                let given = match inputs.get(name) {
                    Some(Value::Entries(es)) => es.clone(),
                    _ => Vec::new(),
                };
                if i64::try_from(given.len()).unwrap_or(i64::MAX) > *limit {
                    return refused(Verdict::OverLimit {
                        loop_: format!("each {name}"),
                        bound: *limit,
                    });
                }
                if given.is_empty() {
                    continue;
                }
                let values = arguments(ctx, t, id, inputs, &env, position, binds)?;
                for (n, entry) in given.into_iter().enumerate() {
                    let mut taken = values.clone();
                    taken.extend(entry);
                    ctx.entry = Some(n);
                    let made = take(ctx, alloc, type_, transition, None, taken, depth + 1);
                    ctx.entry = None;
                    let lib = ctx.work.lib;
                    made.map_err(|s| {
                        entry_refused(
                            entry_inputs_read(lib, s, type_, transition, binds),
                            format!("create {type_}.{transition}"),
                            type_,
                            None,
                            Some(n),
                        )
                    })?;
                }
            }
            Step::Create {
                type_,
                transition,
                inputs: binds,
                result,
                ..
            } => {
                let values = arguments(ctx, t, id, inputs, &env, position, binds)?;
                let new =
                    take(ctx, alloc, type_, transition, None, values, depth + 1).map_err(|s| {
                        call_refused(s, format!("create {type_}.{transition}"), type_, None)
                    })?;
                if let Some(r) = result {
                    env.insert(r.clone(), Value::Object(new));
                }
            }
            Step::Call {
                target,
                transition,
                inputs: binds,
            } => {
                let target_id = match effect_value(
                    ctx,
                    t,
                    id,
                    inputs,
                    &env,
                    position,
                    target,
                    Evaluated::Plain,
                )? {
                    // a call through an absent optional end reaches nothing (DESIGN.md §5.4)
                    Value::Absent => continue,
                    Value::Object(tid) if ctx.work.get(&tid)?.is_some() => tid,
                    _ => return stop_not_run("a call whose target is not one object"),
                };
                let values = arguments(ctx, t, id, inputs, &env, position, binds)?;
                let ttype = ctx
                    .work
                    .get(&target_id)?
                    .map(|o| o.type_.clone())
                    .unwrap_or_default();
                take(
                    ctx,
                    alloc,
                    &ttype,
                    transition,
                    Some(target_id.clone()),
                    values,
                    depth + 1,
                )
                .map_err(|s| {
                    call_refused(
                        s,
                        format!("call {}.{transition}", dotted(target)),
                        &ttype,
                        Some(target_id.clone()),
                    )
                })?;
            }
            Step::Foreach {
                item,
                array,
                range,
                filter,
                limit,
                steps,
            } => {
                let mut items: Vec<Value> = if let Some(r) = range {
                    match effect_value(ctx, t, id, inputs, &env, position, r, Evaluated::Plain)? {
                        Value::Int(n) => (1..=n).map(Value::Int).collect(),
                        // absent or not positive: no step (ADR-0146)
                        _ => Vec::new(),
                    }
                } else if let Some(a) = array {
                    match effect_value(ctx, t, id, inputs, &env, position, a, Evaluated::Plain)? {
                        Value::Set(items) => items,
                        _ => return stop_not_run("a loop over what is not a collection"),
                    }
                } else {
                    Vec::new()
                };
                let places = places_of(&ctx.work, &items)?;
                items.sort_by(|a, b| loop_order(&ctx.work, &places, a, b));
                if let Some(f) = filter {
                    let mut kept = Vec::new();
                    for i in items {
                        let mut inner = env.clone();
                        inner.insert(item.clone(), i.clone());
                        if truth(&effect_value(
                            ctx,
                            t,
                            id,
                            inputs,
                            &inner,
                            position,
                            f,
                            Evaluated::Filtering,
                        )?)? == Some(true)
                        {
                            kept.push(i);
                        }
                    }
                    items = kept;
                }
                if i64::try_from(items.len()).unwrap_or(i64::MAX) > *limit {
                    return refused(Verdict::OverLimit {
                        loop_: format!(
                            "the loop over {}",
                            array
                                .as_ref()
                                .or(range.as_ref())
                                .map_or_else(String::new, dotted)
                        ),
                        bound: *limit,
                    });
                }
                for i in items {
                    let mut inner = env.clone();
                    inner.insert(item.clone(), i);
                    effects(ctx, alloc, t, id, steps, inputs, &inner, depth, position)?;
                }
            }
            Step::Supersede(expr) => {
                match effect_value(ctx, t, id, inputs, &env, position, expr, Evaluated::Plain)? {
                    Value::Object(successor) => {
                        if let Some(o) = ctx.work.get_mut(id)? {
                            o.superseded_by = Some(successor);
                        }
                    }
                    _ => return stop_not_run("a supersession naming no successor"),
                }
            }
        }
    }
    Ok(())
}

/// A call's or a creation's inputs, each evaluated in the calling object's
/// context; an unsupplied optional input, or an absent value, is not passed.
fn arguments(
    ctx: &Ctx<'_>,
    t: &Type,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    env: &BTreeMap<String, Value>,
    position: i64,
    binds: &[(String, Expr)],
) -> Result<BTreeMap<String, Value>, Stop> {
    let mut out = BTreeMap::new();
    for (k, e) in binds {
        if unsupplied(e, inputs, ctx.who.principal.as_deref()) {
            continue;
        }
        let v = effect_value(ctx, t, id, inputs, env, position, e, Evaluated::Plain)?;
        if !v.is_absent() {
            out.insert(k.clone(), v);
        }
    }
    Ok(out)
}

/// The parts each composite end drives on this transition, in ascending id
/// order, those already in a final state skipped (`DESIGN.md` §6 step 6).
fn cascades(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    t: &Type,
    xn: &str,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(), Stop> {
    for (an, a) in &t.attributes {
        if !a.composite {
            continue;
        }
        for clause in &a.cascade {
            if !clause.on.iter().any(|o| o == xn) {
                continue;
            }
            let parts = Evaluator::new(&ctx.work, Some(t), Some(id))
                .with_committed(&ctx.before)
                .with_inputs(inputs)
                .with_actor(&ctx.who)
                .with_reading(&ctx.effect_read, EFFECT)
                .eval(&Expr::Name(an.clone()))?;
            let ids: Vec<String> = match parts {
                Value::Set(items) => items
                    .into_iter()
                    .filter_map(|v| {
                        if let Value::Object(p) = v {
                            Some(p)
                        } else {
                            None
                        }
                    })
                    .collect(),
                Value::Object(p) => vec![p],
                _ => Vec::new(),
            };
            let mut driven: Vec<&Object> = Vec::new();
            for p in &ids {
                // each part read, so a refusal its parts make replays over
                // its record, as a follow's holders are (#103)
                if let Some(o) = ctx.work.get(p)? {
                    ctx.effect_read
                        .borrow_mut()
                        .objects
                        .insert(o.id.clone(), o.version);
                }
                if let Some(p) = ctx.work.get(p)?
                    && ctx
                        .work
                        .lib
                        .type_(&p.type_)
                        .and_then(|pt| pt.state(&p.state))
                        .is_none_or(|s| !s.is_final)
                {
                    driven.push(p);
                }
            }
            driven.sort_by_key(|p| p.order);
            let driven: Vec<(String, String)> = driven
                .iter()
                .map(|p| (p.id.clone(), p.type_.clone()))
                .collect();
            if driven.is_empty() {
                continue;
            }
            if let Some(limit) = clause.limit
                && i64::try_from(driven.len()).unwrap_or(i64::MAX) > limit
            {
                return refused(Verdict::OverLimit {
                    loop_: format!("the cascade on {an}"),
                    bound: limit,
                });
            }
            for (p, ptype) in driven {
                // a part's refusal is the cascade's call refused, naming the
                // part (`DESIGN.md` §5.5, ADR-0299)
                let step = format!("cascade {an}.{}", clause.transition);
                let mut values = BTreeMap::new();
                for (k, e) in &clause.inputs {
                    let ev = Evaluator::new(&ctx.work, Some(t), Some(id))
                        .with_committed(&ctx.before)
                        .with_inputs(inputs)
                        .with_actor(&ctx.who)
                        .with_reading(&ctx.effect_read, EFFECT);
                    let v = ev.eval(e)?;
                    // an input a division by zero left with none refuses, as
                    // an effect's value does (ADR-0185, ADR-0277)
                    if v.is_absent() && ev.failed_arithmetic.get() {
                        return refused_naming(
                            Verdict::Unsatisfied {
                                clause: "value_in_range".into(),
                                remedy: Some(Remedy::UnreachableFromHere),
                            },
                            id,
                        );
                    }
                    if !v.is_absent() {
                        values.insert(k.clone(), v);
                    }
                }
                take(
                    ctx,
                    alloc,
                    &ptype,
                    &clause.transition,
                    Some(p.clone()),
                    values,
                    depth + 1,
                )
                .map_err(|s| call_refused(s, step, &ptype, Some(p)))?;
            }
        }
    }
    Ok(())
}

/// The objects following this transition: for each follows clause naming
/// it, in the order the flow declares them, each object holding the clause's
/// reference to this one, read by the index on the reference's column as
/// `referrers` reads it, in creation order, those already in a final state
/// passed over and not counted, and those its `where` does not hold for, read
/// once as the clause starts (ADR-0295 decision 4); each driven as a
/// cascade's part is, its clause's inputs read over it, `inputs.<name>` the
/// triggering transition's (ADR-0292 decisions 2, 6 and 7). Once a reference's
/// last clause for the transition has run, a live follower still holding it
/// that none of them drove refuses, `<Type>.<reference>_followed` (ADR-0295
/// decisions 2 and 7). A transition no clause names reads nothing.
fn follows(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    t: &Type,
    xn: &str,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(), Stop> {
    let lib = ctx.work.lib;
    let Some(clauses) = lib.followed.get(t.name.as_str()).and_then(|by| by.get(xn)) else {
        return Ok(());
    };
    let on_erasure = t.transition(xn).is_some_and(|x| x.kind == Kind::Erasure);
    let mut drove = BTreeSet::new();
    for (k, f) in clauses.iter().enumerate() {
        follow_clause(
            ctx, alloc, t, xn, id, inputs, depth, f, on_erasure, &mut drove,
        )?;
        let same = |g: &Followed| g.type_ == f.type_ && g.reference == f.reference;
        if clauses.get(k + 1).is_some_and(same) {
            continue;
        }
        let selective = clauses.iter().filter(|g| same(g)).any(|g| {
            lib.type_(&g.type_)
                .and_then(|ft| ft.attribute(&g.reference))
                .and_then(|a| a.follows.get(g.clause))
                .is_some_and(|c| c.filter.is_some())
        });
        if selective {
            for (_, o) in holders(ctx, f, id)? {
                if !drove.contains(&o) {
                    return refused_naming(
                        Verdict::Unsatisfied {
                            clause: format!("{}.{}_followed", f.type_, f.reference),
                            remedy: Some(Remedy::Dependent),
                        },
                        &o,
                    );
                }
            }
        }
        drove.clear();
    }
    Ok(())
}

/// The live objects holding a follows clause's reference to `id`, but `id`
/// itself, in creation order, each read so a refusal its followers make
/// replays over its record.
fn holders(ctx: &Ctx<'_>, f: &Followed, id: &str) -> Result<Vec<(i64, String)>, Stop> {
    let lib = ctx.work.lib;
    let target = Value::Object(id.to_string());
    let mut driven: Vec<(i64, String)> = Vec::new();
    for o in ctx.work.with_key(
        &f.type_,
        std::slice::from_ref(&f.reference),
        std::slice::from_ref(&target),
    )? {
        // each holder the lookup found is read, so a refusal its
        // followers make replays over its record (ADR-0210 decision 5;
        // the integrity review's finding 3)
        ctx.effect_read
            .borrow_mut()
            .objects
            .insert(o.id.clone(), o.version);
        let open = lib
            .type_(&o.type_)
            .and_then(|ot| ot.state(&o.state))
            .is_none_or(|s| !s.is_final);
        if open && o.id != id {
            driven.push((o.order, o.id.clone()));
        }
    }
    driven.sort();
    Ok(driven)
}

/// One follows clause's followers driven, each it drives added to `drove`
/// (ADR-0292, ADR-0295).
#[allow(clippy::too_many_arguments)]
fn follow_clause(
    ctx: &mut Ctx<'_>,
    alloc: &mut Allocator,
    t: &Type,
    xn: &str,
    id: &str,
    inputs: &BTreeMap<String, Value>,
    depth: usize,
    f: &Followed,
    on_erasure: bool,
    drove: &mut BTreeSet<String>,
) -> Result<(), Stop> {
    let lib = ctx.work.lib;
    let Some((ft, clause)) = lib.type_(&f.type_).and_then(|ft| {
        ft.attribute(&f.reference)
            .and_then(|a| a.follows.get(f.clause))
            .map(|c| (ft, c))
    }) else {
        return Ok(());
    };
    // a follow naming an erasure, which both checkers refuse and only a
    // library loaded without them holds, is not run: no erasure taken, nor
    // followers driven inside one, that no request asked for (ADR-0292
    // decision 4; the integrity review's finding 4)
    if on_erasure
        || ft
            .transition(&clause.transition)
            .is_some_and(|x| x.kind == Kind::Erasure)
    {
        return stop_not_run(format!(
            "a follow naming an erasure ({}.{} following {}.{xn})",
            f.type_, clause.transition, t.name
        ));
    }
    let mut driven = holders(ctx, f, id)?;
    // read once as the clause starts, an unknown one not holding, as a
    // loop's filter (ADR-0295 decision 4)
    if let Some(filter) = &clause.filter {
        let mut kept = Vec::new();
        for (order, p) in driven {
            let ev = Evaluator::new(&ctx.work, Some(ft), Some(&p))
                .with_committed(&ctx.before)
                .with_inputs(inputs)
                .with_actor(&ctx.who)
                .with_answers(&ctx.answers)
                .with_reading(&ctx.effect_read, EFFECT);
            if truth(&ev.filtering().eval(filter)?)? == Some(true) {
                kept.push((order, p));
            }
        }
        driven = kept;
    }
    drove.extend(driven.iter().map(|(_, p)| p.clone()));
    if driven.is_empty() {
        return Ok(());
    }
    if let Some(limit) = clause.limit
        && i64::try_from(driven.len()).unwrap_or(i64::MAX) > limit
    {
        return refused(Verdict::OverLimit {
            loop_: format!("the follow on {}.{}", f.type_, f.reference),
            bound: limit,
        });
    }
    for (_, p) in driven {
        let mut values = BTreeMap::new();
        for (k, e) in &clause.inputs {
            let ev = Evaluator::new(&ctx.work, Some(ft), Some(&p))
                .with_committed(&ctx.before)
                .with_inputs(inputs)
                .with_actor(&ctx.who)
                .with_reading(&ctx.effect_read, EFFECT);
            let v = ev.eval(e)?;
            // an input a division by zero left with none refuses, naming
            // the follower its expression is read over, as a cascade's
            // names its whole (ADR-0185, ADR-0277)
            if v.is_absent() && ev.failed_arithmetic.get() {
                return refused_naming(
                    Verdict::Unsatisfied {
                        clause: "value_in_range".into(),
                        remedy: Some(Remedy::UnreachableFromHere),
                    },
                    &p,
                );
            }
            if !v.is_absent() {
                values.insert(k.clone(), v);
            }
        }
        take(
            ctx,
            alloc,
            &f.type_,
            &clause.transition,
            Some(p),
            values,
            depth + 1,
        )
        .map_err(|s| as_part(s, &f.type_))?;
    }
    Ok(())
}

/// A value as an identifier's format writes it, as text.
pub(crate) fn text_of(v: &Value) -> String {
    match v {
        Value::Text(s) | Value::Object(s) => s.clone(),
        Value::State { name, .. } => name.clone(),
        Value::Member { member, .. } => member.clone(),
        other => match wire::encode(other) {
            Json::String(s) => s,
            j => j.to_string(),
        },
    }
}

/// Each identifier of a new object, numbered from 1 per sequence and scope,
/// as its format writes it (`flow-format.md` §4.12): `{n}` the number, `{n:6}`
/// zero-padded, `{a.b}` a value of the object, and `[ … ]` a segment left out
/// whole when a value in it is absent.
fn mint(
    after: &mut World<'_>,
    alloc: &mut Allocator,
    t: &Type,
    o: &mut Object,
) -> Result<(), Stop> {
    for (a, spec) in &t.attributes {
        let Some(ident) = &spec.identifier else {
            continue;
        };
        let scope = match &ident.scope {
            None => String::new(),
            Some(attr) => match o.attr(attr) {
                Value::Absent => {
                    return stop_not_run(format!("minting {}.{a} with its scope absent", t.name));
                }
                v => text_of(&v),
            },
        };
        // a sequence that has drawn its last number refuses the creation,
        // a value past its bound, which names no object, the one created
        // not existing (ADR-0185, D581)
        let Some(n) = alloc.draw(&ident.sequence, &scope) else {
            return refused(Verdict::Unsatisfied {
                clause: "value_in_range".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            });
        };
        after.insert(o.clone())?;
        let field = |name: &str| -> Result<Value, NotRun> {
            let e = crate::expr::parse(name)
                .map_err(|e| NotRun::Unsupported(format!("a format field {name}: {e}")))?;
            Evaluator::new(after, Some(t), Some(&o.id)).eval(&e)
        };
        // a field's text: the number, padded, or a value of the object
        let render = |body: &str| -> Result<Option<String>, NotRun> {
            let mut out = String::new();
            let mut rest = body;
            while let Some(start) = rest.find('{') {
                out.push_str(&rest[..start]);
                let Some(len) = rest[start..].find('}') else {
                    return not_run(format!("the format {}", ident.format));
                };
                let inner = &rest[start + 1..start + len];
                let (name, width) = inner.split_once(':').unwrap_or((inner, ""));
                if name == "n" {
                    let w: usize = width.parse().unwrap_or(0);
                    // a width a number can fill, since a width such as a
                    // million panics in the formatter (tenth production
                    // review)
                    if w > crate::model::IDENTIFIER_WIDTH {
                        return not_run(format!(
                            "the format {}, whose width passes {}",
                            ident.format,
                            crate::model::IDENTIFIER_WIDTH
                        ));
                    }
                    out.push_str(&format!("{n:0w$}"));
                } else {
                    match field(name)? {
                        Value::Absent => return Ok(None),
                        v => out.push_str(&text_of(&v)),
                    }
                }
                rest = &rest[start + len + 1..];
            }
            out.push_str(rest);
            Ok(Some(out))
        };
        let mut text = String::new();
        let mut rest = ident.format.as_str();
        while let Some(open) = rest.find('[') {
            let Some(close) = rest[open..].find(']') else {
                return stop_not_run(format!("the format {}", ident.format));
            };
            match render(&rest[..open])? {
                Some(t) => text.push_str(&t),
                None => {
                    return stop_not_run(format!(
                        "a format field of {}.{a} that is absent outside `[ … ]`",
                        t.name
                    ));
                }
            }
            // a segment whose value is absent is left out whole
            if let Some(seg) = render(&rest[open + 1..open + close])? {
                text.push_str(&seg);
            }
            rest = &rest[open + close + 1..];
        }
        match render(rest)? {
            Some(t) => text.push_str(&t),
            None => {
                return stop_not_run(format!(
                    "a format field of {}.{a} that is absent outside `[ … ]`",
                    t.name
                ));
            }
        }
        o.attrs.insert(a.clone(), Value::Text(text));
    }
    after.insert(o.clone())?;
    Ok(())
}

/// An object's failing invariants in the order its type declares them: its
/// declared invariants as written, then its state's required attributes, then
/// each attribute's uniqueness by attribute (`flow-format.md` §4.8,
/// ADR-0147). An invariant that is unknown holds (`declaration-syntax.md`
/// §8.2).
pub fn failing_invariants(world: &World<'_>, o: &Object) -> Result<Vec<String>, NotRun> {
    failing_invariants_reading(world, o, None)
}

/// The generated invariant an actor's identity another actor holds fails,
/// named apart from an attribute's `<name>_unique` (ADR-0190 decision 4).
pub(crate) const IDENTITY_TAKEN: &str = "identity_taken";

/// The source a reach's key names an actor's identity by, which no external
/// identifier's source can be, a source being a word.
const IDENTITY_SOURCE: &str = "actor identity";

/// The other actors, of any type whose objects are actors, holding an
/// object's identity, by each type's indexed identity; none where it holds
/// none (ADR-0190 decision 4).
fn identity_holders(world: &World<'_>, o: &Object) -> Result<Vec<String>, NotRun> {
    let Some((a, _)) = world.lib.type_(&o.type_).and_then(|t| t.actor_identity()) else {
        return Ok(Vec::new());
    };
    let Value::Text(mine) = o.attr(a) else {
        return Ok(Vec::new());
    };
    // compared without the case of its ASCII letters, so `ADMIN` and `admin`
    // name one actor (ADR-0192 decision 6), by each actor type's folded
    // column, never its objects whole (ADR-0194 decision 1)
    let mut out = Vec::new();
    for (tn, ot) in &world.lib.types {
        let Some((b, _)) = ot.actor_identity() else {
            continue;
        };
        for other in world.with_folded(tn, b, &mine)? {
            if other.type_ == *tn && other.id != o.id {
                out.push(other.id.clone());
            }
        }
    }
    Ok(out)
}

/// An attribute's uniqueness as the invariants check it: its own, or, for
/// a singular stored end whose opposite is singular too, one to one.
pub(crate) fn effective_unique(lib: &Library, spec: &crate::model::Attribute) -> Unique {
    if spec.unique == Unique::No
        && let (Declared::Reference(target), Some(opposite), false) =
            (&spec.declared, &spec.opposite, spec.many)
    {
        let back = lib.type_(target).and_then(|bt| bt.attribute(opposite));
        if back.is_some_and(|b| matches!(b.declared, Declared::Reference(_)) && !b.many) {
            return Unique::Yes;
        }
    }
    spec.unique.clone()
}

/// The attributes a uniqueness compares, and the filter it holds among,
/// for an attribute whose uniqueness is not `No`.
pub(crate) fn unique_key<'u>(
    a: &str,
    spec: &crate::model::Attribute,
    unique: &'u Unique,
) -> Option<(Vec<String>, Option<&'u Expr>)> {
    Some(match unique {
        Unique::No => return None,
        Unique::Yes => (vec![a.to_string()], None),
        Unique::With(others) => (
            std::iter::once(a.to_string())
                .chain(others.iter().cloned())
                .collect(),
            None,
        ),
        Unique::Where(e) => (vec![a.to_string()], Some(e)),
        // unique within the scope its identifier numbers by
        Unique::InScope => (
            std::iter::once(a.to_string())
                .chain(spec.identifier.as_ref().and_then(|i| i.scope.clone()))
                .collect(),
            None,
        ),
    })
}

/// What a type's invariants read beyond the object they are on, which
/// decides whose invariants a write could break (`DESIGN.md` §5.6,
/// ADR-0045, ADR-0055).
#[derive(Clone, Debug, PartialEq)]
enum Reach {
    /// The object alone.
    Itself,
    /// The objects sharing a key with the one written, which a uniqueness
    /// or an external identifier compares, and those a written object is
    /// reached from along a chain of relationship ends an invariant reads
    /// (`DESIGN.md` §5.6, the traversal form).
    Related {
        keys: Vec<Keyed>,
        chains: BTreeSet<Vec<Hop>>,
    },
    /// What no form here tells, a type scan, a metric or an observation,
    /// taken as any object.
    Anything,
}

/// A hop of a chain an invariant reads, from objects of one type to the
/// objects one of its relationship ends reaches, or to those referring to
/// them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Hop {
    /// `from.attr`, an end of a relationship of `from`, reaching `to`.
    End {
        from: String,
        attr: String,
        to: String,
    },
    /// `referrers`: any object holding a reference to one of `of`.
    Referrers { of: String },
}

/// A key a type's invariants compare across objects: the attributes of a
/// family a uniqueness compares, or one a family holds an external
/// identifier of a source in, which a written object's own attributes of
/// that source are compared with.
#[derive(Clone, Debug, PartialEq)]
struct Keyed {
    family: String,
    attrs: Vec<String>,
    source: Option<String>,
}

/// A type's invariants' reach: its declared invariants each reading only
/// its own object, or else anything, and the keys its uniquenesses and
/// external identifiers compare. Its state invariants read the object alone.
fn invariant_reach(lib: &Library, t: &Type) -> Reach {
    let own = |e: &Expr| reads_only_this(lib, t, e, &mut BTreeSet::new());
    // an invariant reading related objects is checked from them, along
    // each chain of relationship ends it reads, never by its type whole,
    // which every write of the store would sweep under the writer (sixth
    // production review P8)
    let mut chains = BTreeSet::new();
    for (_, e) in &t.invariants {
        if own(e) {
            continue;
        }
        match traversals(lib, t, e) {
            Some(found) => chains.extend(found),
            None => return Reach::Anything,
        }
    }
    let mut keys = Vec::new();
    for (a, spec) in &t.attributes {
        let unique = effective_unique(lib, spec);
        if let Some((attrs, filter)) = unique_key(a, spec, &unique) {
            if filter.is_some_and(|e| !own(e)) {
                return Reach::Anything;
            }
            keys.push(Keyed {
                family: lib.unique_scope(t, a).to_string(),
                attrs,
                source: None,
            });
        }
        if let Some(source) = &spec.external {
            for (tn, ot) in &lib.types {
                for (b, bs) in &ot.attributes {
                    if bs.external.as_deref() == Some(source.as_str()) {
                        keys.push(Keyed {
                            family: tn.clone(),
                            attrs: vec![b.clone()],
                            source: Some(source.clone()),
                        });
                    }
                }
            }
        }
    }
    // an actor's identity, which a write of any actor holding the same
    // identity breaks (ADR-0190 decision 4)
    if let Some((a, _)) = t.actor_identity() {
        keys.push(Keyed {
            family: t.name.clone(),
            attrs: vec![a.to_string()],
            source: Some(IDENTITY_SOURCE.to_string()),
        });
    }
    if keys.is_empty() && chains.is_empty() {
        Reach::Itself
    } else {
        Reach::Related { keys, chains }
    }
}

/// What an expression denotes, as far as the chains it reads: no object,
/// the objects at the end of a chain from the invariant's object, of a
/// type, none known for a referrer's, an interval's rows, or a row's value,
/// which may be any object.
#[derive(Clone)]
enum Denotes {
    Nothing,
    Objects(String, Vec<Hop>),
    Rows,
    Opaque,
}

/// Each chain of relationship ends an invariant of a type reads from its
/// object, every prefix of each; none where it reads what no chain tells, a
/// type scan, a metric, an observation or a call this does not know, which
/// is then checked on its type whole.
fn traversals(lib: &Library, t: &Type, e: &Expr) -> Option<BTreeSet<Vec<Hop>>> {
    let mut walk = Walk {
        lib,
        chains: BTreeSet::new(),
        deriving: Vec::new(),
    };
    walk.objects(e, &BTreeMap::new(), &(t.name.clone(), Vec::new()))
        .ok()?;
    Some(walk.chains)
}

struct Walk<'l> {
    lib: &'l Library,
    chains: BTreeSet<Vec<Hop>>,
    /// The derived attributes being walked, so one reading itself is
    /// taken whole.
    deriving: Vec<(String, String)>,
}

/// The members every object has, which read the object alone.
const BUILT_IN_MEMBERS: &[&str] = &[
    "state",
    "id",
    "open",
    "created_at",
    "created_by_kind",
    "closed",
    "category",
    "human",
    "agent",
    "service",
];

impl Walk<'_> {
    fn objects(
        &mut self,
        e: &Expr,
        env: &BTreeMap<String, Denotes>,
        here: &(String, Vec<Hop>),
    ) -> Result<Denotes, ()> {
        Ok(match e {
            Expr::Num(_)
            | Expr::Str(_)
            | Expr::Bool(_)
            | Expr::Dur(..)
            | Expr::Money(..)
            | Expr::Param(_)
            | Expr::Lit(_) => Denotes::Nothing,
            Expr::Name(n) => match env.get(n) {
                Some(d) => d.clone(),
                None if n == "this" => Denotes::Objects(here.0.clone(), here.1.clone()),
                None => self.member(&here.0, &here.1, n)?,
            },
            Expr::Path(base, m) => {
                // a state of a type, or a member of an enumeration, by name
                if let Expr::Name(b) = base.as_ref()
                    && !env.contains_key(b)
                    && b != "this"
                    && (b == "state"
                        || (self.lib.type_(&here.0).is_none_or(|ht| {
                            ht.attribute(b).is_none() && !ht.derived.iter().any(|(d, _)| d == b)
                        }) && (self.lib.type_(b).is_some()
                            || self.lib.enumerations.contains_key(b))))
                {
                    return Ok(Denotes::Nothing);
                }
                match self.objects(base, env, here)? {
                    Denotes::Objects(ty, path) => self.member(&ty, &path, m)?,
                    Denotes::Rows => {
                        if ["value", "object", "subject"].contains(&m.as_str()) {
                            Denotes::Opaque
                        } else {
                            Denotes::Nothing
                        }
                    }
                    Denotes::Opaque => return Err(()),
                    Denotes::Nothing => Denotes::Nothing,
                }
            }
            Expr::Call(f, args) => {
                let Expr::Name(n) = f.as_ref() else {
                    return Err(());
                };
                if ![
                    "length",
                    "trim",
                    "add_months",
                    "whole",
                    "is_whole",
                    "entered_at",
                    "intervals",
                ]
                .contains(&n.as_str())
                {
                    return Err(());
                }
                for a in args {
                    self.objects(a, env, here)?;
                }
                if n == "intervals" {
                    Denotes::Rows
                } else {
                    Denotes::Nothing
                }
            }
            Expr::Agg {
                var,
                collection,
                filter,
                body,
                ..
            } => {
                let (Some(var), Some(c)) = (var, collection) else {
                    return Err(());
                };
                let over = match self.objects(c, env, here)? {
                    Denotes::Opaque => return Err(()),
                    d => d,
                };
                let mut inner = env.clone();
                inner.insert(var.clone(), over);
                for x in [filter, body].into_iter().flatten() {
                    self.objects(x, &inner, here)?;
                }
                Denotes::Nothing
            }
            Expr::Metric { .. } => return Err(()),
            Expr::Changed(_, x) => {
                self.objects(x, env, here)?;
                Denotes::Nothing
            }
            Expr::If(c, a, b) => {
                self.objects(c, env, here)?;
                for x in [a, b] {
                    if !matches!(self.objects(x, env, here)?, Denotes::Nothing) {
                        return Err(());
                    }
                }
                Denotes::Nothing
            }
            Expr::Set(_)
            | Expr::Not(_)
            | Expr::Neg(_)
            | Expr::IsNull(..)
            | Expr::In(..)
            | Expr::Bin(..) => {
                for c in e.children() {
                    self.objects(c, env, here)?;
                }
                Denotes::Nothing
            }
        })
    }

    /// A member of the objects at the end of a chain, of a type: a
    /// relationship end extends the chain, a derived attribute is walked
    /// on those objects, and a value or a built-in member ends it.
    fn member(&mut self, ty: &str, path: &[Hop], m: &str) -> Result<Denotes, ()> {
        // a member the type declares first, so one named as a built-in,
        // `category` among them, is never taken for it
        let declared = self
            .lib
            .type_(ty)
            .is_some_and(|t| t.attribute(m).is_some() || t.derived.iter().any(|(d, _)| d == m));
        if !declared && BUILT_IN_MEMBERS.contains(&m) {
            return Ok(Denotes::Nothing);
        }
        if m == "referrers" {
            let mut chain = path.to_vec();
            chain.push(Hop::Referrers { of: ty.to_string() });
            self.chains.insert(chain.clone());
            return Ok(Denotes::Objects(String::new(), chain));
        }
        // a referrer's type is not known, so only its built-ins are read
        let Some(t) = self.lib.type_(ty) else {
            return Err(());
        };
        if let Some(spec) = t.attribute(m) {
            if let Declared::Reference(to) = &spec.declared {
                let mut chain = path.to_vec();
                chain.push(Hop::End {
                    from: ty.to_string(),
                    attr: m.to_string(),
                    to: to.clone(),
                });
                self.chains.insert(chain.clone());
                return Ok(Denotes::Objects(to.clone(), chain));
            }
            return Ok(Denotes::Nothing);
        }
        if let Some((_, d)) = t.derived.iter().find(|(n, _)| n == m) {
            let key = (ty.to_string(), m.to_string());
            if self.deriving.contains(&key) {
                return Err(());
            }
            self.deriving.push(key);
            let found = self.objects(d, &BTreeMap::new(), &(ty.to_string(), path.to_vec()));
            self.deriving.pop();
            return found;
        }
        if t.state(m).is_some() || t.states.iter().any(|(_, s)| s.category == m) {
            return Ok(Denotes::Nothing);
        }
        Err(())
    }
}

/// The objects of a step's `from` that reach an object through the step:
/// through the end the object stores, its opposite, and through the end
/// `from` stores, by its column and its index; for `referrers`, the
/// objects it refers to.
fn back_from(work: &World<'_>, step: &Hop, w: &Object) -> Result<BTreeSet<String>, NotRun> {
    let lib = work.lib;
    let ids = |v: &Value| -> Vec<String> {
        match v {
            Value::Object(id) => vec![id.clone()],
            Value::Set(items) => items
                .iter()
                .filter_map(|x| match x {
                    Value::Object(id) => Some(id.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    };
    let mut out = BTreeSet::new();
    match step {
        Hop::End { from, attr, to } => {
            if !lib.is_a(&w.type_, to) {
                return Ok(out);
            }
            let Some(spec) = lib.type_(from).and_then(|ft| ft.attribute(attr)) else {
                return Ok(out);
            };
            if let Some(back) = &spec.opposite {
                out.extend(ids(&w.attr(back)));
            }
            if !spec.derived_end() {
                let named = Value::Object(w.id.clone());
                let by: Vec<(String, Value)> = if spec.many {
                    Vec::new()
                } else {
                    vec![(attr.clone(), named.clone())]
                };
                for x in work.of_type_where(from, None, &by)? {
                    if ids(&x.attr(attr)).contains(&w.id) {
                        out.insert(x.id.clone());
                    }
                }
            }
        }
        Hop::Referrers { of } => {
            if let Some(wt) = lib.type_(&w.type_) {
                for (a, spec) in &wt.attributes {
                    if matches!(spec.declared, Declared::Reference(_)) {
                        for id in ids(&w.attr(a)) {
                            if work.get(&id)?.is_some_and(|o| lib.is_a(&o.type_, of)) {
                                out.insert(id);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Whether a write of an object of one of these types may make an object of
/// type `u` one a request checks the invariants of, as `affected_by_writes`
/// finds them (ADR-0260 decision 1). `u`'s invariants read what no chain
/// tells, or a chain of relationship ends one reads reaches one of the
/// types: a type the request updates by any end, a type it only creates by
/// an end whose opposite the new object holds, since no object yet refers
/// to it otherwise, and a type declaring a reference that may hold the
/// referred type's object by a referrer's end. `written` maps each
/// type to whether the request may update an object of it, and not only
/// create one. A uniqueness's key is not counted: its refusal names no
/// holder without the opt-in (ADR-0206 decision 3).
pub(crate) fn invariants_reach(lib: &Library, u: &Type, written: &BTreeMap<String, bool>) -> bool {
    match invariant_reach(lib, u) {
        Reach::Itself => false,
        Reach::Anything => true,
        Reach::Related { chains, .. } => chains.iter().flatten().any(|hop| match hop {
            Hop::End { from, attr, to } => written.iter().any(|(w, updated)| {
                lib.is_a(w, to)
                    && (*updated
                        || lib
                            .type_(from)
                            .and_then(|f| f.attribute(attr))
                            .is_some_and(|end| end.opposite.is_some()))
            }),
            // a written object's own references, as `back_from` follows them
            Hop::Referrers { of } => written.keys().any(|w| {
                lib.type_(w).is_some_and(|wt| {
                    wt.attributes.iter().any(|(_, a)| {
                        matches!(&a.declared, Declared::Reference(r)
                            if lib.is_a(of, r) || lib.is_a(r, of))
                    })
                })
            }),
        }),
    }
}

/// Whether an invariant of a type reads its own object alone, so that it
/// holds, or stands admitted, on an object a request does not write
/// (ADR-0260 decision 1).
pub(crate) fn reads_its_object_alone(lib: &Library, t: &Type, e: &Expr) -> bool {
    reads_only_this(lib, t, e, &mut BTreeSet::new())
}

/// Whether an expression on an object of a type reads that object alone:
/// its stored values, state and flow data, constants, and derived
/// attributes that read it alone. A reference end with an opposite, which
/// may be read from the other side, a path through another object, an
/// aggregate, a metric, and any call or name this does not know are taken
/// as reading more.
fn reads_only_this(lib: &Library, t: &Type, e: &Expr, seen: &mut BTreeSet<String>) -> bool {
    let name = |n: &str, seen: &mut BTreeSet<String>| -> bool {
        if n == "this" || ["state", "id", "open", "created_at", "created_by_kind"].contains(&n) {
            return true;
        }
        if let Some(spec) = t.attribute(n) {
            return !(matches!(spec.declared, Declared::Reference(_)) && spec.opposite.is_some());
        }
        if let Some((_, d)) = t.derived.iter().find(|(d, _)| d == n) {
            // a derived attribute read twice in one walk is a cycle, taken whole
            return seen.insert(n.to_string()) && reads_only_this(lib, t, d, seen);
        }
        if t.observations.iter().any(|(c, _)| c == n) {
            return false;
        }
        t.state(n).is_some()
            || n == "closed"
            || t.states.iter().any(|(_, s)| s.category == n)
            || ["human", "agent", "service"].contains(&n)
    };
    match e {
        Expr::Num(_)
        | Expr::Str(_)
        | Expr::Bool(_)
        | Expr::Dur(..)
        | Expr::Money(..)
        | Expr::Param(_)
        | Expr::Lit(_) => true,
        Expr::Name(n) => name(n, seen),
        Expr::Path(base, m) => match base.as_ref() {
            Expr::Name(b) if b == "this" => name(m, seen),
            Expr::Name(b) if b == "state" => m == "category",
            // a kind of actor, written qualified (ADR-0269)
            Expr::Name(b) if b == crate::eval::ACTOR_KIND => {
                crate::eval::ACTOR_KINDS.contains(&m.as_str())
            }
            // a state of a type, or a member of an enumeration, by name
            Expr::Name(b) if t.attribute(b).is_none() && !t.derived.iter().any(|(d, _)| d == b) => {
                lib.type_(b).is_some_and(|bt| bt.state(m).is_some())
                    || lib
                        .enumerations
                        .get(b)
                        .is_some_and(|ms| ms.iter().any(|x| x == m))
            }
            _ => false,
        },
        Expr::Call(f, args) => {
            matches!(f.as_ref(), Expr::Name(n) if ["length", "trim", "add_months", "whole", "is_whole", "entered_at", "intervals"].contains(&n.as_str()))
                && args.iter().all(|a| reads_only_this(lib, t, a, seen))
        }
        Expr::Agg { .. } | Expr::Metric { .. } => false,
        Expr::Changed(_, e) => reads_only_this(lib, t, e, seen),
        Expr::Set(_)
        | Expr::Not(_)
        | Expr::Neg(_)
        | Expr::IsNull(..)
        | Expr::In(..)
        | Expr::Bin(..)
        | Expr::If(..) => e
            .children()
            .into_iter()
            .all(|c| reads_only_this(lib, t, c, seen)),
    }
}

/// The objects whose invariants a request's writes could break, in
/// ascending id order: each object it wrote; for a type whose invariants
/// compare a key, every object sharing one with what it wrote, before the
/// write or after it, read by the key; and every object of a type whose
/// reach is not told (`DESIGN.md` §5.6, ADR-0045, ADR-0162 step 3). A kind's
/// invariants are checked on the recording alone (§5.11, ADR-0146), so an
/// observation is never reached from another object.
pub(crate) fn affected_by_writes(
    work: &World<'_>,
    before: &World<'_>,
) -> Result<Vec<String>, NotRun> {
    let lib = work.lib;
    let mut affected: BTreeMap<String, i64> = BTreeMap::new();
    // each object written, as it is now and as the store held it
    let mut versions: Vec<&Object> = Vec::new();
    let written: Vec<String> = work.written().cloned().collect();
    for id in &written {
        if let Some(o) = work.get(id)? {
            affected.insert(o.id.clone(), o.order);
            versions.push(o);
        }
        if let Some(o) = before.get(id)? {
            versions.push(o);
        }
    }
    if versions.is_empty() {
        return Ok(Vec::new());
    }
    for (tn, t) in &lib.types {
        if t.observation_on.is_some() {
            continue;
        }
        match invariant_reach(lib, t) {
            Reach::Itself => {}
            Reach::Anything => {
                for o in work.of_type(tn)? {
                    affected.insert(o.id.clone(), o.order);
                }
            }
            Reach::Related { keys, chains } => {
                // back along each chain from each object written, as it is
                // and as it was, to the objects of this type it is reached
                // from (`DESIGN.md` §5.6)
                for chain in &chains {
                    let Some((last, rest)) = chain.split_last() else {
                        continue;
                    };
                    let mut reached = BTreeSet::new();
                    for w in &versions {
                        reached.extend(back_from(work, last, w)?);
                    }
                    for step in rest.iter().rev() {
                        let mut next = BTreeSet::new();
                        for id in &reached {
                            if let Some(o) = work.get(id)? {
                                next.extend(back_from(work, step, o)?);
                            }
                        }
                        reached = next;
                    }
                    for id in reached {
                        if let Some(o) = work.get(&id)?
                            && lib.is_a(&o.type_, tn)
                        {
                            affected.insert(o.id.clone(), o.order);
                        }
                    }
                }
                for k in &keys {
                    // an actor's identity, compared without the case of its
                    // ASCII letters, so every actor holding it in any case is
                    // checked again (ADR-0192 decision 6), each found by the
                    // folded column (ADR-0194 decision 1)
                    if k.source.as_deref() == Some(IDENTITY_SOURCE) {
                        let wanted: BTreeSet<String> = versions
                            .iter()
                            .filter_map(|w| {
                                let wt = lib.type_(&w.type_)?;
                                let (a, _) = wt.actor_identity()?;
                                match w.attr(a) {
                                    Value::Text(t) => Some(t.to_ascii_lowercase()),
                                    _ => None,
                                }
                            })
                            .collect();
                        for v in &wanted {
                            for o in work.with_folded(&k.family, &k.attrs[0], v)? {
                                affected.insert(o.id.clone(), o.order);
                            }
                        }
                        continue;
                    }
                    for w in &versions {
                        let values: Vec<Vec<Value>> = match &k.source {
                            None if lib.is_a(&w.type_, &k.family) => {
                                vec![k.attrs.iter().map(|a| w.attr(a)).collect()]
                            }
                            None => Vec::new(),
                            // an actor's identity, read from the written
                            // object's own identity attribute (ADR-0190
                            // decision 4)
                            Some(source) if source == IDENTITY_SOURCE => lib
                                .type_(&w.type_)
                                .and_then(|wt| wt.actor_identity())
                                .map(|(a, _)| vec![vec![w.attr(a)]])
                                .unwrap_or_default(),
                            Some(source) => lib
                                .type_(&w.type_)
                                .map(|wt| {
                                    wt.attributes
                                        .iter()
                                        .filter(|(_, s)| {
                                            s.external.as_deref() == Some(source.as_str())
                                        })
                                        .map(|(a, _)| vec![w.attr(a)])
                                        .collect()
                                })
                                .unwrap_or_default(),
                        };
                        for key in values {
                            if key.iter().any(Value::is_absent) {
                                continue;
                            }
                            for o in work.with_key(&k.family, &k.attrs, &key)? {
                                affected.insert(o.id.clone(), o.order);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut ids: Vec<(i64, String)> = affected.into_iter().map(|(id, n)| (n, id)).collect();
    ids.sort();
    Ok(ids.into_iter().map(|(_, id)| id).collect())
}

/// The invariants an object fails, and, given a collector, what each
/// declared invariant read, under its name (ADR-0088).
fn failing_invariants_reading(
    world: &World<'_>,
    o: &Object,
    reading: Option<&std::cell::RefCell<Reading>>,
) -> Result<Vec<String>, NotRun> {
    let Some(t) = world.lib.type_(&o.type_) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (n, e) in &t.invariants {
        let mut evaluating = Evaluator::new(world, Some(t), Some(&o.id)).over_others();
        if let Some(r) = reading {
            evaluating = evaluating.with_reading(r, n);
        }
        if truth(&evaluating.eval(e)?)? == Some(false) {
            out.push(n.clone());
        }
    }
    if let Some(s) = t.state(&o.state)
        && s.required_attributes.iter().any(|a| o.attr(a).is_absent())
    {
        out.push(format!("{}_invariant", o.state.to_lowercase()));
    }
    // each attribute's uniqueness, a declared one's or an external
    // identifier's, named by attribute in declaration order (`DESIGN.md` §5.5)
    let mut unique_failing: Vec<(usize, String)> = Vec::new();
    for (i, (a, spec)) in t.attributes.iter().enumerate() {
        let unique = effective_unique(world.lib, spec);
        let Some((with, filter)) = unique_key(a, spec, &unique) else {
            continue;
        };
        let key = |obj: &Object| -> Result<Option<Vec<Value>>, NotRun> {
            let values: Vec<Value> = with.iter().map(|w| obj.attr(w)).collect();
            if values.iter().any(Value::is_absent) {
                return Ok(None);
            }
            if let Some(f) = filter {
                let ot = world.lib.type_(&obj.type_);
                if truth(
                    &Evaluator::new(world, ot, Some(&obj.id))
                        .filtering()
                        .eval(f)?,
                )? != Some(true)
                {
                    return Ok(None);
                }
            }
            Ok(Some(values))
        };
        let Some(mine) = key(o)? else { continue };
        // unique across the family of the type declaring it; what it read is
        // a scan of that family, its matches the objects holding the same
        // key, none where it holds (ADR-0088, ADR-0158)
        let scope = world.lib.unique_scope(t, a);
        let mut matched = Vec::new();
        // the objects whose columns hold the key, read by it, each then
        // judged as the scan judged it (ADR-0162 step 3)
        for other in world.with_key(scope, &with, &mine)? {
            if other.id != o.id
                && key(other)?.is_some_and(|k| k.iter().zip(&mine).all(|(x, y)| x.equals(y)))
            {
                matched.push(other);
            }
        }
        let rule = format!("{a}_unique");
        record_scan(reading, &rule, scope, &matched);
        if !matched.is_empty() {
            unique_failing.push((i, rule));
        }
    }
    // an external identifier is unique per source, across every type that
    // holds one of that source, an absent value excepted
    // (declaration-syntax.md §4)
    for (i, (a, spec)) in t.attributes.iter().enumerate() {
        let Some(source) = &spec.external else {
            continue;
        };
        let mine = o.attr(a);
        let name = format!("{a}_unique");
        if mine.is_absent() || unique_failing.iter().any(|(_, r)| *r == name) {
            continue;
        }
        // the objects holding the same identifier, read from the types that
        // hold one of the source, each object from its own type's read
        let mut holders: Vec<&Object> = Vec::new();
        for (tn, ot) in &world.lib.types {
            let of_source: Vec<&String> = ot
                .attributes
                .iter()
                .filter(|(_, bs)| bs.external.as_deref() == Some(source.as_str()))
                .map(|(b, _)| b)
                .collect();
            if of_source.is_empty() {
                continue;
            }
            for b in &of_source {
                for other in
                    world.with_key(tn, std::slice::from_ref(*b), std::slice::from_ref(&mine))?
                {
                    if other.type_ == *tn
                        && other.id != o.id
                        && !holders.iter().any(|h| h.id == other.id)
                    {
                        holders.push(other);
                    }
                }
            }
        }
        // an import's legacy key of the source, which no attribute holds and
        // the scan above does not find, held by another object (`TODO.md` H4)
        if let Some(text) = external_text(&mine)
            && let Some(other) = world.legacy_key_holder(source, &text)?
            && other != o.id
            && !holders.iter().any(|h| h.id == other)
            && let Some(h) = world.get(&other)?
        {
            holders.push(h);
        }
        // a scan of every type holding an identifier of the source, by type
        for (tn, ot) in &world.lib.types {
            if ot
                .attributes
                .iter()
                .any(|(_, bs)| bs.external.as_deref() == Some(source.as_str()))
            {
                record_scan(reading, &name, tn, &[]);
            }
        }
        for h in &holders {
            record_scan(reading, &name, &h.type_, &[h]);
        }
        if !holders.is_empty() {
            unique_failing.push((i, name));
        }
    }
    unique_failing.sort_by_key(|(i, _)| *i);
    out.extend(unique_failing.into_iter().map(|(_, r)| r));
    // an actor's identity names one actor, across every type whose objects
    // are actors (fifth production review IDENTITY, ADR-0190 decision 4)
    if let Some((a, _)) = t.actor_identity()
        && !out.contains(&format!("{a}_unique"))
    {
        let holders = identity_holders(world, o)?;
        // what it read, recorded as an external identifier's check records
        // it: a scan of every actor type by its identity, empty where none
        // holds it, and each other actor holding it, so its refusal replays
        // over its read set (adversarial-harness.md §1, D693)
        for (tn, ot) in &world.lib.types {
            if ot.actor_identity().is_some() {
                record_scan(reading, IDENTITY_TAKEN, tn, &[]);
            }
        }
        for id in &holders {
            if let Some(h) = world.get(id)? {
                record_scan(reading, IDENTITY_TAKEN, &h.type_, &[h]);
            }
        }
        if !holders.is_empty() {
            out.push(IDENTITY_TAKEN.to_string());
        }
    }
    Ok(out)
}

/// A uniqueness check's scan, recorded as a type scan's is: under its rule
/// and the type scanned, the objects it matched, read at their versions,
/// and an empty match recorded empty (ADR-0088, ADR-0158).
fn record_scan(
    reading: Option<&std::cell::RefCell<Reading>>,
    rule: &str,
    type_: &str,
    matched: &[&Object],
) {
    let Some(r) = reading else { return };
    let mut r = r.borrow_mut();
    for m in matched {
        r.objects.insert(m.id.clone(), m.version);
    }
    r.scans
        .entry(rule.to_string())
        .or_default()
        .entry(type_.to_string())
        .or_default()
        .extend(matched.iter().map(|m| m.id.clone()));
}

/// The bare names an expression reads at the start of a path, a loop's own
/// binder excepted.
pub(crate) fn names_read(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Name(n) => {
            out.insert(n.clone());
        }
        Expr::Param(_) | Expr::Lit(_) => {}
        Expr::Path(b, _) => names_read(b, out),
        Expr::Agg {
            var,
            collection,
            filter,
            body,
            ..
        } => {
            if let Some(c) = collection {
                names_read(c, out);
            }
            let mut inner = BTreeSet::new();
            for x in [filter, body].into_iter().flatten() {
                names_read(x, &mut inner);
            }
            if let Some(v) = var {
                inner.remove(v);
            }
            out.extend(inner);
        }
        Expr::Call(f, args) => {
            names_read(f, out);
            for a in args {
                names_read(a, out);
            }
        }
        Expr::Metric { name, binds, .. } => {
            names_read(name, out);
            for (_, b) in binds {
                names_read(b, out);
            }
        }
        Expr::Changed(_, e) | Expr::Not(e) | Expr::Neg(e) | Expr::IsNull(e, _) => {
            names_read(e, out)
        }
        Expr::Set(items) => items.iter().for_each(|i| names_read(i, out)),
        Expr::In(l, r) | Expr::Bin(_, l, r) => {
            names_read(l, out);
            names_read(r, out);
        }
        Expr::If(c, a, b) => {
            names_read(c, out);
            names_read(a, out);
            names_read(b, out);
        }
        Expr::Num(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Dur(..) | Expr::Money(..) => {}
    }
}

/// The remedy `DESIGN.md` §5.5 infers for an invariant that fails, as the
/// runner infers it: `delegable` where the transition writes a value from
/// the actor that the invariant reads (ADR-0173); else `self_serviceable`
/// where it takes an input it writes to a value the invariant reads, an
/// attribute input writing its attribute and an assertion's `to` the state;
/// else `dependent` where the invariant reads another object, or `this`; else
/// `unreachable_from_here`. What it writes to an object it creates or calls is
/// that step's inputs and the taken transition's effect, one hop away (D547).
fn invariant_remedy(
    world: &World<'_>,
    x: &Transition,
    xn: &str,
    obj: &Object,
    n: &str,
    requested: &str,
    mine: &str,
) -> Option<Remedy> {
    let lib: &Library = world.lib;
    let unique_other = obj.id != requested && n.ends_with("_unique") && mine == obj.type_;
    let t = lib.type_(&obj.type_)?;
    let (reads, other): (BTreeSet<String>, bool) = if n == IDENTITY_TAKEN {
        // what another actor holds, as a uniqueness reads it
        (invariant_reads(t, n), true)
    } else if let Some(a) = n.strip_suffix("_unique") {
        let mut reads = BTreeSet::from([a.to_string()]);
        if let Some(Unique::With(others)) = t.attribute(a).map(|s| &s.unique) {
            reads.extend(others.iter().cloned());
        }
        (reads, true)
    } else if let Some(s) = n.strip_suffix("_invariant") {
        let state = t
            .states
            .iter()
            .find(|(name, _)| name.to_lowercase() == s)
            .map(|(_, st)| st);
        let mut reads: BTreeSet<String> = state
            .map(|st| st.required_attributes.iter().cloned().collect())
            .unwrap_or_default();
        reads.insert("state".into());
        (reads, false)
    } else {
        let e = t
            .invariants
            .iter()
            .find(|(name, _)| name == n)
            .map(|(_, e)| e)?;
        let mut names = BTreeSet::new();
        names_read(e, &mut names);
        let (mut reads, mut other, mut seen) = (BTreeSet::new(), false, BTreeSet::new());
        let mut todo: Vec<String> = names.into_iter().collect();
        while let Some(m) = todo.pop() {
            if !seen.insert(m.clone()) {
                continue;
            }
            if m == "this" {
                // a scan relative to the object reads others
                other = true;
                continue;
            }
            if let Some((_, d)) = t.derived.iter().find(|(name, _)| *name == m) {
                let mut more = BTreeSet::new();
                names_read(d, &mut more);
                todo.extend(more);
                continue;
            }
            let attr = t.attribute(&m);
            if m == "state" || attr.is_some() {
                reads.insert(m.clone());
            }
            other |= attr.is_some_and(|a| matches!(a.declared, Declared::Reference(_)))
                || m == "referrers"
                || (lib.types.contains_key(&m) && t.state(&m).is_none());
        }
        (reads, other)
    };
    let (writes, by_actor) = writes_of(
        lib,
        x,
        &obj.type_,
        obj.id == requested || unique_other,
        lib.type_(mine).map(|t| (t, xn)),
    );
    if reads.iter().any(|r| by_actor.contains(r)) {
        Some(Remedy::Delegable)
    } else if reads.iter().any(|r| writes.contains(r)) {
        Some(Remedy::SelfServiceable)
    } else if other {
        Some(Remedy::Dependent)
    } else {
        Some(Remedy::UnreachableFromHere)
    }
}

/// Whether an offer of transition x on type t may be refused for who takes
/// it: x writes a value from the actor that an invariant of t reads, or of a
/// type it creates, one hop away; `availability` runs no effects, so it
/// cannot tell, and says so (ADR-0173 decision 1).
pub fn actor_dependent(lib: &Library, t: &Type, x: &Transition) -> bool {
    let read_by = |t: &Type| {
        let mut names = BTreeSet::new();
        for (_, e) in &t.invariants {
            names_read(e, &mut names);
        }
        // a derived attribute an invariant reads reads what it reads
        let mut todo: Vec<String> = names.iter().cloned().collect();
        while let Some(m) = todo.pop() {
            if let Some((_, d)) = t.derived.iter().find(|(n, _)| *n == m) {
                let mut more = BTreeSet::new();
                names_read(d, &mut more);
                for n in more {
                    if names.insert(n.clone()) {
                        todo.push(n);
                    }
                }
            }
        }
        names
    };
    let (_, own) = writes_of(lib, x, &t.name, true, None);
    if own.iter().any(|w| read_by(t).contains(w)) {
        return true;
    }
    fn created(steps: &[Step], out: &mut BTreeSet<String>) {
        for st in steps {
            match st {
                Step::Create { type_, .. } => {
                    out.insert(type_.clone());
                }
                Step::Foreach { steps, .. } => created(steps, out),
                _ => {}
            }
        }
    }
    let mut kinds = BTreeSet::new();
    created(&x.effect, &mut kinds);
    kinds.iter().filter_map(|k| lib.type_(k)).any(|t2| {
        let (_, by) = writes_of(lib, x, &t2.name, false, None);
        by.iter().any(|w| read_by(t2).contains(w))
    })
}

/// What transition x writes to an object of type tn, from its inputs and
/// from its actor: to the requested object, its inputs and its effect's
/// writes; to an object it creates or calls, one hop away, that step's
/// inputs and the effect of the transition the step takes (`DESIGN.md` §5.5,
/// D547, ADR-0173; `flowrun.py`'s `writes_of`).
fn writes_of(
    lib: &Library,
    x: &Transition,
    tn: &str,
    requested: bool,
    cascading: Option<(&Type, &str)>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    // an effect's step that writes a value computed from an input writes
    // that input to it (ADR-0122 decisions 33 and 36), and one computed from
    // the actor writes the actor to it
    fn effect(steps: &[Step], writes: &mut BTreeSet<String>, by_actor: &mut BTreeSet<String>) {
        for st in steps {
            match st {
                Step::Assign { location, expr }
                | Step::Add { location, expr }
                | Step::Remove { location, expr } => {
                    let mut read = BTreeSet::new();
                    names_read(expr, &mut read);
                    if read.contains("inputs") {
                        writes.insert(location.clone());
                    }
                    if read.contains("actor") {
                        by_actor.insert(location.clone());
                    }
                }
                Step::Foreach { steps, .. } => effect(steps, writes, by_actor),
                _ => {}
            }
        }
    }
    fn caused(
        lib: &Library,
        steps: &[Step],
        tn: &str,
        writes: &mut BTreeSet<String>,
        by_actor: &mut BTreeSet<String>,
    ) {
        for st in steps {
            let (created, transition, inputs) = match st {
                Step::Foreach { steps, .. } => {
                    caused(lib, steps, tn, writes, by_actor);
                    continue;
                }
                Step::Create {
                    type_,
                    transition,
                    inputs,
                    ..
                } => (Some(type_.as_str()), transition, inputs),
                Step::Call {
                    transition, inputs, ..
                } => (None, transition, inputs),
                _ => continue,
            };
            let Some(taken) = lib.type_(tn).and_then(|t| t.transition(transition)) else {
                continue;
            };
            if created.is_some_and(|c| c != tn) {
                continue;
            }
            for (name, e) in inputs {
                let mut read = BTreeSet::new();
                names_read(e, &mut read);
                if read.contains("inputs") {
                    writes.insert(name.clone());
                }
                if read.contains("actor") {
                    by_actor.insert(name.clone());
                }
            }
            for st2 in &taken.effect {
                if let Step::Assign { location, expr }
                | Step::Add { location, expr }
                | Step::Remove { location, expr } = st2
                {
                    let mut read = BTreeSet::new();
                    names_read(expr, &mut read);
                    if read.contains("actor") {
                        by_actor.insert(location.clone());
                    }
                }
            }
        }
    }
    let (mut writes, mut by_actor) = (BTreeSet::new(), BTreeSet::new());
    if requested {
        writes.extend(x.required_inputs.iter().chain(&x.optional_inputs).cloned());
        if x.kind == Kind::Assertion {
            writes.insert("state".into());
        }
        effect(&x.effect, &mut writes, &mut by_actor);
    } else {
        caused(lib, &x.effect, tn, &mut writes, &mut by_actor);
        // a part's transition its whole's cascade takes, one hop away as a
        // call's is: the clause's inputs, and what that transition's effect
        // writes from the actor (the audit's write path A-04)
        if let Some((owner, xn)) = cascading {
            for (_, end) in &owner.attributes {
                let Declared::Reference(part) = &end.declared else {
                    continue;
                };
                if !end.composite || !lib.is_a(tn, part) {
                    continue;
                }
                for clause in end.cascade.iter().filter(|c| c.on.iter().any(|o| o == xn)) {
                    let Some(taken) = lib.type_(tn).and_then(|t| t.transition(&clause.transition))
                    else {
                        continue;
                    };
                    for (name, e) in &clause.inputs {
                        let mut read = BTreeSet::new();
                        names_read(e, &mut read);
                        if read.contains("inputs") {
                            writes.insert(name.clone());
                        }
                        if read.contains("actor") {
                            by_actor.insert(name.clone());
                        }
                    }
                    for st in &taken.effect {
                        if let Step::Assign { location, expr }
                        | Step::Add { location, expr }
                        | Step::Remove { location, expr } = st
                        {
                            let mut read = BTreeSet::new();
                            names_read(expr, &mut read);
                            if read.contains("actor") {
                                by_actor.insert(location.clone());
                            }
                        }
                    }
                }
            }
            // and a follower's transition its follows clause takes, one hop
            // away as a part's is (ADR-0292 decision 2)
            for f in lib
                .followed
                .get(owner.name.as_str())
                .and_then(|by| by.get(xn))
                .into_iter()
                .flatten()
                .filter(|f| f.type_ == tn)
            {
                let Some((clause, taken)) = lib.type_(tn).and_then(|ft| {
                    let c = ft.attribute(&f.reference)?.follows.get(f.clause)?;
                    ft.transition(&c.transition).map(|x| (c, x))
                }) else {
                    continue;
                };
                for (name, e) in &clause.inputs {
                    let mut read = BTreeSet::new();
                    names_read(e, &mut read);
                    if read.contains("inputs") {
                        writes.insert(name.clone());
                    }
                    if read.contains("actor") {
                        by_actor.insert(name.clone());
                    }
                }
                for st in &taken.effect {
                    if let Step::Assign { location, expr }
                    | Step::Add { location, expr }
                    | Step::Remove { location, expr } = st
                    {
                        let mut read = BTreeSet::new();
                        names_read(expr, &mut read);
                        if read.contains("actor") {
                            by_actor.insert(location.clone());
                        }
                    }
                }
            }
        }
    }
    (writes, by_actor)
}

/// A request run against a store, in one transaction: its verdict, or why it
/// has none ([`NoVerdict`]).
pub fn request(
    store: &mut crate::store::Store,
    req: &Request,
) -> Result<Result<Verdict, NoVerdict>, crate::store::StoreError> {
    Ok(request_told(store, req)?.map(|(v, _)| v))
}

/// What a refusal tells its caller beside its verdict (`library-api.md`
/// §4): its clause unknown or false, the objects its remedy points at,
/// whether the transition requested would take a proposal, which a
/// refusal of a guard of its own, a generated one included, may, what
/// the clause consulted, and the caller's inputs it reads (ADR-0224,
/// ADR-0294).
fn told(lib: &Library, world: &World<'_>, req: &Request, v: &Verdict, r: &Refusal) -> Told {
    let requested = match (&req.object_id, &req.type_) {
        (Some(id), _) => world.get(id).ok().flatten().map(|o| o.type_.clone()),
        (None, Some(tn)) => Some(tn.clone()),
        _ => None,
    };
    // whether the transition accepts a proposal, told where a guard or an
    // invariant refuses it, as `taken_by`'s does (DESIGN.md §5.5, D582)
    let proposable = matches!(
        v,
        Verdict::Unsatisfied { .. } | Verdict::InvariantViolated { .. }
    ) && requested
        .as_deref()
        .and_then(|tn| lib.type_(tn).and_then(|t| t.transition(&req.transition)))
        .is_some_and(|x| x.proposable);
    // only objects the store holds: one the refused request was creating
    // does not exist, and a later object may take its id (D581)
    let objects = r
        .objects
        .iter()
        .filter(|id| world.get(id).ok().flatten().is_some())
        .cloned()
        .collect();
    let inputs = match v {
        Verdict::Unsatisfied { clause, .. } => requested
            .as_deref()
            .and_then(|tn| lib.type_(tn))
            .and_then(|t| {
                t.transition(&req.transition)
                    .map(|x| clause_inputs(t, x, clause))
            })
            .unwrap_or_default(),
        // a creation refused for an entry: the entry's fields its clause
        // reads, which its call's verdict tells (ADR-0294)
        Verdict::CallRefused { entry: Some(_), .. } => r.entry_inputs.clone(),
        _ => Vec::new(),
    };
    Told {
        unknown: r.unknown,
        objects,
        proposable,
        consulted: Some(match &r.consulted {
            Json::Null => Json::Object(serde_json::Map::new()),
            c => c.clone(),
        }),
        inputs,
    }
}

/// The inputs a clause of a transition reads, in the order the transition
/// declares them, a form's fields to mark (issue #28, ADR-0224): for one of
/// the transition's own guards, each declared input its condition's
/// expression reads; for a generated `<attribute>_provided`, its
/// attribute's input; for any other clause, none, whether the engine's own
/// over the actor, the object or the store, or a guard of an object the
/// request reached beyond the one it names, whose inputs are no field of
/// the caller's, an entry's creation's aside (`entry_inputs_read`). It is
/// the declaration's, the same for every request.
pub(crate) fn clause_inputs(t: &Type, x: &Transition, clause: &str) -> Vec<String> {
    let mut read = BTreeSet::new();
    let condition = x
        .guards
        .iter()
        .any(|(g, _)| g == clause)
        .then(|| t.conditions.iter().find(|(n, _)| n == clause))
        .flatten();
    if let Some((_, c)) = condition {
        c.expression.inputs_read(&mut read);
    } else if let Some(a) = clause.strip_suffix("_provided") {
        read.insert(a.to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for n in x
        .required_inputs
        .iter()
        .chain(&x.optional_inputs)
        .chain(x.inputs.iter().map(|(n, _)| n))
    {
        if read.remove(n) {
            out.push(n.clone());
        }
    }
    out
}

/// A request, its verdict and what its caller is told beside it.
pub fn request_told(
    store: &mut crate::store::Store,
    req: &Request,
) -> Result<Result<(Verdict, Told), NoVerdict>, crate::store::StoreError> {
    let answers = store.answers.clone();
    let prepared = store.prepared.take();
    // what an erasure reads was personal under each earlier version
    store.load_earlier()?;
    let decided = store.transact(|world, alloc| {
        // `DESIGN.md` §6 step 2: a key its actor applied before replays that
        // request's verdict, whatever version the retry names, and a different
        // request under it is a fault (ADR-0041, ADR-0076, ADR-0077); step 1
        // comes first, so an actor or a principal that fails it replays
        // nothing and is refused next (`acting`)
        let (keyed, principal) = match &req.idempotency_key {
            Some(key) => match acting(world, &req.actor, req.principal.as_deref())? {
                Some((actor, principal)) => (Some((actor, key.clone())), principal),
                None => (None, None),
            },
            None => (None, None),
        };
        let digest = request_digest(
            world.lib,
            req,
            keyed.as_ref().map(|(a, _)| a.as_str()),
            principal.as_deref(),
        );
        let held = match &keyed {
            Some((actor, key)) => world.idempotency_of(actor, key)?,
            None => None,
        };
        if let (Some((_, key)), Some((applied, recorded))) = (&keyed, &held) {
            // a key replays only the request it was first sent with, and
            // none once an erasure redacted what it sent (ADR-0205
            // decision 3)
            if !replays(applied, &digest) {
                return Err(NoVerdict::KeyReused { key: key.clone() });
            }
            let v = replayed_verdict(recorded)?;
            // what it created, from the events it appended, a creation's
            // first event being the object's first
            let made = match &v {
                Verdict::Satisfied { events, .. } => {
                    let mut made = Vec::new();
                    for p in events {
                        if let Some(e) = world.event_at(*p)?
                            && e.object_seq == 1
                        {
                            made.push(e.object_id);
                        }
                    }
                    Some(made)
                }
                _ => None,
            };
            return Ok(((with_created(v, made), Refusal::default(), false), None));
        }
        let (v, change, r) = decide_as(world, alloc, req, &answers, &None, prepared.as_deref())?;
        // what a key applied is recorded with it, so only what commits replays
        let change = match (change, &keyed) {
            (Some(mut c), Some((actor, key))) => {
                let first = c.writes.iter().map(|(_, _, e)| e.position).min();
                c.idempotency = Some((
                    actor.clone(),
                    key.clone(),
                    digest,
                    first,
                    recorded_verdict(&v),
                ));
                Some(c)
            }
            (change, _) => change,
        };
        // whether it erases, which the store's log is truncated after (D584)
        let erasing = change.as_ref().is_some_and(|c| {
            c.writes.iter().any(|(o, _, e)| {
                world
                    .lib
                    .type_(&o.type_)
                    .and_then(|t| t.transition(&e.transition))
                    .is_some_and(|x| x.kind == crate::model::Kind::Erasure)
            })
        });
        Ok(((v, r, erasing), change))
    });
    // the store's write lock held past the busy timeout and every retry: a
    // race, answered as a verdict and logged as one (ADR-0090, ADR-0178)
    let decided = match decided {
        Err(e) if e.is_busy() => Ok((Verdict::RetriesExhausted, Refusal::default(), false)),
        other => other?,
    };
    let (verdict, refusal, erasing) = match decided {
        Ok(decided) => decided,
        Err(NoVerdict::KeyReused { key }) => {
            // a fault, logged with the remedy a fresh key corrects
            // (ADR-0105 §6)
            let attempt = {
                let world = store.snapshot()?;
                let mut a = refused_attempt(
                    &world,
                    req,
                    &Verdict::Unsatisfied {
                        clause: String::new(),
                        remedy: Some(Remedy::SelfServiceable),
                    },
                    &Refusal::default(),
                )?;
                a.verdict = "key_reused".into();
                a.clause = None;
                a
            };
            store.record_attempt(&attempt)?;
            return Ok(Err(NoVerdict::KeyReused { key }));
        }
        Err(e) => return Ok(Err(e)),
    };
    // a request that did not apply is a row of the attempt log, written in
    // its own short transaction after the rollback (DESIGN.md §6)
    if !matches!(verdict, Verdict::Satisfied { .. }) {
        let attempt = {
            let world = store.snapshot()?;
            refused_attempt(&world, req, &verdict, &refusal)?
        };
        match store.record_attempt(&attempt) {
            // a lock still held keeps the race's own row from the log: the
            // caller is answered all the same
            Err(e) if e.is_busy() && verdict == Verdict::RetriesExhausted => {}
            other => other?,
        }
    }
    // an erasure's values leave the write-ahead log too (D584)
    // one that cannot run yet stays due, tried again by the service, which
    // says so, never answering a request that committed with an error, since
    // an unkeyed retry of it would record a second erasure (records on
    // PostgreSQL F3)
    let _ = store.after_erasure(erasing);
    let (verdict, told) = {
        let world = store.snapshot()?;
        // a call refused on an object the refused request was creating
        // names none, as a refusal's other ids name none (D581's residue)
        let verdict = unmade(verdict, &world);
        let told = told(world.lib, &world, req, &verdict, &refusal);
        (verdict, told)
    };
    Ok(Ok((verdict, told)))
}

/// A refused call's object, at any depth, none where the store does not
/// hold it: an object the refused request was creating, whose id a later
/// object may take (D581).
fn unmade(v: Verdict, world: &World<'_>) -> Verdict {
    match v {
        Verdict::CallRefused {
            step,
            object_id,
            verdict,
            clause,
            entry,
        } => Verdict::CallRefused {
            step,
            object_id: object_id.filter(|id| world.get(id).ok().flatten().is_some()),
            verdict: Box::new(unmade(*verdict, world)),
            clause,
            entry,
        },
        other => other,
    }
}

/// The faults a test makes happen in a batch (ADR-0228 decision 13): a
/// store error, a panic, or a hold of up to 60 s for a kill to land in, at
/// the request of an index or at the batch's commit; and a store error at a
/// publish's install (ADR-0229 decision 10). Only with the `faults` feature,
/// which no release build has; set on this thread by a test of the core, or
/// for the service's process by `OBJECTFLOW_FAULT`, as `batch_error:<point>`,
/// `batch_panic:<point>` or `batch_hold:<point>`, the point an index or
/// `commit`, or as `publish_error:install`.
#[cfg(feature = "faults")]
pub mod faults {
    thread_local! {
        static AT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }

    /// This thread's fault, or none.
    pub fn set(at: Option<&str>) {
        AT.with(|a| *a.borrow_mut() = at.map(str::to_string));
    }

    /// The fault set for a point of a batch or a publish's install, `error`,
    /// `panic` or `hold`.
    pub(crate) fn at(point: &str) -> Option<&'static str> {
        let said = AT
            .with(|a| a.borrow().clone())
            .or_else(|| std::env::var("OBJECTFLOW_FAULT").ok())?;
        let (kind, at) = said.split_once(':')?;
        if at != point {
            return None;
        }
        match kind {
            "batch_error" => Some("error"),
            "batch_panic" => Some("panic"),
            "batch_hold" => Some("hold"),
            "publish_error" => Some("error"),
            _ => None,
        }
    }
}

/// A fault made to happen at a point of a batch, a test's alone: a store
/// error answered, the batch rolled back; a panic, which the caller
/// recovers from as from any; or a hold, said on stderr when it begins, so
/// a test kills the process there (ADR-0228 decision 13).
#[cfg(feature = "faults")]
#[allow(clippy::panic)] // the fault the test asked for: a panic at a chosen point
fn fault_at(store: &mut crate::store::Store, point: &str) -> Result<(), crate::store::StoreError> {
    match faults::at(point) {
        Some("panic") => panic!("a panic made to happen at a batch's {point}"),
        Some("hold") => {
            eprintln!("a batch held at its {point}, for a kill");
            std::thread::sleep(std::time::Duration::from_secs(60));
            Ok(())
        }
        Some(_) => {
            let _ = store.abort_batch(None);
            Err(crate::store::StoreError(format!(
                "a store fault made to happen at a batch's {point}"
            )))
        }
        None => Ok(()),
    }
}

/// The most requests a batch holds (ADR-0228 decision 9): measured on the
/// two-year profile store, a full batch of drafts every second beside the
/// month-end peak's writes kept a request's p95 within PRD C5's 100 ms at
/// 50, and not at 100 (`scripts/profile/batch-hold.py`).
pub const BATCH_MOST: usize = 50;

/// A batch's outcome (ADR-0228): every request applied, in order, with its
/// verdict and what it tells; or none, the request at `index` refused,
/// with its verdict and what it tells, or with why it got none.
#[derive(Clone, Debug, PartialEq)]
pub enum Batched {
    Applied(Vec<(Verdict, Told)>),
    /// A batch its actor applied before under its key, its verdicts as they
    /// were answered, each saying it replays (ADR-0228 decision 8).
    Replayed(Vec<(Verdict, Told)>),
    Refused {
        index: usize,
        answer: Box<Result<(Verdict, Told), NoVerdict>>,
    },
}

/// A batch refused before any request of it runs (ADR-0228 decisions 9
/// and 10): one holding no request, more than [`BATCH_MOST`], or a request
/// whose outcome cannot be decided inside its transaction, named by its
/// index.
#[derive(Clone, Debug, PartialEq)]
pub enum BatchFault {
    Empty,
    OverLimit {
        most: usize,
    },
    Held {
        index: usize,
        why: String,
    },
    /// A key its actor applied to a different batch, or to a request.
    KeyReused {
        key: String,
    },
    /// A local name the batch cannot resolve, named by the request's index
    /// (ADR-0238 decision 2).
    Named {
        index: usize,
        why: String,
    },
}

/// The local names of a request of a batch (ADR-0238): `lid`, the name it
/// gives the object it creates; `object_lid`, the name an earlier request
/// gave the object it acts on, in place of its `object_id`; and `creates`,
/// the names it gives the objects its effect creates (ADR-0242). An input
/// names such an object as `{"lid": <name>}`, alone or as an element of a
/// set, where it would give the object's id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalNames {
    pub lid: Option<String>,
    pub object_lid: Option<String>,
    pub creates: Option<Creates>,
}

/// Names for the objects a request's effect creates, other than its own, in
/// the order it creates them, as an example's step gives them
/// (`flow-format.md` §11.3, ADR-0242 decision 1): one list, for objects of
/// one type, or a list for each type, by the type exactly.
#[derive(Clone, Debug, PartialEq)]
pub enum Creates {
    List(Vec<String>),
    ByType(Vec<(String, Vec<String>)>),
}

impl Creates {
    /// Every name it gives, in its order.
    fn names(&self) -> Vec<&str> {
        match self {
            Creates::List(names) => names.iter().map(String::as_str).collect(),
            Creates::ByType(by) => by
                .iter()
                .flat_map(|(_, names)| names.iter().map(String::as_str))
                .collect(),
        }
    }

    /// As a batch's digest reads it, a list and a mapping each its own
    /// shape.
    fn digested(&self) -> Json {
        match self {
            Creates::List(names) => json!({"list": names}),
            Creates::ByType(by) => json!({"by_type": by}),
        }
    }
}

/// The local name a value holds in place of an object's id, an object of
/// the one member `lid`; why it is malformed where that is no name.
fn lid_of(v: &Json) -> Option<Result<&str, String>> {
    let o = v.as_object().filter(|o| o.len() == 1)?;
    let lid = o.get("lid")?;
    Some(
        lid.as_str()
            .filter(|l| !l.is_empty())
            .ok_or_else(|| format!("names the lid {lid}, where a lid is a name, a string")),
    )
}

/// Each list an each takes that a request's transition takes, which holds no
/// local name, and none of whose entries a batch reads as one (ADR-0290
/// decision 7): the transition of the type named, or of every type with a
/// transition of its name where no type is known before the batch runs.
fn entry_lists(lib: &Library, type_: Option<&str>, transition: &str) -> BTreeSet<String> {
    let lists = |t: &Type| -> Vec<String> {
        t.transition(transition)
            .map(|x| {
                x.inputs
                    .iter()
                    .filter(|(_, i)| matches!(i.declared, Declared::Entries(_)))
                    .map(|(n, _)| n.clone())
                    .collect()
            })
            .unwrap_or_default()
    };
    match type_.and_then(|t| lib.type_(t)) {
        Some(t) => lists(t).into_iter().collect(),
        None => lib.types.values().flat_map(lists).collect(),
    }
}

/// Each local name a request's inputs hold, as a value or as a set's
/// element, in its inputs' order, but in a list an each takes.
fn lids_in<'r>(req: &'r Request, lists: &BTreeSet<String>) -> Result<Vec<&'r str>, String> {
    let mut out = Vec::new();
    for (k, v) in &req.inputs {
        if lists.contains(k) {
            continue;
        }
        let elements = v.as_array().map_or_else(|| vec![v], |a| a.iter().collect());
        for e in elements {
            if let Some(lid) = lid_of(e) {
                out.push(lid?);
            }
        }
    }
    Ok(out)
}

/// Why a batch's local names cannot be resolved, before any request of it
/// runs (ADR-0238 decision 2, ADR-0242 decision 2): a request naming a lid
/// no earlier request gives, or naming its object both ways; one giving a
/// lid it creates nothing for, as a request acting on an object does; a
/// name given twice, by a lid or by `creates`, or empty; and names for
/// another number of requests than the batch's.
fn names_fault(world: &World<'_>, reqs: &[Request], names: &[LocalNames]) -> Option<BatchFault> {
    if !names.is_empty() && names.len() != reqs.len() {
        return Some(BatchFault::Named {
            index: names.len().min(reqs.len()),
            why: format!(
                "has no local names, which are given for {} requests of the {} the batch holds",
                names.len(),
                reqs.len()
            ),
        });
    }
    let none = LocalNames::default();
    let mut given = BTreeSet::new();
    // the type each local name a creation gives, or an effect's names by
    // type, which a request on the object it names takes (ADR-0290)
    let mut typed: BTreeMap<&str, &str> = BTreeMap::new();
    for (index, req) in reqs.iter().enumerate() {
        let n = names.get(index).unwrap_or(&none);
        let fault = |why: String| Some(BatchFault::Named { index, why });
        if n.object_lid.is_some() && req.object_id.is_some() {
            return fault("names its object both by an object_id and by a lid".into());
        }
        let type_: Option<String> = req
            .type_
            .clone()
            .or_else(|| {
                req.object_id
                    .as_ref()
                    .and_then(|id| world.get(id).ok().flatten().map(|o| o.type_.clone()))
            })
            .or_else(|| {
                n.object_lid
                    .as_deref()
                    .and_then(|l| typed.get(l).map(|t| t.to_string()))
            });
        let lists = entry_lists(world.lib, type_.as_deref(), &req.transition);
        let named = match lids_in(req, &lists) {
            Ok(named) => named,
            Err(why) => return fault(why),
        };
        for lid in n.object_lid.iter().map(String::as_str).chain(named) {
            if lid.is_empty() {
                return fault("names an empty lid".into());
            }
            if !given.contains(lid) {
                return fault(format!(
                    "names the lid {lid}, which no earlier request of the batch gives"
                ));
            }
        }
        if let Some(lid) = &n.lid {
            if lid.is_empty() {
                return fault("gives an empty lid".into());
            }
            if req.type_.is_none() || req.object_id.is_some() || n.object_lid.is_some() {
                return fault(format!(
                    "gives the lid {lid}, but creates nothing: a lid names the object a creation makes"
                ));
            }
            if let Some(t) = req.type_.as_deref() {
                typed.insert(lid.as_str(), t);
            }
            if !given.insert(lid.as_str()) {
                return fault(format!(
                    "gives the lid {lid}, which an earlier request of the batch gives"
                ));
            }
        }
        // the names it gives what its effect creates, for the requests after
        // it (ADR-0242 decision 2)
        for name in n.creates.iter().flat_map(Creates::names) {
            if name.is_empty() {
                return fault("gives an empty name to an object its effect creates".into());
            }
            if !given.insert(name) {
                return fault(format!(
                    "gives the name {name} to an object its effect creates, which the batch gives already"
                ));
            }
        }
    }
    None
}

/// The objects a request's effect created, other than its own, bound to
/// the names its `creates` gives them, in the order made (ADR-0242 decision
/// 3): a list to objects of one type, and a mapping each type's to its list,
/// by the type exactly; why not, where it created fewer than it names, or
/// objects of more than one type where it names them by a list.
fn bind_created(
    world: &World<'_>,
    creates: &Creates,
    own: &str,
    created: &[String],
) -> Result<Result<Vec<(String, String)>, String>, NotRun> {
    let mut made = Vec::new();
    for id in created.iter().filter(|id| *id != own) {
        if let Some(o) = world.get(id)? {
            made.push((o.type_.clone(), id.clone()));
        }
    }
    let count = |n: usize, what: &str| match n {
        0 => format!("no {what}"),
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    };
    let mut out = Vec::new();
    match creates {
        Creates::List(names) => {
            let kinds: BTreeSet<&str> = made.iter().map(|(t, _)| t.as_str()).collect();
            if kinds.len() > 1 {
                return Ok(Err(format!(
                    "names the objects its effect creates by a list, and it created objects of more than one type, {}: name them by type",
                    kinds.into_iter().collect::<Vec<_>>().join(", ")
                )));
            }
            if names.len() > made.len() {
                return Ok(Err(format!(
                    "names {} its effect creates, and it created {}",
                    count(names.len(), "object"),
                    count(made.len(), "object")
                )));
            }
            out.extend(
                names
                    .iter()
                    .cloned()
                    .zip(made.into_iter().map(|(_, id)| id)),
            );
        }
        Creates::ByType(by) => {
            for (tn, names) in by {
                let of: Vec<&String> = made
                    .iter()
                    .filter(|(t, _)| t == tn)
                    .map(|(_, id)| id)
                    .collect();
                if names.len() > of.len() {
                    return Ok(Err(format!(
                        "names {} of {tn} its effect creates, and it created {}",
                        count(names.len(), "object"),
                        count(of.len(), "object")
                    )));
                }
                out.extend(names.iter().cloned().zip(of.into_iter().cloned()));
            }
        }
    }
    Ok(Ok(out))
}

/// The request as it runs (ADR-0238 decision 3): each local name it holds
/// replaced by the id of the object the request giving it made, so it is
/// judged as that id would be.
fn resolved(
    world: &World<'_>,
    req: &Request,
    n: Option<&LocalNames>,
    made: &BTreeMap<String, String>,
) -> Request {
    let id = |v: &Json| match lid_of(v) {
        Some(Ok(lid)) => made.get(lid).map_or_else(|| v.clone(), |id| json!(id)),
        _ => v.clone(),
    };
    let mut out = req.clone();
    if let Some(lid) = n.and_then(|n| n.object_lid.as_ref()) {
        out.object_id = made.get(lid).cloned();
    }
    // a list an each takes holds no local name, and none of its entries is
    // read as one (ADR-0290 decision 7)
    let type_ = out.type_.clone().or_else(|| {
        out.object_id
            .as_ref()
            .and_then(|o| world.get(o).ok().flatten().map(|o| o.type_.clone()))
    });
    let lists = entry_lists(world.lib, type_.as_deref(), &out.transition);
    for (k, v) in out.inputs.iter_mut() {
        if lists.contains(k) {
            continue;
        }
        *v = match v.as_array() {
            Some(a) => Json::Array(a.iter().map(id).collect()),
            None => id(v),
        };
    }
    out
}

/// A batch's digest, over each of its requests' digests in order, its
/// actor and principal resolved, and marked as a batch's, so a request and a
/// batch under one key never replay each other (ADR-0228 decision 8). An
/// erasure of what any of them sent replaces it whole, so its key replays
/// nothing after (ADR-0205 decision 3). A request's local names are digested
/// where it has any, so a batch without them digests as it did before them
/// (ADR-0238 decision 4), and its `creates` where it gives one (ADR-0242
/// decision 4).
fn batch_digest(
    lib: &Library,
    reqs: &[Request],
    names: &[LocalNames],
    actor: &str,
    principal: Option<&str>,
) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for (i, r) in reqs.iter().enumerate() {
        h.update(request_digest(lib, r, Some(actor), principal).as_bytes());
        if let Some(n) = names.get(i).filter(|n| **n != LocalNames::default()) {
            let mut named = json!({"lid": n.lid, "object_lid": n.object_lid});
            // what it names of its effect's creations where it names any, so
            // a batch naming none digests as it did before them (ADR-0242
            // decision 4)
            if let Some(c) = &n.creates {
                named["creates"] = c.digested();
            }
            h.update(named.to_string().as_bytes());
        }
        h.update(b"\n");
    }
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("batch:{hex}")
}

/// A recorded batch's verdicts as they were answered, each replaying, what
/// each created read from its events; none where the record is not a
/// batch's of these requests.
fn replayed_batch(
    world: &World<'_>,
    reqs: &[Request],
    recorded: &Json,
) -> Result<Option<Vec<(Verdict, Told)>>, NotRun> {
    let Some(list) = recorded["batch"]
        .as_array()
        .filter(|l| l.len() == reqs.len())
    else {
        return Ok(None);
    };
    let mut out = Vec::with_capacity(list.len());
    for (rec, req) in list.iter().zip(reqs) {
        let v = replayed_verdict(rec)?;
        let made = match &v {
            Verdict::Satisfied { events, .. } => {
                let mut made = Vec::new();
                for p in events {
                    if let Some(e) = world.event_at(*p)?
                        && e.object_seq == 1
                    {
                        made.push(e.object_id);
                    }
                }
                Some(made)
            }
            _ => None,
        };
        let v = with_created(v, made);
        let t = told(world.lib, world, req, &v, &Refusal::default());
        out.push((v, t));
    }
    Ok(Some(out))
}

/// Why a batch cannot hold a request, if it cannot: a proposal, filed and
/// held rather than applied; a proposal's approval or anything else on a
/// proposal, whose held request it would run; a change to the flow, which
/// takes the writer alone (ADR-0208 decision 3); and a request with a key
/// of its own, since a batch is replayed whole or not at all.
fn unbatchable(world: &World<'_>, req: &Request) -> Result<Option<String>, NotRun> {
    if req.propose {
        return Ok(Some(
            "a proposal, which is filed and held, not applied".into(),
        ));
    }
    if req.idempotency_key.is_some() {
        return Ok(Some(
            "a request with an idempotency key of its own: a batch is applied whole".into(),
        ));
    }
    let type_ = match (&req.object_id, &req.type_) {
        (Some(id), _) => world.get(id)?.map(|o| o.type_.clone()),
        (None, Some(t)) => Some(t.clone()),
        _ => None,
    };
    Ok(match type_.as_deref() {
        Some(crate::model::DECLARATION_CHANGE) => {
            Some("a change to the flow, which takes the writer alone".into())
        }
        Some(crate::model::PROPOSAL) => {
            Some("a request on a proposal, whose held request it would run".into())
        }
        _ => None,
    })
}

/// A batch of requests applied whole or not at all (ADR-0228): in order, in
/// one transaction, each judged as it would be alone against the state the
/// ones before it left, its guards, every invariant of every object it
/// writes, and its effect and cascades; the first refused, or reaching an
/// evaluator, which cannot be asked mid-batch, rolls back every one of them,
/// what a refused request keeps written after (the numbers drawn, its
/// attempt row), and its answer names no object the rollback left unmade.
pub fn batch(
    store: &mut crate::store::Store,
    reqs: &[Request],
    key: Option<&str>,
) -> Result<Result<Batched, BatchFault>, crate::store::StoreError> {
    batch_named(store, reqs, &[], key)
}

/// A [`batch`] whose requests may name what earlier ones create, `names`
/// holding each request's local names by its index, or none (ADR-0238).
pub fn batch_named(
    store: &mut crate::store::Store,
    reqs: &[Request],
    names: &[LocalNames],
    key: Option<&str>,
) -> Result<Result<Batched, BatchFault>, crate::store::StoreError> {
    if reqs.is_empty() {
        return Ok(Err(BatchFault::Empty));
    }
    if reqs.len() > BATCH_MOST {
        return Ok(Err(BatchFault::OverLimit { most: BATCH_MOST }));
    }
    let fault = {
        let world = store.snapshot()?;
        names_fault(&world, reqs, names)
    };
    if let Some(fault) = fault {
        return Ok(Err(fault));
    }
    let unread = |e: NotRun| crate::store::StoreError(e.to_string());
    // the batch's key, its actor's: one the actor applied before replays
    // that batch, and a different one under it is a fault (ADR-0228
    // decision 8); an actor or a principal that fails `DESIGN.md` §6 step 1
    // replays nothing, and its requests are refused next (`acting`)
    let keyed = {
        let world = store.snapshot()?;
        for (index, req) in reqs.iter().enumerate() {
            if let Some(why) = unbatchable(&world, req).map_err(unread)? {
                return Ok(Err(BatchFault::Held { index, why }));
            }
        }
        let Some(key) = key else {
            drop(world);
            return run_batch(store, reqs, names, None, false);
        };
        let (actor, principal) = (&reqs[0].actor, &reqs[0].principal);
        if let Some(index) = reqs
            .iter()
            .position(|r| r.actor != *actor || r.principal != *principal)
        {
            return Ok(Err(BatchFault::Held {
                index,
                why: "a request of another actor or principal than the batch's, whose key is one actor's"
                    .into(),
            }));
        }
        match acting(&world, actor, principal.as_deref()).map_err(unread)? {
            Some((who, principal)) => {
                let digest = batch_digest(world.lib, reqs, names, &who, principal.as_deref());
                if let Some((applied, recorded)) =
                    world.idempotency_of(&who, key).map_err(unread)?
                {
                    let replayed = if replays(&applied, &digest) {
                        replayed_batch(&world, reqs, &recorded).map_err(unread)?
                    } else {
                        None
                    };
                    return Ok(match replayed {
                        Some(out) => Ok(Batched::Replayed(out)),
                        None => Err(BatchFault::KeyReused {
                            key: key.to_string(),
                        }),
                    });
                }
                Some((who, key.to_string(), digest))
            }
            None => None,
        }
    };
    run_batch(store, reqs, names, keyed, false)
}

/// What a batch would answer on the store as it stands, nothing of it
/// written (ADR-0228 decision 12): the batch run on the writer, in its own
/// transaction, and rolled back whole, keeping not an event, not the numbers
/// it drew, not its refused request's row. Its answer is the batch's, the
/// state each request met the one the ones before it left, so unlike a
/// request's check it takes the writer, for as long as the batch would. A
/// satisfied verdict names events and ids the rollback undid, which the
/// next real write takes.
pub fn check_batch(
    store: &mut crate::store::Store,
    reqs: &[Request],
) -> Result<Result<Batched, BatchFault>, crate::store::StoreError> {
    check_batch_named(store, reqs, &[])
}

/// What a [`batch_named`] would answer on the store as it stands, its local
/// names resolved as the batch resolves them, nothing of it written
/// (ADR-0238 decision 5).
pub fn check_batch_named(
    store: &mut crate::store::Store,
    reqs: &[Request],
    names: &[LocalNames],
) -> Result<Result<Batched, BatchFault>, crate::store::StoreError> {
    if reqs.is_empty() {
        return Ok(Err(BatchFault::Empty));
    }
    if reqs.len() > BATCH_MOST {
        return Ok(Err(BatchFault::OverLimit { most: BATCH_MOST }));
    }
    let fault = {
        let world = store.snapshot()?;
        names_fault(&world, reqs, names)
    };
    if let Some(fault) = fault {
        return Ok(Err(fault));
    }
    {
        let world = store.snapshot()?;
        for (index, req) in reqs.iter().enumerate() {
            let held =
                unbatchable(&world, req).map_err(|e| crate::store::StoreError(e.to_string()))?;
            if let Some(why) = held {
                return Ok(Err(BatchFault::Held { index, why }));
            }
        }
    }
    run_batch(store, reqs, names, None, true)
}

/// The batch run, once nothing refuses it before: its key recorded where
/// it has one, the actor, the key and the batch's digest; checking, rolled
/// back whole however it ends, nothing of it kept.
fn run_batch(
    store: &mut crate::store::Store,
    reqs: &[Request],
    names: &[LocalNames],
    keyed: Option<(String, String, String)>,
    checking: bool,
) -> Result<Result<Batched, BatchFault>, crate::store::StoreError> {
    // a check keeps nothing, where a batch keeps a refused request's draws
    // and its row (ADR-0228 decision 6)
    let undo = |store: &mut crate::store::Store, refused: Option<usize>| {
        if checking {
            store.discard_batch()
        } else {
            store.abort_batch(refused)
        }
    };
    store.begin_batch()?;
    let mut applied = Vec::with_capacity(reqs.len());
    // each lid given, by the id of the object its request made (ADR-0238)
    let mut made = BTreeMap::new();
    for (index, sent) in reqs.iter().enumerate() {
        let req = &match store.snapshot() {
            Ok(world) => resolved(&world, sent, names.get(index), &made),
            Err(e) => {
                let _ = undo(store, None);
                return Err(e);
            }
        };
        // checked again on the state it runs on, the ones before it applied,
        // in the batch's transaction and with the writer held, so a target
        // the check before the batch could not resolve, as one an earlier
        // request makes, is held out by its type all the same (fail closed)
        let held = match store.snapshot() {
            Ok(world) => unbatchable(&world, req),
            Err(e) => {
                let _ = undo(store, None);
                return Err(e);
            }
        };
        let held = match held {
            Ok(held) => held,
            Err(e) => {
                let _ = undo(store, None);
                return Err(crate::store::StoreError(e.to_string()));
            }
        };
        if let Some(why) = held {
            undo(store, None)?;
            return Ok(Err(BatchFault::Held { index, why }));
        }
        #[cfg(feature = "faults")]
        fault_at(store, &index.to_string())?;
        let out = match request_told(store, req) {
            Ok(out) => out,
            Err(e) => {
                // a store error rolls the batch back, nothing of it kept
                let _ = undo(store, None);
                return Err(e);
            }
        };
        match out {
            Ok((v @ Verdict::Satisfied { .. }, told)) => {
                if let (Verdict::Satisfied { object_id, .. }, Some(lid)) =
                    (&v, names.get(index).and_then(|n| n.lid.as_ref()))
                {
                    made.insert(lid.clone(), object_id.clone());
                }
                // the names it gives what its effect created, bound as it
                // applies; one it cannot bind refuses the batch, none of it
                // applied (ADR-0242 decision 3)
                if let (
                    Verdict::Satisfied {
                        object_id, created, ..
                    },
                    Some(creates),
                ) = (&v, names.get(index).and_then(|n| n.creates.as_ref()))
                {
                    let bound = match store.snapshot() {
                        Ok(world) => bind_created(&world, creates, object_id, created),
                        Err(e) => {
                            let _ = undo(store, None);
                            return Err(e);
                        }
                    };
                    match bound {
                        Ok(Ok(pairs)) => made.extend(pairs),
                        Ok(Err(why)) => {
                            undo(store, None)?;
                            return Ok(Err(BatchFault::Named { index, why }));
                        }
                        Err(e) => {
                            let _ = undo(store, None);
                            return Err(crate::store::StoreError(e.to_string()));
                        }
                    }
                }
                applied.push((v, told));
            }
            answer => {
                // its row keeps its inputs as it sent them, a lid where it
                // named what the rollback unmakes (ADR-0238 decision 4)
                store.keep_sent_inputs(&sent.inputs);
                undo(store, Some(index))?;
                // what the rollback left unmade is named by no answer
                let world = store.snapshot()?;
                let answer = answer.map(|(v, mut told)| {
                    told.objects
                        .retain(|id| world.get(id).ok().flatten().is_some());
                    (unheld(v, &world), told)
                });
                return Ok(Ok(Batched::Refused {
                    index,
                    answer: Box::new(answer),
                }));
            }
        }
    }
    if checking {
        store.discard_batch()?;
        return Ok(Ok(Batched::Applied(applied)));
    }
    // the key recorded in the batch's own transaction, so only a batch that
    // commits replays
    if let Some((actor, key, digest)) = &keyed {
        let verdicts = json!({
            "batch": applied.iter().map(|(v, _)| recorded_verdict(v)).collect::<Vec<_>>(),
        });
        if let Err(e) = store.record_batch_key(actor, key, digest, &verdicts) {
            let _ = undo(store, None);
            return Err(e);
        }
    }
    #[cfg(feature = "faults")]
    fault_at(store, "commit")?;
    store.commit_batch()?;
    Ok(Ok(Batched::Applied(applied)))
}

/// A refusal's objects the store does not hold named by none, at any
/// depth: a call's target and an invariant's object, which a batch's
/// rollback may have left unmade, a later object then taking the id (D581).
fn unheld(v: Verdict, world: &World<'_>) -> Verdict {
    match unmade(v, world) {
        Verdict::InvariantViolated { failures, remedy } => Verdict::InvariantViolated {
            failures: failures
                .into_iter()
                .map(|mut f| {
                    f.object_id = f
                        .object_id
                        .filter(|id| world.get(id).ok().flatten().is_some());
                    f
                })
                .collect(),
            remedy,
        },
        other => other,
    }
}

/// What `check` answers (`library-api.md` §4): the verdict the request
/// would receive, and the guards it did not evaluate, so the verdict is
/// explicitly partial (ADR-0054).
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub verdict: Verdict,
    pub unevaluated: Vec<String>,
    /// What its refusal would tell beside it (`library-api.md` §4).
    pub told: Told,
}

/// The verdict a request would receive (`DESIGN.md` §10, ADR-0054),
/// simulating the same sequence on the store as it stands: lock-free and
/// side-effect-free, it writes nothing, not a row of the attempt log nor the
/// numbers it drew, and it asks no evaluator, naming each guard that would
/// have; a creation is checked given its type (ADR-0099).
pub fn check(
    store: &mut crate::store::Store,
    req: &Request,
) -> Result<Result<Checked, NotRun>, crate::store::StoreError> {
    let named = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let checking = Some(named.clone());
    let prepared = store.prepared.take();
    let decided = store.simulate(|world, alloc| {
        decide_as(
            world,
            alloc,
            req,
            &BTreeMap::new(),
            &checking,
            prepared.as_deref(),
        )
        .map(|(v, _, r)| {
            let t = told(world.lib, world, req, &v, &r);
            (v, t)
        })
    })?;
    Ok(decided.map(|(verdict, told)| Checked {
        verdict,
        unevaluated: named.borrow().clone(),
        told,
    }))
}

/// Everything a request had read when refused, the objects its outcome and
/// cascades reached included, at the versions it left them (`DESIGN.md` §7).
fn refused_reads(ctx: &Ctx<'_>) -> Result<Json, NotRun> {
    let mut read = ctx.read.clone();
    // and what its effects read before they stopped (ADR-0210 decision 5)
    read.merge(ctx.effect_read.borrow().clone());
    for e in &ctx.events {
        if let Some(o) = ctx.work.get(&e.object_id)? {
            read.objects.insert(o.id.clone(), o.version);
        }
    }
    Ok(read.record(ctx.work.now, None))
}

/// A refused request's row of the attempt log (`DESIGN.md` §6, §9): who
/// asked, as the request named them where the store holds no such actor,
/// and their kind, `unknown` then; the type, none for an unknown id; the
/// object, none for a refused creation or an unknown id; the transition; the
/// verdict, its clause, the first invariant for violated invariants, and its
/// remedy; whether the clause was unknown; and the request's values, a
/// personal input, and one the transition does not declare, named and
/// withheld (ADR-0105): what was sent under a name no declaration marks, or
/// to a transition there is none of, is no value an erasure could reach
/// (ATTEMPT-INPUTS). An approval its request
/// refused is a row of the proposed transition, on its object, naming the
/// proposal.
pub(crate) fn refused_attempt(
    world: &World<'_>,
    req: &Request,
    verdict: &Verdict,
    refusal: &Refusal,
) -> Result<crate::store::Attempt, NotRun> {
    let lib = world.lib;
    let (asked, proposal) = match refusal.approving.as_deref() {
        Some((p, held)) => (held, Some(p.clone())),
        None => (req, None),
    };
    let (type_, object_id) = match &asked.object_id {
        Some(id) => match world.get(id)? {
            Some(o) => (Some(o.type_.clone()), Some(id.clone())),
            None => (None, None),
        },
        None => (asked.type_.clone(), None),
    };
    let clause = match verdict {
        Verdict::Unsatisfied { clause, .. } => Some(clause.clone()),
        Verdict::InvariantViolated { failures, .. } => failures.first().map(|f| {
            if type_.as_deref() == Some(f.type_.as_str()) {
                f.invariant.clone()
            } else {
                format!("{}.{}", f.type_, f.invariant)
            }
        }),
        // a refused call's own clause, so the causes of one clause count
        // together under the transition requested (metric-scenarios.md §12)
        Verdict::CallRefused { clause, .. } => clause
            .as_deref()
            .map(|c| c.rsplit('.').next().unwrap_or(c).to_string()),
        _ => None,
    };
    let t = type_.as_deref().and_then(|n| lib.type_(n));
    let x = t.and_then(|t| t.transition(&asked.transition));
    // an input personal by its marking, by the attribute it names, or by
    // the personal attribute its effect writes it into, as check 10 reads
    // it (the audit's personal data S26)
    let personal = |k: &str| {
        x.and_then(|x| x.inputs.iter().find(|(n, _)| n == k))
            .map(|(_, i)| i.personal)
            .or_else(|| t.and_then(|t| t.attribute(k)).map(|a| a.personal))
            .unwrap_or(false)
            || t.is_some_and(|t| input_personal(lib, t, &asked.transition, k))
    };
    let declared = |k: &str| {
        x.is_some_and(|x| {
            x.inputs.iter().any(|(n, _)| n == k)
                || x.required_inputs.iter().any(|n| n == k)
                || x.optional_inputs.iter().any(|n| n == k)
        })
    };
    let mut values = serde_json::Map::new();
    let mut withheld = Vec::new();
    for (k, v) in &asked.inputs {
        if personal(k) || !declared(k) {
            withheld.push(k.clone());
        } else {
            values.insert(k.clone(), v.clone());
        }
    }
    let mut request_values = json!({ "inputs": values });
    if let Some(at) = asked.occurred_at {
        request_values["occurred_at"] = json!(crate::value::timestamp_text(at));
    }
    let who = resolve_actor(world, &req.actor)?;
    let principal = match &req.principal {
        Some(p) => Some(resolve_actor(world, p)?.map_or_else(|| p.clone(), |w| w.id)),
        None => None,
    };
    Ok(crate::store::Attempt {
        at: world.now,
        actor_id: who
            .as_ref()
            .map_or_else(|| req.actor.clone(), |w| w.id.clone()),
        actor_kind: who.map_or_else(|| "unknown".to_string(), |w| w.kind),
        // the principal as resolved, or as named where the store holds none
        principal,
        type_,
        object_id,
        transition: Some(asked.transition.clone()),
        verdict: verdict.kind().to_string(),
        clause,
        remedy: verdict
            .remedy()
            .map_or_else(String::new, |r| r.text().to_string()),
        unknown: refusal.unknown,
        enforced: true,
        flagged: false,
        applied_position: None,
        context: req.context.clone(),
        proposal,
        batch_index: None,
        request_values,
        withheld,
        declaration_version: lib.version,
        reads: refusal.reads.clone(),
        consulted: refusal.consulted.clone(),
        txn: 0,
        // a refused call's target, and the verdict it received (ADR-0159)
        call: match verdict {
            Verdict::CallRefused {
                object_id, verdict, ..
            } => json!({ "object": object_id, "verdict": verdict.kind() }),
            _ => Json::Null,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::OPERATOR;
    use crate::store::Store;

    const JOBS: &str = r#"
module: jobs
categories: [inbound, live, closed]
enumerations: { Priority: [LOW, HIGH] }
types:
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
  Job:
    attributes:
      title: { type: string }
      priority: { type: Priority, optional: true }
      hours: { type: int, optional: true }
      note: { type: string, optional: true }
      engineer: { reference: User, optional: true }
    states:
      OPEN: { category: inbound }
      WORKING: { category: live, required_attributes: [engineer] }
      DONE: { category: closed, final: true }
    conditions:
      small: { expression: inputs.hours is null or inputs.hours < 10, remedy: self_serviceable }
      prioritised: { expression: priority is not null, remedy: self_serviceable }
    invariants:
      bounded: { expression: hours is null or hours >= 0 }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title], optional_inputs: [priority, hours, note] }
      start: { kind: external, from: [OPEN], to: WORKING, optional_inputs: [engineer], guards: { small: deny, prioritised: warn } }
      estimate: { kind: internal, from: any, required_inputs: [hours], guards: { small: deny } }
      annotate: { kind: internal, from: [OPEN], required_inputs: [note] }
      finish: { kind: external, from: [WORKING], to: DONE }
      archive: { kind: internal, from: [DONE], only_via: [finish] }
"#;

    fn store() -> Store {
        let lib = Library::load(&[("jobs.yaml".into(), JOBS.into())]).unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    /// A subtype's own invariant named as one its base's attribute
    /// generates, a marked text's `<attribute>_not_blank` or a value's
    /// `<attribute>_<invariant>`, is refused when the library is read, as one
    /// named after the type's own attribute is; a subtype without one holds
    /// the inherited invariant, a blank written by an effect refused
    /// `invariant_violated` and nothing written (ADR-0257 decision 3,
    /// ADR-0255). On both backends.
    #[test]
    fn a_subtype_holds_the_invariants_its_bases_attributes_generate() {
        const SPACES: &str = r#"
module: spaces
categories: [live, closed]
values:
  Span:
    attributes:
      first: { type: int }
      last: { type: int }
    invariants:
      in_order: { expression: first <= last }
types:
  Space:
    abstract: true
    attributes:
      memo: { type: string, optional: true, not_blank: true }
      span: { type: Span, optional: true }
  Cell:
    extends: Space
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON }
      write:
        kind: internal
        from: [ON]
        inputs:
          text: { type: string }
        effect:
          - assign: { location: memo, expr: inputs.text }
{own}"#;
        let suite = |invariant: &str| {
            SPACES.replace(
                "{own}",
                &format!(
                    "  Suite:\n    extends: Space\n    states:\n      ON: {{ category: live }}\n    invariants:\n      {invariant}: {{ expression: memo != \"x\" }}\n    transitions:\n      add: {{ kind: initial, to: ON }}\n"
                ),
            )
        };
        for (name, from) in [
            ("memo_not_blank", "Space.memo's not_blank generates"),
            (
                "span_in_order",
                "Space.span holds of its value Span's in_order",
            ),
        ] {
            let refused = Library::load(&[("spaces.yaml".into(), suite(name))])
                .err()
                .unwrap_or_else(|| panic!("{name} was taken"));
            assert_eq!(
                refused.message,
                format!(
                    "Suite.{name} is the invariant {from}, which Suite inherits; name the type's invariant otherwise ({})",
                    if name == "memo_not_blank" {
                        "ADR-0257"
                    } else {
                        "ADR-0255"
                    }
                ),
                "{name}"
            );
        }
        // an invariant of another name is the subtype's own
        Library::load(&[("spaces.yaml".into(), suite("memo_said"))]).unwrap();
        let lib = Library::load(&[("spaces.yaml".into(), SPACES.replace("{own}", ""))]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let cell = created(&req(&mut s, "add", OPERATOR, ("Cell", true), json!({})));
        let v = req(
            &mut s,
            "write",
            OPERATOR,
            (&cell, false),
            json!({"text": "  "}),
        );
        assert!(
            matches!(&v, Verdict::InvariantViolated { failures, .. }
                if failures.iter().any(|f| f.invariant == "memo_not_blank")),
            "{v:?}"
        );
        let held = s
            .snapshot()
            .unwrap()
            .whole(&cell)
            .unwrap()
            .unwrap()
            .attr("memo");
        assert!(held.is_absent(), "{held:?}");
    }

    /// An optional input the transition lists in `clearable_inputs`, given
    /// as null, clears its attribute as `clear` does, a write its event
    /// records; left out, the attribute keeps its value (issue #71,
    /// ADR-0262). It clears a text marked `not_blank`, whose blank is still
    /// refused, and a reference, which names no object. An input a
    /// transition does not list clearable keeps its value given null, and a
    /// call passing an absent value clears nothing, since a call passes none.
    /// On both backends.
    #[test]
    fn a_clearable_input_given_null_clears_its_attribute() {
        const VISITS: &str = r#"
module: visits
categories: [live, closed]
types:
  Person:
    attributes:
      name: { type: string }
    states:
      ON: { category: live }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [name] }
  Visit:
    attributes:
      days: { type: int, optional: true }
      note: { type: string, optional: true }
      marked: { type: string, optional: true, not_blank: true }
      host: { reference: Person, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [days, note, marked, host] }
      edit: { kind: internal, from: [OPEN], optional_inputs: [days, note, marked, host], clearable_inputs: [note, marked, host] }
      touch: { kind: internal, from: [OPEN], optional_inputs: [note] }
  Desk:
    attributes:
      visit: { reference: Visit }
      memo: { type: string, optional: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [visit], optional_inputs: [memo] }
      relay:
        kind: internal
        from: [ON]
        effect:
          - call: { target: visit, transition: edit, inputs: { note: memo } }
"#;
        let lib = Library::load(&[("visits.yaml".into(), VISITS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let host = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"name": "Lee"}),
        ));
        let mut visit = || {
            created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Visit", true),
                json!({"days": 1, "note": "first", "marked": "first", "host": host}),
            ))
        };
        let (a, b, c) = (visit(), visit(), visit());
        let satisfied = |v: &Verdict| assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let held = |s: &Store, id: &str, a: &str| {
            s.snapshot().unwrap().whole(id).unwrap().unwrap().attr(a)
        };
        // a null clears the text, a write the event records; the rest kept
        satisfied(&req(
            &mut s,
            "edit",
            OPERATOR,
            (&a, false),
            json!({"note": null}),
        ));
        assert!(held(&s, &a, "note").is_absent());
        assert_eq!(held(&s, &a, "marked"), Value::Text("first".into()));
        let last = s.history(&a).unwrap().last().unwrap().clone();
        assert_eq!(last.payload["wrote"], json!({"note": null}), "{last:?}");
        assert_eq!(last.payload["inputs"], json!({"note": null}), "{last:?}");
        // left out, kept
        satisfied(&req(
            &mut s,
            "edit",
            OPERATOR,
            (&b, false),
            json!({"days": 3}),
        ));
        assert_eq!(held(&s, &b, "note"), Value::Text("first".into()));
        assert_eq!(held(&s, &b, "days"), Value::Int(3));
        // a text marked not_blank cleared, its blank still refused
        let blank = req(
            &mut s,
            "edit",
            OPERATOR,
            (&b, false),
            json!({"marked": "  "}),
        );
        assert!(
            matches!(&blank, Verdict::InvalidInput { inputs, .. } if inputs == &["marked".to_string()]),
            "{blank:?}"
        );
        satisfied(&req(
            &mut s,
            "edit",
            OPERATOR,
            (&b, false),
            json!({"marked": null}),
        ));
        assert!(held(&s, &b, "marked").is_absent());
        // a reference cleared, naming no object
        satisfied(&req(
            &mut s,
            "edit",
            OPERATOR,
            (&c, false),
            json!({"host": null}),
        ));
        assert!(held(&s, &c, "host").is_absent());
        // not clearable on another transition: a null kept as not supplied
        satisfied(&req(
            &mut s,
            "touch",
            OPERATOR,
            (&b, false),
            json!({"note": null}),
        ));
        assert_eq!(held(&s, &b, "note"), Value::Text("first".into()));
        // a call passing an absent value clears nothing
        let desk = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Desk", true),
            json!({"visit": c}),
        ));
        satisfied(&req(&mut s, "relay", OPERATOR, (&desk, false), json!({})));
        assert_eq!(held(&s, &c, "note"), Value::Text("first".into()));
    }

    fn req(s: &mut Store, xn: &str, actor: &str, target: (&str, bool), inputs: Json) -> Verdict {
        let (name, is_type) = target;
        let r = Request {
            transition: xn.into(),
            actor: actor.into(),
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

    /// A booking's days and a proposal of others, each a value of one
    /// `DayRange`, its fields read by a guard (ADR-0254).
    const BOOKINGS: &str = r#"
module: bookings
categories: [live, closed]
values:
  DayRange:
    description: A span of days, its first no later than its last.
    attributes:
      first: { type: date }
      last: { type: date }
      note: { type: string, optional: true }
types:
  Booking:
    attributes:
      days: { type: DayRange }
      proposed: { type: DayRange, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      days_in_order: { expression: days.first <= days.last, remedy: self_serviceable }
      proposed_in_order: { expression: inputs.proposed.first <= inputs.proposed.last, remedy: self_serviceable }
    transitions:
      book: { kind: initial, to: OPEN, required_inputs: [days], guards: { days_in_order: deny } }
      propose: { kind: internal, from: [OPEN], required_inputs: [proposed], guards: { proposed_in_order: deny } }
      accept:
        kind: internal
        from: [OPEN]
        effect:
          - assign: { location: days, expr: proposed }
          - clear: [proposed]
"#;

    /// A value of several fields is taken as an input whole, its fields
    /// decoded each as its type, held across a restart of what is read,
    /// read field by field by a guard, assigned whole from another of its
    /// value and cleared, and answered as a nested object, an absent field
    /// as null; an input of another shape, or lacking a required field, is
    /// refused (ADR-0254 decisions 2, 5, 6 and 7).
    #[test]
    fn a_value_of_several_fields_is_held_and_read_by_its_fields() {
        let lib = Library::load(&[("bookings.yaml".into(), BOOKINGS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let book = |s: &mut Store, days: Json| {
            req(
                s,
                "book",
                OPERATOR,
                ("Booking", true),
                json!({ "days": days }),
            )
        };
        let b = created(&book(
            &mut s,
            json!({"first": "2026-11-02", "last": "2026-11-04"}),
        ));
        let held = |s: &Store, a: &str| {
            let w = s.snapshot().unwrap();
            crate::wire::encode(&w.whole(&b).unwrap().unwrap().attr(a))
        };
        assert_eq!(
            held(&s, "days"),
            json!({"first": "2026-11-02", "last": "2026-11-04", "note": null})
        );
        assert_eq!(held(&s, "proposed"), json!(null));
        assert!(
            matches!(book(&mut s, json!({"first": "2026-11-05", "last": "2026-11-04"})),
                Verdict::Unsatisfied { ref clause, .. } if clause == "days_in_order"),
            "the guard reads the value's fields"
        );
        for (given, reason) in [
            (json!({"first": "2026-11-02"}), InputReason::Malformed),
            (
                json!({"first": "2026-11-02", "last": "2026-11-04", "end": "x"}),
                InputReason::WrongType,
            ),
            (
                json!({"first": "2 Nov", "last": "2026-11-04"}),
                InputReason::Malformed,
            ),
            (json!("2026-11-02"), InputReason::WrongType),
        ] {
            assert_eq!(
                book(&mut s, given.clone()),
                Verdict::InvalidInput {
                    inputs: vec!["days".into()],
                    reasons: vec![reason],
                    entries: vec![]
                },
                "{given}"
            );
        }
        let proposed = json!({"first": "2026-11-09", "last": "2026-11-12", "note": "longer"});
        let v = req(
            &mut s,
            "propose",
            OPERATOR,
            (&b, false),
            json!({ "proposed": proposed }),
        );
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        assert_eq!(held(&s, "proposed"), proposed);
        let v = req(
            &mut s,
            "propose",
            OPERATOR,
            (&b, false),
            json!({ "proposed": {"first": "2026-11-12", "last": "2026-11-09"} }),
        );
        assert!(
            matches!(v, Verdict::Unsatisfied { ref clause, .. } if clause == "proposed_in_order"),
            "an input's fields are read: {v:?}"
        );
        assert!(matches!(
            req(&mut s, "accept", OPERATOR, (&b, false), json!({})),
            Verdict::Satisfied { .. }
        ));
        assert_eq!(held(&s, "days"), proposed, "assigned whole");
        assert_eq!(held(&s, "proposed"), json!(null), "cleared whole");
    }

    /// A value's invariant holds for each attribute holding it, as that
    /// attribute's invariant `<attribute>_<invariant>`: a write breaking it
    /// is refused naming it, and an absent value holds it (ADR-0255).
    #[test]
    fn a_values_invariant_holds_for_each_attribute_holding_it() {
        const SPANS: &str = r#"
module: spans
categories: [live, closed]
values:
  DayRange:
    description: A span of days.
    attributes:
      first: { type: date }
      last: { type: date }
      label: { type: string, optional: true }
    invariants:
      in_order: { description: The first day is no later than the last., expression: 'first <= last and label != "first"' }
types:
  Booking:
    attributes:
      days: { type: DayRange }
      proposed: { type: DayRange, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      book: { kind: initial, to: OPEN, required_inputs: [days], optional_inputs: [proposed] }
      propose: { kind: internal, from: [OPEN], required_inputs: [proposed] }
"#;
        let lib = Library::load(&[("spans.yaml".into(), SPANS.into())]).unwrap();
        let t = lib.type_("Booking").unwrap();
        let names: Vec<&str> = t.invariants.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["days_in_order", "proposed_in_order"]);
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let broken = |v: &Verdict| match v {
            Verdict::InvariantViolated { failures, .. } => {
                failures.iter().map(|f| f.invariant.clone()).collect()
            }
            _ => Vec::new(),
        };
        let v = req(
            &mut s,
            "book",
            OPERATOR,
            ("Booking", true),
            json!({"days": {"first": "2026-11-05", "last": "2026-11-04"}}),
        );
        assert_eq!(broken(&v), ["days_in_order"], "{v:?}");
        // a string holding a field's name is the string, not the field
        let v = req(
            &mut s,
            "book",
            OPERATOR,
            ("Booking", true),
            json!({"days": {"first": "2026-11-02", "last": "2026-11-04", "label": "first"}}),
        );
        assert_eq!(broken(&v), ["days_in_order"], "{v:?}");
        let b = created(&req(
            &mut s,
            "book",
            OPERATOR,
            ("Booking", true),
            json!({"days": {"first": "2026-11-02", "last": "2026-11-04"}}),
        ));
        let v = req(
            &mut s,
            "propose",
            OPERATOR,
            (&b, false),
            json!({"proposed": {"first": "2026-11-12", "last": "2026-11-09"}}),
        );
        assert_eq!(broken(&v), ["proposed_in_order"], "{v:?}");
        assert!(matches!(
            req(
                &mut s,
                "propose",
                OPERATOR,
                (&b, false),
                json!({"proposed": {"first": "2026-11-09", "last": "2026-11-12"}})
            ),
            Verdict::Satisfied { .. }
        ));
    }

    /// A creation's guard reads a member the creation takes as an input as
    /// the value supplied, its object having none before it, by its bare
    /// name and as `this.<member>`; a member the creation writes only in its
    /// effect stays absent to it; and the same condition guards a later act
    /// over the stored value, so a rule checked on both is declared once
    /// (issue #64, ADR-0251).
    #[test]
    fn a_creations_guard_reads_a_member_it_takes_as_supplied() {
        const GRANTS: &str = r#"
module: grants
categories: [live, closed]
types:
  Person:
    attributes:
      name: { type: string }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
  Grant:
    attributes:
      person: { reference: Person }
      n: { type: int }
      note: { type: string, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      person_active: { expression: person.state == Person.ACTIVE, remedy: self_serviceable }
      positive: { expression: this.n > 0, remedy: self_serviceable }
      unnoted: { expression: note is null, remedy: self_serviceable }
    transitions:
      grant: { kind: initial, to: OPEN, required_inputs: [person, n], guards: { person_active: deny, positive: deny } }
      grant_noting:
        kind: initial
        to: OPEN
        required_inputs: [person, n]
        guards: { unnoted: deny }
        effect:
          - assign: { location: note, expr: '"noted"' }
      change: { kind: internal, from: [OPEN], guards: { person_active: deny } }
"#;
        let lib = Library::load(&[("grants.yaml".into(), GRANTS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ada = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"name": "Ada"}),
        ));
        let bo = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"name": "Bo"}),
        ));
        assert!(matches!(
            req(&mut s, "leave", OPERATOR, (&bo, false), json!({})),
            Verdict::Satisfied { .. }
        ));
        let refused_by =
            |v: &Verdict, g: &str| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == g);
        let grant = created(&req(
            &mut s,
            "grant",
            OPERATOR,
            ("Grant", true),
            json!({"person": ada, "n": 1}),
        ));
        let v = req(
            &mut s,
            "grant",
            OPERATOR,
            ("Grant", true),
            json!({"person": ada, "n": 0}),
        );
        assert!(refused_by(&v, "positive"), "{v:?}");
        let v = req(
            &mut s,
            "grant",
            OPERATOR,
            ("Grant", true),
            json!({"person": bo, "n": 1}),
        );
        assert!(refused_by(&v, "person_active"), "{v:?}");
        // the note its effect writes is absent to its guards
        let noted = created(&req(
            &mut s,
            "grant_noting",
            OPERATOR,
            ("Grant", true),
            json!({"person": ada, "n": 1}),
        ));
        let held = s
            .snapshot()
            .unwrap()
            .whole(&noted)
            .unwrap()
            .unwrap()
            .attr("note");
        assert_eq!(held, Value::Text("noted".into()));
        // the same condition on a later act reads the stored person
        assert!(matches!(
            req(&mut s, "change", OPERATOR, (&grant, false), json!({})),
            Verdict::Satisfied { .. }
        ));
        assert!(matches!(
            req(&mut s, "leave", OPERATOR, (&ada, false), json!({})),
            Verdict::Satisfied { .. }
        ));
        let v = req(&mut s, "change", OPERATOR, (&grant, false), json!({}));
        assert!(refused_by(&v, "person_active"), "{v:?}");
    }

    /// A text marked `not_blank` is never written blank: its input, an
    /// attribute's or a transition's own, refused `malformed` empty once
    /// trimmed, as `trim` reads white space, whether a request sends it, a
    /// call passes it, a default gives it or a proposal is filed with it, an
    /// optional one left out taken;
    /// an effect writing it blank refused by the invariant the library
    /// generates, `<attribute>_not_blank`; and a text that is not blank
    /// written as sent (issue #69, ADR-0257).
    #[test]
    fn a_text_marked_not_blank_is_never_written_blank() {
        const NOTES: &str = r#"
module: notes
categories: [live, closed]
types:
  Note:
    attributes:
      text: { type: string, not_blank: true }
      memo: { type: string, optional: true, not_blank: true }
    states:
      KEPT: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text], optional_inputs: [memo] }
      blur:
        kind: internal
        from: [KEPT]
        inputs:
          with: { type: string }
        effect:
          - assign: { location: memo, expr: inputs.with }
      annotate:
        kind: internal
        from: [KEPT]
        inputs:
          why: { type: string, not_blank: true }
      relay:
        kind: internal
        from: [KEPT]
        effect:
          - call: { target: this, transition: annotate, inputs: { why: '"  "' } }
      stamp:
        kind: internal
        from: [KEPT]
        inputs:
          tag: { type: string, not_blank: true, default: '"  "' }
      close:
        kind: external
        from: [KEPT]
        to: GONE
        proposable: true
        inputs:
          reason: { type: string, not_blank: true }
          aside: { type: string, optional: true, not_blank: true }
"#;
        let lib = Library::load(&[("notes.yaml".into(), NOTES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let malformed = |v: &Verdict, input: &str| {
            matches!(v, Verdict::InvalidInput { inputs, reasons, .. }
                if inputs == &[input.to_string()] && reasons == &[InputReason::Malformed])
        };
        let held = |s: &mut Store, id: &str, a: &str| {
            s.snapshot().unwrap().whole(id).unwrap().unwrap().attr(a)
        };
        for blank in ["", "   ", "\t\n\u{3000}"] {
            let v = req(
                &mut s,
                "write",
                OPERATOR,
                ("Note", true),
                json!({"text": blank}),
            );
            assert!(malformed(&v, "text"), "text {blank:?}: {v:?}");
            let v = req(
                &mut s,
                "write",
                OPERATOR,
                ("Note", true),
                json!({"text": "a", "memo": blank}),
            );
            assert!(malformed(&v, "memo"), "memo {blank:?}: {v:?}");
        }
        // a text that is not blank is written as sent, U+001C among them,
        // which Unicode's White_Space does not hold
        for text in [" a ", "\u{1c}"] {
            let note = created(&req(
                &mut s,
                "write",
                OPERATOR,
                ("Note", true),
                json!({"text": text}),
            ));
            assert_eq!(held(&mut s, &note, "text"), Value::Text(text.into()));
            assert_eq!(held(&mut s, &note, "memo"), Value::Absent, "left out");
        }
        let note = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"text": "a"}),
        ));
        // an effect writing it blank breaks the invariant it holds
        let v = req(
            &mut s,
            "blur",
            OPERATOR,
            (&note, false),
            json!({"with": "  "}),
        );
        assert!(
            matches!(v, Verdict::InvariantViolated { .. })
                && v.clause().as_deref() == Some("memo_not_blank"),
            "{v:?}"
        );
        assert_eq!(
            held(&mut s, &note, "memo"),
            Value::Absent,
            "nothing written"
        );
        created(&req(
            &mut s,
            "blur",
            OPERATOR,
            (&note, false),
            json!({"with": "m"}),
        ));
        // a call passing a blank text is refused as a request sending it is,
        // and so is a default giving one
        let v = req(&mut s, "relay", OPERATOR, (&note, false), json!({}));
        assert!(
            matches!(&v, Verdict::CallRefused { verdict, .. } if malformed(verdict, "why")),
            "the call: {v:?}"
        );
        let v = req(&mut s, "stamp", OPERATOR, (&note, false), json!({}));
        assert!(malformed(&v, "tag"), "the default: {v:?}");
        // a proposal of it is refused as the request would be, when it is
        // filed, not when it is decided
        let proposal = Request {
            transition: "close".into(),
            actor: OPERATOR.into(),
            object_id: Some(note.clone()),
            type_: None,
            inputs: [("reason".to_string(), json!("  "))].into_iter().collect(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let v = request(&mut s, &proposal).unwrap().unwrap();
        assert!(malformed(&v, "reason"), "the proposal: {v:?}");
        // a transition's own inputs, required and optional
        for (inputs, input) in [
            (json!({"reason": " "}), "reason"),
            (json!({"reason": "done", "aside": ""}), "aside"),
        ] {
            let v = req(&mut s, "close", OPERATOR, (&note, false), inputs);
            assert!(malformed(&v, input), "{input}: {v:?}");
        }
        created(&req(
            &mut s,
            "close",
            OPERATOR,
            (&note, false),
            json!({"reason": "done"}),
        ));
    }

    /// `trim` takes the white space around a string away, Unicode's
    /// White_Space and no other, so a guard refuses a text that is only white
    /// space for every writer; what the request writes is as it was sent, and
    /// an absent reason is unknown, which the guard refuses (issue #63,
    /// ADR-0249).
    #[test]
    fn a_guard_refuses_a_text_of_white_space_alone_by_trim() {
        const CARDS: &str = r#"
module: cards
categories: [live, closed]
types:
  Card:
    attributes:
      title: { type: string }
      reason: { type: string, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      reason_said: { expression: 'trim(inputs.reason) != ""', remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [title] }
      close: { kind: external, from: [OPEN], to: DONE, optional_inputs: [reason], guards: { reason_said: deny } }
"#;
        let lib = Library::load(&[("cards.yaml".into(), CARDS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let said = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "reason_said");
        for (reason, applies) in [
            (json!("   "), false),
            (json!("\t\n\u{3000}"), false),
            (json!(""), false),
            (json!(" a "), true),
            // U+001C, which Python's strip takes and Unicode's White_Space does not
            (json!("\u{1c}"), true),
        ] {
            let card = created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("Card", true),
                json!({"title": "T"}),
            ));
            let v = req(
                &mut s,
                "close",
                OPERATOR,
                (&card, false),
                json!({"reason": reason}),
            );
            if applies {
                assert!(matches!(v, Verdict::Satisfied { .. }), "{reason}: {v:?}");
                let held = s
                    .snapshot()
                    .unwrap()
                    .whole(&card)
                    .unwrap()
                    .unwrap()
                    .attr("reason");
                assert_eq!(
                    held,
                    Value::Text(reason.as_str().unwrap().to_string()),
                    "written as sent"
                );
            } else {
                assert!(said(&v), "{reason}: {v:?}");
            }
        }
        let card = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Card", true),
            json!({"title": "T"}),
        ));
        let v = req(&mut s, "close", OPERATOR, (&card, false), json!({}));
        assert!(said(&v), "absent: {v:?}");
    }

    /// A plan's end a whole number of calendar months after its start, held
    /// by a guard and by an invariant every writer meets (#96, ADR-0276): the
    /// day kept or the month's last, an end of another length refused, a
    /// date moved past the calendar refused as `value_in_range` where it
    /// would read as unknown, and a count left out refused by the guard
    /// reading it, unknown.
    #[test]
    fn a_date_moved_by_months_holds_a_plans_length() {
        const PLANS: &str = r#"
module: plans
categories: [live, closed]
types:
  Plan:
    attributes:
      starts_on: { type: date }
      months: { type: int }
      ends_on: { type: date }
    states:
      ACTIVE: { category: live }
      ENDED: { category: closed, final: true }
    invariants:
      whole_months: { expression: 'ends_on == add_months(starts_on, months)' }
    conditions:
      ends_its_months_on: { expression: 'inputs.ends_on == add_months(inputs.starts_on, inputs.months)', remedy: self_serviceable }
      lands: { expression: 'add_months(ends_on, inputs.more) > starts_on', remedy: self_serviceable }
    transitions:
      open: { kind: initial, to: ACTIVE, required_inputs: [starts_on, months, ends_on], guards: { ends_its_months_on: deny } }
      take: { kind: initial, to: ACTIVE, required_inputs: [starts_on, months, ends_on] }
      extend:
        kind: internal
        from: [ACTIVE]
        inputs: { more: { type: int, optional: true } }
        guards: { lands: deny }
        effect:
          - assign: { location: months, expr: months + inputs.more }
          - assign: { location: ends_on, expr: 'add_months(starts_on, months)' }
      end: { kind: external, from: [ACTIVE], to: ENDED }
"#;
        let lib = Library::load(&[("plans.yaml".into(), PLANS.into())]).unwrap();
        // the invariant reads its own object alone, as one calling `length`
        // does, so a write re-checks no other plan
        assert_eq!(invariant_reach(&lib, &lib.types["Plan"]), Reach::Itself);
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let plan = |starts: &str, months: i64, ends: &str| json!({"starts_on": starts, "months": months, "ends_on": ends});
        let out_of_range = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range");
        let guarded = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "ends_its_months_on");
        // the guard: the day kept, or the target month's last
        for (starts, months, ends) in [
            ("2026-01-31", 1, "2026-02-28"),
            ("2026-04-30", 1, "2026-05-30"),
            ("2027-02-28", 1, "2027-03-28"),
            ("2028-01-31", 1, "2028-02-29"),
            ("2028-02-29", 12, "2029-02-28"),
            ("2026-03-31", -1, "2026-02-28"),
        ] {
            let v = req(
                &mut s,
                "open",
                OPERATOR,
                ("Plan", true),
                plan(starts, months, ends),
            );
            assert!(
                matches!(v, Verdict::Satisfied { .. }),
                "{starts} + {months}: {v:?}"
            );
        }
        for (starts, months, ends) in [
            ("2026-01-31", 1, "2026-03-02"),
            ("2026-01-31", 1, "2026-03-03"),
            ("2026-04-30", 1, "2026-05-31"),
        ] {
            let v = req(
                &mut s,
                "open",
                OPERATOR,
                ("Plan", true),
                plan(starts, months, ends),
            );
            assert!(guarded(&v), "{starts} + {months} as {ends}: {v:?}");
        }
        // past the calendar, from the guard, with no value, never unknown
        for (starts, months) in [
            ("9999-12-01", 1),
            ("0001-01-31", -1),
            ("2026-01-01", i64::MAX),
        ] {
            let v = req(
                &mut s,
                "open",
                OPERATOR,
                ("Plan", true),
                plan(starts, months, "2026-01-01"),
            );
            assert!(out_of_range(&v), "{starts} + {months}: {v:?}");
        }
        // the invariant: a writer giving an end of another length is refused
        let v = req(
            &mut s,
            "take",
            OPERATOR,
            ("Plan", true),
            plan("2026-01-31", 1, "2026-03-02"),
        );
        assert!(matches!(v, Verdict::InvariantViolated { .. }), "{v:?}");
        let v = req(
            &mut s,
            "take",
            OPERATOR,
            ("Plan", true),
            plan("2026-01-31", 1, "2026-02-28"),
        );
        let taken = created(&v);
        // an effect computing the end from the start, its months as the step
        // before wrote them, where moving the end itself would give
        // 2026-03-28 for 2026-01-31 plus two months
        let v = req(
            &mut s,
            "extend",
            OPERATOR,
            (&taken, false),
            json!({"more": 1}),
        );
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let snapshot = s.snapshot().unwrap();
        let held = snapshot.whole(&taken).unwrap().unwrap();
        assert_eq!(
            held.attr("ends_on"),
            Value::Date(crate::value::parse_date("2026-03-31").unwrap())
        );
        assert_eq!(held.attr("months"), Value::Int(2));
        // a count left out: the guard reading it is unknown, and refuses
        let v = req(&mut s, "extend", OPERATOR, (&taken, false), json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "lands"),
            "{v:?}"
        );
        // an effect moving a date past the calendar writes nothing
        let v = req(
            &mut s,
            "extend",
            OPERATOR,
            (&taken, false),
            json!({"more": 96_000}),
        );
        assert!(out_of_range(&v), "{v:?}");
        let snapshot = s.snapshot().unwrap();
        let held = snapshot.whole(&taken).unwrap().unwrap();
        assert_eq!(held.attr("months"), Value::Int(2));
    }

    /// A line's quantity whole where it counts units, and fractional where it
    /// sells time (#97, ADR-0278): `is_whole` holds the rule as an invariant
    /// every writer meets, a counted line opens a unit per unit sold through
    /// `whole`, and `whole` of a fraction, or of a whole past 64 bits,
    /// refuses as `value_in_range` wherever it is evaluated, never reading
    /// as unknown, but on the side of an `or` that does not decide.
    #[test]
    fn a_whole_decimal_counts_units_and_a_fraction_refuses() {
        const LINES: &str = r#"
module: lines
categories: [live, closed]
types:
  Unit:
    attributes:
      line: { reference: Line, opposite: units }
      number: { type: int }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [line, number] }
      finish: { kind: external, from: [OPEN], to: DONE }
  Line:
    attributes:
      quantity: { type: "decimal(30,2)" }
      by_time: { type: bool }
      counted: { type: int, optional: true }
      units: { reference: "Unit[]", opposite: line }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    derived_attributes:
      sold: { expression: 'if by_time then 0 else whole(quantity)' }
    invariants:
      whole_units: { expression: 'by_time or is_whole(quantity)' }
    conditions:
      counts_units: { expression: not by_time, remedy: self_serviceable }
      few: { expression: 'whole(quantity) <= 10', remedy: self_serviceable }
      either: { expression: 'by_time or whole(quantity) >= 1', remedy: self_serviceable }
    transitions:
      take: { kind: initial, to: OPEN, required_inputs: [quantity, by_time] }
      open_units:
        kind: internal
        from: [OPEN]
        guards: { counts_units: deny }
        effect: [ { foreach: { item: n, range: whole(quantity), limit: 100, steps: [ { create: { type: Unit, transition: add, inputs: { line: this, number: n } } } ] } } ]
      spread:
        kind: internal
        from: [OPEN]
        effect: [ { foreach: { item: n, range: whole(quantity), limit: 100, steps: [ { create: { type: Unit, transition: add, inputs: { line: this, number: n } } } ] } } ]
      count: { kind: internal, from: [OPEN], effect: [ { assign: { location: counted, expr: sold } } ] }
      count_millions: { kind: internal, from: [OPEN], effect: [ { assign: { location: counted, expr: 'whole(quantity * 1000000)' } } ] }
      check_few: { kind: internal, from: [OPEN], guards: { few: deny } }
      either_way: { kind: internal, from: [OPEN], guards: { either: deny } }
      close: { kind: external, from: [OPEN], to: DONE }
"#;
        let lib = Library::load(&[("lines.yaml".into(), LINES.into())]).unwrap();
        // the invariant reads its own object alone, as one calling `length`
        // does, so a write re-checks no other line, by either reading of
        // what it reaches
        assert_eq!(invariant_reach(&lib, &lib.types["Line"]), Reach::Itself);
        for (_, e) in &lib.types["Line"].invariants {
            assert!(reads_only_this(
                &lib,
                &lib.types["Line"],
                e,
                &mut BTreeSet::new()
            ));
            assert_eq!(
                traversals(&lib, &lib.types["Line"], e),
                Some(BTreeSet::new())
            );
        }
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let line = |s: &mut Store, quantity: &str, by_time: bool| {
            req(
                s,
                "take",
                OPERATOR,
                ("Line", true),
                json!({"quantity": quantity, "by_time": by_time}),
            )
        };
        let on = |s: &mut Store, id: &str, xn: &str| req(s, xn, OPERATOR, (id, false), json!({}));
        let out_of_range = |v: &Verdict| v.clause().as_deref() == Some("value_in_range");
        let held = |s: &Store, id: &str, m: &str| {
            s.snapshot().unwrap().whole(id).unwrap().unwrap().attr(m)
        };
        // a counted line of three opens three units, and counts them
        let three = created(&line(&mut s, "3.00", false));
        let v = on(&mut s, &three, "open_units");
        assert!(
            matches!(&v, Verdict::Satisfied { created, .. } if created.len() == 3),
            "{v:?}"
        );
        assert!(matches!(
            on(&mut s, &three, "count"),
            Verdict::Satisfied { .. }
        ));
        assert_eq!(held(&s, &three, "counted"), Value::Int(3));
        assert!(matches!(
            on(&mut s, &three, "check_few"),
            Verdict::Satisfied { .. }
        ));
        // a counted line of a unit and a half is refused by the invariant
        let v = line(&mut s, "1.50", false);
        assert_eq!(v.clause().as_deref(), Some("whole_units"), "{v:?}");
        // a time line of an hour and a half holds, and opens no unit
        let hours = created(&line(&mut s, "1.50", true));
        let v = on(&mut s, &hours, "open_units");
        assert_eq!(v.clause().as_deref(), Some("counts_units"), "{v:?}");
        assert!(matches!(
            on(&mut s, &hours, "count"),
            Verdict::Satisfied { .. }
        ));
        assert_eq!(held(&s, &hours, "counted"), Value::Int(0));
        // whole of the fraction refuses from a guard and from an effect,
        // never reading as unknown
        for xn in ["check_few", "spread"] {
            let v = on(&mut s, &hours, xn);
            assert!(out_of_range(&v), "{xn}: {v:?}");
        }
        // the side of an `or` that does not decide refuses nothing
        assert!(matches!(
            on(&mut s, &hours, "either_way"),
            Verdict::Satisfied { .. }
        ));
        // a whole past 64 bits, which arithmetic makes and no input holds,
        // refuses as an int past them does
        let vast = created(&line(&mut s, "10000000000000.00", false));
        let v = on(&mut s, &vast, "count_millions");
        assert!(out_of_range(&v), "{v:?}");
        assert!(matches!(
            on(&mut s, &three, "count_millions"),
            Verdict::Satisfied { .. }
        ));
        assert_eq!(held(&s, &three, "counted"), Value::Int(3_000_000));
    }

    /// A division by zero an effect reads through a derived attribute, or a
    /// cascade passes as an input, refuses the request as `value_in_range`,
    /// as one written in the effect does (ADR-0185); and one a presence test
    /// has read refuses nothing more (#97's specialist look).
    #[test]
    fn a_division_by_zero_refuses_through_a_derivation_and_a_cascade() {
        const RATIOS: &str = r#"
module: ratios
categories: [live, closed]
types:
  Piece:
    attributes:
      batch: { reference: Batch, opposite: pieces }
      n: { type: int, optional: true }
      opt: { type: int, optional: true }
      flag: { type: bool, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [batch], optional_inputs: [n, opt, flag], only_via: [Batch.place, Batch.spread, Batch.pass, Batch.repass, Batch.tested, Batch.answered, Batch.chosen] }
      stamp:
        kind: internal
        from: [OPEN]
        optional_inputs: [opt]
        effect: [ { assign: { location: opt, expr: inputs.opt } } ]
      finish: { kind: external, from: [OPEN], to: DONE }
  Batch:
    attributes:
      total: { type: int }
      per: { type: int }
      flag: { type: bool, optional: true }
      copied: { type: int, optional: true }
      pieces:
        reference: "Piece[]"
        aggregation: composite
        opposite: batch
        cascade:
          - { on: [close], transition: stamp, inputs: { opt: "total / per" }, limit: 10 }
          - { on: [shut], transition: stamp, inputs: { opt: "units" }, limit: 10 }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    derived_attributes:
      units: { expression: total / per }
    transitions:
      make: { kind: initial, to: OPEN, required_inputs: [total, per], effect: [ { assign: { location: copied, expr: "1" } } ] }
      spread:
        kind: internal
        from: [OPEN]
        effect: [ { foreach: { item: u, range: units, limit: 100, steps: [ { create: { type: Piece, transition: add, inputs: { batch: this, n: u } } } ] } } ]
      place: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this } } } ] }
      copy: { kind: internal, from: [OPEN], effect: [ { assign: { location: copied, expr: units } } ] }
      recopy: { kind: internal, from: [OPEN], effect: [ { assign: { location: copied, expr: "if units is null then units else 1" } } ] }
      pass: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this, opt: units } } } ] }
      repass: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this, opt: "if units is null then units else 1" } } } ] }
      tested: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this, flag: "units is not null or this.flag" } } } ] }
      answered: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this, flag: "(units > 0 or true) and this.flag" } } } ] }
      chosen: { kind: internal, from: [OPEN], effect: [ { create: { type: Piece, transition: add, inputs: { batch: this, flag: "if 1 in {units, 1} then this.flag else true" } } } ] }
      close: { kind: external, from: [OPEN], to: DONE }
      shut: { kind: external, from: [OPEN], to: DONE }
"#;
        let lib = Library::load(&[("ratios.yaml".into(), RATIOS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let out_of_range = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range");
        let batch = |s: &mut Store, per: i64| {
            created(&req(
                s,
                "make",
                OPERATOR,
                ("Batch", true),
                json!({"total": 6, "per": per}),
            ))
        };
        let held = |s: &Store, id: &str, m: &str| {
            s.snapshot().unwrap().whole(id).unwrap().unwrap().attr(m)
        };
        let piece = |s: &mut Store, b: &str| match req(s, "place", OPERATOR, (b, false), json!({}))
        {
            Verdict::Satisfied { created, .. } => created[0].clone(),
            other => panic!("place: {other:?}"),
        };
        let zero = batch(&mut s, 0);
        // through a derived attribute: a loop, a set, the value cached, and
        // an argument each refuse, and nothing is written
        for xn in ["spread", "copy", "recopy", "pass", "repass"] {
            let v = req(&mut s, xn, OPERATOR, (&zero, false), json!({}));
            assert!(out_of_range(&v), "{xn}: {v:?}");
        }
        assert_eq!(held(&s, &zero, "copied"), Value::Int(1), "kept");
        // the division a presence test read refuses nothing more: the flag
        // absent, the argument is not passed
        // a presence test, a decided `or` and a decided condition each
        for xn in ["tested", "answered", "chosen"] {
            let v = req(&mut s, xn, OPERATOR, (&zero, false), json!({}));
            let made = match &v {
                Verdict::Satisfied { created, .. } => created[0].clone(),
                other => panic!("{xn}: {other:?}"),
            };
            assert_eq!(held(&s, &made, "flag"), Value::Absent, "{xn}");
        }
        // a cascade's input, written or derived, refuses, nothing driven
        for xn in ["close", "shut"] {
            let b = batch(&mut s, 0);
            let p = piece(&mut s, &b);
            let v = req(&mut s, xn, OPERATOR, (&b, false), json!({}));
            assert!(out_of_range(&v), "{xn}: {v:?}");
            assert_eq!(held(&s, &p, "opt"), Value::Absent, "{xn}: nothing written");
        }
        // with a divisor, each step reads the quotient
        let three = batch(&mut s, 2);
        let v = req(&mut s, "spread", OPERATOR, (&three, false), json!({}));
        assert!(
            matches!(&v, Verdict::Satisfied { created, .. } if created.len() == 3),
            "{v:?}"
        );
        for (xn, copied) in [("copy", 3), ("recopy", 1)] {
            let v = req(&mut s, xn, OPERATOR, (&three, false), json!({}));
            assert!(matches!(v, Verdict::Satisfied { .. }), "{xn}: {v:?}");
            assert_eq!(held(&s, &three, "copied"), Value::Int(copied), "{xn}");
        }
        for (xn, opt) in [("pass", 3), ("repass", 1)] {
            let made = match req(&mut s, xn, OPERATOR, (&three, false), json!({})) {
                Verdict::Satisfied { created, .. } => created[0].clone(),
                other => panic!("{xn}: {other:?}"),
            };
            assert_eq!(held(&s, &made, "opt"), Value::Int(opt), "{xn}");
        }
        for xn in ["close", "shut"] {
            let b = batch(&mut s, 2);
            let p = piece(&mut s, &b);
            let v = req(&mut s, xn, OPERATOR, (&b, false), json!({}));
            assert!(matches!(v, Verdict::Satisfied { .. }), "{xn}: {v:?}");
            assert_eq!(held(&s, &p, "opt"), Value::Int(3), "{xn}");
        }
    }

    /// A database of its own on the server `base` names, dropped with this,
    /// for a test of an erasure's vacuum: the snapshots that hold it and the
    /// files it clears are the whole database's, so in the database every
    /// test shares, another test's open transaction keeps it due past the
    /// test's wait.
    struct OwnDatabase {
        admin: crate::db::Connection,
        name: String,
        config: String,
    }

    impl OwnDatabase {
        fn new(base: &str, tag: &str) -> OwnDatabase {
            let admin = crate::db::Connection::postgres(base).unwrap();
            let name = format!("objectflow_{tag}_{}", std::process::id());
            admin
                .execute_batch(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                .unwrap();
            admin
                .execute_batch(&format!(
                    "CREATE DATABASE {name} TEMPLATE template0 ENCODING 'UTF8' LOCALE_PROVIDER libc LC_COLLATE 'C' LC_CTYPE 'C'"
                ))
                .unwrap();
            let config = format!("{base} dbname={name}");
            OwnDatabase {
                admin,
                name,
                config,
            }
        }
    }

    impl Drop for OwnDatabase {
        fn drop(&mut self) {
            let _ = self.admin.execute_batch(&format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            ));
        }
    }

    /// An invariant failing on a part the request creates names its remedy as
    /// one on the requested object does (D547): `delegable` where the
    /// creation writes the actor to a value the invariant reads, since another
    /// actor taking it can pass (ADR-0173).
    #[test]
    fn an_invariant_on_a_created_part_names_a_remedy() {
        const ASKS: &str = r#"
module: asks
categories: [live, closed]
types:
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
  Ask:
    attributes:
      by: { type: string, optional: true }
    states: { OPEN: { category: live } }
    transitions:
      raise: { kind: initial, to: OPEN, effect: [ { assign: { location: by, expr: actor.id } } ] }
      approve: { kind: internal, from: [OPEN], effect: [ { create: { type: Nod, transition: give, inputs: { ask: this, who: actor.id } } } ] }
  Nod:
    attributes:
      ask: { reference: Ask }
      who: { type: string }
    states: { GIVEN: { category: live } }
    invariants:
      not_own: { expression: who != ask.by }
    transitions:
      give: { kind: initial, to: GIVEN, required_inputs: [ask, who], only_via: [Ask.approve] }
"#;
        let lib = Library::load(&[("asks.yaml".into(), ASKS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        );
        let ask = created(&req(&mut s, "raise", "ana", ("Ask", true), json!({})));
        match req(&mut s, "approve", "ana", (&ask, false), json!({})) {
            Verdict::InvariantViolated { failures, remedy } => {
                assert_eq!(remedy, Some(Remedy::Delegable));
                assert_eq!(failures[0].invariant, "not_own");
                assert_eq!(failures[0].remedy, Some(Remedy::Delegable));
            }
            other => panic!("{other:?}"),
        }
    }

    /// A part's `taken_by` its whole's cascade breaks names `delegable`, as a
    /// call's does, since another kind of actor taking the whole can pass
    /// (the audit's write path A-04).
    #[test]
    fn a_taken_by_a_cascade_breaks_names_delegable() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
types:
  Bot:
    attributes:
      key: { type: identity, actor_kind: agent, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      register: { kind: initial, to: ACTIVE, required_inputs: [key] }
  Order:
    attributes:
      lines:
        reference: "Line[]"
        aggregation: composite
        opposite: order
        cascade:
          - { on: [close_all], transition: close, limit: 200 }
    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }
    transitions:
      open: { kind: initial, to: OPEN }
      close_all: { kind: external, from: [OPEN], to: DONE }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
    states: { OPEN: { category: live }, SHUT: { category: closed, final: true } }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [order] }
      close: { kind: external, from: [OPEN], to: SHUT, taken_by: [human] }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(
            &mut s,
            "register",
            OPERATOR,
            ("Bot", true),
            json!({"key": "bot"}),
        ));
        let order = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": order}),
        ));
        match req(&mut s, "close_all", "bot", (&order, false), json!({})) {
            Verdict::InvariantViolated { failures, remedy } => {
                assert_eq!(failures[0].invariant, "close_taken_by");
                assert_eq!(failures[0].remedy, Some(Remedy::Delegable));
                assert_eq!(remedy, Some(Remedy::Delegable));
            }
            other => panic!("{other:?}"),
        }
    }

    /// An effect records an observation of another object by its kind's
    /// `record`, as a caller does (issue #84, ADR-0270): the mover's `move`
    /// records the thing's custody in its own request, dated as it is
    /// recorded, and the thing's collection is stamped with the recording's
    /// own event, the move's next.
    #[test]
    fn an_effect_records_an_observation() {
        const MOVES: &str = r#"
module: moves
categories: [live, closed]
types:
  Thing:
    observations:
      custody:
        kind: Custody
        attributes:
          to_whom: { type: string }
    states: { ON: { category: live } }
    transitions:
      add: { kind: initial, to: ON }
  Mover:
    attributes:
      thing: { reference: Thing }
    states: { ON: { category: live } }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [thing] }
      move:
        kind: internal
        from: ON
        inputs:
          to_whom: { type: string }
        effect:
          - create: { type: Custody, transition: record, inputs: { subject: thing, to_whom: inputs.to_whom } }
"#;
        let lib = Library::load(&[("moves.yaml".into(), MOVES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let thing = created(&req(&mut s, "add", OPERATOR, ("Thing", true), json!({})));
        let mover = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Mover", true),
            json!({"thing": thing}),
        ));
        created(&req(
            &mut s,
            "move",
            OPERATOR,
            (&mover, false),
            json!({"to_whom": "Ana"}),
        ));
        let moved = s
            .history(&mover)
            .unwrap()
            .into_iter()
            .find(|e| e.transition == "move")
            .unwrap();
        let w = s.snapshot().unwrap();
        let custody: Vec<String> = w
            .of_type("Custody")
            .unwrap()
            .iter()
            .map(|c| c.id.clone())
            .collect();
        assert_eq!(custody.len(), 1, "{custody:?}");
        let c = w.whole(&custody[0]).unwrap().unwrap();
        assert_eq!(c.attr("to_whom"), Value::Text("Ana".into()));
        assert_eq!(c.attr("subject"), Value::Object(thing.clone()));
        assert!(
            matches!(c.attr("occurred_at"), Value::Timestamp(_)),
            "{c:?}"
        );
        assert!(
            matches!(c.attr("recorded_at"), Value::Timestamp(_)),
            "{c:?}"
        );
        let recorded = s
            .history(&custody[0])
            .unwrap()
            .into_iter()
            .find(|e| e.transition == "record")
            .unwrap();
        assert_eq!(recorded.position, moved.position + 1);
        let subject = w.whole(&thing).unwrap().unwrap();
        assert_eq!(
            w.parts(subject).unwrap().writes.get("custody"),
            Some(&recorded.position),
            "the custody collection stamped with the recording's position"
        );
    }

    /// A derived set the record need not be given is the empty set when a
    /// request leaves it out, and the request's when given; and a create of
    /// a transition that derives the record's inputs takes them too (issue
    /// #90, ADR-0275): the mover's `move` records the thing's custody with
    /// no tags, then with one, and its `make` makes a thing whose arrival
    /// records it, the receiver the make's own input, refused left out.
    #[test]
    fn a_derived_set_left_out_is_empty_and_a_derivation_carries_through() {
        const MOVES: &str = r#"
module: moves
categories: [live, closed]
types:
  Thing:
    attributes:
      label: { type: string, optional: true }
    observations:
      custody:
        kind: Custody
        attributes:
          to_whom: { type: string }
          tags: { type: "string[]", optional: true }
    states: { ON: { category: live } }
    transitions:
      add: { kind: initial, to: ON }
      arrive:
        kind: initial
        to: ON
        required_inputs: [label]
        effect:
          - create: { type: Custody, transition: record, inputs: { subject: this }, rest: inputs }
  Mover:
    attributes:
      thing: { reference: Thing }
    states: { ON: { category: live } }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [thing] }
      move:
        kind: internal
        from: ON
        effect:
          - create: { type: Custody, transition: record, inputs: { subject: thing }, rest: inputs }
      make:
        kind: internal
        from: ON
        effect:
          - create: { type: Thing, transition: arrive, rest: inputs }
"#;
        let lib = Library::load(&[("moves.yaml".into(), MOVES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let thing = created(&req(&mut s, "add", OPERATOR, ("Thing", true), json!({})));
        let mover = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Mover", true),
            json!({"thing": thing}),
        ));
        let tags = |s: &mut Store, mover: &str, inputs: Json| -> Value {
            created(&req(s, "move", OPERATOR, (mover, false), inputs));
            let w = s.snapshot().unwrap();
            let custody = w.of_type("Custody").unwrap();
            let last = custody.iter().max_by_key(|c| c.id.clone()).unwrap();
            w.whole(&last.id).unwrap().unwrap().attr("tags")
        };
        assert_eq!(
            tags(&mut s, &mover, json!({"to_whom": "Ana"})),
            Value::Set(Vec::new())
        );
        assert_eq!(
            tags(
                &mut s,
                &mover,
                json!({"to_whom": "Bo", "tags": ["fragile"]})
            ),
            Value::Set(vec![Value::Text("fragile".into())])
        );
        match req(
            &mut s,
            "make",
            OPERATOR,
            (&mover, false),
            json!({"label": "Box"}),
        ) {
            Verdict::InvalidInput {
                inputs, reasons, ..
            } => {
                assert_eq!(inputs, ["to_whom"]);
                assert_eq!(reasons, [InputReason::Missing]);
            }
            other => panic!("{other:?}"),
        }
        req(
            &mut s,
            "make",
            OPERATOR,
            (&mover, false),
            json!({"label": "Box", "to_whom": "Cy"}),
        );
        let w = s.snapshot().unwrap();
        let made: Vec<_> = w
            .of_type("Custody")
            .unwrap()
            .iter()
            .map(|c| w.whole(&c.id).unwrap().unwrap())
            .filter(|c| c.attr("to_whom") == Value::Text("Cy".into()))
            .collect();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].attr("tags"), Value::Set(Vec::new()));
        assert_ne!(made[0].attr("subject"), Value::Object(thing.clone()));
    }

    /// A member named like a kind of actor hides no kind from the invariant
    /// `taken_by` generates, which writes each kind qualified (issue #85,
    /// ADR-0269): beside a reference named `service`, a service's closing
    /// applies, which the member hid, a person's too, and an agent's is
    /// refused.
    #[test]
    fn a_member_named_like_a_kind_hides_none_from_taken_by() {
        const LINES: &str = r#"
module: lines
categories: [live, closed]
types:
  Bot:
    attributes:
      key: { type: identity, actor_kind: agent, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      register: { kind: initial, to: ACTIVE, required_inputs: [key] }
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [login] }
  Feed:
    attributes:
      name: { type: identity, actor_kind: service, unique: true }
    states: { ACTIVE: { category: live } }
    transitions:
      connect: { kind: initial, to: ACTIVE, required_inputs: [name] }
  Job:
    states: { OPEN: { category: live } }
    transitions:
      open: { kind: initial, to: OPEN }
  Line:
    taken_by: [human, service]
    attributes:
      service: { reference: Job }
    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [service] }
      close: { kind: external, from: [OPEN], to: DONE }
"#;
        let lib = Library::load(&[("lines.yaml".into(), LINES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(
            &mut s,
            "register",
            OPERATOR,
            ("Bot", true),
            json!({"key": "bot"}),
        ));
        created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "connect",
            OPERATOR,
            ("Feed", true),
            json!({"name": "feed"}),
        ));
        let job = created(&req(&mut s, "open", OPERATOR, ("Job", true), json!({})));
        let mut line = || {
            created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("Line", true),
                json!({"service": job}),
            ))
        };
        let (first, second) = (line(), line());
        match req(&mut s, "close", "bot", (&first, false), json!({})) {
            Verdict::InvariantViolated { failures, .. } => {
                assert_eq!(failures[0].invariant, "close_taken_by");
            }
            other => panic!("{other:?}"),
        }
        created(&req(&mut s, "close", "feed", (&first, false), json!({})));
        created(&req(&mut s, "close", "ana", (&second, false), json!({})));
    }

    /// The optimistic check of ADR-0023 (`DESIGN.md` §6 step 3): a request
    /// naming the version of its object its caller read is refused as
    /// `stale` where the object has moved, after its transition is found and
    /// before it is found not requestable or unavailable, in each kind of
    /// request; and a refusal is a row of the attempt log.
    #[test]
    fn a_request_naming_a_moved_version_is_stale() {
        let text = JOBS.replace(
            "      finish: { kind: external, from: [WORKING], to: DONE }",
            "      finish: { kind: external, from: [WORKING], to: DONE, proposable: true }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ask = |s: &mut Store, xn: &str, object: &str, version: Option<i64>, propose: bool| {
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(object.to_string()),
                type_: None,
                inputs: if xn == "estimate" {
                    [("hours".to_string(), json!(3))].into()
                } else {
                    BTreeMap::new()
                },
                occurred_at: None,
                propose,
                expires_at: None,
                expected_version: version,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        // a creation names no object, and so no version to find moved
        let creation = Request {
            transition: "open".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Job".into()),
            inputs: [("title".to_string(), json!("Fix"))].into(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: Some(7),
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let job = created(&request(&mut s, &creation).unwrap().unwrap());
        // the version read applies, and moves the object on
        let Verdict::Satisfied { version, .. } = ask(&mut s, "estimate", &job, Some(1), false)
        else {
            panic!("the version read applies")
        };
        assert_eq!(version, 2);
        let moved = Verdict::Stale {
            expected: 1,
            actual: 2,
        };
        assert_eq!(ask(&mut s, "estimate", &job, Some(1), false), moved);
        // after an unknown transition, and before not requestable and
        // unavailable
        assert_eq!(
            ask(&mut s, "nonesuch", &job, Some(1), false),
            Verdict::UnknownTransition {
                transition: "nonesuch".into()
            }
        );
        assert_eq!(ask(&mut s, "archive", &job, Some(1), false), moved);
        assert_eq!(ask(&mut s, "finish", &job, Some(1), false), moved);
        // a proposal filed against a moved version, and a decision on a
        // proposal its caller read before it moved
        assert_eq!(ask(&mut s, "finish", &job, Some(1), true), moved);
        let p = created(&ask(&mut s, "finish", &job, Some(2), true));
        assert_eq!(
            ask(&mut s, "reject", &p, Some(0), false),
            Verdict::Stale {
                expected: 0,
                actual: 1
            }
        );
        assert_eq!(
            ask(&mut s, "invalidate", &p, Some(0), false),
            Verdict::Stale {
                expected: 0,
                actual: 1
            }
        );
        // and a change to the declaration, its transitions and a publish's
        let draft = Request {
            transition: "draft".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some(crate::model::DECLARATION_CHANGE.into()),
            inputs: [
                ("source".to_string(), json!({ "jobs": JOBS })),
                ("source_ref".to_string(), json!("git:jobs@2")),
            ]
            .into(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let change = created(&request(&mut s, &draft).unwrap().unwrap());
        let read_before = Verdict::Stale {
            expected: 0,
            actual: 1,
        };
        assert_eq!(
            ask(&mut s, "withdraw", &change, Some(0), false),
            read_before
        );
        assert_eq!(
            ask(&mut s, "supersede", &change, Some(0), false),
            read_before
        );
        // each refusal is a row of the attempt log, its remedy re-reading
        let w = s.snapshot().unwrap();
        let stale: Vec<_> = w
            .attempts()
            .unwrap()
            .iter()
            .filter(|a| a.verdict == "stale")
            .map(|a| (a.clause.clone(), a.remedy.clone()))
            .collect();
        assert_eq!(stale.len(), 8);
        assert!(
            stale
                .iter()
                .all(|(c, r)| c.is_none() && r == "self_serviceable")
        );
    }

    /// A refused call's attempt row is a row of the transition requested,
    /// carrying the call's own clause, unqualified, so a call's
    /// `occurred_within` and the request's own count together
    /// (`declaration-syntax.md` §6.9, `metric-scenarios.md` §12).
    #[test]
    fn a_refused_call_is_a_row_of_the_request_with_the_call_s_clause() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
types:
  Line:
    attributes:
      qty: { type: int }
    states:
      OPEN: { category: live }
      PACKED: { category: closed, final: true }
    conditions:
      small: { expression: qty < 10, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [qty] }
      pack: { kind: external, from: [OPEN], to: PACKED, guards: { small: deny } }
  Order:
    attributes:
      line: { reference: Line }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [line] }
      ship: { kind: external, from: [OPEN], to: DONE, effect: [ { call: { target: line, transition: pack } } ] }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let line = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"qty": 20}),
        ));
        let order = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"line": line}),
        ));
        let v = req(&mut s, "ship", OPERATOR, (&order, false), json!({}));
        let Verdict::CallRefused { clause, .. } = &v else {
            panic!("{v:?}")
        };
        // the verdict names the call's clause qualified, as an expectation does
        assert_eq!(clause.as_deref(), Some("Line.small"));
        // a call that applies records its caller's event as its cause
        let fine = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"qty": 3}),
        ));
        let shipped = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"line": fine}),
        ));
        let Verdict::Satisfied { events, .. } =
            req(&mut s, "ship", OPERATOR, (&shipped, false), json!({}))
        else {
            panic!("a small line ships")
        };
        let evs: Vec<_> = s.events(&events).unwrap().into_iter().flatten().collect();
        assert_eq!(
            evs.iter()
                .map(|e| (e.transition.as_str(), e.cause))
                .collect::<Vec<_>>(),
            [("ship", None), ("pack", Some(evs[0].position))]
        );
        let w = s.snapshot().unwrap();
        let a = w.attempts().unwrap().last().unwrap();
        assert_eq!(
            (
                a.type_.as_deref(),
                a.transition.as_deref(),
                a.verdict.as_str(),
                a.clause.as_deref(),
                a.remedy.as_str()
            ),
            (
                Some("Order"),
                Some("ship"),
                "call_refused",
                Some("small"),
                "self_serviceable"
            )
        );
        // the row names the call's target and the verdict it received
        // (ADR-0159)
        assert_eq!(a.call, json!({ "object": line, "verdict": "unsatisfied" }));
    }

    /// A request's principal (`DESIGN.md` §5.8, §6 step 1): resolved as
    /// the actor is, refused as `actor_known` where it names no actor,
    /// recorded on the event and the attempt row, and readable in an outcome
    /// as `actor.principal`, which no rule reads, its write skipped where the
    /// request names none.
    #[test]
    fn a_principal_is_resolved_recorded_and_written_by_an_outcome() {
        let text = JOBS
            .replace(
                "      note: { type: string, optional: true }",
                "      note: { type: string, optional: true }\n      for_whom: { type: string, optional: true }",
            )
            .replace(
                "      finish: { kind: external, from: [WORKING], to: DONE }",
                "      finish: { kind: external, from: [WORKING], to: DONE }\n      \
                 sign: { kind: internal, from: any, effect: [ { assign: { location: for_whom, expr: actor.principal } } ] }",
            );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let sign = |s: &mut Store, principal: Option<&str>| {
            let r = Request {
                transition: "sign".into(),
                actor: OPERATOR.into(),
                object_id: Some(job.clone()),
                type_: None,
                inputs: BTreeMap::new(),
                occurred_at: None,
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: principal.map(str::to_string),
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        // named by its object's id or by the identity it holds, recorded by
        // the identity, and written by the outcome
        for named in [ana.as_str(), "ana"] {
            created(&sign(&mut s, Some(named)));
            let w = s.snapshot().unwrap();
            assert_eq!(
                w.whole(&job).unwrap().unwrap().attr("for_whom"),
                Value::Text("ana".into())
            );
            let last = s.history(&job).unwrap().last().cloned().unwrap();
            assert_eq!(last.principal.as_deref(), Some("ana"));
        }
        // none named, an outcome's write of `actor.principal` is skipped, as
        // an unsupplied input's is, the value before it kept (D687)
        created(&sign(&mut s, None));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&job).unwrap().unwrap().attr("for_whom"),
            Value::Text("ana".into())
        );
        drop(w);
        // and none recorded
        created(&req(
            &mut s,
            "estimate",
            OPERATOR,
            (&job, false),
            json!({"hours": 2}),
        ));
        assert_eq!(s.history(&job).unwrap().last().unwrap().principal, None);
        // a principal the store holds no actor for is refused as actor_known,
        // its attempt row keeping it as named
        assert_eq!(
            sign(&mut s, Some("nobody")),
            Verdict::Unsatisfied {
                clause: "actor_known".into(),
                remedy: Some(Remedy::Dependent),
            }
        );
        let w = s.snapshot().unwrap();
        let a = w.attempts().unwrap().last().unwrap();
        assert_eq!(
            (
                a.clause.as_deref(),
                a.actor_kind.as_str(),
                a.principal.as_deref()
            ),
            (Some("actor_known"), "human", Some("nobody"))
        );
    }

    /// `check` (`DESIGN.md` §10, ADR-0054): the verdict a request would
    /// receive, its effects and calls simulated, written nowhere, not even
    /// the numbers it drew, and asking no evaluator, naming each guard that
    /// would have.
    #[test]
    fn a_check_simulates_writes_nothing_and_names_what_it_did_not_ask() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
evaluators:
  vault:
    functions:
      cleared: { arguments: { n: { type: int } } }
types:
  Line:
    attributes:
      qty: { type: int }
    states:
      OPEN: { category: live }
      PACKED: { category: closed, final: true }
    conditions:
      small: { expression: qty < 10, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [qty] }
      pack: { kind: external, from: [OPEN], to: PACKED, guards: { small: deny } }
  Order:
    attributes:
      line: { reference: Line }
      n: { type: int }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      cleared: { expression: vault.cleared(n), remedy: dependent }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [line, n] }
      ship: { kind: external, from: [OPEN], to: DONE, guards: { cleared: deny }, effect: [ { call: { target: line, transition: pack } } ] }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        // the evaluator would refuse, if it were asked
        s.answers
            .insert("vault.cleared".into(), "unsatisfied".into());
        let big = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"qty": 20}),
        ));
        let small = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"qty": 3}),
        ));
        let order = |s: &mut Store, line: &str| {
            created(&req(
                s,
                "open",
                OPERATOR,
                ("Order", true),
                json!({"line": line, "n": 1}),
            ))
        };
        let refused = order(&mut s, &big);
        let fine = order(&mut s, &small);
        let ship = |object: &str| Request {
            transition: "ship".into(),
            actor: OPERATOR.into(),
            object_id: Some(object.to_string()),
            type_: None,
            inputs: BTreeMap::new(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let before = |s: &Store| {
            let w = s.snapshot().unwrap();
            (
                w.log().unwrap().count(),
                w.attempts().unwrap().len(),
                w.whole(&fine).unwrap().unwrap().version,
            )
        };
        let was = before(&s);
        // the call its effect makes is refused, and the evaluator guard is
        // named, not asked
        let c = check(&mut s, &ship(&refused)).unwrap().unwrap();
        assert!(
            matches!(&c.verdict, Verdict::CallRefused { clause, .. } if clause.as_deref() == Some("Line.small")),
            "{c:?}"
        );
        assert_eq!(c.unevaluated, ["cleared"]);
        // one that would apply, its verdict as the request's would be
        let c = check(&mut s, &ship(&fine)).unwrap().unwrap();
        assert!(matches!(c.verdict, Verdict::Satisfied { .. }), "{c:?}");
        assert_eq!(c.unevaluated, ["cleared"]);
        // nothing written: no event, no attempt row, no version moved
        assert_eq!(before(&s), was);
        // the request itself asks the evaluator, which refuses
        assert_eq!(
            request(&mut s, &ship(&fine)).unwrap().unwrap(),
            Verdict::Unsatisfied {
                clause: "cleared".into(),
                remedy: Some(Remedy::Dependent)
            }
        );
        // a creation is checked given its type, and the id it would draw is
        // drawn again by the creation itself
        let add = Request {
            transition: "add".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Line".into()),
            inputs: [("qty".to_string(), json!(4))].into(),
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
            object_id: would, ..
        } = check(&mut s, &add).unwrap().unwrap().verdict
        else {
            panic!("a creation is checked")
        };
        assert_eq!(created(&request(&mut s, &add).unwrap().unwrap()), would);
    }

    #[test]
    fn the_order_of_refusals_is_designs() {
        let mut s = store();
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let job = created(&req(
            &mut s,
            "open",
            "ana",
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        // `DESIGN.md` §6 step 1: an actor the store does not hold
        assert_eq!(
            req(&mut s, "start", "nobody", (&job, false), json!({})),
            Verdict::Unsatisfied {
                clause: "actor_known".into(),
                remedy: Some(Remedy::Dependent)
            }
        );
        // `DESIGN.md` §6 step 3: an object, a transition
        assert_eq!(
            req(&mut s, "start", OPERATOR, ("job-99", false), json!({})),
            Verdict::NotFound
        );
        assert!(matches!(
            req(&mut s, "fly", OPERATOR, (&job, false), json!({})),
            Verdict::UnknownTransition { .. }
        ));
        assert!(matches!(
            req(&mut s, "open", OPERATOR, (&job, false), json!({})),
            Verdict::UnknownTransition { .. }
        ));
        // `DESIGN.md` §6 step 4: only via others; a state it is not taken from
        assert_eq!(
            req(&mut s, "archive", OPERATOR, (&job, false), json!({})),
            Verdict::NotRequestable {
                parents: vec!["finish".into()]
            }
        );
        assert_eq!(
            req(&mut s, "finish", OPERATOR, (&job, false), json!({})),
            Verdict::Unavailable {
                state: "OPEN".into()
            }
        );
        // `DESIGN.md` §6 step 4: inputs: a name it does not take, a value not
        // of its type, an object of another type, a required input left out
        assert_eq!(
            req(
                &mut s,
                "start",
                OPERATOR,
                (&job, false),
                json!({"colour": "red"})
            ),
            Verdict::invalid_input([("colour".to_string(), InputReason::UnknownInput)])
        );
        assert_eq!(
            req(
                &mut s,
                "estimate",
                OPERATOR,
                (&job, false),
                json!({"hours": "many"})
            ),
            Verdict::invalid_input([("hours".to_string(), InputReason::Malformed)])
        );
        assert_eq!(
            req(
                &mut s,
                "start",
                OPERATOR,
                (&job, false),
                json!({"engineer": &job})
            ),
            Verdict::invalid_input([("engineer".to_string(), InputReason::NoSuchObject)])
        );
        assert_eq!(
            req(&mut s, "open", OPERATOR, ("Job", true), json!({})),
            Verdict::invalid_input([("title".to_string(), InputReason::Missing)])
        );
        // a required input of an optional attribute, left out, is the
        // generated guard's (flow-format.md §4.8)
        assert_eq!(
            req(&mut s, "estimate", OPERATOR, (&job, false), json!({})),
            Verdict::Unsatisfied {
                clause: "hours_provided".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
        // `DESIGN.md` §6 step 4: a guard that denies, with its declared remedy
        assert_eq!(
            req(
                &mut s,
                "estimate",
                OPERATOR,
                (&job, false),
                json!({"hours": 12})
            ),
            Verdict::Unsatisfied {
                clause: "small".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
        // `DESIGN.md` §6 step 7: an invariant, the remedy self-serviceable
        // since the input writes what it reads
        match req(
            &mut s,
            "estimate",
            OPERATOR,
            (&job, false),
            json!({"hours": -1}),
        ) {
            Verdict::InvariantViolated { failures, remedy } => {
                assert_eq!(failures[0].invariant, "bounded");
                assert_eq!(failures[0].type_, "Job");
                assert_eq!(remedy, Some(Remedy::SelfServiceable));
            }
            other => panic!("{other:?}"),
        }
        // a state's required attribute, left out
        match req(&mut s, "start", OPERATOR, (&job, false), json!({})) {
            Verdict::InvariantViolated { failures, .. } => {
                assert_eq!(failures[0].invariant, "working_invariant")
            }
            other => panic!("{other:?}"),
        }
        // and the request that applies: a warning told, the state and the
        // input written, one event
        match req(
            &mut s,
            "start",
            "ana",
            (&job, false),
            json!({"engineer": &ana}),
        ) {
            Verdict::Satisfied {
                object_id,
                version,
                events,
                created,
                flags,
                replayed,
            } => {
                assert!(!replayed);
                // a transition of an existing object creates nothing
                assert_eq!(created, Vec::<String>::new());
                assert_eq!(object_id, job);
                assert_eq!(version, 2);
                assert_eq!(events.len(), 1);
                assert_eq!(
                    flags,
                    vec![Flag {
                        clause: "prioritised".into(),
                        remedy: Some(Remedy::SelfServiceable),
                        // `is not null` is false of an absent value, never
                        // unknown (§8.2)
                        unknown: false,
                        objects: Vec::new(),
                    }]
                );
            }
            other => panic!("{other:?}"),
        }
        let world = s.snapshot().unwrap();
        let j = world.whole(&job).unwrap().unwrap();
        assert_eq!(j.state, "WORKING");
        assert_eq!(j.attr("engineer"), Value::Object(ana.clone()));
        let h = s.history(&job).unwrap();
        assert_eq!(
            h.iter().map(|e| e.transition.as_str()).collect::<Vec<_>>(),
            ["open", "start"]
        );
        assert_eq!(h[1].from_state.as_deref(), Some("OPEN"));
        assert_eq!(h[1].actor_id, "ana");
    }

    #[test]
    fn a_refused_request_writes_nothing_and_allocates_nothing() {
        let mut s = store();
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let before = s.snapshot().unwrap().in_order().unwrap().len();
        assert!(matches!(
            req(
                &mut s,
                "add",
                OPERATOR,
                ("User", true),
                json!({"login": "ana"})
            ),
            Verdict::InvariantViolated { .. }
        ));
        assert_eq!(s.snapshot().unwrap().in_order().unwrap().len(), before);
        let next = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ben"}),
        ));
        assert_eq!(next, "user-2");
    }

    /// An order placed with its lines, each entry the rest of a line's
    /// inputs (issue #102, ADR-0290).
    const PLACING: &str = r#"
module: placing
categories: [live, closed]
types:
  Product:
    attributes:
      code: { type: string }
    states:
      LISTED: { category: live }
      RETIRED: { category: closed, final: true }
    transitions:
      list: { kind: initial, to: LISTED, required_inputs: [code] }
      retire: { kind: external, from: [LISTED], to: RETIRED }
  Order:
    attributes:
      title: { type: string }
      rep: { reference: Product, optional: true }
    states:
      PLACED: { category: live }
    transitions:
      place:
        kind: initial
        to: PLACED
        required_inputs: [title]
        optional_inputs: [rep]
        proposable: true
        effect:
          - create: { type: Line, transition: add, inputs: { order: this }, each: lines, limit: 3 }
      note:
        kind: external
        from: [PLACED]
        to: PLACED
        proposable: true
        inputs:
          memo: { type: string }
          rank: { type: int }
  Line:
    attributes:
      order: { reference: Order }
      product: { reference: Product }
      qty: { type: int }
      gift: { type: string, optional: true }
    conditions:
      product_listed: { expression: product.state == Product.LISTED, remedy: self_serviceable }
    states:
      OPEN: { category: live }
    transitions:
      add:
        kind: initial
        to: OPEN
        required_inputs: [order, product, qty]
        optional_inputs: [gift]
        guards: { product_listed: deny }
"#;

    fn placing() -> (Store, String, String) {
        let lib = Library::load(&[("placing.yaml".into(), PLACING.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let listed = created(&req(
            &mut s,
            "list",
            OPERATOR,
            ("Product", true),
            json!({"code": "A"}),
        ));
        let retired = created(&req(
            &mut s,
            "list",
            OPERATOR,
            ("Product", true),
            json!({"code": "B"}),
        ));
        req(&mut s, "retire", OPERATOR, (&retired, false), json!({}));
        (s, listed, retired)
    }

    /// A filed proposal is refused in the order an executed request is
    /// (`DESIGN.md` §6): an input not of its type first, every other input
    /// at fault named with it when filed; then a list past its limit
    /// (ADR-0290 decision 4); then a reference naming nothing or an input
    /// left out. So a list past its limit with a required input left out, or
    /// a reference naming nothing, is `over_limit`, executed or filed; and a
    /// proposal of a transition taking no list names a type fault and an
    /// input left out together.
    #[test]
    fn a_proposal_is_refused_in_the_order_a_request_is() {
        let (mut s, listed, _) = placing();
        let line = json!({"product": listed, "qty": 1});
        let four = json!([line, line, line, line]);
        let filed = |inputs: Json| Request {
            propose: true,
            ..asked("place", ("Order", true), inputs)
        };
        let over = Verdict::OverLimit {
            loop_: "each lines".into(),
            bound: 3,
        };
        // a list past its limit and the title left out, or a reference
        // naming nothing: over_limit, both ways
        for both in [
            json!({"lines": four}),
            json!({"title": "T", "rep": "nothing", "lines": four}),
        ] {
            let executed = asked("place", ("Order", true), both.clone());
            assert_eq!(request(&mut s, &executed).unwrap().unwrap(), over, "{both}");
            assert_eq!(
                request(&mut s, &filed(both.clone())).unwrap().unwrap(),
                over,
                "{both}"
            );
        }
        // a list past its limit and the title of the wrong type: the type
        // first, both ways
        let typed = json!({"title": 5, "lines": four});
        for r in [asked("place", ("Order", true), typed.clone()), filed(typed)] {
            match request(&mut s, &r).unwrap().unwrap() {
                Verdict::InvalidInput { inputs, .. } => assert_eq!(inputs, vec!["title"]),
                v => panic!("{v:?}"),
            }
        }
        // the title left out and a reference naming nothing, a list within
        // its limit: both named, filed
        let late = filed(json!({"rep": "nothing", "lines": [line]}));
        match request(&mut s, &late).unwrap().unwrap() {
            Verdict::InvalidInput {
                inputs, reasons, ..
            } => {
                assert_eq!(inputs, vec!["rep", "title"]);
                assert_eq!(
                    reasons,
                    vec![InputReason::NoSuchObject, InputReason::Missing]
                );
            }
            v => panic!("{v:?}"),
        }
        // a transition taking no list: a type fault and an input left out,
        // named together
        let order = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"title": "First"}),
        ));
        let r = Request {
            propose: true,
            ..asked("note", (&order, false), json!({"rank": "high"}))
        };
        match request(&mut s, &r).unwrap().unwrap() {
            Verdict::InvalidInput {
                inputs,
                reasons,
                entries,
            } => {
                assert_eq!(inputs, vec!["rank", "memo"]);
                assert_eq!(reasons, vec![InputReason::Malformed, InputReason::Missing]);
                assert!(entries.is_empty());
            }
            v => panic!("{v:?}"),
        }
        // and nothing filed by any of them
        let world = s.snapshot().unwrap();
        let pending = world.of_type(PROPOSAL).unwrap();
        assert!(pending.is_empty(), "{pending:?}");
    }

    /// Each entry makes one object, in the order given, a repeated entry its
    /// own, by the step's target with the step's inputs and the entry's; the
    /// act's event records the list as given, and each object's its entry,
    /// counted from 0; a list left out, or null, is the empty list, which
    /// makes nothing (ADR-0290 decisions 1 to 5).
    #[test]
    fn each_entry_creates_one_object_in_the_order_given() {
        let (mut s, a, _) = placing();
        let lines = json!([
            {"product": a, "qty": 2, "gift": "wrapped"},
            {"product": a, "qty": 2, "gift": "wrapped"},
            {"product": a, "qty": 7},
        ]);
        let v = req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"title": "First", "lines": lines}),
        );
        let Verdict::Satisfied {
            object_id: order,
            created,
            ..
        } = v
        else {
            panic!("{v:?}")
        };
        assert_eq!(created.len(), 4, "{created:?}");
        assert_eq!(created[0], order);
        let w = s.snapshot().unwrap();
        for (n, id) in created[1..].iter().enumerate() {
            let l = w.whole(id).unwrap().unwrap();
            assert_eq!(l.type_, "Line");
            assert_eq!(l.attr("order"), Value::Object(order.clone()));
            assert_eq!(l.attr("product"), Value::Object(a.clone()));
            assert_eq!(l.attr("qty"), Value::Int(if n == 2 { 7 } else { 2 }));
            assert_eq!(
                l.attr("gift"),
                if n == 2 {
                    Value::Absent
                } else {
                    Value::Text("wrapped".into())
                }
            );
            let made = s.history(id).unwrap();
            assert_eq!(made[0].payload["entry"], json!(n), "{made:?}");
            assert_eq!(made[0].payload["inputs"]["order"], json!(order));
        }
        let placed = s.history(&order).unwrap();
        assert_eq!(placed[0].payload["inputs"]["lines"], lines);
        assert!(placed[0].payload.get("entry").is_none());
        // left out, and null: the empty list, recorded so, nothing made
        for given in [
            json!({"title": "Bare"}),
            json!({"title": "Null", "lines": null}),
        ] {
            let Verdict::Satisfied {
                object_id, created, ..
            } = req(&mut s, "place", OPERATOR, ("Order", true), given.clone())
            else {
                panic!("{given}")
            };
            assert_eq!(created, std::slice::from_ref(&object_id), "{given}");
            assert_eq!(
                s.history(&object_id).unwrap()[0].payload["inputs"]["lines"],
                json!([])
            );
        }
    }

    /// A request refused leaves the store as it was, every row and counter,
    /// one attempt row added: more entries than the limit, refused
    /// `over_limit` before any rule runs, at the limit applied; an entry at
    /// fault, refused `invalid_input` naming each fault by entry and field;
    /// and a creation refused at any entry, the last among them, refused
    /// `call_refused` naming the entry, none of the entries before it kept
    /// (PRD F2, ADR-0290 decisions 4 and 6).
    #[test]
    fn a_request_refused_at_any_entry_leaves_the_store_as_it_was() {
        let (mut s, a, b) = placing();
        let line = |p: &str| json!({"product": p, "qty": 1});
        let refused = |s: &mut Store, lines: Json| -> Verdict {
            let before = rows(s);
            let (position, object) = (counter(s, "position"), counter(s, "object"));
            let logged = attempts(s).len();
            let v = req(
                s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"title": "T", "lines": lines}),
            );
            assert!(!matches!(v, Verdict::Satisfied { .. }), "{v:?}");
            assert_eq!(rows(s), before, "a row changed: {v:?}");
            assert_eq!(
                (counter(s, "position"), counter(s, "object")),
                (position, object),
                "{v:?}"
            );
            assert_eq!(attempts(s).len(), logged + 1, "{v:?}");
            v
        };
        // one past the limit, whatever the entries hold; at it, applied
        let over = refused(
            &mut s,
            json!([line(&a), line(&a), line(&a), json!({"colour": "red"})]),
        );
        assert_eq!(
            over,
            Verdict::OverLimit {
                loop_: "each lines".into(),
                bound: 3
            }
        );
        assert_eq!(over.remedy(), Some(Remedy::UnreachableFromHere));
        // decided with the inputs' types, before a required input left out
        let v = req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"lines": [line(&a), line(&a), line(&a), line(&a)]}),
        );
        assert!(matches!(v, Verdict::OverLimit { .. }), "{v:?}");
        // another input of the wrong type is found first
        let v = req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"title": 5, "lines": [line(&a), line(&a), line(&a), line(&a)]}),
        );
        assert!(
            matches!(&v, Verdict::InvalidInput { inputs, .. } if inputs == &["title"]),
            "{v:?}"
        );
        assert!(matches!(
            req(&mut s, "place", OPERATOR, ("Order", true), json!({"title": "Full", "lines": [line(&a), line(&a), line(&a)]})),
            Verdict::Satisfied { created, .. } if created.len() == 4
        ));
        // entries at fault, each by entry and then by field, the list named
        // with the first fault's reason
        let fault = |entry: usize, input: Option<&str>, reason| EntryFault {
            entry,
            input: input.map(str::to_string),
            reason,
        };
        assert_eq!(
            refused(
                &mut s,
                json!([
                    {"product": a, "qty": 1, "colour": "red"},
                    "a line",
                    {"product": "product-99", "qty": "two"},
                ])
            ),
            Verdict::InvalidInput {
                inputs: vec!["lines".into()],
                reasons: vec![InputReason::UnknownInput],
                entries: vec![
                    fault(0, Some("colour"), InputReason::UnknownInput),
                    fault(1, None, InputReason::WrongType),
                    fault(2, Some("product"), InputReason::NoSuchObject),
                    fault(2, Some("qty"), InputReason::Malformed),
                ],
            }
        );
        assert_eq!(
            refused(&mut s, json!([{"product": a}])),
            Verdict::InvalidInput {
                inputs: vec!["lines".into()],
                reasons: vec![InputReason::Missing],
                entries: vec![fault(0, Some("qty"), InputReason::Missing)],
            }
        );
        assert_eq!(
            refused(&mut s, json!({"product": a, "qty": 1})),
            Verdict::invalid_input([("lines".to_string(), InputReason::WrongType)])
        );
        // a creation refused at the first, the middle or the last entry
        for k in 0..3 {
            let lines: Vec<Json> = (0..3).map(|i| line(if i == k { &b } else { &a })).collect();
            let v = refused(&mut s, json!(lines));
            let Verdict::CallRefused {
                step,
                object_id,
                clause,
                entry,
                verdict,
            } = &v
            else {
                panic!("{v:?}")
            };
            assert_eq!(step, "create Line.add");
            assert_eq!((object_id, entry), (&None, &Some(k)));
            assert_eq!(clause.as_deref(), Some("Line.product_listed"));
            assert!(matches!(**verdict, Verdict::Unsatisfied { .. }), "{v:?}");
        }
    }

    /// A batch reads no local name in a list an each takes: an entry's field
    /// naming one is no reference, refused as its field's type, and an entry
    /// shaped as one, of a name no request gives, is no local name the batch
    /// refuses before running, but an entry refused as one (ADR-0290 decision
    /// 7).
    #[test]
    fn a_batch_reads_no_local_name_in_an_entry() {
        let (mut s, _, _) = placing();
        let fault = |input: &str, reason| EntryFault {
            entry: 0,
            input: Some(input.to_string()),
            reason,
        };
        for (lines, faults) in [
            (
                json!([{"product": {"lid": "p"}, "qty": 1}]),
                vec![fault("product", InputReason::WrongType)],
            ),
            (
                json!([{"lid": "never_given"}]),
                vec![
                    fault("lid", InputReason::UnknownInput),
                    fault("product", InputReason::Missing),
                    fault("qty", InputReason::Missing),
                ],
            ),
            // of a name the batch gives, read as an entry still
            (
                json!([{"lid": "p"}]),
                vec![
                    fault("lid", InputReason::UnknownInput),
                    fault("product", InputReason::Missing),
                    fault("qty", InputReason::Missing),
                ],
            ),
        ] {
            let reqs = [
                asked("list", ("Product", true), json!({"code": "C"})),
                asked(
                    "place",
                    ("Order", true),
                    json!({"title": "T", "lines": lines}),
                ),
            ];
            let named = [gives("p"), LocalNames::default()];
            let before = rows(&s);
            let Batched::Refused { index, answer } =
                batch_named(&mut s, &reqs, &named, None).unwrap().unwrap()
            else {
                panic!("{lines}: applied")
            };
            assert_eq!(index, 1, "{lines}");
            let (v, _) = (*answer).unwrap();
            let Verdict::InvalidInput {
                inputs, entries, ..
            } = v
            else {
                panic!("{lines}: {v:?}")
            };
            assert_eq!(
                (inputs, entries),
                (vec!["lines".to_string()], faults),
                "{lines}"
            );
            assert_eq!(rows(&s), before, "{lines}");
        }
    }

    /// A proposal's list is filed as a request reads it: an entry at fault
    /// refused naming it, more entries than the limit refused, and a list
    /// that fits filed (ADR-0290 decisions 4 and 6, `DESIGN.md` §9).
    #[test]
    fn a_proposals_list_is_filed_as_a_request_reads_it() {
        let (mut s, a, _) = placing();
        let propose = |s: &mut Store, lines: Json| -> Verdict {
            let r = Request {
                propose: true,
                ..asked(
                    "place",
                    ("Order", true),
                    json!({"title": "Asked", "lines": lines}),
                )
            };
            request(s, &r).unwrap().unwrap()
        };
        let line = json!({"product": a, "qty": 1});
        assert_eq!(
            propose(&mut s, json!([{"product": a}])),
            Verdict::InvalidInput {
                inputs: vec!["lines".into()],
                reasons: vec![InputReason::Missing],
                entries: vec![EntryFault {
                    entry: 0,
                    input: Some("qty".into()),
                    reason: InputReason::Missing,
                }],
            }
        );
        assert_eq!(
            propose(&mut s, json!([line, line, line, line])),
            Verdict::OverLimit {
                loop_: "each lines".into(),
                bound: 3
            }
        );
        assert!(matches!(
            propose(&mut s, json!([line])),
            Verdict::Satisfied { .. }
        ));
    }

    /// An erased actor's identity, where its type marks it personal, is
    /// replaced by its object's id in an entry's field of type identity, in
    /// the act's event and in a refused request's attempt row, as in an
    /// input of that type, and in no other entry (ADR-0290, ADR-0203
    /// decision 1).
    #[test]
    fn an_erased_identity_is_replaced_in_an_entrys_field() {
        const NOTED: &str = r#"
module: noted
categories: [live, closed]
types:
  Person:
    attributes:
      login: { type: identity, actor_kind: human, unique: true, personal: true, optional: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Memo:
    attributes:
      title: { type: string }
    states:
      OPEN: { category: live }
    transitions:
      write:
        kind: initial
        to: OPEN
        required_inputs: [title]
        proposable: true
        effect:
          - create: { type: Note, transition: add, inputs: { memo: this }, each: notes, limit: 2 }
  Note:
    attributes:
      memo: { reference: Memo }
      owner: { type: identity, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [memo], optional_inputs: [owner] }
"#;
        let lib = Library::load(&[("noted.yaml".into(), NOTED.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ann = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"login": "ann.secret@corp.example"}),
        ));
        let notes = json!([{"owner": "Ann.Secret@corp.example"}, {"owner": "bo@corp.example"}]);
        let memo = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Memo", true),
            json!({"title": "T", "notes": notes}),
        ));
        // refused, its attempt row keeping the list as sent
        assert!(matches!(
            req(
                &mut s,
                "write",
                OPERATOR,
                ("Memo", true),
                json!({"title": "T", "notes": [{"owner": "ann.secret@corp.example"}, {}, {}]})
            ),
            Verdict::OverLimit { .. }
        ));
        // filed, its proposal keeping the list as sent
        let filed = Request {
            propose: true,
            ..asked(
                "write",
                ("Memo", true),
                json!({"title": "T", "notes": [{"owner": "ann.secret@corp.example"}]}),
            )
        };
        let proposal = created(&request(&mut s, &filed).unwrap().unwrap());
        // the proposal's own events hold what it proposed, as inputs and as
        // the text its `inputs` was written as
        let told = |s: &Store| -> String {
            s.history(&proposal)
                .unwrap()
                .iter()
                .map(|e| e.payload.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(told(&s).contains("ann.secret@corp.example"), "{}", told(&s));
        req(
            &mut s,
            "forget",
            OPERATOR,
            (&ann, false),
            json!({"reason": "asked"}),
        );
        let held: String = s
            .connection()
            .query_row("SELECT inputs FROM t_proposal", [], |r| r.get(0))
            .unwrap();
        let held: Json = serde_json::from_str(&held).unwrap();
        assert_eq!(held["notes"], json!([{"owner": ann}]), "{held}");
        assert!(
            !told(&s).to_lowercase().contains("ann.secret") && told(&s).contains(&ann),
            "{}",
            told(&s)
        );
        assert_eq!(
            s.history(&memo).unwrap()[0].payload["inputs"]["notes"],
            json!([{"owner": ann}, {"owner": "bo@corp.example"}])
        );
        let sent: String = s
            .connection()
            .query_row(
                "SELECT request_values FROM of_attempt WHERE verdict = 'over_limit'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let sent: Json = serde_json::from_str(&sent).unwrap();
        assert_eq!(
            sent["values"]["inputs"]["notes"][0]["owner"],
            json!(ann),
            "{sent}"
        );
    }

    const ORDERS: &str = r#"
module: orders
categories: [live, closed]
sequences:
  order_number: { description: Orders. }
  line_number: { description: Lines, per order. }
types:
  Order:
    attributes:
      number: { type: string, identifier: { sequence: order_number, format: "ORD-{n:4}" }, unique: true }
      region: { type: string, optional: true }
      code: { type: string, identifier: { sequence: line_number, format: "{number}[-{region}]" } }
      cap: { type: int, optional: true }
    states: { OPEN: { category: live } }
    invariants:
      capped: { expression: cap is null or cap < 5 }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [region, cap] }
  Line:
    attributes:
      order: { reference: Order }
      position: { type: string, identifier: { sequence: line_number, scope: order, format: "{order.number}-{n:2}" }, unique: in_scope }
    states: { LIVE: { category: live } }
    transitions:
      add: { kind: initial, to: LIVE, required_inputs: [order] }
"#;

    /// A copy restored advances every counter past the most the store
    /// recorded in any period as long as the copy's age, doubled, to a
    /// round number; a sequence's scope it held goes on past the margin,
    /// and one it never held starts past every restore's; and the mark is
    /// gone, so the next opening restores nothing (ADR-0207).
    #[test]
    fn a_restored_copy_advances_every_counter_past_its_history() {
        const RESTORED: i64 = 1_000 + 3 * 86_400;
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_000).unwrap();
        // the store's busiest period: 600 orders in one second
        let mut last = String::new();
        for _ in 0..600 {
            last = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        }
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": last}),
        ));
        let held = |s: &Store, n: &str| crate::store::read_counter(s.connection(), n).unwrap();
        let (position, txn, object) = (held(&s, "position"), held(&s, "txn"), held(&s, "object"));
        let recorded: i64 = s
            .connection()
            .query_row(
                "SELECT (SELECT count(*) FROM of_event) + (SELECT count(*) FROM of_attempt)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        // unmarked, nothing is restored
        let tx = s.connection().unchecked_transaction().unwrap();
        assert_eq!(crate::store::restore_copy(&tx, RESTORED).unwrap(), None);
        drop(tx);
        // marked, restored three days after its last record, every record
        // within that
        s.connection()
            .execute(
                "INSERT INTO of_counter (name, value) VALUES (?1, 1)",
                [crate::store::COPIED],
            )
            .unwrap();
        let tx = s.connection().unchecked_transaction().unwrap();
        let r = crate::store::restore_copy(&tx, RESTORED).unwrap().unwrap();
        tx.commit().unwrap();
        assert_eq!((r.copy_last_at, r.margin), (1_000, 2 * recorded));
        let past = |v: i64| (v + r.margin + 999) / 1_000 * 1_000;
        assert_eq!(
            (r.positions, r.txns, r.objects),
            (
                (position, past(position)),
                (txn, past(txn)),
                (object, past(object))
            )
        );
        assert_eq!(r.sequence_floor, past(0));
        assert_eq!(held(&s, "position"), past(position));
        let marked: i64 = s
            .connection()
            .query_row(
                "SELECT count(*) FROM of_counter WHERE name = ?1",
                [crate::store::COPIED],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marked, 0);
        // the next order past the gap, its number past the margin, and its
        // first line, in a scope the copy never held, past the floor
        s.now = RESTORED;
        let next = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        assert_eq!(next, format!("order-{}", past(object) + 1));
        let line = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &next}),
        ));
        let w = s.snapshot().unwrap();
        let number = format!("ORD-{}", past(600) + 1);
        assert_eq!(
            w.whole(&next).unwrap().unwrap().attr("number"),
            Value::Text(number.clone())
        );
        assert_eq!(
            w.whole(&line).unwrap().unwrap().attr("position"),
            Value::Text(format!("{number}-{}", r.sequence_floor + 1))
        );
        assert_eq!(w.restores().unwrap(), vec![r.clone()]);
        assert!(
            w.skipped_position(position + 1).unwrap() && !w.skipped_position(position).unwrap()
        );
        assert!(w.skipped_position(past(position)).unwrap());
        assert!(!w.skipped_position(past(position) + 1).unwrap());
        // the days from the copy's last to the restore's are recounted, so a
        // cursor naming one is no cursor of the restored store's
        let refused = |day: &str| {
            crate::export::export(&w, "Order.attempt_counts", Some(day))
                .unwrap()
                .refused
        };
        assert_eq!(refused("1970-01-02").as_deref(), Some("invalid_cursor"));
        assert_eq!(refused("1969-12-31"), None);
        drop(w);
        // a store whose history is short skips the least margin
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut young = Store::sandbox(lib, 1_000).unwrap();
        created(&req(
            &mut young,
            "open",
            OPERATOR,
            ("Order", true),
            json!({}),
        ));
        young
            .connection()
            .execute(
                "INSERT INTO of_counter (name, value) VALUES (?1, 1)",
                [crate::store::COPIED],
            )
            .unwrap();
        let tx = young.connection().unchecked_transaction().unwrap();
        let r = crate::store::restore_copy(&tx, 1_060).unwrap().unwrap();
        assert_eq!(r.margin, crate::store::RESTORE_LEAST);
    }

    #[test]
    fn an_identifier_is_minted_as_its_format_writes_it() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let a = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"region": "EU"}),
        ));
        let b = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&a).unwrap().unwrap().attr("number"),
            Value::Text("ORD-0001".into())
        );
        // a field read from the object, and a segment left out whole where
        // its value is absent
        assert_eq!(
            w.whole(&a).unwrap().unwrap().attr("code"),
            Value::Text("ORD-0001-EU".into())
        );
        assert_eq!(
            w.whole(&b).unwrap().unwrap().attr("code"),
            Value::Text("ORD-0002".into())
        );
        // a sequence numbered per scope
        let l1 = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &a}),
        ));
        let l2 = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &a}),
        ));
        let l3 = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &b}),
        ));
        let w = s.snapshot().unwrap();
        let pos = |id: &str| w.whole(id).unwrap().unwrap().attr("position");
        assert_eq!(pos(&l1), Value::Text("ORD-0001-01".into()));
        assert_eq!(pos(&l2), Value::Text("ORD-0001-02".into()));
        assert_eq!(pos(&l3), Value::Text("ORD-0002-01".into()));
    }

    #[test]
    fn a_number_drawn_by_a_refused_request_is_not_reused() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        assert!(matches!(
            req(&mut s, "open", OPERATOR, ("Order", true), json!({"cap": 9})),
            Verdict::InvariantViolated { .. }
        ));
        let c = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&c).unwrap().unwrap().attr("number"),
            Value::Text("ORD-0003".into())
        );
        // and in a group, the refusal's number kept on a savepoint of its
        // own (ADR-0208 decision 2)
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        s.begin_group().unwrap();
        created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        assert!(matches!(
            req(&mut s, "open", OPERATOR, ("Order", true), json!({"cap": 9})),
            Verdict::InvariantViolated { .. }
        ));
        let c = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        s.commit_group().unwrap();
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&c).unwrap().unwrap().attr("number"),
            Value::Text("ORD-0003".into())
        );
    }

    #[test]
    fn a_uniqueness_names_its_failure() {
        let mut s = store();
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        match req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ) {
            Verdict::InvariantViolated { failures, remedy } => {
                assert_eq!(failures[0].invariant, "login_unique");
                assert_eq!(remedy, Some(Remedy::SelfServiceable));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_effect_writes_and_a_supersession_records_its_successor() {
        let text = JOBS.replace(
            "      finish: { kind: external, from: [WORKING], to: DONE }",
            "      finish: { kind: external, from: [WORKING], to: DONE, effect: [ { assign: { location: note, expr: '\"done\"' } }, { clear: [hours] } ] }\n      \
             retire: { kind: external, from: [DONE], to: RETIRED, effect: [ { supersede: engineer } ] }",
        );
        let text = text.replace(
            "      DONE: { category: closed, final: true }",
            "      DONE: { category: closed }\n      RETIRED: { category: closed, final: true, superseding: true }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "hours": 3}),
        ));
        // a refusal before the effect is still decided
        assert_eq!(
            req(&mut s, "finish", OPERATOR, (&job, false), json!({})),
            Verdict::Unavailable {
                state: "OPEN".into()
            }
        );
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        // an effect's writes, in order
        created(&req(&mut s, "finish", OPERATOR, (&job, false), json!({})));
        let w = s.snapshot().unwrap();
        let j = w.whole(&job).unwrap().unwrap();
        assert_eq!(j.state, "DONE");
        assert_eq!(j.attr("note"), Value::Text("done".into()));
        assert_eq!(j.attr("hours"), Value::Absent);
        // a supersession records its successor
        created(&req(&mut s, "retire", OPERATOR, (&job, false), json!({})));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&job).unwrap().unwrap().superseded_by.as_deref(),
            Some(ana.as_str())
        );
    }

    /// An object's record beyond its row, its intervals, write index,
    /// admissions and erasure, is read where an operation first reaches it:
    /// for the one object, or, once a few of a type have been read alone,
    /// for every object of the type the operation holds, as each would be
    /// read alone; and an object without it is refused, never read as one
    /// with no history (ADR-0165).
    #[test]
    fn an_objects_record_is_read_on_first_use_and_a_types_together_past_a_few() {
        use crate::world::BATCH;
        let mut s = store();
        let n = 3 * BATCH;
        let jobs: Vec<String> = (0..n)
            .map(|k| {
                let job = created(&req(
                    &mut s,
                    "open",
                    OPERATOR,
                    ("Job", true),
                    json!({"title": format!("J{k}")}),
                ));
                // records that differ, so one read in place of another shows
                if k % 2 == 0 {
                    s.now += 60;
                    created(&req(
                        &mut s,
                        "estimate",
                        OPERATOR,
                        (&job, false),
                        json!({"hours": 1}),
                    ));
                }
                job
            })
            .collect();
        let alone = |id: &str| {
            let w = s.snapshot().unwrap();
            let o = w.get(id).unwrap().unwrap();
            w.parts(o).unwrap().clone()
        };
        // a read by id and a scan read the rows alone
        let w = s.snapshot().unwrap();
        assert!(w.get(&jobs[0]).unwrap().unwrap().parts.get().is_none());
        let scanned = w.of_type("Job").unwrap();
        assert_eq!(scanned.len(), n);
        let read = || scanned.iter().filter(|o| o.parts.get().is_some()).count();
        assert_eq!(read(), 0);
        // the first few reached are read one by one, as the store holds them
        for (k, o) in scanned.iter().take(BATCH).enumerate() {
            assert_eq!(w.parts(o).unwrap(), &alone(&o.id));
            assert_eq!(read(), k + 1);
        }
        assert!(w.parts(scanned[0]).unwrap().writes.contains_key("hours"));
        assert!(!w.parts(scanned[1]).unwrap().writes.contains_key("hours"));
        // the next reads the rest of the type together, each as it is
        // alone
        w.parts(scanned[BATCH]).unwrap();
        assert_eq!(read(), n);
        for o in &scanned {
            assert_eq!(o.parts.get(), Some(&alone(&o.id)), "{}", o.id);
        }
        // an object without its record is refused, never taken as one
        // with no history
        let fresh = s.snapshot().unwrap();
        let mut unread = fresh.get(&jobs[0]).unwrap().unwrap().clone();
        assert!(unread.parts.get().is_none());
        assert!(matches!(unread.held_parts(), Err(NotRun::Unsupported(_))));
        assert!(matches!(unread.parts_mut(), Err(NotRun::Unsupported(_))));
        let mut bare = World::new(fresh.lib, fresh.now);
        assert!(matches!(bare.parts(&unread), Err(NotRun::Unsupported(_))));
        assert!(matches!(
            bare.insert(unread.clone()),
            Err(NotRun::Unsupported(_))
        ));
        // a change reads it first
        let mut w = s.snapshot().unwrap();
        let changing = w.get_mut(&jobs[0]).unwrap().unwrap();
        assert_eq!(changing.parts_mut().unwrap(), &mut alone(&jobs[0]));
    }

    #[test]
    fn intervals_are_opened_ended_and_read_back() {
        let mut s = store();
        let t0 = s.now;
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "priority": "LOW"}),
        ));
        s.now += 3600;
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        // a write that changes no tracked value opens nothing
        created(&req(
            &mut s,
            "estimate",
            OPERATOR,
            (&job, false),
            json!({"hours": 3}),
        ));
        s.now += 7200;
        created(&req(&mut s, "finish", OPERATOR, (&job, false), json!({})));
        s.now += 600;
        // read back from the store, as the next request reads them
        let w = s.snapshot().unwrap();
        let o = w.whole(&job).unwrap().unwrap();
        let counts: Vec<(&str, usize)> = o
            .held_parts()
            .unwrap()
            .spans
            .iter()
            .map(|(m, v)| (&**m, v.len()))
            .collect();
        assert_eq!(counts, vec![("engineer", 2), ("priority", 1), ("state", 3)]);
        let t = w.lib.type_("Job");
        let at = |e: &str| {
            Evaluator::new(&w, t, Some(&job))
                .eval(&crate::expr::parse(e).unwrap())
                .unwrap()
        };
        assert_eq!(
            at("count(i in this.intervals where i.state == Job.WORKING)"),
            Value::Int(1)
        );
        assert_eq!(at("time_in(WORKING)"), Value::Duration(7200));
        assert_eq!(at("time_in(OPEN)"), Value::Duration(3600));
        assert_eq!(at("entered_at(DONE)"), Value::Timestamp(t0 + 10_800));
        assert_eq!(at("entered_at(priority)"), Value::Timestamp(t0));
        assert_eq!(at("entered_at(WORKING) is not null"), Value::Bool(true));
        // the current span of a closed state has no duration (ADR-0146)
        assert_eq!(
            at("count(i in this.intervals where i.duration is null)"),
            Value::Int(1)
        );
        // a member's span counts only its object's open time (ADR-0148):
        // unassigned an hour, then assigned two hours and ten minutes, the
        // last ten closed
        assert_eq!(
            at("sum(i in this.intervals(engineer) where i.value is not null: i.duration)"),
            Value::Duration(7200)
        );
        assert_eq!(
            at("sum(i in this.intervals(engineer) where i.value is null: i.duration)"),
            Value::Duration(3600)
        );
        assert!(
            Evaluator::new(&w, t, Some(&job))
                .eval(&crate::expr::parse("count(i in this.intervals(title): i)").unwrap())
                .unwrap_err()
                .what()
                .contains("not tracked")
        );
    }

    #[test]
    fn a_recording_is_dated_corrected_once_and_kept_off_a_finished_subject() {
        let text = JOBS.replace(
            "    states:\n      OPEN: { category: inbound }",
            "    observations:\n      checks:\n        kind: Check\n        attributes:\n          outcome: { type: Priority }\n          \
             note: { type: string, optional: true, personal: true }\n    states:\n      OPEN: { category: inbound }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let t0 = s.now;
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let other = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Other"}),
        ));
        let first = created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "outcome": "LOW"}),
        ));
        let theirs = created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &other, "outcome": "LOW"}),
        ));
        s.now += 3600;
        // a correction keeps the occurred time of the fact it replaces
        let fixed = created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "outcome": "HIGH", "corrects": &first}),
        ));
        let w = s.snapshot().unwrap();
        let f = w.whole(&fixed).unwrap().unwrap();
        assert_eq!(f.attr("occurred_at"), Value::Timestamp(t0));
        assert_eq!(f.attr("recorded_at"), Value::Timestamp(t0 + 3600));
        // the subject reads only what nothing has corrected
        let t = w.lib.type_("Job");
        let checks = Evaluator::new(&w, t, Some(&job))
            .eval(&crate::expr::parse("checks").unwrap())
            .unwrap();
        assert_eq!(checks, Value::Set(vec![Value::Object(fixed.clone())]));
        // a fact is corrected once, and only by its own subject's
        assert_eq!(
            req(
                &mut s,
                "record",
                OPERATOR,
                ("Check", true),
                json!({"subject": &job, "outcome": "LOW", "corrects": &first})
            ),
            Verdict::Unsatisfied {
                clause: "corrects_current".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
        assert_eq!(
            req(
                &mut s,
                "record",
                OPERATOR,
                ("Check", true),
                json!({"subject": &job, "outcome": "LOW", "corrects": &theirs})
            ),
            Verdict::invalid_input([("corrects".to_string(), InputReason::NotAllowed)])
        );
        // a finished subject takes no new fact, and still takes a correction
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        created(&req(&mut s, "finish", OPERATOR, (&job, false), json!({})));
        assert_eq!(
            req(
                &mut s,
                "record",
                OPERATOR,
                ("Check", true),
                json!({"subject": &job, "outcome": "LOW"})
            ),
            Verdict::Unsatisfied {
                clause: "subject_open".into(),
                remedy: Some(Remedy::UnreachableFromHere)
            }
        );
        created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "outcome": "LOW", "corrects": &fixed}),
        ));
        // and its offer says so
        let w = s.snapshot().unwrap();
        let offers = crate::reads::availability(&w, OPERATOR, &job)
            .unwrap()
            .unwrap();
        let record = offers
            .iter()
            .find(|o| o.creates.as_deref() == Some("Check"))
            .unwrap();
        assert_eq!(
            record.verdict,
            Some(Verdict::Unsatisfied {
                clause: "subject_open".into(),
                remedy: Some(Remedy::UnreachableFromHere)
            })
        );
        assert!(record.inputs.iter().all(|(n, _)| n != "subject"));
    }

    #[test]
    fn a_backdated_request_is_held_to_its_bound_and_its_object_s_intervals() {
        let text = JOBS.replace(
            "to: WORKING, optional_inputs: [engineer]",
            "to: WORKING, backdating_limit: 2 days, optional_inputs: [engineer]",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let day = 86_400;
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "priority": "LOW"}),
        ));
        s.now += 3 * day;
        let fresh = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "New", "priority": "LOW"}),
        ));
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let at = |s: &mut Store, xn: &str, id: &str, when: i64| {
            let mut inputs = BTreeMap::new();
            if xn == "start" {
                inputs.insert("engineer".to_string(), json!(ana));
            }
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(id.into()),
                type_: None,
                inputs,
                occurred_at: Some(when),
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        let refused = Verdict::Unsatisfied {
            clause: "occurred_within".into(),
            remedy: Some(Remedy::SelfServiceable),
        };
        let now = s.now;
        // past its bound, ahead of now, or on a transition with none
        assert_eq!(at(&mut s, "start", &job, now - 2 * day - 1), refused);
        assert_eq!(at(&mut s, "start", &job, now + 1), refused);
        // before the interval it would end, though within its bound
        assert_eq!(at(&mut s, "start", &fresh, now - day), refused);
        // within it, dated by when it happened
        let v = at(&mut s, "start", &job, now - day);
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let w = s.snapshot().unwrap();
        let o = w.whole(&job).unwrap().unwrap();
        let working = o.held_parts().unwrap().spans["state"].last().unwrap();
        assert_eq!(working.entered_at, now - day);
        assert_eq!(
            o.held_parts().unwrap().spans["state"][0].left_at,
            Some(now - day)
        );
        let events = s.history(&job).unwrap();
        assert_eq!(events.last().unwrap().occurred_at, Some(now - day));
        assert_eq!(events.last().unwrap().recorded_at, now);
        assert_eq!(at(&mut s, "finish", &job, now), refused);
    }

    #[test]
    fn the_invariants_a_write_could_break_are_checked_and_no_others() {
        let text = r#"
module: caps
categories: [open, closed]
types:
  Order:
    attributes:
      ref: { type: string, unique: true }
      cap: { type: int }
      lines: { reference: "Line[]", opposite: order }
    states:
      OPEN: { category: open }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [ref, cap] }
      resize: { kind: internal, from: [OPEN], required_inputs: [cap] }
      rename: { kind: internal, from: [OPEN], required_inputs: [ref] }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
    states:
      ACTIVE: { category: open }
    invariants:
      order_takes_lines: { description: A line's order takes lines., expression: order.cap > 0 }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order] }
"#;
        let lib = Library::load(&[("caps.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let place = |s: &mut Store, r: &str, cap: i64| {
            created(&req(
                s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"ref": r, "cap": cap}),
            ))
        };
        let (a, b) = (place(&mut s, "X", 2), place(&mut s, "Y", 1));
        let line = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &a}),
        ));
        let failure = |id: &str, type_: &str, invariant: &str| InvariantFailure {
            object_id: Some(id.into()),
            type_: type_.into(),
            invariant: invariant.into(),
            remedy: None,
        };
        let failures = |v: Verdict| match v {
            Verdict::InvariantViolated { failures, .. } => failures
                .into_iter()
                .map(|f| InvariantFailure { remedy: None, ..f })
                .collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        // a write to the order breaks the invariant of the line reading it
        assert_eq!(
            failures(req(
                &mut s,
                "resize",
                OPERATOR,
                (&a, false),
                json!({"cap": 0})
            )),
            vec![failure(&line, "Line", "order_takes_lines")]
        );
        // a key taken breaks the uniqueness of both orders holding it
        assert_eq!(
            failures(req(
                &mut s,
                "rename",
                OPERATOR,
                (&b, false),
                json!({"ref": "X"})
            )),
            vec![
                failure(&a, "Order", "ref_unique"),
                failure(&b, "Order", "ref_unique")
            ]
        );
        // a creation taking a key breaks the uniqueness of the order holding
        // it and its own, which is named by no id, since the object does not
        // exist and a later one takes its id (D581)
        assert_eq!(
            failures(req(
                &mut s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"ref": "X", "cap": 1})
            )),
            vec![
                failure(&a, "Order", "ref_unique"),
                InvariantFailure {
                    object_id: None,
                    ..failure("", "Order", "ref_unique")
                }
            ]
        );
        // what reads nothing written is not read: with the line's invariant
        // broken under the store, a write to another order passes, and one
        // to the order the line reads is refused naming it
        s.connection()
            .execute("UPDATE t_order SET cap = 0 WHERE id = ?1", [&a])
            .unwrap();
        created(&req(
            &mut s,
            "resize",
            OPERATOR,
            (&b, false),
            json!({"cap": 3}),
        ));
        assert_eq!(
            failures(req(
                &mut s,
                "resize",
                OPERATOR,
                (&a, false),
                json!({"cap": 0})
            )),
            vec![failure(&line, "Line", "order_takes_lines")]
        );
        s.connection()
            .execute("UPDATE t_order SET cap = 2 WHERE id = ?1", [&a])
            .unwrap();
        // a key one order leaves cures the conflict admitted on the other,
        // which is reached by the key the written order held before
        let c = place(&mut s, "Z", 1);
        let conn = s.connection();
        let at: i64 = conn
            .query_row("SELECT MAX(position) FROM of_event", [], |r| r.get(0))
            .unwrap();
        conn.execute("UPDATE t_order SET ref = 'X' WHERE id = ?1", [&c])
            .unwrap();
        for id in [&a, &c] {
            conn.execute(
                "INSERT INTO of_admission (object_id, invariant, position, reason) VALUES (?1, 'ref_unique', ?2, '')",
                crate::db::params![id, at],
            )
            .unwrap();
        }
        created(&req(
            &mut s,
            "rename",
            OPERATOR,
            (&c, false),
            json!({"ref": "W"}),
        ));
        let w = s.snapshot().unwrap();
        assert!(
            w.whole(&a)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .admissions
                .is_empty()
        );
        assert!(
            w.whole(&c)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .admissions
                .is_empty()
        );
    }

    #[test]
    fn a_part_is_not_moved_into_a_finished_whole() {
        let text = r#"
module: orders
categories: [open, closed]
types:
  Order:
    attributes:
      ref: { type: string }
      lines: { reference: "Line[]", opposite: order, aggregation: composite }
    states:
      OPEN: { category: open }
      CLOSED: { category: closed, final: true }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [ref] }
      close: { kind: external, from: [OPEN], to: CLOSED }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
    states:
      ACTIVE: { category: open }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order] }
      move: { kind: internal, from: [ACTIVE], required_inputs: [order] }
"#;
        let lib = Library::load(&[("orders.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let a = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"ref": "A"}),
        ));
        let b = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"ref": "B"}),
        ));
        let c = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"ref": "C"}),
        ));
        created(&req(&mut s, "close", OPERATOR, (&b, false), json!({})));
        let line = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &a}),
        ));
        assert_eq!(
            req(
                &mut s,
                "move",
                OPERATOR,
                (&line, false),
                json!({"order": &b})
            ),
            Verdict::Unsatisfied {
                clause: "whole_open".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
        created(&req(
            &mut s,
            "move",
            OPERATOR,
            (&line, false),
            json!({"order": &c}),
        ));
        // a part left where it is moves nowhere, whatever its whole's state
        created(&req(&mut s, "close", OPERATOR, (&c, false), json!({})));
        assert_ne!(
            req(
                &mut s,
                "move",
                OPERATOR,
                (&line, false),
                json!({"order": &c})
            ),
            Verdict::Unsatisfied {
                clause: "whole_open".into(),
                remedy: Some(Remedy::SelfServiceable)
            }
        );
    }

    #[test]
    fn a_sign_off_goes_stale_when_what_it_read_is_written_after_it() {
        let text = JOBS
            .replace(
                "      note: { type: string, optional: true }",
                "      note: { type: string, optional: true }\n      signed: { type: event, optional: true }",
            )
            .replace(
                "      prioritised: { expression: priority is not null, remedy: self_serviceable }",
                "      prioritised: { expression: priority is not null, remedy: self_serviceable }\n      \
                 fresh: { expression: \"signed is not null and not changed_since([note], signed)\", remedy: delegable }",
            )
            .replace(
                "      finish: { kind: external, from: [WORKING], to: DONE }",
                "      finish: { kind: external, from: [WORKING], to: DONE, guards: { fresh: deny } }\n      \
                 sign: { kind: internal, from: any, effect: [ { assign: { location: signed, expr: this_event } } ] }\n      \
                 renote: { kind: internal, from: any, required_inputs: [note] }",
            );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "note": "a"}),
        ));
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        let stale = Verdict::Unsatisfied {
            clause: "fresh".into(),
            remedy: Some(Remedy::Delegable),
        };
        created(&req(&mut s, "sign", OPERATOR, (&job, false), json!({})));
        created(&req(
            &mut s,
            "renote",
            OPERATOR,
            (&job, false),
            json!({"note": "b"}),
        ));
        assert_eq!(
            req(&mut s, "finish", OPERATOR, (&job, false), json!({})),
            stale
        );
        // the index is the store's: it holds across requests
        let w = s.snapshot().unwrap();
        let o = w.whole(&job).unwrap().unwrap();
        assert!(o.held_parts().unwrap().writes["note"] > o.held_parts().unwrap().writes["signed"]);
        created(&req(&mut s, "sign", OPERATOR, (&job, false), json!({})));
        created(&req(&mut s, "finish", OPERATOR, (&job, false), json!({})));
    }

    #[test]
    fn an_assertion_admits_what_it_names_until_it_holds_again() {
        let text = JOBS.replace(
            "      finish: { kind: external, from: [WORKING], to: DONE }",
            "      finish: { kind: external, from: [WORKING], to: DONE }\n      \
             correct: { kind: assertion, to: [OPEN, WORKING], inputs: { reason: { type: Priority } }, may_admit: [working_invariant] }\n      \
             assign: { kind: internal, from: any, required_inputs: [engineer] }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let to =
            |state: &str, admits: &[&str]| json!({"to": state, "reason": "LOW", "admits": admits});
        // without its admission, the state it asserts breaks an invariant,
        // which the caller can remedy, since the assertion's `to` writes the
        // state the invariant reads (library-api.md §4, InvariantFailure)
        assert!(matches!(
            req(
                &mut s,
                "correct",
                OPERATOR,
                (&job, false),
                to("WORKING", &[])
            ),
            Verdict::InvariantViolated {
                remedy: Some(Remedy::SelfServiceable),
                ..
            }
        ));
        // no assertion leaves a state for itself, or admits what it may not
        assert_eq!(
            req(&mut s, "correct", OPERATOR, (&job, false), to("OPEN", &[])),
            Verdict::invalid_input([("to".to_string(), InputReason::NotAllowed)])
        );
        assert_eq!(
            req(
                &mut s,
                "correct",
                OPERATOR,
                (&job, false),
                to("WORKING", &["bounded"])
            ),
            Verdict::invalid_input([("admits".to_string(), InputReason::NotAllowed)])
        );
        created(&req(
            &mut s,
            "correct",
            OPERATOR,
            (&job, false),
            to("WORKING", &["working_invariant"]),
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&job).unwrap().unwrap().state, "WORKING");
        assert!(
            w.whole(&job)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .admissions
                .contains("working_invariant")
        );
        assert_eq!(s.history(&job).unwrap().last().unwrap().source, "asserted");
        // the admitted violation stands through another request
        created(&req(
            &mut s,
            "estimate",
            OPERATOR,
            (&job, false),
            json!({"hours": 3}),
        ));
        // and is discharged once the invariant holds again
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "assign",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        assert!(
            s.snapshot()
                .unwrap()
                .whole(&job)
                .unwrap()
                .unwrap()
                .held_parts()
                .unwrap()
                .admissions
                .is_empty()
        );
        // and none is taken at a final state
        created(&req(&mut s, "finish", OPERATOR, (&job, false), json!({})));
        assert_eq!(
            req(&mut s, "correct", OPERATOR, (&job, false), to("OPEN", &[])),
            Verdict::Unavailable {
                state: "DONE".into()
            }
        );
    }

    /// Requests committed together answer and record as the same requests
    /// one by one (ADR-0208 decision 2): every table of the store is the
    /// same, events, transaction numbers, attempt rows and counters, each
    /// request decided against the store as the ones before it in the group
    /// left it, a refused one rolled back alone with its attempt row kept,
    /// a key applied earlier in the group replayed; the group commits once.
    /// A group rolled back keeps nothing (decision 4).
    #[test]
    fn requests_committed_together_record_as_one_by_one() {
        let ask = |xn: &str, target: (&str, bool), inputs: Json, key: Option<&str>| Request {
            transition: xn.into(),
            actor: OPERATOR.into(),
            object_id: (!target.1).then(|| target.0.to_string()),
            type_: target.1.then(|| target.0.to_string()),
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
            idempotency_key: key.map(str::to_string),
            context: None,
        };
        // one by one, each request kept to be sent again in a group
        let mut alone = store();
        let (mut sent, mut answered) = (Vec::new(), Vec::new());
        let mut send = |s: &mut Store, r: Request| -> Verdict {
            let v = request(s, &r).unwrap().unwrap();
            sent.push(r);
            answered.push(v.clone());
            v
        };
        let ana = created(&send(
            &mut alone,
            ask("add", ("User", true), json!({"login": "ana"}), None),
        ));
        let fix = created(&send(
            &mut alone,
            ask(
                "open",
                ("Job", true),
                json!({"title": "Fix", "priority": "HIGH"}),
                None,
            ),
        ));
        let big = created(&send(
            &mut alone,
            ask(
                "open",
                ("Job", true),
                json!({"title": "Big", "hours": 50}),
                None,
            ),
        ));
        send(
            &mut alone,
            ask("start", (&fix, false), json!({"engineer": ana}), None),
        );
        // refused by a guard, and as unavailable, each an attempt row
        send(
            &mut alone,
            ask("estimate", (&fix, false), json!({"hours": 50}), None),
        );
        send(&mut alone, ask("finish", (&big, false), json!({}), None));
        // a key applied, then replayed
        send(
            &mut alone,
            ask("annotate", (&big, false), json!({"note": "a"}), Some("k1")),
        );
        send(
            &mut alone,
            ask("annotate", (&big, false), json!({"note": "a"}), Some("k1")),
        );
        send(&mut alone, ask("finish", (&fix, false), json!({}), None));
        // invalid input, an attempt row
        send(&mut alone, ask("open", ("Job", true), json!({}), None));
        // the same requests in one group
        let mut grouped = store();
        let groups = crate::store::groups_committed();
        grouped.begin_group().unwrap();
        let together: Vec<Verdict> = sent
            .iter()
            .map(|r| request(&mut grouped, r).unwrap().unwrap())
            .collect();
        assert_eq!(grouped.commit_group().unwrap(), 6, "applied in the group");
        assert_eq!(crate::store::groups_committed() - groups, 1);
        assert_eq!(together, answered);
        let tables = |s: &Store| -> Vec<(String, Vec<String>)> {
            let c = s.connection();
            let names: Vec<String> = c
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            names
                .into_iter()
                .map(|t| {
                    let mut q = c
                        .prepare(&format!("SELECT * FROM \"{t}\" ORDER BY 1"))
                        .unwrap();
                    let width = q.column_count();
                    let rows = q
                        .query_map([], |r| {
                            Ok((0..width)
                                .map(|i| format!("{:?}", r.get_ref(i).unwrap()))
                                .collect::<Vec<_>>()
                                .join("|"))
                        })
                        .unwrap()
                        .collect::<Result<Vec<_>, _>>()
                        .unwrap();
                    (t, rows)
                })
                .collect()
        };
        let (a, b) = (tables(&alone), tables(&grouped));
        for ((ta, ra), (tb, rb)) in a.iter().zip(&b) {
            assert_eq!((ta, ra), (tb, rb), "the table {ta} differs");
        }
        assert_eq!(a.len(), b.len());
        // a group rolled back keeps nothing
        let mut aborted = store();
        let before = tables(&aborted);
        aborted.begin_group().unwrap();
        for r in &sent[..4] {
            request(&mut aborted, r).unwrap().unwrap();
        }
        aborted.abort_group();
        assert!(!aborted.grouped());
        assert_eq!(tables(&aborted), before);
    }

    /// An input a creation passes into another object's personal attribute
    /// is personal on the caller's event too, as one its own effect writes
    /// into its own is (check 10), one hop on: the export omits it (caller
    /// taint, found probing the write path audit's last minor). The caller's
    /// erasure redacts it on the caller's own event, and nothing it flowed
    /// into (ADR-0210 decision 4).
    #[test]
    fn an_input_passed_into_a_personal_attribute_is_personal_for_the_caller() {
        const CRM: &str = r#"
module: crm
categories: [live, closed]
types:
  Customer:
    attributes:
      name: { type: string, optional: true, personal: true }
      contacts: { reference: "Contact[]", aggregation: composite, opposite: customer }
    states: { ACTIVE: { category: live }, GONE: { category: closed, final: true } }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name] }
      add_contact: { kind: internal, from: [ACTIVE], inputs: { phone: { type: string } }, effect: [ { create: { type: Contact, transition: add, inputs: { customer: this, phone: inputs.phone } } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Contact:
    attributes:
      customer: { reference: Customer, opposite: contacts }
      phone: { type: string, optional: true, personal: true }
    states: { ON: { category: live } }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [customer], optional_inputs: [phone], only_via: [Customer.add_contact] }
"#;
        let lib = Library::load(&[("crm.yaml".into(), CRM.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let customer = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Customer", true),
            json!({}),
        ));
        created(&req(
            &mut s,
            "add_contact",
            OPERATOR,
            (&customer, false),
            json!({"phone": "555-0100"}),
        ));
        let w = s.snapshot().unwrap();
        let page = crate::export::export_page(&w, "log", None, 100).unwrap();
        let line = page
            .lines
            .iter()
            .find(|l| l.contains("\"add_contact\""))
            .expect("the caller's event");
        assert!(!line.contains("555-0100"), "{line}");
        drop(w);
        // the customer's erasure redacts the input on its own event, and the
        // contact's phone stays the contact's to erase (ADR-0210 decision 4)
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&customer, false),
            json!({"reason": "asked"}),
        ));
        let added = s
            .history(&customer)
            .unwrap()
            .into_iter()
            .find(|e| e.transition == "add_contact")
            .unwrap();
        assert_eq!(added.payload["inputs"]["phone"], Json::Null);
        let w = s.snapshot().unwrap();
        let contact = w
            .of_type("Contact")
            .unwrap()
            .first()
            .map(|c| c.id.clone())
            .unwrap();
        assert_eq!(
            w.whole(&contact).unwrap().unwrap().attr("phone"),
            Value::Text("555-0100".into())
        );
    }

    /// A correction finds the correction already recorded by its kind's
    /// `corrects` column, never the kind whole (the audit's cost B10).
    #[test]
    fn a_correction_reads_its_kind_by_column() {
        let text = JOBS.replace(
            "    states:\n      OPEN: { category: inbound }",
            "    observations:\n      checks:\n        kind: Check\n        attributes:\n          \
             remark: { type: string, optional: true }\n    states:\n      OPEN: { category: inbound }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let check = created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "remark": "first"}),
        ));
        let before = crate::world::whole_type_reads("Check");
        created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "remark": "second", "corrects": &check}),
        ));
        assert_eq!(crate::world::whole_type_reads("Check"), before);
    }

    #[test]
    fn an_erasure_redacts_its_history_reaches_its_observations_and_stays() {
        let text = JOBS
            .replace(
                "      note: { type: string, optional: true }",
                "      note: { type: string, optional: true, personal: true }",
            )
            .replace(
                "      bounded: { expression: hours is null or hours >= 0 }",
                "      bounded: { expression: hours is null or hours >= 0 }\n      \
                 noted: { expression: \"state != Job.WORKING or note is not null\" }",
            )
            .replace(
                "      finish: { kind: external, from: [WORKING], to: DONE }",
                "      finish: { kind: external, from: [WORKING], to: DONE }\n      \
                 forget: { kind: erasure, inputs: { reason: { type: string } } }\n      \
                 renote: { kind: internal, from: any, required_inputs: [note] }\n      \
                 fix_note: { kind: internal, from: any, required_inputs: [note], corrects: [note], inputs: { reason: { type: string } } }\n      \
                 fix_by_reason: { kind: internal, from: any, corrects: [note], inputs: { reason: { type: string } }, effect: [ { assign: { location: note, expr: inputs.reason } } ] }\n      \
                 stamp: { kind: internal, from: any, effect: [ { assign: { location: note, expr: '\"x\"' } } ] }",
            )
            .replace(
                "    states:\n      OPEN: { category: inbound }",
                "    observations:\n      checks:\n        kind: Check\n        attributes:\n          \
                 remark: { type: string, optional: true, personal: true }\n    states:\n      OPEN: { category: inbound }",
            );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "note": "secret"}),
        ));
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        let check = created(&req(
            &mut s,
            "record",
            OPERATOR,
            ("Check", true),
            json!({"subject": &job, "remark": "ana said"}),
        ));
        let tag = created(&req(
            &mut s,
            "record",
            OPERATOR,
            (crate::model::LABEL, true),
            json!({"subject": &job, "name": "VIP", "note": "rang"}),
        ));
        created(&req(
            &mut s,
            "fix_note",
            OPERATOR,
            (&job, false),
            json!({"note": "secret!", "reason": "typo"}),
        ));
        created(&req(
            &mut s,
            "fix_by_reason",
            OPERATOR,
            (&job, false),
            json!({"reason": "ana's number"}),
        ));
        // the erasure admits the invariant it breaks, and forgets the check,
        // reading the labels, the observations and the proposals on the job
        // by their columns, none of their types whole (the audit's cost B10)
        let kinds = [crate::model::LABEL, "Check", PROPOSAL];
        let before: Vec<u64> = kinds
            .iter()
            .map(|t| crate::world::whole_type_reads(t))
            .collect();
        let v = req(
            &mut s,
            "forget",
            OPERATOR,
            (&job, false),
            json!({"reason": "asked"}),
        );
        let Verdict::Satisfied { events, .. } = &v else {
            panic!("{v:?}");
        };
        let after: Vec<u64> = kinds
            .iter()
            .map(|t| crate::world::whole_type_reads(t))
            .collect();
        assert_eq!(after, before, "{kinds:?} read whole");
        // its own, the check's forget, and the label's redaction
        assert_eq!(events.len(), 3);
        let w = s.snapshot().unwrap();
        let o = w.whole(&job).unwrap().unwrap();
        assert_eq!(o.attr("note"), Value::Absent);
        assert!(
            o.held_parts().unwrap().erased && o.held_parts().unwrap().admissions.contains("noted")
        );
        assert_eq!(
            w.whole(&check).unwrap().unwrap().attr("remark"),
            Value::Absent
        );
        // the past event keeps its place and shape, and loses the value
        let history = s.history(&job).unwrap();
        assert_eq!(history[0].payload["inputs"]["note"], Json::Null);
        assert_eq!(history[0].payload["inputs"]["title"], json!("Fix"));
        assert_eq!(history.last().unwrap().source, "erased");
        assert_eq!(
            history.last().unwrap().payload,
            json!({"erased": ["note"], "wrote": {"note": null}})
        );
        // what the creation wrote of it, too (ADR-0209 decision 2)
        assert_eq!(history[0].payload["wrote"]["note"], Json::Null);
        assert_eq!(history[0].payload["wrote"]["title"], json!("Fix"));
        crate::store::assert_log_folds(&s, &job);
        // a reason the effect writes into a personal attribute is personal
        // without the marking, and stays off the event (check 10)
        assert!(
            history
                .iter()
                .filter(|e| e.transition == "fix_by_reason")
                .all(|e| e.payload.get("reason").is_none())
        );
        assert!(history.iter().any(|e| e.transition == "fix_by_reason"));
        // a correction's record of the value it replaced and wrote goes too,
        // its reason kept
        let fixed = history.iter().find(|e| e.source == "corrected").unwrap();
        assert_eq!(
            (
                fixed.payload["corrected"]["note"].clone(),
                fixed.payload["reason"].clone()
            ),
            (
                json!({"replaced": null, "value": null, "span": null}),
                json!("typo")
            )
        );
        // its label's note leaves the label's row and its creation event,
        // the name kept, with a `redact` event of the label's own, caused by
        // the erasure (declaration-syntax.md §6.8, the audit's write path
        // A-01)
        let l = w.whole(&tag).unwrap().unwrap();
        assert_eq!(
            (
                l.attr("note"),
                l.attr("name"),
                l.held_parts().unwrap().erased
            ),
            (Value::Absent, Value::Text("vip".into()), false)
        );
        let labelled = s.history(&tag).unwrap();
        assert_eq!(labelled.len(), 2);
        assert_eq!(labelled[0].payload["inputs"]["note"], Json::Null);
        assert_eq!(labelled[0].payload["inputs"]["name"], json!("vip"));
        assert_eq!(
            (
                labelled[1].transition.as_str(),
                labelled[1].source.as_str(),
                labelled[1].payload.clone(),
                labelled[1].cause.is_some(),
                l.version
            ),
            (
                "redact",
                "erased",
                json!({"redacted": ["note"], "wrote": {"note": null}}),
                true,
                2
            )
        );
        // and what the label's creation wrote of it (ADR-0209 decision 2)
        assert_eq!(labelled[0].payload["wrote"]["note"], Json::Null);
        assert_eq!(labelled[0].payload["wrote"]["name"], json!("vip"));
        // and a label's own forget redacts its note
        let own = created(&req(
            &mut s,
            "record",
            OPERATOR,
            (crate::model::LABEL, true),
            json!({"subject": &ana, "name": "vip", "note": "rang"}),
        ));
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&own, false),
            json!({"reason": "asked"}),
        ));
        let w = s.snapshot().unwrap();
        let l = w.whole(&own).unwrap().unwrap();
        assert_eq!(
            (l.attr("note"), l.held_parts().unwrap().erased),
            (Value::Absent, true)
        );
        // what was erased stays erased, and the rest is still written
        let not_erased = Verdict::Unsatisfied {
            clause: "not_erased".into(),
            remedy: Some(Remedy::UnreachableFromHere),
        };
        assert_eq!(
            req(
                &mut s,
                "renote",
                OPERATOR,
                (&job, false),
                json!({"note": "again"})
            ),
            not_erased
        );
        created(&req(
            &mut s,
            "estimate",
            OPERATOR,
            (&job, false),
            json!({"hours": 3}),
        ));
        let w = s.snapshot().unwrap();
        let offers = crate::reads::availability(&w, OPERATOR, &job)
            .unwrap()
            .unwrap();
        let stamp = offers.iter().find(|o| o.transition == "stamp").unwrap();
        assert_eq!(stamp.verdict, Some(not_erased));
    }

    #[test]
    fn referrers_are_what_refers_to_an_object_its_parts_excepted() {
        let text = r#"
module: orders
categories: [open, closed]
types:
  Order:
    attributes:
      ref: { type: string }
      lines: { reference: "Line[]", opposite: order, aggregation: composite }
    states:
      OPEN: { category: open }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [ref] }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
    states:
      ACTIVE: { category: open }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order] }
  Note:
    attributes:
      about: { reference: Order }
    states:
      KEPT: { category: open }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [about] }
"#;
        let lib = Library::load(&[("orders.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let order = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"ref": "A"}),
        ));
        let other = created(&req(
            &mut s,
            "place",
            OPERATOR,
            ("Order", true),
            json!({"ref": "B"}),
        ));
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"order": &order}),
        ));
        let note = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"about": &order}),
        ));
        created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"about": &other}),
        ));
        let w = s.snapshot().unwrap();
        let referrers = Evaluator::new(&w, w.lib.type_("Order"), Some(&order))
            .eval(&crate::expr::parse("referrers").unwrap())
            .unwrap();
        assert_eq!(referrers, Value::Set(vec![Value::Object(note)]));
    }

    #[test]
    fn a_family_shares_its_base_s_members_scans_and_uniqueness() {
        let text = r#"
module: assets
categories: [live]
types:
  Asset:
    abstract: true
    attributes:
      key: { type: string, unique: true }
      name: { type: string }
    invariants:
      named: { expression: "length(name) > 0" }
  Laptop:
    extends: Asset
    attributes:
      owner: { type: string, optional: true }
    states:
      IN_USE: { category: live }
    transitions:
      receive: { kind: initial, to: IN_USE, required_inputs: [key, name] }
  Server:
    extends: Asset
    states:
      RACKED: { category: live }
    transitions:
      receive: { kind: initial, to: RACKED, required_inputs: [key, name] }
  Ticket:
    attributes:
      about: { reference: Asset }
    states:
      OPEN: { category: live }
    transitions:
      raise: { kind: initial, to: OPEN, required_inputs: [about] }
"#;
        let lib = Library::load(&[("assets.yaml".into(), text.into())]).unwrap();
        assert!(lib.is_a("Laptop", "Asset") && !lib.is_a("Asset", "Laptop"));
        let names: Vec<&str> = lib
            .type_("Laptop")
            .unwrap()
            .attributes
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(names, vec!["key", "name", "owner"]);
        let mut s = Store::sandbox(lib, 0).unwrap();
        let laptop = created(&req(
            &mut s,
            "receive",
            OPERATOR,
            ("Laptop", true),
            json!({"key": "IT-1", "name": "ThinkPad"}),
        ));
        // a sibling shares the base's uniqueness, and its invariant
        assert!(matches!(
            req(
                &mut s,
                "receive",
                OPERATOR,
                ("Server", true),
                json!({"key": "IT-1", "name": "db"})
            ),
            Verdict::InvariantViolated { .. }
        ));
        assert!(matches!(
            req(
                &mut s,
                "receive",
                OPERATOR,
                ("Server", true),
                json!({"key": "IT-2", "name": ""})
            ),
            Verdict::InvariantViolated { .. }
        ));
        created(&req(
            &mut s,
            "receive",
            OPERATOR,
            ("Server", true),
            json!({"key": "IT-2", "name": "db"}),
        ));
        // a reference to the base takes any of the family
        created(&req(
            &mut s,
            "raise",
            OPERATOR,
            ("Ticket", true),
            json!({"about": &laptop}),
        ));
        // and a scan of the base reads the family
        let w = s.snapshot().unwrap();
        let n = Evaluator::new(&w, None, None)
            .eval(&crate::expr::parse("count(a in Asset)").unwrap())
            .unwrap();
        assert_eq!(n, Value::Int(2));
    }

    /// A part is put into no finished whole by any route: an effect moving
    /// it and a creation from another whole's transition are refused
    /// `whole_open`, naming the whole (the audit's write path R-03); and a
    /// transition `only_via` names is taken through a call from those alone,
    /// refused `not_requestable` from any other (R-05).
    #[test]
    fn a_part_enters_no_finished_whole_and_only_via_holds_through_a_call() {
        let text = r#"
module: orders
categories: [open, closed]
types:
  Order:
    attributes:
      ref: { type: string }
      lines: { reference: "Line[]", opposite: order, aggregation: composite }
    states:
      OPEN: { category: open }
      CLOSED: { category: closed, final: true }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [ref] }
      close: { kind: external, from: [OPEN], to: CLOSED }
      add_line:
        kind: internal
        from: [OPEN]
        effect:
          - create: { type: Line, transition: add, inputs: { order: this } }
      add_line_to:
        kind: internal
        from: [OPEN]
        inputs: { other: { reference: Order } }
        effect:
          - create: { type: Line, transition: add, inputs: { order: inputs.other } }
      note_line:
        kind: internal
        from: [OPEN]
        inputs: { line: { reference: Line } }
        effect:
          - call: { target: inputs.line, transition: note }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
    states:
      ACTIVE: { category: open }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order], only_via: [Order.add_line, Order.add_line_to] }
      shift:
        kind: internal
        from: [ACTIVE]
        inputs: { to: { reference: Order } }
        effect:
          - assign: { location: order, expr: inputs.to }
      note: { kind: internal, from: [ACTIVE], only_via: [Order.add_line] }
"#;
        let lib = Library::load(&[("orders.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let place = |s: &mut Store, r: &str| {
            created(&req(
                s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"ref": r}),
            ))
        };
        let (open, closed) = (place(&mut s, "A"), place(&mut s, "B"));
        created(&req(
            &mut s,
            "add_line",
            OPERATOR,
            (&open, false),
            json!({}),
        ));
        created(&req(&mut s, "close", OPERATOR, (&closed, false), json!({})));
        let line = s.snapshot().unwrap().of_type("Line").unwrap()[0].id.clone();
        let whole_open = Verdict::Unsatisfied {
            clause: "whole_open".into(),
            remedy: Some(Remedy::SelfServiceable),
        };
        assert_eq!(
            req(
                &mut s,
                "shift",
                OPERATOR,
                (&line, false),
                json!({"to": closed})
            ),
            whole_open
        );
        // a creation's and a call's refusals are the step's, with the
        // transition's own verdict
        let refused_with = |v: Verdict| match v {
            Verdict::CallRefused { verdict, .. } => *verdict,
            other => other,
        };
        let created_into = req(
            &mut s,
            "add_line_to",
            OPERATOR,
            (&open, false),
            json!({"other": closed}),
        );
        assert_eq!(refused_with(created_into), whole_open);
        let called = req(
            &mut s,
            "note_line",
            OPERATOR,
            (&open, false),
            json!({"line": line}),
        );
        assert_eq!(
            refused_with(called),
            Verdict::NotRequestable {
                parents: vec!["Order.add_line".into()],
            }
        );
        let w = s.snapshot().unwrap();
        assert_eq!(w.of_type("Line").unwrap().len(), 1);
        assert_eq!(
            w.get(&line).unwrap().unwrap().attr("order"),
            Value::Object(open)
        );
    }

    /// An erasure whose reason is personal, leaving an invariant admitted,
    /// records the admission without it, since no erasure reaches an
    /// admission's reason (the audit's personal data S29).
    #[test]
    fn an_admission_keeps_no_personal_reason() {
        let text = "\nmodule: crm\ncategories: [live]\ntypes:\n  Person:\n    attributes:\n      name: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    invariants:\n      named: { expression: name is not null }\n    transitions:\n      join: { kind: initial, to: ON, required_inputs: [name] }\n      forget: { kind: erasure, inputs: { reason: { type: string, personal: true } } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let zed = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"name": "Zelda Zed"}),
        ));
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&zed, false),
            json!({"reason": "Requested by Zelda Zed on the phone"}),
        ));
        let reasons: Vec<String> = s
            .connection()
            .prepare("SELECT reason FROM of_admission")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(reasons, vec![crate::eval::PERSONAL.to_string()]);
    }

    /// A refused request's input its effect writes into a personal
    /// attribute is withheld from the attempt log, named and not kept, as
    /// one marked personal is (the audit's personal data S26).
    #[test]
    fn a_refused_input_personal_by_its_effect_is_withheld() {
        let text = "\nmodule: crm\ncategories: [live]\ntypes:\n  Person:\n    attributes:\n      nicknames: { type: \"string[]\", optional: true, personal: true }\n      open: { type: bool, optional: true }\n    states:\n      ON: { category: live }\n    conditions:\n      shut: { expression: open is null, remedy: unreachable_from_here }\n    transitions:\n      join: { kind: initial, to: ON }\n      nick:\n        kind: internal\n        from: [ON]\n        inputs: { m: { type: string } }\n        guards: { shut: deny }\n        effect:\n          - add: { location: nicknames, expr: inputs.m }\n      unlock: { kind: internal, from: [ON], required_inputs: [open] }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(&mut s, "join", OPERATOR, ("Person", true), json!({})));
        created(&req(
            &mut s,
            "unlock",
            OPERATOR,
            (&ana, false),
            json!({"open": true}),
        ));
        let refused = req(
            &mut s,
            "nick",
            OPERATOR,
            (&ana, false),
            json!({"m": "Allison"}),
        );
        assert!(
            matches!(refused, Verdict::Unsatisfied { .. }),
            "{refused:?}"
        );
        let w = s.snapshot().unwrap();
        let row = w
            .attempts()
            .unwrap()
            .iter()
            .find(|a| a.transition.as_deref() == Some("nick"))
            .unwrap();
        assert_eq!(row.withheld, vec!["m".to_string()]);
        assert!(
            !row.request_values.to_string().contains("Allison"),
            "{}",
            row.request_values
        );
    }

    /// A clearable input given null on an erased object's personal attribute
    /// writes absence, as a `clear` does, so `not_erased` passes it, while a
    /// value is refused (D723).
    #[test]
    fn a_clearing_null_on_an_erased_object_writes_absence_and_passes() {
        let text = "\nmodule: crm\ncategories: [live]\ntypes:\n  Person:\n    attributes:\n      nickname: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      join: { kind: initial, to: ON, optional_inputs: [nickname] }\n      rename: { kind: internal, from: [ON], optional_inputs: [nickname], clearable_inputs: [nickname] }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"nickname": "Annie"}),
        ));
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        // a value is refused, and a null, which clears, applies (D723)
        assert_eq!(
            req(
                &mut s,
                "rename",
                OPERATOR,
                (&ana, false),
                json!({"nickname": "Ann"})
            ),
            Verdict::Unsatisfied {
                clause: "not_erased".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            }
        );
        created(&req(
            &mut s,
            "rename",
            OPERATOR,
            (&ana, false),
            json!({"nickname": null}),
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.get(&ana).unwrap().unwrap().attr("nickname"),
            Value::Absent
        );
    }

    /// What was erased stays erased through a loop too: a step nested in a
    /// `foreach` writing an erased object's personal attribute is refused
    /// `not_erased` (the audit's write path R-02).
    #[test]
    fn a_loop_writes_no_erased_value_again() {
        let text = "\nmodule: crm\ncategories: [live]\ntypes:\n  Person:\n    attributes:\n      phones: { type: \"string[]\", optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      join: { kind: initial, to: ON }\n      add_phones:\n        kind: internal\n        from: [ON]\n        inputs: { numbers: { type: \"string[]\" } }\n        effect:\n          - foreach:\n              item: n\n              array: inputs.numbers\n              limit: 5\n              steps:\n                - add: { location: phones, expr: n }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(&mut s, "join", OPERATOR, ("Person", true), json!({})));
        created(&req(
            &mut s,
            "add_phones",
            OPERATOR,
            (&ana, false),
            json!({"numbers": ["555-0100"]}),
        ));
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(
            req(
                &mut s,
                "add_phones",
                OPERATOR,
                (&ana, false),
                json!({"numbers": ["555-0199"]})
            ),
            Verdict::Unsatisfied {
                clause: "not_erased".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            }
        );
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.get(&ana).unwrap().unwrap().attr("phones"),
            Value::Set(Vec::new())
        );
    }

    /// An object erased before still gets a `redact` event when a later
    /// erasure redacts an input in its history, naming the input (the
    /// audit's write path A-03).
    #[test]
    fn an_erased_caller_records_what_a_later_erasure_redacts() {
        let text = "\nmodule: crm\ncategories: [live]\ntypes:\n  Customer:\n    attributes:\n      name: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      join: { kind: initial, to: ON, optional_inputs: [name] }\n      add_contact:\n        kind: internal\n        from: [ON]\n        inputs: { phone: { type: string } }\n        effect:\n          - create: { type: Contact, transition: make, inputs: { phone: inputs.phone } }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n  Contact:\n    attributes:\n      phone: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [phone] }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let customer = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Customer", true),
            json!({"name": "Ana"}),
        ));
        created(&req(
            &mut s,
            "add_contact",
            OPERATOR,
            (&customer, false),
            json!({"phone": "555-0100"}),
        ));
        let contact = s
            .snapshot()
            .unwrap()
            .of_type("Contact")
            .unwrap()
            .first()
            .map(|c| c.id.clone())
            .unwrap();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&customer, false),
            json!({"reason": "asked"}),
        ));
        let before = s.history(&customer).unwrap().len();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&contact, false),
            json!({"reason": "asked"}),
        ));
        let history = s.history(&customer).unwrap();
        assert_eq!(history.len(), before + 1);
        let last = history.last().unwrap();
        assert_eq!(
            (
                last.transition.as_str(),
                last.source.as_str(),
                last.payload.clone()
            ),
            ("redact", "erased", json!({"redacted": ["phone"]}))
        );
        assert!(
            history
                .iter()
                .all(|e| e.payload["inputs"]["phone"] != json!("555-0100"))
        );
    }

    /// A type named beside a proposal's or a change's id holds it as it
    /// holds a declared type's object, refused `not_found` outside the
    /// family (the audit's write path R-01); and a proposal of a change's or
    /// a proposal's transition is refused `not_proposable` (R-06).
    #[test]
    fn a_proposal_and_a_change_are_held_to_the_type_named_beside_them() {
        let text = JOBS.replace(
            "      annotate: { kind: internal, from: [OPEN], required_inputs: [note] }",
            "      annotate: { kind: internal, from: [OPEN], required_inputs: [note], proposable: true }",
        );
        let lib = Library::load(&[("jobs.yaml".into(), text.clone())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ask = |xn: &str, id: &str, type_: Option<&str>, propose: bool, inputs: Json| Request {
            transition: xn.into(),
            actor: OPERATOR.into(),
            object_id: Some(id.into()),
            type_: type_.map(str::to_string),
            inputs: inputs
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect(),
            occurred_at: None,
            propose,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let proposal = created(
            &request(
                &mut s,
                &ask("annotate", &job, None, true, json!({"note": "x"})),
            )
            .unwrap()
            .unwrap(),
        );
        let change = created(&req(
            &mut s,
            "draft",
            OPERATOR,
            (DECLARATION_CHANGE, true),
            json!({"source": {"jobs": text}, "source_ref": "git:jobs@1"}),
        ));
        let mut decided = |xn: &str, id: &str, type_: Option<&str>, propose: bool| {
            request(&mut s, &ask(xn, id, type_, propose, json!({})))
                .unwrap()
                .unwrap()
        };
        assert_eq!(
            decided("approve", &proposal, Some("Job"), false),
            Verdict::NotFound
        );
        assert_eq!(
            decided("withdraw", &change, Some("Job"), false),
            Verdict::NotFound
        );
        assert_eq!(
            decided("approve", &proposal, None, true),
            Verdict::NotProposable
        );
        assert_eq!(
            decided("withdraw", &change, None, true),
            Verdict::NotProposable
        );
        assert!(matches!(
            decided("approve", &proposal, Some(PROPOSAL), false),
            Verdict::Satisfied { .. }
        ));
        assert!(matches!(
            decided("withdraw", &change, Some(DECLARATION_CHANGE), false),
            Verdict::Satisfied { .. }
        ));
    }

    #[test]
    fn an_invariant_scans_every_other_object() {
        const ROOMS: &str = r#"
module: rooms
categories: [live, closed]
types:
  Room:
    attributes:
      name: { type: string }
    states:
      OPEN: { category: live }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [name] }
  Booking:
    attributes:
      room: { reference: Room }
      start: { type: timestamp, indexed: true }
      end: { type: timestamp, indexed: true }
    states:
      BOOKED: { category: live }
      CANCELLED: { category: closed, final: true }
    invariants:
      no_overlap:
        expression: >-
          none(b in Booking where b.room == room and b.start < end and b.end > start
               and b.state.category != closed and state.category != closed)
    transitions:
      book: { kind: initial, to: BOOKED, required_inputs: [room, start, end] }
      move: { kind: internal, from: [BOOKED], required_inputs: [start, end] }
      cancel: { kind: external, from: [BOOKED], to: CANCELLED }
"#;
        let lib = Library::load(&[("rooms.yaml".into(), ROOMS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let room = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Room", true),
            json!({"name": "A"}),
        ));
        let at = |h: u32, m: u32| format!("2026-11-02T{h:02}:{m:02}:00Z");
        let span =
            |a: (u32, u32), b: (u32, u32)| json!({"start": at(a.0, a.1), "end": at(b.0, b.1)});
        let book = |s: &mut Store, a, b| {
            let mut inputs = span(a, b);
            inputs["room"] = json!(room);
            req(s, "book", OPERATOR, ("Booking", true), inputs)
        };
        let refused_naming = |s: &mut Store, r: &Request| match request_told(s, r).unwrap().unwrap()
        {
            (Verdict::InvariantViolated { .. }, told) => told.objects,
            (other, _) => panic!("{other:?}"),
        };
        // the first booking holds: it overlaps itself, which the scan of
        // every other booking leaves out (ADR-0061 decision 1, D696)
        let first = created(&book(&mut s, (10, 0), (12, 0)));
        // an overlap, an enclosure, refused naming the booking it overlaps,
        // what the scan selects, and nothing its where reads, the room
        // (DESIGN.md §5.5, D697)
        for (a, b) in [((11, 0), (13, 0)), ((9, 0), (14, 0))] {
            let mut inputs = span(a, b);
            inputs["room"] = json!(room);
            let r = Request {
                transition: "book".into(),
                actor: OPERATOR.into(),
                object_id: None,
                type_: Some("Booking".into()),
                inputs: inputs.as_object().cloned().unwrap().into_iter().collect(),
                occurred_at: None,
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            assert_eq!(refused_naming(&mut s, &r), vec![first.clone()]);
        }
        // touching ends do not overlap
        let next = created(&book(&mut s, (12, 0), (14, 0)));
        // moved, a booking is judged against the others alone: within its
        // own span it holds, and into the first's it is refused, the
        // invariant failing on each of the two
        created(&req(
            &mut s,
            "move",
            OPERATOR,
            (&next, false),
            span((12, 30), (14, 0)),
        ));
        let r = Request {
            transition: "move".into(),
            actor: OPERATOR.into(),
            object_id: Some(next.clone()),
            type_: None,
            inputs: span((11, 30), (14, 0))
                .as_object()
                .cloned()
                .unwrap()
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
        let Verdict::InvariantViolated { failures, .. } = request(&mut s, &r).unwrap().unwrap()
        else {
            panic!("the move into the first's span applied")
        };
        let mut on: Vec<Option<String>> = failures.iter().map(|f| f.object_id.clone()).collect();
        on.sort();
        assert_eq!(on, vec![Some(first.clone()), Some(next.clone())]);
        // a cancelled booking holds the room no longer
        created(&req(&mut s, "cancel", OPERATOR, (&first, false), json!({})));
        created(&book(&mut s, (10, 0), (12, 0)));
    }

    #[test]
    fn an_erasure_on_postgresql_vacuums_once_no_older_snapshot_holds_it() {
        let config = std::env::var(crate::store::SANDBOX_POSTGRES).unwrap_or_default();
        if config.trim().is_empty() {
            eprintln!("skipped on SQLite: PostgreSQL's vacuum after an erasure");
            return;
        }
        const NOTES: &str = r#"
module: notes
categories: [live]
types:
  Person:
    attributes:
      note: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, optional_inputs: [note] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("notes.yaml".into(), NOTES.into())]).unwrap();
        let db = OwnDatabase::new(&config, "vacuum_held");
        let mut s = Store::sandbox_in(lib, 0, Some(&db.config)).unwrap();
        for n in 0..20 {
            created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("Person", true),
                json!({"note": format!("note {n:02}")}),
            ));
        }
        let ann = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"note": "a secret"}),
        ));
        // the planner's samples of the notes, the secret among them, as
        // autoanalyze takes them (personal data on PostgreSQL 3)
        let sampled = |s: &Store| -> i64 {
            s.connection()
                .query_row(
                    "SELECT count(*) FROM pg_stats WHERE schemaname = current_schema() \
                     AND (histogram_bounds::text LIKE '%a secret%' OR most_common_vals::text LIKE '%a secret%')",
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        s.connection().execute_batch("ANALYZE t_person").unwrap();
        assert_eq!(
            sampled(&s),
            1,
            "the secret in the samples before the erasure"
        );
        // a read open before the erasure can still see what it rewrites, so
        // the vacuum stays due while it is open (ADR-0213 decision 8)
        let other = crate::db::Connection::postgres(&db.config).unwrap();
        other
            .execute_batch("BEGIN ISOLATION LEVEL REPEATABLE READ; SELECT 1")
            .unwrap();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ann, false),
            json!({"reason": "asked"}),
        ));
        assert!(
            s.checkpoint_due(),
            "a snapshot older than the erasure keeps its vacuum due"
        );
        // ended, it holds nothing, and the next write's retry clears it
        other.execute_batch("COMMIT").unwrap();
        drop(other);
        let mut done = false;
        for _ in 0..100 {
            if s.after_erasure(false).unwrap() {
                done = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(done && !s.checkpoint_due(), "the vacuum stayed due");
        let vacuumed: i64 = s
            .connection()
            .query_row(
                "SELECT count(*) FROM pg_stat_user_tables WHERE schemaname = current_schema() \
                 AND relname = 'of_event' AND last_vacuum IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(vacuumed, 1, "the log's table was not vacuumed");
        assert_eq!(
            sampled(&s),
            0,
            "the erased secret still in the planner's samples"
        );
    }

    /// An erasure on PostgreSQL leaves no byte of the value it erased in
    /// the store's files once the daily housekeeping has written every table
    /// anew, its indexes and the planner's samples with it: a vacuum frees
    /// the space old versions held without zeroing it, and copies were found
    /// there after every erasure probed (ADR-0213 decision 8, personal data
    /// on PostgreSQL 1). A value kept, read the same way, shows the files are
    /// read; the files are read through the server, as its superuser.
    #[test]
    fn an_erasure_on_postgresql_leaves_no_byte_once_the_housekeeping_has_run() {
        let config = std::env::var(crate::store::SANDBOX_POSTGRES).unwrap_or_default();
        if config.trim().is_empty() {
            eprintln!("skipped on SQLite: PostgreSQL's files after an erasure");
            return;
        }
        const STAFF: &str = "module: staff\ncategories: [live, closed]\ntypes:\n  Employee:\n    description: A person.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n      name: { type: string, personal: true, optional: true }\n      desk: { type: string, optional: true }\n    states:\n      ACTIVE: { category: live, description: Here. }\n      LEFT: { category: closed, final: true, description: Gone. }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [name, desk] }\n      rename: { kind: external, from: ACTIVE, to: ACTIVE, optional_inputs: [name] }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let lib = Library::load(&[("staff.yaml".into(), STAFF.into())]).unwrap();
        let db = OwnDatabase::new(&config, "vacuum_files");
        let mut s = Store::sandbox_in(lib, 0, Some(&db.config)).unwrap();
        for n in 0..20 {
            created(&req(
                &mut s,
                "join",
                OPERATOR,
                ("Employee", true),
                json!({"login": format!("e{n}"), "name": format!("someone {n:02}")}),
            ));
        }
        let ann = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Employee", true),
            json!({"login": "ann", "name": "zz-erased-7f3a", "desk": "zz-kept-7f3a"}),
        ));
        // a version of her row per write, each holding the name
        for _ in 0..3 {
            req(
                &mut s,
                "rename",
                OPERATOR,
                (&ann, false),
                json!({"name": "zz-erased-7f3a"}),
            );
        }
        s.connection().execute_batch("ANALYZE").unwrap();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ann, false),
            json!({"reason": "asked"}),
        ));
        for _ in 0..100 {
            if s.after_erasure(false).unwrap() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let (names, through) = s.indexes_to_rebuild(OPERATOR).unwrap().unwrap();
        assert!(
            names.len() > 1,
            "the housekeeping finds the erasure: {names:?}"
        );
        for n in &names {
            s.rebuild_index(n).unwrap();
        }
        s.indexes_rebuilt(through).unwrap();
        let files_holding = |s: &Store, text: &str| -> i64 {
            s.connection().execute_batch("CHECKPOINT").unwrap();
            s.connection()
                .query_row(
                    "WITH mine AS (SELECT oid, reltoastrelid FROM pg_class \
                       WHERE relnamespace = current_schema()::regnamespace AND relkind IN ('r', 'i')), \
                     rels AS (SELECT oid FROM mine \
                       UNION SELECT reltoastrelid FROM mine WHERE reltoastrelid <> 0 \
                       UNION SELECT i.indexrelid FROM pg_index i JOIN mine m ON i.indrelid = m.reltoastrelid \
                       UNION SELECT 'pg_catalog.pg_statistic'::regclass::oid) \
                     SELECT count(*) FROM rels WHERE pg_relation_filepath(oid) IS NOT NULL \
                       AND position(convert_to(?1, 'UTF8') IN pg_read_binary_file(pg_relation_filepath(oid))) > 0",
                    crate::db::params![text],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert!(
            files_holding(&s, "zz-kept-7f3a") > 0,
            "the files are not read: a kept value not found"
        );
        assert_eq!(
            files_holding(&s, "zz-erased-7f3a"),
            0,
            "an erased value left in the store's files"
        );
    }

    /// An erasure's vacuum due when its service stops is run when the store
    /// is opened next: marked in the erasure's own transaction, where it was
    /// held in memory alone and a killed service left the erased rows' old
    /// versions with no end (durability on PostgreSQL 5).
    #[test]
    fn an_erasures_vacuum_due_at_a_stop_runs_when_the_store_is_opened_next() {
        let base = std::env::var(crate::store::SANDBOX_POSTGRES).unwrap_or_default();
        if base.trim().is_empty() {
            eprintln!("skipped on SQLite: PostgreSQL's vacuum after an erasure");
            return;
        }
        const STAFF: &str = "module: staff\ncategories: [live, closed]\ntypes:\n  Employee:\n    description: A person.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n      name: { type: string, personal: true, optional: true }\n    states:\n      ACTIVE: { category: live, description: Here. }\n      LEFT: { category: closed, final: true, description: Gone. }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [name] }\n      leave: { kind: external, from: ACTIVE, to: LEFT }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let db = OwnDatabase::new(&base, "vacuum_due");
        let config = crate::db::PgConfig::parse(&db.config, None).unwrap();
        let marked = |s: &Store| -> Option<i64> {
            s.connection()
                .query_row(
                    "SELECT value FROM of_counter WHERE name = 'vacuum_due'",
                    [],
                    |r| r.get(0),
                )
                .map_or_else(
                    |e| if e.is_no_rows() { Ok(None) } else { Err(e) },
                    |v| Ok(Some(v)),
                )
                .unwrap()
        };
        {
            let mut s = Store::open_postgres(&config, 1_767_225_600, true).unwrap();
            let change = created(&req(
                &mut s,
                "draft",
                OPERATOR,
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"staff": STAFF}, "source_ref": "test:staff"}),
            ));
            let submitted = req(&mut s, "submit", OPERATOR, (&change, false), json!({}));
            let Verdict::Satisfied { version, .. } = submitted else {
                panic!("the change not submitted: {submitted:?}")
            };
            assert!(matches!(
                s.publish(OPERATOR, &change, version).unwrap().unwrap().0,
                Verdict::Satisfied { .. }
            ));
            let ann = created(&req(
                &mut s,
                "join",
                OPERATOR,
                ("Employee", true),
                json!({"login": "ann", "name": "a secret"}),
            ));
            let other = crate::db::Connection::postgres(&db.config).unwrap();
            other
                .execute_batch("BEGIN ISOLATION LEVEL REPEATABLE READ; SELECT 1")
                .unwrap();
            created(&req(
                &mut s,
                "forget",
                OPERATOR,
                (&ann, false),
                json!({"reason": "asked"}),
            ));
            assert!(s.checkpoint_due(), "held by the older read");
            assert_eq!(
                marked(&s),
                Some(1),
                "the vacuum due, marked with the erasure"
            );
            // the service stopped before its vacuum ran
            drop(s);
            other.execute_batch("COMMIT").unwrap();
        }
        let mut s = Store::open_postgres(&config, 0, false).unwrap();
        for _ in 0..100 {
            if s.after_erasure(false).unwrap() && marked(&s) == Some(0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(marked(&s), Some(0), "the vacuum due at the stop never ran");
    }

    /// A group whose rollback fails keeps none of its requests, and no
    /// request after it runs in the transaction it left open, since on
    /// PostgreSQL its begin would only warn and its commit would commit the
    /// group's writes with its own (ADR-0208 decision 4, PRD F2): the
    /// store's connection is given up, the next request refused, and the
    /// store opened again holds only what was committed before the group,
    /// on both backends.
    #[test]
    fn a_group_whose_rollback_fails_keeps_none_of_it() {
        // the module the vacuum's tests publish
        const STAFF: &str = "module: staff\ncategories: [live, closed]\ntypes:\n  Employee:\n    description: A person.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n      name: { type: string, personal: true, optional: true }\n    states:\n      ACTIVE: { category: live, description: Here. }\n      LEFT: { category: closed, final: true, description: Gone. }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [name] }\n      leave: { kind: external, from: ACTIVE, to: LEFT }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let base = std::env::var(crate::store::SANDBOX_POSTGRES).unwrap_or_default();
        let dir =
            std::env::temp_dir().join(format!("objectflow-group-rollback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.sqlite");
        let db = (!base.trim().is_empty()).then(|| OwnDatabase::new(&base, "group_rollback"));
        let open = |create: bool| -> Store {
            match &db {
                Some(db) => Store::open_postgres(
                    &crate::db::PgConfig::parse(&db.config, None).unwrap(),
                    1_767_225_600,
                    create,
                )
                .unwrap(),
                None => Store::open(&path, 1_767_225_600).unwrap(),
            }
        };
        let employees = |s: &Store| -> i64 {
            s.connection()
                .query_row("SELECT count(*) FROM t_employee", [], |r| r.get(0))
                .unwrap()
        };
        let join = |login: &str| Request {
            transition: "join".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Employee".into()),
            inputs: [("login".to_string(), json!(login))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        {
            let mut s = open(true);
            let change = created(&req(
                &mut s,
                "draft",
                OPERATOR,
                (crate::model::DECLARATION_CHANGE, true),
                json!({"source": {"staff": STAFF}, "source_ref": "test:staff"}),
            ));
            let submitted = req(&mut s, "submit", OPERATOR, (&change, false), json!({}));
            let Verdict::Satisfied { version, .. } = submitted else {
                panic!("the change not submitted: {submitted:?}")
            };
            assert!(matches!(
                s.publish(OPERATOR, &change, version).unwrap().unwrap().0,
                Verdict::Satisfied { .. }
            ));
            created(&request(&mut s, &join("ann")).unwrap().unwrap());
            assert_eq!(employees(&s), 1);
            // a group of two applied, then its rollback made to fail
            s.begin_group().unwrap();
            created(&request(&mut s, &join("bob")).unwrap().unwrap());
            created(&request(&mut s, &join("cy")).unwrap().unwrap());
            crate::db::fail_rollbacks(1);
            s.abort_group();
            crate::db::fail_rollbacks(0);
            assert!(
                s.connection_lost(),
                "the connection kept after its rollback failed"
            );
            // the next request refused, never run in the transaction left open
            let after = request(&mut s, &join("dee")).unwrap_err();
            assert!(after.0.contains("given up"), "{after}");
        }
        let s = open(false);
        assert_eq!(
            employees(&s),
            1,
            "a request of the group, or one after it, was kept"
        );
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every row of every table a store keeps, as text and sorted, but the
    /// attempt log and its counts, the sequences and the counters, which a
    /// refused batch writes past its rollback (ADR-0228 decision 6): what a
    /// refused batch leaves as it was, row for row.
    fn rows(s: &Store) -> BTreeMap<String, Vec<String>> {
        rows_but(
            s,
            &[
                "of_attempt",
                "of_attempt_rollup",
                "of_sequence",
                "of_counter",
            ],
        )
    }

    /// Every row of every table but those skipped.
    fn rows_but(s: &Store, skipped: &[&str]) -> BTreeMap<String, Vec<String>> {
        use crate::db::ValueRef;
        let c = s.connection();
        let tables: Vec<String> = c
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut out = BTreeMap::new();
        for table in tables {
            if skipped.contains(&table.as_str()) {
                continue;
            }
            let mut st = c.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
            let n = st.column_count();
            let mut held: Vec<String> = st
                .query_map([], |r| {
                    (0..n)
                        .map(|i| {
                            r.get_ref(i).map(|v| match v {
                                ValueRef::Null => "null".to_string(),
                                ValueRef::Integer(x) => x.to_string(),
                                ValueRef::Real(x) => x.to_string(),
                                ValueRef::Text(x) => x.to_string(),
                                ValueRef::Blob(x) => format!("{x:?}"),
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map(|v| v.join("|"))
                })
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            held.sort();
            out.insert(table, held);
        }
        out
    }

    fn counter(s: &Store, name: &str) -> i64 {
        s.connection()
            .query_row(
                "SELECT value FROM of_counter WHERE name = ?1",
                crate::db::params![name],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn attempts(s: &Store) -> Vec<(Option<String>, String, Option<String>)> {
        s.connection()
            .prepare("SELECT transition, verdict, object_id FROM of_attempt ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn open(cap: i64) -> Request {
        Request {
            transition: "open".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Order".into()),
            inputs: [("cap".to_string(), json!(cap))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        }
    }

    /// A batch applies whole, in order, each request recorded as if sent
    /// alone, in a transaction of its own (ADR-0228 decisions 5 to 7).
    #[test]
    fn a_batch_applies_whole_each_request_as_if_sent_alone() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let reqs = vec![open(1), open(2), open(3)];
        let Batched::Applied(applied) = batch(&mut s, &reqs, None).unwrap().unwrap() else {
            panic!("the batch was refused")
        };
        assert_eq!(applied.len(), 3);
        let mut txns = BTreeSet::new();
        for (i, (v, _)) in applied.iter().enumerate() {
            let Verdict::Satisfied {
                object_id, events, ..
            } = v
            else {
                panic!("request {i}: {v:?}")
            };
            let o = s
                .snapshot()
                .unwrap()
                .get(object_id)
                .unwrap()
                .unwrap()
                .clone();
            assert_eq!(
                o.attrs.get("cap"),
                Some(&Value::Int(i as i64 + 1)),
                "request {i}"
            );
            for p in events {
                txns.insert(
                    s.connection()
                        .query_row(
                            "SELECT txn FROM of_event WHERE position = ?1",
                            crate::db::params![p],
                            |r| r.get::<_, i64>(0),
                        )
                        .unwrap(),
                );
            }
        }
        assert_eq!(txns.len(), 3, "the requests shared a transaction number");
        assert!(
            attempts(&s).is_empty(),
            "an attempt row for a batch applied"
        );
    }

    /// A refusal at any position of a batch leaves every object, event,
    /// interval and every other row of the store as it was, row for row; the
    /// refused request is a row of the attempt log, and every number the
    /// batch drew, the refused request's too, stays drawn, so the next
    /// order takes the number after them (ADR-0228 decisions 5 and 6, PRD
    /// F2, `flow-format.md` §4.12).
    #[test]
    fn a_batch_refused_at_any_position_leaves_the_store_as_it_was() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let next = |s: &Store| -> i64 {
            s.connection()
                .query_row(
                    "SELECT next_value FROM of_sequence WHERE name = 'order_number'",
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        for k in 0..4 {
            let before = rows(&s);
            let (position, object) = (counter(&s, "position"), counter(&s, "object"));
            let (logged, drawn) = (attempts(&s).len(), next(&s));
            let reqs: Vec<Request> = (0..4).map(|i| open(if i == k { 9 } else { 1 })).collect();
            let Batched::Refused { index, answer } = batch(&mut s, &reqs, None).unwrap().unwrap()
            else {
                panic!("refused at {k}: applied")
            };
            assert_eq!(index, k);
            assert!(
                matches!(*answer, Ok((Verdict::InvariantViolated { .. }, _))),
                "refused at {k}: {answer:?}"
            );
            assert_eq!(rows(&s), before, "refused at {k}: a row changed");
            assert_eq!(counter(&s, "position"), position, "refused at {k}");
            assert_eq!(counter(&s, "object"), object, "refused at {k}");
            let logged_now = attempts(&s);
            assert_eq!(
                logged_now.len(),
                logged + 1,
                "refused at {k}: its attempt row"
            );
            assert_eq!(
                logged_now.last().unwrap(),
                &(Some("open".into()), "invariant_violated".into(), None)
            );
            assert_eq!(
                next(&s),
                drawn + k as i64 + 1,
                "refused at {k}: a number drawn reused"
            );
        }
        let after = next(&s);
        let made = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let o = s.snapshot().unwrap().get(&made).unwrap().unwrap().clone();
        assert_eq!(
            o.attrs.get("number"),
            Some(&Value::Text(format!("ORD-{after:04}"))),
            "the next order reused a number a refused batch drew"
        );
    }

    /// A batch's request is judged against the state the ones before it
    /// left: two creations of one login, each passing alone, refuse the
    /// second, and the first is not kept either (ADR-0228 decision 5).
    #[test]
    fn a_batch_judges_each_request_against_the_ones_before_it() {
        let mut s = store();
        let add = |login: &str| Request {
            transition: "add".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("User".into()),
            inputs: [("login".to_string(), json!(login))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let before = rows(&s);
        let Batched::Refused { index, .. } = batch(&mut s, &[add("ann"), add("ann")], None)
            .unwrap()
            .unwrap()
        else {
            panic!("two users of one login applied")
        };
        assert_eq!(index, 1);
        assert_eq!(rows(&s), before, "the first user was kept");
        assert!(matches!(
            batch(&mut s, &[add("ann"), add("bob")], None)
                .unwrap()
                .unwrap(),
            Batched::Applied(_)
        ));
    }

    /// A batch holding no request, more than its bound, or a request whose
    /// outcome cannot be decided inside its transaction is refused before
    /// any runs, nothing written (ADR-0228 decisions 9 and 10).
    #[test]
    fn a_batch_holding_what_it_cannot_is_refused_before_any_runs() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let before = rows(&s);
        assert_eq!(batch(&mut s, &[], None).unwrap(), Err(BatchFault::Empty));
        let many: Vec<Request> = (0..=BATCH_MOST).map(|_| open(1)).collect();
        assert_eq!(
            batch(&mut s, &many, None).unwrap(),
            Err(BatchFault::OverLimit { most: BATCH_MOST })
        );
        let proposed = Request {
            propose: true,
            ..open(1)
        };
        let keyed = Request {
            idempotency_key: Some("k".into()),
            ..open(1)
        };
        let drafted = Request {
            transition: "draft".into(),
            type_: Some(crate::model::DECLARATION_CHANGE.into()),
            inputs: BTreeMap::new(),
            ..open(1)
        };
        for (n, held) in [proposed, keyed, drafted].into_iter().enumerate() {
            assert!(
                matches!(
                    batch(&mut s, &[open(1), held], None).unwrap(),
                    Err(BatchFault::Held { index: 1, .. })
                ),
                "case {n}"
            );
        }
        assert_eq!(rows(&s), before, "a batch refused before it ran wrote");
        assert!(attempts(&s).is_empty());
    }

    /// A request of a batch that would consult an evaluator, which cannot be
    /// asked mid-batch, refuses the batch, nothing of it applied (ADR-0228
    /// decision 10).
    #[test]
    fn a_batch_reaching_an_evaluator_applies_none_of_it() {
        let text = "\nmodule: crm\ncategories: [live]\nevaluators:\n  crm:\n    functions:\n      known: { arguments: { email: { type: string } } }\ntypes:\n  Customer:\n    attributes:\n      email: { type: string, personal: true }\n    states:\n      ON: { category: live }\n    conditions:\n      known: { expression: crm.known(email), remedy: dependent }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [email] }\n      check: { kind: internal, from: [ON], guards: { known: deny } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let c = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Customer", true),
            json!({"email": "a@example.com"}),
        ));
        let make = Request {
            transition: "make".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Customer".into()),
            inputs: [("email".to_string(), json!("b@example.com"))]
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
        let check = Request {
            transition: "check".into(),
            object_id: Some(c),
            type_: None,
            inputs: BTreeMap::new(),
            ..make.clone()
        };
        let before = rows(&s);
        let Batched::Refused { index, answer } =
            batch(&mut s, &[make, check], None).unwrap().unwrap()
        else {
            panic!("a batch asked an evaluator mid-batch")
        };
        assert_eq!(index, 1);
        assert!(
            matches!(*answer, Err(NoVerdict::NotRun(NotRun::Unanswered(_)))),
            "{answer:?}"
        );
        assert_eq!(rows(&s), before, "the customer the batch made was kept");
    }

    /// A batch of the bound's requests applies, and one more is refused
    /// before any runs (ADR-0228 decision 9).
    #[test]
    fn a_batch_at_its_bound_applies() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let most: Vec<Request> = (0..BATCH_MOST).map(|_| open(1)).collect();
        let Batched::Applied(applied) = batch(&mut s, &most, None).unwrap().unwrap() else {
            panic!("a batch at its bound was refused")
        };
        assert_eq!(applied.len(), BATCH_MOST);
    }

    /// A refused batch's attempt row names no object an earlier request of
    /// it made, which the rollback left unmade and a later object takes the
    /// id of (ADR-0228 decision 6, D581).
    #[test]
    fn a_refused_batch_names_no_object_its_rollback_left_unmade() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let made = format!("order-{}", counter(&s, "object") + 1);
        let on_it = Request {
            transition: "close".into(),
            object_id: Some(made.clone()),
            type_: None,
            inputs: BTreeMap::new(),
            ..open(1)
        };
        let Batched::Refused { index, answer } =
            batch(&mut s, &[open(1), on_it], None).unwrap().unwrap()
        else {
            panic!("an unknown transition applied")
        };
        assert_eq!(index, 1);
        assert!(
            matches!(*answer, Ok((Verdict::UnknownTransition { .. }, _))),
            "{answer:?}"
        );
        assert!(s.snapshot().unwrap().get(&made).unwrap().is_none());
        assert_eq!(
            attempts(&s).last().unwrap(),
            &(Some("close".into()), "unknown_transition".into(), None),
            "the attempt named an object never made"
        );
        // the id goes to the next object, as the row would have misnamed it
        assert_eq!(
            created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({}))),
            made
        );
    }

    /// Every id the last attempt row names in a field the store derives: its
    /// object, each object its read set read, each scan's matches, and a
    /// refused call's target.
    fn row_names(s: &Store) -> BTreeSet<String> {
        let (object, reads, call): (Option<String>, Option<String>, Option<String>) = s
            .connection()
            .query_row(
                "SELECT object_id, reads, call FROM of_attempt ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        let parse = |t: Option<String>| t.map_or(Json::Null, |t| serde_json::from_str(&t).unwrap());
        let (reads, call) = (parse(reads), parse(call));
        let mut out: BTreeSet<String> = object.into_iter().collect();
        if let Some(read) = reads["objects"].as_object() {
            out.extend(read.keys().cloned());
        }
        for by_type in reads["scans"]
            .as_object()
            .into_iter()
            .flat_map(|s| s.values())
        {
            for matched in by_type.as_object().into_iter().flat_map(|t| t.values()) {
                out.extend(
                    matched
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Json::as_str)
                        .map(str::to_string),
                );
            }
        }
        out.extend(call["object"].as_str().map(str::to_string));
        out
    }

    /// A creation its own invariant refuses reads its would-be object, whose
    /// id the next object takes; its attempt row names it nowhere, read set
    /// among them (ADR-0181 decision 2, D581).
    #[test]
    fn a_refused_creations_row_reads_no_object_it_left_unmade() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let first = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let would_be = format!("order-{}", counter(&s, "object") + 1);
        let v = req(&mut s, "open", OPERATOR, ("Order", true), json!({"cap": 9}));
        assert!(matches!(v, Verdict::InvariantViolated { .. }), "{v:?}");
        let named = row_names(&s);
        assert!(
            !named.contains(&would_be),
            "the row names {would_be}: {named:?}"
        );
        let world = s.snapshot().unwrap();
        for id in &named {
            assert!(world.get(id).unwrap().is_some(), "the row names {id}");
        }
        drop(world);
        assert_ne!(first, would_be);
        assert_eq!(
            created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({}))),
            would_be
        );
    }

    /// A batch refused at a request whose rule read an object an earlier
    /// request made, a scan's match and an object read, names neither in its
    /// row, nor the refused request's own would-be object (ADR-0181 decision
    /// 2, ADR-0228 decision 6).
    #[test]
    fn a_refused_batchs_row_reads_no_object_its_rollback_left_unmade() {
        let mut s = store();
        let add = |login: &str| Request {
            transition: "add".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("User".into()),
            inputs: [("login".to_string(), json!(login))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let kept = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "bob"}),
        ));
        let next = counter(&s, "object");
        let unmade = [format!("user-{}", next + 1), format!("user-{}", next + 2)];
        let Batched::Refused { index, .. } = batch(&mut s, &[add("ann"), add("ann")], None)
            .unwrap()
            .unwrap()
        else {
            panic!("two users of one login applied")
        };
        assert_eq!(index, 1);
        let named = row_names(&s);
        for id in &unmade {
            assert!(!named.contains(id), "the row names {id}: {named:?}");
        }
        let world = s.snapshot().unwrap();
        for id in &named {
            assert!(world.get(id).unwrap().is_some(), "the row names {id}");
        }
        drop(world);
        assert_eq!(
            created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("User", true),
                json!({"login": "cat"}),
            )),
            unmade[0]
        );
        assert_ne!(kept, unmade[0]);
    }

    /// A batch refused at a call to an object an earlier request of it made
    /// names no target in its row's `call`, which the rollback left unmade;
    /// a refused call to an object the store holds names it, and the caller
    /// read (ADR-0159, ADR-0181 decision 2).
    #[test]
    fn a_refused_batchs_call_names_no_target_its_rollback_left_unmade() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
types:
  Line:
    attributes:
      qty: { type: int }
    states:
      OPEN: { category: live }
      PACKED: { category: closed, final: true }
    conditions:
      small: { expression: qty < 10, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [qty] }
      pack: { kind: external, from: [OPEN], to: PACKED, guards: { small: deny } }
  Order:
    attributes:
      line: { reference: Line }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [line] }
      ship: { kind: external, from: [OPEN], to: DONE, effect: [ { call: { target: line, transition: pack } } ] }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let next = counter(&s, "object");
        let (line, order) = (format!("line-{}", next + 1), format!("order-{}", next + 2));
        let asked = |xn: &str, object: Option<&str>, type_: Option<&str>, inputs: Json| Request {
            transition: xn.into(),
            actor: OPERATOR.into(),
            object_id: object.map(str::to_string),
            type_: type_.map(str::to_string),
            inputs: serde_json::from_value(inputs).unwrap(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let Batched::Refused { index, answer } = batch(
            &mut s,
            &[
                asked("add", None, Some("Line"), json!({"qty": 20})),
                asked("open", None, Some("Order"), json!({"line": line})),
                asked("ship", Some(&order), None, json!({})),
            ],
            None,
        )
        .unwrap()
        .unwrap() else {
            panic!("a large line shipped")
        };
        assert_eq!(index, 2);
        assert!(
            matches!(*answer, Ok((Verdict::CallRefused { .. }, _))),
            "{answer:?}"
        );
        let named = row_names(&s);
        for id in [&line, &order] {
            assert!(!named.contains(id), "the row names {id}: {named:?}");
        }
        // the same call refused on objects the store holds names both
        let held = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Line", true),
            json!({"qty": 20}),
        ));
        let shipping = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"line": held}),
        ));
        let v = req(&mut s, "ship", OPERATOR, (&shipping, false), json!({}));
        assert!(matches!(v, Verdict::CallRefused { .. }), "{v:?}");
        let named = row_names(&s);
        for id in [&held, &shipping] {
            assert!(named.contains(id), "the row does not name {id}: {named:?}");
        }
    }

    /// Each event of a batch names the batch by its first event's position,
    /// and a request sent alone names none (ADR-0228 decision 7); a refused
    /// batch's attempt row names the refused request's index (decision 6).
    #[test]
    fn a_batchs_events_name_it_and_its_refused_attempt_its_index() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let alone = created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let named = |s: &Store, where_: &str| -> Vec<Option<i64>> {
            s.connection()
                .prepare(&format!(
                    "SELECT batch FROM of_event WHERE {where_} ORDER BY position"
                ))
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        assert_eq!(named(&s, &format!("object_id = '{alone}'")), vec![None]);
        let Batched::Applied(applied) = batch(&mut s, &[open(1), open(2)], None).unwrap().unwrap()
        else {
            panic!("refused")
        };
        let positions: Vec<i64> = applied
            .iter()
            .flat_map(|(v, _)| match v {
                Verdict::Satisfied { events, .. } => events.clone(),
                _ => Vec::new(),
            })
            .collect();
        let first = *positions.iter().min().unwrap();
        let list = positions
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(
            named(&s, &format!("position IN ({list})")),
            vec![Some(first); positions.len()],
            "an event of the batch named another or none"
        );
        let index = |s: &Store| -> Option<i64> {
            s.connection()
                .query_row(
                    "SELECT batch_index FROM of_attempt ORDER BY id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        let Batched::Refused { .. } = batch(&mut s, &[open(1), open(1), open(9)], None)
            .unwrap()
            .unwrap()
        else {
            panic!("applied")
        };
        assert_eq!(index(&s), Some(2), "the refused request's index");
        // a request refused alone names no batch
        req(&mut s, "open", OPERATOR, ("Order", true), json!({"cap": 9}));
        assert_eq!(index(&s), None);
    }

    /// A batch's key replays it whole, every verdict as it was answered and
    /// saying so, writing nothing; a different batch, or a request, under it
    /// is refused as a reused key (ADR-0228 decision 8).
    #[test]
    fn a_batchs_key_replays_it_whole_and_refuses_another_under_it() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let reqs = [open(1), open(2)];
        let Batched::Applied(first) = batch(&mut s, &reqs, Some("k")).unwrap().unwrap() else {
            panic!("refused")
        };
        let before = rows(&s);
        let Batched::Replayed(again) = batch(&mut s, &reqs, Some("k")).unwrap().unwrap() else {
            panic!("the batch ran again under its key")
        };
        assert_eq!(rows(&s), before, "a replay wrote");
        assert_eq!(again.len(), 2);
        for ((v, _), (w, _)) in first.iter().zip(&again) {
            let (
                Verdict::Satisfied {
                    object_id: a,
                    events: e,
                    created: c,
                    ..
                },
                Verdict::Satisfied {
                    object_id: b,
                    events: f,
                    created: d,
                    replayed,
                    ..
                },
            ) = (v, w)
            else {
                panic!("{v:?} / {w:?}")
            };
            assert_eq!((a, e, c), (b, f, d));
            assert!(replayed, "a replay not said");
        }
        assert_eq!(
            batch(&mut s, &[open(1), open(3)], Some("k")).unwrap(),
            Err(BatchFault::KeyReused { key: "k".into() })
        );
        assert_eq!(
            batch(&mut s, &reqs[..1], Some("k")).unwrap(),
            Err(BatchFault::KeyReused { key: "k".into() })
        );
        let alone = Request {
            idempotency_key: Some("k".into()),
            ..open(1)
        };
        assert!(matches!(
            request(&mut s, &alone).unwrap(),
            Err(NoVerdict::KeyReused { .. })
        ));
        assert_eq!(rows(&s), before, "a reused key wrote");
        // a refused batch records no key: sent again under it, it is judged
        // again, and a batch that applies may take the key after
        let refused = [open(1), open(1), open(9)];
        for _ in 0..2 {
            assert!(matches!(
                batch(&mut s, &refused, Some("r")).unwrap().unwrap(),
                Batched::Refused { index: 2, .. }
            ));
        }
        assert!(matches!(
            batch(&mut s, &reqs, Some("r")).unwrap().unwrap(),
            Batched::Applied(_)
        ));
    }

    /// An erasure of what a batch's later request sent replaces the batch
    /// key's digest, found by its events' batch where a request's is found
    /// by its transaction, so the key replays nothing and confirms no guess
    /// of what was erased (ADR-0228 decision 8, ADR-0205 decision 3).
    #[test]
    fn an_erasure_of_what_a_batch_sent_leaves_its_key_replaying_nothing() {
        const STAFF: &str = "module: staff\ncategories: [live, closed]\ntypes:\n  Employee:\n    description: A person.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n      name: { type: string, personal: true, optional: true }\n    states:\n      ACTIVE: { category: live, description: Here. }\n      LEFT: { category: closed, final: true, description: Gone. }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [name] }\n      leave: { kind: external, from: ACTIVE, to: LEFT }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let lib = Library::load(&[("staff.yaml".into(), STAFF.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let join = |login: &str, name: &str| Request {
            transition: "join".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Employee".into()),
            inputs: [
                ("login".to_string(), json!(login)),
                ("name".to_string(), json!(name)),
            ]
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
        let reqs = [join("ann", "Ann"), join("bob", "Bob Secret")];
        let Batched::Applied(applied) = batch(&mut s, &reqs, Some("k")).unwrap().unwrap() else {
            panic!("refused")
        };
        let Verdict::Satisfied { object_id: bob, .. } = &applied[1].0 else {
            panic!("{applied:?}")
        };
        assert!(matches!(
            batch(&mut s, &reqs, Some("k")).unwrap().unwrap(),
            Batched::Replayed(_)
        ));
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (bob, false),
            json!({"reason": "asked"}),
        ));
        let digest: String = s
            .connection()
            .query_row(
                "SELECT request_digest FROM of_idempotency WHERE key = 'k'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            digest,
            crate::store::ERASED_DIGEST,
            "the batch's digest kept"
        );
        assert_eq!(
            batch(&mut s, &reqs, Some("k")).unwrap(),
            Err(BatchFault::KeyReused { key: "k".into() }),
            "the key replayed what an erasure redacted"
        );
    }

    /// A batch's check answers what the batch then does, applied or refused
    /// at the same request with the same verdict, and leaves every row of
    /// every table as it was, the numbers drawn and the attempt log among
    /// them (ADR-0228 decision 12).
    #[test]
    fn a_batchs_check_answers_as_the_batch_does_and_writes_nothing() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let kinds = |out: &Batched| -> (Option<usize>, Vec<String>) {
            let kind = |v: &Verdict| {
                format!("{v:?}")
                    .split([' ', '{', '('])
                    .next()
                    .unwrap_or("")
                    .to_string()
            };
            match out {
                Batched::Applied(vs) => (None, vs.iter().map(|(v, _)| kind(v)).collect()),
                Batched::Refused { index, answer } => (
                    Some(*index),
                    vec![match answer.as_ref() {
                        Ok((v, _)) => format!("{v:?}"),
                        Err(e) => format!("{e:?}"),
                    }],
                ),
                Batched::Replayed(_) => panic!("a check replayed"),
            }
        };
        for reqs in [vec![open(1), open(2)], vec![open(1), open(1), open(9)]] {
            let before = rows_but(&s, &[]);
            let checked = check_batch(&mut s, &reqs).unwrap().unwrap();
            assert_eq!(rows_but(&s, &[]), before, "a check wrote: {checked:?}");
            let ran = batch(&mut s, &reqs, None).unwrap().unwrap();
            assert_eq!(kinds(&checked), kinds(&ran), "the check answered otherwise");
        }
        let held = Request {
            propose: true,
            ..open(1)
        };
        assert!(matches!(
            check_batch(&mut s, &[open(1), held]).unwrap(),
            Err(BatchFault::Held { index: 1, .. })
        ));
        assert_eq!(check_batch(&mut s, &[]).unwrap(), Err(BatchFault::Empty));
    }

    /// A request of the jobs flow, asked as the operator, for a batch.
    fn asked(xn: &str, target: (&str, bool), inputs: Json) -> Request {
        let (name, is_type) = target;
        Request {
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
        }
    }

    /// A request acting on the object an earlier request of its batch
    /// named, by that name alone.
    fn on_lid(xn: &str, inputs: Json) -> Request {
        Request {
            type_: None,
            ..asked(xn, ("", true), inputs)
        }
    }

    fn gives(lid: &str) -> LocalNames {
        LocalNames {
            lid: Some(lid.into()),
            ..LocalNames::default()
        }
    }

    fn names(lid: &str) -> LocalNames {
        LocalNames {
            object_lid: Some(lid.into()),
            ..LocalNames::default()
        }
    }

    /// A user, a job, and the job started with the user as its engineer,
    /// each named by the lid the request making it gives.
    fn staffed() -> (Vec<Request>, Vec<LocalNames>) {
        (
            vec![
                asked("add", ("User", true), json!({"login": "ann"})),
                asked("open", ("Job", true), json!({"title": "Pump"})),
                on_lid("start", json!({"engineer": {"lid": "u"}})),
            ],
            vec![gives("u"), gives("j"), names("j")],
        )
    }

    fn made(v: &(Verdict, Told)) -> String {
        created(&v.0)
    }

    /// A request of a batch names what an earlier one created by the lid
    /// that request gave, as the object it acts on and as an input, and is
    /// judged and recorded as if it had sent the id (ADR-0238 decisions 1,
    /// 3 and 4).
    #[test]
    fn a_batch_names_what_an_earlier_request_creates_by_its_lid() {
        let mut s = store();
        let (reqs, lids) = staffed();
        let Batched::Applied(applied) = batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("the batch was refused")
        };
        let (user, job) = (made(&applied[0]), made(&applied[1]));
        assert_eq!(made(&applied[2]), job, "start acted on another object");
        let w = s.snapshot().unwrap();
        let o = w.get(&job).unwrap().unwrap().clone();
        assert_eq!(o.state, "WORKING");
        assert_eq!(o.attrs.get("engineer"), Some(&Value::Object(user.clone())));
        drop(w);
        let started = s.history(&job).unwrap().last().cloned().unwrap();
        assert_eq!(started.transition, "start");
        assert_eq!(started.payload["inputs"]["engineer"], json!(user));
        // a name that is not a lid's object is a value of its own, judged
        // by its type
        let (mut reqs, lids) = staffed();
        reqs[0].inputs.insert("login".into(), json!("bo"));
        reqs[2]
            .inputs
            .insert("engineer".into(), json!({"lid": "u", "x": 1}));
        let Batched::Refused { index: 2, answer } =
            batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("a value holding more than a lid was read as one")
        };
        assert!(
            matches!(*answer, Ok((Verdict::InvalidInput { .. }, _))),
            "{answer:?}"
        );
    }

    /// A set's element names what an earlier request created, each element
    /// resolved on its own (ADR-0238 decision 1).
    #[test]
    fn a_sets_elements_name_what_earlier_requests_create() {
        const CREWS: &str = r#"
module: crews
categories: [live]
types:
  Hand:
    attributes:
      name: { type: string }
    states: { ON: { category: live } }
    transitions:
      hire: { kind: initial, to: ON, required_inputs: [name] }
  Crew:
    attributes:
      size: { type: int, optional: true }
    states: { ON: { category: live } }
    transitions:
      form:
        kind: initial
        to: ON
        inputs: { members: { reference: "Hand[]" } }
        effect:
          - assign: { location: size, expr: count(m in inputs.members) }
"#;
        let lib = Library::load(&[("crews.yaml".into(), CREWS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let ann = created(&req(
            &mut s,
            "hire",
            OPERATOR,
            ("Hand", true),
            json!({"name": "Ann"}),
        ));
        let reqs = vec![
            asked("hire", ("Hand", true), json!({"name": "Bo"})),
            asked("hire", ("Hand", true), json!({"name": "Cy"})),
            asked(
                "form",
                ("Crew", true),
                json!({"members": [{"lid": "bo"}, ann, {"lid": "cy"}]}),
            ),
        ];
        let lids = vec![gives("bo"), gives("cy"), LocalNames::default()];
        let Batched::Applied(applied) = batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("the batch was refused")
        };
        let (bo, cy, crew) = (made(&applied[0]), made(&applied[1]), made(&applied[2]));
        let formed = s.history(&crew).unwrap().last().cloned().unwrap();
        assert_eq!(formed.payload["inputs"]["members"], json!([bo, ann, cy]));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.get(&crew).unwrap().unwrap().attrs.get("size"),
            Some(&Value::Int(3))
        );
    }

    /// A batch whose local names cannot be resolved is refused before any
    /// request of it runs, naming the request, and writes nothing, its check
    /// alike (ADR-0238 decision 2).
    #[test]
    fn a_batch_naming_what_it_cannot_resolve_is_refused_before_any_runs() {
        let mut s = store();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Pump"}),
        ));
        let user = || asked("add", ("User", true), json!({"login": "ann"}));
        let start = |inputs: Json| asked("start", (&job, false), inputs);
        let none = LocalNames::default;
        let cases: Vec<(&str, Vec<Request>, Vec<LocalNames>, usize)> = vec![
            (
                "a lid given twice",
                vec![user(), user()],
                vec![gives("u"), gives("u")],
                1,
            ),
            (
                "a lid named before it is given",
                vec![on_lid("start", json!({})), user()],
                vec![names("u"), gives("u")],
                0,
            ),
            (
                "a lid no request gives",
                vec![user(), start(json!({"engineer": {"lid": "v"}}))],
                vec![gives("u"), none()],
                1,
            ),
            (
                "a lid given by a request acting on an object",
                vec![user(), start(json!({}))],
                vec![gives("u"), gives("s")],
                1,
            ),
            (
                "a lid given by a request acting on a named object",
                vec![user(), on_lid("add", json!({}))],
                vec![
                    gives("u"),
                    LocalNames {
                        lid: Some("w".into()),
                        object_lid: Some("u".into()),
                        creates: None,
                    },
                ],
                1,
            ),
            (
                "a lid that is not a name",
                vec![user(), start(json!({"engineer": {"lid": 7}}))],
                vec![gives("u"), none()],
                1,
            ),
            (
                "an object named both ways",
                vec![user(), start(json!({}))],
                vec![gives("u"), names("u")],
                1,
            ),
            (
                "a request naming the lid it gives",
                vec![asked("add", ("User", true), json!({"login": {"lid": "u"}}))],
                vec![gives("u")],
                0,
            ),
            (
                "names for fewer requests",
                vec![user(), user()],
                vec![gives("u")],
                1,
            ),
        ];
        for (case, reqs, lids, at) in cases {
            let before = rows_but(&s, &[]);
            match batch_named(&mut s, &reqs, &lids, None).unwrap() {
                Err(BatchFault::Named { index, .. }) => assert_eq!(index, at, "{case}"),
                other => panic!("{case}: {other:?}"),
            }
            assert!(
                matches!(
                    check_batch_named(&mut s, &reqs, &lids).unwrap(),
                    Err(BatchFault::Named { index, .. }) if index == at
                ),
                "{case}: its check"
            );
            assert_eq!(rows_but(&s, &[]), before, "{case}: a row changed");
        }
    }

    /// A request refused after a lid resolved keeps that lid in its row, as
    /// sent, and no id of what the rollback unmade; nothing of the batch is
    /// applied (ADR-0238 decision 4, ADR-0228 decision 6).
    #[test]
    fn a_refused_request_keeps_its_lids_as_sent() {
        let mut s = store();
        let (mut reqs, lids) = staffed();
        // start takes no hours, so it is refused for its inputs
        reqs[2].inputs.insert("hours".into(), json!(3));
        let before = rows(&s);
        let Batched::Refused { index: 2, answer } =
            batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("the batch applied")
        };
        assert!(
            matches!(*answer, Ok((Verdict::InvalidInput { .. }, _))),
            "{answer:?}"
        );
        assert_eq!(rows(&s), before, "a row of the batch was kept");
        let (values, object): (String, Option<String>) = s
            .connection()
            .query_row(
                "SELECT request_values, object_id FROM of_attempt ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        let values: Json = serde_json::from_str(&values).unwrap();
        assert_eq!(
            values,
            json!({"values": {"inputs": {"engineer": {"lid": "u"}}}, "withheld": ["hours"]})
        );
        assert_eq!(object, None, "the row names the job the rollback unmade");
    }

    /// A batch with local names replays under its key, its names resolved
    /// as they were, and the same requests naming another of its objects are
    /// a different batch under it (ADR-0238 decision 4).
    #[test]
    fn a_batchs_key_holds_its_local_names() {
        let mut s = store();
        let reqs = vec![
            asked("add", ("User", true), json!({"login": "ann"})),
            asked("open", ("Job", true), json!({"title": "Pump"})),
            asked("open", ("Job", true), json!({"title": "Valve"})),
            on_lid("start", json!({"engineer": {"lid": "u"}})),
        ];
        let lids = |started: &str| vec![gives("u"), gives("a"), gives("b"), names(started)];
        let Batched::Applied(first) = batch_named(&mut s, &reqs, &lids("a"), Some("k"))
            .unwrap()
            .unwrap()
        else {
            panic!("the batch was refused")
        };
        assert_eq!(made(&first[3]), made(&first[1]));
        let Batched::Replayed(again) = batch_named(&mut s, &reqs, &lids("a"), Some("k"))
            .unwrap()
            .unwrap()
        else {
            panic!("the batch did not replay")
        };
        let ids = |vs: &[(Verdict, Told)]| vs.iter().map(made).collect::<Vec<_>>();
        assert_eq!(ids(&again), ids(&first));
        assert_eq!(
            batch_named(&mut s, &reqs, &lids("b"), Some("k")).unwrap(),
            Err(BatchFault::KeyReused { key: "k".into() })
        );
    }

    /// A batch's check resolves its local names as the batch does, and
    /// writes nothing (ADR-0238 decision 5).
    #[test]
    fn a_batchs_check_resolves_its_local_names() {
        let mut s = store();
        let (reqs, lids) = staffed();
        let before = rows_but(&s, &[]);
        let checked = check_batch_named(&mut s, &reqs, &lids).unwrap().unwrap();
        assert_eq!(rows_but(&s, &[]), before, "the check wrote");
        let Batched::Applied(checked) = checked else {
            panic!("the check refused: {checked:?}")
        };
        assert_eq!(made(&checked[2]), made(&checked[1]));
        let (mut refused, lids) = staffed();
        refused[2].inputs.insert("hours".into(), json!(3));
        assert!(matches!(
            check_batch_named(&mut s, &refused, &lids).unwrap().unwrap(),
            Batched::Refused { index: 2, .. }
        ));
        assert!(matches!(
            batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap(),
            Batched::Applied(_)
        ));
    }

    /// A whole made with one part, a part added to it later, and one made
    /// beside a note; and, in a module above them, a booking taking a part
    /// (issue #56).
    const SLOTTED: &str = r#"
module: orders
categories: [live, closed]
types:
  Order:
    attributes:
      title: { type: string }
      slots:
        reference: "Slot[]"
        aggregation: composite
        opposite: order
        cascade:
          - { on: [close], transition: close, limit: 50 }
    states:
      OPEN: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      open:
        kind: initial
        to: OPEN
        required_inputs: [title]
        effect:
          - create: { type: Slot, transition: create, inputs: { order: this } }
      open_noted:
        kind: initial
        to: OPEN
        required_inputs: [title]
        effect:
          - create: { type: Slot, transition: create, inputs: { order: this } }
          - create: { type: Note, transition: write, inputs: { order: this } }
      add_slot:
        kind: internal
        from: OPEN
        effect:
          - create: { type: Slot, transition: create, inputs: { order: this } }
      close: { kind: external, from: OPEN, to: CLOSED }
  Slot:
    attributes:
      order: { reference: Order, opposite: slots }
    states:
      OPEN: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      create: { kind: initial, to: OPEN, only_via: [Order.open, Order.open_noted, Order.add_slot], required_inputs: [order] }
      close: { kind: external, from: OPEN, to: CLOSED }
  Note:
    attributes:
      order: { reference: Order }
    states:
      KEPT: { category: live }
      DROPPED: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [order] }
      drop: { kind: external, from: KEPT, to: DROPPED }
"#;

    const BOOKED: &str = r#"
module: booking
imports: { orders: [Slot] }
categories: [live, closed]
types:
  Booking:
    attributes:
      slot: { reference: Slot }
    states:
      MADE: { category: live }
      ENDED: { category: closed, final: true }
    transitions:
      make: { kind: initial, to: MADE, required_inputs: [slot] }
      end: { kind: external, from: MADE, to: ENDED }
"#;

    fn slotted() -> Store {
        let lib = Library::load(&[
            ("orders.yaml".into(), SLOTTED.into()),
            ("booking.yaml".into(), BOOKED.into()),
        ])
        .unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    fn creating(names: &[&str]) -> LocalNames {
        LocalNames {
            creates: Some(Creates::List(names.iter().map(|n| n.to_string()).collect())),
            ..LocalNames::default()
        }
    }

    fn creating_by(by: &[(&str, &[&str])]) -> LocalNames {
        LocalNames {
            creates: Some(Creates::ByType(
                by.iter()
                    .map(|(t, names)| {
                        (t.to_string(), names.iter().map(|n| n.to_string()).collect())
                    })
                    .collect(),
            )),
            ..LocalNames::default()
        }
    }

    fn opened() -> Request {
        asked("open", ("Order", true), json!({"title": "Pump"}))
    }

    fn booked(lid: &str) -> Request {
        asked("make", ("Booking", true), json!({"slot": {"lid": lid}}))
    }

    /// What a satisfied verdict created, other than its own object.
    fn others(v: &(Verdict, Told)) -> Vec<String> {
        match &v.0 {
            Verdict::Satisfied {
                object_id, created, ..
            } => created
                .iter()
                .filter(|c| *c != object_id)
                .cloned()
                .collect(),
            other => panic!("{other:?}"),
        }
    }

    /// A request of a batch names the objects its effect creates, by a list
    /// or by type, a creation or a transition on an object, and a later
    /// request names each by that name, as the object it acts on or as an
    /// input, judged and recorded as if it had sent the id (ADR-0242
    /// decisions 1, 3 and 4).
    #[test]
    fn a_batch_names_what_an_earlier_requests_effect_creates() {
        let mut s = slotted();
        let slot_of = |s: &Store, booking: &str| -> Value {
            let w = s.snapshot().unwrap();
            w.get(booking)
                .unwrap()
                .unwrap()
                .attrs
                .get("slot")
                .cloned()
                .unwrap()
        };
        for (case, names) in [
            ("by a list", creating(&["s"])),
            ("by type", creating_by(&[("Slot", &["s"])])),
        ] {
            let reqs = vec![opened(), booked("s")];
            let Batched::Applied(applied) =
                batch_named(&mut s, &reqs, &[names, LocalNames::default()], None)
                    .unwrap()
                    .unwrap()
            else {
                panic!("{case}: the batch was refused")
            };
            let part = others(&applied[0]);
            assert_eq!(part.len(), 1, "{case}");
            let booking = made(&applied[1]);
            assert_eq!(
                slot_of(&s, &booking),
                Value::Object(part[0].clone()),
                "{case}"
            );
            let made_it = s.history(&booking).unwrap()[0].clone();
            assert_eq!(made_it.payload["inputs"]["slot"], json!(part[0]), "{case}");
        }
        // a transition on an object names the part its effect adds, and a
        // later request acts on that part by its name
        let reqs = vec![
            opened(),
            on_lid("add_slot", json!({})),
            booked("added"),
            on_lid("close", json!({})),
        ];
        let lids = vec![
            gives("o"),
            LocalNames {
                object_lid: Some("o".into()),
                creates: Some(Creates::List(vec!["added".into()])),
                ..LocalNames::default()
            },
            LocalNames::default(),
            names("added"),
        ];
        let Batched::Applied(applied) = batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("the batch on an object was refused")
        };
        let (first, added) = (others(&applied[0]), others(&applied[1]));
        assert_eq!(added.len(), 1);
        assert_ne!(added, first, "the added part was taken for the first");
        assert_eq!(
            slot_of(&s, &made(&applied[2])),
            Value::Object(added[0].clone())
        );
        assert_eq!(made(&applied[3]), added[0], "close acted on another object");
        let w = s.snapshot().unwrap();
        assert_eq!(w.get(&added[0]).unwrap().unwrap().state, "CLOSED");
        assert_eq!(w.get(&first[0]).unwrap().unwrap().state, "OPEN");
        drop(w);
        // a mapping names each type's objects, an effect making two types
        let reqs = vec![
            asked("open_noted", ("Order", true), json!({"title": "Valve"})),
            booked("s"),
        ];
        let lids = vec![
            creating_by(&[("Note", &["n"]), ("Slot", &["s"])]),
            LocalNames::default(),
        ];
        let Batched::Applied(applied) = batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap()
        else {
            panic!("the batch naming two types was refused")
        };
        let w = s.snapshot().unwrap();
        let slot = slot_of(&s, &made(&applied[1]));
        let Value::Object(slot) = slot else {
            panic!("{slot:?}")
        };
        assert_eq!(w.get(&slot).unwrap().unwrap().type_, "Slot");
    }

    /// A request that created fewer objects than it names, or objects of
    /// more than one type where it names them by a list, refuses its batch
    /// once it runs, naming the request, and none of the batch is kept, its
    /// check alike (ADR-0242 decision 3).
    #[test]
    fn a_batch_naming_more_than_an_effect_creates_is_refused_and_keeps_nothing() {
        let mut s = slotted();
        created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"title": "Kept"}),
        ));
        let none = LocalNames::default;
        let noted = || asked("open_noted", ("Order", true), json!({"title": "Valve"}));
        // a case, the batch and its names, and the request refused and why
        type Case = (
            &'static str,
            Vec<Request>,
            Vec<LocalNames>,
            usize,
            &'static str,
        );
        let cases: Vec<Case> = vec![
            (
                "a list naming more than it created",
                vec![opened()],
                vec![creating(&["s", "t"])],
                0,
                "names 2 objects its effect creates, and it created 1 object",
            ),
            (
                "a type it did not create",
                vec![opened()],
                vec![creating_by(&[("Note", &["n"])])],
                0,
                "names 1 object of Note its effect creates, and it created no object",
            ),
            (
                "a type of which it created fewer",
                vec![noted()],
                vec![creating_by(&[("Slot", &["s", "t"])])],
                0,
                "names 2 objects of Slot its effect creates, and it created 1 object",
            ),
            (
                "a list over two types",
                vec![noted()],
                vec![creating(&["s"])],
                0,
                "names the objects its effect creates by a list, and it created objects of more than one type, Note, Slot: name them by type",
            ),
            (
                "after a request that applied",
                vec![opened(), on_lid("add_slot", json!({})), booked("b")],
                vec![
                    gives("o"),
                    LocalNames {
                        object_lid: Some("o".into()),
                        creates: Some(Creates::List(vec!["a".into(), "b".into()])),
                        ..LocalNames::default()
                    },
                    none(),
                ],
                1,
                "names 2 objects its effect creates, and it created 1 object",
            ),
        ];
        let kept = |s: &Store| rows_but(s, &["of_sequence", "of_counter"]);
        for (case, reqs, lids, at, said) in cases {
            let before = kept(&s);
            match batch_named(&mut s, &reqs, &lids, None).unwrap() {
                Err(BatchFault::Named { index, why }) => {
                    assert_eq!((index, why.as_str()), (at, said), "{case}")
                }
                other => panic!("{case}: {other:?}"),
            }
            assert_eq!(kept(&s), before, "{case}: a row changed");
            assert!(
                matches!(
                    check_batch_named(&mut s, &reqs, &lids).unwrap(),
                    Err(BatchFault::Named { index, .. }) if index == at
                ),
                "{case}: its check"
            );
            assert_eq!(kept(&s), before, "{case}: its check wrote");
        }
    }

    /// Names a batch cannot resolve for what an effect creates are refused
    /// before any request runs, as a lid's are, and nothing is written
    /// (ADR-0242 decision 2).
    #[test]
    fn a_batch_naming_an_effects_creations_amiss_is_refused_before_any_runs() {
        let mut s = slotted();
        let none = LocalNames::default;
        let cases: Vec<(&str, Vec<Request>, Vec<LocalNames>, usize)> = vec![
            (
                "a name given twice",
                vec![opened(), opened()],
                vec![creating(&["s"]), creating(&["s"])],
                1,
            ),
            (
                "a name its own lid gives",
                vec![opened()],
                vec![LocalNames {
                    lid: Some("s".into()),
                    creates: Some(Creates::List(vec!["s".into()])),
                    ..LocalNames::default()
                }],
                0,
            ),
            (
                "a name an earlier lid gives",
                vec![opened(), opened()],
                vec![gives("o"), creating(&["o"])],
                1,
            ),
            (
                "a lid a name gave earlier",
                vec![opened(), opened()],
                vec![creating(&["o"]), gives("o")],
                1,
            ),
            ("an empty name", vec![opened()], vec![creating(&[""])], 0),
            (
                "a name used before it is given",
                vec![booked("s"), opened()],
                vec![none(), creating(&["s"])],
                0,
            ),
            (
                "a request naming what it gives itself",
                vec![booked("s")],
                vec![creating(&["s"])],
                0,
            ),
        ];
        for (case, reqs, lids, at) in cases {
            let before = rows_but(&s, &[]);
            match batch_named(&mut s, &reqs, &lids, None).unwrap() {
                Err(BatchFault::Named { index, .. }) => assert_eq!(index, at, "{case}"),
                other => panic!("{case}: {other:?}"),
            }
            assert!(
                matches!(
                    check_batch_named(&mut s, &reqs, &lids).unwrap(),
                    Err(BatchFault::Named { index, .. }) if index == at
                ),
                "{case}: its check"
            );
            assert_eq!(rows_but(&s, &[]), before, "{case}: a row changed");
        }
    }

    /// A request refused after a name for an effect's creation was bound
    /// keeps that name in its row, as sent; a batch with such names replays
    /// under its key, the same requests naming other objects are another
    /// batch under it, and a batch with a lid alone digests as 0.10.0 did
    /// (ADR-0242 decision 4).
    #[test]
    fn an_effects_named_creations_are_kept_as_sent_and_held_by_the_key() {
        let mut s = slotted();
        let mut refused = booked("s");
        refused.inputs.insert("hours".into(), json!(3));
        let lids = vec![creating(&["s"]), LocalNames::default()];
        let before = rows(&s);
        let Batched::Refused { index: 1, answer } =
            batch_named(&mut s, &[opened(), refused], &lids, None)
                .unwrap()
                .unwrap()
        else {
            panic!("the batch applied")
        };
        assert!(
            matches!(*answer, Ok((Verdict::InvalidInput { .. }, _))),
            "{answer:?}"
        );
        assert_eq!(rows(&s), before, "a row of the batch was kept");
        let values: String = s
            .connection()
            .query_row(
                "SELECT request_values FROM of_attempt ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let values: Json = serde_json::from_str(&values).unwrap();
        assert_eq!(values["values"]["inputs"]["slot"], json!({"lid": "s"}));
        // the key
        let reqs = vec![opened(), opened(), booked("p")];
        let named = |p: &str, q: &str| vec![creating(&[p]), creating(&[q]), LocalNames::default()];
        let Batched::Applied(first) = batch_named(&mut s, &reqs, &named("p", "q"), Some("k"))
            .unwrap()
            .unwrap()
        else {
            panic!("the batch was refused")
        };
        let Batched::Replayed(again) = batch_named(&mut s, &reqs, &named("p", "q"), Some("k"))
            .unwrap()
            .unwrap()
        else {
            panic!("the batch did not replay")
        };
        let ids = |vs: &[(Verdict, Told)]| vs.iter().map(made).collect::<Vec<_>>();
        assert_eq!(ids(&again), ids(&first));
        assert_eq!(
            batch_named(&mut s, &reqs, &named("q", "p"), Some("k")).unwrap(),
            Err(BatchFault::KeyReused { key: "k".into() })
        );
        // a lid alone digests as 0.10.0 digested it
        use sha2::{Digest, Sha256};
        let w = s.snapshot().unwrap();
        let reqs = vec![opened(), booked("o")];
        let mut h = Sha256::new();
        h.update(request_digest(w.lib, &reqs[0], Some("operator"), None).as_bytes());
        h.update(
            json!({"lid": "o", "object_lid": null})
                .to_string()
                .as_bytes(),
        );
        h.update(b"\n");
        h.update(request_digest(w.lib, &reqs[1], Some("operator"), None).as_bytes());
        h.update(b"\n");
        let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            batch_digest(
                w.lib,
                &reqs,
                &[gives("o"), LocalNames::default()],
                "operator",
                None
            ),
            format!("batch:{hex}")
        );
    }

    /// A batch's check binds the names it gives what an effect creates as
    /// the batch does, and writes nothing (ADR-0242 decision 4).
    #[test]
    fn a_batchs_check_binds_what_an_effect_creates() {
        let mut s = slotted();
        let reqs = vec![opened(), booked("s")];
        let lids = vec![creating(&["s"]), LocalNames::default()];
        let before = rows_but(&s, &[]);
        let Batched::Applied(checked) = check_batch_named(&mut s, &reqs, &lids).unwrap().unwrap()
        else {
            panic!("the check refused")
        };
        assert_eq!(rows_but(&s, &[]), before, "the check wrote");
        assert_eq!(others(&checked[0]).len(), 1);
        assert!(matches!(
            batch_named(&mut s, &reqs, &lids, None).unwrap().unwrap(),
            Batched::Applied(_)
        ));
    }

    /// A store fault or a panic at any request of a batch, or at its
    /// commit, leaves none of the batch, a panic once recovered from by
    /// rolling the batch back, as the service recovers; and the store goes
    /// on (ADR-0228 decision 13).
    #[cfg(feature = "faults")]
    #[test]
    fn a_fault_or_a_panic_at_any_point_of_a_batch_keeps_none_of_it() {
        let lib = Library::load(&[("orders.yaml".into(), ORDERS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        created(&req(&mut s, "open", OPERATOR, ("Order", true), json!({})));
        let reqs: Vec<Request> = (0..3).map(|_| open(1)).collect();
        for point in ["0", "1", "2", "commit"] {
            for kind in ["batch_error", "batch_panic"] {
                let before = rows(&s);
                faults::set(Some(&format!("{kind}:{point}")));
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    batch(&mut s, &reqs, None)
                }));
                faults::set(None);
                match (kind, out) {
                    ("batch_error", Ok(Err(_))) => {}
                    ("batch_panic", Err(_)) => s.abort_batch(None).unwrap(),
                    (kind, other) => panic!("{kind} at {point}: {other:?}"),
                }
                assert_eq!(rows(&s), before, "{kind} at {point}: a row changed");
            }
        }
        assert!(matches!(
            batch(&mut s, &reqs, None).unwrap().unwrap(),
            Batched::Applied(_)
        ));
    }

    /// A folder whose files take some media types: a scan a PDF or any
    /// image, photos JPEG alone, and an upload a PDF or an MP4 video.
    const FOLDERS: &str = r#"
module: folders
categories: [live]
types:
  Folder:
    attributes:
      scan: { type: file, optional: true, media_types: [application/pdf, image/*] }
      photos: { type: "file[]", media_types: [image/jpeg] }
    states: { OPEN: { category: live } }
    conditions:
      small: { expression: inputs.upload.size <= 1000, remedy: self_serviceable }
      a_pdf: { expression: inputs.upload.media_type == "application/pdf", remedy: self_serviceable }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [scan] }
      add_photos: { kind: internal, from: [OPEN], required_inputs: [photos] }
      file:
        kind: internal
        from: [OPEN]
        proposable: true
        inputs: { upload: { type: file, media_types: [application/pdf, video/mp4] } }
        guards: { small: deny }
        effect:
          - assign: { location: scan, expr: inputs.upload }
      file_pdf:
        kind: internal
        from: [OPEN]
        inputs: { upload: { type: file } }
        guards: { a_pdf: deny }
      snap:
        kind: internal
        from: [OPEN]
        inputs: { shot: { type: file } }
        effect:
          - add: { location: photos, expr: inputs.shot }
      unsnap:
        kind: internal
        from: [OPEN]
        inputs: { shot: { type: file } }
        effect:
          - remove: { location: photos, expr: inputs.shot }
  Crate:
    attributes:
      folder: { reference: Folder, optional: true }
    states: { ON: { category: live } }
    transitions:
      pack:
        kind: initial
        to: ON
        inputs: { upload: { type: file } }
        effect:
          - create: { type: Folder, transition: open, inputs: { scan: inputs.upload }, result: f }
      ship:
        kind: initial
        to: ON
        inputs: { into: { reference: Folder }, upload: { type: file } }
        effect:
          - call: { target: inputs.into, transition: file, inputs: { upload: inputs.upload } }
"#;

    fn folders() -> Store {
        let lib = Library::load(&[("folders.yaml".into(), FOLDERS.into())]).unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    fn a_file(media_type: &str, size: i64) -> Json {
        json!({"hash": format!("sha256:{}", "a".repeat(64)), "size": size, "media_type": media_type})
    }

    fn reasons(v: &Verdict) -> Vec<(String, InputReason)> {
        match v {
            Verdict::InvalidInput {
                inputs, reasons, ..
            } => inputs
                .iter()
                .cloned()
                .zip(reasons.iter().copied())
                .collect(),
            other => panic!("not invalid_input: {other:?}"),
        }
    }

    fn in_range(v: &Verdict) -> bool {
        matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range")
    }

    /// An input's file of a media type its list does not take is refused
    /// `wrong_media_type`, an attribute input by its attribute's list, a set
    /// by each element and a declared input by its own; a range takes its
    /// type, and the wire's lower case meets the list's (ADR-0239 decisions
    /// 1 and 2).
    #[test]
    fn a_file_input_of_a_media_type_its_list_does_not_take_is_refused() {
        let mut s = folders();
        let open =
            |s: &mut Store, f: Json| req(s, "open", OPERATOR, ("Folder", true), json!({"scan": f}));
        for taken in ["application/pdf", "image/png", "IMAGE/PNG"] {
            created(&open(&mut s, a_file(taken, 10)));
        }
        let wrong = vec![("scan".to_string(), InputReason::WrongMediaType)];
        assert_eq!(reasons(&open(&mut s, a_file("video/mp4", 10))), wrong);
        let folder = created(&open(&mut s, a_file("application/pdf", 10)));
        let photos = |s: &mut Store, fs: Vec<Json>| {
            req(
                s,
                "add_photos",
                OPERATOR,
                (&folder, false),
                json!({"photos": fs}),
            )
        };
        assert_eq!(
            reasons(&photos(
                &mut s,
                vec![a_file("image/jpeg", 1), a_file("image/png", 2)]
            )),
            vec![("photos".to_string(), InputReason::WrongMediaType)]
        );
        created(&photos(&mut s, vec![a_file("image/jpeg", 1)]));
        // the declared input by its own list, which takes no image
        assert_eq!(
            reasons(&req(
                &mut s,
                "file",
                OPERATOR,
                (&folder, false),
                json!({"upload": a_file("image/png", 10)})
            )),
            vec![("upload".to_string(), InputReason::WrongMediaType)]
        );
        // a proposal's inputs are held as a request's are
        let proposed = Request {
            propose: true,
            inputs: [("upload".to_string(), a_file("image/png", 10))]
                .into_iter()
                .collect(),
            ..asked("file", (&folder, false), json!({}))
        };
        assert_eq!(
            reasons(&request(&mut s, &proposed).unwrap().unwrap()),
            vec![("upload".to_string(), InputReason::WrongMediaType)]
        );
    }

    /// An effect writing a file its attribute does not take is refused
    /// `value_in_range`, by `assign` and by `add`, and `remove` takes any,
    /// since a set may hold one from before its list (ADR-0239 decision 2).
    #[test]
    fn an_effect_writes_no_file_its_attribute_does_not_take() {
        let mut s = folders();
        let folder = created(&req(&mut s, "open", OPERATOR, ("Folder", true), json!({})));
        let on =
            |s: &mut Store, xn: &str, inputs: Json| req(s, xn, OPERATOR, (&folder, false), inputs);
        // the upload takes a video, the scan it is written to does not
        assert!(in_range(&on(
            &mut s,
            "file",
            json!({"upload": a_file("video/mp4", 10)})
        )));
        created(&on(
            &mut s,
            "file",
            json!({"upload": a_file("application/pdf", 10)}),
        ));
        let held = s.snapshot().unwrap().get(&folder).unwrap().unwrap().clone();
        assert!(
            matches!(held.attrs.get("scan"), Some(Value::File { media_type, .. }) if media_type == "application/pdf")
        );
        assert!(in_range(&on(
            &mut s,
            "snap",
            json!({"shot": a_file("image/png", 10)})
        )));
        created(&on(
            &mut s,
            "snap",
            json!({"shot": a_file("image/jpeg", 10)}),
        ));
        created(&on(
            &mut s,
            "unsnap",
            json!({"shot": a_file("image/png", 10)}),
        ));
    }

    /// A transition an effect causes is held to its inputs' lists as a
    /// request is: a created object's attribute and a called transition's
    /// declared input alike, nothing of the request kept (ADR-0239 decision
    /// 2).
    #[test]
    fn a_caused_transitions_file_inputs_are_held_to_their_lists() {
        let mut s = folders();
        let before = rows(&s);
        let packed = req(
            &mut s,
            "pack",
            OPERATOR,
            ("Crate", true),
            json!({"upload": a_file("video/mp4", 10)}),
        );
        assert!(!matches!(packed, Verdict::Satisfied { .. }), "{packed:?}");
        assert_eq!(rows(&s), before, "a refused creation kept a row");
        created(&req(
            &mut s,
            "pack",
            OPERATOR,
            ("Crate", true),
            json!({"upload": a_file("image/png", 10)}),
        ));
        let folder = created(&req(&mut s, "open", OPERATOR, ("Folder", true), json!({})));
        // the called transition's upload takes no image, though the scan its
        // effect writes would
        let shipped = req(
            &mut s,
            "ship",
            OPERATOR,
            ("Crate", true),
            json!({"into": folder, "upload": a_file("image/png", 10)}),
        );
        assert!(!matches!(shipped, Verdict::Satisfied { .. }), "{shipped:?}");
        created(&req(
            &mut s,
            "ship",
            OPERATOR,
            ("Crate", true),
            json!({"into": folder, "upload": a_file("application/pdf", 10)}),
        ));
    }

    /// A guard reads a file's media type and its size in bytes (ADR-0239
    /// decision 4).
    #[test]
    fn an_expression_reads_a_files_media_type_and_size() {
        let mut s = folders();
        let folder = created(&req(&mut s, "open", OPERATOR, ("Folder", true), json!({})));
        let on = |s: &mut Store, xn: &str, f: Json| {
            req(s, xn, OPERATOR, (&folder, false), json!({"upload": f}))
        };
        let refused_by = |v: &Verdict| match v {
            Verdict::Unsatisfied { clause, .. } => clause.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            refused_by(&on(&mut s, "file", a_file("application/pdf", 1001))),
            "small"
        );
        created(&on(&mut s, "file", a_file("application/pdf", 1000)));
        assert_eq!(
            refused_by(&on(&mut s, "file_pdf", a_file("image/png", 10))),
            "a_pdf"
        );
        created(&on(&mut s, "file_pdf", a_file("application/pdf", 10)));
    }

    #[test]
    fn a_file_is_referenced_until_its_last_copy_is_erased() {
        const PICS: &str = r#"
module: pics
categories: [live]
types:
  Person:
    attributes:
      photo: { type: file, optional: true, personal: true }
      badge: { type: file, optional: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, optional_inputs: [photo, badge] }
      rebadge: { kind: internal, from: [ON], required_inputs: [badge] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("pics.yaml".into(), PICS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let hash = |c: char| format!("sha256:{}", c.to_string().repeat(64));
        let file = |c: char| json!({"hash": hash(c), "size": 10, "media_type": "image/png"});
        let (shared, first_badge, second_badge, new_badge, never) =
            (hash('a'), hash('b'), hash('c'), hash('d'), hash('e'));
        let all = vec![
            shared.clone(),
            first_badge.clone(),
            second_badge.clone(),
            new_badge.clone(),
            never.clone(),
        ];
        // two people share one photo; the first's badge is replaced, so the
        // log alone holds the old one
        let ann = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"photo": file('a'), "badge": file('b')}),
        ));
        let bo = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Person", true),
            json!({"photo": file('a'), "badge": file('c')}),
        ));
        created(&req(
            &mut s,
            "rebadge",
            OPERATOR,
            (&ann, false),
            json!({"badge": file('d')}),
        ));
        let held = |s: &Store| s.referenced(OPERATOR, &all).unwrap().unwrap();
        // a hash in the log keeps its bytes, the log being permanent; one
        // never written is held by nothing
        assert_eq!(
            held(&s),
            vec![
                shared.clone(),
                first_badge.clone(),
                second_badge.clone(),
                new_badge.clone()
            ]
        );
        // erased, a person's photo is held while another holds it, and by
        // nothing once the last is erased: every copy, rows and payloads,
        // gone (ADR-0211 decision 1)
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ann, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(held(&s).len(), 4);
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&bo, false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(held(&s), vec![first_badge, second_badge, new_badge]);
        // asked by an actor the store does not know, refused as maintain is
        assert_eq!(s.referenced("nobody", &all).unwrap(), Err("actor_known"));
    }

    #[test]
    fn a_satisfied_verdict_names_what_it_created() {
        const MADE: &str = r#"
module: made
categories: [live]
types:
  Order:
    attributes:
      note: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      place: { kind: initial, to: OPEN, effect: [ { create: { type: Line, transition: add, inputs: { order: this } } } ] }
      add_two:
        kind: internal
        from: [OPEN]
        effect:
          - create: { type: Line, transition: add, inputs: { order: this } }
          - create: { type: Line, transition: add, inputs: { order: this } }
      annotate: { kind: internal, from: [OPEN], required_inputs: [note] }
      extend: { kind: internal, from: [OPEN], proposable: true, effect: [ { create: { type: Line, transition: add, inputs: { order: this } } } ] }
  Line:
    attributes:
      order: { reference: Order }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [order] }
"#;
        let lib = Library::load(&[("made.yaml".into(), MADE.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let made = |v: &Verdict| match v {
            Verdict::Satisfied {
                object_id, created, ..
            } => (object_id.clone(), created.clone()),
            other => panic!("{other:?}"),
        };
        let lines = |s: &Store| -> Vec<String> {
            s.snapshot()
                .unwrap()
                .in_order()
                .unwrap()
                .into_iter()
                .filter(|o| o.type_ == "Line")
                .map(|o| o.id.clone())
                .collect()
        };
        // a creation names its own object first, then what its effect made
        let (order, created) = made(&req(&mut s, "place", OPERATOR, ("Order", true), json!({})));
        assert_eq!(created, vec![order.clone(), lines(&s)[0].clone()]);
        // a transition answers its own object's id, and names what it made,
        // in the order made (E16)
        let (id, created) = made(&req(
            &mut s,
            "add_two",
            OPERATOR,
            (&order, false),
            json!({}),
        ));
        assert_eq!((id, created), (order.clone(), lines(&s)[1..3].to_vec()));
        let (_, created) = made(&req(
            &mut s,
            "annotate",
            OPERATOR,
            (&order, false),
            json!({"note": "rush"}),
        ));
        assert!(created.is_empty());
        // a proposal filed is what filing creates, and its approval names
        // what the request it runs creates, the approval's own event first
        let r = Request {
            transition: "extend".into(),
            actor: OPERATOR.into(),
            object_id: Some(order.clone()),
            type_: None,
            inputs: BTreeMap::new(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let (proposal, created) = made(&request(&mut s, &r).unwrap().unwrap());
        assert_eq!(created, vec![proposal.clone()]);
        let (_, created) = made(&req(
            &mut s,
            "approve",
            OPERATOR,
            (&proposal, false),
            json!({}),
        ));
        assert_eq!(created, lines(&s)[3..].to_vec());
        assert_eq!(created.len(), 1);
    }

    #[test]
    fn a_second_pending_proposal_from_its_proposer_is_refused_naming_the_first() {
        let text = JOBS
            .replace(
                "      finish: { kind: external, from: [WORKING], to: DONE }",
                "      finish: { kind: external, from: [WORKING], to: DONE, proposable: true }",
            )
            .replace(
                "      annotate: { kind: internal, from: [OPEN], required_inputs: [note] }",
                "      annotate: { kind: internal, from: [OPEN], required_inputs: [note], proposable: true }",
            );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let propose = |s: &mut Store, actor: &str, xn: &str, expires_at: Option<i64>| {
            let r = Request {
                transition: xn.into(),
                actor: actor.into(),
                object_id: Some(job.clone()),
                type_: None,
                inputs: if xn == "annotate" {
                    [("note".to_string(), json!("why"))].into_iter().collect()
                } else {
                    BTreeMap::new()
                },
                occurred_at: None,
                propose: true,
                expires_at,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            request_told(s, &r).unwrap().unwrap()
        };
        let pending = Verdict::Unsatisfied {
            clause: "proposal_pending".into(),
            remedy: Some(Remedy::Dependent),
        };
        let (v, _) = propose(&mut s, OPERATOR, "finish", None);
        let first = created(&v);
        // the same proposer, transition and object: refused, naming the one
        // pending, which a reviewer's queue filled with (E32, ADR-0211)
        let (v, told) = propose(&mut s, OPERATOR, "finish", None);
        assert_eq!((v, told.objects), (pending.clone(), vec![first.clone()]));
        // another proposer's is their own record, and another transition is
        // another request
        created(&propose(&mut s, "ana", "finish", None).0);
        created(&propose(&mut s, OPERATOR, "annotate", None).0);
        // withdrawn, it is pending no longer, and the proposer files again
        created(&req(
            &mut s,
            "withdraw",
            OPERATOR,
            (&first, false),
            json!({}),
        ));
        let until = s.now + 60;
        let (v, _) = propose(&mut s, OPERATOR, "finish", Some(until));
        let expiring = created(&v);
        let (v, told) = propose(&mut s, OPERATOR, "finish", None);
        assert_eq!((v, told.objects), (pending, vec![expiring]));
        // past its expiry it can no longer be approved, so it holds nothing
        s.now += 60;
        created(&propose(&mut s, OPERATOR, "finish", None).0);
    }

    /// An erasure reaches a proposal on another object whose call passes an
    /// input into the erased object's personal attributes: a pending one is
    /// invalidated and a decided one keeps its state, each losing that input
    /// alone, and one whose call names another object keeps it
    /// (`DESIGN.md` §8, ADR-0299 decision 5, D715).
    #[test]
    fn an_erasure_reaches_a_proposal_on_another_object_its_call_names() {
        const CRM: &str = r#"
module: crm
categories: [live, closed]
types:
  Contact:
    attributes:
      email: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE }
      set_email: { kind: internal, from: [ACTIVE], required_inputs: [email], only_via: [Customer.update, Customer.update_all, Ticket.raise] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Ticket:
    attributes:
      about: { reference: Contact }
    states:
      RAISED: { category: live }
    transitions:
      raise: { kind: initial, to: RAISED, proposable: true, required_inputs: [about], inputs: { address: { type: string } }, effect: [ { call: { target: about, transition: set_email, inputs: { email: inputs.address } } } ] }
  Customer:
    attributes:
      contact: { reference: Contact }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [contact] }
      update: { kind: internal, from: [OPEN], proposable: true, inputs: { address: { type: string }, memo: { type: string } }, effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }
      update_all: { kind: internal, from: [OPEN], proposable: true, inputs: { addresses: { type: "string[]" } }, effect: [ { foreach: { item: a, array: inputs.addresses, limit: 5, steps: [ { call: { target: contact, transition: set_email, inputs: { email: a } } } ] } } ] }
"#;
        let lib = Library::load(&[("crm.yaml".into(), CRM.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(&mut s, "add", OPERATOR, ("Contact", true), json!({})));
        let bo = created(&req(&mut s, "add", OPERATOR, ("Contact", true), json!({})));
        let of_ana = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Customer", true),
            json!({"contact": ana}),
        ));
        let of_bo = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Customer", true),
            json!({"contact": bo}),
        ));
        let propose = |s: &mut Store, on: &str, address: &str| {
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
        // one pending at a time from one proposer (ADR-0211 decision 5)
        let rejected = propose(&mut s, &of_ana, "ana@example.net");
        created(&req(
            &mut s,
            "reject",
            OPERATOR,
            (&rejected, false),
            json!({}),
        ));
        let pending = propose(&mut s, &of_ana, "ana@example.org");
        let other = propose(&mut s, &of_bo, "bo@example.org");
        // a proposed creation, about each contact, and a loop's item
        let filed = |s: &mut Store, on: (&str, bool), xn: &str, inputs: Json| {
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: (!on.1).then(|| on.0.to_string()),
                type_: on.1.then(|| on.0.to_string()),
                inputs: inputs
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
        let raised = filed(
            &mut s,
            ("Ticket", true),
            "raise",
            json!({"about": ana, "address": "ana@example.com"}),
        );
        let raised_bo = filed(
            &mut s,
            ("Ticket", true),
            "raise",
            json!({"about": bo, "address": "bo@example.com"}),
        );
        let looped = filed(
            &mut s,
            (&of_ana, false),
            "update_all",
            json!({"addresses": ["ana@example.info"]}),
        );
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let w = s.snapshot().unwrap();
        let held = |id: &str| {
            let p = w.whole(id).unwrap().unwrap();
            (p.state.clone(), p.attr("inputs"))
        };
        assert_eq!(
            held(&pending),
            (
                "INVALIDATED".into(),
                Value::Text(r#"{"memo":"rang"}"#.into())
            )
        );
        assert_eq!(
            held(&rejected),
            ("REJECTED".into(), Value::Text(r#"{"memo":"rang"}"#.into()))
        );
        assert_eq!(
            held(&other),
            (
                "PENDING".into(),
                Value::Text(r#"{"address":"bo@example.org","memo":"rang"}"#.into())
            )
        );
        assert_eq!(
            held(&raised),
            (
                "INVALIDATED".into(),
                Value::Text(format!(r#"{{"about":"{ana}"}}"#))
            )
        );
        assert_eq!(held(&raised_bo).0, "PENDING");
        assert_eq!(
            held(&looped),
            ("INVALIDATED".into(), Value::Text("{}".into()))
        );
        drop(w);
        // and no event of either keeps the address
        for id in [&pending, &rejected, &raised, &looped] {
            let kept = serde_json::to_string(
                &s.history(id)
                    .unwrap()
                    .iter()
                    .map(|e| e.payload.clone())
                    .collect::<Vec<_>>(),
            )
            .unwrap();
            assert!(!kept.contains("ana@example"), "{id}: {kept}");
            crate::store::assert_log_folds(&s, id);
        }
    }

    #[test]
    fn a_proposal_is_filed_decided_and_invalidated_by_an_erasure() {
        let text = JOBS
            .replace(
                "      finish: { kind: external, from: [WORKING], to: DONE }",
                "      finish: { kind: external, from: [WORKING], to: DONE, proposable: true }\n      \
                 forget: { kind: erasure, inputs: { reason: { type: string } } }",
            )
            .replace(
                "      annotate: { kind: internal, from: [OPEN], required_inputs: [note] }",
                "      annotate: { kind: internal, from: [OPEN], required_inputs: [note], proposable: true }",
            )
            .replace(
                "      note: { type: string, optional: true }",
                "      note: { type: string, optional: true, personal: true }",
            );
        let lib = Library::load(&[("jobs.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix"}),
        ));
        let propose = |s: &mut Store, xn: &str, inputs: Json, expires_at: Option<i64>| {
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(job.clone()),
                type_: None,
                inputs: inputs
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
                occurred_at: None,
                propose: true,
                expires_at,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        // filing checks the transition and the inputs, not the state; a
        // transition not proposable is refused as such (ADR-0173)
        assert_eq!(
            propose(&mut s, "start", json!({}), None),
            Verdict::NotProposable
        );
        assert_eq!(
            propose(&mut s, "finish", json!({"bogus": 1}), None),
            Verdict::invalid_input([("bogus".to_string(), InputReason::UnknownInput)])
        );
        // an input left out that a generated guard refuses waits for approval
        assert!(matches!(
            propose(&mut s, "annotate", json!({}), None),
            Verdict::Satisfied { .. }
        ));
        let handover = created(&propose(&mut s, "finish", json!({}), None));
        // a pending proposal offers its decisions, guarded by nothing of their
        // own, and one no longer pending refuses them in its state (D535)
        let decisions = |s: &Store, actor: &str| {
            let w = s.snapshot().unwrap();
            crate::reads::availability(&w, actor, &handover)
                .unwrap()
                .unwrap()
                .into_iter()
                .filter(|o| o.creates.is_none())
                .map(|o| (o.transition, o.availability, o.verdict))
                .collect::<Vec<_>>()
        };
        let all = |a: crate::reads::Availability, v: Option<Verdict>| {
            ["approve", "reject", "withdraw"]
                .map(|x| (x.to_string(), a, v.clone()))
                .to_vec()
        };
        assert_eq!(
            decisions(&s, OPERATOR),
            all(crate::reads::Availability::Available, None)
        );
        assert_eq!(
            decisions(&s, "nobody"),
            all(
                crate::reads::Availability::Unavailable,
                Some(Verdict::Unsatisfied {
                    clause: "actor_known".into(),
                    remedy: Some(Remedy::Dependent),
                })
            )
        );
        // approved too soon, it is refused as the request would be, and waits
        assert_eq!(
            req(&mut s, "approve", OPERATOR, (&handover, false), json!({})),
            Verdict::Unavailable {
                state: "OPEN".into()
            }
        );
        assert_eq!(
            s.snapshot()
                .unwrap()
                .whole(&handover)
                .unwrap()
                .unwrap()
                .state,
            "PENDING"
        );
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "start",
            OPERATOR,
            (&job, false),
            json!({"engineer": &ana}),
        ));
        // approved, it is executed as the approver, its own event first
        let v = req(&mut s, "approve", OPERATOR, (&handover, false), json!({}));
        let Verdict::Satisfied {
            object_id, events, ..
        } = &v
        else {
            panic!("{v:?}");
        };
        assert_eq!(object_id, &job);
        let first = s.events(&events[..1]).unwrap().remove(0).unwrap();
        assert_eq!(
            (first.object_id.as_str(), first.transition.as_str()),
            (handover.as_str(), "approve")
        );
        // the approval is the cause of the request it runs (DESIGN.md §9)
        let ran = s.events(&events[1..2]).unwrap().remove(0).unwrap();
        assert_eq!((first.cause, ran.cause), (None, Some(first.position)));
        let w = s.snapshot().unwrap();
        assert_eq!(
            (
                w.whole(&job).unwrap().unwrap().state.as_str(),
                w.whole(&handover).unwrap().unwrap().state.as_str()
            ),
            ("DONE", "EXECUTED")
        );
        // a decided proposal is decided once, and offers no decision
        assert_eq!(
            req(&mut s, "reject", OPERATOR, (&handover, false), json!({})),
            Verdict::Unavailable {
                state: "EXECUTED".into()
            }
        );
        assert_eq!(
            decisions(&s, OPERATOR),
            all(
                crate::reads::Availability::Unavailable,
                Some(Verdict::Unavailable {
                    state: "EXECUTED".into()
                })
            )
        );
        // an expired one is not approved
        let other = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Other"}),
        ));
        let late = {
            let r = Request {
                transition: "annotate".into(),
                actor: OPERATOR.into(),
                object_id: Some(other.clone()),
                type_: None,
                inputs: [("note".to_string(), json!("ana's"))].into(),
                occurred_at: None,
                propose: true,
                expires_at: Some(s.now + 60),
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            created(&request(&mut s, &r).unwrap().unwrap())
        };
        s.now += 60;
        assert_eq!(
            req(&mut s, "approve", OPERATOR, (&late, false), json!({})),
            Verdict::Unavailable {
                state: "expired".into()
            }
        );
        // a read reports it expired, and offers its rejection and withdrawal,
        // not its approval (D717)
        {
            let w = s.snapshot().unwrap();
            let view = crate::reads::get(&w, &late).unwrap().unwrap();
            assert_eq!(view.object.state, "expired");
            let offers = crate::reads::availability(&w, OPERATOR, &late)
                .unwrap()
                .unwrap();
            let told = |xn: &str| {
                offers
                    .iter()
                    .find(|o| o.transition == xn)
                    .map(|o| o.verdict.clone())
                    .unwrap()
            };
            assert_eq!(
                told("approve"),
                Some(Verdict::Unavailable {
                    state: "expired".into()
                })
            );
            assert_eq!((told("reject"), told("withdraw")), (None, None));
        }
        // an erasure of its object invalidates it, and redacts its inputs
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&other, false),
            json!({"reason": "asked"}),
        ));
        let w = s.snapshot().unwrap();
        let p = w.whole(&late).unwrap().unwrap();
        assert_eq!(p.state, "INVALIDATED");
        let erasure = s.history(&other).unwrap().last().cloned().unwrap();
        let invalidated = s.history(&late).unwrap().last().cloned().unwrap();
        assert_eq!(invalidated.cause, Some(erasure.position));
        assert_eq!(p.attr("inputs"), Value::Text("{}".into()));
        assert_eq!(
            s.history(&late).unwrap()[0].payload["inputs"]["note"],
            Json::Null
        );
        // its inputs leave what its filing wrote, and the invalidation's
        // own record of them stays, so its log folds to its row (ADR-0209
        // decisions 1 and 2)
        assert_eq!(
            s.history(&late).unwrap()[0].payload["wrote"]["inputs"],
            Json::Null
        );
        drop(w);
        crate::store::assert_log_folds(&s, &late);
    }

    /// A correction's listed attribute is no value it changes for
    /// `occurred_within`, since it relabels the attribute's interval and
    /// opens none, whether an input or its effect writes it
    /// (`declaration-syntax.md` §4.2, ADR-0299 decision 5, D732): a crew
    /// moved since the time a correction is dated is corrected by an input
    /// and by an effect alike, where a move so dated is refused.
    #[test]
    fn a_backdated_correction_relabels_whether_an_input_or_its_effect_writes() {
        const FIXES: &str = r#"
module: crews
categories: [live, closed]
enumerations: { Crew: [NORTH, SOUTH, EAST] }
types:
  Job:
    attributes:
      crew: { type: Crew }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [crew] }
      move_crew: { kind: internal, from: [OPEN], required_inputs: [crew], backdating_limit: 1 day }
      fix_crew: { kind: internal, from: [OPEN], corrects: [crew], required_inputs: [crew], inputs: { reason: { type: string } }, backdating_limit: 1 day }
      fix_east: { kind: internal, from: [OPEN], corrects: [crew], inputs: { reason: { type: string } }, effect: [{ assign: { location: crew, expr: Crew.EAST } }], backdating_limit: 1 day }
"#;
        let lib = Library::load(&[("crews.yaml".into(), FIXES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let satisfied = |v: &Verdict| assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let mut jobs = Vec::new();
        for _ in 0..2 {
            jobs.push(created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Job", true),
                json!({"crew": "NORTH"}),
            )));
        }
        s.now += 3600;
        for j in &jobs {
            satisfied(&req(
                &mut s,
                "move_crew",
                OPERATOR,
                (j, false),
                json!({"crew": "SOUTH"}),
            ));
        }
        s.now += 3600;
        // after the jobs were opened, before their crews moved
        let when = s.now - 5400;
        let at = |s: &mut Store, xn: &str, j: &str, inputs: Json| {
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(j.into()),
                type_: None,
                inputs: inputs
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
                occurred_at: Some(when),
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        assert_eq!(
            at(&mut s, "move_crew", &jobs[0], json!({"crew": "EAST"})),
            Verdict::Unsatisfied {
                clause: "occurred_within".into(),
                remedy: Some(Remedy::SelfServiceable),
            }
        );
        satisfied(&at(
            &mut s,
            "fix_crew",
            &jobs[0],
            json!({"crew": "EAST", "reason": "mis-keyed"}),
        ));
        satisfied(&at(
            &mut s,
            "fix_east",
            &jobs[1],
            json!({"reason": "mis-keyed"}),
        ));
        let w = s.snapshot().unwrap();
        for j in &jobs {
            let o = w.whole(j).unwrap().unwrap();
            let spans = &o.held_parts().unwrap().spans["crew"];
            assert_eq!(
                (
                    spans.len(),
                    spans[1].value.clone(),
                    spans[1].corrected_by.is_some()
                ),
                (
                    2,
                    Value::Member {
                        enumeration: "Crew".into(),
                        member: "EAST".into()
                    },
                    true
                ),
                "{spans:?}"
            );
        }
    }

    /// The reference runner's correction cases (`flowrun.py`, `self_test`,
    /// "a correction replaces the wrong value"): a crew corrected relabels
    /// its interval, corrected back merges it, and a row begun after the
    /// corrected interval's start credits the corrected value however it is
    /// dated (`declaration-syntax.md` §6.4, §6.9).
    #[test]
    fn a_correction_relabels_the_interval_it_corrects() {
        const CREWS: &str = r#"
module: crews
categories: [live, closed]
enumerations: { Crew: [NORTH, SOUTH, EAST] }
types:
  Job:
    attributes:
      crew: { type: Crew }
      title: { type: string, optional: true }
    states:
      OPEN: { category: live }
      WORKING: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [crew] }
      start: { kind: external, from: [OPEN], to: WORKING, backdating_limit: 1 day }
      move_crew: { kind: internal, from: [OPEN, WORKING], required_inputs: [crew] }
      fix_crew: { kind: internal, from: [OPEN, WORKING], corrects: [crew], required_inputs: [crew], inputs: { reason: { type: string } } }
      fix_title: { kind: internal, from: any, corrects: [title], required_inputs: [title], inputs: { reason: { type: string } } }
"#;
        let crews = || {
            let lib = Library::load(&[("crews.yaml".into(), CREWS.into())]).unwrap();
            Store::sandbox(lib, 1_767_225_600).unwrap()
        };
        let crew = |c: &str| Value::Member {
            enumeration: "Crew".into(),
            member: c.into(),
        };
        let held_crew = |row: &Value| match row {
            Value::Row(f) => match f.get("held") {
                Some(Value::Row(h)) => h.get("crew").cloned().unwrap_or(Value::Absent),
                _ => Value::Absent,
            },
            _ => Value::Absent,
        };
        // a correction relabels the interval it corrects, marking it, and a
        // span or an event begun within it credits the corrected value
        let mut s = crews();
        let j = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"crew": "NORTH"}),
        ));
        created(&req(&mut s, "start", OPERATOR, (&j, false), json!({})));
        let fix = req(
            &mut s,
            "fix_crew",
            OPERATOR,
            (&j, false),
            json!({"crew": "SOUTH", "reason": "mis-keyed"}),
        );
        let Verdict::Satisfied { events, .. } = &fix else {
            panic!("{fix:?}");
        };
        let at = events[0];
        let w = s.snapshot().unwrap();
        let o = w.whole(&j).unwrap().unwrap();
        let t = w.lib.type_("Job").unwrap();
        let spans = &o.held_parts().unwrap().spans["crew"];
        assert_eq!(
            (spans.len(), spans[0].value.clone(), spans[0].corrected_by),
            (1, crew("SOUTH"), Some(at))
        );
        let states = crate::eval::interval_rows(&w, o, t, "state").unwrap();
        let working = states.last().unwrap();
        assert_eq!(held_crew(working), crew("SOUTH"));
        let Value::Row(f) = working else { panic!() };
        assert_eq!(f["corrected_by"], Value::Int(at));
        let rows: Vec<Value> = w
            .log()
            .unwrap()
            .filter(|e| e.object_id == j)
            .map(|e| crate::eval::transition_row(&w, o, w.parts(o).unwrap(), t, e).unwrap())
            .collect();
        // the original write's event is not changed, and the start credits
        // the corrected crew
        assert_eq!(
            rows.iter().map(held_crew).collect::<Vec<_>>(),
            [Value::Absent, crew("SOUTH"), crew("SOUTH")]
        );
        // the correction's event names the attribute, the value it replaces,
        // the new value, the span it corrects and the reason
        let e = w.log().unwrap().find(|e| e.position == at).unwrap();
        assert_eq!(e.source, "corrected");
        assert_eq!(
            (
                e.payload["corrected"]["crew"].clone(),
                e.payload["reason"].clone()
            ),
            (
                json!({"replaced": "NORTH", "value": "SOUTH", "span": spans[0].entered_position}),
                json!("mis-keyed")
            )
        );
        drop(w);
        // a crew moved by mistake and corrected back: the relabelled interval
        // merges with the one before it, which leaves the index, and the
        // correction's own row credits the corrected crew
        let mut s = crews();
        let j = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"crew": "NORTH"}),
        ));
        s.now += 3600;
        created(&req(
            &mut s,
            "move_crew",
            OPERATOR,
            (&j, false),
            json!({"crew": "SOUTH"}),
        ));
        s.now += 3600;
        created(&req(
            &mut s,
            "fix_crew",
            OPERATOR,
            (&j, false),
            json!({"crew": "NORTH", "reason": "never moved"}),
        ));
        let w = s.snapshot().unwrap();
        let o = w.whole(&j).unwrap().unwrap();
        let t = w.lib.type_("Job").unwrap();
        let spans = &o.held_parts().unwrap().spans["crew"];
        assert_eq!(
            (
                spans.len(),
                spans[0].value.clone(),
                spans[0].left_at,
                spans[0].corrected_by.is_some()
            ),
            (1, crew("NORTH"), None, true)
        );
        let last = w.log().unwrap().rfind(|e| e.object_id == j).unwrap();
        assert_eq!(
            held_crew(&crate::eval::transition_row(&w, o, w.parts(o).unwrap(), t, last).unwrap()),
            crew("NORTH")
        );
        drop(w);
        // a span and an event begun after the corrected interval's start,
        // though dated before it, credit the corrected value: `.held` is read
        // at the position of the transition that began a row (§6.9)
        let mut s = crews();
        let j = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"crew": "NORTH"}),
        ));
        s.now += 7200;
        created(&req(
            &mut s,
            "move_crew",
            OPERATOR,
            (&j, false),
            json!({"crew": "SOUTH"}),
        ));
        let dated = Request {
            transition: "start".into(),
            actor: OPERATOR.into(),
            object_id: Some(j.clone()),
            type_: None,
            inputs: BTreeMap::new(),
            occurred_at: Some(s.now - 3600),
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        created(&request(&mut s, &dated).unwrap().unwrap());
        created(&req(
            &mut s,
            "fix_crew",
            OPERATOR,
            (&j, false),
            json!({"crew": "EAST", "reason": "mis-keyed"}),
        ));
        let w = s.snapshot().unwrap();
        let o = w.whole(&j).unwrap().unwrap();
        let t = w.lib.type_("Job").unwrap();
        let states = crate::eval::interval_rows(&w, o, t, "state").unwrap();
        let start = w.log().unwrap().find(|e| e.transition == "start").unwrap();
        assert_eq!(
            (
                held_crew(states.last().unwrap()),
                held_crew(
                    &crate::eval::transition_row(&w, o, w.parts(o).unwrap(), t, start).unwrap()
                ),
                o.held_parts().unwrap().spans["crew"]
                    .iter()
                    .map(|sp| sp.value.clone())
                    .collect::<Vec<_>>()
            ),
            (
                crew("EAST"),
                crew("EAST"),
                vec![crew("NORTH"), crew("EAST")]
            )
        );
        // a row's .corrected_by is read where a correction changed its value
        // or its .held, and absent elsewhere
        let read = Evaluator::new(&w, Some(t), Some(&j))
            .eval(
                &crate::expr::parse("count(i in this.intervals where i.corrected_by is not null)")
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(read, Value::Int(1));
        // an untracked attribute has no interval: its correction changes its
        // value and its event, naming no span
        created(&req(
            &mut s,
            "fix_title",
            OPERATOR,
            (&j, false),
            json!({"title": "Fix", "reason": "typo"}),
        ));
        let last = s.history(&j).unwrap().last().cloned().unwrap();
        assert_eq!(
            last.payload["corrected"]["title"],
            json!({"replaced": null, "value": "Fix", "span": null})
        );
    }

    /// A rule recording what it reads is evaluated whole (`DESIGN.md` §6,
    /// ADR-0158): the side of an `and` or an `or` that does not decide, and
    /// an `all`'s elements after one fails, are evaluated for the record,
    /// each evaluator's answer consulted by the call and its argument; and
    /// the verdict is the one stopping early would give, an evaluator the
    /// deciding side never needed leaving its remedy its own (ADR-0138).
    /// A uniqueness check reads its family as a type scan does (ADR-0088,
    /// ADR-0158): an event records the scan under the invariant's name, empty
    /// where the value is unique, and a refused duplicate's attempt row
    /// records the object it collided with, at the version read.
    #[test]
    fn a_uniqueness_check_records_the_scan_it_made() {
        let mut s = store();
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let bob = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "bob"}),
        ));
        let added = s.history(&bob).unwrap().pop().unwrap();
        assert_eq!(added.reads["scans"]["login_unique"], json!({"User": []}));
        assert!(matches!(
            req(
                &mut s,
                "add",
                OPERATOR,
                ("User", true),
                json!({"login": "ana"})
            ),
            Verdict::InvariantViolated { .. }
        ));
        let w = s.snapshot().unwrap();
        let refused = &w.attempts().unwrap().last().unwrap().reads;
        assert_eq!(
            refused["scans"]["login_unique"],
            json!({ "User": [ana.clone()] })
        );
        assert_eq!(
            refused["objects"][&ana],
            json!(w.whole(&ana).unwrap().unwrap().version)
        );
    }

    #[test]
    fn a_rule_is_evaluated_whole_for_its_record_and_decides_as_before() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
evaluators:
  vault:
    functions:
      cleared: { arguments: { n: { type: int } } }
types:
  Order:
    attributes:
      n: { type: int }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      small_and_cleared: { expression: n < 10 and vault.cleared(n), remedy: self_serviceable }
      big_or_cleared: { expression: n >= 10 or vault.cleared(n), remedy: dependent }
      every_cleared: { expression: "all(o in Order: vault.cleared(o.n))", remedy: dependent }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [n] }
      ship: { kind: external, from: [OPEN], to: DONE, guards: { small_and_cleared: deny } }
      send: { kind: external, from: [OPEN], to: DONE, guards: { big_or_cleared: deny } }
      note: { kind: internal, from: [OPEN], guards: { every_cleared: audit } }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let open = |s: &mut Store, n: i64| {
            created(&req(
                s,
                "open",
                OPERATOR,
                ("Order", true),
                json!({ "n": n }),
            ))
        };
        let (one, two, big) = (open(&mut s, 1), open(&mut s, 2), open(&mut s, 20));
        // the size decides, and the sandbox has no answer for the vault, which
        // only the record would ask: it consults nothing rather than stopping
        // the request, as stopping early never asks it
        assert_eq!(
            req(&mut s, "ship", OPERATOR, (&big, false), json!({})),
            Verdict::Unsatisfied {
                clause: "small_and_cleared".into(),
                remedy: Some(Remedy::SelfServiceable),
            }
        );
        assert!(
            s.snapshot()
                .unwrap()
                .attempts()
                .unwrap()
                .last()
                .unwrap()
                .consulted["small_and_cleared"]
                .get("values")
                .is_none_or(|v| v.as_object().is_none_or(|m| m.is_empty()))
        );
        // where it decides, a call with no answer still stops the request
        assert!(
            request(
                &mut s,
                &Request {
                    transition: "ship".into(),
                    actor: OPERATOR.into(),
                    object_id: Some(one.clone()),
                    type_: None,
                    inputs: BTreeMap::new(),
                    occurred_at: None,
                    propose: false,
                    expires_at: None,
                    expected_version: None,
                    target_version: None,
                    principal: None,
                    idempotency_key: None,
                    context: None,
                }
            )
            .unwrap()
            .is_err()
        );
        // the size decides; the vault, asked for the record, did not answer,
        // and the refusal keeps the guard's own remedy
        s.answers
            .insert("vault.cleared".into(), "unanswered".into());
        assert_eq!(
            req(&mut s, "ship", OPERATOR, (&big, false), json!({})),
            Verdict::Unsatisfied {
                clause: "small_and_cleared".into(),
                remedy: Some(Remedy::SelfServiceable),
            }
        );
        let w = s.snapshot().unwrap();
        let row = w.attempts().unwrap().last().unwrap();
        assert!(!row.unknown);
        assert_eq!(
            row.consulted["small_and_cleared"]["values"],
            json!({ "vault.cleared(20)": "unanswered" })
        );
        drop(w);
        // the size decides again, and the vault's answer is on the event
        s.answers
            .insert("vault.cleared".into(), "unsatisfied".into());
        assert_eq!(
            created(&req(&mut s, "send", OPERATOR, (&big, false), json!({}))),
            big
        );
        let sent = s.history(&big).unwrap().pop().unwrap();
        assert_eq!(
            sent.payload["consulted"]["big_or_cleared"]["values"],
            json!({ "vault.cleared(20)": "unsatisfied" })
        );
        // the first order fails, and every order is asked for all the same
        assert_eq!(
            created(&req(&mut s, "note", OPERATOR, (&one, false), json!({}))),
            one
        );
        let noted = s.history(&one).unwrap().pop().unwrap();
        assert_eq!(
            noted.payload["consulted"]["every_cleared"]["values"],
            json!({ "vault.cleared(1)": "unsatisfied", "vault.cleared(2)": "unsatisfied", "vault.cleared(20)": "unsatisfied" })
        );
        assert_eq!(
            noted.reads["scans"]["every_cleared"]["Order"],
            json!(
                [big.clone(), one.clone(), two.clone()]
                    .iter()
                    .collect::<BTreeSet<_>>()
            )
        );
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.attempts().unwrap().last().unwrap().clause.as_deref(),
            Some("every_cleared")
        );
    }

    /// Idempotency (`DESIGN.md` §6 step 2, ADR-0041, ADR-0076, ADR-0077): a
    /// key its actor applied replays that request's verdict, marked so and
    /// writing nothing, whatever version the retry names; a different
    /// request under it is a fault, logged as `self_serviceable`; a key is
    /// its actor's alone; a refused request records nothing, so its key
    /// stays free; and an actor the store does not know replays nothing.
    #[test]
    fn a_key_replays_what_it_applied_and_refuses_another_request() {
        let mut s = store();
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let keyed = |actor: &str,
                     xn: &str,
                     object: Option<&str>,
                     inputs: Json,
                     version: Option<i64>,
                     key: &str| Request {
            transition: xn.into(),
            actor: actor.into(),
            object_id: object.map(str::to_string),
            type_: object.is_none().then(|| "Job".to_string()),
            inputs: inputs
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: version,
            target_version: None,
            principal: None,
            idempotency_key: Some(key.to_string()),
            context: None,
        };
        let counts = |s: &Store| {
            let w = s.snapshot().unwrap();
            (
                w.in_order().unwrap().len(),
                w.log().unwrap().count(),
                w.attempts().unwrap().len(),
            )
        };
        // applied, then replayed: the same verdict, marked, nothing written
        let open = keyed(OPERATOR, "open", None, json!({"title": "Fix"}), None, "k1");
        let first = request(&mut s, &open).unwrap().unwrap();
        let Verdict::Satisfied {
            object_id: job,
            version,
            events,
            created,
            replayed: false,
            ..
        } = first.clone()
        else {
            panic!("{first:?}")
        };
        // a creation names what it created, its own object, and its replay
        // names it again, read from its events (ADR-0211 decision 3)
        assert_eq!(created, vec![job.clone()]);
        let before = counts(&s);
        assert_eq!(
            request(&mut s, &open).unwrap().unwrap(),
            Verdict::Satisfied {
                object_id: job.clone(),
                version,
                events,
                created,
                flags: Vec::new(),
                replayed: true,
            }
        );
        assert_eq!(counts(&s), before);
        // a retry names the version the original was checked against, now
        // moved: it replays, and is not stale
        let start = keyed(
            OPERATOR,
            "start",
            Some(&job),
            json!({"engineer": ana}),
            Some(1),
            "k2",
        );
        let started = request(&mut s, &start).unwrap().unwrap();
        let Verdict::Satisfied { flags, .. } = &started else {
            panic!("{started:?}")
        };
        // the warning it raised is replayed with it
        assert_eq!(flags.len(), 1);
        let again = request(&mut s, &start).unwrap().unwrap();
        assert!(
            matches!(&again, Verdict::Satisfied { replayed: true, flags: f, .. } if f == flags)
        );
        // whatever version the retry names
        let mut renamed = start.clone();
        renamed.expected_version = Some(7);
        assert!(matches!(
            request(&mut s, &renamed).unwrap().unwrap(),
            Verdict::Satisfied { replayed: true, .. }
        ));
        // but a different occurred time is another request
        let mut dated = start.clone();
        dated.occurred_at = Some(1_767_225_000);
        assert_eq!(
            request(&mut s, &dated).unwrap(),
            Err(NoVerdict::KeyReused { key: "k2".into() })
        );
        // a different request under the key is a fault, logged, and writes
        // nothing
        let before = counts(&s);
        let other = keyed(
            OPERATOR,
            "estimate",
            Some(&job),
            json!({"hours": 3}),
            None,
            "k2",
        );
        assert_eq!(
            request(&mut s, &other).unwrap(),
            Err(NoVerdict::KeyReused { key: "k2".into() })
        );
        assert_eq!(counts(&s), (before.0, before.1, before.2 + 1));
        let w = s.snapshot().unwrap();
        let row = w.attempts().unwrap().last().unwrap();
        assert_eq!(
            (
                row.verdict.as_str(),
                row.remedy.as_str(),
                row.clause.as_deref()
            ),
            ("key_reused", "self_serviceable", None)
        );
        drop(w);
        // a key is its actor's: another actor's identical key applies anew
        let anas = keyed("ana", "open", None, json!({"title": "Fix"}), None, "k1");
        let Verdict::Satisfied {
            object_id: second,
            replayed: false,
            ..
        } = request(&mut s, &anas).unwrap().unwrap()
        else {
            panic!("ana's own key applies")
        };
        assert_ne!(second, job);
        // a refused request records nothing: its retry is refused afresh,
        // and the key then applies another request
        let big = keyed(
            OPERATOR,
            "estimate",
            Some(&job),
            json!({"hours": 20}),
            None,
            "k3",
        );
        for _ in 0..2 {
            assert!(matches!(
                request(&mut s, &big).unwrap().unwrap(),
                Verdict::Unsatisfied { .. }
            ));
        }
        let small = keyed(
            OPERATOR,
            "estimate",
            Some(&job),
            json!({"hours": 4}),
            None,
            "k3",
        );
        assert!(matches!(
            request(&mut s, &small).unwrap().unwrap(),
            Verdict::Satisfied {
                replayed: false,
                ..
            }
        ));
        // once applied, a body differing in its inputs alone is another request
        assert_eq!(
            request(&mut s, &big).unwrap(),
            Err(NoVerdict::KeyReused { key: "k3".into() })
        );
        // an actor the store does not know has applied nothing
        let stranger = keyed("nobody", "open", None, json!({"title": "Fix"}), None, "k1");
        assert!(matches!(
            request(&mut s, &stranger).unwrap().unwrap(),
            Verdict::Unsatisfied { ref clause, .. } if clause == "actor_known"
        ));
    }

    /// An object's uniqueness failures come by attribute in declaration
    /// order, an external identifier's among the declared ones, as
    /// `DESIGN.md` §5.5 orders them: an identifier declared first is named
    /// first, and the refusal's remedy is the first named invariant's.
    #[test]
    fn uniqueness_failures_come_by_attribute_an_identifier_among_them() {
        let text = r#"
module: parts
categories: [live]
types:
  Part:
    attributes:
      ref: { type: string, external: ledger }
      code: { type: string, unique: true }
    states:
      KEPT: { category: live }
    transitions:
      add: { kind: initial, to: KEPT, required_inputs: [ref, code] }
"#;
        let lib = Library::load(&[("parts.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let add = |s: &mut Store| {
            req(
                s,
                "add",
                OPERATOR,
                ("Part", true),
                json!({"ref": "L-1", "code": "c1"}),
            )
        };
        created(&add(&mut s));
        let v = add(&mut s);
        let Verdict::InvariantViolated { failures, .. } = &v else {
            panic!("{v:?}")
        };
        let named: Vec<&str> = failures
            .iter()
            .filter(|f| f.object_id.is_none())
            .map(|f| f.invariant.as_str())
            .collect();
        assert_eq!(named, ["ref_unique", "code_unique"], "{v:?}");
    }

    /// An event records every input its transition took, declared ones
    /// with those that write an attribute (`storage-schema.md` §4); an
    /// erasure redacts each one personal under the transition its event
    /// recorded, marked so or flowing into a personal attribute, and keeps a
    /// same-named input another transition does not mark (§9 step 8).
    #[test]
    fn an_event_records_every_input_and_an_erasure_redacts_the_personal_ones() {
        const NOTES: &str = r#"
module: notes
categories: [live, closed]
types:
  Job:
    attributes:
      title: { type: string }
      owner_name: { type: string, optional: true, personal: true }
    states:
      OPEN: { category: live }
      HELD: { category: live }
    conditions:
      explained: { expression: inputs.why is not null, remedy: self_serviceable }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title], optional_inputs: [owner_name] }
      remark: { kind: internal, from: [OPEN], inputs: { memo: { type: string, personal: true }, why: { type: string } }, guards: { explained: deny } }
      log: { kind: internal, from: [OPEN], inputs: { memo: { type: string } } }
      sign: { kind: internal, from: [OPEN], inputs: { signer: { type: string } }, effect: [ { assign: { location: owner_name, expr: inputs.signer } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
      fix: { kind: assertion, to: [HELD], inputs: { reason: { type: string, personal: true } } }
"#;
        let lib = Library::load(&[("notes.yaml".into(), NOTES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "owner_name": "Dana"}),
        ));
        for (xn, inputs) in [
            (
                "remark",
                json!({"memo": "Dana's private note", "why": "audit"}),
            ),
            ("log", json!({"memo": "a shared note"})),
            ("sign", json!({"signer": "Dana D."})),
        ] {
            created(&req(&mut s, xn, OPERATOR, (&job, false), inputs));
        }
        let inputs = |s: &Store| -> Vec<(String, Json)> {
            s.history(&job)
                .unwrap()
                .into_iter()
                .map(|e| (e.transition, e.payload["inputs"].clone()))
                .collect()
        };
        // every input recorded, declared ones and personal ones included
        assert_eq!(
            inputs(&s),
            [
                (
                    "open".to_string(),
                    json!({"title": "Fix", "owner_name": "Dana"})
                ),
                (
                    "remark".to_string(),
                    json!({"memo": "Dana's private note", "why": "audit"})
                ),
                ("log".to_string(), json!({"memo": "a shared note"})),
                ("sign".to_string(), json!({"signer": "Dana D."})),
            ]
        );
        // an override's personal reason is recorded with its inputs, and no
        // read of its transition takes it from there
        created(&req(
            &mut s,
            "fix",
            OPERATOR,
            (&job, false),
            json!({"to": "HELD", "reason": "Dana asked"}),
        ));
        {
            let w = s.snapshot().unwrap();
            let o = w.whole(&job).unwrap().unwrap();
            let t = w.lib.type_("Job").unwrap();
            let e = w.log().unwrap().rfind(|e| e.transition == "fix").unwrap();
            assert_eq!(e.payload["inputs"]["reason"], json!("Dana asked"));
            let Value::Row(row) =
                crate::eval::transition_row(&w, o, w.parts(o).unwrap(), t, e).unwrap()
            else {
                panic!("a transition's row")
            };
            assert_eq!(row.get("reason"), Some(&Value::Absent));
        }
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&job, false),
            json!({"reason": "request"}),
        ));
        // the personal ones redacted where they were personal, the rest kept
        let after = inputs(&s);
        assert_eq!(
            &after[..4],
            [
                (
                    "open".to_string(),
                    json!({"title": "Fix", "owner_name": null})
                ),
                ("remark".to_string(), json!({"memo": null, "why": "audit"})),
                ("log".to_string(), json!({"memo": "a shared note"})),
                ("sign".to_string(), json!({"signer": null})),
            ]
        );
    }

    /// A transition `only_via: [any]` is taken by any other transition, of
    /// any type, a creation's and a call's, and refused to a direct request,
    /// so a module imported says "only as a consequence" without naming its
    /// importers, which the import order forbade it to (issue #25,
    /// ADR-0217); the core's checker takes both modules.
    #[test]
    fn a_transition_only_via_any_is_taken_by_any_other() {
        const PEOPLE: &str = r#"
module: people
categories: [live, closed]
types:
  Absence:
    description: When someone is away.
    tracking: record
    attributes:
      starts_at: { type: timestamp }
      ends_at: { type: timestamp }
    states:
      AWAY: { description: Away., category: live }
      OVER: { description: Over., category: closed, final: true }
    transitions:
      open: { kind: initial, to: AWAY, description: Opens it., required_inputs: [starts_at, ends_at], only_via: [any] }
      close: { kind: external, from: AWAY, to: OVER, description: Closes it., only_via: [any] }
"#;
        const LEAVE: &str = r#"
module: leave
imports: { people: [Absence] }
categories: [live, closed]
types:
  Leave:
    description: Leave asked for, which opens an absence.
    tracking: record
    attributes:
      starts_at: { type: timestamp }
      ends_at: { type: timestamp }
      away: { reference: Absence, optional: true }
    states:
      ASKED: { description: Asked., category: live }
      WITHDRAWN: { description: Withdrawn., category: closed, final: true }
    transitions:
      ask:
        kind: initial
        to: ASKED
        description: Asks for leave, opening its absence.
        required_inputs: [starts_at, ends_at]
        effect:
          - create: { type: Absence, transition: open, inputs: { starts_at: inputs.starts_at, ends_at: inputs.ends_at }, result: made }
          - assign: { location: away, expr: made }
      withdraw:
        kind: external
        from: ASKED
        to: WITHDRAWN
        description: Withdraws the leave, closing its absence.
        effect:
          - call: { target: away, transition: close }
"#;
        let files = [
            ("people.yaml".to_string(), PEOPLE.to_string()),
            ("leave.yaml".to_string(), LEAVE.to_string()),
        ];
        let found = crate::check::check(&files, &BTreeMap::new());
        assert!(
            found
                .iter()
                .all(|f| f.severity != crate::check::Severity::Fatal),
            "{found:?}"
        );
        let lib = Library::load(&files).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let span = json!({"starts_at": "2026-01-05T00:00:00Z", "ends_at": "2026-01-09T00:00:00Z"});
        assert!(
            matches!(
                req(&mut s, "open", OPERATOR, ("Absence", true), span.clone()),
                Verdict::NotRequestable { .. }
            ),
            "requested directly"
        );
        let leave = created(&req(&mut s, "ask", OPERATOR, ("Leave", true), span));
        let w = s.snapshot().unwrap();
        let Value::Object(away) = w.whole(&leave).unwrap().unwrap().attr("away") else {
            panic!("an absence opened")
        };
        assert_eq!(w.whole(&away).unwrap().unwrap().state, "AWAY");
        drop(w);
        assert!(matches!(
            req(&mut s, "close", OPERATOR, (&away, false), json!({})),
            Verdict::NotRequestable { .. }
        ));
        created(&req(
            &mut s,
            "withdraw",
            OPERATOR,
            (&leave, false),
            json!({}),
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(w.whole(&away).unwrap().unwrap().state, "OVER");
    }

    /// A type's own member named like one an object answers by a path,
    /// added after format 1, is the type's: a retry counter named `attempts`
    /// is read as the counter, by its bare name and by a path (issue #22,
    /// ADR-0216); a type declaring none keeps the object's own.
    #[test]
    fn an_attribute_named_like_a_later_member_is_the_types() {
        const JOBS: &str = r#"
module: jobs
categories: [live, closed]
types:
  Job:
    attributes:
      attempts: { type: int, default: 0 }
    states:
      QUEUED: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      never_tried: { expression: attempts == 0, remedy: unreachable_from_here }
      tried_once: { expression: this.attempts == 1, remedy: unreachable_from_here }
    transitions:
      queue: { kind: initial, to: QUEUED }
      retry: { kind: internal, from: QUEUED, effect: [ { assign: { location: attempts, expr: attempts + 1 } } ] }
      finish_untried: { kind: external, from: QUEUED, to: DONE, guards: { never_tried: deny } }
      finish_tried: { kind: external, from: QUEUED, to: DONE, guards: { tried_once: deny } }
  Note:
    attributes:
      text: { type: string }
    states:
      KEPT: { category: live }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
"#;
        let lib = Library::load(&[("jobs.yaml".into(), JOBS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let fresh = created(&req(&mut s, "queue", OPERATOR, ("Job", true), json!({})));
        created(&req(
            &mut s,
            "finish_untried",
            OPERATOR,
            (&fresh, false),
            json!({}),
        ));
        let job = created(&req(&mut s, "queue", OPERATOR, ("Job", true), json!({})));
        created(&req(&mut s, "retry", OPERATOR, (&job, false), json!({})));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&job).unwrap().unwrap().attr("attempts"),
            Value::Int(1)
        );
        drop(w);
        created(&req(
            &mut s,
            "finish_tried",
            OPERATOR,
            (&job, false),
            json!({}),
        ));
        // the object's own attempt log where the type declares no member of
        // the name
        let note = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"text": "x"}),
        ));
        let w = s.snapshot().unwrap();
        let o = w.whole(&note).unwrap().unwrap();
        let t = w.lib.type_("Note").unwrap();
        let e = crate::expr::parse("this.attempts").unwrap();
        let v = crate::eval::Evaluator::new(&w, Some(t), Some(&o.id))
            .eval(&e)
            .unwrap();
        assert_eq!(v, Value::Set(Vec::new()), "the attempt log, none refused");
    }

    /// Every member the lists name is answered as the object's own on a type
    /// that declares none of its name, and every other name falls to the
    /// type's members: the lists and the evaluator cannot drift apart, as
    /// check 33's list had from the evaluator's (issue #22, ADR-0216).
    #[test]
    fn every_listed_member_is_answered_and_no_other() {
        const PLAIN: &str = "module: plain\ncategories: [live]\ntypes:\n  Thing:\n    attributes:\n      name: { type: string }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [name] }\n";
        let lib = Library::load(&[("plain.yaml".into(), PLAIN.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let thing = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Thing", true),
            json!({"name": "a"}),
        ));
        let w = s.snapshot().unwrap();
        let t = w.lib.type_("Thing").unwrap();
        let ask = |m: &str| {
            let e = crate::expr::parse(&format!("this.{m}")).unwrap();
            crate::eval::Evaluator::new(&w, Some(t), Some(&thing)).eval(&e)
        };
        let unknown = |r: &Result<Value, NotRun>| matches!(r, Err(NotRun::Unsupported(w)) if w.contains("the member `Thing."));
        for m in crate::eval::OBJECT_MEMBERS
            .iter()
            .chain(crate::eval::YIELDING_MEMBERS)
            .chain(&["state"])
        {
            let r = ask(m);
            assert!(!unknown(&r), "{m}: {r:?}");
        }
        assert!(unknown(&ask("nothing_of_the_kind")));
        assert!(matches!(ask("name"), Ok(Value::Text(n)) if n == "a"));
    }

    /// An erased actor's identity leaves a correction's record of an
    /// identity attribute, what it replaced and what it wrote, each by the
    /// actor's object id, matched in any case of its ASCII letters, as it
    /// leaves the attribute and the inputs that sent it (the audit's
    /// personal data S17, ADR-0203 decision 1).
    #[test]
    fn an_erased_identity_leaves_a_corrections_record() {
        const HANDED: &str = r#"
module: handed
categories: [live, closed]
types:
  Person:
    attributes:
      login: { type: identity, actor_kind: human, unique: true, personal: true, optional: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Memo:
    attributes:
      owner: { type: identity, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      write: { kind: initial, to: OPEN, optional_inputs: [owner] }
      fix_owner: { kind: internal, from: [OPEN], corrects: [owner], required_inputs: [owner], inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("handed.yaml".into(), HANDED.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let person = |s: &mut Store, login: &str| {
            created(&req(
                s,
                "add",
                OPERATOR,
                ("Person", true),
                json!({"login": login}),
            ))
        };
        let ann = person(&mut s, "ann.secret@corp.example");
        let bea = person(&mut s, "bea.secret@corp.example");
        let memo = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Memo", true),
            json!({"owner": "ann.secret@corp.example"}),
        ));
        created(&req(
            &mut s,
            "fix_owner",
            OPERATOR,
            (&memo, false),
            json!({"owner": "Bea.Secret@CORP.example", "reason": "the wrong person"}),
        ));
        let fixed = |s: &Store| {
            s.history(&memo)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == "fix_owner")
                .unwrap()
                .payload["corrected"]["owner"]
                .clone()
        };
        assert_eq!(fixed(&s)["replaced"], json!("ann.secret@corp.example"));
        for (who, erased) in [(&ann, "ann"), (&bea, "bea")] {
            created(&req(
                &mut s,
                "forget",
                OPERATOR,
                (who, false),
                json!({"reason": "asked"}),
            ));
            let log: Vec<String> = s
                .connection()
                .prepare("SELECT payload FROM of_event")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert!(
                log.iter()
                    .all(|p| !p.to_lowercase().contains(&format!("{erased}.secret"))),
                "{log:?}"
            );
        }
        let fixed = fixed(&s);
        assert_eq!(
            (&fixed["replaced"], &fixed["value"]),
            (&json!(ann), &json!(bea))
        );
        crate::store::assert_log_folds(&s, &memo);
    }

    /// An erasure's rewrite leaves a payload as the engine wrote it, each
    /// erased value null and no key moved, on either backend, since
    /// PostgreSQL's `jsonb` gives its keys in its own order, the shortest
    /// first (records F6); values compared as JSON cannot see it, a map's
    /// equality ignoring its order.
    #[test]
    fn an_erasure_keeps_a_payload_as_it_was_written() {
        const NOTES: &str = r#"
module: notes
categories: [live, closed]
types:
  Job:
    attributes:
      title: { type: string }
      owner_name: { type: string, optional: true, personal: true }
      ab: { type: string, optional: true, personal: true }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title], optional_inputs: [owner_name, ab] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("notes.yaml".into(), NOTES.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let job = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Job", true),
            json!({"title": "Fix", "owner_name": "Dana Q", "ab": "Zed Q"}),
        ));
        let text = |s: &Store| -> String {
            s.connection()
                .query_row(
                    "SELECT payload FROM of_event WHERE object_id = ?1 AND transition = 'open'",
                    crate::db::params![job],
                    |r| r.get(0),
                )
                .unwrap()
        };
        let before = text(&s);
        assert!(
            before.contains("\"Dana Q\"") && before.contains("\"Zed Q\""),
            "{before}"
        );
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&job, false),
            json!({"reason": "request"}),
        ));
        assert_eq!(
            text(&s),
            before
                .replace("\"Dana Q\"", "null")
                .replace("\"Zed Q\"", "null")
        );
    }

    /// An event names each flag its transition raised, in the shape a
    /// verdict tells a flag: the clause as its transition names it, its
    /// remedy, whether it was unknown and the objects its remedy points at,
    /// so which warning a
    /// request passed outlives the prune of its attempt rows; a call's flag
    /// is on the call's event, and an event that raised none names none.
    /// An erasure and `export` keep them (`DESIGN.md` §5.5, ADR-0111,
    /// ADR-0288). On both backends.
    #[test]
    fn an_event_names_the_flags_its_transition_raised() {
        const SENT: &str = r#"
module: sent
categories: [live, closed]
types:
  Line:
    attributes:
      checked: { type: bool, default: false }
    states:
      OPEN: { category: live }
      PACKED: { category: closed, final: true }
    conditions:
      was_checked: { expression: checked, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN }
      pack: { kind: external, from: [OPEN], to: PACKED, guards: { was_checked: warn } }
  Order:
    attributes:
      line: { reference: Line }
      weight: { type: int, optional: true }
      recipient: { type: string, optional: true, personal: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    conditions:
      line_checked: { expression: line.checked, remedy: dependent }
      light: { expression: weight < 30, remedy: self_serviceable }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [line], optional_inputs: [weight, recipient] }
      ship: { kind: external, from: [OPEN], to: DONE, optional_inputs: [recipient], guards: { line_checked: warn, light: warn }, effect: [ { call: { target: line, transition: pack } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("sent.yaml".into(), SENT.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let line = created(&req(&mut s, "add", OPERATOR, ("Line", true), json!({})));
        let order = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Order", true),
            json!({"line": line}),
        ));
        let Verdict::Satisfied { events, flags, .. } = req(
            &mut s,
            "ship",
            OPERATOR,
            (&order, false),
            json!({"recipient": "Dana Q"}),
        ) else {
            panic!("a warning refuses nothing")
        };
        // the caller is told every flag, a call's qualified
        assert_eq!(
            flags.iter().map(|f| f.clause.as_str()).collect::<Vec<_>>(),
            ["line_checked", "light", "Line.was_checked"]
        );
        let shipped = json!([
            {"clause": "line_checked", "remedy": "dependent", "unknown": false, "objects": [line]},
            // an absent weight compared is unknown, never false (§8.2)
            {"clause": "light", "remedy": "self_serviceable", "unknown": true, "objects": []}
        ]);
        let packed = json!([
            {"clause": "was_checked", "remedy": "self_serviceable", "unknown": false, "objects": []}
        ]);
        let evs: Vec<_> = s.events(&events).unwrap().into_iter().flatten().collect();
        assert_eq!(
            evs.iter()
                .map(|e| (e.transition.as_str(), e.payload["flags"].clone()))
                .collect::<Vec<_>>(),
            [("ship", shipped.clone()), ("pack", packed.clone())]
        );
        // an event whose transition raised none names none
        let opened = &s.history(&order).unwrap()[0];
        assert_eq!(opened.transition, "open");
        assert!(opened.payload.get("flags").is_none(), "{opened:?}");
        // an erasure rewrites the flagged event, its personal input
        // nulled, and leaves its flags
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&order, false),
            json!({"reason": "asked"}),
        ));
        let h = s.history(&order).unwrap();
        let ship = h.iter().find(|e| e.transition == "ship").unwrap();
        assert_eq!(ship.payload["inputs"]["recipient"], Json::Null, "{ship:?}");
        assert_eq!(ship.payload["flags"], shipped);
        // and the log exported holds them as the event does
        let w = s.snapshot().unwrap();
        let log: Vec<Json> = crate::export::export(&w, "log", None)
            .unwrap()
            .lines
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let exported = |t: &str| {
            log.iter()
                .find(|e| e["transition"] == json!(t))
                .map(|e| e["payload"]["flags"].clone())
        };
        assert_eq!(
            (exported("ship"), exported("pack")),
            (Some(shipped), Some(packed))
        );
    }

    /// A request's `context`, the caller's reason (`DESIGN.md` §6, ADR-0105
    /// §8): every event it makes records it, a cascade's included, as does
    /// each attempt row, an audit's and a refusal's; a proposal keeps its
    /// proposer's, which its execution records, while the approval's own
    /// event records the approver's; and it is part of what a key identifies.
    #[test]
    fn a_requests_context_is_recorded_on_everything_it_makes() {
        const SHOP: &str = r#"
module: shop
categories: [live, closed]
types:
  Line:
    attributes:
      qty: { type: int }
    states:
      OPEN: { category: live }
      PACKED: { category: closed, final: true }
    conditions:
      small: { expression: qty < 10, remedy: self_serviceable }
      counted: { expression: qty > 0, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [qty] }
      pack: { kind: external, from: [OPEN], to: PACKED, guards: { small: deny, counted: audit }, proposable: true }
  Order:
    attributes:
      line: { reference: Line }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [line] }
      ship: { kind: external, from: [OPEN], to: DONE, effect: [ { call: { target: line, transition: pack } } ] }
"#;
        let lib = Library::load(&[("shop.yaml".into(), SHOP.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ask = |s: &mut Store,
                   xn: &str,
                   target: (&str, bool),
                   inputs: Json,
                   context: &str,
                   propose: bool| {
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
                propose,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: Some(context.to_string()),
            };
            request(s, &r).unwrap().unwrap()
        };
        let line = |s: &mut Store, qty: i64| {
            created(&ask(
                s,
                "add",
                ("Line", true),
                json!({"qty": qty}),
                "stock",
                false,
            ))
        };
        let order = |s: &mut Store, l: &str| {
            created(&ask(
                s,
                "open",
                ("Order", true),
                json!({"line": l}),
                "sales",
                false,
            ))
        };
        let contexts = |s: &Store, positions: &[i64]| -> Vec<(String, Option<String>)> {
            s.events(positions)
                .unwrap()
                .into_iter()
                .flatten()
                .map(|e| (e.transition, e.context))
                .collect()
        };
        // a cascade's event records the request's reason
        let (l1, l0, big) = (line(&mut s, 3), line(&mut s, 0), line(&mut s, 20));
        let o1 = order(&mut s, &l1);
        let Verdict::Satisfied { events, .. } =
            ask(&mut s, "ship", (&o1, false), json!({}), "job:ship", false)
        else {
            panic!("a small line ships")
        };
        let why = Some("job:ship".to_string());
        assert_eq!(
            contexts(&s, &events),
            [
                ("ship".to_string(), why.clone()),
                ("pack".to_string(), why.clone())
            ]
        );
        // an audit's row, and a refusal's
        let o0 = order(&mut s, &l0);
        ask(
            &mut s,
            "ship",
            (&o0, false),
            json!({}),
            "job:audited",
            false,
        );
        let w = s.snapshot().unwrap();
        let audit = w.attempts().unwrap().last().unwrap();
        assert_eq!(
            (audit.clause.as_deref(), audit.context.as_deref()),
            (Some("counted"), Some("job:audited"))
        );
        drop(w);
        let ob = order(&mut s, &big);
        assert!(matches!(
            ask(
                &mut s,
                "ship",
                (&ob, false),
                json!({}),
                "job:refused",
                false
            ),
            Verdict::CallRefused { .. }
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.attempts().unwrap().last().unwrap().context.as_deref(),
            Some("job:refused")
        );
        drop(w);
        // a proposal keeps its proposer's reason for the request it executes
        let l2 = line(&mut s, 2);
        let proposal = created(&ask(
            &mut s,
            "pack",
            (&l2, false),
            json!({}),
            "proposer:why",
            true,
        ));
        let Verdict::Satisfied { events, .. } = ask(
            &mut s,
            "approve",
            (&proposal, false),
            json!({}),
            "approver:why",
            false,
        ) else {
            panic!("the approval applies")
        };
        assert_eq!(
            contexts(&s, &events),
            [
                ("approve".to_string(), Some("approver:why".to_string())),
                ("pack".to_string(), Some("proposer:why".to_string()))
            ]
        );
        // and a different reason under a used key is another request
        let mut keyed = Request {
            transition: "add".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Line".into()),
            inputs: [("qty".to_string(), json!(1))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: Some("k".into()),
            context: Some("first".into()),
        };
        created(&request(&mut s, &keyed).unwrap().unwrap());
        keyed.context = Some("second".into());
        assert_eq!(
            request(&mut s, &keyed).unwrap(),
            Err(NoVerdict::KeyReused { key: "k".into() })
        );
    }

    /// A key replays only the request it was first sent with: before an
    /// erasure, the same request replays and one with another personal
    /// value is refused `key_reused`; after it, every request under the key
    /// is refused, so the key confirms no guess of what was erased (fourth
    /// production review A-5, fourteenth N2, the audit's write path K-02,
    /// ADR-0205 decision 3).
    #[test]
    fn an_erased_requests_key_confirms_no_guess() {
        const CRM: &str = r#"
module: crm
categories: [live]
types:
  Contact:
    attributes:
      title: { type: string }
      name: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [title], optional_inputs: [name] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("crm.yaml".into(), CRM.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let keyed = |title: &str, name: &str| Request {
            transition: "add".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Contact".into()),
            inputs: [
                ("title".to_string(), json!(title)),
                ("name".to_string(), json!(name)),
            ]
            .into_iter()
            .collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: Some("k".into()),
            context: None,
        };
        let id = created(&request(&mut s, &keyed("Lead", "Dana")).unwrap().unwrap());
        let reused = Err(NoVerdict::KeyReused { key: "k".into() });
        let again = request(&mut s, &keyed("Lead", "Dana")).unwrap();
        assert!(
            matches!(&again, Ok(Verdict::Satisfied { object_id, .. }) if *object_id == id),
            "{again:?}"
        );
        assert_eq!(request(&mut s, &keyed("Lead", "Ana")).unwrap(), reused);
        assert_eq!(request(&mut s, &keyed("Cold", "Dana")).unwrap(), reused);
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&id, false),
            json!({"reason": "asked"}),
        ));
        for (title, guess) in [("Lead", "Dana"), ("Lead", "Ana"), ("Cold", "Dana")] {
            assert_eq!(
                request(&mut s, &keyed(title, guess)).unwrap(),
                reused,
                "{title} {guess}"
            );
        }
        // a key 0.2.0 marked erased, its digest made whole, replays nothing
        // either (K-03)
        s.connection()
            .execute("UPDATE of_idempotency SET request_digest = 'erased'", [])
            .unwrap();
        assert_eq!(request(&mut s, &keyed("Lead", "Dana")).unwrap(), reused);
    }

    /// A key's request names its principal as resolved, as its actor: sent
    /// by identity, in another case or by object id, it is one request and
    /// replays (the audit's write path K-04).
    #[test]
    fn a_keys_principal_counts_as_resolved() {
        let text = "\nmodule: crew\ncategories: [live, closed]\ntypes:\n  Person:\n    attributes:\n      login: { type: identity, actor_kind: human }\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      join: { kind: initial, to: ON, required_inputs: [login] }\n      leave: { kind: external, from: [ON], to: OFF }\n  Note:\n    attributes:\n      text: { type: string }\n    states:\n      ON: { category: live }\n    transitions:\n      write: { kind: initial, to: ON, required_inputs: [text] }\n";
        let lib = Library::load(&[("crew.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"login": "ana"}),
        ));
        let keyed = |principal: &str| Request {
            transition: "write".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Note".into()),
            inputs: [("text".to_string(), json!("hello"))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: Some(principal.into()),
            idempotency_key: Some("k".into()),
            context: None,
        };
        let note = created(&request(&mut s, &keyed("ana")).unwrap().unwrap());
        for named in ["ANA", ana.as_str()] {
            let again = request(&mut s, &keyed(named)).unwrap();
            assert!(
                matches!(&again, Ok(Verdict::Satisfied { object_id, .. }) if *object_id == note),
                "{named}: {again:?}"
            );
        }
    }

    /// An assignment whose arithmetic reads an absent optional attribute has
    /// no value, which refuses the request `value_in_range`, as arithmetic
    /// past its bound does; one from an unsupplied optional input still
    /// changes nothing (fourteenth production review N5).
    #[test]
    fn an_assignment_of_arithmetic_on_an_absent_value_is_refused() {
        let text = "\nmodule: c\ncategories: [live]\ntypes:\n  Counter:\n    attributes:\n      count: { type: int, optional: true }\n      note: { type: string, optional: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON }\n      bump:\n        kind: internal\n        from: [ON]\n        inputs: { by: { type: int } }\n        effect:\n          - assign: { location: count, expr: count + inputs.by }\n      jot:\n        kind: internal\n        from: [ON]\n        inputs: { text: { type: string, optional: true } }\n        effect:\n          - assign: { location: note, expr: inputs.text }\n";
        let lib = Library::load(&[("c.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let id = created(&req(&mut s, "make", OPERATOR, ("Counter", true), json!({})));
        let v = req(&mut s, "bump", OPERATOR, (&id, false), json!({"by": 1}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        created(&req(&mut s, "jot", OPERATOR, (&id, false), json!({})));
    }

    /// Each event records what it wrote, each attribute it changed and no
    /// other, so a fold of an object's events reproduces its row (D692,
    /// ADR-0209 decision 1); and an erasure clearing a copy its value flowed
    /// into nulls the copy where the event that wrote it recorded it
    /// (decision 2).
    #[test]
    fn an_event_records_what_it_wrote_and_its_log_folds_to_its_row() {
        let text = "\nmodule: c\ncategories: [live]\ntypes:\n  Counter:\n    attributes:\n      count: { type: int, default: 0 }\n      stamp: { type: timestamp, optional: true }\n      label: { type: string, optional: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [label] }\n      bump:\n        kind: internal\n        from: [ON]\n        inputs: { by: { type: int } }\n        effect:\n          - assign: { location: count, expr: count + inputs.by }\n          - assign: { location: stamp, expr: now }\n  Customer:\n    attributes:\n      email: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      join: { kind: initial, to: ON, optional_inputs: [email] }\n      refer:\n        kind: internal\n        from: [ON]\n        effect:\n          - create: { type: Contact, transition: make, inputs: { phone: email } }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n  Contact:\n    attributes:\n      phone: { type: string, optional: true, personal: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [phone] }\n";
        let lib = Library::load(&[("c.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let id = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Counter", true),
            json!({"label": "a"}),
        ));
        // the clock moved between them, so each changes the stamp
        for _ in 0..2 {
            s.now += 60;
            created(&req(
                &mut s,
                "bump",
                OPERATOR,
                (&id, false),
                json!({"by": 5}),
            ));
        }
        let history = s.history(&id).unwrap();
        assert_eq!(
            history[0].payload["wrote"],
            json!({"count": 0, "label": "a"})
        );
        for e in &history[1..] {
            let wrote = e.payload["wrote"].as_object().unwrap();
            assert_eq!(
                wrote.keys().collect::<Vec<_>>(),
                ["count", "stamp"],
                "{wrote:?}"
            );
        }
        assert_eq!(history[2].payload["wrote"]["count"], json!(10));
        crate::store::assert_log_folds(&s, &id);
        // a copy an erasure clears, in the event that wrote it
        let ana = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Customer", true),
            json!({"email": "ana@example.org"}),
        ));
        created(&req(&mut s, "refer", OPERATOR, (&ana, false), json!({})));
        let contact = s
            .snapshot()
            .unwrap()
            .of_type("Contact")
            .unwrap()
            .first()
            .map(|c| c.id.clone())
            .unwrap();
        assert_eq!(
            s.history(&contact).unwrap()[0].payload["wrote"]["phone"],
            json!("ana@example.org")
        );
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ana, false),
            json!({"reason": "asked"}),
        ));
        let copied = s.history(&contact).unwrap();
        assert_eq!(copied[0].payload["wrote"]["phone"], Json::Null);
        assert_eq!(
            copied.last().unwrap().payload["wrote"],
            json!({"phone": null})
        );
        let held: Vec<String> = s
            .connection()
            .prepare("SELECT payload FROM of_event")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            held.iter().all(|p| !p.contains("ana@example.org")),
            "{held:?}"
        );
        crate::store::assert_log_folds(&s, &ana);
        crate::store::assert_log_folds(&s, &contact);
    }

    /// A refusal an effect causes holds in its read set what the effect read
    /// before it stopped, so it replays over its record (ADR-0210 decision
    /// 5).
    #[test]
    fn a_refusal_an_effect_causes_records_what_the_effect_read() {
        let text = "\nmodule: c\ncategories: [live]\ntypes:\n  Counter:\n    attributes:\n      peer: { reference: Counter, optional: true }\n      count: { type: int, optional: true }\n      total: { type: int, default: 0 }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [peer] }\n      take:\n        kind: internal\n        from: [ON]\n        effect:\n          - assign: { location: total, expr: peer.count + 1 }\n";
        let lib = Library::load(&[("c.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let peer = created(&req(&mut s, "make", OPERATOR, ("Counter", true), json!({})));
        let id = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Counter", true),
            json!({"peer": &peer}),
        ));
        let v = req(&mut s, "take", OPERATOR, (&id, false), json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        let w = s.snapshot().unwrap();
        let row = w.attempts().unwrap().last().cloned().unwrap();
        assert!(row.reads["objects"].get(&peer).is_some(), "{}", row.reads);
    }

    /// What an event wrote is measured from its object as the operation
    /// first changed it, a first change through `get_mut` as one through
    /// `insert`; the next from there; and an object the operation never
    /// changed wrote nothing (ADR-0209 decision 1).
    #[test]
    fn a_world_measures_what_was_written_from_the_first_change() {
        let text = "\nmodule: c\ncategories: [live]\ntypes:\n  Note:\n    attributes:\n      label: { type: string, optional: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [label] }\n";
        let lib = Library::load(&[("c.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let made = |s: &mut Store| {
            created(&req(
                s,
                "make",
                OPERATOR,
                ("Note", true),
                json!({"label": "a"}),
            ))
        };
        let (id, other) = (made(&mut s), made(&mut s));
        let mut w = s.snapshot().unwrap();
        w.get_mut(&id)
            .unwrap()
            .unwrap()
            .attrs
            .insert("label".into(), Value::Text("b".into()));
        assert_eq!(Json::Object(w.wrote(&id).unwrap()), json!({"label": "b"}));
        w.get_mut(&id).unwrap().unwrap().attrs.remove("label");
        assert_eq!(Json::Object(w.wrote(&id).unwrap()), json!({"label": null}));
        assert!(w.wrote(&id).unwrap().is_empty());
        assert!(w.wrote(&other).unwrap().is_empty());
    }

    /// A plain read of an absent value, a name or a path, clears an
    /// optional attribute as `clear` does, so an optional value can be moved
    /// where there may be none; one present moves, and an absent value
    /// copied to a required attribute still refuses (ADR-0209 decision 5).
    #[test]
    fn a_plain_read_of_an_absent_value_clears_an_optional_attribute() {
        let text = "\nmodule: c\ncategories: [live]\ntypes:\n  Unit:\n    attributes:\n      peg: { type: string, optional: true }\n      held: { type: string, optional: true }\n      count: { type: int, optional: true }\n      total: { type: int, default: 0 }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [peg, held] }\n      move:\n        kind: internal\n        from: [ON]\n        effect:\n          - assign: { location: held, expr: peg }\n      tally:\n        kind: internal\n        from: [ON]\n        effect:\n          - assign: { location: total, expr: count }\n";
        let lib = Library::load(&[("c.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let held = |s: &Store, id: &str| {
            let w = s.snapshot().unwrap();
            w.whole(id).unwrap().unwrap().attr("held")
        };
        let bare = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Unit", true),
            json!({"held": "x"}),
        ));
        created(&req(&mut s, "move", OPERATOR, (&bare, false), json!({})));
        assert_eq!(held(&s, &bare), Value::Absent);
        let pegged = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Unit", true),
            json!({"peg": "p"}),
        ));
        created(&req(&mut s, "move", OPERATOR, (&pegged, false), json!({})));
        assert_eq!(held(&s, &pegged), Value::Text("p".into()));
        let v = req(&mut s, "tally", OPERATOR, (&bare, false), json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        // the clearing written, a null in the event (ADR-0209 decision 1)
        assert_eq!(
            s.history(&bare).unwrap().last().unwrap().payload["wrote"],
            json!({"held": null})
        );
        crate::store::assert_log_folds(&s, &bare);
        crate::store::assert_log_folds(&s, &pegged);
    }

    /// A date moved by part of a day has no value, so an assignment of it
    /// refuses its request `value_in_range`; a date moved by whole days is
    /// moved (fifteenth production review).
    #[test]
    fn a_date_moved_by_part_of_a_day_has_no_value() {
        let text = "\nmodule: d\ncategories: [live]\ntypes:\n  Task:\n    attributes:\n      due: { type: date }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [due] }\n      defer:\n        kind: internal\n        from: [ON]\n        inputs: { by: { type: duration } }\n        effect:\n          - assign: { location: due, expr: due + inputs.by }\n";
        let lib = Library::load(&[("d.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let id = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Task", true),
            json!({"due": "2027-01-04"}),
        ));
        let v = req(
            &mut s,
            "defer",
            OPERATOR,
            (&id, false),
            json!({"by": "12 h"}),
        );
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        created(&req(
            &mut s,
            "defer",
            OPERATOR,
            (&id, false),
            json!({"by": "2 days"}),
        ));
    }

    /// An erasure reads the events it walks, its object's own, those they
    /// caused and those that called them, by the log's indexes, never the
    /// whole log, which would be read under the writer; what it redacts is
    /// the same (fourth production review).
    #[test]
    fn an_erasure_reads_only_the_events_it_walks() {
        const CRM: &str = r#"
module: crm
categories: [live]
types:
  Contact:
    attributes:
      title: { type: string }
      name: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [title], optional_inputs: [name] }
      rename: { kind: internal, from: [ON], required_inputs: [name] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let lib = Library::load(&[("crm.yaml".into(), CRM.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let mut ids = Vec::new();
        for i in 0..50 {
            ids.push(created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("Contact", true),
                json!({"title": format!("Lead {i}"), "name": format!("Person {i}")}),
            )));
        }
        created(&req(
            &mut s,
            "rename",
            OPERATOR,
            (&ids[7], false),
            json!({"name": "Dana"}),
        ));
        let before = crate::world::whole_log_reads();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ids[7], false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(
            crate::world::whole_log_reads(),
            before,
            "the erasure read the whole log"
        );
        let inputs: Vec<Json> = s
            .history(&ids[7])
            .unwrap()
            .into_iter()
            .filter(|e| e.transition != "forget")
            .map(|e| e.payload["inputs"]["name"].clone())
            .collect();
        assert_eq!(inputs, [Json::Null, Json::Null]);
        let other = s.history(&ids[8]).unwrap();
        assert_eq!(other[0].payload["inputs"]["name"], json!("Person 8"));
    }

    /// An invariant reading related objects is checked from them: a write
    /// reads none of its type whole, which every write would sweep under the
    /// writer (sixth production review P8), and every way a write can break
    /// one is still found: a bound over a part set, a sum over its parts, a
    /// path through another type, a part moved between wholes and a chain
    /// of two (`DESIGN.md` §5.6).
    #[test]
    fn a_traversal_invariant_is_checked_from_what_was_written() {
        const CLAIMS: &str = r#"
module: claims
categories: [live]
types:
  Unit:
    attributes:
      code: { type: string }
    states:
      ON: { category: live }
    invariants:
      shared: { expression: "count(r in referrers) <= 2" }
    transitions:
      make: { kind: initial, to: ON, required_inputs: [code] }
      recode: { kind: internal, from: [ON], required_inputs: [code] }
  Category:
    attributes:
      name: { type: string }
      unit: { reference: Unit }
    states:
      ON: { category: live }
    transitions:
      define: { kind: initial, to: ON, required_inputs: [name, unit] }
      rename: { kind: internal, from: [ON], required_inputs: [name] }
  Claim:
    attributes:
      cap: { type: int }
      lines: { reference: "Line[]", aggregation: composite, opposite: claim }
    states:
      ON: { category: live }
    invariants:
      few: { expression: "count(l in lines) <= 3" }
      under: { expression: "sum(l in lines: l.amount) <= cap" }
      kept: { expression: "cap != 50 or count(l in lines) >= 1" }
    transitions:
      open: { kind: initial, to: ON, required_inputs: [cap] }
      recap: { kind: internal, from: [ON], required_inputs: [cap] }
  Line:
    attributes:
      claim: { reference: Claim, opposite: lines }
      category: { reference: Category }
      amount: { type: int }
    states:
      ON: { category: live }
    invariants:
      named: { expression: "category.name != \"\"" }
      coded: { expression: "category.unit.code != \"X\"" }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [claim, category, amount] }
      move: { kind: internal, from: [ON], required_inputs: [claim] }
      reprice: { kind: internal, from: [ON], required_inputs: [amount] }
"#;
        let lib = Library::load(&[("claims.yaml".into(), CLAIMS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let unit = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Unit", true),
            json!({"code": "EA"}),
        ));
        let cat = created(&req(
            &mut s,
            "define",
            OPERATOR,
            ("Category", true),
            json!({"name": "Travel", "unit": unit}),
        ));
        let mut claims = Vec::new();
        for _ in 0..40 {
            claims.push(created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Claim", true),
                json!({"cap": 100}),
            )));
        }
        let line = |s: &mut Store, claim: &str, amount: i64| {
            req(
                s,
                "add",
                OPERATOR,
                ("Line", true),
                json!({"claim": claim, "category": cat, "amount": amount}),
            )
        };
        let mut lines = Vec::new();
        for _ in 0..3 {
            lines.push(created(&line(&mut s, &claims[0], 10)));
        }
        created(&line(&mut s, &claims[1], 10));
        let violated = |v: &Verdict, n: &str| matches!(v, Verdict::InvariantViolated { failures, .. } if failures.iter().any(|f| f.invariant == n));
        // no write reads the claims, or the lines, whole
        let (claims_read, lines_read) = (
            crate::world::whole_type_reads("Claim"),
            crate::world::whole_type_reads("Line"),
        );
        created(&req(
            &mut s,
            "recap",
            OPERATOR,
            (&claims[5], false),
            json!({"cap": 90}),
        ));
        created(&req(
            &mut s,
            "rename",
            OPERATOR,
            (&cat, false),
            json!({"name": "Trips"}),
        ));
        created(&line(&mut s, &claims[2], 5));
        assert_eq!(
            (
                crate::world::whole_type_reads("Claim"),
                crate::world::whole_type_reads("Line")
            ),
            (claims_read, lines_read),
            "a write read a type its invariants reach whole"
        );
        // a fourth line breaks its claim's bound, from the line
        assert!(violated(&line(&mut s, &claims[0], 1), "few"));
        // a line repriced past its claim's cap, from the line
        assert!(violated(
            &req(
                &mut s,
                "reprice",
                OPERATOR,
                (&lines[0], false),
                json!({"amount": 95})
            ),
            "under"
        ));
        // a line moved into a full claim breaks it, from the line as it is
        let spare = created(&line(&mut s, &claims[3], 10));
        assert!(violated(
            &req(
                &mut s,
                "move",
                OPERATOR,
                (&spare, false),
                json!({"claim": claims[0]})
            ),
            "few"
        ));
        // a line moved out of a claim that needs one breaks the claim it
        // left, from the line as it was
        created(&req(
            &mut s,
            "recap",
            OPERATOR,
            (&claims[4], false),
            json!({"cap": 60}),
        ));
        let only = created(&line(&mut s, &claims[4], 10));
        created(&req(
            &mut s,
            "recap",
            OPERATOR,
            (&claims[4], false),
            json!({"cap": 50}),
        ));
        assert!(violated(
            &req(
                &mut s,
                "move",
                OPERATOR,
                (&only, false),
                json!({"claim": claims[6]})
            ),
            "kept"
        ));
        // a third category of one unit breaks the unit, from the category
        // that refers to it
        created(&req(
            &mut s,
            "define",
            OPERATOR,
            ("Category", true),
            json!({"name": "Meals", "unit": unit}),
        ));
        assert!(violated(
            &req(
                &mut s,
                "define",
                OPERATOR,
                ("Category", true),
                json!({"name": "Hotels", "unit": unit}),
            ),
            "shared"
        ));
        // a category renamed to nothing breaks every line naming it, along
        // the path from the category
        assert!(violated(
            &req(
                &mut s,
                "rename",
                OPERATOR,
                (&cat, false),
                json!({"name": ""})
            ),
            "named"
        ));
        // and a unit two hops away, along the chain from the unit
        assert!(violated(
            &req(
                &mut s,
                "recode",
                OPERATOR,
                (&unit, false),
                json!({"code": "X"})
            ),
            "coded"
        ));
        // a claim's cap lowered under its lines, from the claim itself
        assert!(violated(
            &req(
                &mut s,
                "recap",
                OPERATOR,
                (&claims[0], false),
                json!({"cap": 20})
            ),
            "under"
        ));
    }

    /// Accounts merged into one another, a merged one superseded by the one
    /// that absorbed it (ADR-0191 decision 5).
    const GROUPED_ACCOUNTS: &str = r#"
module: accounts
categories: [live, closed]
types:
  Account:
    attributes:
      name: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
      MERGED: { category: closed, final: true, superseding: true }
    transitions:
      open: { kind: initial, to: ON, optional_inputs: [name] }
      absorb:
        kind: internal
        from: [ON]
        inputs: { other: { reference: Account } }
        effect:
          - call: { target: inputs.other, transition: merged_into, inputs: { successor: this } }
      merged_into:
        kind: external
        from: [ON]
        to: MERGED
        only_via: [Account.absorb]
        inputs: { successor: { reference: Account } }
        effect:
          - supersede: inputs.successor
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;

    /// A supersession group's erasure reads its members' predecessors by the
    /// index on their successor's column, never a superseding type whole,
    /// since reading the types whole for each member holds the writer (fifth
    /// production review, ADR-0191 decision 5); what it erases is the same.
    #[test]
    fn a_groups_erasure_reads_no_type_whole() {
        let lib = Library::load(&[("accounts.yaml".into(), GROUPED_ACCOUNTS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let mut ids = Vec::new();
        for i in 0..50 {
            ids.push(created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Account", true),
                json!({"name": format!("Person {i}")}),
            )));
        }
        for other in &ids[1..6] {
            created(&req(
                &mut s,
                "absorb",
                OPERATOR,
                (&ids[0], false),
                json!({"other": other}),
            ));
        }
        let before = crate::world::whole_type_reads("Account");
        let walks = group_walks();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&ids[0], false),
            json!({"reason": "asked"}),
        ));
        assert_eq!(
            crate::world::whole_type_reads("Account"),
            before,
            "the group's erasure read its type whole"
        );
        // and walked the group once, not once for each member (ADR-0192
        // decision 7)
        assert_eq!(group_walks() - walks, 1, "the group walked by each member");
        let snapshot = s.snapshot().unwrap();
        for id in &ids[..6] {
            let o = snapshot.whole(id).unwrap().unwrap();
            assert!(o.attr("name").is_absent(), "{id} kept its name");
        }
        assert_eq!(
            snapshot.whole(&ids[6]).unwrap().unwrap().attr("name"),
            Value::Text("Person 6".into())
        );
    }

    /// `history` with `follow` reads a group's members' predecessors by the
    /// index on their successor's column, never a superseding type whole for
    /// each member (the audit's cost B9); the group is the same, a chain two
    /// deep among it.
    #[test]
    fn a_followed_history_reads_no_type_whole() {
        let lib = Library::load(&[("accounts.yaml".into(), GROUPED_ACCOUNTS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let mut ids = Vec::new();
        for _ in 0..50 {
            ids.push(created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Account", true),
                json!({}),
            )));
        }
        // 7 into 6, then 1 to 6 into 0
        for (into, other) in [(6, 7), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (0, 6)] {
            created(&req(
                &mut s,
                "absorb",
                OPERATOR,
                (&ids[into], false),
                json!({"other": ids[other]}),
            ));
        }
        let w = s.snapshot().unwrap();
        let before = crate::world::whole_type_reads("Account");
        let group = crate::reads::superseded_group(&w, &ids[7]).unwrap();
        assert_eq!(group, ids[..8].to_vec());
        assert_eq!(
            crate::world::whole_type_reads("Account"),
            before,
            "the follow read its type whole"
        );
    }

    /// The store's operator (ADR-0126, ADR-0134): its creation, `install`,
    /// is the store's own first event, the operator's act with the context
    /// naming the release; no request takes it; and `retire` is requested
    /// like any transition.
    #[test]
    fn the_operator_is_installed_with_the_store_and_retires_like_any_object() {
        let mut s = store();
        let installed = s.history(OPERATOR).unwrap();
        assert_eq!(installed.len(), 1);
        let e = &installed[0];
        assert_eq!(
            (
                e.transition.as_str(),
                e.actor_id.as_str(),
                e.actor_kind.as_str(),
                e.source.as_str()
            ),
            ("install", OPERATOR, "human", "observed")
        );
        assert_eq!(
            e.context.as_deref(),
            Some(format!("store-creation:{}", crate::store::BUILTINS).as_str())
        );
        assert_eq!(
            req(
                &mut s,
                "install",
                OPERATOR,
                (crate::model::OPERATOR_TYPE, true),
                json!({"identity": "ops:ben"})
            ),
            Verdict::NotRequestable {
                parents: Vec::new()
            }
        );
        // and its retirement is taken by nothing (ADR-0184 decision 1)
        assert!(matches!(
            req(&mut s, "retire", OPERATOR, (OPERATOR, false), json!({})),
            Verdict::NotRequestable { .. }
        ));
        assert_eq!(
            s.snapshot()
                .unwrap()
                .whole(OPERATOR)
                .unwrap()
                .unwrap()
                .state,
            "ACTIVE"
        );
    }

    /// An erasure walks up its events' cause chains (`storage-schema.md` §9
    /// step 3): a caller's input passed into the erased personal value,
    /// directly or through another caller, is redacted in the caller's
    /// event; an input it kept, or passed elsewhere, stays.
    #[test]
    fn an_erasure_redacts_what_callers_passed_into_the_erased_value() {
        const DESKS: &str = r#"
module: desks
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Person:
    attributes:
      name: { type: string, optional: true, personal: true }
      level: { type: Tier, optional: true, personal: true }
      desk: { reference: Desk }
    states:
      ACTIVE: { category: live }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name, desk] }
      rename: { kind: internal, from: [ACTIVE], required_inputs: [name] }
      grade: { kind: internal, from: [ACTIVE], required_inputs: [level] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
      issue_badge:
        kind: internal
        from: [ACTIVE]
        effect:
          - create: { type: Badge, transition: issue, inputs: { holder_name: name, tier: level, echo: name, person: this } }
  Badge:
    attributes:
      holder_name: { type: string, optional: true, personal: true }
      tier: { type: Tier, optional: true, personal: true }
      person: { reference: Person }
    states:
      ACTIVE: { category: live }
    transitions:
      issue:
        kind: initial
        to: ACTIVE
        required_inputs: [holder_name, person]
        optional_inputs: [tier]
        inputs: { echo: { type: string } }
        effect:
          - create: { type: Card, transition: print, inputs: { text: inputs.holder_name, badge: this } }
      rewrite: { kind: internal, from: [ACTIVE], required_inputs: [holder_name] }
  Card:
    attributes:
      text: { type: string, optional: true, personal: true }
      badge: { reference: Badge }
    states:
      ACTIVE: { category: live }
    transitions:
      print: { kind: initial, to: ACTIVE, required_inputs: [text, badge] }
  Desk:
    attributes:
      person: { reference: Person, optional: true }
      label: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN }
      register:
        kind: internal
        from: [OPEN]
        inputs: { full_name: { type: string }, note: { type: string } }
        effect:
          - create: { type: Person, transition: add, inputs: { name: inputs.full_name, desk: this }, result: p }
          - assign: { location: person, expr: p }
          - assign: { location: label, expr: inputs.note }
      relabel_person:
        kind: internal
        from: [OPEN]
        inputs: { new_name: { type: string }, memo: { type: string } }
        effect:
          - call: { target: person, transition: rename, inputs: { name: inputs.new_name } }
  Office:
    attributes:
      desk: { reference: Desk }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [desk] }
      rename_at_desk:
        kind: internal
        from: [OPEN]
        inputs: { who: { type: string }, why: { type: string } }
        effect:
          - call: { target: desk, transition: relabel_person, inputs: { new_name: inputs.who, memo: inputs.why } }
      rename_in_turn:
        kind: internal
        from: [OPEN]
        inputs: { aliases: { type: "string[]" }, why: { type: string } }
        effect:
          - foreach:
              item: n
              array: inputs.aliases
              limit: 5
              steps:
                - call: { target: desk, transition: relabel_person, inputs: { new_name: n, memo: inputs.why } }
"#;
        let lib = Library::load(&[("desks.yaml".into(), DESKS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let desk = created(&req(&mut s, "open", OPERATOR, ("Desk", true), json!({})));
        created(&req(
            &mut s,
            "register",
            OPERATOR,
            (&desk, false),
            json!({"full_name": "Dana Doe", "note": "corner desk"}),
        ));
        let office = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Office", true),
            json!({"desk": desk}),
        ));
        created(&req(
            &mut s,
            "rename_at_desk",
            OPERATOR,
            (&office, false),
            json!({"who": "Dana D.", "why": "a typo"}),
        ));
        // a loop's item, from its array: the array is what passed the name
        created(&req(
            &mut s,
            "rename_in_turn",
            OPERATOR,
            (&office, false),
            json!({"aliases": ["Dee", "D. Doe"], "why": "nicknames"}),
        ));
        let person = match s
            .snapshot()
            .unwrap()
            .whole(&desk)
            .unwrap()
            .unwrap()
            .attr("person")
        {
            Value::Object(p) => p,
            other => panic!("{other:?}"),
        };
        // two badges copy the name and the grade down, each name on to a
        // card, and into an input no attribute keeps; the first's name is
        // since replaced by another value
        created(&req(
            &mut s,
            "grade",
            OPERATOR,
            (&person, false),
            json!({"level": "GOLD"}),
        ));
        for _ in 0..2 {
            created(&req(
                &mut s,
                "issue_badge",
                OPERATOR,
                (&person, false),
                json!({}),
            ));
        }
        let of_type = |s: &Store, t: &str| -> Vec<String> {
            s.snapshot()
                .unwrap()
                .of_type(t)
                .unwrap()
                .iter()
                .map(|o| o.id.clone())
                .collect()
        };
        let (badges, cards) = (of_type(&s, "Badge"), of_type(&s, "Card"));
        assert_eq!((badges.len(), cards.len()), (2, 2));
        created(&req(
            &mut s,
            "rewrite",
            OPERATOR,
            (&badges[0], false),
            json!({"holder_name": "Visitor"}),
        ));
        let versions = |s: &Store| -> Vec<i64> {
            let w = s.snapshot().unwrap();
            [&desk, &office, &badges[0], &badges[1], &cards[0], &cards[1]]
                .iter()
                .map(|id| w.whole(id).unwrap().unwrap().version)
                .collect()
        };
        let before = versions(&s);
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&person, false),
            json!({"reason": "request"}),
        ));
        let inputs = |s: &Store, id: &str, xn: &str| -> Json {
            s.history(id)
                .unwrap()
                .into_iter()
                .find(|e| e.transition == xn)
                .unwrap()
                .payload["inputs"]
                .clone()
        };
        // the creation's caller: the name it passed redacted, its note kept
        assert_eq!(
            inputs(&s, &desk, "register"),
            json!({"full_name": null, "note": "corner desk"})
        );
        // a call's caller, and its caller in turn
        assert_eq!(
            inputs(&s, &desk, "relabel_person"),
            json!({"new_name": null, "memo": "a typo"})
        );
        assert_eq!(
            inputs(&s, &office, "rename_at_desk"),
            json!({"who": null, "why": "a typo"})
        );
        assert_eq!(
            inputs(&s, &office, "rename_in_turn"),
            json!({"aliases": null, "why": "nicknames"})
        );
        // down: each copy redacted in the event that carried it, two levels
        // deep, and cleared where the object still holds it
        for b in &badges {
            let issued = inputs(&s, b, "issue");
            assert_eq!(
                (&issued["holder_name"], &issued["tier"], &issued["echo"]),
                (&Json::Null, &Json::Null, &Json::Null)
            );
        }
        for c in &cards {
            assert_eq!(inputs(&s, c, "print")["text"], Json::Null);
        }
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.whole(&badges[0]).unwrap().unwrap().attr("holder_name"),
            Value::Text("Visitor".into())
        );
        assert_eq!(
            w.whole(&badges[1]).unwrap().unwrap().attr("holder_name"),
            Value::Absent
        );
        // the grade it copied leaves the attribute and its interval
        for b in &badges {
            let o = w.whole(b).unwrap().unwrap();
            assert_eq!(o.attr("tier"), Value::Absent);
            assert!(
                o.held_parts().unwrap().spans["tier"]
                    .iter()
                    .all(|sp| sp.value == Value::Absent)
            );
        }
        for c in &cards {
            assert_eq!(w.whole(c).unwrap().unwrap().attr("text"), Value::Absent);
        }
        // every other object redacted gets one redact event, caused by the
        // erasure, naming what it redacted, its version advanced
        let forget = w
            .log()
            .unwrap()
            .rfind(|e| e.transition == "forget")
            .unwrap()
            .position;
        drop(w);
        assert_eq!(
            versions(&s),
            before.iter().map(|v| v + 1).collect::<Vec<_>>()
        );
        let redacted = |s: &Store, id: &str| -> Json {
            let last = s.history(id).unwrap().pop().unwrap();
            assert_eq!(
                (last.transition.as_str(), last.source.as_str(), last.cause),
                ("redact", "erased", Some(forget))
            );
            last.payload["redacted"].clone()
        };
        assert_eq!(redacted(&s, &desk), json!(["full_name", "new_name"]));
        assert_eq!(redacted(&s, &office), json!(["aliases", "who"]));
        assert_eq!(
            redacted(&s, &badges[0]),
            json!(["echo", "holder_name", "tier"])
        );
        assert_eq!(
            redacted(&s, &badges[1]),
            json!(["echo", "holder_name", "tier"])
        );
        assert_eq!(redacted(&s, &cards[0]), json!(["text"]));
        // the erased object records its own erasure, and no redact
        assert!(
            s.history(&person)
                .unwrap()
                .iter()
                .all(|e| e.transition != "redact")
        );
    }

    /// An owned type's external identifiers (`declaration-syntax.md` §4,
    /// `DESIGN.md` §10): a transition that writes one makes `lookup` find the
    /// object by it, and no longer by the value it replaced; it is unique per
    /// source across every type holding one, a value given up taken freely;
    /// and an erased personal one is no longer found.
    #[test]
    fn an_external_identifier_is_found_by_its_source_and_unique_per_source() {
        const BOOKS: &str = r#"
module: books
categories: [live, closed]
types:
  Customer:
    attributes:
      ledger_id: { type: string, external: ledger, optional: true }
      nick: { type: string, external: crm, optional: true, personal: true }
    states:
      ACTIVE: { category: live }
    transitions:
      add: { kind: initial, to: ACTIVE, optional_inputs: [ledger_id, nick] }
      relink: { kind: internal, from: [ACTIVE], required_inputs: [ledger_id] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Vendor:
    attributes:
      ledger_ref: { type: string, external: ledger, optional: true }
    states:
      ACTIVE: { category: live }
    transitions:
      add: { kind: initial, to: ACTIVE, optional_inputs: [ledger_ref] }
"#;
        let lib = Library::load(&[("books.yaml".into(), BOOKS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let found = |s: &Store, source: &str, value: &str| {
            s.snapshot()
                .unwrap()
                .external_all()
                .unwrap()
                .get(&(source.to_string(), value.to_string()))
                .cloned()
        };
        // each object's failure, the new one's and that of whichever it
        // collides with
        let refused_as = |v: Verdict| match v {
            Verdict::InvariantViolated { failures, .. } => failures
                .iter()
                .map(|f| format!("{}.{}", f.type_, f.invariant))
                .collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        let c1 = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Customer", true),
            json!({"ledger_id": "X1", "nick": "dd"}),
        ));
        assert_eq!(found(&s, "ledger", "X1"), Some(c1.clone()));
        assert_eq!(found(&s, "crm", "dd"), Some(c1.clone()));
        // relinked, it is found by the new value and not the old
        created(&req(
            &mut s,
            "relink",
            OPERATOR,
            (&c1, false),
            json!({"ledger_id": "X2"}),
        ));
        assert_eq!(found(&s, "ledger", "X1"), None);
        assert_eq!(found(&s, "ledger", "X2"), Some(c1.clone()));
        // unique per source, within the type and across types
        assert!(
            refused_as(req(
                &mut s,
                "add",
                OPERATOR,
                ("Customer", true),
                json!({"ledger_id": "X2"})
            ))
            .contains(&"Customer.ledger_id_unique".to_string())
        );
        // each side of the collision named, the existing one first by id
        assert_eq!(
            refused_as(req(
                &mut s,
                "add",
                OPERATOR,
                ("Vendor", true),
                json!({"ledger_ref": "X2"})
            )),
            ["Customer.ledger_id_unique", "Vendor.ledger_ref_unique"]
        );
        // the value given up is free
        let vendor = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Vendor", true),
            json!({"ledger_ref": "X1"}),
        ));
        assert_eq!(found(&s, "ledger", "X1"), Some(vendor));
        // erased, the personal one is no longer found, the other still is
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&c1, false),
            json!({"reason": "request"}),
        ));
        assert_eq!(found(&s, "crm", "dd"), None);
        assert_eq!(found(&s, "ledger", "X2"), Some(c1));
    }

    /// A read of an object's one-to-many end holds that object's parts,
    /// read through the stored end's index, never every object of the
    /// parts' type, which would make every read of a claim read every claim
    /// line in the store (PERF-SCAN); and a query by a reference's id reads the
    /// objects naming it, never the type whole.
    #[test]
    fn a_one_to_many_end_is_read_by_its_index_not_its_type_whole() {
        let text = r#"
module: lines
categories: [open, closed]
types:
  Order:
    attributes:
      lines: { reference: "Line[]", opposite: order, aggregation: composite, survives: true }
    derived_attributes:
      size: { description: Its lines., expression: count(l in lines) }
    states:
      OPEN: { category: open }
    transitions:
      place: { kind: initial, to: OPEN }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
      qty: { type: int }
    states:
      ACTIVE: { category: open }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order, qty] }
"#;
        let lib = Library::load(&[("lines.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let mut orders = Vec::new();
        for _ in 0..20 {
            let o = created(&req(&mut s, "place", OPERATOR, ("Order", true), json!({})));
            for q in 0..10 {
                created(&req(
                    &mut s,
                    "add",
                    OPERATOR,
                    ("Line", true),
                    json!({"order": &o, "qty": q}),
                ));
            }
            orders.push(o);
        }
        let w = s.snapshot().unwrap();
        let t = w.lib.type_("Order").unwrap();
        let size = Evaluator::new(&w, Some(t), Some(&orders[7]))
            .eval(&crate::expr::parse("size").unwrap())
            .unwrap();
        assert_eq!(size, Value::Int(10));
        // the order and its ten lines, and nothing like the 200 lines held
        assert!(w.held_count() <= 12, "{} held", w.held_count());
        let page = crate::reads::query(
            &w,
            "Line",
            Some(&format!("order.id == \"{}\"", orders[3])),
            &[],
            None,
        )
        .unwrap();
        assert_eq!(page.items.len(), 10);
        assert!(w.held_count() <= 24, "{} held", w.held_count());
    }

    /// A sweep reading each object's parts, as a filter on a derived count
    /// of them does, keys each object it holds into the column indexes a
    /// bounded number of times, since a column rebuilt whenever an object is
    /// held keys every held object again for each one read (READ-COST).
    #[test]
    fn a_sweep_keys_what_it_holds_a_bounded_number_of_times() {
        let text = r#"
module: lines
categories: [open, closed]
types:
  Order:
    attributes:
      lines: { reference: "Line[]", opposite: order, aggregation: composite, survives: true }
    derived_attributes:
      size: { description: Its lines., expression: count(l in lines) }
    states:
      OPEN: { category: open }
    transitions:
      place: { kind: initial, to: OPEN }
  Line:
    attributes:
      order: { reference: Order, opposite: lines }
      qty: { type: int }
    states:
      ACTIVE: { category: open }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order, qty] }
"#;
        let lib = Library::load(&[("lines.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..150 {
            let o = created(&req(&mut s, "place", OPERATOR, ("Order", true), json!({})));
            for q in 0..(i % 6) {
                created(&req(
                    &mut s,
                    "add",
                    OPERATOR,
                    ("Line", true),
                    json!({"order": &o, "qty": q}),
                ));
            }
        }
        let w = s.snapshot().unwrap();
        let page = crate::reads::query(&w, "Order", Some("size > 3"), &[], None).unwrap();
        assert_eq!(page.items.len(), 50);
        let (held, keyed) = (w.held_count(), w.keyed_count());
        assert!(held > 500, "{held} held");
        assert!(keyed <= 3 * held, "{keyed} keyings for {held} held");
    }

    /// A query read page by page in creation order, over a family of two
    /// interleaved types, gives what one read of it gives, each page read
    /// and judged from its cursor a chunk at a time: a page deep in the
    /// result holds the chunks its span needs, since reading the family whole
    /// for each page makes reading a result page by page quadratic
    /// (READ-PAGES).
    #[test]
    fn a_query_read_by_pages_reads_each_from_its_cursor() {
        let text = r#"
module: assets
categories: [live]
types:
  Asset:
    abstract: true
    attributes:
      n: { type: int }
  Laptop:
    extends: Asset
    states:
      IN_USE: { category: live }
    transitions:
      receive: { kind: initial, to: IN_USE, required_inputs: [n] }
  Server:
    extends: Asset
    states:
      RACKED: { category: live }
    transitions:
      receive: { kind: initial, to: RACKED, required_inputs: [n] }
"#;
        let lib = Library::load(&[("assets.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..3000 {
            // the two types interleaved unevenly, so a table's chunk ends
            // before the other's
            let tn = if i % 3 == 0 { "Server" } else { "Laptop" };
            created(&req(
                &mut s,
                "receive",
                OPERATOR,
                (tn, true),
                json!({"n": i}),
            ));
        }
        let filter = Some("n - (n / 100) * 100 == 7");
        let whole: Vec<String> = {
            let w = s.snapshot().unwrap();
            crate::reads::query_page(&w, "Asset", filter, None, &[], None, None, 1000)
                .unwrap()
                .items
                .into_iter()
                .map(|i| i.id)
                .collect()
        };
        assert_eq!(whole.len(), 30);
        let mut paged = Vec::new();
        let mut cursor: Option<String> = None;
        let mut deepest = 0;
        loop {
            let w = s.snapshot().unwrap();
            let page = crate::reads::query_page(
                &w,
                "Asset",
                filter,
                None,
                &[],
                None,
                cursor.as_deref(),
                7,
            )
            .unwrap();
            assert!(page.refused.is_none(), "{:?}", page.refused);
            paged.extend(page.items.into_iter().map(|i| i.id));
            deepest = deepest.max(w.held_count());
            match page.cursor {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }
        assert_eq!(paged, whole);
        // a page of 7 spans about 700 objects, past the first chunk of 256
        // from each type's table: never the family's 3,000
        assert!(deepest < 2000, "a page held {deepest} objects");
    }

    /// A store an earlier release left with a sequence's next value wrapped
    /// past 64 bits refuses only a creation that mints from it, as a value
    /// past its bound, and takes every other write (fourth production review
    /// A-15).
    #[test]
    fn a_wrapped_sequence_refuses_only_what_mints_from_it() {
        let text = r#"
module: desk
categories: [open, closed]
sequences:
  ticket_number: { description: Tickets. }
types:
  Ticket:
    attributes:
      number: { type: string, identifier: { sequence: ticket_number, format: "T-{n}" }, unique: true }
    states:
      OPEN: { category: open }
      DONE: { category: closed, final: true }
    transitions:
      raise: { kind: initial, to: OPEN }
      close: { kind: external, from: OPEN, to: DONE }
  Note:
    attributes:
      text: { type: string }
    states:
      KEPT: { category: open }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
"#;
        let lib = Library::load(&[("desk.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let first = created(&req(&mut s, "raise", OPERATOR, ("Ticket", true), json!({})));
        s.connection()
            .execute(
                "UPDATE of_sequence SET next_value = -9223372036854775808 WHERE name = 'ticket_number'",
                [],
            )
            .unwrap();
        let v = req(&mut s, "raise", OPERATOR, ("Ticket", true), json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        let v = req(&mut s, "close", OPERATOR, (&first, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        let v = req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"text": "kept"}),
        );
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
    }

    /// An external identifier's uniqueness, checked on each object of a
    /// store held whole, as a dry run checks it, is looked up among the
    /// objects holding the same identifier only, since gathering the objects
    /// holding none for every check would hold every write through a large
    /// publish (PUBLISH-SCALE).
    #[test]
    fn an_identifiers_check_gathers_only_its_matches() {
        let text = r#"
module: bills
categories: [open, closed]
types:
  Bill:
    attributes:
      ref: { type: string, external: ledger, optional: true }
    states:
      OPEN: { category: open }
    transitions:
      raise: { kind: initial, to: OPEN, optional_inputs: [ref] }
"#;
        let lib = Library::load(&[("bills.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..400 {
            let inputs = if i % 20 == 0 {
                json!({"ref": format!("L{i}")})
            } else {
                json!({})
            };
            created(&req(&mut s, "raise", OPERATOR, ("Bill", true), inputs));
        }
        let w = s.snapshot().unwrap();
        let all = w.in_order().unwrap();
        let mut checked = 0;
        for o in all.iter().filter(|o| o.type_ == "Bill") {
            assert!(failing_invariants(&w, o).unwrap().is_empty());
            checked += usize::from(!o.attr("ref").is_absent());
        }
        assert_eq!(checked, 20);
        let gathered = w.gathered_count();
        assert!(
            gathered <= 2 * checked,
            "{gathered} gathered for {checked} checks"
        );
    }

    /// An identity's check on each actor of a store held whole, as a
    /// dry run checks every object, looks the identity's folded value up,
    /// sweeping no actors, since a sweep of every actor for each actor
    /// checked makes a publish grow with the square of the actors (seventh
    /// production review PUBLISH-SLOW, ADR-0194 decision 1).
    #[test]
    fn an_identitys_check_sweeps_no_actors() {
        let text = r#"
module: people
categories: [live, closed]
types:
  Person:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [login] }
"#;
        let lib = Library::load(&[("people.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..300 {
            created(&req(
                &mut s,
                "join",
                OPERATOR,
                ("Person", true),
                json!({"login": format!("P{i}")}),
            ));
        }
        let w = s.snapshot().unwrap();
        let all = w.in_order().unwrap();
        let before = w.enumerated_count();
        let mut checked = 0;
        for o in all.iter().filter(|o| o.type_ == "Person") {
            assert!(failing_invariants(&w, o).unwrap().is_empty());
            checked += 1;
        }
        assert_eq!(checked, 300);
        let swept = w.enumerated_count() - before;
        assert!(
            swept <= 4 * checked,
            "{swept} objects swept for {checked} checks"
        );
    }

    /// An actor named by its identity in another case of its ASCII letters
    /// is that actor, recorded under the identity it holds, as uniqueness
    /// compares them; one differing beyond ASCII case is no actor (ADR-0194
    /// decision 5).
    #[test]
    fn an_actor_named_in_another_case_is_that_actor() {
        let text = r#"
module: notes
categories: [live, closed]
types:
  Person:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [login] }
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      jot: { kind: initial, to: OPEN }
"#;
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"login": "Ana.Lee"}),
        ));
        let note = created(&req(&mut s, "jot", "ANA.LEE", ("Note", true), json!({})));
        let w = s.snapshot().unwrap();
        let e = w.log().unwrap().find(|e| e.object_id == note).unwrap();
        assert_eq!(
            (e.actor_id.as_str(), e.actor_kind.as_str()),
            ("Ana.Lee", "human")
        );
        drop(w);
        assert!(matches!(
            req(&mut s, "jot", "ANA.LÉE", ("Note", true), json!({})),
            Verdict::Unsatisfied { ref clause, .. } if clause == "actor_known"
        ));
    }

    /// `referrers` reads each stored end that may name the object by its
    /// column's index, never a type whole, which a filter over a type would
    /// read for each object (seventh production review REFERRERS, ADR-0194
    /// decision 3).
    #[test]
    fn referrers_are_read_by_index_never_a_type_whole() {
        let text = r#"
module: crm
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string }
    states:
      ACTIVE: { category: live, description: Here. }
      GONE: { category: closed, final: true, description: Gone. }
    conditions:
      unreferenced:
        description: Nothing refers to the person.
        expression: count(r in referrers) == 0
        remedy: dependent
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name] }
      remove: { kind: external, from: ACTIVE, to: GONE, guards: { unreferenced: deny } }
  Team:
    description: A team a person leads.
    tracking: record
    attributes:
      lead: { reference: Person }
    states:
      OPEN: { category: live, description: Working. }
      DISBANDED: { category: closed, final: true, description: Ended. }
    transitions:
      form: { kind: initial, to: OPEN, required_inputs: [lead] }
      disband: { kind: external, from: OPEN, to: DISBANDED }
  Order:
    description: An order a person places.
    tracking: record
    attributes:
      buyer: { reference: Person }
    states:
      OPEN: { category: live, description: Placed. }
      CLOSED: { category: closed, final: true, description: Done. }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [buyer] }
      close: { kind: external, from: OPEN, to: CLOSED }
"#;
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let people: Vec<String> = (0..120)
            .map(|i| {
                created(&req(
                    &mut s,
                    "add",
                    OPERATOR,
                    ("Person", true),
                    json!({"name": format!("P{i}")}),
                ))
            })
            .collect();
        for p in &people[..60] {
            created(&req(
                &mut s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"buyer": p}),
            ));
        }
        created(&req(
            &mut s,
            "form",
            OPERATOR,
            ("Team", true),
            json!({"lead": people[100]}),
        ));
        let whole = || {
            (
                crate::world::whole_type_reads("Order"),
                crate::world::whole_type_reads("Team"),
            )
        };
        let before = whole();
        let refused = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "unreferenced");
        assert!(refused(&req(
            &mut s,
            "remove",
            OPERATOR,
            (&people[3], false),
            json!({})
        )));
        assert!(refused(&req(
            &mut s,
            "remove",
            OPERATOR,
            (&people[100], false),
            json!({})
        )));
        assert!(matches!(
            req(&mut s, "remove", OPERATOR, (&people[110], false), json!({})),
            Verdict::Satisfied { .. }
        ));
        assert_eq!(whole(), before);
    }

    /// A page of history ends at [`EVENT_BYTES`] of events as at its limit,
    /// with a cursor going on, and an answer of events past them is refused
    /// with how many positions fit (seventh production review HISTORY,
    /// ADR-0194 decision 6).
    #[test]
    fn a_page_of_events_ends_at_its_bytes() {
        let text = r#"
module: notes
categories: [live]
types:
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      jot: { kind: initial, to: OPEN }
      write: { kind: internal, from: OPEN, required_inputs: [text] }
"#;
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let note = created(&req(&mut s, "jot", OPERATOR, ("Note", true), json!({})));
        let big = "x".repeat(60_000);
        for _ in 0..200 {
            created(&req(
                &mut s,
                "write",
                OPERATOR,
                (&note, false),
                json!({"text": big}),
            ));
        }
        let (page, next) = s
            .history_page(std::slice::from_ref(&note), None, 1000, false)
            .unwrap();
        assert!(page.len() > 50 && page.len() < 200, "{} events", page.len());
        assert_eq!(next, page.last().map(|e| e.position));
        let bytes: usize = page.iter().map(crate::store::event_bytes).sum();
        assert!(bytes < crate::store::EVENT_BYTES + 100_000, "{bytes}");
        let (rest, _) = s
            .history_page(std::slice::from_ref(&note), next, 1000, false)
            .unwrap();
        assert_eq!(page.len() + rest.len(), 201);
        let positions: Vec<i64> = page.iter().chain(&rest).map(|e| e.position).collect();
        assert!(matches!(s.events_within(&positions).unwrap(), Err(fit) if fit < positions.len()));
        assert!(s.events_within(&positions[..10]).unwrap().is_ok());
        // newest first, the page ends at its bytes from the latest down,
        // and the rest goes on before it (ADR-0243 decision 1)
        let (newest, next) = s
            .history_page(std::slice::from_ref(&note), None, 1000, true)
            .unwrap();
        assert!(
            newest.len() > 50 && newest.len() < 200,
            "{} events",
            newest.len()
        );
        assert_eq!(newest[0].position, positions[200]);
        assert_eq!(next, newest.last().map(|e| e.position));
        let (older, last) = s
            .history_page(std::slice::from_ref(&note), next, 1000, true)
            .unwrap();
        assert_eq!(last, None);
        let mut backwards: Vec<i64> = newest.iter().chain(&older).map(|e| e.position).collect();
        backwards.reverse();
        assert_eq!(backwards, positions);
    }

    /// A page of history newest first reads the events oldest first does,
    /// latest first: one object's or a group's, interleaved, at every
    /// limit, each page going on before the last it gave, and from any
    /// position; a group's pages each end at their bytes as one object's,
    /// hold every event once, and decode whole no event they do not hold,
    /// a fetch of a chunk the most they read past it (ADR-0243 decisions 1
    /// and 2).
    #[test]
    fn a_history_newest_first_is_its_oldest_first_reversed() {
        let text = r#"
module: notes
categories: [live]
types:
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      jot: { kind: initial, to: OPEN }
      write: { kind: internal, from: OPEN, required_inputs: [text] }
"#;
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let a = created(&req(&mut s, "jot", OPERATOR, ("Note", true), json!({})));
        let b = created(&req(&mut s, "jot", OPERATOR, ("Note", true), json!({})));
        for n in [&a, &b, &a, &a, &b, &a, &b, &b, &a] {
            created(&req(
                &mut s,
                "write",
                OPERATOR,
                (n, false),
                json!({"text": "x"}),
            ));
        }
        let pages = |s: &Store, ids: &[String], limit: usize, newest_first: bool| {
            let (mut out, mut from) = (Vec::new(), None);
            loop {
                let (page, next) = s.history_page(ids, from, limit, newest_first).unwrap();
                assert!(page.len() <= limit, "{} past {limit}", page.len());
                assert_eq!(next.is_some(), page.len() == limit, "{next:?}");
                out.extend(page.iter().map(|e| e.position));
                match next {
                    Some(p) => from = Some(p),
                    None => return out,
                }
            }
        };
        let group = [a.clone(), b.clone()];
        for ids in [std::slice::from_ref(&a), &group[..]] {
            let all = pages(&s, ids, 1000, false);
            let mut sorted = all.clone();
            sorted.sort_unstable();
            assert_eq!(all, sorted);
            assert_eq!(all.len(), if ids.len() == 1 { 6 } else { 11 });
            for limit in [1, 2, 3, 5, 1000] {
                assert_eq!(pages(&s, ids, limit, false), all, "limit {limit}");
                let mut newest = pages(&s, ids, limit, true);
                newest.reverse();
                assert_eq!(newest, all, "limit {limit}, newest first");
            }
            // from any position, the events before it, the latest first
            for (i, p) in all.iter().enumerate() {
                let (before, next) = s.history_page(ids, Some(*p), 1000, true).unwrap();
                let want: Vec<i64> = all[..i].iter().rev().copied().collect();
                let got: Vec<i64> = before.iter().map(|e| e.position).collect();
                assert_eq!((got, next), (want, None), "before {p}");
            }
        }
        // groups of large events, one object's ahead of the other's small
        // ones and one behind them, so one object's events fill a page:
        // each page ends at its bytes and holds every event once
        let big = "x".repeat(60_000);
        let small = "y".to_string();
        let c = created(&req(&mut s, "jot", OPERATOR, ("Note", true), json!({})));
        let d = created(&req(&mut s, "jot", OPERATOR, ("Note", true), json!({})));
        for (n, text, times) in [
            (&a, &big, 150),
            (&b, &small, 60),
            (&c, &small, 60),
            (&d, &big, 150),
        ] {
            for _ in 0..times {
                created(&req(
                    &mut s,
                    "write",
                    OPERATOR,
                    (n, false),
                    json!({"text": text}),
                ));
            }
        }
        for (ids, total) in [([a.clone(), b.clone()], 221), ([c, d], 212)] {
            for newest_first in [false, true] {
                let (mut seen, mut from, mut cut) = (Vec::new(), None, 0);
                loop {
                    let read = crate::world::events_read();
                    let (page, next) = s.history_page(&ids, from, 1000, newest_first).unwrap();
                    // and decodes whole only the events it holds
                    assert_eq!(crate::world::events_read() - read, page.len() as u64);
                    let bytes: usize = page.iter().map(crate::store::event_bytes).sum();
                    assert!(bytes < crate::store::EVENT_BYTES + 100_000, "{bytes}");
                    seen.extend(page.iter().map(|e| e.position));
                    match next {
                        Some(p) => (from, cut) = (Some(p), cut + 1),
                        None => break,
                    }
                }
                assert!(cut >= 1, "{cut} pages cut by their bytes");
                if newest_first {
                    seen.reverse();
                }
                let mut sorted = seen.clone();
                sorted.sort_unstable();
                sorted.dedup();
                assert_eq!(
                    (seen.len(), &seen),
                    (total, &sorted),
                    "newest first: {newest_first}"
                );
            }
        }
    }

    /// A subscription's lag reads no event whole, and a page of `pull` or of
    /// the log's `export` reads whole only the events it holds and one chunk
    /// more (tenth production review).
    #[test]
    fn a_subscriptions_reads_hold_only_the_events_they_answer() {
        let text = r#"
module: notes
categories: [live]
types:
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      jot: { kind: initial, to: OPEN, optional_inputs: [text] }
"#;
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let sub = created(&req(
            &mut s,
            "subscribe",
            OPERATOR,
            (crate::model::SUBSCRIPTION, true),
            json!({"target_type": "Note", "target_family": false}),
        ));
        let big = "x".repeat(60_000);
        for _ in 0..300 {
            created(&req(
                &mut s,
                "jot",
                OPERATOR,
                ("Note", true),
                json!({"text": big}),
            ));
        }
        s.now += 3600;
        let w = s.snapshot().unwrap();
        let o = w.get(&sub).unwrap().unwrap().clone();
        let before = crate::world::events_read();
        let (lag, _, _) = crate::subscription::lag(&w, &o).unwrap();
        assert!(lag >= 3600, "{lag}");
        assert_eq!(
            crate::world::events_read() - before,
            0,
            "the lag read events whole"
        );
        let before = crate::world::events_read();
        let page = crate::subscription::pull_page(&w, &sub, None, 30).unwrap();
        assert_eq!(page.events.len(), 30);
        assert!(
            crate::world::events_read() - before <= 30,
            "a pull of 30 read {}",
            crate::world::events_read() - before
        );
        let before = crate::world::events_read();
        let out = crate::export::export_page(&w, "log", Some("0"), 1000).unwrap();
        let read = crate::world::events_read() - before;
        assert!(
            read <= out.lines.len() as u64 + 16,
            "an export of {} read {read}",
            out.lines.len()
        );
    }

    /// A derived value computed once in one evaluation, since a chain of
    /// attributes each reading the one before twice would compute each 2^n
    /// times (eleventh production review).
    #[test]
    fn a_derived_chain_is_computed_once_per_read() {
        let mut text = String::from(
            "\nmodule: chain\ncategories: [live]\ntypes:\n  T:\n    attributes:\n      x: { type: int, optional: true }\n    derived_attributes:\n      d0: { expression: \"x + x\" }\n",
        );
        for i in 1..22 {
            text.push_str(&format!(
                "      d{i}: {{ expression: \"d{} + d{}\" }}\n",
                i - 1,
                i - 1
            ));
        }
        text.push_str("    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [x] }\n");
        let lib = Library::load(&[("chain.yaml".into(), text)]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let o = created(&req(&mut s, "make", OPERATOR, ("T", true), json!({"x": 1})));
        let w = s.snapshot().unwrap();
        let t = std::time::Instant::now();
        let read = crate::reads::get(&w, &o).unwrap().unwrap();
        let took = t.elapsed().as_secs_f64();
        let d21 = read
            .derived
            .iter()
            .find(|(d, _)| d == "d21")
            .map(|(_, v)| v.clone());
        assert_eq!(d21, Some(Value::Int(1 << 22)), "{read:?}");
        assert!(took < 2.0, "a read of a chain of 22 took {took:.2} s");
        // at zero each value is given its type by its expression's, typed
        // once each too
        let zero = created(&req(&mut s, "make", OPERATOR, ("T", true), json!({"x": 0})));
        let w = s.snapshot().unwrap();
        let t = std::time::Instant::now();
        let read = crate::reads::get(&w, &zero).unwrap().unwrap();
        let took = t.elapsed().as_secs_f64();
        assert!(
            read.derived
                .iter()
                .any(|(d, v)| d == "d21" && *v == Value::Int(0)),
            "{read:?}"
        );
        assert!(
            took < 2.0,
            "a read of a chain of 22 at zero took {took:.2} s"
        );
    }

    /// A personal value passed to an evaluator is recorded as `(personal)`
    /// in what a guard consulted, on the event, a refusal's attempt and the
    /// log's export (D643).
    #[test]
    fn a_personal_argument_is_consulted_as_personal() {
        let text = "\nmodule: crm\ncategories: [live]\nevaluators:\n  crm:\n    functions:\n      known: { arguments: { email: { type: string } } }\ntypes:\n  Customer:\n    attributes:\n      email: { type: string, personal: true }\n    states:\n      ON: { category: live }\n    conditions:\n      known: { expression: crm.known(email), remedy: dependent }\n    transitions:\n      make: { kind: initial, to: ON, required_inputs: [email] }\n      check: { kind: internal, from: [ON], guards: { known: deny } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let c = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Customer", true),
            json!({"email": "zelda.secret@example.com"}),
        ));
        s.answers.insert("crm.known".into(), "satisfied".into());
        assert_eq!(
            created(&req(&mut s, "check", OPERATOR, (&c, false), json!({}))),
            c
        );
        let checked = s.history(&c).unwrap().pop().unwrap();
        assert_eq!(
            checked.payload["consulted"]["known"]["values"],
            json!({ "crm.known((personal))": "satisfied" })
        );
        s.answers.insert("crm.known".into(), "unsatisfied".into());
        assert!(matches!(
            req(&mut s, "check", OPERATOR, (&c, false), json!({})),
            Verdict::Unsatisfied { .. }
        ));
        let w = s.snapshot().unwrap();
        let row = w.attempts().unwrap().last().unwrap();
        assert_eq!(
            row.consulted["known"]["values"],
            json!({ "crm.known((personal))": "unsatisfied" })
        );
        let page = crate::export::export_page(&w, "log", None, 100).unwrap();
        assert!(
            !page.lines.iter().any(|l| l.contains("zelda")),
            "{:?}",
            page.lines
        );
    }

    /// An object named beside a type is found only as one of that type's
    /// family, so a tool bound to a type takes no other type's object of the
    /// id it is given (D644).
    #[test]
    fn an_object_named_beside_another_type_is_not_found() {
        let text = "\nmodule: two\ncategories: [live, closed]\ntypes:\n  Base:\n    abstract: true\n    attributes:\n      n: { type: int, optional: true }\n  Customer:\n    extends: Base\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      make: { kind: initial, to: ON }\n      revoke: { kind: external, from: [ON], to: OFF }\n  Pass:\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      make: { kind: initial, to: ON }\n      revoke: { kind: external, from: [ON], to: OFF }\n";
        let lib = Library::load(&[("two.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let customer = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Customer", true),
            json!({}),
        ));
        let pass = created(&req(&mut s, "make", OPERATOR, ("Pass", true), json!({})));
        let revoke = |s: &mut Store, id: &str, type_: Option<&str>| {
            request(
                s,
                &Request {
                    transition: "revoke".into(),
                    actor: OPERATOR.into(),
                    object_id: Some(id.to_string()),
                    type_: type_.map(str::to_string),
                    inputs: BTreeMap::new(),
                    occurred_at: None,
                    propose: false,
                    expires_at: None,
                    expected_version: None,
                    target_version: None,
                    principal: None,
                    idempotency_key: None,
                    context: None,
                },
            )
            .unwrap()
            .unwrap()
        };
        assert_eq!(revoke(&mut s, &pass, Some("Customer")), Verdict::NotFound);
        assert!(matches!(
            revoke(&mut s, &customer, Some("Base")),
            Verdict::Satisfied { .. }
        ));
        assert!(matches!(
            revoke(&mut s, &pass, Some("Pass")),
            Verdict::Satisfied { .. }
        ));
    }

    /// A transition calling itself down a reference chain, which both
    /// checkers refuse and an unchecked load may hold, stops past
    /// [`CALL_DEPTH`] links as not run, since 3,000 would overflow the stack
    /// (twelfth production review).
    #[test]
    fn a_chain_of_calls_stops_without_a_crash() {
        // on a stack as large as the service's request threads have
        // (`objectflow-service`'s `WORKER_STACK`), as a request runs
        let ran = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(chain_of_calls)
            .unwrap()
            .join();
        assert!(ran.is_ok());
    }

    fn chain_of_calls() {
        let text = "\nmodule: chain\ncategories: [live]\ntypes:\n  Node:\n    attributes:\n      parent: { reference: Node, optional: true }\n    states:\n      ON: { category: live }\n    transitions:\n      make: { kind: initial, to: ON, optional_inputs: [parent] }\n      poke: { kind: internal, from: [ON], effect: [ { call: { target: parent, transition: poke } } ] }\n";
        let lib = Library::load(&[("chain.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let mut last = created(&req(&mut s, "make", OPERATOR, ("Node", true), json!({})));
        for _ in 0..3_000 {
            last = created(&req(
                &mut s,
                "make",
                OPERATOR,
                ("Node", true),
                json!({"parent": last}),
            ));
        }
        let stopped = request(
            &mut s,
            &Request {
                transition: "poke".into(),
                actor: OPERATOR.into(),
                object_id: Some(last),
                type_: None,
                inputs: BTreeMap::new(),
                occurred_at: None,
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            },
        );
        assert!(
            matches!(&stopped, Ok(Err(NoVerdict::NotRun(NotRun::Unsupported(why)))) if why.contains("deeper than 64")),
            "{stopped:?}"
        );
    }

    /// A derived attribute reading itself through a set, which a version
    /// installed before the checkers refused it may hold, answers a read of
    /// a leaf (eleventh production review).
    #[test]
    fn a_derived_value_reading_itself_through_a_set_answers_a_leaf() {
        let text = "\nmodule: tree\ncategories: [live]\ntypes:\n  Node:\n    attributes:\n      parent: { reference: Node, optional: true, opposite: children }\n      children: { reference: \"Node[]\", opposite: parent }\n    derived_attributes:\n      size: { expression: \"count(c in children) + sum(c in children: c.size)\" }\n    states:\n      LIVE: { category: live }\n    transitions:\n      make: { kind: initial, to: LIVE, optional_inputs: [parent] }\n";
        let lib = Library::load(&[("tree.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let root = created(&req(&mut s, "make", OPERATOR, ("Node", true), json!({})));
        let leaf = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Node", true),
            json!({"parent": root}),
        ));
        let w = s.snapshot().unwrap();
        let size = |id: &str| {
            crate::reads::get(&w, id)
                .unwrap()
                .unwrap()
                .derived
                .into_iter()
                .find(|(d, _)| d == "size")
                .map(|(_, v)| v)
        };
        assert_eq!(size(&leaf), Some(Value::Int(0)));
        assert_eq!(size(&root), Some(Value::Int(1)));
    }

    /// A derived attribute reading itself through a reference, which a
    /// version installed before the checkers refused it may hold, is not run
    /// past [`crate::eval::DERIVED_HOPS`] references (fourteenth production
    /// review N1), since a cycle of two nodes, or a chain of thousands, would
    /// overflow the stack (tenth production review); a chain within the bound
    /// is read; and an identifier's width past what a number fills
    /// refuses its creation as not run (tenth production review). It runs on
    /// a stack as large as the service's request threads have, as a request
    /// runs, since a debug build sits at the edge of the test harness's 2 MiB:
    /// 64 hops need between 1,792 and 2,048 KiB on either backend (measured
    /// 2026-10-18), and a release build needs under 384 KiB.
    #[test]
    fn a_recursive_derived_value_and_a_wide_identifier_stop_without_a_crash() {
        let ran = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(recursive_derived_value_and_wide_identifier)
            .unwrap()
            .join();
        assert!(ran.is_ok());
    }

    fn recursive_derived_value_and_wide_identifier() {
        let text = r#"
module: tree
categories: [live]
sequences:
  node_number:
    description: Numbers nodes.
types:
  Node:
    attributes:
      code: { type: string, identifier: { sequence: node_number, format: "N-{n:1000000}" } }
      parent: { reference: Node, optional: true }
    derived_attributes:
      depth: { expression: "parent.depth + 1" }
    states:
      ON: { category: live }
    transitions:
      make: { kind: initial, to: ON, optional_inputs: [parent] }
      hang: { kind: internal, from: ON, required_inputs: [parent] }
"#;
        let lib = Library::load(&[("tree.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        // the identifier's width: refused as not run, never a panic
        let r = Request {
            transition: "make".into(),
            actor: OPERATOR.into(),
            object_id: None,
            type_: Some("Node".into()),
            inputs: BTreeMap::new(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| request(&mut s, &r)));
        assert!(matches!(made, Ok(Err(_)) | Ok(Ok(Err(_)))), "{made:?}");
        // the same flow without the identifier, so nodes can be made
        let lib = Library::load(&[(
            "tree.yaml".into(),
            text.replace(
                "      code: { type: string, identifier: { sequence: node_number, format: \"N-{n:1000000}\" } }\n",
                "",
            ),
        )])
        .unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let a = created(&req(&mut s, "make", OPERATOR, ("Node", true), json!({})));
        let b = created(&req(
            &mut s,
            "make",
            OPERATOR,
            ("Node", true),
            json!({"parent": a}),
        ));
        // a cycle of two
        created(&req(
            &mut s,
            "hang",
            OPERATOR,
            (&a, false),
            json!({"parent": b}),
        ));
        let w = s.snapshot().unwrap();
        let read = crate::reads::get(&w, &a);
        assert!(
            matches!(&read, Err(NotRun::Unsupported(m)) if m.contains("more than 64 deep")),
            "{read:?}"
        );
        drop(w);
        // a chain within the bound read, its depth counted
        let root = created(&req(&mut s, "make", OPERATOR, ("Node", true), json!({})));
        let mut last = root.clone();
        for _ in 0..40 {
            last = created(&req(
                &mut s,
                "make",
                OPERATOR,
                ("Node", true),
                json!({"parent": last}),
            ));
        }
        let w = s.snapshot().unwrap();
        let read = crate::reads::get(&w, &last).unwrap().unwrap();
        let depth = read
            .derived
            .iter()
            .find(|(d, _)| d == "depth")
            .map(|(_, v)| v.clone());
        // the root's parent absent, so its depth is, and each below unknown
        // past it: what matters is that it is read, not refused
        assert!(depth.is_some(), "{read:?}");
        drop(w);
        // and a chain of 200, its deep end not run, never a crash
        for _ in 0..200 {
            last = created(&req(
                &mut s,
                "make",
                OPERATOR,
                ("Node", true),
                json!({"parent": last}),
            ));
        }
        let w = s.snapshot().unwrap();
        assert!(crate::reads::get(&w, &last).is_err());
    }

    /// A page of `query`, `pull` and `export` ends at [`PAGE_BYTES`] as at
    /// its limit, one item at least, its cursor going on, and the next page
    /// takes up where it ended: nothing passed over, nothing twice; `pull`
    /// and `export` say `more` where a page ended so (ninth production
    /// review N-9).
    ///
    /// [`PAGE_BYTES`]: crate::reads::PAGE_BYTES
    #[test]
    fn a_page_of_a_query_a_pull_or_an_export_ends_at_its_bytes() {
        let text = r#"
module: notes
categories: [live]
types:
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      jot: { kind: initial, to: OPEN, optional_inputs: [text] }
"#;
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let sub = created(&req(
            &mut s,
            "subscribe",
            OPERATOR,
            (crate::model::SUBSCRIPTION, true),
            json!({"target_type": "Note", "target_family": false}),
        ));
        let big = "x".repeat(60_000);
        let mut made = Vec::new();
        for _ in 0..200 {
            made.push(created(&req(
                &mut s,
                "jot",
                OPERATOR,
                ("Note", true),
                json!({"text": big}),
            )));
        }
        let w = s.snapshot().unwrap();
        let bound = crate::reads::PAGE_BYTES + 200_000;
        // a query asking for the text
        let fields = ["text".to_string()];
        let first =
            crate::reads::query_page(&w, "Note", None, None, &[], Some(&fields), None, 1000)
                .unwrap();
        assert!(
            first.items.len() > 50 && first.items.len() < 200,
            "{} items",
            first.items.len()
        );
        let bytes: usize = first.items.len() * 60_000;
        assert!(bytes < bound, "{bytes}");
        let rest = crate::reads::query_page(
            &w,
            "Note",
            None,
            None,
            &[],
            Some(&fields),
            first.cursor.as_deref(),
            1000,
        )
        .unwrap();
        let ids: Vec<&String> = first
            .items
            .iter()
            .chain(&rest.items)
            .map(|i| &i.id)
            .collect();
        assert_eq!(ids, made.iter().collect::<Vec<_>>());
        assert_eq!(rest.cursor, None);
        // a subscription's pull, page after page, each ending at its bytes,
        // the first before the 200 events, which each hold the text as an
        // input and as what it wrote (ADR-0209 decision 1)
        let mut cursor = None;
        let mut pulled_all = 0;
        loop {
            let page = crate::subscription::pull_page(&w, &sub, cursor, 1000).unwrap();
            let pulled: usize = page.events.iter().map(crate::store::event_bytes).sum();
            assert!(pulled < bound, "{pulled}");
            assert!(!page.events.is_empty());
            if cursor.is_none() {
                assert!(page.more && page.events.len() > 20, "{}", page.events.len());
            }
            pulled_all += page.events.len();
            if !page.more {
                break;
            }
            cursor = Some(page.settled);
        }
        assert_eq!(pulled_all, 200);
        // the log's export, its rows one per event, page after page
        let positions = |p: &crate::export::ExportPage| -> Vec<i64> {
            p.lines
                .iter()
                .map(|l| {
                    serde_json::from_str::<Json>(l).unwrap()["position"]
                        .as_i64()
                        .unwrap()
                })
                .collect()
        };
        let mut all: Vec<i64> = Vec::new();
        let mut at = "0".to_string();
        loop {
            let out = crate::export::export_page(&w, "log", Some(&at), 1000).unwrap();
            let exported: usize = out.lines.iter().map(String::len).sum();
            assert!(exported < bound, "{exported}");
            assert!(!out.lines.is_empty());
            if at == "0" {
                assert!(out.more && out.lines.len() < 200, "{}", out.lines.len());
            }
            all.extend(positions(&out));
            if !out.more {
                break;
            }
            at = out.cursor.clone();
        }
        assert!(all.windows(2).all(|p| p[0] < p[1]), "out of order or twice");
        assert_eq!(all.len(), w.last_position().unwrap() as usize);
    }

    /// `available` reads the objects in a state its transition is taken
    /// from, by the state's index, and each one's offer of that transition
    /// alone, never every object of the type (READ-COST).
    #[test]
    fn available_reads_only_the_objects_its_transition_is_taken_from() {
        let text = r#"
module: desk
categories: [open, closed]
types:
  Ticket:
    attributes:
      note: { type: string, optional: true }
    states:
      OPEN: { category: open }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN }
      close: { kind: external, from: OPEN, to: DONE }
"#;
        let lib = Library::load(&[("desk.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..120 {
            let t = created(&req(&mut s, "open", OPERATOR, ("Ticket", true), json!({})));
            if i >= 20 {
                req(&mut s, "close", OPERATOR, (&t, false), json!({}));
            }
        }
        let w = s.snapshot().unwrap();
        let page = crate::reads::available_page(&w, OPERATOR, "Ticket", "close", None, 50).unwrap();
        assert_eq!(page.items.len(), 20);
        assert!(w.held_count() <= 25, "{} held", w.held_count());
    }

    /// An actor named by its identity is found by the identity's column,
    /// holding the actor alone, since a dry run resolves its submitter for
    /// each object, and reading every object of each actor type for each
    /// lookup grows with the store's actors times its objects (DRYRUN-ACTOR).
    #[test]
    fn an_actor_named_by_identity_is_found_by_its_column() {
        let text = r#"
module: people
categories: [live, closed]
types:
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      LEFT: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: ACTIVE, to: LEFT }
"#;
        let lib = Library::load(&[("people.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        for i in 0..200 {
            created(&req(
                &mut s,
                "add",
                OPERATOR,
                ("User", true),
                json!({"login": format!("u{i}@corp.example")}),
            ));
        }
        let w = s.snapshot().unwrap();
        let who = resolve_actor(&w, "u150@corp.example").unwrap().unwrap();
        assert_eq!(
            (who.id.as_str(), who.kind.as_str()),
            ("u150@corp.example", "human")
        );
        assert!(resolve_actor(&w, "nobody@corp.example").unwrap().is_none());
        assert!(w.held_count() <= 3, "{} held", w.held_count());
    }

    /// An actor whose object is in a state declaring `acts: false` is
    /// refused `actor_active`, `dependent`, wherever a final state's is: its
    /// request, a request naming it as the principal, every offer to it, an
    /// import by it and the store's maintenance. Leaving the state lets it
    /// act again, and its final state still refuses it (ADR-0241, issue
    /// #55).
    #[test]
    fn an_actor_in_a_state_that_does_not_act_is_refused_as_in_a_final_one() {
        let text = r#"
module: staff
categories: [live, closed]
types:
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      AWAY: { category: closed, acts: false }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      away: { kind: external, from: ACTIVE, to: AWAY }
      back: { kind: external, from: AWAY, to: ACTIVE }
      leave: { kind: external, from: AWAY, to: GONE }
  Note:
    attributes:
      text: { type: string }
    states:
      KEPT: { category: live }
      DROPPED: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
      drop: { kind: external, from: KEPT, to: DROPPED }
"#;
        let lib = Library::load(&[("staff.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        // a retention, so maintenance runs for an actor that acts
        s.attempt_retention = Some(1);
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let kept = created(&req(
            &mut s,
            "write",
            OPERATOR,
            ("Note", true),
            json!({"text": "x"}),
        ));
        let refused = |v: &Verdict| {
            matches!(v, Verdict::Unsatisfied { clause, remedy: Some(Remedy::Dependent), .. }
                if clause == "actor_active")
        };
        let write = |s: &mut Store| req(s, "write", "ana", ("Note", true), json!({"text": "y"}));
        let for_ana = |s: &mut Store| {
            let r = Request {
                transition: "write".into(),
                actor: OPERATOR.into(),
                object_id: None,
                type_: Some("Note".into()),
                inputs: [("text".to_string(), json!("z"))].into_iter().collect(),
                occurred_at: None,
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: Some("ana".into()),
                idempotency_key: None,
                context: None,
            };
            request(s, &r).unwrap().unwrap()
        };
        let offered = |s: &Store| -> BTreeSet<Option<String>> {
            let w = s.snapshot().unwrap();
            crate::reads::availability(&w, "ana", &kept)
                .unwrap()
                .unwrap()
                .into_iter()
                .map(|o| match o.verdict {
                    Some(Verdict::Unsatisfied { clause, .. }) => Some(clause),
                    _ => None,
                })
                .collect()
        };
        let imported = |s: &mut Store| {
            let batch = crate::import::ImportBatch::default();
            crate::import::import_batch(s, "ana", &batch, &[], true)
                .unwrap()
                .unwrap()
                .refusal
                .map(|r| r.reason)
        };
        let maintained = |s: &mut Store| {
            let task = crate::store::MaintenanceTask {
                name: "prune_attempts".into(),
                before: s.now - 1,
            };
            s.maintain("ana", &task).unwrap().unwrap()
        };
        assert!(matches!(write(&mut s), Verdict::Satisfied { .. }));
        assert!(matches!(for_ana(&mut s), Verdict::Satisfied { .. }));
        assert_eq!(offered(&s), BTreeSet::from([None]));
        assert_eq!(imported(&mut s), None);
        assert!(maintained(&mut s).is_ok());
        // away: refused at every site, as a final state is
        created(&req(&mut s, "away", OPERATOR, (&ana, false), json!({})));
        let v = write(&mut s);
        assert!(refused(&v), "{v:?}");
        let v = for_ana(&mut s);
        assert!(refused(&v), "{v:?}");
        assert_eq!(
            offered(&s),
            BTreeSet::from([Some("actor_active".to_string())])
        );
        assert_eq!(
            imported(&mut s),
            Some("actor_active: the actor ana is in a state it does not act in".to_string())
        );
        assert_eq!(maintained(&mut s), Err("actor_active"));
        // back: acting again
        created(&req(&mut s, "back", OPERATOR, (&ana, false), json!({})));
        assert!(matches!(write(&mut s), Verdict::Satisfied { .. }));
        // gone: the final state refuses still
        created(&req(&mut s, "away", OPERATOR, (&ana, false), json!({})));
        created(&req(&mut s, "leave", OPERATOR, (&ana, false), json!({})));
        let v = write(&mut s);
        assert!(refused(&v), "{v:?}");
    }

    /// `DESIGN.md` §6 step 1 comes before step 2: a key its actor applied
    /// replays nothing once the actor, or the principal the request names,
    /// is in a state it does not act in. The retry is refused `actor_active`
    /// and writes nothing, as the request without its key is. A principal
    /// the store does not know is refused `actor_known`, not answered as a
    /// reused key. Back in a state it acts in, the same retry replays. A
    /// batch's key holds the same (ADR-0182 decision 6, ADR-0228 decision 8).
    #[test]
    fn a_key_replays_nothing_to_an_actor_or_a_principal_that_does_not_act() {
        let text = r#"
module: staff
categories: [live, closed]
types:
  User:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      AWAY: { category: closed, acts: false }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      away: { kind: external, from: ACTIVE, to: AWAY }
      back: { kind: external, from: AWAY, to: ACTIVE }
  Note:
    attributes:
      text: { type: string }
    states:
      KEPT: { category: live }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
"#;
        let lib = Library::load(&[("staff.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("User", true),
            json!({"login": "ana"}),
        ));
        let write = |actor: &str, principal: Option<&str>, text: &str, key: Option<&str>| Request {
            transition: "write".into(),
            actor: actor.into(),
            object_id: None,
            type_: Some("Note".into()),
            inputs: [("text".to_string(), json!(text))].into_iter().collect(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: principal.map(str::to_string),
            idempotency_key: key.map(str::to_string),
            context: None,
        };
        let refused = |v: &Verdict, why: &str| {
            assert!(
                matches!(v, Verdict::Unsatisfied { clause, remedy: Some(Remedy::Dependent), .. }
                    if clause == why),
                "{v:?}"
            );
        };
        let replayed = |v: &Verdict, note: &str| {
            assert!(
                matches!(v, Verdict::Satisfied { object_id, replayed: true, .. } if object_id == note),
                "{v:?}"
            );
        };
        let away = |s: &mut Store| created(&req(s, "away", OPERATOR, (&ana, false), json!({})));
        let back = |s: &mut Store| created(&req(s, "back", OPERATOR, (&ana, false), json!({})));
        // the actor's own key
        let own = write("ana", None, "a", Some("k1"));
        let note = created(&request(&mut s, &own).unwrap().unwrap());
        away(&mut s);
        let before = rows(&s);
        refused(&request(&mut s, &own).unwrap().unwrap(), "actor_active");
        assert_eq!(rows(&s), before, "a refused retry wrote");
        back(&mut s);
        replayed(&request(&mut s, &own).unwrap().unwrap(), &note);
        // a key applied for a principal
        let for_ana = write(OPERATOR, Some("ana"), "b", Some("k2"));
        let note = created(&request(&mut s, &for_ana).unwrap().unwrap());
        away(&mut s);
        let before = rows(&s);
        refused(&request(&mut s, &for_ana).unwrap().unwrap(), "actor_active");
        assert_eq!(rows(&s), before, "a refused retry wrote");
        back(&mut s);
        let unknown = write(OPERATOR, Some("nobody"), "b", Some("k2"));
        refused(&request(&mut s, &unknown).unwrap().unwrap(), "actor_known");
        replayed(&request(&mut s, &for_ana).unwrap().unwrap(), &note);
        // a batch's key, its actor's and its principal's
        for (actor, principal, key) in [("ana", None, "b1"), (OPERATOR, Some("ana"), "b2")] {
            let reqs = [
                write(actor, principal, "c", None),
                write(actor, principal, "d", None),
            ];
            let Batched::Applied(first) = batch(&mut s, &reqs, Some(key)).unwrap().unwrap() else {
                panic!("refused")
            };
            away(&mut s);
            let before = rows(&s);
            let Batched::Refused { index: 0, answer } =
                batch(&mut s, &reqs, Some(key)).unwrap().unwrap()
            else {
                panic!("the batch replayed to an actor or principal away")
            };
            match *answer {
                Ok((v, _)) => refused(&v, "actor_active"),
                Err(e) => panic!("{e:?}"),
            }
            assert_eq!(rows(&s), before, "a refused batch wrote");
            back(&mut s);
            let Batched::Replayed(again) = batch(&mut s, &reqs, Some(key)).unwrap().unwrap() else {
                panic!("the batch ran again under its key")
            };
            for ((v, _), (w, _)) in first.iter().zip(&again) {
                replayed(w, &created(v));
            }
        }
        let reqs = [write(OPERATOR, Some("nobody"), "c", None)];
        let Batched::Refused { index: 0, answer } =
            batch(&mut s, &reqs, Some("b2")).unwrap().unwrap()
        else {
            panic!("a batch naming an unknown principal was not refused")
        };
        match *answer {
            Ok((v, _)) => refused(&v, "actor_known"),
            Err(e) => panic!("{e:?}"),
        }
    }

    /// An actor named by its identity is read from every actor type's
    /// column in one statement, and a read by key is made once in an
    /// operation, what the operation holds still filtered as it changes,
    /// since on PostgreSQL each read is a round trip of its own
    /// (`research/write-throughput.md` §6).
    #[test]
    fn an_actor_and_a_key_are_each_read_once_in_one_statement() {
        let text = r#"
module: crew
categories: [live, closed]
types:
  Pilot:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      LEFT: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: ACTIVE, to: LEFT }
  Drone:
    attributes:
      handle: { type: identity, actor_kind: agent, unique: true }
    states:
      ACTIVE: { category: live }
      RETIRED: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [handle] }
      retire: { kind: external, from: ACTIVE, to: RETIRED }
  Parcel:
    attributes:
      code: { type: string, unique: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      send: { kind: initial, to: OPEN, required_inputs: [code] }
      deliver: { kind: external, from: OPEN, to: DONE }
"#;
        let lib = Library::load(&[("crew.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Pilot", true),
            json!({"login": "ana"}),
        ));
        created(&req(
            &mut s,
            "add",
            OPERATOR,
            ("Drone", true),
            json!({"handle": "d1"}),
        ));
        let a = created(&req(
            &mut s,
            "send",
            OPERATOR,
            ("Parcel", true),
            json!({"code": "A"}),
        ));
        let b = created(&req(
            &mut s,
            "send",
            OPERATOR,
            ("Parcel", true),
            json!({"code": "B"}),
        ));
        let reads = crate::world::keyed_reads;
        {
            let w = s.snapshot().unwrap();
            let at = reads();
            let who = resolve_actor(&w, "d1").unwrap().unwrap();
            assert_eq!((who.id.as_str(), who.kind.as_str()), ("d1", "agent"));
            assert_eq!(resolve_actor(&w, "ana").unwrap().unwrap().kind, "human");
            // the operator's type, the pilots' and the drones', in one
            // statement for each name
            assert_eq!(reads(), at + 2);
            assert_eq!(resolve_actor(&w, "d1").unwrap().unwrap().id, "d1");
            assert_eq!(reads(), at + 2);
            assert!(resolve_actor(&w, "nobody").unwrap().is_none());
            assert_eq!(reads(), at + 3);
        }
        {
            let mut w = s.snapshot().unwrap();
            let ids = |w: &World<'_>, code: &str| -> BTreeSet<String> {
                w.with_key(
                    "Parcel",
                    &["code".to_string()],
                    &[Value::Text(code.to_string())],
                )
                .unwrap()
                .iter()
                .map(|o| o.id.clone())
                .collect()
            };
            let at = reads();
            assert_eq!(ids(&w, "A"), BTreeSet::from([a.clone()]));
            assert_eq!(ids(&w, "A"), BTreeSet::from([a.clone()]));
            assert_eq!(reads(), at + 1);
            // b given A in what the operation holds, the store still holding
            // B: found by A without the store read again, and not by B,
            // though the store finds it by B
            w.get_mut(&b)
                .unwrap()
                .unwrap()
                .attrs
                .insert("code".into(), Value::Text("A".into()));
            assert_eq!(ids(&w, "A"), BTreeSet::from([a.clone(), b.clone()]));
            assert_eq!(reads(), at + 1);
            assert_eq!(ids(&w, "B"), BTreeSet::new());
            assert_eq!(reads(), at + 2);
        }
        // a request by an actor named by identity, its key checked unique:
        // the actor in one statement and the key in one
        let at = reads();
        created(&req(
            &mut s,
            "send",
            "ana",
            ("Parcel", true),
            json!({"code": "C"}),
        ));
        assert_eq!(reads(), at + 2);
        assert!(matches!(
            req(
                &mut s,
                "send",
                "ana",
                ("Parcel", true),
                json!({"code": "C"})
            ),
            Verdict::InvariantViolated { .. }
        ));
    }

    /// A submit takes the dry run prepared on a read beside the writes
    /// where the change and the store's version are what the read saw, and
    /// computes its own where either moved, so no write waits for a dry run
    /// and none records one of another state (DRYRUN-LOCK).
    #[test]
    fn a_submit_takes_a_prepared_dry_run_only_where_nothing_moved() {
        let module = "module: post\ncategories: [open, closed]\ntypes:\n  Parcel:\n    description: A parcel.\n    tracking: record\n    attributes:\n      code: { type: string }\n    states:\n      OPEN: { category: open }\n      DONE: { category: closed, final: true }\n    transitions:\n      send: { kind: initial, to: OPEN, required_inputs: [code] }\n      deliver: { kind: external, from: OPEN, to: DONE }\n";
        let mut s = Store::sandbox(Library::load(&[]).unwrap(), 0).unwrap();
        let draft = |s: &mut Store| {
            created(&req(
                s,
                "draft",
                OPERATOR,
                ("DeclarationChange", true),
                json!({"source": {"post": module}, "source_ref": "test"}),
            ))
        };
        let marked = |s: &Store, c: &str| {
            let mut p = crate::publish::prepare(&s.snapshot().unwrap(), c, OPERATOR)
                .unwrap()
                .unwrap();
            p.report.person_dimensions.push("prepared.marker".into());
            p
        };
        let report = |s: &Store, c: &str| match s
            .snapshot()
            .unwrap()
            .get(c)
            .unwrap()
            .unwrap()
            .attr("report")
        {
            Value::Text(t) => t,
            other => panic!("{other:?}"),
        };
        // nothing moved: the prepared report is the one recorded
        let first = draft(&mut s);
        s.prepared = Some(Box::new(marked(&s, &first)));
        let v = req(&mut s, "submit", OPERATOR, (&first, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        assert!(report(&s, &first).contains("prepared.marker"));
        // the change revised since the read: computed again
        let second = draft(&mut s);
        let stale = marked(&s, &second);
        let revised = req(
            &mut s,
            "revise",
            OPERATOR,
            (&second, false),
            json!({"source": {"post": module.replace("A parcel.", "A parcel, revised.")}, "source_ref": "test"}),
        );
        assert!(matches!(revised, Verdict::Satisfied { .. }), "{revised:?}");
        s.prepared = Some(Box::new(stale));
        let v = req(&mut s, "submit", OPERATOR, (&second, false), json!({}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        assert!(!report(&s, &second).contains("prepared.marker"));
    }

    /// A refused request's row of the attempt log keeps the values of the
    /// inputs its transition declares, and names the rest withheld: what was
    /// sent under a name no declaration marks, or to a transition there is
    /// none of, is no value an erasure could reach (ATTEMPT-INPUTS).
    #[test]
    fn a_refused_attempt_keeps_no_input_its_transition_does_not_declare() {
        let text = r#"
module: desk
categories: [open, closed]
types:
  Ticket:
    attributes:
      code: { type: string }
    states:
      OPEN: { category: open }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [code] }
      close: { kind: external, from: OPEN, to: DONE }
"#;
        let lib = Library::load(&[("desk.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        // refused, an input it does not take among the declared one
        req(
            &mut s,
            "open",
            OPERATOR,
            ("Ticket", true),
            json!({"code": "T-1", "note": "Ysolde Quillfeather's number"}),
        );
        // refused, a transition the type has none of
        req(
            &mut s,
            "clsoe",
            OPERATOR,
            ("Ticket", true),
            json!({"why": "Ysolde again"}),
        );
        let w = s.snapshot().unwrap();
        let rows = w.attempts().unwrap();
        assert_eq!(rows.len(), 2, "{rows:?}");
        let held = format!("{rows:?}");
        assert!(!held.contains("Ysolde"), "{held}");
        assert!(
            held.contains("T-1"),
            "the declared input's value is kept: {held}"
        );
        assert!(rows[0].withheld.contains(&"note".to_string()), "{rows:?}");
        assert!(rows[1].withheld.contains(&"why".to_string()), "{rows:?}");
    }

    /// The operator's retirement is requested by nothing, as its creation
    /// is: it is irreversible, and an agent that retired the operator left
    /// the store with no one answerable for it (ADR-0184 decision 1). It is
    /// refused as not requestable, offered to no one, and `available` for
    /// it refuses; the operator stays active.
    #[test]
    fn the_operators_retirement_is_requested_by_nothing() {
        let mut s = Store::sandbox(Library::load(&[]).unwrap(), 0).unwrap();
        let v = req(&mut s, "retire", OPERATOR, (OPERATOR, false), json!({}));
        assert!(matches!(v, Verdict::NotRequestable { .. }), "{v:?}");
        let w = s.snapshot().unwrap();
        assert_eq!(w.get(OPERATOR).unwrap().unwrap().state, "ACTIVE");
        let offers = crate::reads::availability(&w, OPERATOR, OPERATOR)
            .unwrap()
            .unwrap();
        assert!(
            offers.iter().all(|o| o.transition != "retire"),
            "{offers:?}"
        );
        let page =
            crate::reads::available_page(&w, OPERATOR, "Operator", "retire", None, 10).unwrap();
        assert_eq!(page.refused.as_deref(), Some("not_requestable"));
    }

    const TALLY: &str = "module: tally
categories: [live, closed]
types:
  Tally:
    description: A count.
    tracking: record
    attributes:
      n: { type: int }
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
    conditions:
      small: { description: Small., expression: n * 2 < 100, remedy: unreachable_from_here }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [n] }
      add:
        kind: internal
        from: OPEN
        inputs: { by: { type: int } }
        effect:
          - assign: { location: n, expr: n + inputs.by }
      negate:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: n, expr: -n }
      halve:
        kind: internal
        from: OPEN
        inputs: { by: { type: int } }
        effect:
          - assign: { location: n, expr: n / inputs.by }
      check: { kind: internal, from: OPEN, guards: { small: deny } }
";

    /// An effect whose arithmetic of present values has none, an integer
    /// past 64 bits, a negation of the least or a division by zero, refuses
    /// its request as `value_in_range`, naming its object and storing
    /// nothing; a guard over the same arithmetic refuses it so too
    /// (production review F5, ADR-0185, ADR-0205 decision 2).
    const VALS: &str = r#"module: vals
categories: [live, closed]
types:
  Item:
    description: Values held at their types.
    tracking: record
    attributes:
      d2: { type: "decimal(10,2)", default: 5 }
      d4: { type: "decimal(12,4)", optional: true }
      n: { type: int, optional: true }
      label: { type: string, optional: true }
      tags: { type: "string[]", optional: true }
      big: { type: int, optional: true }
      huge: { type: int, optional: true }
    derived_attributes:
      twice: { expression: huge * 2 }
    invariants:
      doubled: { expression: big is null or big * 2 <= 100 }
    conditions:
      decided: { description: Decided on its left., expression: label is null or huge * 2 > 0, remedy: unreachable_from_here }
    states:
      OPEN: { category: live, description: Open. }
    transitions:
      open: { kind: initial, to: OPEN, optional_inputs: [big, d2] }
      third:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: d4, expr: d2 / 3 }
      count:
        kind: internal
        from: OPEN
        inputs: { k: { type: int } }
        effect:
          - assign: { location: d2, expr: inputs.k }
      price:
        kind: internal
        from: OPEN
        inputs: { p: { type: "decimal(10,2)" } }
        effect:
          - assign: { location: d2, expr: inputs.p }
      times:
        kind: internal
        from: OPEN
        inputs: { k: { type: int } }
        effect:
          - assign: { location: n, expr: inputs.k * d2 }
      text:
        kind: internal
        from: OPEN
        inputs: { s: { type: string } }
        effect:
          - assign: { location: n, expr: inputs.s }
      tag:
        kind: internal
        from: OPEN
        effect:
          - add: { location: tags, expr: label }
      narrow:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: d2, expr: d4 }
      nudge:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: d2, expr: d2 + 0.005 }
      spawn:
        kind: internal
        from: OPEN
        effect:
          - create: { type: Item, transition: open, inputs: { d2: 7 } }
      grow:
        kind: internal
        from: OPEN
        inputs: { h: { type: int } }
        effect:
          - assign: { location: huge, expr: inputs.h }
      poke: { kind: internal, from: OPEN, guards: { decided: deny } }
      sweep:
        kind: internal
        from: OPEN
        effect:
          - foreach:
              item: x
              array: "{1, 2, -3}"
              where: "x * 4611686018427387904 > 0"
              limit: 5
              steps:
                - assign: { location: n, expr: x }
"#;

    /// A value is written as its attribute's type holds it, by a default, an
    /// effect and a creation's argument alike: an integer to a decimal at its
    /// scale; a decimal to an integer only where it is whole; a value of
    /// another kind, or an absent element added to a set, refused
    /// `value_in_range`; and a quotient written to a wider decimal divided
    /// once at its scale (the audit's values W1 to W4 and W6, ADR-0205
    /// decision 1).
    #[test]
    fn a_value_is_written_as_its_type_holds_it() {
        use crate::value::Decimal;
        let lib = Library::load(&[("vals.yaml".into(), VALS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let dec = |t: &str| Value::Decimal(Decimal::parse(t).unwrap());
        let held =
            |s: &Store, id: &str, a: &str| s.snapshot().unwrap().get(id).unwrap().unwrap().attr(a);
        let out = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, remedy: Some(Remedy::UnreachableFromHere) } if clause == "value_in_range");
        let item = created(&req(&mut s, "open", OPERATOR, ("Item", true), json!({})));
        assert_eq!(held(&s, &item, "d2"), dec("5.00"));
        created(&req(&mut s, "third", OPERATOR, (&item, false), json!({})));
        assert_eq!(held(&s, &item, "d4"), dec("1.6667"));
        created(&req(
            &mut s,
            "count",
            OPERATOR,
            (&item, false),
            json!({"k": 7}),
        ));
        assert_eq!(held(&s, &item, "d2"), dec("7.00"));
        created(&req(
            &mut s,
            "times",
            OPERATOR,
            (&item, false),
            json!({"k": 3}),
        ));
        assert_eq!(held(&s, &item, "n"), Value::Int(21));
        created(&req(
            &mut s,
            "price",
            OPERATOR,
            (&item, false),
            json!({"p": "1.50"}),
        ));
        assert!(out(&req(
            &mut s,
            "times",
            OPERATOR,
            (&item, false),
            json!({"k": 7})
        )));
        assert!(out(&req(
            &mut s,
            "text",
            OPERATOR,
            (&item, false),
            json!({"s": "3"})
        )));
        assert_eq!(held(&s, &item, "n"), Value::Int(21));
        assert!(out(&req(
            &mut s,
            "tag",
            OPERATOR,
            (&item, false),
            json!({})
        )));
        // a plain write that would round its decimal is refused, as §8.3
        // permits rounding a product or a quotient alone (W5)
        assert!(out(&req(
            &mut s,
            "narrow",
            OPERATOR,
            (&item, false),
            json!({})
        )));
        assert!(out(&req(
            &mut s,
            "nudge",
            OPERATOR,
            (&item, false),
            json!({})
        )));
        assert_eq!(held(&s, &item, "d2"), dec("1.50"));
        created(&req(&mut s, "spawn", OPERATOR, (&item, false), json!({})));
        let w = s.snapshot().unwrap();
        let spawned: Vec<Value> = w
            .of_type("Item")
            .unwrap()
            .iter()
            .filter(|o| o.id != item)
            .map(|o| o.attr("d2"))
            .collect();
        assert_eq!(spawned, vec![dec("7.00")]);
    }

    /// Arithmetic past its bound is refused wherever it is read, never
    /// unknown: an invariant refuses its request; a loop's filter refuses it;
    /// and a read of a derived value or by a filter refuses the read (the
    /// audit's values U1 to U4, ADR-0205 decision 2).
    #[test]
    fn arithmetic_past_its_bound_is_refused_where_it_is_read() {
        let lib = Library::load(&[("vals.yaml".into(), VALS.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let out = |v: &Verdict| matches!(v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range");
        assert!(out(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Item", true),
            json!({"big": 1i64 << 62})
        )));
        assert!(matches!(
            req(&mut s, "open", OPERATOR, ("Item", true), json!({"big": 60})),
            Verdict::InvariantViolated { .. }
        ));
        let item = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Item", true),
            json!({"big": 10}),
        ));
        assert!(out(&req(
            &mut s,
            "sweep",
            OPERATOR,
            (&item, false),
            json!({})
        )));
        let w = s.snapshot().unwrap();
        assert_eq!(w.get(&item).unwrap().unwrap().attr("n"), Value::Absent);
        assert!(crate::reads::get(&w, &item).is_ok());
        created(&req(
            &mut s,
            "grow",
            OPERATOR,
            (&item, false),
            json!({"h": i64::MAX}),
        ));
        let w = s.snapshot().unwrap();
        let refused = Err(NotRun::OutOfRange(item.clone()));
        assert_eq!(crate::reads::get(&w, &item).map(|_| ()), refused);
        let q = |f: &str| crate::reads::query(&w, "Item", Some(f), &[], None).map(|_| ());
        assert_eq!(q("huge + 1 > 0"), refused);
        assert_eq!(q("not (huge + 1 > 0)"), refused);
        assert_eq!(q("huge is not null"), Ok(()));
        // the side of an `or` that does not decide refuses nothing, though a
        // guard reads it for the record
        created(&req(&mut s, "poke", OPERATOR, (&item, false), json!({})));
    }

    /// Where an actor type marks its identity personal, a guard's consulted
    /// key writes an argument of type `identity` as `(personal)`, as a
    /// personal one (the audit's personal data S19); and an erasure masks one
    /// a store wrote before, so it leaves the store (S20, ADR-0205 decision
    /// 6).
    #[test]
    fn a_consulted_identity_is_masked_and_an_erasure_masks_one_written_before() {
        let text = "\nmodule: crm\ncategories: [live]\nevaluators:\n  crm:\n    functions:\n      known: { arguments: { who: { type: identity } } }\ntypes:\n  Person:\n    attributes:\n      login: { type: identity, actor_kind: human, personal: true, optional: true }\n    states:\n      ON: { category: live }\n    transitions:\n      join: { kind: initial, to: ON, required_inputs: [login] }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n  Memo:\n    attributes:\n      author: { type: identity, optional: true }\n    states:\n      ON: { category: live }\n    conditions:\n      known: { expression: crm.known(author), remedy: dependent }\n    transitions:\n      write: { kind: initial, to: ON, effect: [ { assign: { location: author, expr: actor.id } } ] }\n      vouch: { kind: internal, from: [ON], guards: { known: deny } }\n";
        let lib = Library::load(&[("crm.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let email = "zelda@corp.example";
        let zed = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"login": email}),
        ));
        let memo = created(&req(&mut s, "write", email, ("Memo", true), json!({})));
        s.answers.insert("crm.known".into(), "satisfied".into());
        created(&req(&mut s, "vouch", OPERATOR, (&memo, false), json!({})));
        let vouched = s.history(&memo).unwrap().pop().unwrap();
        assert_eq!(
            vouched.payload["consulted"]["known"]["values"],
            json!({ "crm.known((personal))": "satisfied" })
        );
        // as a store an earlier release wrote it, the address in the key
        let unmasked = vouched
            .payload
            .to_string()
            .replace("crm.known((personal))", &format!("crm.known({email})"));
        s.connection()
            .execute(
                "UPDATE of_event SET payload = ?1 WHERE position = ?2",
                crate::db::params![unmasked, vouched.position],
            )
            .unwrap();
        created(&req(
            &mut s,
            "forget",
            OPERATOR,
            (&zed, false),
            json!({"reason": "asked"}),
        ));
        let held: Vec<String> = s
            .connection()
            .prepare("SELECT payload FROM of_event")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(held.iter().all(|p| !p.contains(email)), "{held:?}");
    }

    /// An actor's identity is written only at its creation: a later
    /// transition changing it is refused `identity_unchanged`, naming the
    /// actor (the audit's write path I-01, ADR-0205 decision 5); one writing
    /// the identity it holds changes nothing and passes.
    #[test]
    fn an_actors_identity_is_written_only_at_its_creation() {
        let text = "\nmodule: crew\ncategories: [live, closed]\ntypes:\n  Person:\n    attributes:\n      login: { type: identity, actor_kind: human }\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      join: { kind: initial, to: ON, required_inputs: [login] }\n      relogin: { kind: internal, from: [ON], required_inputs: [login] }\n      leave: { kind: external, from: [ON], to: OFF }\n";
        let lib = Library::load(&[("crew.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let ana = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"login": "ana"}),
        ));
        assert_eq!(
            req(
                &mut s,
                "relogin",
                OPERATOR,
                (&ana, false),
                json!({"login": "anna"})
            ),
            Verdict::Unsatisfied {
                clause: "identity_unchanged".into(),
                remedy: Some(Remedy::UnreachableFromHere),
            }
        );
        created(&req(
            &mut s,
            "relogin",
            OPERATOR,
            (&ana, false),
            json!({"login": "ana"}),
        ));
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.get(&ana).unwrap().unwrap().attr("login"),
            Value::Text("ana".into())
        );
    }

    /// An actor named by a string that is an object's id and, in any case,
    /// another actor's identity names neither, which an earlier release's
    /// store can hold (the audit's write path I-02, D669); named by its own
    /// object's id, the person still acts.
    #[test]
    fn an_actor_named_ambiguously_is_no_actor() {
        let text = "\nmodule: crew\ncategories: [live, closed]\ntypes:\n  Person:\n    attributes:\n      login: { type: identity, actor_kind: human }\n    states:\n      ON: { category: live }\n      OFF: { category: closed, final: true }\n    transitions:\n      join: { kind: initial, to: ON, required_inputs: [login] }\n      leave: { kind: external, from: [ON], to: OFF }\n  Bot:\n    attributes:\n      name: { type: identity, actor_kind: agent }\n    states:\n      UP: { category: live }\n      DOWN: { category: closed, final: true }\n    transitions:\n      start: { kind: initial, to: UP, required_inputs: [name] }\n      stop: { kind: external, from: [UP], to: DOWN }\n";
        let lib = Library::load(&[("crew.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let bot = created(&req(
            &mut s,
            "start",
            OPERATOR,
            ("Bot", true),
            json!({"name": "helper"}),
        ));
        let person = created(&req(
            &mut s,
            "join",
            OPERATOR,
            ("Person", true),
            json!({"login": "ana"}),
        ));
        // as an earlier release could leave it: her identity, the bot's id
        s.connection()
            .execute(
                "UPDATE t_person SET login = ?1 WHERE id = ?2",
                [bot.to_uppercase(), person.clone()],
            )
            .unwrap();
        assert_eq!(
            req(
                &mut s,
                "join",
                &bot,
                ("Person", true),
                json!({"login": "bo"})
            ),
            Verdict::Unsatisfied {
                clause: "actor_known".into(),
                remedy: Some(Remedy::Dependent),
            }
        );
        created(&req(
            &mut s,
            "join",
            &person,
            ("Person", true),
            json!({"login": "cy"}),
        ));
    }

    /// An unsatisfied clause names the inputs it reads, in the order its
    /// transition declares them, so a form marks the fields a guard refused
    /// as an `invalid_input` marks its own (issue #28, ADR-0224): a rule over
    /// two inputs names both, written the other way round in its
    /// expression; one over one names it; a generated `<attribute>_provided`
    /// names its attribute's input; a rule over the stored object names none,
    /// and so does a clause the transition does not guard with.
    #[test]
    fn an_unsatisfied_clause_names_the_inputs_it_reads() {
        const DESK: &str = r#"
module: desk
categories: [live, closed]
types:
  Booking:
    description: A desk booked for some days.
    tracking: record
    attributes:
      first_day: { type: date }
      last_day: { type: date }
      note: { type: string, optional: true }
    states:
      BOOKED: { description: Booked., category: live }
      RELEASED: { description: Released., category: closed, final: true }
    conditions:
      days_in_order:
        description: The booking ends on or after the day it starts.
        expression: inputs.first_day <= inputs.last_day
        remedy: self_serviceable
      later:
        description: An extension ends later.
        expression: inputs.last_day > last_day
        remedy: self_serviceable
      not_yet:
        description: Not before it starts.
        expression: first_day > last_day
        remedy: dependent
    transitions:
      book: { kind: initial, to: BOOKED, required_inputs: [last_day, first_day], guards: { days_in_order: deny } }
      extend: { kind: internal, from: BOOKED, required_inputs: [last_day], guards: { later: deny } }
      annotate: { kind: internal, from: BOOKED, required_inputs: [note] }
      release: { kind: external, from: BOOKED, to: RELEASED, guards: { not_yet: deny } }
"#;
        let lib = Library::load(&[("desk.yaml".into(), DESK.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let told = |s: &mut Store, xn: &str, on: (&str, bool), inputs: Json| {
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: (!on.1).then(|| on.0.to_string()),
                type_: on.1.then(|| on.0.to_string()),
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
            request_told(s, &r).unwrap().unwrap()
        };
        let clause_and_inputs = |(v, t): (Verdict, Told)| match v {
            Verdict::Unsatisfied { clause, .. } => (clause, t.inputs),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            clause_and_inputs(told(
                &mut s,
                "book",
                ("Booking", true),
                json!({"first_day": "2026-11-09", "last_day": "2026-11-02"})
            )),
            // in the order the transition declares them, not the order the
            // expression reads them in nor their names'
            (
                "days_in_order".into(),
                vec!["last_day".into(), "first_day".into()]
            )
        );
        let (v, _) = told(
            &mut s,
            "book",
            ("Booking", true),
            json!({"first_day": "2026-11-09", "last_day": "2026-11-10"}),
        );
        let id = created(&v);
        assert_eq!(
            clause_and_inputs(told(
                &mut s,
                "extend",
                (&id, false),
                json!({"last_day": "2026-11-10"})
            )),
            ("later".into(), vec!["last_day".into()])
        );
        assert_eq!(
            clause_and_inputs(told(&mut s, "annotate", (&id, false), json!({}))),
            ("note_provided".into(), vec!["note".into()])
        );
        // a rule over the stored object alone reads no input
        assert_eq!(
            clause_and_inputs(told(&mut s, "release", (&id, false), json!({}))),
            ("not_yet".into(), Vec::<String>::new())
        );
        // a clause the transition does not guard with, here another
        // transition's over an input this one declares too, names none: it
        // is a refusal of something the request reached, not of its form
        let t = s.lib.type_("Booking").unwrap();
        assert_eq!(
            clause_inputs(t, t.transition("extend").unwrap(), "days_in_order"),
            Vec::<String>::new()
        );
        assert_eq!(
            clause_inputs(t, t.transition("extend").unwrap(), "first_day_provided"),
            Vec::<String>::new()
        );
    }

    /// An item admitted with its units, each entry a unit's lot and
    /// quantity, the step naming its item and cap (issue #115, ADR-0294).
    const STOCKING: &str = r#"
module: stocking
categories: [live, closed]
types:
  Item:
    attributes:
      code: { type: string }
      cap: { type: int }
    states:
      LISTED: { category: live }
    transitions:
      admit:
        kind: initial
        to: LISTED
        required_inputs: [code, cap]
        effect:
          - create: { type: Unit, transition: add, inputs: { item: this, cap: inputs.cap }, each: units, limit: 5 }
          - create: { type: Note, transition: write, inputs: { text: inputs.code } }
  Unit:
    attributes:
      item: { reference: Item }
      qty: { type: int }
      lot: { type: string }
      cap: { type: int }
    conditions:
      item_holds_any: { expression: inputs.cap > 0, remedy: self_serviceable }
      lot_or_none: { expression: inputs.lot != "none" or inputs.qty == 0, remedy: self_serviceable }
      within_cap: { expression: inputs.qty <= inputs.cap, remedy: self_serviceable }
    states:
      OPEN: { category: live }
    transitions:
      add:
        kind: initial
        to: OPEN
        required_inputs: [item, qty, lot, cap]
        guards: { item_holds_any: deny, lot_or_none: deny, within_cap: deny }
        effect:
          - create: { type: Note, transition: write, inputs: { text: inputs.lot } }
  Note:
    attributes:
      text: { type: string }
    conditions:
      legible: { expression: inputs.text != "smudged", remedy: self_serviceable }
    states:
      KEPT: { category: live }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text], guards: { legible: deny } }
"#;

    /// A creation refused for an entry by a guard of the transition it
    /// creates by names the entry's fields that guard reads, in the order
    /// the target declares them, so a form marks them in that entry (issue
    /// #115, ADR-0294): a rule over two of the entry's fields names both,
    /// as a request of the target names them; one over a field and an input
    /// the step names names the field alone; one over the step's alone
    /// names none. A guard deeper than the entry's object, and one of a
    /// creation no `each` made, name none (ADR-0224 decision 2). `check`
    /// answers as the request does.
    #[test]
    fn a_creation_refused_for_an_entry_names_the_fields_its_rule_reads() {
        let lib = Library::load(&[("stocking.yaml".into(), STOCKING.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let admit = |cap: i64, units: Json| {
            asked(
                "admit",
                ("Item", true),
                json!({"code": "A-1", "cap": cap, "units": units}),
            )
        };
        let unit = |lot: &str, qty: i64| json!({"lot": lot, "qty": qty});
        // the entry, the leaf's clause and what it tells, on request and
        // on check alike
        let entry_told = |s: &mut Store, r: &Request| {
            let checked = check(s, r).unwrap().unwrap();
            let (v, t) = request_told(s, r).unwrap().unwrap();
            assert_eq!((&checked.verdict, &checked.told), (&v, &t), "{r:?}");
            let Verdict::CallRefused { entry, verdict, .. } = &v else {
                panic!("{v:?}")
            };
            let leaf = match &**verdict {
                Verdict::Unsatisfied { clause, .. } => clause.clone(),
                Verdict::CallRefused { clause, .. } => clause.clone().unwrap_or_default(),
                other => panic!("{other:?}"),
            };
            (*entry, leaf, t.inputs)
        };
        let names = |ns: &[&str]| ns.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        // two of the entry's fields, in the target's declared order, not
        // the expression's nor their names'
        assert_eq!(
            entry_told(&mut s, &admit(5, json!([unit("L1", 1), unit("none", 2)]))),
            (Some(1), "lot_or_none".into(), names(&["qty", "lot"]))
        );
        // a field beside an input the step names: the field alone
        assert_eq!(
            entry_told(&mut s, &admit(5, json!([unit("L1", 9)]))),
            (Some(0), "within_cap".into(), names(&["qty"]))
        );
        // an input the step names alone: none
        assert_eq!(
            entry_told(&mut s, &admit(0, json!([unit("L1", 1)]))),
            (Some(0), "item_holds_any".into(), names(&[]))
        );
        // a guard of an object the entry's creation made in turn: none
        assert_eq!(
            entry_told(&mut s, &admit(5, json!([unit("smudged", 1)]))),
            (Some(0), "Note.legible".into(), names(&[]))
        );
        // a batch's refused request tells it as the request alone does
        let refused = admit(5, json!([unit("L1", 1), unit("none", 2)]));
        let Ok(Batched::Refused { index, answer }) = batch(
            &mut s,
            &[
                asked("admit", ("Item", true), json!({"code": "A-0", "cap": 5})),
                refused,
            ],
            None,
        )
        .unwrap() else {
            panic!("the batch applied")
        };
        let (v, t) = (*answer).unwrap();
        assert!(
            matches!(&v, Verdict::CallRefused { entry: Some(1), .. }),
            "{v:?}"
        );
        assert_eq!((index, t.inputs), (1, names(&["qty", "lot"])));
        // the target requested itself names both the entry's fields, and
        // the step's input too, which is the caller's there (ADR-0224)
        let item = created(&req(
            &mut s,
            "admit",
            OPERATOR,
            ("Item", true),
            json!({"code": "A-2", "cap": 5}),
        ));
        let (v, t) = request_told(
            &mut s,
            &asked(
                "add",
                ("Unit", true),
                json!({"item": item, "lot": "none", "qty": 9, "cap": 5}),
            ),
        )
        .unwrap()
        .unwrap();
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "lot_or_none"),
            "{v:?}"
        );
        assert_eq!(t.inputs, names(&["qty", "lot"]));
        let (v, t) = request_told(
            &mut s,
            &asked(
                "add",
                ("Unit", true),
                json!({"item": item, "lot": "L1", "qty": 9, "cap": 5}),
            ),
        )
        .unwrap()
        .unwrap();
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "within_cap"),
            "{v:?}"
        );
        assert_eq!(t.inputs, names(&["qty", "cap"]));
        // a creation no each made names none, its guard reading an input
        // of the step's
        let (v, t) = request_told(
            &mut s,
            &asked(
                "admit",
                ("Item", true),
                json!({"code": "smudged", "cap": 5}),
            ),
        )
        .unwrap()
        .unwrap();
        assert!(
            matches!(&v, Verdict::CallRefused { entry: None, clause, .. } if clause.as_deref() == Some("Note.legible")),
            "{v:?}"
        );
        assert_eq!(t.inputs, names(&[]));
    }

    /// A library is walked once for the names it marks personal, however
    /// many requests read them, each request's digest among them, and its
    /// clones share the walk; a type held retired afterwards starts the walk
    /// again, so its personal attribute is masked as any other (issue #116).
    #[test]
    fn a_library_is_walked_for_its_personal_names_once() {
        const CONTACTS: &str = r#"
module: contacts
categories: [live, closed]
types:
  Contact:
    attributes:
      name: { type: string }
      email: { type: string, personal: true }
    states:
      ACTIVE: { category: live }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name, email] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        const TEAMS: &str = r#"
module: contacts
categories: [live, closed]
types:
  Team:
    attributes:
      title: { type: string }
    states:
      ACTIVE: { category: live }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [title] }
"#;
        let lib = Library::load(&[("contacts.yaml".into(), CONTACTS.into())]).unwrap();
        let mut s = Store::sandbox(lib.clone(), 0).unwrap();
        let walks = crate::eval::personal_walks();
        for n in 0..5 {
            let v = req(
                &mut s,
                "add",
                OPERATOR,
                ("Contact", true),
                json!({"name": format!("c{n}"), "email": "c@example.com"}),
            );
            assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        }
        assert_eq!(crate::eval::personal_walks() - walks, 1);
        // the clone the store holds walked it for the library it came from
        assert!(crate::eval::personal_names(&lib).contains("email"));
        assert_eq!(crate::eval::personal_walks() - walks, 1);
        // a version dropping the type, read before it holds the type retired
        let mut next = Library::load(&[("contacts.yaml".into(), TEAMS.into())]).unwrap();
        assert!(!crate::eval::personal_names(&next).contains("email"));
        let contact = lib.type_("Contact").unwrap();
        next.hold_retired("Contact".into(), crate::publish::retired(contact));
        assert!(crate::eval::personal_names(&next).contains("email"));
    }

    #[test]
    fn an_effects_arithmetic_past_its_bound_is_refused() {
        let lib = Library::load(&[("tally.yaml".into(), TALLY.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        let told = |s: &mut Store, xn: &str, id: &str, inputs: Json| {
            let mut r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(id.into()),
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
            r.inputs = inputs
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect();
            request_told(s, &r).unwrap().unwrap()
        };
        let big = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Tally", true),
            json!({"n": i64::MAX - 5}),
        ));
        let least = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Tally", true),
            json!({"n": i64::MIN}),
        ));
        for (xn, id, inputs) in [
            ("add", &big, json!({"by": 6})),
            ("negate", &least, json!({})),
            ("halve", &big, json!({"by": 0})),
        ] {
            let (v, t) = told(&mut s, xn, id, inputs);
            assert!(
                matches!(&v, Verdict::Unsatisfied { clause, remedy: Some(Remedy::UnreachableFromHere) } if clause == "value_in_range"),
                "{xn}: {v:?}"
            );
            assert_eq!(t.objects, vec![id.clone()], "{xn}");
        }
        let w = s.snapshot().unwrap();
        assert_eq!(
            w.get(&big).unwrap().unwrap().attrs.get("n"),
            Some(&crate::value::Value::Int(i64::MAX - 5))
        );
        // a guard whose arithmetic passes its bound refuses its request
        // so too (ADR-0205 decision 2)
        let (v, t) = told(&mut s, "check", &big, json!({}));
        assert!(
            matches!(&v, Verdict::Unsatisfied { clause, .. } if clause == "value_in_range"),
            "{v:?}"
        );
        assert_eq!(t.objects, vec![big.clone()]);
        let (v, _) = told(&mut s, "add", &big, json!({"by": 5}));
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
    }

    /// A slot a hold refers to, in a module that may not import the holds'
    /// (issue #103, ADR-0292): a hold follows its slot's `cancel` and
    /// `rename`, a lock its `cancel`, and a tag its hold's `release`, a
    /// follow of a follow; the slot's shifts are its parts, cascaded first.
    const FOLLOW_HUB: &str = r#"
module: hub
categories: [live, closed]
types:
  Slot:
    attributes:
      label: { type: string }
      cap: { type: int, default: 9 }
      shifts: { reference: "Shift[]", opposite: slot, aggregation: composite, cascade: [ { on: [cancel], transition: end, limit: 10 } ] }
    states:
      OPEN: { category: live }
      CANCELLED: { category: closed, final: true }
    conditions:
      few_holds: { expression: "count(r in referrers) <= cap", remedy: dependent }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label], optional_inputs: [cap] }
      rename: { kind: internal, from: [OPEN], required_inputs: [label] }
      recount: { kind: internal, from: [OPEN] }
      staff: { kind: internal, from: [OPEN], effect: [ { create: { type: Shift, transition: add, inputs: { slot: this } } } ] }
      cancel:
        kind: external
        from: [OPEN]
        to: CANCELLED
        proposable: true
        guards: { few_holds: deny }
        inputs:
          why: { type: string, optional: true }
  Shift:
    attributes:
      slot: { reference: Slot, opposite: shifts }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [slot], only_via: [Slot.staff] }
      end: { kind: external, from: [ON], to: OFF }
"#;

    const FOLLOW_HOLDS: &str = r#"
module: holds
imports: { hub: [Slot] }
categories: [live, closed]
types:
  Lock:
    attributes:
      slot: { reference: Slot, follows: [ { on: [cancel], transition: open_up, limit: 5 } ] }
    states:
      SHUT: { category: live }
      OPENED: { category: closed, final: true }
    transitions:
      fit: { kind: initial, to: SHUT, required_inputs: [slot] }
      open_up: { kind: external, from: [SHUT], to: OPENED }
  Hold:
    attributes:
      slot:
        reference: Slot
        follows:
          - { on: [cancel], transition: release, inputs: { note: inputs.why, seen: slot.label, own: label }, limit: 2 }
          - { on: [rename], transition: relabel, inputs: { label: slot.label }, limit: 5 }
          - { on: [recount], transition: tally, inputs: { n: "1 / zero" }, limit: 5 }
      label: { type: string, optional: true }
      note: { type: string, optional: true }
      seen: { type: string, optional: true }
      own: { type: string, optional: true }
      blocked: { type: bool, default: false }
      zero: { type: int, default: 0 }
      n: { type: int, optional: true }
    states:
      HELD: { category: live }
      PAUSED: { category: live }
      RELEASED: { category: closed, final: true }
    invariants:
      fair: { expression: 'note is null or note != "bad"' }
    conditions:
      not_blocked: { expression: not blocked, remedy: dependent }
    transitions:
      take: { kind: initial, to: HELD, required_inputs: [slot], optional_inputs: [label, blocked] }
      pause: { kind: external, from: [HELD], to: PAUSED }
      relabel: { kind: internal, from: [HELD, PAUSED], required_inputs: [label] }
      tally: { kind: internal, from: [HELD, PAUSED], optional_inputs: [n] }
      drop: { kind: external, from: [HELD, PAUSED], to: RELEASED }
      release: { kind: external, from: [HELD], to: RELEASED, optional_inputs: [note, seen, own], guards: { not_blocked: deny }, only_via: [Slot.cancel] }
  Tag:
    attributes:
      hold: { reference: Hold, follows: [ { on: [release], transition: peel, limit: 5 } ] }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      stick: { kind: initial, to: ON, required_inputs: [hold] }
      peel: { kind: external, from: [ON], to: OFF }
"#;

    fn following_store() -> Store {
        let lib = Library::load(&[
            ("hub.yaml".into(), FOLLOW_HUB.into()),
            ("holds.yaml".into(), FOLLOW_HOLDS.into()),
        ])
        .unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    /// Holds whose follows on a slot's cancel each select by `where`: one
    /// held and not lapsed released, at most one; one held and lapsed kept by
    /// a transition that changes nothing; one waiting withdrawn (ADR-0295).
    const SELECTED_HOLDS: &str = r#"
module: holds
imports: { hub: [Slot] }
categories: [live, closed]
types:
  Hold:
    attributes:
      slot:
        reference: Slot
        follows:
          - { on: [cancel], where: state == HELD and not lapsed, transition: release, limit: 1 }
          - { on: [cancel], where: state == HELD and lapsed, transition: kept, limit: 5 }
          - { on: [cancel], where: state == WAITING, transition: withdraw, limit: 5 }
      lapsed: { type: bool, optional: true }
    states:
      WAITING: { category: live }
      HELD: { category: live }
      PAUSED: { category: live }
      RELEASED: { category: closed, final: true }
      WITHDRAWN: { category: closed, final: true }
    transitions:
      take: { kind: initial, to: WAITING, required_inputs: [slot], optional_inputs: [lapsed] }
      confirm: { kind: external, from: [WAITING], to: HELD }
      pause: { kind: external, from: [HELD], to: PAUSED }
      resume: { kind: external, from: [PAUSED], to: HELD }
      release: { kind: external, from: [HELD], to: RELEASED }
      withdraw: { kind: external, from: [WAITING], to: WITHDRAWN }
      kept: { kind: internal, from: [HELD] }
"#;

    /// A slot and its holds, each taken, `lapsed` given where `Some`, then
    /// taken through `then`; the slot first, then the holds in order.
    fn selected_store(holds: &[(Option<bool>, &[&str])]) -> (Store, String, Vec<String>) {
        let lib = Library::load(&[
            ("hub.yaml".into(), FOLLOW_HUB.into()),
            ("holds.yaml".into(), SELECTED_HOLDS.into()),
        ])
        .unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let a = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Slot", true),
            json!({"label": "A"}),
        ));
        let mut ids = Vec::new();
        for (lapsed, then) in holds {
            let mut given = json!({"slot": a});
            if let Some(l) = lapsed {
                given["lapsed"] = json!(l);
            }
            let h = created(&req(&mut s, "take", OPERATOR, ("Hold", true), given));
            for x in *then {
                applied(&req(&mut s, x, OPERATOR, (&h, false), json!({})));
            }
            ids.push(h);
        }
        (s, a, ids)
    }

    /// Each follower is driven by the clause whose `where` holds for it, the
    /// clauses in declaration order: released, kept, withdrawn; the one kept
    /// stays in its state, its version advanced by the event that records
    /// why (ADR-0295 decisions 1, 3 and 4). On both backends.
    #[test]
    fn a_follow_drives_each_follower_by_the_clause_its_where_selects() {
        let (mut s, a, h) = selected_store(&[
            (Some(false), &["confirm"]),
            (Some(true), &["confirm"]),
            (None, &[]),
        ]);
        let before = s.snapshot().unwrap().get(&h[1]).unwrap().unwrap().version;
        let v = req(&mut s, "cancel", OPERATOR, (&a, false), json!({}));
        // the request's own event first, then each follower's
        let driven: Vec<(String, String)> = follow_events(&s, &v)
            .into_iter()
            .skip(1)
            .map(|(x, o, ..)| (x, o))
            .collect();
        assert_eq!(
            driven,
            vec![
                ("release".to_string(), h[0].clone()),
                ("kept".to_string(), h[1].clone()),
                ("withdraw".to_string(), h[2].clone()),
            ],
            "{v:?}"
        );
        let w = s.snapshot().unwrap();
        let state = |id: &str| w.get(id).unwrap().unwrap().state.clone();
        assert_eq!(
            (state(&a), state(&h[0]), state(&h[1]), state(&h[2])),
            (
                "CANCELLED".to_string(),
                "RELEASED".to_string(),
                "HELD".to_string(),
                "WITHDRAWN".to_string()
            )
        );
        assert_eq!(w.get(&h[1]).unwrap().unwrap().version, before + 1);
    }

    /// A live follower none of its reference's clauses selects refuses the
    /// whole request, `unsatisfied` with the generated clause
    /// `Hold.slot_followed`, `dependent`, naming the follower, and writes
    /// nothing, the follower selected before it included: one in a state no
    /// where names, and one whose where is unknown, `lapsed` absent, which
    /// does not hold (ADR-0295 decisions 1, 2 and 7; PRD F2). On both
    /// backends.
    #[test]
    fn a_follower_no_clause_selects_refuses_the_whole_request() {
        for (stray, why) in [
            (
                (Some(false), &["confirm", "pause"][..]),
                "a state no where names",
            ),
            ((None, &["confirm"][..]), "a where unknown"),
        ] {
            let (mut s, a, h) = selected_store(&[(None, &[]), stray]);
            let (v, told) = refused_whole(&mut s, &a, "cancel", json!({}));
            assert_eq!(
                v,
                Verdict::Unsatisfied {
                    clause: "Hold.slot_followed".into(),
                    remedy: Some(Remedy::Dependent)
                },
                "{why}"
            );
            assert_eq!(told.objects, vec![h[1].clone()], "{why}");
        }
    }

    /// A clause's limit counts only the followers its where selects: one held
    /// among waiting ones applies under a limit of one, and two held are
    /// refused `over_limit`, naming the follow, writing nothing (ADR-0295
    /// decision 6, PRD F2). On both backends.
    #[test]
    fn a_follows_limit_counts_only_the_followers_its_where_selects() {
        let (mut s, a, _) =
            selected_store(&[(Some(false), &["confirm"]), (None, &[]), (None, &[])]);
        applied(&req(&mut s, "cancel", OPERATOR, (&a, false), json!({})));
        let (mut s, a, _) =
            selected_store(&[(Some(false), &["confirm"]), (Some(false), &["confirm"])]);
        let (v, _) = refused_whole(&mut s, &a, "cancel", json!({}));
        assert_eq!(
            v,
            Verdict::OverLimit {
                loop_: "the follow on Hold.slot".into(),
                bound: 1
            }
        );
    }

    /// A verdict that applied.
    fn applied(v: &Verdict) {
        assert!(matches!(v, Verdict::Satisfied { .. }), "{v:?}");
    }

    /// An object's state and one of its attributes, as the store holds them.
    fn held_as(s: &Store, id: &str, attr: &str) -> (String, Value) {
        let o = s.snapshot().unwrap().get(id).unwrap().unwrap().clone();
        (o.state.clone(), o.attr(attr))
    }

    /// The transitions a request's events record, each with its object and
    /// the position of its cause, in the order each began.
    fn follow_events(s: &Store, v: &Verdict) -> Vec<(String, String, Option<i64>, i64)> {
        let Verdict::Satisfied { events, .. } = v else {
            panic!("{v:?}")
        };
        s.events(events)
            .unwrap()
            .into_iter()
            .flatten()
            .map(|e| (e.transition, e.object_id, e.cause, e.position))
            .collect()
    }

    /// When a slot takes a transition its holders follow, each holder takes
    /// its own in the same request (ADR-0292): after the slot's effect and its
    /// cascades, clause by clause in the order the flow declares them, a
    /// lock's before a hold's whatever their creation, each clause's
    /// followers in creation order, depth-first, a tag following its hold's
    /// release taken before the next hold's; each event caused by the one it
    /// follows. A clause's inputs are read over the follower, its own label
    /// its own, the slot's through the reference after the request's writes,
    /// and `inputs.why` the slot's input; a holder of another slot, and a slot
    /// no one holds, take nothing more. On both backends.
    #[test]
    fn a_follower_takes_its_transition_in_the_request_it_follows() {
        let mut s = following_store();
        let slot = |s: &mut Store, label: &str| {
            created(&req(
                s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": label}),
            ))
        };
        let a = slot(&mut s, "A");
        let b = slot(&mut s, "B");
        let alone = slot(&mut s, "C");
        let Verdict::Satisfied {
            created: staffed, ..
        } = req(&mut s, "staff", OPERATOR, (&a, false), json!({}))
        else {
            panic!("a slot is staffed")
        };
        let shift = staffed[0].clone();
        let take = |s: &mut Store, at: &str, label: &str| {
            created(&req(
                s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": at, "label": label}),
            ))
        };
        let h1 = take(&mut s, &a, "h1");
        let h2 = take(&mut s, &a, "h2");
        let other = take(&mut s, &b, "hb");
        let tag = created(&req(
            &mut s,
            "stick",
            OPERATOR,
            ("Tag", true),
            json!({"hold": h1}),
        ));
        let lock = created(&req(
            &mut s,
            "fit",
            OPERATOR,
            ("Lock", true),
            json!({"slot": a}),
        ));
        // a rename: each hold relabelled by what the slot holds now
        let v = req(
            &mut s,
            "rename",
            OPERATOR,
            (&a, false),
            json!({"label": "A2"}),
        );
        let renamed = follow_events(&s, &v);
        assert_eq!(
            renamed
                .iter()
                .map(|(x, o, c, _)| (x.as_str(), o.as_str(), *c))
                .collect::<Vec<_>>(),
            [
                ("rename", a.as_str(), None),
                ("relabel", h1.as_str(), Some(renamed[0].3)),
                ("relabel", h2.as_str(), Some(renamed[0].3)),
            ]
        );
        assert_eq!(held_as(&s, &h2, "label").1, Value::Text("A2".into()));
        assert_eq!(held_as(&s, &other, "label").1, Value::Text("hb".into()));
        applied(&req(
            &mut s,
            "relabel",
            OPERATOR,
            (&h1, false),
            json!({"label": "mine"}),
        ));
        // a cancel: the shift, then the lock, then each hold, the tag after
        // its own
        let v = req(
            &mut s,
            "cancel",
            OPERATOR,
            (&a, false),
            json!({"why": "gone"}),
        );
        let cancelled = follow_events(&s, &v);
        let at = |i: usize| Some(cancelled[i].3);
        assert_eq!(
            cancelled
                .iter()
                .map(|(x, o, c, _)| (x.as_str(), o.as_str(), *c))
                .collect::<Vec<_>>(),
            [
                ("cancel", a.as_str(), None),
                ("end", shift.as_str(), at(0)),
                ("open_up", lock.as_str(), at(0)),
                ("release", h1.as_str(), at(0)),
                ("peel", tag.as_str(), at(3)),
                ("release", h2.as_str(), at(0)),
            ]
        );
        assert_eq!(
            [
                held_as(&s, &h1, "note"),
                held_as(&s, &h1, "seen"),
                held_as(&s, &h1, "own"),
                held_as(&s, &h2, "own"),
            ],
            [
                ("RELEASED".to_string(), Value::Text("gone".into())),
                ("RELEASED".to_string(), Value::Text("A2".into())),
                ("RELEASED".to_string(), Value::Text("mine".into())),
                ("RELEASED".to_string(), Value::Text("A2".into())),
            ]
        );
        assert_eq!(held_as(&s, &other, "label").0, "HELD");
        // no follower: the slot's own event alone
        let v = req(&mut s, "cancel", OPERATOR, (&alone, false), json!({}));
        assert_eq!(follow_events(&s, &v).len(), 1, "{v:?}");
        // a follower's transition only via the one it follows, which no
        // request may take
        let held = take(&mut s, &b, "hc");
        assert!(matches!(
            req(&mut s, "release", OPERATOR, (&held, false), json!({})),
            Verdict::NotRequestable { .. }
        ));
    }

    /// A request a follow refuses leaves the store as it was: every row, the
    /// counters and the log, one attempt more (PRD F2).
    fn cancel_refused_whole(s: &mut Store, slot: &str, inputs: Json) -> Verdict {
        refused_whole(s, slot, "cancel", inputs).0
    }

    /// The same, of any transition of the slot, with what the refusal tells.
    fn refused_whole(s: &mut Store, slot: &str, xn: &str, inputs: Json) -> (Verdict, Told) {
        let before = rows(s);
        let (position, object) = (counter(s, "position"), counter(s, "object"));
        let logged = attempts(s).len();
        let r = Request {
            transition: xn.into(),
            actor: OPERATOR.into(),
            object_id: Some(slot.to_string()),
            type_: None,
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
        let (v, told) = request_told(s, &r).unwrap().unwrap();
        assert!(!matches!(v, Verdict::Satisfied { .. }), "{v:?}");
        assert_eq!(rows(s), before, "a row changed: {v:?}");
        assert_eq!(
            (counter(s, "position"), counter(s, "object")),
            (position, object),
            "{v:?}"
        );
        assert_eq!(attempts(s).len(), logged + 1, "{v:?}");
        (v, told)
    }

    /// A follow clause's input a division by zero left with no value refuses
    /// the request as `value_in_range`, unqualified, naming the follower its
    /// expression is read over and not the slot, and writes nothing: neither
    /// follower, nor the slot's own transition (ADR-0293 decision 1, PRD F2).
    /// On both backends.
    #[test]
    fn a_follows_input_left_with_no_value_refuses_naming_the_follower() {
        let mut s = following_store();
        let a = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Slot", true),
            json!({"label": "A"}),
        ));
        let take = |s: &mut Store| {
            created(&req(
                s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": a}),
            ))
        };
        let first = take(&mut s);
        take(&mut s);
        let (v, told) = refused_whole(&mut s, &a, "recount", json!({}));
        assert_eq!(
            v,
            Verdict::Unsatisfied {
                clause: "value_in_range".into(),
                remedy: Some(Remedy::UnreachableFromHere)
            }
        );
        assert_eq!(told.objects, vec![first]);
    }

    /// A follow drives at most its limit of followers, those in a final state
    /// passed over and not counted: its limit applies, one past it is refused
    /// `over_limit` naming the follow, never truncated, and writes nothing,
    /// the slot's own transition, its cascade and the lock's included; two
    /// open and three final apply under a limit of two, the final untouched
    /// (ADR-0292 decision 2, PRD F2). On both backends.
    #[test]
    fn a_follow_past_its_limit_is_refused_whole_and_final_followers_are_not_counted() {
        let mut s = following_store();
        let a = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Slot", true),
            json!({"label": "A"}),
        ));
        applied(&req(&mut s, "staff", OPERATOR, (&a, false), json!({})));
        created(&req(
            &mut s,
            "fit",
            OPERATOR,
            ("Lock", true),
            json!({"slot": a}),
        ));
        let take = |s: &mut Store| {
            created(&req(
                s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": a}),
            ))
        };
        let open: Vec<String> = (0..3).map(|_| take(&mut s)).collect();
        let over = cancel_refused_whole(&mut s, &a, json!({}));
        assert_eq!(
            over,
            Verdict::OverLimit {
                loop_: "the follow on Hold.slot".into(),
                bound: 2
            }
        );
        assert_eq!(over.remedy(), Some(Remedy::UnreachableFromHere));
        // one dropped by hand, and three more final: two open, under the limit
        applied(&req(&mut s, "drop", OPERATOR, (&open[2], false), json!({})));
        let finals: Vec<String> = (0..2).map(|_| take(&mut s)).collect();
        for f in &finals {
            applied(&req(&mut s, "drop", OPERATOR, (f, false), json!({})));
        }
        let versions = |s: &Store| -> Vec<i64> {
            let w = s.snapshot().unwrap();
            finals
                .iter()
                .chain(std::iter::once(&open[2]))
                .map(|f| w.get(f).unwrap().unwrap().version)
                .collect()
        };
        let kept = versions(&s);
        let v = req(&mut s, "cancel", OPERATOR, (&a, false), json!({}));
        let released: Vec<String> = follow_events(&s, &v)
            .into_iter()
            .filter(|(x, ..)| x == "release")
            .map(|(_, o, ..)| o)
            .collect();
        assert_eq!(released, open[..2], "{v:?}");
        assert_eq!(versions(&s), kept, "a final follower was driven");
    }

    /// A follower that refuses refuses the whole request with its own verdict
    /// (ADR-0292 decision 2): one in a state its transition is not taken from,
    /// though not final, `unavailable`; one whose guard fails, the last
    /// driven, `unsatisfied` naming its guard qualified by its type; neither
    /// writing the slot's cancel, its cascade, the lock or the follower before
    /// it (PRD F2). On both backends.
    #[test]
    fn a_follower_refusing_refuses_the_request_and_writes_nothing() {
        let mut s = following_store();
        let open = |s: &mut Store| {
            created(&req(
                s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A"}),
            ))
        };
        let a = open(&mut s);
        applied(&req(&mut s, "staff", OPERATOR, (&a, false), json!({})));
        created(&req(
            &mut s,
            "fit",
            OPERATOR,
            ("Lock", true),
            json!({"slot": a}),
        ));
        created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": a}),
        ));
        let paused = created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": a}),
        ));
        applied(&req(&mut s, "pause", OPERATOR, (&paused, false), json!({})));
        assert_eq!(
            cancel_refused_whole(&mut s, &a, json!({"why": "gone"})),
            Verdict::Unavailable {
                state: "PAUSED".into()
            }
        );
        let b = open(&mut s);
        applied(&req(&mut s, "staff", OPERATOR, (&b, false), json!({})));
        created(&req(
            &mut s,
            "fit",
            OPERATOR,
            ("Lock", true),
            json!({"slot": b}),
        ));
        created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": b}),
        ));
        created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": b, "blocked": true}),
        ));
        let v = cancel_refused_whole(&mut s, &b, json!({}));
        assert_eq!(
            v,
            Verdict::Unsatisfied {
                clause: "Hold.not_blocked".into(),
                remedy: Some(Remedy::Dependent)
            }
        );
        // an invariant of the follower its follow breaks, with what the
        // request gave: the remedy the requester's to take, one hop away as
        // a part's is
        let c = open(&mut s);
        created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": c}),
        ));
        match cancel_refused_whole(&mut s, &c, json!({"why": "bad"})) {
            Verdict::InvariantViolated { failures, remedy } => {
                assert_eq!(remedy, Some(Remedy::SelfServiceable));
                assert_eq!(failures[0].invariant, "fair");
            }
            other => panic!("{other:?}"),
        }
    }

    /// A proposal of a transition others follow is filed with nothing
    /// driven, and its approval drives them, as the request would; and a
    /// guard of the slot reading its referrers counts its followers, since it
    /// is evaluated before the slot's outcome (ADR-0292). On both backends.
    #[test]
    fn a_proposal_drives_followers_when_approved_and_a_guard_counts_them() {
        let mut s = following_store();
        let capped = |s: &mut Store| {
            created(&req(
                s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A", "cap": 1}),
            ))
        };
        let take = |s: &mut Store, slot: &str| {
            created(&req(
                s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": slot}),
            ))
        };
        // two referrers past a cap of one: the guard counts the followers
        let crowded = capped(&mut s);
        take(&mut s, &crowded);
        take(&mut s, &crowded);
        assert_eq!(
            req(&mut s, "cancel", OPERATOR, (&crowded, false), json!({})),
            Verdict::Unsatisfied {
                clause: "few_holds".into(),
                remedy: Some(Remedy::Dependent)
            }
        );
        // one, within it: the proposal filed with nothing driven, and its
        // approval driving the hold
        let a = capped(&mut s);
        let h = take(&mut s, &a);
        let filed = Request {
            transition: "cancel".into(),
            actor: OPERATOR.into(),
            object_id: Some(a.clone()),
            type_: None,
            inputs: [("why".to_string(), json!("asked"))].into_iter().collect(),
            occurred_at: None,
            propose: true,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let proposal = created(&request(&mut s, &filed).unwrap().unwrap());
        assert_eq!(held_as(&s, &h, "note"), ("HELD".to_string(), Value::Absent));
        applied(&req(
            &mut s,
            "approve",
            OPERATOR,
            (&proposal, false),
            json!({}),
        ));
        assert_eq!(held_as(&s, &a, "label").0, "CANCELLED");
        assert_eq!(
            held_as(&s, &h, "note"),
            ("RELEASED".to_string(), Value::Text("asked".into()))
        );
    }

    /// Followers are found by the index on their reference's column, as
    /// `referrers` finds them, never by reading their type whole; a
    /// transition no clause names reads nothing for one; and the statement
    /// is served by that index on each backend (ADR-0292 decision 7). On
    /// both backends.
    #[test]
    fn a_follower_is_found_by_its_references_index() {
        let mut s = following_store();
        let a = created(&req(
            &mut s,
            "open",
            OPERATOR,
            ("Slot", true),
            json!({"label": "A"}),
        ));
        let h = created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": a}),
        ));
        created(&req(
            &mut s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": a}),
        ));
        let (keyed, whole) = (
            crate::world::keyed_reads(),
            crate::world::whole_type_reads("Hold"),
        );
        // a transition no clause names
        applied(&req(&mut s, "pause", OPERATOR, (&h, false), json!({})));
        assert_eq!(crate::world::keyed_reads(), keyed, "pause read by key");
        applied(&req(&mut s, "drop", OPERATOR, (&h, false), json!({})));
        let keyed = crate::world::keyed_reads();
        applied(&req(&mut s, "cancel", OPERATOR, (&a, false), json!({})));
        assert!(
            crate::world::keyed_reads() > keyed,
            "no follower read by key"
        );
        assert_eq!(crate::world::whole_type_reads("Hold"), whole);
        let c = s.connection();
        let statement = "SELECT id FROM t_hold WHERE \"slot_id\" = 'slot-1'";
        let plan: Vec<String> = match c.backend() {
            crate::db::Backend::Sqlite => c
                .prepare(&format!("EXPLAIN QUERY PLAN {statement}"))
                .unwrap()
                .query_map([], |r| r.get::<_, String>(3))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap(),
            crate::db::Backend::Postgres => {
                // a table this small is read whole by the planner's choice;
                // with that choice taken away, the index serves it
                c.execute_batch("SET enable_seqscan = off").unwrap();
                c.prepare(&format!("EXPLAIN {statement}"))
                    .unwrap()
                    .query_map([], |r| r.get::<_, String>(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap()
            }
        };
        assert!(
            plan.iter().any(|l| l.contains("t_hold_slot_id_ix")),
            "{plan:?}"
        );
    }

    /// A slot whose contact is personal, its shifts parts it cascades its
    /// cancel to and its holds following its cancel from a module of their
    /// own, each passing the slot's contact and the cancel's reason into
    /// personal attributes of its own (issue #103, the integrity review's
    /// findings 1 and 2).
    const ERASE_HUB: &str = r#"
module: hub
categories: [live, closed]
types:
  Slot:
    attributes:
      label: { type: string }
      contact: { type: string, optional: true, personal: true }
      shifts: { reference: "Shift[]", opposite: slot, aggregation: composite, cascade: [ { on: [cancel], transition: end, inputs: { memo: contact, cause: inputs.why }, limit: 10 } ] }
    states:
      OPEN: { category: live }
      CANCELLED: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label], optional_inputs: [contact] }
      staff: { kind: internal, from: [OPEN], effect: [ { create: { type: Shift, transition: add, inputs: { slot: this } } } ] }
      cancel:
        kind: external
        from: [OPEN]
        to: CANCELLED
        inputs:
          why: { type: string, optional: true }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Shift:
    attributes:
      slot: { reference: Slot, opposite: shifts }
      memo: { type: string, optional: true, personal: true }
      cause: { type: string, optional: true, personal: true }
      blocked: { type: bool, default: false }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    conditions:
      not_blocked: { expression: not blocked, remedy: dependent }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [slot], only_via: [Slot.staff] }
      block: { kind: internal, from: [ON], effect: [ { assign: { location: blocked, expr: "true" } } ] }
      end: { kind: external, from: [ON], to: OFF, optional_inputs: [memo, cause], guards: { not_blocked: deny } }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;

    const ERASE_HOLDS: &str = r#"
module: holds
imports: { hub: [Slot] }
categories: [live, closed]
types:
  Hold:
    attributes:
      slot: { reference: Slot, follows: [ { on: [cancel], transition: release, inputs: { note: slot.contact, cause: inputs.why }, limit: 5 } ] }
      note: { type: string, optional: true, personal: true }
      cause: { type: string, optional: true, personal: true }
      blocked: { type: bool, default: false }
    states:
      HELD: { category: live }
      RELEASED: { category: closed, final: true }
    conditions:
      not_blocked: { expression: not blocked, remedy: dependent }
    transitions:
      take: { kind: initial, to: HELD, required_inputs: [slot], optional_inputs: [blocked] }
      release: { kind: external, from: [HELD], to: RELEASED, optional_inputs: [note, cause], guards: { not_blocked: deny } }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;

    fn erasing_store() -> Store {
        let lib = Library::load(&[
            ("hub.yaml".into(), ERASE_HUB.into()),
            ("holds.yaml".into(), ERASE_HOLDS.into()),
        ])
        .unwrap();
        Store::sandbox(lib, 1_767_225_600).unwrap()
    }

    /// The inputs the first event of a transition on an object recorded.
    fn recorded(s: &Store, id: &str, xn: &str) -> Json {
        s.history(id)
            .unwrap()
            .into_iter()
            .find(|e| e.transition == xn)
            .unwrap()
            .payload["inputs"]
            .clone()
    }

    /// An object's last event, which an erasure that redacted it records
    /// as a `redact` caused by the erasure's event: what it redacted.
    fn redacted_by(s: &Store, id: &str, erasure: i64) -> Json {
        let last = s.history(id).unwrap().pop().unwrap();
        assert_eq!(
            (last.transition.as_str(), last.source.as_str(), last.cause),
            ("redact", "erased", Some(erasure)),
            "{id}"
        );
        last.payload["redacted"].clone()
    }

    /// A slot opened with a contact, a shift and a hold beside it, and
    /// cancelled for a reason: the shift's cascade and the hold's follow each
    /// copy the contact and the reason into personal attributes of their own.
    fn cancelled_with_copies(s: &mut Store, why: &str) -> (String, String, String) {
        let slot = created(&req(
            s,
            "open",
            OPERATOR,
            ("Slot", true),
            json!({"label": "A", "contact": "a@b"}),
        ));
        let Verdict::Satisfied { created: made, .. } =
            req(s, "staff", OPERATOR, (&slot, false), json!({}))
        else {
            panic!("a slot is staffed")
        };
        let hold = created(&req(
            s,
            "take",
            OPERATOR,
            ("Hold", true),
            json!({"slot": slot}),
        ));
        applied(&req(
            s,
            "cancel",
            OPERATOR,
            (&slot, false),
            json!({"why": why}),
        ));
        for (o, a) in [(&made[0], "memo"), (&hold, "note")] {
            assert_eq!(held_as(s, o, a).1, Value::Text("a@b".into()), "{a}");
        }
        (slot, made[0].clone(), hold)
    }

    fn erase(s: &mut Store, id: &str) -> i64 {
        applied(&req(
            s,
            "forget",
            OPERATOR,
            (id, false),
            json!({"reason": "asked"}),
        ));
        s.snapshot()
            .unwrap()
            .log()
            .unwrap()
            .rfind(|e| e.transition == "forget")
            .unwrap()
            .position
    }

    /// An erasure follows its object's events down a cascade and a follow
    /// as down a call (`storage-schema.md` §9 step 12): the slot's contact a
    /// cascade passed its shift, read over the slot, and a follow passed its
    /// hold, read through the hold's reference, is redacted in each caused
    /// event and cleared on each object, each of which records one `redact`
    /// naming it, caused by the erasure; the cancel's reason each passed on,
    /// not the slot's to erase, stays with them. On both backends.
    #[test]
    fn an_erasure_reaches_what_a_cascade_and_a_follow_copied_from_it() {
        let mut s = erasing_store();
        let (slot, shift, hold) = cancelled_with_copies(&mut s, "moving");
        let erasure = erase(&mut s, &slot);
        assert_eq!(
            recorded(&s, &shift, "end"),
            json!({"memo": null, "cause": "moving"})
        );
        assert_eq!(
            recorded(&s, &hold, "release"),
            json!({"note": null, "cause": "moving"})
        );
        assert_eq!(held_as(&s, &shift, "memo").1, Value::Absent);
        assert_eq!(held_as(&s, &hold, "note").1, Value::Absent);
        assert_eq!(held_as(&s, &hold, "cause").1, Value::Text("moving".into()));
        assert_eq!(redacted_by(&s, &shift, erasure), json!(["memo"]));
        assert_eq!(redacted_by(&s, &hold, erasure), json!(["note"]));
    }

    /// An erasure walks up from a follower and from a part to what passed it
    /// a value (`storage-schema.md` §9 step 3): the cancel's reason a follow
    /// or a cascade took into the erased object's personal attribute is
    /// redacted in the slot's event, which records one `redact` naming it;
    /// the slot's contact, its own, stays. On both backends.
    #[test]
    fn an_erasure_of_a_follower_or_a_part_redacts_what_its_cause_passed_it() {
        for erased in ["Hold", "Shift"] {
            let mut s = erasing_store();
            let (slot, shift, hold) = cancelled_with_copies(&mut s, "moving");
            let target = if erased == "Hold" { &hold } else { &shift };
            let erasure = erase(&mut s, target);
            assert_eq!(
                recorded(&s, &slot, "cancel"),
                json!({"why": null}),
                "{erased}"
            );
            assert_eq!(redacted_by(&s, &slot, erasure), json!(["why"]), "{erased}");
            assert_eq!(held_as(&s, &slot, "contact").1, Value::Text("a@b".into()));
        }
    }

    /// An input a follow or a cascade passes into a personal attribute of
    /// the follower or the part is personal, as one a call passes there is
    /// (check 10): a request a follower's or a part's guard refuses names it
    /// withheld in its attempt row and keeps no value of it (ADR-0105), and
    /// an erasure of the slot redacts it in the slot's own event, the value
    /// it reached being the other's to erase (ADR-0210 decision 4; the
    /// integrity review's finding 2). On both backends.
    #[test]
    fn an_input_a_follow_or_a_cascade_takes_into_a_personal_attribute_is_personal() {
        // each store passes the reason by one kind of clause alone, the
        // other's left out, so each kind is held on its own
        let by_one = |by: &str| {
            let (hub, holds) = if by == "Hold" {
                (
                    ERASE_HUB.replace(", cause: inputs.why }", " }"),
                    ERASE_HOLDS.to_string(),
                )
            } else {
                (
                    ERASE_HUB.to_string(),
                    ERASE_HOLDS.replace(", cause: inputs.why }", " }"),
                )
            };
            assert_ne!(
                (&hub, &holds),
                (&ERASE_HUB.to_string(), &ERASE_HOLDS.to_string())
            );
            let lib =
                Library::load(&[("hub.yaml".into(), hub), ("holds.yaml".into(), holds)]).unwrap();
            Store::sandbox(lib, 1_767_225_600).unwrap()
        };
        for by in ["Hold", "Shift"] {
            let mut s = by_one(by);
            let slot = created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A"}),
            ));
            if by == "Hold" {
                created(&req(
                    &mut s,
                    "take",
                    OPERATOR,
                    ("Hold", true),
                    json!({"slot": slot, "blocked": true}),
                ));
            } else {
                let Verdict::Satisfied { created: made, .. } =
                    req(&mut s, "staff", OPERATOR, (&slot, false), json!({}))
                else {
                    panic!("a slot is staffed")
                };
                applied(&req(
                    &mut s,
                    "block",
                    OPERATOR,
                    (&made[0], false),
                    json!({}),
                ));
            }
            let v = req(
                &mut s,
                "cancel",
                OPERATOR,
                (&slot, false),
                json!({"why": "a secret"}),
            );
            // a follower's refusal is the request's own, and a part's the
            // cascade's call refused (ADR-0292, ADR-0299)
            let qualified = format!("{by}.not_blocked");
            assert!(
                match &v {
                    Verdict::Unsatisfied { clause, .. } => by == "Hold" && *clause == qualified,
                    Verdict::CallRefused { step, clause, .. } =>
                        by == "Shift"
                            && step == "cascade shifts.end"
                            && clause.as_deref() == Some(qualified.as_str()),
                    _ => false,
                },
                "{by}: {v:?}"
            );
            let w = s.snapshot().unwrap();
            let row = w
                .attempts()
                .unwrap()
                .iter()
                .find(|a| a.transition.as_deref() == Some("cancel"))
                .unwrap()
                .clone();
            assert_eq!(row.withheld, vec!["why".to_string()], "{by}");
            assert!(
                !row.request_values.to_string().contains("a secret"),
                "{by}: {}",
                row.request_values
            );
        }
        let mut s = erasing_store();
        let (slot, _, _) = cancelled_with_copies(&mut s, "moving");
        erase(&mut s, &slot);
        assert_eq!(recorded(&s, &slot, "cancel"), json!({"why": null}));
    }

    /// A follow naming an erasure, which both checkers refuse at step 3, is
    /// not run in a library loaded without them: a follow taking an erasure
    /// stops its trigger's request, as does a follow on one, and nothing is
    /// erased or driven that no request asked for (ADR-0292 decision 4; the
    /// integrity review's finding 4). On both backends.
    #[test]
    fn a_follow_naming_an_erasure_is_not_run() {
        const ERASING: &str = r#"
module: erasing
categories: [live, closed]
types:
  Slot:
    attributes:
      label: { type: string }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label] }
      cancel: { kind: external, from: [OPEN], to: SHUT }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Hold:
    attributes:
      slot: { reference: Slot, follows: [ CLAUSE ] }
      memo: { type: string, optional: true, personal: true }
    states:
      HELD: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      take: { kind: initial, to: HELD, required_inputs: [slot], optional_inputs: [memo] }
      release: { kind: external, from: [HELD], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        for (clause, xn, inputs) in [
            (
                "{ on: [cancel], transition: forget, inputs: { reason: '\"cancelled\"' }, limit: 5 }",
                "cancel",
                json!({}),
            ),
            (
                "{ on: [forget], transition: release, limit: 5 }",
                "forget",
                json!({"reason": "asked"}),
            ),
        ] {
            let text = ERASING.replace("CLAUSE", clause);
            assert_ne!(text, ERASING);
            let lib = Library::load(&[("erasing.yaml".into(), text)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let slot = created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A"}),
            ));
            let hold = created(&req(
                &mut s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": slot, "memo": "kept"}),
            ));
            let r = Request {
                transition: xn.into(),
                actor: OPERATOR.into(),
                object_id: Some(slot.clone()),
                type_: None,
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
            let v = request(&mut s, &r).unwrap();
            assert!(matches!(v, Err(NoVerdict::NotRun(_))), "{xn}: {v:?}");
            assert_eq!(
                held_as(&s, &hold, "memo"),
                ("HELD".to_string(), Value::Text("kept".into())),
                "{xn}"
            );
            assert_eq!(held_as(&s, &slot, "label").0, "OPEN", "{xn}");
        }
    }

    /// The slot, shift and hold of the erasure tests as a published flow
    /// writes them, with descriptions, which a publish checks.
    const KEPT_HUB: &str = r#"
module: hub
categories: [live, closed]
types:
  Slot:
    description: A slot work is planned in.
    tracking: record
    attributes:
      label: { type: string, description: Its label. }
      contact: { type: string, optional: true, personal: true, description: Who to call. }
      shifts:
        reference: "Shift[]"
        opposite: slot
        aggregation: composite
        description: Its shifts.
        cascade:
          - { on: [cancel], transition: end, inputs: { memo: contact, cause: inputs.why }, limit: 10 }
    states:
      OPEN: { category: live, description: Open. }
      CANCELLED: { category: closed, final: true, description: Cancelled. }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label], optional_inputs: [contact], description: Opens it. }
      staff: { kind: internal, from: [OPEN], effect: [ { create: { type: Shift, transition: add, inputs: { slot: this } } } ], description: Adds a shift. }
      cancel:
        kind: external
        from: [OPEN]
        to: CANCELLED
        description: Cancels it.
        inputs:
          why: { type: string, optional: true, description: Why it is cancelled. }
      forget:
        kind: erasure
        description: Forgets it, and its shifts.
        inputs: { reason: { type: string, description: Why. } }
        effect:
          - foreach: { item: f, array: shifts, limit: 10, steps: [ { call: { target: f, transition: forget, inputs: { reason: inputs.reason } } } ] }
  Shift:
    description: A shift of a slot.
    tracking: record
    attributes:
      slot: { reference: Slot, opposite: shifts, description: Its slot. }
      memo: { type: string, optional: true, personal: true, description: Its slot's contact. }
      cause: { type: string, optional: true, personal: true, description: Why it ended. }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [slot], only_via: [Slot.staff], description: Adds it. }
      end: { kind: external, from: [ON], to: OFF, optional_inputs: [memo, cause], description: Ends it. }
      forget: { kind: erasure, inputs: { reason: { type: string, description: Why. } }, description: Forgets it. }
"#;

    const KEPT_HOLDS: &str = r#"
module: holds
imports: { hub: [Slot] }
categories: [live, closed]
types:
  Hold:
    description: A hold on a slot.
    tracking: record
    attributes:
      slot: { reference: Slot, follows: [ { on: [cancel], transition: release, inputs: { note: slot.contact, cause: inputs.why }, limit: 5 } ], description: The slot held. }
      note: { type: string, optional: true, personal: true, description: Its slot's contact. }
      cause: { type: string, optional: true, personal: true, description: Why it ended. }
    states:
      HELD: { category: live, description: Held. }
      RELEASED: { category: closed, final: true, description: Released. }
    transitions:
      take: { kind: initial, to: HELD, required_inputs: [slot], description: Takes it. }
      release: { kind: external, from: [HELD], to: RELEASED, optional_inputs: [note, cause], description: Releases it. }
      forget: { kind: erasure, inputs: { reason: { type: string, description: Why. } }, description: Forgets it. }
"#;

    /// An input a follow or a cascade passed into a personal attribute, as
    /// the version its event was written under declared them or as the
    /// installed one does, is withheld from the log exported and redacted
    /// from that event by an erasure, after a later version changed what
    /// passes it: each version's clauses read in its own library (the
    /// security review's A, of `input_personal`). Four cases: a follow
    /// dropped since, a part's attribute unmarked since, and a follow and
    /// a cascade added since. On both backends.
    #[test]
    fn an_input_a_clause_passed_then_or_passes_now_is_erased() {
        let edit = |text: &str, from: &str, to: &str| {
            let out = text.replace(from, to);
            assert_ne!(out, text, "{from}");
            out
        };
        let unpassed = |text: &str| edit(text, ", cause: inputs.why }", " }");
        let unmarked = |text: &str| {
            edit(
                text,
                "cause: { type: string, optional: true, personal: true,",
                "cause: { type: string, optional: true,",
            )
        };
        let (hub, holds) = (KEPT_HUB.to_string(), KEPT_HOLDS.to_string());
        let neither = (unpassed(&hub), unpassed(&holds));
        let by_follow = (unpassed(&hub), holds.clone());
        let by_cascade = (hub.clone(), unpassed(&holds));
        let cases = [
            ("a follow dropped since", by_follow.clone(), neither.clone()),
            (
                "a part's attribute unmarked since",
                by_cascade.clone(),
                (unmarked(&hub), unpassed(&holds)),
            ),
            ("a follow added since", neither.clone(), by_follow),
            ("a cascade added since", neither, by_cascade),
        ];
        let mut failed = Vec::new();
        for (case, (hub1, holds1), (hub2, holds2)) in cases {
            let lib =
                Library::load(&[("hub.yaml".into(), hub1), ("holds.yaml".into(), holds1)]).unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let slot = created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A", "contact": "a@b"}),
            ));
            applied(&req(&mut s, "staff", OPERATOR, (&slot, false), json!({})));
            created(&req(
                &mut s,
                "take",
                OPERATOR,
                ("Hold", true),
                json!({"slot": slot}),
            ));
            applied(&req(
                &mut s,
                "cancel",
                OPERATOR,
                (&slot, false),
                json!({"why": "moving"}),
            ));
            let change = created(&req(
                &mut s,
                "draft",
                OPERATOR,
                (DECLARATION_CHANGE, true),
                json!({"source": {"hub": hub2, "holds": holds2}, "source_ref": "test:changed"}),
            ));
            let submitted = req(&mut s, "submit", OPERATOR, (&change, false), json!({}));
            let Verdict::Satisfied { version, .. } = submitted else {
                panic!("{case}: the change not submitted: {submitted:?}")
            };
            let published = s.publish(OPERATOR, &change, version).unwrap().unwrap().0;
            assert!(
                matches!(published, Verdict::Satisfied { .. }),
                "{case}: {published:?}"
            );
            // the log exported withholds it, judged as an erasure judges it
            let w = s.snapshot().unwrap();
            let log: Vec<Json> = crate::export::export(&w, "log", None)
                .unwrap()
                .lines
                .iter()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            let cancel = log
                .iter()
                .find(|e| e["object_id"] == json!(slot) && e["transition"] == json!("cancel"))
                .unwrap();
            if cancel["payload"]["inputs"] != json!({}) {
                failed.push(format!("{case}: exported {}", cancel["payload"]["inputs"]));
            }
            erase(&mut s, &slot);
            let kept = recorded(&s, &slot, "cancel");
            if kept != json!({"why": null}) {
                failed.push(format!("{case}: erased {kept}"));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// An input a hop that ran passed into an attribute its version held
    /// open and the installed version marks personal is withheld from the
    /// log exported and redacted by an erasure, after the installed version
    /// dropped the transition or the hop: the hops are the event version's,
    /// each target judged personal where that version or the installed one
    /// marks it so, and one the installed version cannot resolve personal
    /// (the security review of 5824bf3c). Four cases: a step, its
    /// transition removed since; a cascade's and a follow's argument
    /// removed since; and a step whose target attribute was removed since.
    /// On both backends.
    #[test]
    fn an_input_a_hop_passed_into_an_attribute_marked_since_is_erased() {
        let edit = |text: &str, from: &str, to: &str| {
            let out = text.replace(from, to);
            assert_ne!(out, text, "{from}");
            out
        };
        let unpassed = |text: &str| edit(text, ", cause: inputs.why }", " }");
        let unmarked = |text: &str| {
            edit(
                text,
                "cause: { type: string, optional: true, personal: true,",
                "cause: { type: string, optional: true,",
            )
        };
        // the hub with a note a slot's `retag` creates from its reason, by
        // a step, the note's text personal or not
        let noted = |hub: &str, personal: bool, retag: bool| {
            let marked = if personal { " personal: true," } else { "" };
            let mut out = edit(
                hub,
                "  Shift:\n",
                &format!(
                    "  Note:
    description: A note a slot made.
    tracking: record
    attributes:
      text: {{ type: string, optional: true,{marked} description: What it says. }}
    states:
      KEPT: {{ category: live, description: Kept. }}
      DROPPED: {{ category: closed, final: true, description: Dropped. }}
    transitions:
      add: {{ kind: initial, to: KEPT, optional_inputs: [text], description: Adds it. }}
      drop: {{ kind: external, from: [KEPT], to: DROPPED, description: Drops it. }}
      forget: {{ kind: erasure, inputs: {{ reason: {{ type: string, description: Why. }} }}, description: Forgets it. }}
  Shift:\n"
                ),
            );
            if retag {
                out = edit(
                    &out,
                    "      cancel:\n",
                    "      retag: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true, description: Why. } }, effect: [ { create: { type: Note, transition: add, inputs: { text: inputs.why } } } ], description: Notes why. }
      cancel:\n",
                );
            }
            out
        };
        let hub = noted(&unmarked(KEPT_HUB), false, true);
        let holds = unmarked(KEPT_HOLDS);
        let cases = [
            (
                "a step, its transition removed since",
                "retag",
                noted(&unmarked(KEPT_HUB), true, false),
                holds.clone(),
            ),
            (
                "a cascade, its argument removed since",
                "cancel",
                noted(&unpassed(KEPT_HUB), false, true),
                holds.clone(),
            ),
            (
                "a follow, its argument removed since",
                "cancel",
                hub.clone(),
                unpassed(KEPT_HOLDS),
            ),
            // and a target attribute the installed version cannot resolve
            (
                "a step, its target attribute removed since",
                "retag",
                edit(
                    &edit(
                        &noted(&unmarked(KEPT_HUB), false, false),
                        "      text: { type: string, optional: true, description: What it says. }",
                        "      title: { type: string, optional: true, description: Its title. }",
                    ),
                    "optional_inputs: [text]",
                    "optional_inputs: [title]",
                ),
                holds.clone(),
            ),
        ];
        let mut failed = Vec::new();
        for (case, xn, hub2, holds2) in cases {
            let lib = Library::load(&[
                ("hub.yaml".into(), hub.clone()),
                ("holds.yaml".into(), holds.clone()),
            ])
            .unwrap();
            let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
            let slot = created(&req(
                &mut s,
                "open",
                OPERATOR,
                ("Slot", true),
                json!({"label": "A"}),
            ));
            applied(&req(
                &mut s,
                xn,
                OPERATOR,
                (&slot, false),
                json!({"why": "moving"}),
            ));
            let change = created(&req(
                &mut s,
                "draft",
                OPERATOR,
                (DECLARATION_CHANGE, true),
                json!({"source": {"hub": hub2, "holds": holds2}, "source_ref": "test:marked"}),
            ));
            let submitted = req(&mut s, "submit", OPERATOR, (&change, false), json!({}));
            let Verdict::Satisfied { version, .. } = submitted else {
                panic!("{case}: the change not submitted: {submitted:?}")
            };
            let published = s.publish(OPERATOR, &change, version).unwrap().unwrap().0;
            assert!(
                matches!(published, Verdict::Satisfied { .. }),
                "{case}: {published:?}"
            );
            let w = s.snapshot().unwrap();
            let log: Vec<Json> = crate::export::export(&w, "log", None)
                .unwrap()
                .lines
                .iter()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            let row = log
                .iter()
                .find(|e| e["object_id"] == json!(slot) && e["transition"] == json!(xn))
                .unwrap();
            if row["payload"]["inputs"] != json!({}) {
                failed.push(format!("{case}: exported {}", row["payload"]["inputs"]));
            }
            erase(&mut s, &slot);
            let kept = recorded(&s, &slot, xn);
            if kept != json!({"why": null}) {
                failed.push(format!("{case}: erased {kept}"));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// A hop's target type the installed library does not hold errs to
    /// holding the input it was passed personal, as an argument it cannot
    /// resolve does; one it holds is judged by its marks (the security
    /// review of 5824bf3c). A publish keeps a type it drops as retired, so
    /// only a library loaded without one lacks it.
    #[test]
    fn a_hop_target_the_installed_library_lacks_errs_to_personal() {
        const THEN: &str = r#"
module: notes
categories: [live, closed]
types:
  Slot:
    attributes:
      label: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN }
      retag: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true } }, effect: [ { create: { type: Note, transition: add, inputs: { text: inputs.why } } } ] }
  Note:
    attributes:
      text: { type: string, optional: true }
    states:
      KEPT: { category: live }
    transitions:
      add: { kind: initial, to: KEPT, optional_inputs: [text] }
"#;
        let load = |text: &str| Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let then = load(THEN);
        let slot = then.type_("Slot").unwrap();
        assert!(!input_personal_then(&then, slot, &then, "retag", "why"));
        let start = THEN.find("  Note:").unwrap();
        let now = load(&THEN[..start]);
        assert!(now.type_("Note").is_none());
        assert!(
            input_personal_then(&then, slot, &now, "retag", "why"),
            "a type the installed library lacks"
        );
        let now = load(
            &THEN
                .replace("[text]", "[]")
                .replace("      text:", "      title:"),
        );
        assert!(
            input_personal_then(&then, slot, &now, "retag", "why"),
            "an argument it cannot resolve"
        );
    }

    /// A follow the library cannot read errs to holding the input it may
    /// pass personal, where a library loaded without the checker holds a
    /// clause whose transition the follower does not take, or the index
    /// names a clause the follower's reference does not hold (the security
    /// review's A, a lookup miss). An input no clause passes is not.
    #[test]
    fn a_follow_the_library_cannot_read_errs_to_holding_its_input_personal() {
        const TAGS: &str = r#"
module: tags
categories: [live, closed]
types:
  Whole:
    attributes:
      label: { type: string, optional: true }
    states:
      OPEN: { category: live }
    transitions:
      open: { kind: initial, to: OPEN }
      mark: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true } } }
      flag: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true } } }
      keep: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true } } }
  Tag:
    attributes:
      whole: { reference: Whole, follows: [ { on: [mark], transition: note, limit: 5 }, { on: [flag], transition: gone, inputs: { memo: inputs.why }, limit: 5 } ] }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [whole] }
      note: { kind: internal, from: [ON] }
"#;
        let mut lib = Library::load(&[("tags.yaml".into(), TAGS.into())]).unwrap();
        let whole = lib.type_("Whole").unwrap();
        assert!(
            input_personal(&lib, whole, "flag", "why"),
            "a transition the follower does not take"
        );
        assert!(
            !input_personal(&lib, whole, "mark", "why"),
            "a follow passing nothing"
        );
        assert!(!input_personal(&lib, whole, "keep", "why"));
        // the clauses dropped from the follower's reference, the index kept
        let tag = lib.types.get_mut("Tag").unwrap();
        let (_, end) = tag
            .attributes
            .iter_mut()
            .find(|(n, _)| n == "whole")
            .unwrap();
        end.follows.clear();
        let whole = lib.type_("Whole").unwrap();
        assert!(
            input_personal(&lib, whole, "mark", "why"),
            "a clause the reference does not hold"
        );
        assert!(!input_personal(&lib, whole, "keep", "why"));
    }

    /// A cascade the library loaded without the checker holds errs to
    /// holding the input it passes personal (the security review's B): a
    /// part is read through its family, every type extending an abstract
    /// part, as a call's target is read through every type, where the base
    /// takes the transition too and only a subtype marks the attribute
    /// personal (ADR-0170); and a cascade whose transition no type it
    /// reaches takes passes it. An input no clause passes is not.
    #[test]
    fn a_cascade_the_checker_refuses_errs_to_holding_its_input_personal() {
        const PARTS: &str = r#"
module: parts
categories: [live, closed]
types:
  Whole:
    attributes:
      parts: { reference: "Part[]", opposite: whole, aggregation: composite, cascade: [ { on: [close], transition: end, inputs: { cause: inputs.why }, limit: 10 } ] }
      ghosts: { reference: "Ghost[]", opposite: whole, aggregation: composite, cascade: [ { on: [shut], transition: vanish, inputs: { cause: inputs.why }, limit: 10 } ] }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN }
      close: { kind: external, from: [OPEN], to: DONE, inputs: { why: { type: string, optional: true } } }
      shut: { kind: external, from: [OPEN], to: DONE, inputs: { why: { type: string, optional: true } } }
      keep: { kind: internal, from: [OPEN], inputs: { why: { type: string, optional: true } } }
  Part:
    abstract: true
    attributes:
      whole: { reference: Whole, opposite: parts }
      cause: { type: string, optional: true }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      end: { kind: external, from: [ON], to: OFF, optional_inputs: [cause] }
  Piece:
    extends: Part
    attributes:
      cause: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [whole] }
      end: { kind: external, from: [ON], to: OFF, optional_inputs: [cause] }
  Ghost:
    attributes:
      whole: { reference: Whole, opposite: ghosts }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [whole] }
"#;
        let lib = Library::load(&[("parts.yaml".into(), PARTS.into())]).unwrap();
        let whole = lib.type_("Whole").unwrap();
        assert!(input_personal(&lib, whole, "close", "why"), "the family");
        assert!(
            input_personal(&lib, whole, "shut", "why"),
            "a transition nothing takes"
        );
        assert!(!input_personal(&lib, whole, "keep", "why"));
    }

    /// A refused request's `each` list whose field the target transition
    /// passes, one hop on, into another object's personal attribute is
    /// withheld whole from its attempt row, named and no value of it kept,
    /// as an erasure reads such a field (`entry_field_personal`, `DESIGN.md`
    /// §8; issue #102). Refused over its limit and by a guard alike; and a
    /// proposal filed with it exports no value of the field. A list no field
    /// of which is personal is kept. On both backends.
    #[test]
    fn a_refused_list_whose_field_a_hop_makes_personal_is_withheld() {
        const LISTED: &str = r#"
module: listed
categories: [live, closed]
types:
  Contact:
    attributes:
      phone: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, optional_inputs: [phone] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Order:
    attributes:
      title: { type: string }
    conditions:
      titled: { expression: title != "no", remedy: unreachable_from_here }
    states:
      PLACED: { category: live }
    transitions:
      place:
        kind: initial
        to: PLACED
        required_inputs: [title]
        proposable: true
        guards: { titled: deny }
        effect:
          - create: { type: Line, transition: add, inputs: { order: this }, each: lines, limit: 2 }
  Line:
    attributes:
      order: { reference: Order }
      qty: { type: int }
    states:
      OPEN: { category: live }
    transitions:
      add:
        kind: initial
        to: OPEN
        required_inputs: [order, qty]
        inputs: { contact: { type: string, optional: true } }
        effect:
          - create: { type: Contact, transition: add, inputs: { phone: inputs.contact } }
"#;
        let line = json!({"qty": 1, "contact": "555-0100"});
        let mut failed = Vec::new();
        for personal in [true, false] {
            let text = if personal {
                LISTED.to_string()
            } else {
                let open = LISTED.replace("optional: true, personal: true", "optional: true");
                assert_ne!(open, LISTED);
                open
            };
            let lib = Library::load(&[("listed.yaml".into(), text)]).unwrap();
            let mut s = Store::sandbox(lib, 0).unwrap();
            for (how, inputs) in [
                (
                    "over its limit",
                    json!({"title": "T", "lines": [line, line, line]}),
                ),
                ("by a guard", json!({"title": "no", "lines": [line]})),
            ] {
                let before = s.snapshot().unwrap().attempts().unwrap().len();
                let refused = req(&mut s, "place", OPERATOR, ("Order", true), inputs);
                assert!(
                    matches!(
                        refused,
                        Verdict::OverLimit { .. } | Verdict::Unsatisfied { .. }
                    ),
                    "{how}: {refused:?}"
                );
                let w = s.snapshot().unwrap();
                let rows = w.attempts().unwrap();
                assert_eq!(rows.len(), before + 1, "{how}");
                let row = rows
                    .iter()
                    .rfind(|a| a.transition.as_deref() == Some("place"))
                    .unwrap();
                let kept = row.request_values["inputs"].get("lines").is_some()
                    || row.request_values.to_string().contains("555-0100");
                let named = row.withheld.contains(&"lines".to_string());
                if personal && (kept || !named) {
                    failed.push(format!(
                        "{how}: withheld {:?}, kept {}",
                        row.withheld, row.request_values
                    ));
                }
                if !personal && (!kept || named) {
                    failed.push(format!(
                        "{how}, no field personal: withheld {:?}, kept {}",
                        row.withheld, row.request_values
                    ));
                }
            }
            // a proposal filed with the list exports none of the field
            let filed = Request {
                propose: true,
                ..asked(
                    "place",
                    ("Order", true),
                    json!({"title": "T", "lines": [line]}),
                )
            };
            created(&request(&mut s, &filed).unwrap().unwrap());
            let w = s.snapshot().unwrap();
            let log = crate::export::export(&w, "log", None)
                .unwrap()
                .lines
                .join("\n");
            if personal == log.contains("555-0100") {
                failed.push(format!("filed, personal {personal}: exported {log}"));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// An input `rest: inputs` derives, which the target transition passes,
    /// one hop on, into another object's personal attribute, is personal
    /// for the act, as an `each` list's field is: a refused request's
    /// attempt row names it withheld and keeps no value of it, refused by
    /// the act's guard or by the created object's; the log exported leaves
    /// it out; and an erasure of the creating object redacts it from the
    /// act's event (`DESIGN.md` §8). An input that reaches nothing personal
    /// is kept. On both backends.
    #[test]
    fn an_input_rest_derives_that_a_hop_makes_personal_is_withheld() {
        const RESTED: &str = r#"
module: rested
categories: [live, closed]
types:
  Contact:
    attributes:
      phone: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, optional_inputs: [phone] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Order:
    attributes:
      title: { type: string }
    conditions:
      titled: { expression: title != "no", remedy: unreachable_from_here }
    states:
      PLACED: { category: live }
    transitions:
      place:
        kind: initial
        to: PLACED
        required_inputs: [title]
        guards: { titled: deny }
        effect:
          - create: { type: Line, transition: add, inputs: { order: this }, rest: inputs }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Line:
    attributes:
      order: { reference: Order }
      qty: { type: int }
    conditions:
      counted: { expression: qty > 0, remedy: unreachable_from_here }
    states:
      OPEN: { category: live }
    transitions:
      add:
        kind: initial
        to: OPEN
        required_inputs: [order, qty]
        inputs: { contact: { type: string, optional: true } }
        guards: { counted: deny }
        effect:
          - create: { type: Contact, transition: add, inputs: { phone: inputs.contact } }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"#;
        let mut failed = Vec::new();
        for personal in [true, false] {
            let text = if personal {
                RESTED.to_string()
            } else {
                let open = RESTED.replace("optional: true, personal: true", "optional: true");
                assert_ne!(open, RESTED);
                open
            };
            let lib = Library::load(&[("rested.yaml".into(), text)]).unwrap();
            let mut s = Store::sandbox(lib, 0).unwrap();
            for (how, title, qty) in [("by the act's guard", "no", 1), ("by the line's", "T", 0)] {
                let refused = req(
                    &mut s,
                    "place",
                    OPERATOR,
                    ("Order", true),
                    json!({"title": title, "qty": qty, "contact": "555-0100"}),
                );
                assert!(
                    matches!(
                        refused,
                        Verdict::Unsatisfied { .. } | Verdict::CallRefused { .. }
                    ),
                    "{how}: {refused:?}"
                );
                let w = s.snapshot().unwrap();
                let rows = w.attempts().unwrap();
                let row = rows
                    .iter()
                    .rfind(|a| a.transition.as_deref() == Some("place"))
                    .unwrap();
                let kept = row.request_values.to_string().contains("555-0100");
                let named = row.withheld.contains(&"contact".to_string());
                if personal == kept || personal != named {
                    failed.push(format!(
                        "{how}, personal {personal}: withheld {:?}, kept {}",
                        row.withheld, row.request_values
                    ));
                }
            }
            let order = created(&req(
                &mut s,
                "place",
                OPERATOR,
                ("Order", true),
                json!({"title": "T", "qty": 1, "contact": "555-0100"}),
            ));
            let w = s.snapshot().unwrap();
            let log: Vec<Json> = crate::export::export(&w, "log", None)
                .unwrap()
                .lines
                .iter()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            let place = log
                .iter()
                .find(|e| e["object_id"] == json!(order) && e["transition"] == json!("place"))
                .unwrap();
            if personal == place["payload"]["inputs"].get("contact").is_some() {
                failed.push(format!(
                    "personal {personal}: exported {}",
                    place["payload"]["inputs"]
                ));
            }
            erase(&mut s, &order);
            let held = recorded(&s, &order, "place");
            if personal == held["contact"].is_string() {
                failed.push(format!("personal {personal}: erased {held}"));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// A derivation through a target's own carries: an input an act
    /// derives from a target that derives it in turn, the last target
    /// passing it, one hop on, into a personal attribute, is personal for
    /// every act on the way; and an event's input is judged by the
    /// derivation of the version it was written under, after the installed
    /// version stopped passing it on (issue #102).
    #[test]
    fn an_input_derived_through_a_targets_own_derivation_is_personal() {
        const CHAINED: &str = r#"
module: chained
categories: [live]
types:
  Contact:
    attributes:
      phone: { type: string, optional: true, personal: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, optional_inputs: [phone] }
  Item:
    attributes:
      label: { type: string, optional: true }
    states:
      ON: { category: live }
    transitions:
      make:
        kind: initial
        to: ON
        inputs: { contact: { type: string, optional: true } }
        effect:
          - create: { type: Contact, transition: add, inputs: { phone: inputs.contact } }
  Line:
    attributes:
      label: { type: string, optional: true }
    states:
      ON: { category: live }
    transitions:
      add:
        kind: initial
        to: ON
        effect:
          - create: { type: Item, transition: make, inputs: {}, rest: inputs }
  Order:
    attributes:
      title: { type: string, optional: true }
    states:
      ON: { category: live }
    transitions:
      place:
        kind: initial
        to: ON
        effect:
          - create: { type: Line, transition: add, inputs: {}, rest: inputs }
"#;
        let lib = Library::load(&[("chained.yaml".into(), CHAINED.into())]).unwrap();
        let personal =
            |tn: &str, xn: &str| input_personal(&lib, lib.type_(tn).unwrap(), xn, "contact");
        assert!(personal("Line", "add"));
        assert!(personal("Order", "place"));
        // judged as an erasure and an export judge an event: the version it
        // was written under derived it from a target passing it on, which
        // the installed version no longer does
        let start = CHAINED
            .find("        effect:\n          - create: { type: Contact")
            .unwrap();
        let end = CHAINED[start..].find("  Line:").unwrap() + start;
        let now_text = format!("{}{}", &CHAINED[..start], &CHAINED[end..]);
        let now = Library::load(&[("chained.yaml".into(), now_text)]).unwrap();
        let order_now = now.type_("Order").unwrap();
        assert!(!input_personal(&now, order_now, "place", "contact"));
        let order_then = lib.type_("Order").unwrap();
        assert!(input_personal_then(
            &lib, order_then, &now, "place", "contact"
        ));
    }
}
