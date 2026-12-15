//! The store, on SQLite or PostgreSQL (ADR-0213), laid out as
//! `docs/design/storage-schema.md` §2 and §3 say: the directory `of_object`,
//! the log `of_event`, the counters, one table of typed columns per declared
//! type, and a side table per set-valued attribute (ADR-0153 decision 4).
//!
//! A request reads the objects it reaches inside its transaction, each on its
//! first read (ADR-0162), decides on them, and writes what changed in the
//! same transaction (`DESIGN.md` §6).
//! The schema is the second line of defence: the request has already refused
//! what a constraint would, and a constraint that fires is a fault in the
//! core, reported, never a verdict.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::db::Value as Sql;
use crate::db::{Behavior, Connection, OptionalExtension, Transaction, params};

use crate::eval::NotRun;
use crate::model::{Attribute, DECLARATION_CHANGE, Declared, Library, OPERATOR, Remedy, Type};
use crate::publish::PublishReport;
use crate::request::{failing_invariants, resolve_actor};
use crate::value::{
    Decimal, Value, date_text, minor_unit, parse_date, parse_timestamp, timestamp_text,
};
use crate::verdict::Verdict;
use crate::world::{Object, Span, World};

/// A fault of the store: the database, or a row that does not read back.
#[derive(Debug)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the store: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

/// What a store at another engine release is refused with, before its
/// reason (`library-api.md` §7, `EngineMismatch`).
pub const ENGINE_MISMATCH: &str = "engine_mismatch";

impl StoreError {
    /// Whether it is `EngineMismatch`: the store is at another release.
    pub fn is_mismatch(&self) -> bool {
        self.0.starts_with(ENGINE_MISMATCH)
    }

    /// Whether the store's volume was full.
    pub fn is_disk_full(&self) -> bool {
        self.0.starts_with(DISK_FULL)
    }

    /// Whether a write found the store's write lock held past the busy
    /// timeout and its retries (ADR-0178 decision 2), which a request
    /// answers `stale`, cause `retries_exhausted`.
    pub fn is_busy(&self) -> bool {
        self.0.starts_with(BUSY)
    }

    /// Whether a value was past what the store's database holds in an
    /// index's entry, 2,704 bytes on PostgreSQL (records on PostgreSQL, F4).
    pub fn is_value_too_long(&self) -> bool {
        self.0.starts_with(VALUE_TOO_LONG)
    }

    /// Whether the store would make a name its database cuts, which a store
    /// on PostgreSQL refuses (records on PostgreSQL, F1).
    pub fn is_name_too_long(&self) -> bool {
        self.0.starts_with(NAME_TOO_LONG)
    }

    /// Whether the store's connection to its database was lost, which the
    /// service answers `503` and opens the store again for the next write
    /// (durability on PostgreSQL, finding 1).
    pub fn is_unavailable(&self) -> bool {
        self.0.starts_with(UNAVAILABLE)
    }

    /// A read stopped at its deadline on the database, its connection
    /// closed (ADR-0215), which the service answers as a read past its
    /// deadline is answered.
    pub fn is_deadline_passed(&self) -> bool {
        self.0.starts_with(DEADLINE_PASSED)
    }
}

/// What an opening of a store on PostgreSQL in a database that is not the
/// one it was last opened in is refused with, before its reason.
pub const NOT_ITS_DATABASE: &str = "not_its_database";

/// The counters a store on PostgreSQL keeps the database it was last
/// opened in by: its cluster's system identifier, its timeline and the
/// database's oid ([`crate::db::Connection::origin`]).
const ORIGIN: [&str; 3] = ["origin_system", "origin_timeline", "origin_database"];

/// What the daily housekeeping on PostgreSQL names the planner's samples,
/// `pg_statistic`, which it writes anew after the store's tables.
pub const PLANNER_SAMPLES: &str = "planner samples";

/// What a write of a value past what an index's entry holds is refused
/// with, before its reason.
pub const VALUE_TOO_LONG: &str = "value_too_long";

/// What an operation that would make a name the database cuts is refused
/// with, before its reason.
pub const NAME_TOO_LONG: &str = "name_too_long";

/// What an operation that lost the store's connection to its database is
/// refused with, before its reason.
pub const UNAVAILABLE: &str = "unavailable";

/// The prefix of a read stopped at its deadline on the database, its
/// connection closed (ADR-0215): told apart from the store's own faults
/// wherever its words are carried, a world's read of the store among them.
pub const DEADLINE_PASSED: &str = "deadline_passed";

/// What a write the store's full volume stopped is refused with, before its
/// reason.
pub const DISK_FULL: &str = "disk_full";

/// What a write that met the store's lock past its busy timeout and every
/// retry is refused with, before its reason.
pub const BUSY: &str = "busy";

/// How many times a write transaction whose lock is held past the busy
/// timeout is begun again before it is given up (ADR-0178 decision 2).
pub const BUSY_RETRIES: i64 = 3;

/// The `of_counter` row holding the last erasure's position the indexes
/// were rebuilt past (ADR-0204 decision 9.5).
const INDEXES_REBUILT: &str = "indexes_rebuilt";

thread_local! {
    /// How many groups of requests this thread has committed (ADR-0208).
    static GROUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many groups of requests this thread has committed: what a test of
/// requests sharing commits counts (ADR-0208).
pub fn groups_committed() -> u64 {
    GROUPS.with(std::cell::Cell::get)
}

/// The busy timeout a store's connections wait out unless told another.
pub const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Now, in milliseconds since 1970.
fn millis_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn is_busy(e: &crate::db::Error) -> bool {
    e.is_busy()
}

/// A write transaction, begun `IMMEDIATE` so its reads and its writes are
/// serialised with every other writer's, a second process's on the file
/// included, its lock waited for up to the busy timeout and begun again up
/// to `BUSY_RETRIES` times: the transaction, and the retries it took
/// (`storage-schema.md` §7, ADR-0090, ADR-0178 decision 2). Since when
/// writes have waited for the lock is told in the store's `lock_wait`, set
/// at a write's first retry and cleared once one takes the lock (ADR-0195
/// decision 6). A macro, so the transaction borrows the connection only
/// where it is begun.
macro_rules! begin_write {
    ($store:expr) => {{
        let mut retries = 0;
        loop {
            match $store
                .conn
                .transaction_with_behavior(crate::db::Behavior::Immediate)
            {
                Ok(tx) => {
                    if let Some(w) = &$store.lock_wait {
                        w.store(0, std::sync::atomic::Ordering::SeqCst);
                    }
                    break (tx, retries);
                }
                Err(e) if is_busy(&e) && retries < BUSY_RETRIES => {
                    if let Some(w) = &$store.lock_wait {
                        let _ = w.compare_exchange(
                            0,
                            millis_now(),
                            std::sync::atomic::Ordering::SeqCst,
                            std::sync::atomic::Ordering::SeqCst,
                        );
                    }
                    retries += 1;
                }
                Err(e) if is_busy(&e) => {
                    return Err(StoreError(format!(
                        "{BUSY}: the store's write lock was held past the busy timeout {} times",
                        retries + 1
                    ))
                    .into());
                }
                Err(e) => return Err(StoreError::from(e).into()),
            }
        }
    }};
}

/// The declaration version a store is at.
fn declared_version(conn: &Connection) -> Stored<i64> {
    Ok(conn.query_row("SELECT max(version) FROM of_declaration", [], |r| r.get(0))?)
}

/// Every operation reads the store's release in its transaction, and one at
/// another release refuses, so no copy of an earlier release serves a
/// store once it is upgraded (`storage-schema.md` §12, ADR-0177 decision 3).
fn release_held(conn: &Connection) -> Stored<()> {
    let at: Option<String> = conn
        .query_row(
            "SELECT release FROM of_engine_release ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            e if e.is_no_rows() => Ok(None),
            e => Err(e),
        })?;
    match at {
        Some(r) if r == BUILTINS => Ok(()),
        other => Err(StoreError(format!(
            "{ENGINE_MISMATCH}: the store is at {}, and this core is {BUILTINS}",
            other.as_deref().unwrap_or("no release")
        ))),
    }
}

/// The store's own schema and the built-ins, as this release creates them:
/// the tables of §6, each built-in type's table, states, transitions and
/// invariants, and the standard metrics, digested; its release records it
/// (ADR-0177 decision 1).
pub fn release_fingerprint() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(SCHEMA.as_bytes());
    // and what a store on PostgreSQL holds of it: the schema as translated,
    // its own additions and the catalog it is read through, so a change to
    // any is a release's (durability on PostgreSQL 11)
    h.update(crate::db::to_postgres(SCHEMA).as_bytes());
    h.update(PG_SCHEMA.as_bytes());
    h.update(crate::db::PG_CATALOG.as_bytes());
    if let Ok(lib) = Library::load(&[]) {
        for (name, t) in &lib.types {
            h.update(format!("\ntype {name}\n").as_bytes());
            // an identity's folded index, made at a store's open whatever
            // release made the store, as the actor indexes are, is no part
            // of what a release holds (ADR-0194 decision 1)
            let kept: String = table_parts(&lib, t, false)
                .create(&table(name), &[])
                .lines()
                .filter(|l| !l.contains("_fold_ix"))
                .map(|l| format!("{l}\n"))
                .collect();
            h.update(kept.as_bytes());
            h.update(crate::db::to_postgres(&kept).as_bytes());
            for (s, st) in &t.states {
                h.update(format!("state {s} {} {}\n", st.category, st.is_final).as_bytes());
            }
            for (x, tr) in &t.transitions {
                h.update(format!("transition {x} {:?}\n", tr.kind).as_bytes());
            }
            for (i, _) in &t.invariants {
                h.update(format!("invariant {i}\n").as_bytes());
            }
        }
    }
    // each standard metric's definition beside its name, the assignment
    // ones' too, so a release changing one is a new release whose step
    // says what it changes (ADR-0305 decision 3)
    for m in crate::metric::STANDARD_NAMES {
        let spec = crate::metric::standard(m).unwrap_or_default();
        h.update(format!("metric {m} {spec}\n").as_bytes());
    }
    for m in crate::metric::ASSIGNMENT_NAMES {
        let spec = crate::metric::assignment(m).unwrap_or_default();
        h.update(format!("assignment metric {m} {spec}\n").as_bytes());
    }
    // a declared type's table, for an attribute of every type a store
    // holds, and a value of each as its column holds it, so a release that
    // changes either changes the fingerprint (the audit's durability U6)
    if let Ok(lib) = Library::load(&[("fingerprint.yaml".into(), FINGERPRINT_FLOW.into())]) {
        for (name, t) in lib.types.iter().filter(|(_, t)| t.module == "fingerprint") {
            h.update(format!("\ndeclared {name}\n").as_bytes());
            h.update(
                table_parts(&lib, t, false)
                    .create(&table(name), &[])
                    .as_bytes(),
            );
        }
    }
    for v in fingerprint_values() {
        h.update(format!("{:?} {:?}\n", v, to_sql(&v).ok()).as_bytes());
    }
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// A flow declaring an attribute of every type a store holds, whose tables
/// [`release_fingerprint`] covers (the audit's durability U6). It is never
/// edited: a change to it is a change to every release's fingerprint.
const FINGERPRINT_FLOW: &str = r#"
module: fingerprint
categories: [live]
enumerations: { Grade: [LOW, HIGH] }
types:
  Holder:
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
  Every:
    attributes:
      count: { type: int, optional: true }
      share: { type: "decimal(12,4)", optional: true }
      price: { type: money(USD), optional: true }
      name: { type: string, optional: true, personal: true }
      done: { type: bool, optional: true }
      due: { type: date, optional: true }
      seen: { type: timestamp, optional: true }
      took: { type: duration, optional: true }
      grade: { type: Grade, optional: true }
      scan: { type: file, optional: true }
      tags: { type: "string[]", optional: true }
      holder: { reference: Holder, optional: true }
      parts: { reference: "Part[]", aggregation: composite, opposite: whole }
    states:
      ON: { category: live }
    transitions:
      make: { kind: initial, to: ON }
  Part:
    attributes:
      whole: { reference: Every, opposite: parts }
    states:
      ON: { category: live }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [whole] }
"#;

/// A value of every kind a column holds, which [`release_fingerprint`]
/// hashes as its column holds it (the audit's durability U6).
fn fingerprint_values() -> Vec<Value> {
    let mut out = vec![
        Value::Absent,
        Value::Bool(true),
        Value::Int(42),
        Value::Duration(90),
        Value::Timestamp(1_767_225_600),
        Value::Date(20_454),
        Value::Text("text".into()),
        Value::Object("every-1".into()),
        Value::State {
            type_: "Every".into(),
            name: "ON".into(),
        },
        Value::Member {
            enumeration: "Grade".into(),
            member: "HIGH".into(),
        },
        Value::File {
            hash: format!("sha256:{}", "ab".repeat(32)),
            size: 1,
            media_type: "text/plain".into(),
        },
    ];
    if let Some(amount) = crate::value::Decimal::new(1234, 2) {
        out.push(Value::Decimal(amount));
        out.push(Value::Money {
            currency: "USD".into(),
            amount,
        });
    }
    out
}

impl From<crate::db::Error> for StoreError {
    fn from(e: crate::db::Error) -> StoreError {
        // a full volume, which a client may retry once space is freed,
        // told apart from the store's own faults (fourth production review)
        if e.is_disk_full() {
            return StoreError(format!("{DISK_FULL}: {e}"));
        }
        // a lock not had in its timeout, met at a statement on PostgreSQL,
        // where SQLite meets it at the transaction's begin: kept as busy, so
        // the request is answered `stale` and not as the store's fault
        // (records on PostgreSQL, F3)
        if e.is_busy() {
            return StoreError(format!("{BUSY}: {e}"));
        }
        if e.is_deadline_passed() {
            return StoreError(format!("{DEADLINE_PASSED}: {e}"));
        }
        if e.is_connection_lost() {
            return StoreError(format!("{UNAVAILABLE}: {e}"));
        }
        if e.is_name_too_long() {
            return StoreError(format!("{NAME_TOO_LONG}: {e}"));
        }
        if e.is_value_too_long() {
            return StoreError(format!(
                "{VALUE_TOO_LONG}: a value past the 2,704 bytes PostgreSQL holds in an index's entry, of a unique, indexed or identity attribute: {e}"
            ));
        }
        StoreError(e.to_string())
    }
}

/// An operation of the store's own stopped, its read of the store among the
/// reasons it can stop.
impl From<NotRun> for StoreError {
    fn from(e: NotRun) -> StoreError {
        StoreError(e.what().to_string())
    }
}

type Stored<T> = Result<T, StoreError>;

/// Whether the SQLite linked in keeps one page cache for every connection
/// of the process, behind one mutex, as it does built with
/// `SQLITE_ENABLE_MEMORY_MANAGEMENT`, which the bundled build sets and the
/// repository's `.cargo/config.toml` unsets: shared, each of several heavy
/// reads at once takes what all of them do (fourteenth production review
/// M2, ADR-0201).
pub fn page_caches_shared() -> Stored<bool> {
    let conn = crate::db::Connection::open_in_memory()?;
    let used: i64 = conn.query_row(
        "SELECT sqlite_compileoption_used('ENABLE_MEMORY_MANAGEMENT')",
        [],
        |r| r.get(0),
    )?;
    Ok(used != 0)
}

/// An event, as the log holds it (`library-api.md` §5).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub position: i64,
    pub object_id: String,
    pub object_seq: i64,
    pub transition: String,
    pub from_state: Option<String>,
    pub to_state: String,
    pub changes_state: bool,
    pub source: String,
    pub actor_id: String,
    pub actor_kind: String,
    /// The principal the actor acted for, where the request named one.
    pub principal: Option<String>,
    /// The event whose transition caused this one: a call's, a creation's,
    /// a cascade's or an erasure's, an approval's for the request it ran,
    /// and a publish's for its migrations (`DESIGN.md` §6 step 8, §9).
    pub cause: Option<i64>,
    pub declaration_version: i64,
    pub recorded_at: i64,
    pub occurred_at: Option<i64>,
    pub imported: bool,
    pub payload: serde_json::Value,
    /// The read set of the rules evaluated for it, as JSON (ADR-0088,
    /// ADR-0158): empty where it evaluated none.
    pub reads: serde_json::Value,
    /// Why the request it came from was sent, the caller's reason
    /// (`DESIGN.md` §6); an approval's executed events record the proposer's.
    pub context: Option<String>,
    /// The serialisation retries its request took (`DESIGN.md` §6 step 8,
    /// ADR-0178 decision 2); none but a write's that met a busy lock.
    pub retries: i64,
    /// The batch its request came in, by the position of the batch's first
    /// event; none for a request sent alone (ADR-0228 decision 7).
    pub batch: Option<i64>,
}

/// What a request writes: the objects it created or changed, each with its
/// event, in the order the events were allocated.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub writes: Vec<(Object, bool, Event)>,
    /// The objects a publish moves into another type, each with the type it
    /// leaves: its row leaves that type's table for its own, and its
    /// directory row names its own (ADR-0229 decision 3).
    pub moved: Vec<(String, String)>,
    /// The serialisation retries its transaction took, which each event it
    /// writes records (`DESIGN.md` §6 step 8, ADR-0178 decision 2).
    pub retries: i64,
    /// The write index's rows the request sets: an object, what it wrote,
    /// and the event's position, written once every event is.
    pub index: Vec<(String, String, i64)>,
    /// The admissions it records: an object, the invariant, the event and
    /// the reason (ADR-0054).
    pub admitted: Vec<(String, String, i64, String)>,
    /// The admissions it discharges, the invariant holding again: an
    /// object, the invariant, and the event that discharged it.
    pub discharged: Vec<(String, String, i64)>,
    /// What an erasure redacts beyond the object's row: for an object, its
    /// erased attributes in every past event's payload, and its personal
    /// attributes' values in the interval index (§9, steps 2 and 9).
    pub redacted: Vec<(String, Vec<String>)>,
    /// Each past event's personal input an erasure redacts, by the event's
    /// position and the input's name (§9 step 8).
    pub redacted_inputs: Vec<(i64, String)>,
    /// Each personal field of an entry of a past event's list an erasure
    /// redacts: the event's position, the list, the entry and the field
    /// (ADR-0290 decision 3).
    pub redacted_entries: Vec<(i64, String, usize, String)>,
    /// Each past event's write of a copy an erasure clears, by the event's
    /// position and the attribute (ADR-0209 decision 2).
    pub redacted_writes: Vec<(i64, String)>,
    /// The spans a correction merged into the one before them, which leave
    /// the index: an object, a dimension, the span's entered position and
    /// time, and the correcting event's position, which retracts it
    /// (`declaration-syntax.md` §6.4, ADR-0205 decision 9).
    pub merged: Vec<(String, String, i64, i64, i64)>,
    /// Spans written beside any event: an object, a dimension and the span,
    /// such as a publish opens on a member it newly tracks (ADR-0155).
    pub spans: Vec<(String, String, Span)>,
    /// External identifiers it keeps: source, value, object and attribute,
    /// a legacy key's attribute empty (ADR-0154).
    pub external: Vec<(String, String, String, String)>,
    /// External identifiers an object no longer holds: source, value and
    /// object, removed before any is kept.
    pub external_removed: Vec<(String, String, String)>,
    /// Interval spans an erasure's walk down redacted on another object: the
    /// object, the dimension and the span's entry (§9 step 12).
    pub redacted_spans: Vec<(String, String, i64)>,
    /// The elements of a set an erasure redacts in an event's write of it,
    /// by the event's position and the attribute (§9 step 12).
    pub redacted_elements: Vec<(i64, String, Vec<serde_json::Value>)>,
    /// What a correction's event recorded as replaced: the whole value, or
    /// elements of a set.
    pub redacted_replaced: Vec<(i64, String, Option<Vec<serde_json::Value>>)>,
    /// What an erasure clears of what the store keeps of a value beside its
    /// object's attributes.
    pub redacted_kept: Vec<crate::request::Kept>,
    /// The legacy entries an import attaches, each to its object, with the
    /// ordinal the import gave it (ADR-0163).
    pub legacy: Vec<(String, crate::world::LegacyEntry)>,
    /// Sequences it raises past a value, never lowering one: sequence, scope
    /// and value (ADR-0154).
    pub raised: Vec<(String, String, i64)>,
    /// The attempt log's rows written with the events they are linked to: a
    /// raised flag and an observing clause's would-be refusal (`DESIGN.md`
    /// §7, `storage-schema.md` §6).
    pub attempts: Vec<Attempt>,
    /// The record of a request its actor sent with a key: the actor's id,
    /// the key, the request's digest, its first event and its verdict,
    /// written in its transaction so a retry replays only what committed
    /// (`storage-schema.md` §6).
    pub idempotency: Option<(String, String, String, Option<i64>, serde_json::Value)>,
    /// Each erased actor's identity, with its object's id, which replaces it
    /// in every event, attempt, interval, idempotency record and recorded
    /// actor of a proposal or a change (ADR-0192 decision 4).
    pub renamed_actors: Vec<(String, String)>,
}

/// A row of the attempt log (`library-api.md` §5, `of_attempt`): a request
/// that did not apply, an observing clause's would-be refusal, or a raised
/// flag. It holds no personal value: a personal input is named in
/// `withheld` and its value left out (ADR-0105).
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt {
    pub at: i64,
    /// As the request named it where the store holds no such actor.
    pub actor_id: String,
    pub actor_kind: String,
    /// The principal the actor acted for: resolved, or as the request named
    /// it where the store holds none.
    pub principal: Option<String>,
    /// None where the request named an unknown id.
    pub type_: Option<String>,
    /// None for a refused creation, and for an unknown id.
    pub object_id: Option<String>,
    pub transition: Option<String>,
    pub verdict: String,
    pub clause: Option<String>,
    /// Empty where the core cannot tell it, as for an invariant's whose
    /// object is another than the one requested (ADR-0151).
    pub remedy: String,
    pub unknown: bool,
    pub enforced: bool,
    pub flagged: bool,
    pub applied_position: Option<i64>,
    /// The request's non-personal inputs and its occurred time.
    pub request_values: serde_json::Value,
    pub withheld: Vec<String>,
    pub declaration_version: i64,
    /// Everything the request had read when refused, but an object the
    /// rollback left unmade (`held_named`), or, for an observing clause's
    /// row, what the clause read (ADR-0088 §3); and the values the failing
    /// clause consulted (ADR-0096, ADR-0158). Null where none.
    pub reads: serde_json::Value,
    pub consulted: serde_json::Value,
    /// Its writing transaction, by which the attempt export pages (ADR-0100
    /// §6): 0 until it is written.
    pub txn: i64,
    /// For a refused call or creation, the object it targeted and the kind
    /// of the verdict it received (ADR-0159); null otherwise.
    pub call: serde_json::Value,
    /// Why the request was sent, the caller's reason (`DESIGN.md` §7).
    pub context: Option<String>,
    /// For an approval its held request refused, the proposal it would have
    /// executed, whose `last_verdict` the row is (ADR-0157); none otherwise.
    pub proposal: Option<String>,
    /// For a request of a batch, its index there, the batch refused at it
    /// and none of it applied (ADR-0228 decision 6); none otherwise.
    pub batch_index: Option<i64>,
}

/// A refused request's row with every id it names in a field the store
/// derives, its object, the objects its read set read, each scan's matches
/// and a refused call's target, that the store does not hold after the
/// rollback left out: a refusal names no object that does not exist
/// (ADR-0181 decision 2, D581). The request's own would-be object and one
/// an earlier request of its batch made are such, unmade by the rollback,
/// and in a sandbox the next object takes the id. Its inputs stay as the
/// request sent them, which it replays from.
fn held_named(conn: &Connection, a: &Attempt) -> Stored<Attempt> {
    let mut a = a.clone();
    let mut named: BTreeSet<String> = a.object_id.iter().cloned().collect();
    if let Some(read) = a
        .reads
        .get("objects")
        .and_then(serde_json::Value::as_object)
    {
        named.extend(read.keys().cloned());
    }
    let scans = a.reads.get("scans").and_then(serde_json::Value::as_object);
    for by_type in scans.into_iter().flat_map(|s| s.values()) {
        for matched in by_type.as_object().into_iter().flat_map(|t| t.values()) {
            named.extend(
                matched
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string),
            );
        }
    }
    named.extend(
        a.call
            .get("object")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    );
    if named.is_empty() {
        return Ok(a);
    }
    let held = read_orders(conn, &named.into_iter().collect::<Vec<_>>())?;
    let unheld = |id: &str| !held.contains_key(id);
    if a.object_id.as_deref().is_some_and(unheld) {
        a.object_id = None;
    }
    if let Some(read) = a
        .reads
        .get_mut("objects")
        .and_then(serde_json::Value::as_object_mut)
    {
        read.retain(|id, _| !unheld(id));
    }
    let scans = a
        .reads
        .get_mut("scans")
        .and_then(serde_json::Value::as_object_mut);
    for by_type in scans.into_iter().flat_map(|s| s.values_mut()) {
        let by_type = by_type.as_object_mut();
        for matched in by_type.into_iter().flat_map(|t| t.values_mut()) {
            if let Some(matched) = matched.as_array_mut() {
                matched.retain(|m| m.as_str().is_none_or(|id| !unheld(id)));
            }
        }
    }
    if a.call
        .get("object")
        .and_then(serde_json::Value::as_str)
        .is_some_and(unheld)
    {
        a.call["object"] = serde_json::Value::Null;
    }
    Ok(a)
}

fn insert_attempt(tx: &Connection, a: &Attempt, txn: &str) -> Stored<()> {
    let values = serde_json::json!({ "values": a.request_values, "withheld": a.withheld });
    tx.execute(
        &format!(
            "INSERT INTO of_attempt (at, actor_id, actor_kind, txn, type, object_id, transition, verdict, clause, remedy, \
             unknown, enforced, flagged, applied_position, request_values, declaration_version, actor_principal, \
             reads, consulted, call, context, proposal, batch_index) \
             VALUES (?1, ?2, ?3, {txn}, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)"
        ),
        params![
            timestamp_text(a.at),
            a.actor_id,
            a.actor_kind,
            a.type_,
            a.object_id,
            a.transition,
            a.verdict,
            a.clause,
            a.remedy,
            i64::from(a.unknown),
            i64::from(a.enforced),
            i64::from(a.flagged),
            a.applied_position,
            values.to_string(),
            a.declaration_version,
            a.principal,
            (!a.reads.is_null()).then(|| a.reads.to_string()),
            (!a.consulted.is_null()).then(|| a.consulted.to_string()),
            (!a.call.is_null()).then(|| a.call.to_string()),
            a.context,
            a.proposal,
            a.batch_index,
        ],
    )?;
    Ok(())
}

fn attempt_row(r: &crate::db::Row<'_>) -> crate::db::Result<Attempt> {
    let at: String = r.get(0)?;
    let values = json_column(r, 13, "an attempt's request_values")?;
    Ok(Attempt {
        at: time_column(0, &at, "an attempt's at")?,
        actor_id: r.get(1)?,
        actor_kind: r.get(2)?,
        principal: r.get(15)?,
        type_: r.get(3)?,
        object_id: r.get(4)?,
        transition: r.get(5)?,
        verdict: r.get(6)?,
        clause: r.get(7)?,
        remedy: r.get(8)?,
        unknown: r.get::<_, i64>(9)? != 0,
        enforced: r.get::<_, i64>(10)? != 0,
        flagged: r.get::<_, i64>(11)? != 0,
        applied_position: r.get(12)?,
        request_values: values["values"].clone(),
        withheld: values["withheld"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|w| w.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        declaration_version: r.get(14)?,
        reads: json_column(r, 16, "an attempt's reads")?,
        consulted: json_column(r, 17, "an attempt's consulted")?,
        txn: r.get(18)?,
        call: json_column(r, 19, "an attempt's call")?,
        context: r.get(20)?,
        proposal: r.get(21)?,
        batch_index: r.get(22)?,
    })
}

/// A column of a row read that does not decode, which fails the row: a
/// damaged row is refused, never read as a default. The error names the
/// column and what it holds, not its text, which may be personal.
fn undecodable(column: usize, what: &str) -> crate::db::Error {
    crate::db::Error::undecodable(column, format!("{what}, which does not decode"))
}

/// A time column's text, decoded.
fn time_column(column: usize, text: &str, what: &str) -> crate::db::Result<i64> {
    parse_timestamp(text).ok_or_else(|| undecodable(column, what))
}

/// A JSON column, decoded; `null` where the column holds none.
fn json_column(
    r: &crate::db::Row<'_>,
    column: usize,
    what: &str,
) -> crate::db::Result<serde_json::Value> {
    match r.get::<_, Option<String>>(column)? {
        None => Ok(serde_json::Value::Null),
        Some(text) => serde_json::from_str(&text).map_err(|_| undecodable(column, what)),
    }
}

fn table(type_: &str) -> String {
    format!("t_{}", type_.to_lowercase())
}

/// The table a reference's foreign key names: its target's, or, for a
/// target with subtypes, whose objects live in their own types' tables, the
/// directory, which holds every object (§3.1, D520).
fn referenced(lib: &Library, target: &str) -> String {
    let family = lib.types.keys().any(|n| n != target && lib.is_a(n, target));
    // a label's subject may be of any type
    if family || target == crate::model::ANY_TYPE {
        "of_object".to_string()
    } else {
        table(target)
    }
}

/// A type's table as a version declares it: its columns, its constraints,
/// its set tables and its indexes (§3). Relaxed, it has no `NOT NULL` on an
/// attribute and no `CHECK` but `state_source`'s, the shape a publish's
/// mappings write through between two versions (ADR-0155).
struct TableParts {
    name: String,
    columns: Vec<(String, String)>,
    constraints: Vec<String>,
    sets: Vec<(String, String)>,
    indexes: Vec<String>,
}

impl TableParts {
    /// The DDL creating it under a name, with extra columns beside its own.
    fn create(&self, under: &str, extra: &[(String, String)]) -> String {
        let mut cols: Vec<String> = self
            .columns
            .iter()
            .chain(extra)
            .map(|(_, def)| def.clone())
            .collect();
        cols.extend(self.constraints.iter().cloned());
        let mut ddl = format!("CREATE TABLE {under} (\n  {}\n);\n", cols.join(",\n  "));
        if under == self.name {
            for i in &self.indexes {
                ddl.push_str(i);
                ddl.push('\n');
            }
            for (_, set) in &self.sets {
                ddl.push_str(set);
                ddl.push('\n');
            }
        }
        ddl
    }
}

fn table_parts(lib: &Library, t: &Type, relaxed: bool) -> TableParts {
    let name = table(&t.name);
    let states = t
        .states
        .iter()
        .map(|(s, _)| literal(s))
        .collect::<Vec<_>>()
        .join(",");
    let mut columns: Vec<(String, String)> = [
        ("id", "id TEXT PRIMARY KEY REFERENCES of_object(id)"),
        ("state", "state TEXT NOT NULL"),
        ("version", "version INTEGER NOT NULL"),
        (
            "declaration_version",
            "declaration_version INTEGER NOT NULL",
        ),
        (
            "last_event",
            "last_event INTEGER NOT NULL REFERENCES of_event(position)",
        ),
        (
            "state_source",
            "state_source TEXT NOT NULL DEFAULT 'observed'",
        ),
    ]
    .iter()
    .map(|(n, d)| (n.to_string(), d.to_string()))
    .collect();
    // present only on a type with a superseding state (§3)
    if t.states.iter().any(|(_, s)| s.superseding) {
        columns.push((
            "superseded_by".into(),
            "superseded_by TEXT REFERENCES of_object(id) DEFERRABLE INITIALLY DEFERRED".into(),
        ));
    }
    let mut constraints = vec![format!(
        "CONSTRAINT {} CHECK (state_source IN ('observed','asserted','imported'))",
        quote(&format!("{name}_state_source"))
    )];
    if !relaxed {
        constraints.insert(
            0,
            // a type with no state of its own holds no object, which an
            // empty list said on SQLite and PostgreSQL does not take
            if states.is_empty() {
                format!(
                    "CONSTRAINT {} CHECK (0 = 1)",
                    quote(&format!("{name}_state"))
                )
            } else {
                format!(
                    "CONSTRAINT {} CHECK (state IN ({states}))",
                    quote(&format!("{name}_state"))
                )
            },
        );
    }
    let mut sets = Vec::new();
    let mut indexes = vec![
        format!(
            "CREATE INDEX {} ON {name} (state);",
            quote(&format!("{name}_state_ix"))
        ),
        // the objects whose state an assertion last set, which
        // `exceptions(type)` reads by (§3.2)
        format!(
            "CREATE INDEX {} ON {name} (state_source);",
            quote(&format!("{name}_asserted_ix"))
        ),
    ];
    // the built-in label kind, read by its name and the state its subject
    // was in (§6)
    if t.name == crate::model::LABEL {
        indexes.push(format!(
            "CREATE INDEX {} ON {name} (name, subject_state);",
            quote(&format!("{name}_by_name"))
        ));
    }
    for (n, a) in &t.attributes {
        if a.derived_end() {
            continue;
        }
        if a.many {
            let target = match &a.declared {
                Declared::Reference(target) if lib.types.contains_key(target) => format!(
                    " REFERENCES {}(id) DEFERRABLE INITIALLY DEFERRED",
                    referenced(lib, target)
                ),
                _ => String::new(),
            };
            let set = format!("{name}__{n}");
            sets.push((
                set.clone(),
                format!(
                    "CREATE TABLE IF NOT EXISTS {} (object_id TEXT NOT NULL REFERENCES {name}(id), ordinal INTEGER NOT NULL, \
                     value {} NOT NULL{target}, PRIMARY KEY (object_id, ordinal));",
                    quote(&set),
                    sql_type(&a.declared)
                ),
            ));
            continue;
        }
        let col = column(n, a);
        let required = !a.optional && a.default.is_none() && base(&a.declared) != "counter";
        // a value: whether it is held, and a column for each field, a
        // required field held wherever the value is (ADR-0254 decision 6)
        if matches!(a.declared, Declared::Value(_)) {
            let mut def = format!("{} INTEGER", quote(&col));
            if required && !relaxed {
                def.push_str(" NOT NULL");
            }
            columns.push((col.clone(), def));
            for (f, fa) in value_fields(lib, a) {
                let fc = field_column(n, f);
                columns.push((
                    fc.clone(),
                    format!("{} {}", quote(&fc), sql_type(&fa.declared)),
                ));
                if relaxed {
                    continue;
                }
                if !fa.optional {
                    constraints.push(format!(
                        "CONSTRAINT {} CHECK ({} IS NULL OR {} IS NOT NULL)",
                        quote(&format!("{name}_{fc}_held")),
                        quote(&col),
                        quote(&fc)
                    ));
                }
                if let Declared::Scalar(e) = &fa.declared
                    && let Some(members) = lib.enumerations.get(e)
                {
                    let ms = members
                        .iter()
                        .map(|m| literal(m))
                        .collect::<Vec<_>>()
                        .join(",");
                    constraints.push(format!(
                        "CONSTRAINT {} CHECK ({} IS NULL OR {} IN ({ms}))",
                        quote(&format!("{name}_{fc}")),
                        quote(&fc),
                        quote(&fc)
                    ));
                }
            }
            continue;
        }
        let mut def = format!("{} {}", quote(&col), sql_type(&a.declared));
        if base(&a.declared) == "counter" {
            def.push_str(" NOT NULL DEFAULT 0");
        } else if required && !relaxed {
            def.push_str(" NOT NULL");
        }
        match &a.declared {
            Declared::Reference(target)
                if lib.types.contains_key(target) || target == crate::model::ANY_TYPE =>
            {
                def.push_str(&format!(
                    " REFERENCES {}(id) DEFERRABLE INITIALLY DEFERRED",
                    referenced(lib, target)
                ));
                indexes.push(format!(
                    "CREATE INDEX {} ON {name} ({});",
                    quote(&format!("{name}_{col}_ix")),
                    quote(&col)
                ));
            }
            Declared::Scalar(e) => {
                if let Some(members) = lib.enumerations.get(e)
                    && !relaxed
                {
                    let ms = members
                        .iter()
                        .map(|m| literal(m))
                        .collect::<Vec<_>>()
                        .join(",");
                    constraints.push(format!(
                        "CONSTRAINT {} CHECK ({} IS NULL OR {} IN ({ms}))",
                        quote(&format!("{name}_{n}")),
                        quote(&col),
                        quote(&col)
                    ));
                }
            }
            Declared::Reference(_) | Declared::Value(_) | Declared::Entries(_) => {}
        }
        columns.push((col, def));
    }
    indexes.extend(attribute_indexes(lib, t));
    // each uniqueness's key, which the uniqueness reads by: an index and
    // not a constraint, which an admitted conflict would refuse (ADR-0165);
    // a reference's key is its column, indexed above as a stored end
    for (n, a) in &t.attributes {
        if a.many {
            continue;
        }
        let unique = crate::request::effective_unique(lib, a);
        let Some((attrs, _)) = crate::request::unique_key(n, a, &unique) else {
            continue;
        };
        let Some(cols) = attrs
            .iter()
            .map(|k| {
                t.attribute(k)
                    .filter(|s| !s.many)
                    .map(|s| quote(&column(k, s)))
            })
            .collect::<Option<Vec<String>>>()
        else {
            continue;
        };
        if cols.len() == 1 && matches!(a.declared, Declared::Reference(_)) {
            continue;
        }
        indexes.push(format!(
            "CREATE INDEX {} ON {name} ({});",
            quote(&format!("{name}_{n}_key_ix")),
            cols.join(", ")
        ));
    }
    TableParts {
        name,
        columns,
        constraints,
        sets,
        indexes,
    }
}

/// The index on each attribute a query may filter on, `indexed`, and on each
/// external identifier, which every import, publish and `lookup` reads by
/// value, where a reference's or a single-attribute key's index does not
/// already serve it (`storage-schema.md` §10). [`Store::open`] makes one a
/// store lacks, as a store an earlier core made lacks them (D593, D606).
fn attribute_indexes(lib: &Library, t: &Type) -> Vec<String> {
    let name = table(&t.name);
    // an observation kind's and the labels' last event, which their export
    // pages by, never the whole log and every record (the audit's cost B12)
    let paged = (t.observation_on.is_some() || t.name == crate::model::LABEL).then(|| {
        format!(
            "CREATE INDEX IF NOT EXISTS {} ON {name} (last_event);",
            quote(&format!("{name}_last_event_ix"))
        )
    });
    t.attributes
        .iter()
        .filter(|(n, a)| {
            (a.indexed || a.external.is_some())
                && !a.many
                && !a.derived_end()
                && !matches!(a.declared, Declared::Reference(_))
                && !crate::request::unique_key(n, a, &crate::request::effective_unique(lib, a))
                    .is_some_and(|(key, _)| key == [n.to_string()])
        })
        .map(|(n, a)| {
            let col = column(n, a);
            format!(
                "CREATE INDEX IF NOT EXISTS {} ON {name} ({});",
                quote(&format!("{name}_{col}_ix")),
                quote(&col)
            )
        })
        .chain(
            // an actor's identity folded, which every check of an identity
            // and every request naming one by another case reads by, never a
            // scan of every actor (seventh production review PUBLISH-SLOW,
            // ADR-0194 decision 1)
            t.actor_identity()
                .and_then(|(n, _)| t.attribute(n).map(|a| (n, a)))
                .filter(|(_, a)| !a.many && !a.derived_end())
                .map(|(n, a)| {
                    let col = column(n, a);
                    format!(
                        "CREATE INDEX IF NOT EXISTS {} ON {name} (lower({}));",
                        quote(&format!("{name}_{col}_fold_ix")),
                        quote(&col)
                    )
                }),
        )
        .chain(paged)
        .chain(
            // a proposal's target and state, which an erasure reads the
            // pending proposals on the erased object by, as
            // `storage-schema.md` §6 gives the index, never a scan of every
            // proposal under the writer (found building ADR-0191 decision 5)
            (t.name == crate::model::PROPOSAL).then(|| {
                format!(
                    "CREATE INDEX IF NOT EXISTS {} ON {name} (target, state);",
                    quote(&format!("{name}_target_ix"))
                )
            }),
        )
        .chain(
            // the successor's column, which a group erasure reads each
            // member's predecessors by, never every superseding type whole
            // for each member (fifth production review, ADR-0191 decision 5)
            t.states.iter().any(|(_, s)| s.superseding).then(|| {
                format!(
                    "CREATE INDEX IF NOT EXISTS {} ON {name} (superseded_by);",
                    quote(&format!("{name}_superseded_by_ix"))
                )
            }),
        )
        .collect()
}

/// A span a publish opens on a member it newly tracks, holding its current
/// value, marked migrated (ADR-0146).
fn opened(
    o: &Object,
    dimension: &str,
    position: i64,
    now: i64,
    who: &crate::eval::Who,
    version: i64,
) -> Span {
    Span {
        value: if dimension == "state" {
            Value::State {
                type_: o.type_.clone(),
                name: o.state.clone(),
            }
        } else {
            o.attr(dimension)
        },
        entered_position: position,
        left_position: None,
        entered_at: now,
        left_at: None,
        entered_by: Some(who.id.as_str().into()),
        entered_by_kind: who.kind.as_str().into(),
        migrated: true,
        declaration_version: version,
        legacy: false,
        corrected_by: None,
    }
}

/// An event a publish records on an object: its spans for what changed,
/// marked migrated, its version, and the event (`publish-and-import.md` §3).
#[allow(clippy::too_many_arguments)]
fn event_of(
    o: &mut Object,
    before: Option<&Vec<(String, Value)>>,
    from_state: Option<String>,
    transition: &str,
    position: i64,
    now: i64,
    who: &crate::eval::Who,
    source: &str,
    declaration_version: i64,
    opened_under: i64,
    payload: serde_json::Value,
) -> Stored<Event> {
    if let Some(before) = before {
        for (d, was) in before {
            let v = if d == "state" {
                Value::State {
                    type_: o.type_.clone(),
                    name: o.state.clone(),
                }
            } else {
                o.attr(d)
            };
            if *was == v {
                continue;
            }
            let spans = o.parts_mut()?.spans.entry(d.as_str().into()).or_default();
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
                migrated: source == "migrated",
                declaration_version: opened_under,
                legacy: false,
                corrected_by: None,
            });
        }
    }
    o.version += 1;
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
        source: source.to_string(),
        actor_id: who.id.clone(),
        actor_kind: who.kind.clone(),
        principal: who.principal.clone(),
        cause: None,
        declaration_version,
        recorded_at: now,
        occurred_at: Some(now),
        imported: false,
        payload,
        reads: serde_json::json!({}),
        context: None,
    })
}

/// The name a column, an interval's dimension or a set's table held before a
/// type change set it aside, and the version that declared it so.
fn set_aside(c: &str) -> (String, Option<i64>) {
    match c.rsplit_once("__v") {
        Some((base, v)) => match v.parse::<i64>() {
            Ok(v) => (base.to_string(), Some(v)),
            Err(_) => (c.to_string(), None),
        },
        None => (c.to_string(), None),
    }
}

/// The columns of a type's table its version declares none of, which an
/// earlier one's dropped or set-aside attributes keep (§10).
fn kept_columns(tx: &Connection, lib: &Library, t: &Type) -> Stored<Vec<String>> {
    let own = table_parts(lib, t, false).columns;
    let mut info = tx.prepare(&format!("PRAGMA table_info({})", quote(&table(&t.name))))?;
    let rows = info.query_map([], |r| r.get::<_, String>(1))?;
    let mut kept = Vec::new();
    for row in rows {
        let c = row?;
        if !own.iter().any(|(n, _)| *n == c) {
            kept.push(c);
        }
    }
    Ok(kept)
}

/// The tables of a type's sets its version declares none of, each with the
/// set's name and the version it was set aside from.
fn kept_tables(tx: &Connection, t: &Type) -> Stored<Vec<(String, String, Option<i64>)>> {
    let name = table(&t.name);
    let mut q = tx.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE ?1 ESCAPE '\\'",
    )?;
    let pattern = format!("{}\\_\\_%", name.replace('_', "\\_"));
    let rows = q.query_map([pattern], |r| r.get::<_, String>(0))?;
    let prefix = format!("{name}__");
    let mut kept = Vec::new();
    for row in rows {
        let side = row?;
        let Some(rest) = side.strip_prefix(&prefix) else {
            continue;
        };
        let (attribute, version) = set_aside(rest);
        if version.is_some() || t.attribute(&attribute).is_none() {
            kept.push((side, attribute, version));
        }
    }
    Ok(kept)
}

/// Whether a column holds an attribute, one of its value's fields among them.
fn holds_column(name: &str, a: &Attribute, col: &str) -> bool {
    column(name, a) == col
        || name == col
        || matches!(a.declared, Declared::Value(_)) && col.starts_with(&field_column(name, ""))
}

/// A scalar of the wire as a column of text holds it.
fn text_of(v: &serde_json::Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// The dimensions of an object's intervals a type change set aside.
const ASIDE_DIMENSIONS: &str = "SELECT DISTINCT dimension FROM of_interval \
     WHERE object_id = ?1 AND dimension LIKE '%\\_\\_v%' ESCAPE '\\'";

/// What the store keeps of a value beside its object's attributes, cleared
/// with it (§9 steps 9 and 12): the intervals it opened, and the columns and
/// the sets' tables a version dropped or set aside while they held it.
fn redact_kept(tx: &Connection, lib: &Library, k: &crate::request::Kept) -> Stored<()> {
    use crate::request::Kept;
    match k {
        Kept::Intervals {
            id,
            names,
            entered,
            value,
        } => {
            let mut dims: Vec<String> = names.iter().cloned().collect();
            // and those set aside under any of them
            let mut q = tx.prepare(ASIDE_DIMENSIONS)?;
            for row in q.query_map([id], |r| r.get::<_, String>(0))? {
                let d = row?;
                if names.contains(&set_aside(&d).0) {
                    dims.push(d);
                }
            }
            let clear = "UPDATE of_interval SET value = NULL \
                         WHERE object_id = ?1 AND dimension = ?2 AND entered_position = ?3";
            for at in entered {
                for d in &dims {
                    match value {
                        None => tx.execute(clear, params![id, d, at])?,
                        Some(v) => tx.execute(
                            &format!("{clear} AND value = ?4"),
                            params![id, d, at, text_of(v)],
                        )?,
                    };
                }
            }
        }
        Kept::Column {
            id,
            type_,
            name,
            aside,
            elements,
        } => {
            let Some(t) = lib.type_(type_) else {
                return Ok(());
            };
            let Some(elements) = elements else {
                for c in kept_columns(tx, lib, t)? {
                    let (base, version) = set_aside(&c);
                    let of = base == *name
                        || base == format!("{name}_id")
                        || base.starts_with(&field_column(name, ""));
                    if of && version == *aside {
                        let set = format!(
                            "UPDATE {} SET {} = NULL WHERE id = ?1",
                            table(&t.name),
                            quote(&c)
                        );
                        tx.execute(&set, [id])?;
                    }
                }
                return Ok(());
            };
            for (side, _, _) in kept_tables(tx, t)?
                .iter()
                .filter(|(_, set, version)| set == name && version == aside)
            {
                for x in elements {
                    tx.execute(
                        &format!(
                            "DELETE FROM {} WHERE object_id = ?1 AND value = ?2",
                            quote(side)
                        ),
                        params![id, to_sql(x)?],
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// What a version kept for history on an erased object, cleared where it
/// was personal under the version it belongs to (ADR-0146 decision 2,
/// `storage-schema.md` §10): a column a later version dropped, kept under
/// its own name, and one a type change set aside as `<column>__v<n>`; the
/// intervals set aside with it as `<attribute>__v<n>`; and a personal set's
/// side table, dropped or set aside. Personal under a version means as its
/// library declares the attribute; a dropped column was personal where any
/// earlier version declaring it marked it so.
fn clear_kept(
    tx: &Connection,
    lib: &Library,
    earlier: &BTreeMap<i64, Library>,
    o: &Object,
) -> Stored<()> {
    let Some(t) = lib.type_(&o.type_) else {
        return Ok(());
    };
    let name = table(&t.name);
    // the attribute a column held under a version, and whether it was
    // personal there; under any earlier version where none is named
    let personal = |col: &str, version: Option<i64>| -> bool {
        let under = |l: &Library| {
            l.type_(&t.name).is_some_and(|lt| {
                lt.attributes
                    .iter()
                    .any(|(n, a)| a.personal && holds_column(n, a, col))
            })
        };
        match version {
            Some(v) if v == lib.version => under(lib),
            Some(v) => earlier.get(&v).is_some_and(under),
            None => earlier.values().any(under),
        }
    };
    for c in kept_columns(tx, lib, t)? {
        let (base, version) = set_aside(&c);
        if personal(&base, version) {
            tx.execute(
                &format!("UPDATE {name} SET {} = NULL WHERE id = ?1", quote(&c)),
                [&o.id],
            )?;
        }
    }
    // the intervals set aside with a type change
    let mut dims = Vec::new();
    {
        let mut q = tx.prepare(ASIDE_DIMENSIONS)?;
        let rows = q.query_map([&o.id], |r| r.get::<_, String>(0))?;
        for row in rows {
            dims.push(row?);
        }
    }
    for d in dims {
        let (base, version) = set_aside(&d);
        if version.is_some() && personal(&base, version) {
            tx.execute(
                "UPDATE of_interval SET value = NULL WHERE object_id = ?1 AND dimension = ?2",
                params![o.id, d],
            )?;
        }
    }
    // a personal set's side table, dropped or set aside
    for (side, attribute, version) in kept_tables(tx, t)? {
        if personal(&attribute, version) {
            tx.execute(
                &format!("DELETE FROM {} WHERE object_id = ?1", quote(&side)),
                [&o.id],
            )?;
        }
    }
    Ok(())
}

/// An erased object's legacy entries, each left with the fields its kind
/// keeps, every other replaced by absence (`storage-schema.md` §9 step 6).
/// An erased object a publish redacts: the object as it migrated, each
/// newly personal attribute's name now and before, and the type it was.
type Redaction = (Object, Vec<(String, String)>, String);

/// What a publish's redaction reaches on another object: the names it
/// redacts there, each copy an attribute of it holds, with the event that
/// wrote it, and each set of it, with the elements that flowed into it.
type Reached = (
    BTreeSet<String>,
    Vec<(String, i64)>,
    Vec<(String, Vec<serde_json::Value>)>,
);

/// Whether the change marks personal anything the installed version did
/// not: an attribute of a type, or an input of a transition by its own rules
/// (`publish-and-import.md` §1, ADR-0299).
fn marks_newly(old: &Library, new: &Library) -> bool {
    new.types.iter().any(|(tn, t)| {
        let ot = old.type_(tn);
        t.attributes.iter().any(|(n, a)| {
            a.personal
                && !ot
                    .and_then(|ot| ot.attribute(n))
                    .is_some_and(|oa| oa.personal)
        }) || t
            .transitions
            .iter()
            .any(|(xn, _)| !newly_personal_inputs(ot, t, xn).is_empty())
    })
}

/// The inputs of a type's transition the change newly marks personal:
/// personal by the transition under the new version, marked so or written
/// into a personal attribute of its own, and not under the installed one
/// (`publish-and-import.md` §1, ADR-0299).
fn newly_personal_inputs(old_t: Option<&Type>, t: &Type, xn: &str) -> BTreeSet<String> {
    let Some(x) = t.transition(xn) else {
        return BTreeSet::new();
    };
    let was = old_t.and_then(|ot| ot.transition(xn).map(|ox| (ot, ox)));
    x.required_inputs
        .iter()
        .chain(&x.optional_inputs)
        .chain(x.inputs.iter().map(|(n, _)| n))
        .filter(|n| crate::request::personal_by_own(t, x, n))
        .filter(|n| !was.is_some_and(|(ot, ox)| crate::request::personal_by_own(ot, ox, n)))
        .cloned()
        .collect()
}

fn redact_legacy(tx: &Connection, id: &str) -> Stored<()> {
    let rows: Vec<(i64, String, String)> = {
        let mut q =
            tx.prepare("SELECT ordinal, payload, kept FROM of_legacy_entry WHERE object_id = ?1")?;
        let rows = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (ordinal, payload, kept) in rows {
        // a damaged entry stops the erasure, rather than being overwritten
        // with what a default would keep
        let damaged = |column: &str| {
            StoreError(format!(
                "{id}'s legacy entry {ordinal}'s {column}, which does not decode"
            ))
        };
        let entry = crate::world::LegacyEntry {
            ordinal,
            kind: String::new(),
            occurred_at: 0,
            payload: serde_json::from_str(&payload).map_err(|_| damaged("payload"))?,
            kept: serde_json::from_str(&kept).map_err(|_| damaged("kept"))?,
        };
        tx.execute(
            "UPDATE of_legacy_entry SET payload = ?3 WHERE object_id = ?1 AND ordinal = ?2",
            params![
                id,
                ordinal,
                serde_json::Value::Object(entry.redacted()).to_string()
            ],
        )?;
    }
    Ok(())
}

/// The attempt log, in the order written, which a world reads where an
/// operation reads it (ADR-0162 step 1).
pub(crate) fn read_attempts(conn: &Connection) -> crate::db::Result<Vec<Attempt>> {
    let mut attempts = conn.prepare(
        "SELECT at, actor_id, actor_kind, type, object_id, transition, verdict, clause, remedy, unknown, enforced, \
         flagged, applied_position, request_values, declaration_version, actor_principal, reads, consulted, txn, call, context, \
         proposal, batch_index FROM of_attempt ORDER BY id",
    )?;
    let rows = attempts.query_map([], attempt_row)?;
    rows.collect()
}

/// The attempts where a clause on one of their indexed columns holds, in the
/// order written (ADR-0205 decision 12).
pub(crate) fn read_attempts_where(
    conn: &Connection,
    clause: &str,
    value: &dyn crate::db::ToSql,
) -> crate::db::Result<Vec<Attempt>> {
    let mut attempts = conn.prepare(&format!(
        "SELECT at, actor_id, actor_kind, type, object_id, transition, verdict, clause, remedy, unknown, enforced, \
         flagged, applied_position, request_values, declaration_version, actor_principal, reads, consulted, txn, call, context, \
         proposal, batch_index FROM of_attempt WHERE {clause} ORDER BY id"
    ))?;
    let rows = attempts.query_map([value], attempt_row)?;
    rows.collect()
}

/// The ids of a type's objects whose last event is past `after`, with it,
/// in that order, at most `limit`, by the index on it; and, for the labels,
/// only those whose subject is of the types given (the audit's cost B12).
pub(crate) fn read_ids_after(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    subjects: Option<&[String]>,
    after: i64,
    limit: usize,
) -> Stored<Vec<(String, i64)>> {
    let name = table(type_);
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let rows: Vec<(String, i64)> = match subjects {
        None => {
            let mut q = conn.prepare(&format!(
                "SELECT id, last_event FROM {name} WHERE last_event > ?1 ORDER BY last_event LIMIT ?2"
            ))?;
            q.query_map(params![after, limit], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<crate::db::Result<_>>()?
        }
        Some(types) => {
            let subject = lib
                .type_(type_)
                .and_then(|t| t.attribute("subject").map(|a| column("subject", a)))
                .ok_or_else(|| StoreError(format!("{type_} has no subject")))?;
            let marks: Vec<String> = (0..types.len()).map(|n| format!("?{}", n + 3)).collect();
            let mut binds: Vec<Sql> = vec![Sql::Integer(after), Sql::Integer(limit)];
            binds.extend(types.iter().map(|t| Sql::Text(t.clone())));
            let mut q = conn.prepare(&format!(
                "SELECT l.id, l.last_event FROM {name} l JOIN of_object o ON o.id = l.{} \
                 WHERE l.last_event > ?1 AND o.type IN ({}) ORDER BY l.last_event LIMIT ?2",
                quote(&subject),
                marks.join(", ")
            ))?;
            q.query_map(crate::db::params_from_iter(&binds), |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<crate::db::Result<_>>()?
        }
    };
    Ok(rows)
}

/// The declaration version an object's last event was recorded under, by
/// the object's index; none where it has no event.
pub(crate) fn read_last_version(conn: &Connection, id: &str) -> crate::db::Result<Option<i64>> {
    conn.query_row(
        "SELECT declaration_version FROM of_event WHERE object_id = ?1 ORDER BY object_seq DESC LIMIT 1",
        params![id],
        |r| r.get(0),
    )
    .optional()
}

/// The attempts on objects of the types given after a place in the order
/// written, `(txn, id)`, and in a transaction at most `upto`: at most `limit`,
/// each with its id, read by the transaction's index, never the whole
/// attempt log (eleventh production review).
pub(crate) fn read_attempts_after(
    conn: &Connection,
    types: &[String],
    after: (i64, i64),
    upto: i64,
    limit: usize,
) -> crate::db::Result<Vec<(i64, Attempt)>> {
    let marks: Vec<String> = (0..types.len()).map(|n| format!("?{}", n + 5)).collect();
    let mut binds: Vec<Sql> = vec![
        Sql::Integer(after.0),
        Sql::Integer(after.1),
        Sql::Integer(upto),
        Sql::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
    ];
    binds.extend(types.iter().map(|t| Sql::Text(t.clone())));
    let mut attempts = conn.prepare(&format!(
        "SELECT at, actor_id, actor_kind, type, object_id, transition, verdict, clause, remedy, unknown, enforced, \
         flagged, applied_position, request_values, declaration_version, actor_principal, reads, consulted, txn, call, context, \
         proposal, batch_index, id FROM of_attempt \
         WHERE (txn > ?1 OR (txn = ?1 AND id > ?2)) AND txn <= ?3 AND type IN ({}) \
         ORDER BY txn, id LIMIT ?4",
        marks.join(", ")
    ))?;
    let rows = attempts.query_map(crate::db::params_from_iter(binds), |r| {
        Ok((r.get::<_, i64>(23)?, attempt_row(r)?))
    })?;
    rows.collect()
}

/// The pruned attempt rows' daily counts, as rows of the `attempt_counts`
/// source, which a world reads where an operation reads them.
pub(crate) fn read_rollup(
    conn: &Connection,
) -> crate::db::Result<Vec<(BTreeMap<String, Value>, i64)>> {
    let mut rolled = conn.prepare(
        "SELECT day, object_id, verdict, type, transition, clause, remedy, actor_kind, enforced, flagged, \
         declaration_version, count FROM of_attempt_rollup",
    )?;
    let rows = rolled.query_map([], |r| {
        let text = |i: usize| -> crate::db::Result<Value> {
            let t: String = r.get(i)?;
            Ok(if t.is_empty() {
                Value::Absent
            } else {
                Value::Text(t)
            })
        };
        let day: String = r.get(0)?;
        let object: String = r.get(1)?;
        let mut f = BTreeMap::new();
        f.insert(
            "day".to_string(),
            crate::value::parse_timestamp(&format!("{day}T00:00:00Z"))
                .map_or(Value::Absent, |t| Value::Date(t.div_euclid(86_400))),
        );
        f.insert(
            "object".to_string(),
            if object.is_empty() {
                Value::Absent
            } else {
                Value::Object(object)
            },
        );
        f.insert("verdict".to_string(), text(2)?);
        f.insert("type".to_string(), text(3)?);
        f.insert("transition".to_string(), text(4)?);
        f.insert("clause".to_string(), text(5)?);
        f.insert("remedy".to_string(), text(6)?);
        f.insert("actor_kind".to_string(), text(7)?);
        f.insert(
            "enforced".to_string(),
            Value::Bool(r.get::<_, i64>(8)? != 0),
        );
        f.insert("flagged".to_string(), Value::Bool(r.get::<_, i64>(9)? != 0));
        f.insert("declaration_version".to_string(), Value::Int(r.get(10)?));
        Ok((f, r.get::<_, i64>(11)?))
    })?;
    rows.collect()
}

/// What a key an actor applied recorded: the digest of the request it
/// applied and the verdict it was given, which a retry replays; none for a
/// key it has not applied (`storage-schema.md` §6, `of_idempotency`).
pub(crate) fn read_idempotency(
    conn: &Connection,
    actor: &str,
    key: &str,
) -> Result<Option<(String, serde_json::Value)>, StoreError> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT request_digest, verdict FROM of_idempotency WHERE actor_id = ?1 AND key = ?2",
            params![actor, key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            e if e.is_no_rows() => Ok(None),
            other => Err(other),
        })?;
    let Some((digest, verdict)) = row else {
        return Ok(None);
    };
    let verdict = serde_json::from_str(&verdict)
        .map_err(|e| StoreError(format!("{actor}'s key {key}'s verdict: {e}")))?;
    Ok(Some((digest, verdict)))
}

/// An object's row as its type's table holds it: its state, version, state
/// source, successor where its type supersedes, and its scalar columns.
type RowFields = (String, i64, String, Option<String>, Vec<Sql>);

/// The events after a position, in position order, at most `limit`, of the
/// objects of the types given where some are: a page of the log read from a
/// cursor by its key, never the log whole (fourth production review FEED).
pub(crate) fn read_log_after(
    conn: &Connection,
    after: i64,
    types: Option<&[String]>,
    entering: Option<&[String]>,
    limit: usize,
) -> crate::db::Result<Vec<Event>> {
    // no state entered, no event
    if entering.is_some_and(<[String]>::is_empty) {
        return Ok(Vec::new());
    }
    let mut binds: Vec<Sql> = vec![Sql::Integer(after)];
    let mut sql = EVENT_SELECT.to_string();
    match types {
        Some(types) => {
            let marks: Vec<String> = types
                .iter()
                .map(|t| {
                    binds.push(Sql::Text(t.clone()));
                    format!("?{}", binds.len())
                })
                .collect();
            sql.push_str(&format!(
                " JOIN of_object o ON o.id = of_event.object_id WHERE of_event.position > ?1 AND o.type IN ({})",
                marks.join(", ")
            ));
        }
        None => sql.push_str(" WHERE of_event.position > ?1"),
    }
    // only the events entering one of the states given, which a metric over
    // the transitions that complete their objects reads (ADR-0205 decision 13)
    if let Some(states) = entering {
        let marks: Vec<String> = states
            .iter()
            .map(|s| {
                binds.push(Sql::Text(s.clone()));
                format!("?{}", binds.len())
            })
            .collect();
        sql.push_str(&format!(" AND of_event.to_state IN ({})", marks.join(", ")));
    }
    binds.push(Sql::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
    sql.push_str(&format!(
        " ORDER BY of_event.position LIMIT ?{}",
        binds.len()
    ));
    let mut page = conn.prepare(&sql)?;
    let rows = page.query_map(crate::db::params_from_iter(binds), event_row)?;
    rows.collect()
}

/// An event's head: what a subscription's filter reads of it, and when it
/// was recorded, without its payload, so choosing a page reads no event
/// whole that the page does not hold (tenth production review).
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub position: i64,
    pub transition: String,
    pub changes_state: bool,
    pub recorded_at: i64,
}

impl Head {
    pub fn of(e: &Event) -> Head {
        Head {
            position: e.position,
            transition: e.transition.clone(),
            changes_state: e.changes_state,
            recorded_at: e.recorded_at,
        }
    }
}

/// The heads of the events after a position, of objects of the types
/// given or of any, in position order, at most `limit`.
pub(crate) fn read_log_heads_after(
    conn: &Connection,
    after: i64,
    types: Option<&[String]>,
    limit: usize,
) -> crate::db::Result<Vec<Head>> {
    let mut binds: Vec<Sql> = vec![Sql::Integer(after)];
    let mut sql = "SELECT of_event.position, of_event.transition, of_event.changes_state, of_event.recorded_at FROM of_event".to_string();
    match types {
        Some(types) => {
            let marks: Vec<String> = types
                .iter()
                .map(|t| {
                    binds.push(Sql::Text(t.clone()));
                    format!("?{}", binds.len())
                })
                .collect();
            sql.push_str(&format!(
                " JOIN of_object o ON o.id = of_event.object_id WHERE of_event.position > ?1 AND o.type IN ({})",
                marks.join(", ")
            ));
        }
        None => sql.push_str(" WHERE of_event.position > ?1"),
    }
    binds.push(Sql::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
    sql.push_str(&format!(
        " ORDER BY of_event.position LIMIT ?{}",
        binds.len()
    ));
    let mut page = conn.prepare(&sql)?;
    let rows = page.query_map(crate::db::params_from_iter(binds), |r| {
        let position: i64 = r.get(0)?;
        let recorded: String = r.get(3)?;
        Ok(Head {
            position,
            transition: r.get(1)?,
            changes_state: r.get::<_, i64>(2)? != 0,
            recorded_at: time_column(3, &recorded, &format!("event {position}'s recorded_at"))?,
        })
    })?;
    rows.collect()
}

/// A guard's consulted keys holding an identity, masked as one written
/// since the argument was masked is: `crm.known((personal))`, in the events
/// and attempts of every type with a condition, the only ones a guard
/// consults for (the audit's personal data S19, S20).
fn masked_consulted(tx: &Connection, lib: &Library, identity: &str) -> Stored<()> {
    let folded = identity.to_ascii_lowercase();
    let mask = |text: &str| -> String {
        let lower = text.to_ascii_lowercase();
        let mut out = String::new();
        let mut at = 0;
        while let Some(i) = lower[at..].find(&folded) {
            out.push_str(&text[at..at + i]);
            out.push_str(crate::eval::PERSONAL);
            at += i + folded.len();
        }
        out.push_str(&text[at..]);
        out
    };
    // each consulted record is an object by guard, of `values` keyed by
    // the reference consulted
    let masked = |c: &serde_json::Value| -> serde_json::Value {
        let mut c = c.clone();
        if let Some(guards) = c.as_object_mut() {
            for g in guards.values_mut() {
                if let Some(values) = g.get_mut("values").and_then(|v| v.as_object_mut()) {
                    *values = std::mem::take(values)
                        .into_iter()
                        .map(|(k, v)| (mask(&k), v))
                        .collect();
                }
            }
        }
        c
    };
    for t in lib.types.values().filter(|t| !t.conditions.is_empty()) {
        let rows: Vec<(i64, String)> = {
            let mut q = tx.prepare(&format!(
                "SELECT position, payload FROM of_event WHERE object_id IN (SELECT id FROM {}) \
                 AND instr(lower(json_extract(payload, '$.consulted')), ?1) > 0",
                table(&t.name)
            ))?;
            q.query_map([&folded], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<crate::db::Result<_>>()?
        };
        for (position, payload) in rows {
            let mut p: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            if let Some(c) = p.get("consulted") {
                p["consulted"] = masked(c);
                tx.execute(
                    "UPDATE of_event SET payload = ?2 WHERE position = ?1",
                    params![position, p.to_string()],
                )?;
            }
        }
        let rows: Vec<(i64, String)> = {
            let mut q = tx.prepare(
                "SELECT id, consulted FROM of_attempt WHERE type = ?2 AND instr(lower(consulted), ?1) > 0",
            )?;
            q.query_map(params![&folded, &t.name], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<crate::db::Result<_>>()?
        };
        for (row, consulted) in rows {
            let c: serde_json::Value = serde_json::from_str(&consulted).unwrap_or_default();
            tx.execute(
                "UPDATE of_attempt SET consulted = ?2 WHERE id = ?1",
                params![row, masked(&c).to_string()],
            )?;
        }
    }
    Ok(())
}

/// The digest an idempotency record holds once an erasure redacted what its
/// request sent, where its digest was made before personal values were
/// masked in it: the key replays its verdict whatever is sent under it
/// (fourth production review A-5).
pub const ERASED_DIGEST: &str = "erased";

/// How a digest made with its personal values masked begins, which an
/// erasure leaves as it is: it holds nothing erased, and a different request
/// under its key is still refused (fourteenth production review N2,
/// ADR-0201).
pub const MASKED_DIGEST: &str = "sha256-masked:";

/// A counter's value: the last position, transaction or object number
/// the store has handed out.
pub(crate) fn read_counter(conn: &Connection, name: &str) -> crate::db::Result<i64> {
    conn.query_row(
        "SELECT value FROM of_counter WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )
}

/// The log's last position, 0 for an empty log.
pub(crate) fn read_last_position(conn: &Connection) -> crate::db::Result<i64> {
    conn.query_row("SELECT COALESCE(MAX(position), 0) FROM of_event", [], |r| {
        r.get(0)
    })
}

/// A connection that only looks at a store's file, carrying no write-ahead
/// log into the file as it closes, so a start that refuses a store leaves
/// the file and its log as they were, since a plain connection's close
/// would write another state's log into a restored copy (fourth production
/// review A-16, fifth production review).
pub(crate) fn looking(path: &std::path::Path) -> Stored<Connection> {
    let conn = Connection::open_with_flags(path, crate::db::OpenFlags::READ_WRITE.one_thread())?;
    conn.keep_log_on_close()?;
    Ok(conn)
}

/// The events a clause over one value selects, in position order: an
/// event by its position, an object's own, or those one caused, each by
/// the log's indexes (fourth production review).
pub(crate) fn read_events(
    conn: &Connection,
    clause: &str,
    value: &dyn crate::db::ToSql,
) -> crate::db::Result<Vec<Event>> {
    let mut read = conn.prepare(&format!("{EVENT_SELECT} WHERE {clause} ORDER BY position"))?;
    let rows = read.query_map([value], event_row)?;
    rows.collect()
}

/// An object's first event's position, by the index on its events.
pub(crate) fn read_first_position(conn: &Connection, id: &str) -> crate::db::Result<Option<i64>> {
    conn.query_row(
        "SELECT MIN(position) FROM of_event WHERE object_id = ?1",
        params![id],
        |r| r.get(0),
    )
}

/// The log the store holds, in position order, which a world reads where an
/// operation reads it (ADR-0162 step 1).
pub(crate) fn read_log(conn: &Connection) -> crate::db::Result<Vec<Event>> {
    let mut log = conn.prepare(&format!("{EVENT_SELECT} ORDER BY position"))?;
    let rows = log.query_map([], event_row)?;
    rows.collect()
}

/// The spans of the interval index a write touched, inserted or brought up
/// to date, in a few statements of many rows, not a statement each, which on
/// PostgreSQL would be a round trip each through the one writer (Gate P on
/// PostgreSQL, ADR-0213). A span touched twice keeps the last, as one
/// statement each would leave it; PostgreSQL refuses a statement that
/// brings one row up to date twice.
fn upsert_spans(tx: &Connection, spans: &[(&str, &str, &Span)]) -> Stored<()> {
    let mut last: BTreeMap<(&str, &str, i64, i64), &Span> = BTreeMap::new();
    for (id, dimension, sp) in spans {
        last.insert((id, dimension, sp.entered_position, sp.entered_at), sp);
    }
    let rows: Vec<_> = last.into_iter().collect();
    for chunk in rows.chunks(SPAN_ROWS) {
        let mut binds: Vec<Sql> = Vec::with_capacity(chunk.len() * 13);
        let mut tuples = Vec::with_capacity(chunk.len());
        for ((id, dimension, _, _), sp) in chunk {
            let at = binds.len();
            tuples.push(format!(
                "({})",
                (1..=13)
                    .map(|k| format!("?{}", at + k))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            binds.extend([
                Sql::Text((*id).to_string()),
                Sql::Text((*dimension).to_string()),
                to_sql(&sp.value)?,
                Sql::Integer(sp.entered_position),
                sp.left_position.map_or(Sql::Null, Sql::Integer),
                Sql::Text(timestamp_text(sp.entered_at)),
                sp.left_at
                    .map_or(Sql::Null, |t| Sql::Text(timestamp_text(t))),
                sp.entered_by
                    .as_deref()
                    .map_or(Sql::Null, |b| Sql::Text(b.to_string())),
                Sql::Text(sp.entered_by_kind.to_string()),
                Sql::Integer(sp.declaration_version),
                Sql::Integer(i64::from(sp.migrated)),
                Sql::Integer(i64::from(sp.legacy)),
                sp.corrected_by.map_or(Sql::Null, Sql::Integer),
            ]);
        }
        tx.execute(
            &format!(
                "INSERT INTO of_interval (object_id, dimension, value, entered_position, left_position, \
                 entered_at, left_at, entered_by, entered_by_kind, declaration_version, migrated, legacy, corrected_by) \
                 VALUES {} \
                 ON CONFLICT (object_id, dimension, entered_position, entered_at) DO UPDATE SET \
                 value = excluded.value, left_position = excluded.left_position, left_at = excluded.left_at, \
                 corrected_by = excluded.corrected_by",
                tuples.join(", ")
            ),
            crate::db::params_from_iter(binds),
        )?;
    }
    Ok(())
}

/// The write index, each object's attribute and the position of the event
/// that last wrote it, in statements of many rows, each pair's last
/// position kept, as one statement each would leave it, not a statement
/// each, which on PostgreSQL would be a round trip each through the one
/// writer (Gate P on PostgreSQL, ADR-0213).
fn write_index(tx: &Connection, written: &[(String, String, i64)]) -> Stored<()> {
    let mut index: BTreeMap<(&str, &str), i64> = BTreeMap::new();
    for (id, attribute, position) in written {
        index.insert((id.as_str(), attribute.as_str()), *position);
    }
    let index: Vec<_> = index.into_iter().collect();
    for chunk in index.chunks(SPAN_ROWS) {
        let mut binds: Vec<Sql> = Vec::with_capacity(chunk.len() * 3);
        let mut tuples = Vec::with_capacity(chunk.len());
        for ((id, attribute), position) in chunk {
            let at = binds.len();
            tuples.push(format!("(?{}, ?{}, ?{})", at + 1, at + 2, at + 3));
            binds.extend([
                Sql::Text((*id).to_string()),
                Sql::Text((*attribute).to_string()),
                Sql::Integer(*position),
            ]);
        }
        tx.execute(
            &format!(
                "INSERT INTO of_attribute_write (object_id, attribute, position) VALUES {} \
                 ON CONFLICT (object_id, attribute) DO UPDATE SET position = excluded.position",
                tuples.join(", ")
            ),
            crate::db::params_from_iter(binds),
        )?;
    }
    Ok(())
}

/// How many spans one statement writes, its thirteen values each well
/// within either backend's bound on a statement's parameters.
const SPAN_ROWS: usize = 200;

/// A table brought to a version's shape (§10): a new copy of its columns,
/// relaxed or exact, every column the old one held that the version does
/// not, a dropped attribute's and a set-aside's, kept for history, the rows
/// copied by column name, the old table dropped and the copy renamed. The
/// caller holds foreign keys off, and checks them before committing.
fn rebuild(tx: &Transaction<'_>, lib: &Library, t: &Type, relaxed: bool) -> Stored<()> {
    let parts = table_parts(lib, t, relaxed);
    let name = parts.name.clone();
    let mut existing: Vec<(String, String)> = Vec::new();
    {
        let mut info = tx.prepare(&format!("PRAGMA table_info({})", quote(&name)))?;
        let rows = info.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            existing.push(row?);
        }
    }
    let own: Vec<&String> = parts.columns.iter().map(|(c, _)| c).collect();
    let kept: Vec<(String, String)> = existing
        .iter()
        .filter(|(c, _)| !own.contains(&c))
        .map(|(c, ty)| (c.clone(), format!("{} {ty}", quote(c))))
        .collect();
    let copied: Vec<String> = existing
        .iter()
        .map(|(c, _)| c.clone())
        .filter(|c| own.contains(&c) || kept.iter().any(|(k, _)| k == c))
        .map(|c| quote(&c))
        .collect();
    let copy = format!("{name}__rebuild");
    tx.execute_batch(&parts.create(&copy, &kept))?;
    tx.execute_batch(&format!(
        "INSERT INTO {copy} ({cols}) SELECT {cols} FROM {name}; DROP TABLE {name}; ALTER TABLE {copy} RENAME TO {name};",
        cols = copied.join(", ")
    ))?;
    for i in &parts.indexes {
        tx.execute_batch(i)?;
    }
    for (_, set) in &parts.sets {
        tx.execute_batch(set)?;
    }
    Ok(())
}

/// The approval's table changes before its mappings: each new type's table
/// made, and each table the version changes relaxed, its renamed columns
/// and set tables and its set-asides first, then rebuilt; a table it
/// leaves as it was is not rebuilt. `only` limits them to the types it
/// names, as a dry run's empty copy takes them in batches (ADR-0248).
/// Answers each type whose table changed.
fn change_tables<'n>(
    tx: &Transaction<'_>,
    old: &Library,
    earlier: &BTreeMap<i64, Library>,
    new: &'n Library,
    publish_position: i64,
    now: i64,
    only: Option<&BTreeSet<&str>>,
) -> Stored<Vec<&'n Type>> {
    // before the mappings: new tables, and each table the version
    // changes relaxed, its renamed columns and set tables and its
    // set-asides first; a table it leaves as it was is not rebuilt
    let m = &new.migration;
    let mut changed = Vec::new();
    for (tn, t) in &new.types {
        if t.retired
            || crate::publish::builtin(tn)
            || only.is_some_and(|only| !only.contains(tn.as_str()))
        {
            continue;
        }
        let Some(ot) = old.type_(tn) else {
            tx.execute_batch(&table_parts(new, t, false).create(&table(tn), &[]))?;
            continue;
        };
        let name = table(tn);
        for n in crate::publish::added_again(earlier, ot, t) {
            set_aside_dropped(tx, old, earlier, ot, n, publish_position, now)?;
        }
        // a rename carries its write index under the new name, so
        // `changed_since` and an erasure read who last wrote it (D530),
        // whatever the attribute: a column's, a stored set's, and a
        // derived end's, which has no column and no table (§3.1), a
        // part's transitions writing it on a composite end's whole. A
        // derived end renamed alone leaves its type's table as it was, so
        // each is carried before the table is compared (issue #59). The
        // dry run's simulation carries the same (`publish.rs`, `impact`)
        for (owner, from, to) in &m.renamed_attributes {
            if new.is_a(tn, owner) && ot.attribute(from).is_some() {
                tx.execute(
                    &format!(
                        "UPDATE of_attribute_write SET attribute = ?2 WHERE attribute = ?1 \
                         AND object_id IN (SELECT id FROM {name})"
                    ),
                    params![from, to],
                )?;
            }
        }
        if table_parts(old, ot, false).create(&name, &[])
            == table_parts(new, t, false).create(&name, &[])
        {
            continue;
        }
        changed.push(t);
        // a rename keyed by an abstract base reaches each type of its
        // family, whose table holds the column (ADR-0147)
        for (owner, from, to) in &m.renamed_attributes {
            if !new.is_a(tn, owner) {
                continue;
            }
            // each one's write index carried above
            match ot.attribute(from) {
                // no column to rename
                Some(a) if a.derived_end() && !planted_derived_end_rename() => {}
                // its own table renamed, and no intervals, since no set
                // is tracked (DESIGN.md §5.2)
                Some(a) if a.stored_set() => tx.execute_batch(&format!(
                    "ALTER TABLE {} RENAME TO {};",
                    quote(&format!("{name}__{from}")),
                    quote(&format!("{name}__{to}"))
                ))?,
                Some(a) => {
                    let to_col = t
                        .attribute(to)
                        .map_or_else(|| to.clone(), |na| column(to, na));
                    tx.execute_batch(&format!(
                        "ALTER TABLE {name} RENAME COLUMN {} TO {};",
                        quote(&column(from, a)),
                        quote(&to_col)
                    ))?;
                    // its intervals carried under its new name (§3),
                    // retracted under the old and moved to the publish,
                    // so an export's consumer reads them under the new
                    // (the audit's durability V7c, ADR-0205 decision 9)
                    tx.execute(
                        &format!(
                            "INSERT OR IGNORE INTO of_interval_retraction \
                             (position, object_id, dimension, entered_position, entered_at) \
                             SELECT ?2, object_id, dimension, entered_position, entered_at FROM of_interval \
                             WHERE dimension = ?1 AND object_id IN (SELECT id FROM {name})"
                        ),
                        params![from, publish_position],
                    )?;
                    tx.execute(
                        &format!(
                            "UPDATE of_interval SET dimension = ?2, moved_position = ?3 WHERE dimension = ?1 \
                             AND object_id IN (SELECT id FROM {name})"
                        ),
                        params![from, to, publish_position],
                    )?;
                }
                None => {}
            }
        }
        for (n, a) in &ot.attributes {
            let Some(na) = t.attribute(n) else { continue };
            if na.declared == a.declared && na.many == a.many {
                continue;
            }
            // a reference following a moved type keeps its values, its
            // key made to name what it now references by the table's
            // rebuild below; a stored reference is single, a set of them
            // being derived from its opposite (ADR-0229 decision 5)
            // and an enumeration renamed keeps them (ADR-0247)
            if crate::publish::carries(m, a, na) {
                continue;
            }
            set_aside_intervals(tx, &name, n, old.version, publish_position, now)?;
            if a.stored_set() {
                tx.execute_batch(&format!(
                    "ALTER TABLE {} RENAME TO {};",
                    quote(&format!("{name}__{n}")),
                    quote(&format!("{name}__{n}__v{}", old.version))
                ))?;
            }
            if !a.many && !a.derived_end() {
                tx.execute_batch(&format!(
                    "ALTER TABLE {name} RENAME COLUMN {} TO {};",
                    quote(&column(n, a)),
                    quote(&format!("{}__v{}", column(n, a), old.version))
                ))?;
            }
        }
        rebuild(tx, new, t, true)?;
    }
    Ok(changed)
}

/// An attribute's intervals set aside, under the name its column takes of
/// the last version that declared it, the open one closed at the publish
/// event, and retracted there, since no export reads a set-aside row (the
/// audit's durability V7b, ADR-0205 decision 9).
fn set_aside_intervals(
    tx: &Transaction<'_>,
    name: &str,
    attribute: &str,
    version: i64,
    publish_position: i64,
    now: i64,
) -> Stored<()> {
    tx.execute(
        &format!(
            "INSERT OR IGNORE INTO of_interval_retraction \
             (position, object_id, dimension, entered_position, entered_at) \
             SELECT ?2, object_id, dimension, entered_position, entered_at FROM of_interval \
             WHERE dimension = ?1 AND object_id IN (SELECT id FROM {name})"
        ),
        params![attribute, publish_position],
    )?;
    tx.execute(
        &format!(
            "UPDATE of_interval SET dimension = ?2, \
             left_position = coalesce(left_position, ?3), left_at = coalesce(left_at, ?4) \
             WHERE dimension = ?1 AND object_id IN (SELECT id FROM {name})"
        ),
        params![
            attribute,
            format!("{attribute}__v{version}"),
            publish_position,
            timestamp_text(now)
        ],
    )?;
    Ok(())
}

/// What the store keeps of an attribute a version dropped, set aside where a
/// later one gives its name to an attribute of its own, whose values start
/// absent (§10): its columns, its set's table and its intervals, each under
/// the last version that declared it, and its write index cleared.
fn set_aside_dropped(
    tx: &Transaction<'_>,
    old: &Library,
    earlier: &BTreeMap<i64, Library>,
    ot: &Type,
    attribute: &str,
    publish_position: i64,
    now: i64,
) -> Stored<()> {
    let name = table(&ot.name);
    // the last version whose attribute of the name is as asked
    let last = |is: &dyn Fn(&Attribute) -> bool| {
        earlier
            .iter()
            .rev()
            .find(|(_, l)| {
                l.type_(&ot.name)
                    .and_then(|t| t.attribute(attribute))
                    .is_some_and(is)
            })
            .map(|(v, _)| *v)
    };
    for c in kept_columns(tx, old, ot)? {
        let (_, None) = set_aside(&c) else { continue };
        if let Some(v) = last(&|a| holds_column(attribute, a, &c)) {
            tx.execute_batch(&format!(
                "ALTER TABLE {name} RENAME COLUMN {} TO {};",
                quote(&c),
                quote(&format!("{c}__v{v}"))
            ))?;
        }
    }
    for (side, set, version) in kept_tables(tx, ot)? {
        if set == attribute
            && version.is_none()
            && let Some(v) = last(&Attribute::stored_set)
        {
            tx.execute_batch(&format!(
                "ALTER TABLE {} RENAME TO {};",
                quote(&side),
                quote(&format!("{side}__v{v}"))
            ))?;
        }
    }
    if let Some(v) = last(&|_| true) {
        set_aside_intervals(tx, &name, attribute, v, publish_position, now)?;
    }
    tx.execute(
        &format!(
            "DELETE FROM of_attribute_write WHERE attribute = ?1 \
             AND object_id IN (SELECT id FROM {name})"
        ),
        [attribute],
    )?;
    Ok(())
}

/// Whether a test planted 0.12.0's defect, which sent a derived end's
/// rename to `RENAME COLUMN`, so a dry run's empty copy is seen to refuse
/// it (issue #59, ADR-0248).
#[cfg(test)]
fn planted_derived_end_rename() -> bool {
    PLANTED_DERIVED_END_RENAME.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn planted_derived_end_rename() -> bool {
    false
}

#[cfg(test)]
thread_local! {
    pub(crate) static PLANTED_DERIVED_END_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How many of a version's types a dry run's empty copy takes at once. On
/// PostgreSQL each batch is a transaction of its own, so the copy holds the
/// locks of at most this many types' tables at a time; on SQLite each is a
/// database of its own, so no statement reads a schema of every type
/// (ADR-0248).
const COPY_BATCH: usize = 32;

/// How long a dry run's copy on PostgreSQL waits for a lock on a store table
/// it copies, which an approval may hold for its length (ADR-0248).
const COPY_LOCK_TIMEOUT: &str = "5s";

/// The built-in tables the approval's table changes read and write beside a
/// type's own, copied into each batch.
const COPY_BUILTINS: &[&str] = &[
    "of_object",
    "of_event",
    "of_attribute_write",
    "of_interval",
    "of_interval_retraction",
];

/// What a dry run's empty copy found, as the report gives it: whether it is
/// fatal, its code and its message.
pub(crate) type CopyFinding = (bool, String, String);

/// The approval's table changes, before its mappings ([`change_tables`])
/// and after them ([`rebuild`] exact), run on an empty copy of the store's
/// tables they touch and rolled back, so a statement the approval would send
/// and the database refuse is a dry run's fatal finding,
/// `table_change:<Type>`, not a fault of the approval (issue #59, ADR-0248). The types they touch, each new one and each whose
/// table a rename reaches or the version changes, are taken
/// [`COPY_BATCH`] at a time, each type's table and set tables copied with
/// the built-in tables beside them. On SQLite each batch is a database of
/// its own in memory, made from the store's catalog, so the copy holds no
/// lock on the store. On PostgreSQL each is a schema of its own in the
/// store's database, the only schema on its path, made on a connection of
/// its own in a transaction rolled back, each store table copied holding
/// only `ACCESS SHARE` until it ends, waited on no longer than
/// [`COPY_LOCK_TIMEOUT`]. There the locks each batch's changes take, summed, are the
/// approval's lock need, which it takes in one transaction: past what the
/// server's settings size its lock table for, a notice,
/// `table_change_locks`. A copy that cannot be made says so in a notice,
/// `table_change_not_run`, and refuses nothing.
pub(crate) fn tables_on_empty_copy(
    world: &World<'_>,
    new: &Library,
) -> Result<Vec<CopyFinding>, NotRun> {
    let Some(conn) = world.connection() else {
        return Ok(Vec::new());
    };
    let old = world.lib;
    let m = &new.migration;
    let touched: Vec<&str> = new
        .types
        .iter()
        .filter(|(tn, t)| !t.retired && !crate::publish::builtin(tn))
        .filter(|(tn, t)| match old.type_(tn) {
            None => true,
            Some(ot) => {
                m.renamed_attributes
                    .iter()
                    .any(|(owner, from, _)| new.is_a(tn, owner) && ot.attribute(from).is_some())
                    || table_parts(old, ot, false).create(&table(tn), &[])
                        != table_parts(new, t, false).create(&table(tn), &[])
            }
        })
        .map(|(tn, _)| tn.as_str())
        .collect();
    if touched.is_empty() {
        return Ok(Vec::new());
    }
    let unreadable = |e: StoreError| {
        NotRun::Unreadable(format!(
            "the store's catalog, which a dry run's empty copy of its tables reads: {e}"
        ))
    };
    let not_run = |why: String| {
        vec![(
            false,
            "table_change_not_run".to_string(),
            format!(
                "the approval's table changes were not run on an empty copy of the store's tables, which could not be made: {why}"
            ),
        )]
    };
    let refused = |tn: &str, e: StoreError| {
        vec![(
            true,
            format!("table_change:{tn}"),
            format!(
                "the approval's table changes for {tn}, run on an empty copy of the store's tables, were refused, so its approval would fail: {e}"
            ),
        )]
    };
    let tables: Vec<String> = (|| -> Stored<Vec<String>> {
        let mut q =
            conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    })()
    .map_err(unreadable)?;
    // a batch's tables: the built-in ones, and each of its types' own and
    // set tables, a set-aside among them, as the store holds them
    let copied = |batch: &[&str]| -> Vec<&String> {
        tables
            .iter()
            .filter(|n| {
                COPY_BUILTINS.contains(&n.as_str())
                    || batch.iter().any(|tn| {
                        let own = table(tn);
                        **n == own || n.starts_with(&format!("{own}__"))
                    })
            })
            .collect()
    };
    match conn.backend() {
        crate::db::Backend::Sqlite => {
            let sql_of = |n: &str| -> Stored<Vec<String>> {
                let mut q = conn.prepare(
                    "SELECT sql FROM sqlite_master WHERE tbl_name = ?1 AND sql IS NOT NULL ORDER BY type DESC, name",
                )?;
                let rows = q.query_map([n], |r| r.get::<_, String>(0))?;
                Ok(rows.collect::<Result<_, _>>()?)
            };
            for batch in touched.chunks(COPY_BATCH) {
                world.due()?;
                let mut statements = Vec::new();
                for n in copied(batch) {
                    statements.extend(sql_of(n).map_err(unreadable)?);
                }
                let made = (|| -> Stored<Connection> {
                    let copy = Connection::open_in_memory()?;
                    // as the approval holds them off (`publish`), so a key
                    // naming a table the batch does not copy refuses nothing
                    copy.execute_batch("PRAGMA foreign_keys = OFF;")?;
                    for s in &statements {
                        copy.execute_batch(&format!("{s};"))?;
                    }
                    Ok(copy)
                })();
                let mut copy = match made {
                    Ok(copy) => copy,
                    Err(e) => return Ok(not_run(e.to_string())),
                };
                let tx = copy
                    .transaction_with_behavior(Behavior::Immediate)
                    .map_err(|e| unreadable(e.into()))?;
                for tn in batch {
                    if let Err(e) = both_phases(&tx, old, world.earlier, new, world.now, tn) {
                        return Ok(refused(tn, e));
                    }
                }
            }
            Ok(Vec::new())
        }
        crate::db::Backend::Postgres => {
            let read = |sql: &str| -> Result<i64, NotRun> {
                conn.query_row(sql, [], |r| r.get::<_, i64>(0))
                    .map_err(|e| unreadable(e.into()))
            };
            let schema: String = conn
                .query_row("SELECT current_schema()", [], |r| r.get(0))
                .map_err(|e| unreadable(e.into()))?;
            let per = read("SELECT current_setting('max_locks_per_transaction')::bigint")?;
            let connections = read("SELECT current_setting('max_connections')::bigint")?;
            let prepared = read("SELECT current_setting('max_prepared_transactions')::bigint")?;
            let capacity = lock_capacity(per * (connections + prepared));
            let mut scratch = match conn.beside(world.deadline) {
                Ok(Some(c)) => c,
                Ok(None) => return Ok(Vec::new()),
                Err(e) => return Ok(not_run(e.to_string())),
            };
            // a store table an approval holds is waited on no longer than
            // this, the copy then not made, so a dry run never queues behind
            // an approval for its length
            let name: String = match scratch
                .execute_batch(&format!("SET lock_timeout = '{COPY_LOCK_TIMEOUT}';"))
                .and_then(|()| {
                    scratch.query_row("SELECT 'of_dry_copy_' || pg_backend_pid()", [], |r| {
                        r.get(0)
                    })
                }) {
                Ok(n) => n,
                Err(e) => return Ok(not_run(e.to_string())),
            };
            let held = |tx: &Transaction<'_>| -> Stored<i64> {
                Ok(tx.query_row(
                    "SELECT count(*) FROM pg_locks WHERE pid = pg_backend_pid()",
                    [],
                    |r| r.get::<_, i64>(0),
                )?)
            };
            let (mut need, mut base_once) = (0_i64, None);
            for batch in touched.chunks(COPY_BATCH) {
                world.due()?;
                let tx = match scratch.transaction_with_behavior(Behavior::Deferred) {
                    Ok(tx) => tx,
                    Err(e) => return Ok(not_run(e.to_string())),
                };
                let made = (|| -> Stored<i64> {
                    // the scratch schema alone on the path, with the catalog
                    // a rebuild reads made in it, so a name the copy does not
                    // hold refuses the statement and reaches no table of the
                    // store's; each store table it copies is named whole
                    tx.execute_batch(&format!(
                        "CREATE SCHEMA {name}; SET LOCAL search_path TO {name};"
                    ))?;
                    tx.execute_batch(crate::db::PG_CATALOG)?;
                    for n in COPY_BUILTINS {
                        tx.execute_batch(&format!(
                            "CREATE TABLE {name}.{n} (LIKE {}.{n} INCLUDING ALL);",
                            quote(&schema)
                        ))?;
                    }
                    let base = held(&tx)?;
                    for n in copied(batch) {
                        if COPY_BUILTINS.contains(&n.as_str()) {
                            continue;
                        }
                        tx.execute_batch(&format!(
                            "CREATE TABLE {name}.{q} (LIKE {}.{q} INCLUDING ALL);",
                            quote(&schema),
                            q = quote(n)
                        ))?;
                    }
                    Ok(base)
                })();
                let base = match made {
                    Ok(base) => base,
                    Err(e) => return Ok(not_run(e.to_string())),
                };
                for tn in batch {
                    if let Err(e) = both_phases(&tx, old, world.earlier, new, world.now, tn) {
                        return Ok(refused(tn, e));
                    }
                }
                let after = held(&tx).map_err(unreadable)?;
                need += after - base;
                base_once.get_or_insert(base);
                drop(tx);
            }
            need += base_once.unwrap_or(0);
            // a notice and never a refusal: the server's lock table holds
            // more than its settings size it for, by the shared memory it
            // has spare, which no setting gives (ADR-0248 decision 2)
            Ok(if need > capacity {
                vec![(
                    false,
                    "table_change_locks".to_string(),
                    format!(
                        "the approval's table changes take about {need} locks in its one transaction, as an empty copy of them took, past the {capacity} the server's lock table is sized for, max_locks_per_transaction ({per}) for each of max_connections ({connections}) and max_prepared_transactions ({prepared}); the approval may fail out of shared memory, installing nothing: raise max_locks_per_transaction, which takes the server's restart, or publish the changes over several versions"
                    ),
                )]
            } else {
                Vec::new()
            })
        }
    }
}

/// A type's table changes on a dry run's copy, both phases of the
/// approval's: its changes before the mappings, then its table rebuilt to
/// the version's exact shape, as the approval does after them.
fn both_phases(
    tx: &Transaction<'_>,
    old: &Library,
    earlier: &BTreeMap<i64, Library>,
    new: &Library,
    now: i64,
    tn: &str,
) -> Stored<()> {
    let only = BTreeSet::from([tn]);
    for t in change_tables(tx, old, earlier, new, 0, now, Some(&only))? {
        rebuild(tx, new, t, false)?;
    }
    Ok(())
}

/// The server's lock table as a dry run judges an approval's lock need
/// against it: the server's own, or, in a test, one set smaller.
#[cfg(not(test))]
fn lock_capacity(server: i64) -> i64 {
    server
}

#[cfg(test)]
fn lock_capacity(server: i64) -> i64 {
    LOCK_CAPACITY.with(std::cell::Cell::get).unwrap_or(server)
}

#[cfg(test)]
thread_local! {
    /// The lock table a test judges an approval's lock need against.
    pub(crate) static LOCK_CAPACITY: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// Each file hash a text holds, as the wire writes one.
fn hashes_in(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("sha256:").filter_map(move |(at, _)| {
        text.get(at..at + 71)
            .filter(|h| crate::wire::is_file_hash(h))
    })
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn base(declared: &Declared) -> &str {
    match declared {
        Declared::Scalar(t) | Declared::Reference(t) | Declared::Value(t) => t,
        // no attribute holds a list of entries (ADR-0290)
        Declared::Entries(_) => "",
    }
}

/// The column an attribute is stored in: its own name, or `<name>_id` for a
/// reference (§3.2). A value's is whether it is held, its fields each in a
/// column of its own ([`field_column`], ADR-0254 decision 6).
fn column(name: &str, a: &Attribute) -> String {
    match a.declared {
        Declared::Reference(_) => format!("{name}_id"),
        Declared::Scalar(_) | Declared::Value(_) | Declared::Entries(_) => name.to_string(),
    }
}

/// The column a field of a value an attribute holds is stored in
/// (ADR-0254 decision 6).
fn field_column(name: &str, field: &str) -> String {
    format!("{name}__{field}")
}

/// The fields of the value an attribute holds, none for another attribute.
fn value_fields<'l>(lib: &'l Library, a: &Attribute) -> &'l [(String, Attribute)] {
    match &a.declared {
        Declared::Value(v) => lib
            .values
            .get(v)
            .map(|vt| vt.fields.as_slice())
            .unwrap_or_default(),
        _ => &[],
    }
}

/// A value as its column holds it (§3.1): a decimal scaled to an integer,
/// money in minor units, a timestamp and a date as ISO-8601 text.
fn to_sql(v: &Value) -> Stored<Sql> {
    Ok(match v {
        Value::Absent => Sql::Null,
        Value::Bool(b) => Sql::Integer(i64::from(*b)),
        Value::Int(n) | Value::Duration(n) => Sql::Integer(*n),
        Value::Decimal(d) | Value::Money { amount: d, .. } => Sql::Integer(
            i64::try_from(d.units())
                .map_err(|_| StoreError("a decimal past 64 bits".to_string()))?,
        ),
        Value::Timestamp(t) => Sql::Text(timestamp_text(*t)),
        Value::Date(d) => Sql::Text(date_text(*d)),
        Value::Text(s) | Value::Object(s) => Sql::Text(s.clone()),
        Value::State { name, .. } => Sql::Text(name.clone()),
        Value::Member { member, .. } => Sql::Text(member.clone()),
        // a file as its wire form, which a column of `file` reads back
        file @ Value::File { .. } => Sql::Text(crate::wire::encode(file).to_string()),
        Value::Set(_) => return Err(StoreError("a set in a column".to_string())),
        Value::Row(_) => return Err(StoreError("a row of flow data in a column".to_string())),
        // a value is held in a column for each field (ADR-0254)
        Value::Record { .. } => {
            return Err(StoreError(
                "a value of several fields in one column".to_string(),
            ));
        }
        // a list of entries is a request's, never an attribute's (ADR-0290)
        Value::Entries(_) => return Err(StoreError("a list of entries in a column".to_string())),
    })
}

/// Whether a value compared in SQL with a column of the declared type
/// finds every row the language's equality would: an integer only in an
/// integer column, a decimal only in a decimal column of its own scale, as
/// the language compares the two numerically and the columns hold them in
/// different units; any other value is held as its column holds it, or not
/// equal to what the column holds at all.
fn comparable(v: &Value, declared: &Declared) -> bool {
    let Declared::Scalar(t) = declared else {
        return !matches!(v, Value::Int(_) | Value::Decimal(_));
    };
    match v {
        Value::Int(_) => matches!(t.as_str(), "int" | "counter" | "event"),
        Value::Decimal(d) => t
            .strip_prefix("decimal(")
            .and_then(|r| r.trim_end_matches(')').rsplit(',').next())
            .and_then(|s| s.trim().parse::<u8>().ok())
            .is_some_and(|s| s == d.scale()),
        _ => true,
    }
}

/// A column's content read back as a value of its declared type.
fn from_sql(v: Sql, declared: &Declared, lib: &Library) -> Stored<Value> {
    let bad = || StoreError(format!("a column of {declared:?} holds {v:?}"));
    if matches!(v, Sql::Null) {
        return Ok(Value::Absent);
    }
    match declared {
        Declared::Reference(_) => match &v {
            Sql::Text(s) => Ok(Value::Object(s.clone())),
            _ => Err(bad()),
        },
        // a value is read from a column for each field (ADR-0254), and no
        // column holds a list of entries (ADR-0290)
        Declared::Value(_) | Declared::Entries(_) => Err(bad()),
        Declared::Scalar(t) => {
            if lib.enumerations.contains_key(t.as_str()) {
                return match &v {
                    Sql::Text(s) => Ok(Value::Member {
                        enumeration: t.clone(),
                        member: s.clone(),
                    }),
                    _ => Err(bad()),
                };
            }
            match (t.as_str(), &v) {
                ("bool", Sql::Integer(n)) => Ok(Value::Bool(*n != 0)),
                ("int" | "counter" | "event", Sql::Integer(n)) => Ok(Value::Int(*n)),
                ("duration", Sql::Integer(n)) => Ok(Value::Duration(*n)),
                ("timestamp", Sql::Text(s)) => {
                    parse_timestamp(s).map(Value::Timestamp).ok_or_else(bad)
                }
                ("date", Sql::Text(s)) => parse_date(s).map(Value::Date).ok_or_else(bad),
                (t, Sql::Integer(n)) if t.starts_with("decimal(") => {
                    let scale = t
                        .trim_end_matches(')')
                        .rsplit(',')
                        .next()
                        .and_then(|s| s.trim().parse::<u8>().ok())
                        .ok_or_else(bad)?;
                    Decimal::new(i128::from(*n), scale)
                        .map(Value::Decimal)
                        .ok_or_else(bad)
                }
                (t, Sql::Integer(n)) if t.starts_with("money(") => {
                    let currency = t.trim_start_matches("money(").trim_end_matches(')');
                    let minor = minor_unit(currency).ok_or_else(bad)?;
                    Decimal::new(i128::from(*n), minor)
                        .map(|amount| Value::Money {
                            currency: currency.to_string(),
                            amount,
                        })
                        .ok_or_else(bad)
                }
                ("file", Sql::Text(s)) => serde_json::from_str(s)
                    .ok()
                    .and_then(|j| crate::wire::file_of(&j).ok())
                    .ok_or_else(bad),
                (_, Sql::Text(s)) => Ok(Value::Text(s.clone())),
                _ => Err(bad()),
            }
        }
    }
}

/// The SQL type a declared type's column takes (§3.1).
fn sql_type(declared: &Declared) -> &'static str {
    match declared {
        Declared::Reference(_) => "TEXT",
        // whether a value is held, 1 where it is (ADR-0254 decision 6)
        Declared::Value(_) => "INTEGER",
        // no attribute holds a list of entries (ADR-0290)
        Declared::Entries(_) => "TEXT",
        Declared::Scalar(t) => match t.as_str() {
            "bool" | "int" | "counter" | "duration" | "event" => "INTEGER",
            t if t.starts_with("decimal(") || t.starts_with("money(") => "INTEGER",
            _ => "TEXT",
        },
    }
}

/// Whether a `--store` names a PostgreSQL database, a `postgresql://` URL or
/// a connection string, where a file's path is any other text (ADR-0213).
pub fn names_postgres(store: &str) -> bool {
    store.starts_with("postgresql://")
        || store.starts_with("postgres://")
        || ["host=", "dbname=", "user="]
            .iter()
            .any(|k| store.contains(k))
}

/// What PostgreSQL's schema adds to SQLite's: the directory's creation
/// order, which SQLite keeps as its `rowid` and the store reads as creation
/// order (`storage-schema.md` §2), a column of its own (ADR-0213).
const PG_SCHEMA: &str =
    "ALTER TABLE of_object ADD COLUMN rowid BIGINT GENERATED BY DEFAULT AS IDENTITY UNIQUE;";

/// The environment variable naming a PostgreSQL database a sandbox's store
/// is made in, a connection string or a URL; unset or empty, a sandbox is
/// in memory (ADR-0213).
pub const SANDBOX_POSTGRES: &str = "OBJECTFLOW_SANDBOX_POSTGRES";

const SCHEMA: &str = "
CREATE TABLE of_object (
  id              TEXT    PRIMARY KEY,
  type            TEXT    NOT NULL,
  created_at      TEXT    NOT NULL,
  created_by_kind TEXT    NOT NULL,
  created_dated   INTEGER NOT NULL DEFAULT 1,
  recorded_from   TEXT    NOT NULL
);
CREATE TABLE of_event (
  position            INTEGER PRIMARY KEY,
  txn                 INTEGER NOT NULL,
  object_id           TEXT    NOT NULL REFERENCES of_object(id),
  object_seq          INTEGER NOT NULL,
  transition          TEXT    NOT NULL,
  from_state          TEXT,
  to_state            TEXT    NOT NULL,
  changes_state       INTEGER NOT NULL,
  source              TEXT    NOT NULL,
  actor_id            TEXT    NOT NULL,
  actor_kind          TEXT    NOT NULL,
  actor_principal     TEXT,
  context             TEXT,
  cause_position      INTEGER REFERENCES of_event(position),
  declaration_version INTEGER NOT NULL,
  taint_version       INTEGER NOT NULL,
  recorded_at         TEXT    NOT NULL,
  occurred_at         TEXT,
  imported            INTEGER NOT NULL DEFAULT 0,
  retries             INTEGER NOT NULL DEFAULT 0,
  payload             TEXT    NOT NULL,
  reads               TEXT    NOT NULL,
  batch               INTEGER,
  CONSTRAINT of_event_per_object UNIQUE (object_id, object_seq),
  CONSTRAINT of_event_source CHECK (source IN
    ('observed','asserted','migrated','corrected','erased'))
);
CREATE INDEX of_event_by_object ON of_event (object_id, position);
CREATE INDEX of_event_by_cause  ON of_event (cause_position);
CREATE INDEX of_event_by_cursor ON of_event (txn, position);
CREATE TABLE of_counter (
  name   TEXT    PRIMARY KEY,
  value  INTEGER NOT NULL
);
INSERT INTO of_counter (name, value) VALUES ('position', 0), ('txn', 0), ('object', 0);
-- The attempt log: every request that did not apply, every observing
-- clause's would-be refusal, and every raised flag. No personal value
-- (storage-schema.md §6; the rollup a prune fills is not kept, since
-- nothing prunes).
CREATE TABLE of_subscription_position (
  subscription_id  TEXT    PRIMARY KEY REFERENCES of_object(id),
  acknowledged     TEXT    NOT NULL,
  acknowledged_at  TEXT    NOT NULL
);
-- The daily counts of the attempt rows maintain pruned (storage-schema.md §6).
CREATE TABLE of_attempt_rollup (
  day          TEXT    NOT NULL,
  object_id    TEXT    NOT NULL DEFAULT '',
  verdict      TEXT    NOT NULL,
  type         TEXT    NOT NULL DEFAULT '',
  transition   TEXT    NOT NULL DEFAULT '',
  clause       TEXT    NOT NULL DEFAULT '',
  remedy       TEXT    NOT NULL DEFAULT '',
  actor_kind   TEXT    NOT NULL,
  enforced     INTEGER NOT NULL,
  flagged      INTEGER NOT NULL DEFAULT 0,
  declaration_version INTEGER NOT NULL,
  count        INTEGER NOT NULL,
  PRIMARY KEY (day, type, object_id, verdict, transition, clause, remedy, actor_kind, enforced,
               flagged, declaration_version)
);
CREATE TABLE of_attempt (
  id                  INTEGER PRIMARY KEY,
  at                  TEXT    NOT NULL,
  actor_id            TEXT    NOT NULL,
  actor_kind          TEXT    NOT NULL,
  actor_principal     TEXT,
  context             TEXT,
  txn                 INTEGER NOT NULL,
  type                TEXT,
  object_id           TEXT,
  transition          TEXT,
  verdict             TEXT    NOT NULL,
  clause              TEXT,
  remedy              TEXT    NOT NULL,
  unknown             INTEGER NOT NULL DEFAULT 0,
  enforced            INTEGER NOT NULL DEFAULT 1,
  flagged             INTEGER NOT NULL DEFAULT 0,
  applied_position    INTEGER,
  call                TEXT,
  proposal            TEXT,
  reads               TEXT,
  consulted           TEXT,
  request_values      TEXT,
  declaration_version INTEGER NOT NULL,
  batch_index         INTEGER
);
CREATE INDEX of_attempt_by_rule ON of_attempt (type, transition, clause, at);
CREATE INDEX of_attempt_by_actor ON of_attempt (actor_id, at);
CREATE TABLE of_declaration (
  version       INTEGER PRIMARY KEY,
  module        TEXT    NOT NULL,
  source        TEXT    NOT NULL,
  source_ref    TEXT,
  source_digest TEXT,
  builtins      TEXT    NOT NULL,
  published_at  TEXT    NOT NULL,
  published_by  TEXT    NOT NULL,
  change_id     TEXT,
  release       TEXT,
  report        TEXT    NOT NULL
);
CREATE TABLE of_legacy_entry (
  object_id   TEXT    NOT NULL REFERENCES of_object(id),
  ordinal     INTEGER NOT NULL,
  kind        TEXT    NOT NULL,
  occurred_at TEXT    NOT NULL,
  payload     TEXT    NOT NULL,
  kept        TEXT    NOT NULL,
  PRIMARY KEY (object_id, ordinal)
);
CREATE TABLE of_external_id (
  source     TEXT NOT NULL,
  value      TEXT NOT NULL,
  object_id  TEXT NOT NULL REFERENCES of_object(id),
  attribute  TEXT NOT NULL,
  PRIMARY KEY (source, value)
);
-- Idempotency: the verdict of each request an actor's key applied, replayed
-- verbatim to a retry; scoped to the actor's id (storage-schema.md §6,
-- ADR-0077). Nothing prunes it yet.
CREATE TABLE of_idempotency (
  actor_id       TEXT    NOT NULL,
  key            TEXT    NOT NULL,
  request_digest TEXT    NOT NULL,
  first_position INTEGER REFERENCES of_event(position),
  verdict        TEXT    NOT NULL,
  applied_at     TEXT    NOT NULL,
  PRIMARY KEY (actor_id, key)
);
CREATE TABLE of_admission (
  object_id           TEXT    NOT NULL REFERENCES of_object(id),
  invariant           TEXT    NOT NULL,
  position            INTEGER NOT NULL REFERENCES of_event(position),
  reason              TEXT    NOT NULL,
  discharged_position INTEGER REFERENCES of_event(position),
  PRIMARY KEY (object_id, invariant, position)
);
CREATE INDEX of_admission_by_object ON of_admission (object_id);
CREATE TABLE of_attribute_write (
  object_id  TEXT    NOT NULL REFERENCES of_object(id),
  attribute  TEXT    NOT NULL,
  position   INTEGER NOT NULL REFERENCES of_event(position),
  PRIMARY KEY (object_id, attribute)
);
CREATE TABLE of_interval (
  object_id           TEXT    NOT NULL REFERENCES of_object(id),
  dimension           TEXT    NOT NULL,
  value               TEXT,
  entered_position    INTEGER NOT NULL,
  left_position       INTEGER,
  entered_at          TEXT    NOT NULL,
  left_at             TEXT,
  entered_by          TEXT,
  entered_by_kind     TEXT    NOT NULL,
  declaration_version INTEGER NOT NULL,
  legacy              INTEGER NOT NULL DEFAULT 0,
  migrated            INTEGER NOT NULL DEFAULT 0,
  corrected_by        INTEGER REFERENCES of_event(position),
  moved_position      INTEGER,
  PRIMARY KEY (object_id, dimension, entered_position, entered_at)
);
CREATE INDEX of_interval_current ON of_interval (dimension, value) WHERE left_position IS NULL;
CREATE INDEX of_interval_entered ON of_interval (dimension, entered_at) WHERE left_position IS NULL;
CREATE INDEX of_interval_by_object ON of_interval (object_id, dimension, left_position);
CREATE TABLE of_sequence (
  name       TEXT    NOT NULL,
  scope_key  TEXT    NOT NULL,                      -- '' for a sequence with no scope
  next_value INTEGER NOT NULL,                      -- the next number it draws
  PRIMARY KEY (name, scope_key)
);
-- The engine release the store is at, and every upgrade (storage-schema.md
-- §6, §12, ADR-0177): every operation reads the last row.
CREATE TABLE of_engine_release (
  seq           INTEGER PRIMARY KEY,
  release       TEXT    NOT NULL,
  installed_at  TEXT    NOT NULL,
  installed_by  TEXT    NOT NULL,
  commit_id     TEXT
);
-- Each restore of a copy: when it started, the copy's last recorded time,
-- the margin, each counter's gap from the value the copy held to the one
-- it was advanced to, and past what a sequence's scope the copy never held
-- starts (storage-schema.md §6, ADR-0207).
CREATE TABLE of_restore (
  seq             INTEGER PRIMARY KEY,
  restored_at     TEXT    NOT NULL,
  copy_last_at    TEXT    NOT NULL,
  margin          INTEGER NOT NULL,
  position_from   INTEGER NOT NULL,
  position_to     INTEGER NOT NULL,
  txn_from        INTEGER NOT NULL,
  txn_to          INTEGER NOT NULL,
  object_from     INTEGER NOT NULL,
  object_to       INTEGER NOT NULL,
  sequence_floor  INTEGER NOT NULL
);
-- Each interval row a later commit deleted or moved, as the `.intervals`
-- export retracts it at the commit's position: a correction merging a span
-- into the one before it, and a publish renaming a member or setting its
-- intervals aside (storage-schema.md §6, ADR-0205 decision 9).
CREATE TABLE of_interval_retraction (
  position          INTEGER NOT NULL,
  object_id         TEXT    NOT NULL,
  dimension         TEXT    NOT NULL,
  entered_position  INTEGER NOT NULL,
  entered_at        TEXT    NOT NULL,
  PRIMARY KEY (position, object_id, dimension, entered_position, entered_at)
);
";

/// The interval retractions and the moved rows' cursor (ADR-0205 decision
/// 9), as [`SCHEMA`] makes them, for the migration that adds them to a
/// store an earlier release made; the cursor's index made again at the
/// open, over the moved position too.
pub(crate) const RETRACTION_TABLE: &str = "
CREATE TABLE of_interval_retraction (
  position          INTEGER NOT NULL,
  object_id         TEXT    NOT NULL,
  dimension         TEXT    NOT NULL,
  entered_position  INTEGER NOT NULL,
  entered_at        TEXT    NOT NULL,
  PRIMARY KEY (position, object_id, dimension, entered_position, entered_at)
);
ALTER TABLE of_interval ADD COLUMN moved_position INTEGER;
DROP INDEX IF EXISTS of_interval_by_cursor;
";

/// The restore table (ADR-0207), as [`SCHEMA`] creates it, for the
/// migration that adds it to a store an earlier release made.
pub(crate) const RESTORE_TABLE: &str = "
CREATE TABLE of_restore (
  seq             INTEGER PRIMARY KEY,
  restored_at     TEXT    NOT NULL,
  copy_last_at    TEXT    NOT NULL,
  margin          INTEGER NOT NULL,
  position_from   INTEGER NOT NULL,
  position_to     INTEGER NOT NULL,
  txn_from        INTEGER NOT NULL,
  txn_to          INTEGER NOT NULL,
  object_from     INTEGER NOT NULL,
  object_to       INTEGER NOT NULL,
  sequence_floor  INTEGER NOT NULL
);
";

/// The mark a copy carries, a row of `of_counter`, which the backups
/// `operate.md` gives write into each copy and the service never writes
/// into a store it serves: a store opened with it is a restore (ADR-0207
/// decision 1).
pub const COPIED: &str = "copied";

/// The least a restore advances a counter by, for a store whose history is
/// shorter than its copy's age (ADR-0207 decision 2).
pub const RESTORE_LEAST: i64 = 1_000;

/// What a restore advances each counter to a multiple of, so its restart
/// shows in the ids (ADR-0207 decision 3).
pub const RESTORE_ROUND: i64 = 1_000;

/// A restore the store has had (ADR-0207 decision 4): each gap is from the
/// value the copy held, exclusive, to the value it was advanced to,
/// inclusive, so the next one handed out is past it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restore {
    pub restored_at: i64,
    pub copy_last_at: i64,
    pub margin: i64,
    pub positions: (i64, i64),
    pub txns: (i64, i64),
    pub objects: (i64, i64),
    /// The last number a sequence's scope the copy never held is taken to
    /// have drawn, so its first is past every restore's margin.
    pub sequence_floor: i64,
}

impl Restore {
    /// Whether a position falls in its gap, where the copy never saw it.
    pub fn skipped_position(&self, p: i64) -> bool {
        p > self.positions.0 && p <= self.positions.1
    }

    /// Whether a transaction falls in its gap.
    pub fn skipped_txn(&self, t: i64) -> bool {
        t > self.txns.0 && t <= self.txns.1
    }
}

/// The restores a store has had, oldest first (ADR-0207).
pub(crate) fn read_restores(conn: &Connection) -> crate::db::Result<Vec<Restore>> {
    let mut q = conn.prepare(
        "SELECT restored_at, copy_last_at, margin, position_from, position_to, txn_from, txn_to, \
         object_from, object_to, sequence_floor FROM of_restore ORDER BY seq",
    )?;
    let rows = q.query_map([], |r| {
        let at = |i: usize| -> crate::db::Result<i64> {
            let text: String = r.get(i)?;
            Ok(parse_timestamp(&text).unwrap_or(0))
        };
        Ok(Restore {
            restored_at: at(0)?,
            copy_last_at: at(1)?,
            margin: r.get(2)?,
            positions: (r.get(3)?, r.get(4)?),
            txns: (r.get(5)?, r.get(6)?),
            objects: (r.get(7)?, r.get(8)?),
            sequence_floor: r.get(9)?,
        })
    })?;
    rows.collect()
}

/// A copy restored, where the store holds the mark a copy carries: every
/// counter it hands out from advanced past what the live store may have
/// handed out after the copy, the restore recorded and the mark removed,
/// in the transaction given; none where it holds no mark (ADR-0207).
///
/// What the live store handed out is recorded nowhere the copy holds, so it
/// is estimated: every number is drawn by an event or by a refused request
/// recorded as an attempt, and the live store went on for no longer than
/// the copy's age, from its last recorded event or attempt to `now`. The
/// margin is the most events and attempts the store recorded in any period
/// that long, doubled, and at least [`RESTORE_LEAST`]; each counter goes to
/// the next multiple of [`RESTORE_ROUND`] at or past its value and the
/// margin.
pub(crate) fn restore_copy(tx: &Connection, now: i64) -> Stored<Option<Restore>> {
    let marked: Option<i64> = tx
        .query_row(
            "SELECT value FROM of_counter WHERE name = ?1",
            params![COPIED],
            |r| r.get(0),
        )
        .optional()?;
    if marked.is_none() {
        return Ok(None);
    }
    let mut times: Vec<i64> = Vec::new();
    for sql in [
        "SELECT recorded_at FROM of_event",
        "SELECT at FROM of_attempt",
    ] {
        let mut q = tx.prepare(sql)?;
        for t in q.query_map([], |r| r.get::<_, String>(0))? {
            if let Some(at) = parse_timestamp(&t?) {
                times.push(at);
            }
        }
    }
    times.sort_unstable();
    let copy_last_at = times.last().copied().unwrap_or(now).min(now);
    let age = now.saturating_sub(copy_last_at);
    // the most recorded in any period as long as the copy's age
    let (mut busiest, mut from) = (0usize, 0usize);
    for (to, at) in times.iter().enumerate() {
        while at.saturating_sub(times[from]) > age {
            from += 1;
        }
        busiest = busiest.max(to + 1 - from);
    }
    let margin = i64::try_from(busiest)
        .unwrap_or(i64::MAX)
        .saturating_mul(2)
        .max(RESTORE_LEAST);
    let past = |v: i64| -> Stored<i64> {
        v.checked_add(margin)
            .and_then(|v| v.checked_add(RESTORE_ROUND - 1))
            .map(|v| v / RESTORE_ROUND * RESTORE_ROUND)
            .ok_or_else(|| StoreError(format!("a counter at {v} cannot be advanced by {margin}")))
    };
    let mut gaps = Vec::new();
    for name in ["position", "txn", "object"] {
        let held = read_counter(tx, name)?;
        let to = past(held)?;
        tx.execute(
            "UPDATE of_counter SET value = ?2 WHERE name = ?1",
            params![name, to],
        )?;
        gaps.push((held, to));
    }
    // each scope of each sequence, its next number past the margin, one
    // near its end exhausted rather than drawing again
    let held: Vec<(String, String, Option<i64>)> = {
        let mut q = tx.prepare("SELECT name, scope_key, next_value FROM of_sequence")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2).ok())))?
            .collect::<crate::db::Result<_>>()?
    };
    for (name, scope, next) in held {
        let Some(next) = next else { continue };
        let last =
            past(next.saturating_sub(1).max(0)).map_or(SEQUENCE_MOST, |l| l.min(SEQUENCE_MOST));
        tx.execute(
            "UPDATE of_sequence SET next_value = ?3 WHERE name = ?1 AND scope_key = ?2",
            params![name, scope, last + 1],
        )?;
    }
    let floor: i64 = tx
        .query_row(
            "SELECT sequence_floor FROM of_restore ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let restore = Restore {
        restored_at: now,
        copy_last_at,
        margin,
        positions: gaps[0],
        txns: gaps[1],
        objects: gaps[2],
        sequence_floor: past(floor)?.min(SEQUENCE_MOST),
    };
    tx.execute(
        "INSERT INTO of_restore (restored_at, copy_last_at, margin, position_from, position_to, txn_from, txn_to, \
         object_from, object_to, sequence_floor) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            timestamp_text(restore.restored_at),
            timestamp_text(restore.copy_last_at),
            restore.margin,
            restore.positions.0,
            restore.positions.1,
            restore.txns.0,
            restore.txns.1,
            restore.objects.0,
            restore.objects.1,
            restore.sequence_floor
        ],
    )?;
    tx.execute("DELETE FROM of_counter WHERE name = ?1", params![COPIED])?;
    Ok(Some(restore))
}

/// A group of requests committed together (ADR-0208): one write
/// transaction open on the store's connection, each request on a savepoint
/// of it.
#[derive(Debug)]
struct Group {
    /// The begin's retries, waiting out another process's lock, which each
    /// request records as its own serialisation retries.
    retries: i64,
    /// The requests it applied.
    applied: usize,
}

/// A batch of requests running (ADR-0228): a group that commits whole or
/// not at all, and what a refusal keeps of it past the rollback, the
/// numbers every request drew, by sequence and scope the last one, which
/// are never reused (`flow-format.md` §4.12), and the refused request's
/// row of the attempt log.
#[derive(Debug, Default)]
struct Batch {
    draws: BTreeMap<(String, String), i64>,
    attempt: Option<Attempt>,
    /// The position of the batch's first event, which every event of its
    /// requests names (ADR-0228 decision 7).
    first: Option<i64>,
}

/// How a store mints a new object's id (ADR-0077 decision 7, ADR-0226).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ids {
    /// Its type and a number, `claim-7`: a sandbox's, and every store
    /// examples and tests run in, readable and the same on every run.
    Numbered,
    /// A UUIDv7, globally unique and opaque (ADR-0018): a deployment's, its
    /// random bits drawn from the seed and the object's number, the seed
    /// drawn from the system when the store is opened.
    Uuid7 { seed: [u8; 16] },
}

impl Ids {
    /// A deployment's: a UUIDv7 from a seed the system gives, refused where
    /// none can be read, since an id made without it might repeat another
    /// deployment's.
    pub fn deployment() -> Stored<Ids> {
        let mut seed = [0u8; 16];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut seed))
            .map_err(|e| {
                StoreError(format!(
                    "/dev/urandom, which a new object's id is drawn from: {e}"
                ))
            })?;
        Ok(Ids::Uuid7 { seed })
    }
}

/// A UUIDv7 (RFC 9562 §5.7) in its canonical text: the milliseconds since
/// 1970 in its first 48 bits, its version and variant, and the rest the
/// random bits given.
fn uuid7(millis: u64, random: &[u8; 10]) -> String {
    let mut b = [0u8; 16];
    b[..6].copy_from_slice(&millis.to_be_bytes()[2..]);
    b[6..].copy_from_slice(random);
    b[6] = 0x70 | (b[6] & 0x0f);
    b[8] = 0x80 | (b[8] & 0x3f);
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// A store and the library its rules come from.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
    /// How it mints a new object's id (ADR-0226): numbered in a sandbox, a
    /// UUIDv7 in a deployment, which a test may set numbered.
    pub ids: Ids,
    /// The library its rules come from, shared with the reads that run
    /// beside its writes (ADR-0178).
    pub lib: Arc<Library>,
    /// The store's clock, in seconds since 1970: a sandbox's caller holds it
    /// (PRD F13).
    pub now: i64,
    /// What its evaluators answer, `<evaluator>.<function>` to `satisfied`,
    /// `unsatisfied` or `unanswered`: a sandbox's caller sets them (PRD F13).
    pub answers: BTreeMap<String, String>,
    /// How long attempt rows, and idempotency records, are kept before
    /// `maintain` may prune them, in seconds: the deployment's, set when the
    /// store is built, with no default, since they are numbers to measure
    /// (`DESIGN.md` §8, ADR-0101, ADR-0103); a store built with none prunes
    /// nothing.
    pub attempt_retention: Option<i64>,
    pub idempotency_retention: Option<i64>,
    /// Each earlier version's library, loaded once from the source it
    /// recorded, since a published version never changes: what an erasure
    /// reads was personal under (ADR-0146 decision 2).
    earlier: Arc<BTreeMap<i64, Library>>,
    /// Whether an erasure committed since the write-ahead log was last
    /// truncated, so the log's earlier frames still hold what it erased
    /// (D584).
    checkpoint_due: bool,
    /// On PostgreSQL, the next transaction id when the last erasure
    /// committed: a snapshot older than it may see what the erasure
    /// rewrote, a later one cannot (ADR-0213 decision 8).
    vacuum_horizon: Option<String>,
    /// The group of requests whose transaction is open, each request on a
    /// savepoint of it until the group commits (ADR-0208).
    group: Option<Group>,
    /// The batch whose group is open, kept apart from a group's requests
    /// committed together, since a batch's refusal rolls back all of it.
    batch: Option<Batch>,
    /// A change's dry run prepared on a read for the next request, which
    /// takes it (DRYRUN-LOCK).
    pub prepared: Option<Box<crate::publish::Prepared>>,
    /// When a read on this store must have answered by, which each world it
    /// snapshots carries (ADR-0184 decision 3); none for the writer.
    pub deadline: Option<std::time::Instant>,
    /// The epoch a read began in, which the service moves to stop it
    /// (ADR-0194 decision 4); none for a write.
    pub stop: Option<(std::sync::Arc<std::sync::atomic::AtomicU64>, u64)>,
    /// Since when, in milliseconds since 1970, its writes have waited for
    /// another process's lock on the file: set at a write's first retry,
    /// kept through the writes refused after their retries, and 0 once a
    /// write takes the lock; none where no one reads it (eighth production
    /// review, ADR-0195 decision 6).
    pub lock_wait: Option<std::sync::Arc<std::sync::atomic::AtomicI64>>,
    /// How long its connection waits out another's lock, restored after
    /// the truncation an erasure is due, which waits for nothing.
    busy: std::cell::Cell<std::time::Duration>,
    /// The restore its opening did, where the store was a copy, for the
    /// service to say (ADR-0207).
    pub restored: Option<Restore>,
}

/// The largest number a sequence draws, so the next value the store keeps
/// for it always fits (fourth production review A-15).
pub const SEQUENCE_MOST: i64 = i64::MAX - 1;

/// What a checkpoint that empties the write-ahead log cuts it back to, in
/// bytes (third production review N6).
pub const WAL_LIMIT: i64 = 64 * 1024 * 1024;

/// Whether an actor names the store's operator, by its object's id or its
/// identity (ADR-0126).
pub fn is_the_operator(world: &World<'_>, actor: &str) -> Result<bool, NotRun> {
    if world
        .get(actor)?
        .is_some_and(|o| o.type_ == crate::model::OPERATOR_TYPE)
    {
        return Ok(true);
    }
    // its identity in any case of its ASCII letters, as a request names an
    // actor (ninth production review N-7, ADR-0196 decision 8)
    Ok(world
        .of_type(crate::model::OPERATOR_TYPE)?
        .iter()
        .any(|o| matches!(o.attr("identity"), Value::Text(t) if t.eq_ignore_ascii_case(actor))))
}

/// Whether an actor of a kind may approve the next version under the
/// installed one: a kind its `publishing.taken_by` names, or, where none
/// declares it, any kind but `agent` (ADR-0187 decision 1, ADR-0195
/// decision 4). The store's operator always may, beside this.
pub fn may_approve(lib: &Library, kind: &str) -> bool {
    match &lib.publishing {
        Some(kinds) => kinds.iter().any(|k| k == kind),
        None => kind != "agent",
    }
}

/// How many read connections a deployment keeps idle for the next reads;
/// more are opened while more reads run at once (ADR-0178 decision 6).
pub const IDLE_READERS: usize = 8;

/// A deployment's read connections to its store's file or database
/// (ADR-0178, ADR-0213): a read takes one, idle or new, in a read
/// transaction of its own, and gives it back when it ends.
#[derive(Debug)]
pub struct Readers {
    from: ReadFrom,
    busy_timeout: std::time::Duration,
    idle: std::sync::Mutex<Vec<Connection>>,
}

/// Where a deployment's reads connect: its store's file, or its
/// PostgreSQL database (ADR-0213).
#[derive(Debug)]
enum ReadFrom {
    File(std::path::PathBuf),
    Postgres(Box<crate::db::PgConfig>),
}

impl Readers {
    pub fn new(path: &std::path::Path, busy_timeout: std::time::Duration) -> Readers {
        Readers {
            from: ReadFrom::File(path.to_path_buf()),
            busy_timeout,
            idle: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// The read connections of a store on PostgreSQL, each its own
    /// connection to the database, read-only by default.
    pub fn postgres(config: &crate::db::PgConfig, busy_timeout: std::time::Duration) -> Readers {
        Readers {
            from: ReadFrom::Postgres(Box::new(config.clone())),
            busy_timeout,
            idle: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// A read of the store as it stands, with the library, the earlier
    /// versions', the clock and the evaluator answers the writer holds,
    /// bounded by `until`, its deadline, where it has one: on PostgreSQL its
    /// connection, made for it or kept from an earlier read, closed at the
    /// deadline (ADR-0215).
    pub fn read(
        &self,
        lib: Arc<Library>,
        earlier: Arc<BTreeMap<i64, Library>>,
        now: i64,
        answers: BTreeMap<String, String>,
        until: Option<std::time::Instant>,
    ) -> Stored<Store> {
        let idle = self
            .idle
            .lock()
            .ok()
            .and_then(|mut idle| std::iter::from_fn(|| idle.pop()).find(|c| !c.is_closed()));
        let conn = match idle {
            Some(conn) => {
                conn.set_deadline(until);
                conn
            }
            None => {
                let conn = match (&self.from, until) {
                    (ReadFrom::File(path), _) => Store::read_connection(path)?,
                    (ReadFrom::Postgres(config), Some(until)) => {
                        Connection::postgres_reading(config, until)?
                    }
                    (ReadFrom::Postgres(config), None) => {
                        let conn = Connection::postgres_with(config)?;
                        conn.execute_batch("SET default_transaction_read_only = on")?;
                        conn
                    }
                };
                conn.busy_timeout(self.busy_timeout)?;
                conn
            }
        };
        let mut store = Store::reading(conn, lib, earlier, now, answers)?;
        store.deadline = until;
        Ok(store)
    }

    /// A read ended: its connection kept for the next, up to `IDLE_READERS`.
    pub fn give_back(&self, read: Store) {
        let conn = read.into_connection();
        // one whose database went, or closed at its deadline, is dropped,
        // never handed to the next read; one kept holds no deadline
        if conn.is_closed() {
            return;
        }
        conn.set_deadline(None);
        if let Ok(mut idle) = self.idle.lock()
            && idle.len() < IDLE_READERS
        {
            idle.push(conn);
        }
    }
}

/// What `maintain` was asked to do (`library-api.md` §5, ADR-0100,
/// ADR-0103): prune attempt rows, or idempotency records, older than
/// `before`, or archive events.
#[derive(Clone, Debug, PartialEq)]
pub struct MaintenanceTask {
    pub name: String,
    pub before: i64,
}

/// The built-in module a version was published with: this engine release.
pub const BUILTINS: &str = concat!("objectflow-core ", env!("CARGO_PKG_VERSION"));

/// The commit this core was built from, where its build was told, as a
/// release's build is; recorded beside the release a store is made or
/// upgraded at, so one release's name tells its builds apart (the audit's
/// durability U7).
pub const BUILD_COMMIT: Option<&str> = match option_env!("OBJECTFLOW_COMMIT") {
    Some(c) if !c.is_empty() => Some(c),
    _ => None,
};

impl Store {
    /// An in-memory store for a sandbox, holding the library's types and its
    /// operator, created at `now`.
    pub fn sandbox(lib: Library, now: i64) -> Stored<Store> {
        // in memory, or, where `OBJECTFLOW_SANDBOX_POSTGRES` names a
        // PostgreSQL database, in a schema of its own there, dropped with
        // it, so every test runs on either backend (ADR-0213 decision 1)
        let config = std::env::var(SANDBOX_POSTGRES).unwrap_or_default();
        Store::sandbox_in(
            lib,
            now,
            Some(config.as_str()).filter(|c| !c.trim().is_empty()),
        )
    }

    /// A sandbox's store as `sandbox` makes it, in a schema of its own in
    /// the PostgreSQL database `postgres` names, or in memory where it names
    /// none: a test of what a whole database holds gives it one of its own.
    pub(crate) fn sandbox_in(lib: Library, now: i64, postgres: Option<&str>) -> Stored<Store> {
        let conn = match postgres {
            Some(config) => {
                static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let n = MADE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Connection::postgres_sandbox(config, &crate::db::sandbox_schema(&n.to_string()))?
            }
            None => Connection::open_in_memory()?,
        };
        if conn.backend() == crate::db::Backend::Sqlite {
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        }
        conn.execute_batch(SCHEMA)?;
        if conn.backend() == crate::db::Backend::Postgres {
            conn.execute_batch(PG_SCHEMA)?;
        }
        // the actor's columns an erasure rewrites, indexed beside the
        // schema, whose fingerprint they leave as it was (ADR-0192)
        conn.execute_batch(ACTOR_INDEXES)?;
        conn.execute_batch(EXPORT_INDEXES)?;
        let mut store = Store {
            conn,
            ids: Ids::Numbered,
            lib: Arc::new(lib),
            now,
            answers: BTreeMap::new(),
            attempt_retention: None,
            checkpoint_due: false,
            vacuum_horizon: None,
            group: None,
            batch: None,
            deadline: None,
            stop: None,
            lock_wait: None,
            prepared: None,
            busy: std::cell::Cell::new(BUSY_TIMEOUT),
            restored: None,
            idempotency_retention: None,
            earlier: Arc::new(BTreeMap::new()),
        };
        for t in store.lib.types.values() {
            store.conn.execute_batch(&store.type_ddl(t))?;
        }
        store.create_operator()?;
        store.record_release()?;
        // version 0, the built-ins the store is created with, and version 1,
        // the modules a sandbox's load installs directly (ADR-0155 decision 4)
        let at = timestamp_text(now);
        store.conn.execute(
            "INSERT INTO of_declaration (version, module, source, builtins, published_at, published_by, report) \
             VALUES (0, '', '{}', ?1, ?2, ?1, '{}')",
            params![BUILTINS, at],
        )?;
        let source: serde_json::Map<String, serde_json::Value> = store
            .lib
            .source
            .iter()
            .map(|(n, t)| (n.clone(), serde_json::Value::String(t.clone())))
            .collect();
        store.conn.execute(
            "INSERT INTO of_declaration (version, module, source, source_ref, source_digest, builtins, \
             published_at, published_by, report) VALUES (1, ?1, ?2, 'sandbox:load', ?3, ?4, ?5, ?6, '{}')",
            params![
                store.lib.modules.last().cloned().unwrap_or_default(),
                serde_json::Value::Object(source).to_string(),
                crate::source::digest(&store.lib.source),
                BUILTINS,
                at,
                OPERATOR
            ],
        )?;
        Arc::make_mut(&mut store.lib).version = 1;
        Ok(store)
    }

    /// SQLite's quick check of a store's file read with the write-ahead log
    /// beside it, before anything opens it to write: the first fault it
    /// finds, none where it holds. Its connection carries no log into the
    /// file as it closes, so a check that fails leaves the file and its log
    /// as they were (fourth production review A-16).
    pub fn checked_file(path: &std::path::Path) -> Stored<Option<String>> {
        let conn = looking(path)?;
        let first: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        Ok((first != "ok").then_some(first))
    }

    /// SQLite's quick check of the store's file read with its write-ahead
    /// log: the first fault it finds, none where it holds. It finds the fault
    /// of a copy restored beside another state's `-wal` (third production
    /// review N5).
    #[cfg(test)]
    pub fn quick_check(&self) -> Stored<Option<String>> {
        let first: String = self
            .conn
            .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        Ok((first != "ok").then_some(first))
    }

    /// A deployment's store, one SQLite file (ADR-0174 decision 2): created
    /// where the file holds none, at version 0, with the built-ins and the
    /// operator, its flow to arrive by a published `DeclarationChange`; and
    /// otherwise reopened at its latest version, its library loaded from the
    /// source that version recorded, its clock no earlier than the last time
    /// it recorded. A store another engine release created is refused
    /// (decision 3), since only an upgrade moves a store between releases.
    pub fn open(path: &std::path::Path, now: i64) -> Stored<Store> {
        // a log holding frames, as a process killed leaves it, cut back at
        // the first look, so an erasure's truncation due at the kill is not
        // forgotten (the audit's durability W6b)
        let mut wal = path.as_os_str().to_owned();
        wal.push("-wal");
        let frames = std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0);
        let conn = Connection::open(path)?;
        // a write answered for survives a crash of the process or the machine
        conn.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL;",
        )?;
        // what a write deletes or overwrites, an erasure's personal values
        // among it, is zeroed in the file rather than left in free space
        // (D584)
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
        // the write-ahead log cut back to 64 MiB whenever a checkpoint
        // empties it, so it never stays at many times the store's file
        // (third production review N6)
        conn.execute_batch(&format!("PRAGMA journal_size_limit = {WAL_LIMIT};"))?;
        // another connection's write lock is waited for, not met at once
        // (storage-schema.md §7, ADR-0178 decision 2)
        conn.busy_timeout(BUSY_TIMEOUT)?;
        Store::opened(conn, &path.display().to_string(), frames, now)
    }

    /// A deployment's store on PostgreSQL (ADR-0213): made where the
    /// database holds none, at version 0, as a file is, and otherwise
    /// reopened at its latest version. One service writes it: the store's
    /// connection holds an advisory lock on it for its life, so a second
    /// service on the same store is refused, where a file's `.lock` refuses
    /// it on SQLite, and a crashed one's lock goes with its connection.
    pub fn open_postgres(config: &crate::db::PgConfig, now: i64, create: bool) -> Stored<Store> {
        let conn = Connection::postgres_with(config)?;
        // a database that takes no write refused at the start (durability
        // on PostgreSQL, S6)
        let read_only: bool = conn.query_row(
            "SELECT pg_is_in_recovery() OR current_setting('default_transaction_read_only') = 'on'",
            [],
            |r| r.get(0),
        )?;
        if read_only {
            return Err(StoreError(format!(
                "{config:?} takes no writes, a standby or a database read-only by default: the store's writer needs one it may write"
            )));
        }
        // a database holding no store is made one only when asked, as a
        // file is (ADR-0183 decision 3)
        let holds: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'of_declaration'",
            [],
            |r| r.get(0),
        )?;
        if holds == 0 && !create {
            return Err(StoreError(format!(
                "{config:?} holds no store; --create makes one"
            )));
        }
        let held: bool = conn.query_row(
            "SELECT pg_try_advisory_lock(hashtext('objectflow ' || current_schema()))",
            [],
            |r| r.get(0),
        )?;
        if !held {
            return Err(StoreError(format!(
                "another service holds the store in {config:?}: one service writes a store"
            )));
        }
        conn.busy_timeout(BUSY_TIMEOUT)?;
        // the database it is in, held for the service to compare after a
        // lost connection is opened again
        conn.origin()?;
        // the database the store was last opened in, kept in its counters:
        // one that is not it, a restore or a standby a failover promoted,
        // which may lack the last writes the store answered, is refused
        // unless marked a copy, since no backup on PostgreSQL carries the
        // mark and a copy unmarked would hand out ids, positions and numbers
        // again (durability on PostgreSQL 2, ADR-0207)
        let here: Vec<i64> = conn
            .origin()?
            .unwrap_or_default()
            .split('/')
            .map(|p| p.parse().unwrap_or(0))
            .collect();
        if holds > 0 {
            let was: Vec<i64> = ORIGIN
                .iter()
                .map(|name| {
                    conn.query_row(
                        "SELECT value FROM of_counter WHERE name = ?1",
                        params![name],
                        |r| r.get(0),
                    )
                    .optional()
                })
                .collect::<crate::db::Result<Option<Vec<i64>>>>()?
                .unwrap_or_default();
            let marked: Option<i64> = conn
                .query_row(
                    "SELECT value FROM of_counter WHERE name = ?1",
                    params![COPIED],
                    |r| r.get(0),
                )
                .optional()?;
            if !was.is_empty() && was != here && marked.is_none() {
                return Err(StoreError(format!(
                    "{NOT_ITS_DATABASE}: {config:?} is not the database the store was last opened in, its cluster, timeline and database {} then and {} now: a restore, or a standby a failover promoted, either of which may lack the last writes the store answered; mark it a copy as operate.md says, so the store skips what the live store may have handed out since, and start again",
                    was.iter().map(i64::to_string).collect::<Vec<_>>().join("/"),
                    here.iter()
                        .map(i64::to_string)
                        .collect::<Vec<_>>()
                        .join("/")
                )));
            }
        }
        let due: Option<i64> = if holds == 0 {
            None
        } else {
            conn.query_row(
                "SELECT value FROM of_counter WHERE name = 'vacuum_due'",
                [],
                |r| r.get(0),
            )
            .optional()?
        };
        let mut store = Store::opened(conn, &format!("{config:?}"), due == Some(1), now)?;
        // the database it is in now recorded, a copy's once its restore is
        // done
        for (name, value) in ORIGIN.iter().zip(&here) {
            store.conn.execute(
                "INSERT INTO of_counter (name, value) VALUES (?1, ?2) \
                 ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                params![name, value],
            )?;
        }
        // an erasure's vacuum a service killed before it ran, run now
        if store.checkpoint_due {
            let _ = store.after_erasure(false);
        }
        Ok(store)
    }

    /// A store opened on its connection, its own or made: what a file's
    /// and a PostgreSQL database's opening share.
    fn opened(conn: Connection, at: &str, frames: bool, now: i64) -> Stored<Store> {
        let created: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'of_declaration'",
            [],
            |r| r.get(0),
        )?;
        let builtins = Library::load(&[]).map_err(|e| StoreError(format!("the built-ins: {e}")))?;
        let mut store = Store {
            conn,
            ids: Ids::deployment()?,
            lib: Arc::new(builtins),
            now,
            answers: BTreeMap::new(),
            attempt_retention: None,
            checkpoint_due: false,
            vacuum_horizon: None,
            group: None,
            batch: None,
            deadline: None,
            stop: None,
            lock_wait: None,
            prepared: None,
            busy: std::cell::Cell::new(BUSY_TIMEOUT),
            restored: None,
            idempotency_retention: None,
            earlier: Arc::new(BTreeMap::new()),
        };
        if created == 0 {
            // made in one transaction, so a crash while it is made leaves no
            // half-made store every later start refuses, but none, which a
            // start with --create makes (the audit's durability W11)
            store
                .conn
                .execute_batch(store.conn.begin_sql(Behavior::Immediate))?;
            let made = (|| -> Stored<()> {
                store.conn.execute_batch(SCHEMA)?;
                if store.conn.backend() == crate::db::Backend::Postgres {
                    store.conn.execute_batch(PG_SCHEMA)?;
                }
                store.conn.execute_batch(ACTOR_INDEXES)?;
                store.conn.execute_batch(EXPORT_INDEXES)?;
                for t in store.lib.types.values() {
                    store.conn.execute_batch(&store.type_ddl(t))?;
                }
                store.create_operator()?;
                store.record_release()?;
                store.conn.execute(
                    "INSERT INTO of_declaration (version, module, source, builtins, published_at, published_by, report) \
                     VALUES (0, '', '{}', ?1, ?2, ?1, '{}')",
                    params![BUILTINS, timestamp_text(now)],
                )?;
                Ok(store.conn.execute_batch("COMMIT")?)
            })();
            if let Err(e) = made {
                // one that fails gives the connection up (`roll_back`)
                let _ = store.conn.roll_back("ROLLBACK");
                return Err(e);
            }
            Arc::make_mut(&mut store.lib).version = 0;
            return Ok(store);
        }
        // a store at another release is upgraded first, by a core of this
        // one (storage-schema.md §12, ADR-0177)
        let release = crate::release::store_release(&store.conn)?;
        if release.as_deref() != Some(BUILTINS) {
            return Err(StoreError(format!(
                "{ENGINE_MISMATCH}: {at} is at {}, and this core is {BUILTINS}",
                release.as_deref().unwrap_or("no release")
            )));
        }
        let latest: i64 =
            store
                .conn
                .query_row("SELECT max(version) FROM of_declaration", [], |r| r.get(0))?;
        let mut lib = store
            .library_at(latest)?
            .ok_or_else(|| StoreError(format!("version {latest} recorded no source")))?;
        // the types an earlier version declared and a later one dropped,
        // retired as the publish that dropped them retired them; and each
        // earlier version's library kept, which a read judges a value written
        // under it by and finds an object's moves through (ADR-0244 decision
        // 4)
        let mut earlier = BTreeMap::new();
        for v in (1..latest).rev() {
            if let Some(was) = store.library_at(v)? {
                for (tn, t) in &was.types {
                    if !lib.types.contains_key(tn) && !crate::publish::builtin(tn) {
                        lib.hold_retired(tn.clone(), crate::publish::retired(t));
                    }
                }
                earlier.insert(v, was);
            }
        }
        store.lib = Arc::new(lib);
        store.earlier = Arc::new(earlier);
        // an index the version declares and the store lacks, which a core
        // before D593 never made: made now, since an index changes no answer,
        // only how much of the store a read by it reads
        for t in store.lib.types.values() {
            for ddl in attribute_indexes(&store.lib, t) {
                store.conn.execute_batch(&ddl)?;
            }
        }
        // the actor's columns an erasure rewrites, read by index, which a
        // core before ADR-0192 never made
        store.conn.execute_batch(ACTOR_INDEXES)?;
        // the intervals' and the imported events' indexes an export reads
        // by, which a core before the eleventh production review never made
        store.conn.execute_batch(EXPORT_INDEXES)?;
        // never earlier than the last time the store recorded (decision 4)
        let last: Option<String> =
            store
                .conn
                .query_row("SELECT max(recorded_at) FROM of_event", [], |r| r.get(0))?;
        if let Some(at) = last.as_deref().and_then(parse_timestamp) {
            store.now = store.now.max(at);
        }
        // a copy restored, before anything is handed out (ADR-0207)
        let tx = Transaction::new_unchecked(&store.conn, Behavior::Immediate)?;
        let restored = restore_copy(&tx, store.now)?;
        tx.commit()?;
        store.restored = restored;
        store.checkpoint_due = frames;
        Ok(store)
    }

    /// The actors whose identities are equal but for case (ADR-0195
    /// decision 2): see [`identity_groups`].
    pub fn identity_pairs(&self) -> Stored<Vec<Vec<String>>> {
        identity_groups(&self.conn, &self.lib)
    }

    /// How long its connection waits out another's write lock before a
    /// write meets it as busy (ADR-0178 decision 2).
    pub fn set_busy_timeout(&self, wait: std::time::Duration) -> Stored<()> {
        self.busy.set(wait);
        Ok(self.conn.busy_timeout(wait)?)
    }

    /// A read of a deployment's store beside its writes (ADR-0178): a
    /// connection of its own to the store's file or database, in one read
    /// transaction, so every statement of the read sees one committed state;
    /// the library of the declaration version that state is at, the one given
    /// where they agree, so a read racing a publish reads each row under the
    /// rules it was written under; and the clock and evaluator answers given.
    pub fn reading(
        conn: Connection,
        lib: Arc<Library>,
        earlier: Arc<BTreeMap<i64, Library>>,
        now: i64,
        answers: BTreeMap<String, String>,
    ) -> Stored<Store> {
        conn.execute_batch(conn.begin_sql(Behavior::Deferred))?;
        let mut store = Store {
            conn,
            // a read keeps no object it simulates making
            ids: Ids::Numbered,
            lib,
            now,
            answers,
            attempt_retention: None,
            checkpoint_due: false,
            vacuum_horizon: None,
            group: None,
            batch: None,
            deadline: None,
            stop: None,
            lock_wait: None,
            prepared: None,
            busy: std::cell::Cell::new(BUSY_TIMEOUT),
            restored: None,
            idempotency_retention: None,
            earlier,
        };
        // its first read takes the snapshot the rest of the read sees
        let at = declared_version(&store.conn)?;
        if at != store.lib.version {
            store.lib = Arc::new(
                store
                    .library_at(at)?
                    .ok_or_else(|| StoreError(format!("version {at} recorded no source")))?,
            );
            // and the versions before it, the one it replaced among them
            // (ADR-0244 decision 4)
            store.load_earlier()?;
        }
        Ok(store)
    }

    /// After an erasure commits, the write-ahead log truncated into the
    /// store's file, so the log's earlier frames, which held what it erased,
    /// leave the files as the pages `secure_delete` zeroed do (D584). A
    /// reader holding the log keeps it: the truncation is due again after
    /// the next write, until it completes. Whether it completed.
    pub fn after_erasure(&mut self, erased: bool) -> Stored<bool> {
        self.checkpoint_due |= erased;
        if !self.checkpoint_due {
            return Ok(true);
        }
        // in a group, once the group commits (ADR-0208 decision 3)
        if self.group.is_some() {
            return Ok(false);
        }
        if self.conn.backend() == crate::db::Backend::Postgres {
            if erased || self.vacuum_horizon.is_none() {
                self.vacuum_horizon = Some(self.conn.query_row(
                    "SELECT xid(pg_snapshot_xmax(pg_current_snapshot()))::text",
                    [],
                    |r| r.get(0),
                )?);
            }
            return self.vacuum_erased();
        }
        // tried once, waiting for no reader: a reader holding the log keeps
        // it until it ends, and the truncation stays due after the next
        // write; waiting here, under the writer's lock, would make every
        // write take the busy timeout while any read older than the erasure
        // is open (ERASE-CHECKPOINT)
        self.conn.busy_timeout(std::time::Duration::ZERO)?;
        let tried: crate::db::Result<i64> =
            self.conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0));
        self.conn.busy_timeout(self.busy.get())?;
        let busy = match tried {
            Ok(busy) => busy,
            Err(e) => {
                let e = StoreError::from(e);
                if !e.is_busy() {
                    return Err(e);
                }
                1
            }
        };
        self.checkpoint_due = busy != 0;
        Ok(busy == 0)
    }

    /// An erasure's rewritten values removed from PostgreSQL's data files
    /// (ADR-0213 decision 8): every table of the store vacuumed, so no dead
    /// version of what it rewrote stays in them, and a checkpoint taken
    /// where the role may (`pg_checkpoint`), so the files lose them now
    /// rather than at the next scheduled one. A snapshot older than the
    /// vacuum, a read open when the erasure committed, keeps those versions,
    /// as a SQLite reader keeps the log: the vacuum is then due again after
    /// the next write, until none holds them. A table another vacuum holds,
    /// autovacuum's, is waited for no longer than a lock is, and leaves it
    /// due. Probed 2026-10-17 on PostgreSQL 16.8: three values a vacuum and
    /// a checkpoint left in no table's or TOAST's file, each still in one
    /// segment of the live write-ahead log, which `operate.md` states.
    fn vacuum_erased(&mut self) -> Stored<bool> {
        // the snapshots older than the erasure's commit, which alone may
        // see what it rewrote: one taken since is no holder, so a store
        // read without pause still clears once the reads open at the
        // erasure end
        let horizon = self.vacuum_horizon.clone().unwrap_or_else(|| "0".into());
        // every holder of a snapshot older than the erasure's commit: a
        // session of this database, a standby's feedback through its
        // walsender, which names no database, a replication slot's, and a
        // prepared transaction (personal data on PostgreSQL 5)
        let held: i64 = self.conn.query_row(
            "SELECT (SELECT count(*) FROM pg_stat_activity WHERE pid <> pg_backend_pid() \
               AND backend_xmin IS NOT NULL AND (datname = current_database() OR backend_type = 'walsender') \
               AND age(backend_xmin) > age(?1::text::xid)) \
             + (SELECT count(*) FROM pg_replication_slots WHERE \
               (xmin IS NOT NULL AND age(xmin) > age(?1::text::xid)) \
               OR (catalog_xmin IS NOT NULL AND age(catalog_xmin) > age(?1::text::xid))) \
             + (SELECT count(*) FROM pg_prepared_xacts WHERE database = current_database() \
               AND age(transaction) > age(?1::text::xid))",
            params![horizon],
            |r| r.get(0),
        )?;
        // none removed while one holds them: tried again later, since a
        // vacuum of every table each time would, beside a slot holding for
        // hours, run every few seconds
        if held > 0 {
            self.checkpoint_due = true;
            return Ok(false);
        }
        let tables: Vec<String> = self
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        // index cleanup forced, which VACUUM skips where under 2% of a
        // table's pages hold dead rows, leaving an erased value a live index
        // entry; and each table analysed afresh, since its samples keep
        // erased values readable in `pg_stats` (personal data on PostgreSQL
        // 2, 3)
        let vacuumed = self.conn.execute_batch(&format!(
            "VACUUM (INDEX_CLEANUP ON, ANALYZE) {}",
            tables
                .iter()
                .map(|t| quote(t))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        match vacuumed.map_err(StoreError::from) {
            Ok(()) => {}
            Err(e) if e.is_busy() => {
                self.checkpoint_due = true;
                return Ok(false);
            }
            Err(e) => return Err(e),
        }
        // a role that may not take a checkpoint leaves it to the server's
        // own, at most its checkpoint timeout later
        if let Err(e) = self.conn.execute_batch("CHECKPOINT")
            && !e.is_insufficient_privilege()
        {
            return Err(e.into());
        }
        // what the vacuum left of the log, checked rather than assumed: a
        // reader pinning a page as it ran leaves the page's dead rows whole
        // (personal data on PostgreSQL 5). The log's rows change only by an
        // erasure's or a correction's rewrite, so a dead one there is the
        // erasure's; other tables' rows change with every write, and what an
        // erasure left in them goes with the daily housekeeping's rewrite
        let dead: i64 = self.conn.query_row(
            "SELECT coalesce(sum(n_dead_tup), 0)::bigint FROM pg_stat_user_tables \
             WHERE schemaname = current_schema() AND relname = 'of_event'",
            [],
            |r| r.get(0),
        )?;
        let done = dead == 0;
        self.checkpoint_due = !done;
        if done {
            self.vacuum_horizon = None;
            // the mark the erasure's transaction left, cleared once its
            // vacuum is done, so a service killed before it runs it at its
            // next start (durability on PostgreSQL 5)
            self.conn.execute(
                "UPDATE of_counter SET value = 0 WHERE name = 'vacuum_due'",
                [],
            )?;
        }
        Ok(done)
    }

    /// The write-ahead log carried into the store's file and truncated,
    /// waiting `wait` for the reads still open on it, which a service holding
    /// back its long reads leaves short: whether it completed, an erasure's
    /// truncation, due till then, done with it. Reads that always overlap
    /// would otherwise keep the log growing, and an erasure's frames in it
    /// (fourth production review A-5, A-14).
    pub fn truncate_log(&mut self, wait: std::time::Duration) -> Stored<bool> {
        // PostgreSQL's log is its own; what an erasure left due is its vacuum
        if self.conn.backend() == crate::db::Backend::Postgres {
            return if self.checkpoint_due {
                self.vacuum_erased()
            } else {
                Ok(true)
            };
        }
        self.conn.busy_timeout(wait)?;
        let tried: crate::db::Result<i64> =
            self.conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0));
        self.conn.busy_timeout(self.busy.get())?;
        let busy = match tried {
            Ok(busy) => busy,
            Err(e) => {
                let e = StoreError::from(e);
                if !e.is_busy() {
                    return Err(e);
                }
                1
            }
        };
        if busy == 0 {
            self.checkpoint_due = false;
        }
        Ok(busy == 0)
    }

    /// Whether an erasure's truncation of the log is still due.
    pub fn checkpoint_due(&self) -> bool {
        self.checkpoint_due
    }

    /// The write-ahead log carried into the store's file and truncated, as a
    /// service stopping cleanly leaves it: whether it completed, which a
    /// reader still open prevents.
    pub fn checkpoint(&self) -> Stored<bool> {
        // a database keeps its own log, nothing to carry into a file
        if self.conn.backend() == crate::db::Backend::Postgres {
            return Ok(true);
        }
        let busy: i64 = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        Ok(busy == 0)
    }

    /// A connection for reads of the store's file beside this store's
    /// writes, waiting out a write lock as this one does (ADR-0178).
    pub fn read_connection(path: &std::path::Path) -> Stored<Connection> {
        let conn = Connection::open_with_flags(path, crate::db::OpenFlags::READ_ONLY.one_thread())?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        Ok(conn)
    }

    /// A copy of the store in a file at `path`, as it stands, holding the
    /// same library, earlier versions, clock and evaluators' answers: for
    /// the adversarial harness, which takes a request again on the store as
    /// it was before the request (`adversarial-harness.md` §1). Written for
    /// one request and thrown away, it flushes nothing.
    #[cfg(feature = "harness")]
    pub fn fork(&self, path: &std::path::Path) -> Stored<Store> {
        // on PostgreSQL a copy of the store's schema in one of its own,
        // dropped with it, and `path` unused (ADR-0213)
        let conn = if self.conn.backend() == crate::db::Backend::Postgres {
            self.conn.copied()?
        } else {
            let _ = std::fs::remove_file(path);
            let at = path.to_str().ok_or_else(|| {
                StoreError(format!("{}: not a path SQLite takes", path.display()))
            })?;
            self.conn.execute("VACUUM INTO ?1", params![at])?;
            let conn = Connection::open(path)?;
            conn.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA synchronous = OFF;")?;
            conn
        };
        Ok(Store {
            conn,
            ids: self.ids,
            lib: Arc::clone(&self.lib),
            now: self.now,
            answers: self.answers.clone(),
            attempt_retention: self.attempt_retention,
            checkpoint_due: false,
            vacuum_horizon: None,
            group: None,
            batch: None,
            deadline: None,
            stop: None,
            lock_wait: None,
            prepared: None,
            busy: std::cell::Cell::new(BUSY_TIMEOUT),
            restored: None,
            idempotency_retention: self.idempotency_retention,
            earlier: Arc::clone(&self.earlier),
        })
    }

    /// Every object but `kept` removed from a copy, as if the store had
    /// never held it, its rows, sets, intervals, write index, external
    /// identifiers and admissions with it, the log kept: for the
    /// adversarial harness, which decides a request again over what its
    /// record says it read (`adversarial-harness.md` §1).
    #[cfg(feature = "harness")]
    pub fn keep_only(&mut self, kept: &BTreeSet<String>) -> Stored<()> {
        self.conn.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS kept (id TEXT PRIMARY KEY); DELETE FROM kept;",
        )?;
        for id in kept {
            self.conn
                .execute("INSERT OR IGNORE INTO kept (id) VALUES (?1)", params![id])?;
        }
        let tables: Vec<String> = {
            let mut stmt = self.conn.prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND (substr(name, 1, 2) = 't_' \
                 OR name IN ('of_object', 'of_interval', 'of_attribute_write', 'of_external_id', 'of_admission'))",
            )?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            rows.collect::<Result<_, _>>()?
        };
        for name in tables {
            let columns: Vec<String> = {
                let mut stmt = self
                    .conn
                    .prepare(&format!("PRAGMA table_info({})", quote(&name)))?;
                let rows = stmt.query_map([], |r| r.get(1))?;
                rows.collect::<Result<_, _>>()?
            };
            let column = if columns.iter().any(|c| c == "object_id") {
                "object_id"
            } else if columns.iter().any(|c| c == "id") {
                "id"
            } else {
                continue;
            };
            self.conn.execute(
                &format!(
                    "DELETE FROM {} WHERE {column} NOT IN (SELECT id FROM kept)",
                    quote(&name)
                ),
                [],
            )?;
        }
        Ok(())
    }

    /// A read's connection back, its transaction ended, for the next read.
    pub fn into_connection(self) -> Connection {
        // one that fails gives the connection up (`roll_back`), and the
        // pool drops a connection that says it is lost
        let _ = self.conn.roll_back("ROLLBACK");
        self.conn
    }

    /// What a read beside it shares of it: the library and the earlier
    /// versions' (ADR-0178).
    pub fn shared(&self) -> (Arc<Library>, Arc<BTreeMap<i64, Library>>) {
        (Arc::clone(&self.lib), Arc::clone(&self.earlier))
    }

    /// Which database the store is on (ADR-0213).
    pub fn backend(&self) -> crate::db::Backend {
        self.conn.backend()
    }

    /// The DDL of a type's table and its set tables (§3, §3.3).
    fn type_ddl(&self, t: &Type) -> String {
        let parts = table_parts(&self.lib, t, false);
        parts.create(&table(&t.name), &[])
    }

    /// The release that creates the store, its first row of the release
    /// table, installed by its operator (`storage-schema.md` §6).
    fn record_release(&self) -> Stored<()> {
        self.conn.execute(
            "INSERT INTO of_engine_release (seq, release, installed_at, installed_by, commit_id) VALUES (1, ?1, ?2, ?3, ?4)",
            params![BUILTINS, timestamp_text(self.now), OPERATOR, BUILD_COMMIT],
        )?;
        Ok(())
    }

    /// The store's first actor, the operator (ADR-0126), in the transaction
    /// that creates the store.
    fn create_operator(&self) -> Stored<()> {
        let at = timestamp_text(self.now);
        let tx = &self.conn;
        tx.execute(
            "INSERT INTO of_object (id, type, created_at, created_by_kind, recorded_from) VALUES (?1, 'Operator', ?2, 'human', ?2)",
            params![OPERATOR, at],
        )?;
        let position = next(tx, "position")?;
        let txn = next(tx, "txn")?;
        tx.execute(
            "INSERT INTO of_event (position, txn, object_id, object_seq, transition, from_state, to_state, changes_state, \
             source, actor_id, actor_kind, declaration_version, taint_version, recorded_at, occurred_at, payload, reads, \
             context) \
             VALUES (?1, ?2, ?3, 1, 'install', NULL, 'ACTIVE', 1, 'observed', ?3, 'human', 0, 0, ?4, ?4, ?6, '{}', ?5)",
            // its own act, the context naming the release that created the
            // store, under version 0, which the same step installs
            // (storage-schema.md §6, ADR-0134); what it wrote, its identity
            // (ADR-0209 decision 1)
            params![
                position,
                txn,
                OPERATOR,
                at,
                format!("store-creation:{BUILTINS}"),
                serde_json::json!({ "wrote": { "identity": OPERATOR } }).to_string()
            ],
        )?;
        tx.execute(
            "INSERT INTO t_operator (id, state, version, declaration_version, last_event, identity) VALUES (?1, 'ACTIVE', 1, 0, ?2, ?1)",
            params![OPERATOR, position],
        )?;
        Ok(())
    }

    /// The indexes a rebuild covers, and the last erasure's position it
    /// covers (ADR-0204 decision 9.5): every index the store's tables
    /// carry, its own and its types', none of SQLite's own, by name, so an
    /// erased value an index page's free space kept is gone once each is
    /// rebuilt; none where no erasure has been recorded since the last
    /// rebuild. Refused, as `maintain` is, for an actor the store does not
    /// know or whose object is in a state it does not act in (ADR-0241).
    pub fn indexes_to_rebuild(
        &mut self,
        actor: &str,
    ) -> Stored<Result<(Vec<String>, i64), &'static str>> {
        {
            let world = self.snapshot()?;
            match crate::request::active(resolve_actor(&world, actor)?) {
                Ok(_) => {}
                Err(Verdict::Unsatisfied { clause, .. }) if clause == "actor_active" => {
                    return Ok(Err("actor_active"));
                }
                Err(_) => return Ok(Err("actor_known")),
            }
        }
        let covered: i64 = self
            .conn
            .query_row(
                "SELECT value FROM of_counter WHERE name = ?1",
                params![INDEXES_REBUILT],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let erased: i64 = self.conn.query_row(
            "SELECT COALESCE(max(position), 0) FROM of_event WHERE source = 'erased'",
            [],
            |r| r.get(0),
        )?;
        if erased <= covered {
            return Ok(Ok((Vec::new(), covered)));
        }
        // on PostgreSQL every table, written anew with its indexes, those
        // backing keys among them, and the planner's samples last, which the
        // tables' rewrite leaves old rows of: a vacuum frees what an erasure
        // rewrote without zeroing it, and `REINDEX "name"` is a statement
        // PostgreSQL refuses (ADR-0213 decision 8, personal data on
        // PostgreSQL 1 and 4)
        if self.conn.backend() == crate::db::Backend::Postgres {
            let mut names = self
                .conn
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            names.push(PLANNER_SAMPLES.to_string());
            return Ok(Ok((names, erased)));
        }
        let names = self
            .conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL ORDER BY name",
            )?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Ok((names, erased)))
    }

    /// One index rebuilt, in a transaction of its own, so a rebuild of
    /// every index holds the writer for one at a time (ADR-0204 decision
    /// 9.5): its pages written anew, and the old ones freed, which
    /// `secure_delete` zeroes.
    pub fn rebuild_index(&mut self, name: &str) -> Stored<()> {
        // on PostgreSQL a table, outside a transaction, where VACUUM runs
        // alone: its exclusive lock waited for up to the busy timeout, as
        // the reads holding it end
        if self.conn.backend() == crate::db::Backend::Postgres {
            let target = if name == PLANNER_SAMPLES {
                "pg_catalog.pg_statistic".to_string()
            } else {
                quote(name)
            };
            self.conn.execute_batch(&format!("VACUUM FULL {target}"))?;
            return Ok(());
        }
        let (tx, _) = begin_write!(self);
        tx.execute_batch(&format!("REINDEX {}", quote(name)))?;
        tx.commit()?;
        Ok(())
    }

    /// The erasures a rebuild covered, through the position given, recorded
    /// so the next finds nothing to do until another erasure.
    pub fn indexes_rebuilt(&mut self, through: i64) -> Stored<()> {
        let (tx, _) = begin_write!(self);
        tx.execute(
            "INSERT INTO of_counter (name, value) VALUES (?1, ?2) \
             ON CONFLICT (name) DO UPDATE SET value = max(of_counter.value, excluded.value)",
            params![INDEXES_REBUILT, through],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Which of the file hashes given the store still holds, in the order
    /// given: each written in any value it keeps, an object's or a part's,
    /// an event's payload, a proposal's inputs, an attempt's or a legacy
    /// entry's, a value an erasure redacted holding it no longer. The
    /// application asks it of its blob store's inventory, after an erasure
    /// or on a schedule, and deletes the bytes of each hash it does not
    /// name: the engine reads, streams and deletes no bytes, and keeps no
    /// erased hash to say which (ADR-0211 decision 1). A hash in the log
    /// keeps its bytes, the log being permanent; and every place a value is
    /// kept is read, the store's own tables among them, since a hash wrongly
    /// held only delays a deletion where one wrongly freed loses a file
    /// history shows. One pass over the store's text, whatever the count
    /// given, ending once each is found; refused, naming the generated
    /// guard, for an actor the store does not know or one in a state it
    /// does not act in, as `maintain` is.
    pub fn referenced(
        &self,
        actor: &str,
        hashes: &[String],
    ) -> Stored<Result<Vec<String>, &'static str>> {
        {
            let world = self.snapshot()?;
            match crate::request::active(resolve_actor(&world, actor)?) {
                Ok(_) => {}
                Err(Verdict::Unsatisfied { clause, .. }) if clause == "actor_active" => {
                    return Ok(Err("actor_active"));
                }
                Err(_) => return Ok(Err("actor_known")),
            }
        }
        let wanted: BTreeSet<&str> = hashes.iter().map(String::as_str).collect();
        let mut held: BTreeSet<String> = BTreeSet::new();
        let tables: Vec<String> = self
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        'tables: for t in &tables {
            if held.len() == wanted.len() {
                break;
            }
            // the columns that may hold text, a value's JSON among them
            let columns: Vec<String> = self
                .conn
                .prepare("SELECT name, type FROM pragma_table_info(?1)")?
                .query_map([t], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter(|(_, ty)| ty.is_empty() || ty.eq_ignore_ascii_case("TEXT"))
                .map(|(c, _)| c)
                .collect();
            if columns.is_empty() {
                continue;
            }
            let read = columns
                .iter()
                .map(|c| quote(c))
                .collect::<Vec<_>>()
                .join(", ");
            let holding = columns
                .iter()
                .map(|c| format!("instr({}, 'sha256:') > 0", quote(c)))
                .collect::<Vec<_>>()
                .join(" OR ");
            let mut st = self
                .conn
                .prepare(&format!("SELECT {read} FROM {} WHERE {holding}", quote(t)))?;
            let mut rows = st.query([])?;
            while let Some(row) = rows.next()? {
                for i in 0..columns.len() {
                    if let Ok(Some(text)) = row.get::<_, Option<String>>(i) {
                        for h in hashes_in(&text) {
                            if wanted.contains(h) {
                                held.insert(h.to_string());
                            }
                        }
                    }
                }
                if held.len() == wanted.len() {
                    break 'tables;
                }
            }
        }
        Ok(Ok(hashes
            .iter()
            .filter(|h| held.contains(h.as_str()))
            .cloned()
            .collect()))
    }

    /// `maintain` (`DESIGN.md` §10): prunes attempt rows recorded before
    /// `before`, adding each to its day's count in the rollup, which the
    /// `attempt_counts` source reads with the rows that remain; or deletes the
    /// idempotency records applied before it, after which a retry under a
    /// pruned key is a new request. It refuses, as a value, an actor the store
    /// does not know or one not in a state it acts in, a task it does not know,
    /// a store built with no retention for the task, and a `before` inside the
    /// retention; it changes no governed state or history, and returns the
    /// rows it moved or removed. Archiving events, a tiering of the log a
    /// single SQLite file has none of, is not run.
    pub fn maintain(
        &mut self,
        actor: &str,
        task: &MaintenanceTask,
    ) -> Stored<Result<Result<i64, &'static str>, NotRun>> {
        // an actor the store knows, its object in a state it acts in, as a
        // request's is (DESIGN.md §6 step 1); who may maintain is the upper
        // layer's to decide, never a capability the store holds (DESIGN.md
        // §10, ADR-0114, ADR-0183 decision 5)
        {
            let world = self.snapshot()?;
            match crate::request::active(resolve_actor(&world, actor)?) {
                Ok(_) => {}
                Err(Verdict::Unsatisfied { clause, .. }) if clause == "actor_active" => {
                    return Ok(Ok(Err("actor_active")));
                }
                Err(_) => return Ok(Ok(Err("actor_known"))),
            }
        }
        let retention = match task.name.as_str() {
            "prune_attempts" => self.attempt_retention,
            "prune_idempotency" => self.idempotency_retention,
            "archive_events" => {
                return Ok(Err(NotRun::Unsupported(
                    "archiving events, which a single SQLite file has no tier for".into(),
                )));
            }
            _ => return Ok(Ok(Err("unknown_task"))),
        };
        // a store given no retention for the task prunes nothing, which a
        // refusal says rather than one inside a retention it does not have
        // (second production review, minor)
        match retention {
            None => return Ok(Ok(Err("no_retention"))),
            Some(kept) if task.before <= self.now - kept => {}
            Some(_) => return Ok(Ok(Err("inside_retention"))),
        }
        let before = timestamp_text(task.before);
        let (tx, _) = begin_write!(self);
        release_held(&tx)?;
        let moved = if task.name == "prune_attempts" {
            // each row's day, as the rollup keys it: its recorded time's UTC
            // calendar day
            tx.execute(
                "INSERT INTO of_attempt_rollup (day, object_id, verdict, type, transition, clause, remedy, \
                 actor_kind, enforced, flagged, declaration_version, count) \
                 SELECT substr(at, 1, 10), COALESCE(object_id, ''), verdict, COALESCE(type, ''), \
                 COALESCE(transition, ''), COALESCE(clause, ''), remedy, actor_kind, enforced, flagged, \
                 declaration_version, COUNT(*) FROM of_attempt WHERE at < ?1 \
                 GROUP BY 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 \
                 ON CONFLICT (day, type, object_id, verdict, transition, clause, remedy, actor_kind, enforced, \
                 flagged, declaration_version) DO UPDATE SET count = of_attempt_rollup.count + excluded.count",
                params![before],
            )?;
            tx.execute("DELETE FROM of_attempt WHERE at < ?1", params![before])?
        } else {
            tx.execute(
                "DELETE FROM of_idempotency WHERE applied_at < ?1",
                params![before],
            )?
        };
        tx.commit()?;
        Ok(Ok(Ok(i64::try_from(moved).unwrap_or(i64::MAX))))
    }

    /// A refused request's row of the attempt log, in a short transaction of
    /// its own after the request's rolled back (`DESIGN.md` §6,
    /// `storage-schema.md` §6).
    pub fn record_attempt(&mut self, a: &Attempt) -> Stored<()> {
        // in a batch, held until the batch is rolled back, which it is
        // where a request of it is refused, and written after (ADR-0228
        // decision 6)
        if let Some(b) = &mut self.batch {
            b.attempt = Some(a.clone());
            return Ok(());
        }
        // in a group, on a savepoint of its transaction (ADR-0208 decision
        // 2)
        if self.group.is_some() {
            let a = held_named(&self.conn, a)?;
            self.conn.execute_batch("SAVEPOINT attempt")?;
            release_held(&self.conn)?;
            next(&self.conn, "txn")?;
            insert_attempt(
                &self.conn,
                &a,
                "(SELECT value FROM of_counter WHERE name = 'txn')",
            )?;
            self.conn.execute_batch("RELEASE attempt")?;
            return Ok(());
        }
        let (tx, _) = begin_write!(self);
        let a = held_named(&tx, a)?;
        release_held(&tx)?;
        next(&tx, "txn")?;
        insert_attempt(&tx, &a, "(SELECT value FROM of_counter WHERE name = 'txn')")?;
        tx.commit()?;
        Ok(())
    }

    /// The store's connection, for a test reading a table no operation
    /// returns.
    #[cfg(test)]
    pub(crate) fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Every object, as a request reads them.
    pub fn snapshot(&self) -> Stored<World<'_>> {
        let mut world = snapshot(&self.conn, &self.lib, &self.earlier, self.now)?;
        world.deadline = self.deadline;
        world.stop = self.stop.clone();
        Ok(world)
    }

    /// Every earlier version's library loaded, those already loaded kept:
    /// a request's world reads them where an erasure decides what was
    /// personal (ADR-0146 decision 2). Version 0 holds the built-ins, which
    /// every version holds as well.
    pub fn load_earlier(&mut self) -> Stored<()> {
        for v in 1..self.lib.version {
            if self.earlier.contains_key(&v) {
                continue;
            }
            if let Some(lib) = self.library_at(v)? {
                Arc::make_mut(&mut self.earlier).insert(v, lib);
            }
        }
        Ok(())
    }

    /// What a decision would be on the store as it stands, never written,
    /// not even the numbers it drew: a check's simulation (`library-api.md`
    /// §6, ADR-0054).
    pub fn simulate<T>(
        &mut self,
        decide: impl FnOnce(&World<'_>, &mut Allocator) -> T,
    ) -> Result<T, StoreError> {
        // a savepoint, so it runs as well inside a read's transaction,
        // where a read connection holds one (ADR-0178), and is undone
        let sp = self.conn.savepoint()?;
        let world = snapshot(&sp, &self.lib, &self.earlier, self.now)?;
        let mut alloc = Allocator::read(&sp, self.ids)?;
        let out = decide(&world, &mut alloc);
        drop(world);
        sp.finish()?;
        Ok(out)
    }

    /// A subscription's progress moved to a cursor, back as well as forward:
    /// runtime state, written beside the log and never in it, so it is not
    /// versioned and emits no event (`DESIGN.md` §7). A subscription the
    /// store does not hold is refused as `unknown` and a revoked one as
    /// `revoked`, each a value (`library-api.md` §6).
    pub fn acknowledge(&mut self, subscription: &str, cursor: i64) -> Stored<Option<String>> {
        let refusal = {
            let world = self.snapshot()?;
            match world.get(subscription)? {
                Some(s) if s.type_ == crate::model::SUBSCRIPTION && s.state == "REVOKED" => {
                    Some("revoked".to_string())
                }
                // a cursor of the log's, from 0, which replays it from the
                // start, to its last position (fourth production review
                // A-12), and none in a gap a restore skipped, which the copy
                // never saw (ADR-0207 decision 5)
                Some(s) if s.type_ == crate::model::SUBSCRIPTION => (cursor < 0
                    || cursor > world.last_position()?
                    || world.skipped_position(cursor)?)
                .then(|| "invalid_cursor".to_string()),
                _ => Some("unknown".to_string()),
            }
        };
        if refusal.is_some() {
            return Ok(refusal);
        }
        // written as a request is, its retries waiting out another process's
        // lock, and refused `stale` past them (the audit's durability W8b)
        let now = timestamp_text(self.now);
        let written = (|| -> Stored<()> {
            let (tx, _) = begin_write!(self);
            tx.execute(
                "INSERT INTO of_subscription_position (subscription_id, acknowledged, acknowledged_at) \
                 VALUES (?1, ?2, ?3) ON CONFLICT (subscription_id) DO UPDATE SET \
                 acknowledged = excluded.acknowledged, acknowledged_at = excluded.acknowledged_at",
                params![subscription, cursor.to_string(), now],
            )?;
            tx.commit()?;
            Ok(())
        })();
        match written {
            Ok(()) => Ok(None),
            Err(e) if e.is_busy() => Ok(Some("stale".to_string())),
            Err(e) => Err(e),
        }
    }

    /// Decide on a snapshot and write what the decision changed, in one
    /// transaction: the request path's frame (`DESIGN.md` §6).
    pub fn transact<T, E>(
        &mut self,
        decide: impl FnOnce(&World<'_>, &mut Allocator) -> Result<(T, Option<Change>), E>,
    ) -> Result<Result<T, E>, StoreError> {
        if self.group.is_some() {
            return self.transact_grouped(decide);
        }
        // the library of the version the store is at, inside the write's
        // transaction, which another process may have published since this
        // one read it (ADR-0178 decision 3)
        let mut reloaded = false;
        let (tx, retries) = loop {
            let (tx, retries) = begin_write!(self);
            let at = declared_version(&tx)?;
            if at == self.lib.version || reloaded {
                break (tx, retries);
            }
            tx.rollback()?;
            self.lib = Arc::new(
                self.library_at(at)?
                    .ok_or_else(|| StoreError(format!("version {at} recorded no source")))?,
            );
            // and the versions before it (ADR-0244 decision 4)
            self.load_earlier()?;
            reloaded = true;
        };
        let world = snapshot(&tx, &self.lib, &self.earlier, self.now)?;
        let mut alloc = Allocator::read(&tx, self.ids)?;
        let decided = decide(&world, &mut alloc);
        drop(world);
        match decided {
            Ok((answer, Some(mut change))) => {
                change.retries = retries;
                alloc.write(&tx)?;
                alloc.write_sequences(&tx)?;
                write(&tx, &self.lib, &self.earlier, &change)?;
                tx.commit()?;
                Ok(Ok(answer))
            }
            Ok((answer, None)) => {
                // a refused request writes nothing but the numbers it drew,
                // which are not reused (flow-format.md §4.12)
                tx.rollback()?;
                if !alloc.drawn.is_empty() {
                    let (tx, _) = begin_write!(self);
                    alloc.write_sequences(&tx)?;
                    tx.commit()?;
                }
                Ok(Ok(answer))
            }
            Err(e) => {
                tx.rollback()?;
                Ok(Err(e))
            }
        }
    }

    /// A request's transaction in a group (ADR-0208 decision 2): a
    /// savepoint of the group's, released where the request applies and
    /// rolled back where it does not, the numbers a refusal drew kept on a
    /// savepoint of their own. A store error leaves the savepoint open,
    /// for the group to be rolled back whole (decision 4).
    fn transact_grouped<T, E>(
        &mut self,
        decide: impl FnOnce(&World<'_>, &mut Allocator) -> Result<(T, Option<Change>), E>,
    ) -> Result<Result<T, E>, StoreError> {
        let retries = self.group.as_ref().map_or(0, |g| g.retries);
        self.conn.execute_batch("SAVEPOINT request")?;
        let world = snapshot(&self.conn, &self.lib, &self.earlier, self.now)?;
        let mut alloc = Allocator::read(&self.conn, self.ids)?;
        let decided = decide(&world, &mut alloc);
        drop(world);
        // a batch keeps every number drawn past its rollback, applied or
        // refused, the last of each sequence and scope (ADR-0228 decision 6)
        if let Some(b) = &mut self.batch {
            for key in &alloc.drawn {
                let drawn = alloc.sequences.get(key).copied().unwrap_or(0);
                let last = b.draws.entry(key.clone()).or_insert(drawn);
                *last = (*last).max(drawn);
            }
        }
        match decided {
            Ok((answer, Some(mut change))) => {
                change.retries = retries;
                // each event of a batch's request names the batch, by its
                // first event's position (ADR-0228 decision 7)
                if let Some(b) = &mut self.batch
                    && let Some(own) = change.writes.iter().map(|(_, _, e)| e.position).min()
                {
                    let first = *b.first.get_or_insert(own);
                    for (_, _, e) in &mut change.writes {
                        e.batch = Some(first);
                    }
                }
                alloc.write(&self.conn)?;
                alloc.write_sequences(&self.conn)?;
                write(&self.conn, &self.lib, &self.earlier, &change)?;
                self.conn.execute_batch("RELEASE request")?;
                if let Some(g) = &mut self.group {
                    g.applied += 1;
                }
                Ok(Ok(answer))
            }
            Ok((answer, None)) => {
                // a refused request writes nothing but the numbers it drew,
                // which are not reused (flow-format.md §4.12)
                self.conn
                    .roll_back("ROLLBACK TO request; RELEASE request")?;
                if !alloc.drawn.is_empty() {
                    self.conn.execute_batch("SAVEPOINT drawn")?;
                    alloc.write_sequences(&self.conn)?;
                    self.conn.execute_batch("RELEASE drawn")?;
                }
                Ok(Ok(answer))
            }
            Err(e) => {
                self.conn
                    .roll_back("ROLLBACK TO request; RELEASE request")?;
                Ok(Err(e))
            }
        }
    }

    /// A group of requests begun (ADR-0208): one write transaction, its
    /// lock waited for as a request's is, at the version the store is at;
    /// each request of the group then runs on a savepoint of it, until
    /// [`Store::commit_group`] commits them with one flush or
    /// [`Store::abort_group`] rolls them back.
    pub fn begin_group(&mut self) -> Stored<()> {
        if self.group.is_some() {
            return Err(StoreError("a group of requests is already open".into()));
        }
        let mut retries = 0;
        loop {
            match self
                .conn
                .execute_batch(self.conn.begin_sql(Behavior::Immediate))
            {
                Ok(()) => {
                    if let Some(w) = &self.lock_wait {
                        w.store(0, std::sync::atomic::Ordering::SeqCst);
                    }
                    break;
                }
                Err(e) if is_busy(&e) && retries < BUSY_RETRIES => {
                    if let Some(w) = &self.lock_wait {
                        let _ = w.compare_exchange(
                            0,
                            millis_now(),
                            std::sync::atomic::Ordering::SeqCst,
                            std::sync::atomic::Ordering::SeqCst,
                        );
                    }
                    retries += 1;
                }
                Err(e) if is_busy(&e) => {
                    return Err(StoreError(format!(
                        "{BUSY}: the store's write lock was held past the busy timeout {} times",
                        retries + 1
                    )));
                }
                Err(e) => return Err(StoreError::from(e)),
            }
        }
        // the library of the version the store is at, which another process
        // may have published since this one read it (ADR-0178 decision 3)
        let reloaded = (|| -> Stored<()> {
            let at = declared_version(&self.conn)?;
            if at != self.lib.version {
                self.lib = Arc::new(
                    self.library_at(at)?
                        .ok_or_else(|| StoreError(format!("version {at} recorded no source")))?,
                );
                // and the versions before it (ADR-0244 decision 4)
                self.load_earlier()?;
            }
            Ok(())
        })();
        if let Err(e) = reloaded {
            let _ = self.conn.roll_back("ROLLBACK");
            return Err(e);
        }
        self.group = Some(Group {
            retries,
            applied: 0,
        });
        Ok(())
    }

    /// The group committed with one flush, every request in it answered
    /// only after, and how many it applied (ADR-0208 decision 1); the log's
    /// cut an erasure in it asked for tried once it has. A commit that
    /// fails rolls the group back and is answered as an error, each request
    /// to be run again alone (decision 4).
    pub fn commit_group(&mut self) -> Stored<usize> {
        let Some(g) = self.group.take() else {
            return Ok(0);
        };
        if let Err(e) = self.conn.execute_batch("COMMIT") {
            // a commit that fails may leave the transaction open (SQLite's
            // busy commit does): rolled back, or the connection given up
            let _ = self.conn.roll_back("ROLLBACK");
            return Err(StoreError::from(e));
        }
        GROUPS.with(|n| n.set(n.get() + 1));
        // committed whatever the cut does: one that fails stays due, tried
        // again after the next write, never answering the group's requests
        // with an error after their commit
        let _ = self.after_erasure(false);
        Ok(g.applied)
    }

    /// A batch of requests begun (ADR-0228 decision 5): one write
    /// transaction, as a group's, each request then on a savepoint of it,
    /// until [`Store::commit_batch`] commits all of them or
    /// [`Store::abort_batch`] rolls all of them back.
    pub fn begin_batch(&mut self) -> Stored<()> {
        self.begin_group()?;
        self.batch = Some(Batch::default());
        Ok(())
    }

    /// A batch's key recorded in its open transaction, beside its first
    /// event, with every verdict it answered (ADR-0228 decision 8).
    pub fn record_batch_key(
        &mut self,
        actor: &str,
        key: &str,
        digest: &str,
        verdicts: &serde_json::Value,
    ) -> Stored<()> {
        let first = self.batch.as_ref().and_then(|b| b.first);
        self.conn.execute(
            "INSERT INTO of_idempotency (actor_id, key, request_digest, first_position, verdict, applied_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![actor, key, digest, first, verdicts.to_string(), timestamp_text(self.now)],
        )?;
        Ok(())
    }

    /// The batch committed, every request in it at once (ADR-0228
    /// decision 6); a commit that fails rolls it back and is an error.
    pub fn commit_batch(&mut self) -> Stored<()> {
        self.batch = None;
        self.commit_group().map(|_| ())
    }

    /// The batch rolled back with nothing of it kept, not the numbers it
    /// drew nor its refused request's row: a batch's check, which writes
    /// nothing (ADR-0228 decision 12). A rollback that fails gives the
    /// connection up, as a batch's does.
    pub fn discard_batch(&mut self) -> Stored<()> {
        self.batch = None;
        self.abort_group();
        if self.conn.is_closed() {
            return Err(StoreError(
                "the check's rollback failed, so the store's connection was given up".into(),
            ));
        }
        Ok(())
    }

    /// The batch's refused request's row keeping each input it holds as the
    /// request sent it: a lid where it named an object an earlier request
    /// of the batch made, which the rollback unmakes, not that object's id
    /// (ADR-0238 decision 4). An input the row withholds stays withheld.
    pub(crate) fn keep_sent_inputs(&mut self, sent: &BTreeMap<String, serde_json::Value>) {
        let held = self
            .batch
            .as_mut()
            .and_then(|b| b.attempt.as_mut())
            .and_then(|a| a.request_values.get_mut("inputs"))
            .and_then(serde_json::Value::as_object_mut);
        for (k, v) in held.into_iter().flatten() {
            if let Some(as_sent) = sent.get(k) {
                *v = as_sent.clone();
            }
        }
    }

    /// The batch rolled back, every request in it, and what a refused
    /// request keeps written after, each in a transaction of its own: the
    /// numbers its requests drew and the refused request's attempt row
    /// (ADR-0228 decision 6). A rollback that fails gives the connection
    /// up (ADR-0228 decision 1), and nothing more is written.
    pub fn abort_batch(&mut self, refused: Option<usize>) -> Stored<()> {
        let kept = self.batch.take();
        self.abort_group();
        if self.conn.is_closed() {
            return Err(StoreError(
                "the batch's rollback failed, so the store's connection was given up".into(),
            ));
        }
        let Some(kept) = kept else {
            return Ok(());
        };
        if !kept.draws.is_empty() {
            let (tx, _) = begin_write!(self);
            for ((name, scope), last) in &kept.draws {
                tx.execute(
                    "INSERT INTO of_sequence (name, scope_key, next_value) VALUES (?1, ?2, ?3) \
                     ON CONFLICT (name, scope_key) DO UPDATE SET next_value = \
                     CASE WHEN excluded.next_value > of_sequence.next_value \
                     THEN excluded.next_value ELSE of_sequence.next_value END",
                    params![name, scope, last + 1],
                )?;
            }
            tx.commit()?;
        }
        if let Some(mut a) = kept.attempt {
            a.batch_index = refused.and_then(|i| i64::try_from(i).ok());
            self.record_attempt(&a)?;
        }
        Ok(())
    }

    /// The group rolled back, nothing of it kept (ADR-0208 decision 4). A
    /// rollback that fails gives the connection up (`Connection::roll_back`),
    /// so no request after runs in the transaction it leaves open, where on
    /// PostgreSQL its begin only warned and its commit committed the
    /// group's writes with its own; the store is then opened again, as for
    /// a lost connection, or on SQLite served no more until a restart.
    pub fn abort_group(&mut self) {
        if self.group.take().is_some() && !self.conn.is_autocommit() {
            let _ = self.conn.roll_back("ROLLBACK");
        }
    }

    /// The database a store on PostgreSQL was opened in, as
    /// [`crate::db::Connection::origin`] names it; none on SQLite.
    pub fn database_origin(&self) -> Option<String> {
        self.conn.held_origin()
    }

    /// Whether the store's connection to its database is lost, which a
    /// statement that met the loss tells, or given up after a rollback that
    /// failed (`Connection::discard`), the one way on SQLite.
    pub fn connection_lost(&self) -> bool {
        self.conn.is_closed()
    }

    /// Whether a group of requests is open.
    #[cfg(test)]
    pub fn grouped(&self) -> bool {
        self.group.is_some()
    }

    /// A change's approval (`publish-and-import.md` §1 step 5, ADR-0155):
    /// refused as `stale` where the change moved since its approver read it,
    /// and as `current`, `fatal`, `impact_unchanged` or `decision_unresolved`
    /// where its dry run, recomputed at the attached report's `now`, says so;
    /// otherwise the version installed in one transaction, with the report it
    /// was decided on.
    pub fn publish(
        &mut self,
        actor: &str,
        change: &str,
        expected_version: i64,
    ) -> Stored<Result<(Verdict, Option<PublishReport>), NotRun>> {
        let decided = self.publish_decided(actor, change, expected_version)?;
        // a refused approval is a row of the attempt log, as every refused
        // request is, its transition `publish` on the change (the audit's
        // write path A-02)
        if let Ok((v, _)) = &decided
            && !matches!(v, Verdict::Satisfied { .. })
        {
            let attempt = {
                let world = self.snapshot()?;
                let asked = crate::request::Request {
                    transition: "publish".into(),
                    actor: actor.to_string(),
                    object_id: Some(change.to_string()),
                    type_: None,
                    inputs: BTreeMap::new(),
                    occurred_at: None,
                    propose: false,
                    expires_at: None,
                    expected_version: Some(expected_version),
                    target_version: None,
                    principal: None,
                    idempotency_key: None,
                    context: None,
                };
                crate::request::refused_attempt(&world, &asked, v, &Default::default())?
            };
            self.record_attempt(&attempt)?;
        }
        Ok(decided)
    }

    fn publish_decided(
        &mut self,
        actor: &str,
        change: &str,
        expected_version: i64,
    ) -> Stored<Result<(Verdict, Option<PublishReport>), NotRun>> {
        let world = self.snapshot()?;
        let refusal = |v: Verdict| Ok(Ok((v, None)));
        let unreachable = |clause: &str| Verdict::Unsatisfied {
            clause: clause.into(),
            remedy: Some(Remedy::UnreachableFromHere),
        };
        let who = match crate::request::active(resolve_actor(&world, actor)?) {
            Ok(who) => who,
            Err(v) => return refusal(v),
        };
        let Some(c) = world.get(change)?.filter(|c| c.type_ == DECLARATION_CHANGE) else {
            return refusal(Verdict::NotFound);
        };
        if c.state != "SUBMITTED" {
            return refusal(Verdict::Unavailable {
                state: c.state.clone(),
            });
        }
        if c.version != expected_version {
            return refusal(Verdict::Stale {
                expected: expected_version,
                actual: c.version,
            });
        }
        if c.attr("base_version") != Value::Int(self.lib.version) {
            return refusal(unreachable("current"));
        }
        // the approval taken only by the kinds the installed version
        // declares, read from it and never from the version under approval,
        // which could drop its own rule; the store's operator, answerable for
        // it, always may, so no declaration shuts every approver out
        // (ADR-0187 decision 1). Where no module declares it, an agent does
        // not approve, an agent kind of actor being one the installed
        // version declares, where the agent approved its own change (eighth
        // production review, ADR-0195 decision 4). Refused before the dry run
        // is computed again.
        if !may_approve(&self.lib, &who.kind) && !is_the_operator(&world, actor)? {
            return refusal(Verdict::InvariantViolated {
                failures: vec![crate::verdict::InvariantFailure {
                    object_id: Some(c.id.clone()),
                    type_: DECLARATION_CHANGE.to_string(),
                    invariant: "publish_taken_by".to_string(),
                    remedy: Some(Remedy::Delegable),
                }],
                remedy: Some(Remedy::Delegable),
            });
        }
        let text = |a: &str| match c.attr(a) {
            Value::Text(t) => t,
            _ => String::new(),
        };
        let attached: serde_json::Value = serde_json::from_str(&text("report")).unwrap_or_default();
        let mut at = world.clone();
        if let Some(now) = attached["now"].as_str().and_then(parse_timestamp) {
            at.now = now;
        }
        let source: Vec<(String, String)> =
            serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text("source"))
                .unwrap_or_default()
                .into_iter()
                .map(|(n, t)| (n, t.as_str().unwrap_or_default().to_string()))
                .collect();
        let (source_ref, digest) = (text("source_ref"), text("source_digest"));
        let draft = crate::publish::Draft {
            change_id: Some(change),
            source: &source,
            source_ref: Some(&source_ref),
            source_digest: Some(&digest),
            actor,
        };
        let simulated = match crate::publish::simulate(&at, &draft) {
            Ok(s) => s,
            Err(e) => return Ok(Err(e)),
        };
        let report = simulated.report.clone();
        let refused_with = |clause: &str| Ok(Ok((unreachable(clause), Some(report.clone()))));
        if report.fatal() {
            return refused_with("fatal");
        }
        // nothing named in an impact the approver was not shown, the changes
        // it supersedes reported and not compared (ADR-0147)
        let shown = &attached["affected"];
        for (category, ids) in report.affected() {
            if category == "superseded" {
                continue;
            }
            // a set, each of the impact's ids looked up rather than sought
            // in the list, which a backfill naming every object would make
            // quadratic in them
            let was: BTreeSet<&str> = shown[&category]
                .as_array()
                .map(|a| a.iter().filter_map(serde_json::Value::as_str).collect())
                .unwrap_or_default();
            if ids.iter().any(|id| !was.contains(id.as_str())) {
                return refused_with("impact_unchanged");
            }
        }
        if !report.accepted {
            return refused_with("decision_unresolved");
        }
        let Some((mut new, objects)) = simulated.install else {
            return refused_with("fatal");
        };
        new.version = self.lib.version + 1;
        // the change's own record, which its publish event extends
        world.parts(c)?;
        let change_obj = c.clone();
        // every object whole, the identifiers each held before the version
        // read from its record, the actor's among them: the objects the
        // simulation read, taken out of it, never the store read whole a
        // second time and copied (MEMORY)
        drop(world);
        {
            let all = at.in_order()?;
            at.with_parts(&all)?;
        }
        // each still shared with the install's where the version left it as
        // it was (ADR-0222)
        let old_objects: BTreeMap<String, std::rc::Rc<Object>> = at
            .into_shared()
            .into_iter()
            .map(|o| (o.id.clone(), o))
            .collect();
        // the version it replaces, as its source loads, which joins the
        // earlier versions once it is installed: loaded before anything is
        // written, so a source that no longer loads refuses the publish
        // (ADR-0244 decision 4)
        let replaced = match self.lib.version {
            0 => None,
            v => Some((
                v,
                self.library_at(v)?
                    .ok_or_else(|| StoreError(format!("version {v} recorded no source")))?,
            )),
        };
        self.conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        let installed = self.install(
            &new,
            &objects,
            &old_objects,
            &report,
            &change_obj,
            &who,
            &source,
        );
        self.conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let events = installed?;
        let version = change_obj.version + 1;
        self.lib = Arc::new(new);
        if let Some((v, was)) = replaced {
            Arc::make_mut(&mut self.earlier).insert(v, was);
        }
        Ok(Ok((
            Verdict::Satisfied {
                object_id: change.to_string(),
                version,
                events,
                created: Vec::new(),
                flags: Vec::new(),
                replayed: false,
            },
            Some(report),
        )))
    }

    /// The version installed, in one transaction, foreign keys checked
    /// before it commits (`publish-and-import.md` §1 step 5,
    /// `storage-schema.md` §10). Returns the positions of its events, the
    /// publish's first.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn install(
        &mut self,
        new: &Library,
        objects: &BTreeMap<String, std::rc::Rc<Object>>,
        old_objects: &BTreeMap<String, std::rc::Rc<Object>>,
        report: &PublishReport,
        change: &Object,
        who: &crate::eval::Who,
        source: &[(String, String)],
    ) -> Stored<Vec<i64>> {
        let old = self.lib.clone();
        let earlier = Arc::clone(&self.earlier);
        let now = self.now;
        let (tx, _) = begin_write!(self);
        release_held(&tx)?;
        let mut alloc = Allocator::read(&tx, self.ids)?;
        let publish_position = alloc.position();
        alloc.txn();
        let m = &new.migration;
        let changed = change_tables(&tx, &old, &earlier, new, publish_position, now, None)?;
        // the publish event, then one migration per object whose row the
        // mappings change or an admission reaches, in ascending id order
        let mut change_obj = change.clone();
        let before = Some(vec![(
            "state".to_string(),
            Value::State {
                type_: DECLARATION_CHANGE.into(),
                name: change.state.clone(),
            },
        )]);
        change_obj.state = "PUBLISHED".into();
        change_obj
            .attrs
            .insert("approved_by".into(), Value::Text(who.id.clone()));
        change_obj
            .attrs
            .insert("approved_by_kind".into(), Value::Text(who.kind.clone()));
        let publish_event = event_of(
            &mut change_obj,
            before.as_ref(),
            Some(change.state.clone()),
            "publish",
            publish_position,
            now,
            who,
            "observed",
            new.version,
            new.version,
            serde_json::json!({ "version": new.version }),
        )?;
        let mut change_set = Change::default();
        let mut positions = vec![publish_position];
        change_set.writes.push((change_obj, false, publish_event));
        let affected = report.affected();
        // each object's findings, in the report's order, gathered once,
        // since a search of every finding's list for each object of the store
        // is quadratic in them where a backfill names every object of a type;
        // a finding names an object once (`Found::add`)
        let mut findings_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (code, ids) in &affected {
            for id in ids {
                findings_of
                    .entry(id.as_str())
                    .or_default()
                    .push(code.as_str());
            }
        }
        let codes_with = |id: &str, prefix: &str| -> Vec<&str> {
            findings_of
                .get(id)
                .into_iter()
                .flatten()
                .copied()
                .filter(|code| code.starts_with(prefix))
                .collect()
        };
        let codes_of = |id: &str| -> Vec<String> {
            findings_of
                .get(id)
                .into_iter()
                .flatten()
                // a mapping's, and a type change's setting a value aside, each
                // recorded on the object's migration (the audit's write path
                // A-06)
                .filter(|code| code.starts_with("mapping:") || code.starts_with("type_changed:"))
                .map(|code| code.to_string())
                .collect()
        };
        let admitted_of = |id: &str| -> Vec<(String, String)> {
            codes_with(id, "invariant:")
                .into_iter()
                .filter_map(|code| {
                    let inv = code.trim_start_matches("invariant:");
                    let (tn, name) = inv.rsplit_once('.')?;
                    m.admit
                        .iter()
                        .find(|(a, _)| {
                            a == inv
                                || a.rsplit_once('.')
                                    .is_some_and(|(at, an)| an == name && new.is_a(tn, at))
                        })
                        .map(|(_, reason)| (name.to_string(), reason.clone()))
                })
                .collect()
        };
        // the standing admissions the version cures, each discharged on its
        // object's migration (D531)
        let discharged_of = |id: &str| -> Vec<String> {
            codes_with(id, "discharged:")
                .into_iter()
                .filter_map(|code| code.rsplit_once('.').map(|(_, n)| n.to_string()))
                .collect()
        };
        let mut in_order: Vec<&Object> = objects.values().map(|o| &**o).collect();
        in_order.sort_by_key(|o| o.order);
        // each erased object's newly personal attributes, redacted after
        // every migration (publish-and-import.md §1 step 5)
        let mut redactions: Vec<Redaction> = Vec::new();
        // whether the change marks personal anything the installed version
        // did not, which an erased object's events may hold (ADR-0299)
        let marks = marks_newly(&old, new);
        for o in in_order {
            let Some(t) = new.type_(&o.type_) else {
                continue;
            };
            if t.retired || crate::publish::builtin(&o.type_) {
                continue;
            }
            let Some(was) = old_objects.get(&o.id) else {
                continue;
            };
            // the external identifiers the version marks, which `lookup`
            // finds the object by: each it holds now, one the version newly
            // marks or a mapping wrote among them, and none it no longer
            // marks or holds, nor a personal one of an erased object, which
            // is absent or redacted below (DESIGN.md §10, D533)
            let identifiers =
                |ty: Option<&Type>, obj: &Object| -> Stored<Vec<(String, String, String)>> {
                    let erased = obj.parts.get().map(|p| p.erased).ok_or_else(|| {
                        StoreError(format!(
                            "{}'s record, which the publish did not read",
                            obj.id
                        ))
                    })?;
                    Ok(ty
                        .map(|ty| {
                            ty.attributes
                                .iter()
                                .filter(|(_, spec)| !(erased && spec.personal))
                                .filter_map(|(a, spec)| {
                                    let source = spec.external.as_ref()?;
                                    let v = crate::request::external_text(&obj.attr(a))?;
                                    Some((source.clone(), v, a.clone()))
                                })
                                .collect()
                        })
                        .unwrap_or_default())
                };
            if let Some(was) = old_objects.get(&o.id) {
                let held = identifiers(Some(t), o)?;
                for (source, value, _) in identifiers(old.type_(&was.type_), was)? {
                    if !held.iter().any(|(s, v, _)| *s == source && *v == value) {
                        change_set
                            .external_removed
                            .push((source, value, o.id.clone()));
                    }
                }
                for (source, value, attribute) in held {
                    change_set
                        .external
                        .push((source, value, o.id.clone(), attribute));
                }
            }
            let codes = codes_of(&o.id);
            let admits = admitted_of(&o.id);
            let discharges = discharged_of(&o.id);
            let mut x = o.clone();
            // a member newly tracked opens at the migration where a backfill
            // writes it, and else at the publish event; one no longer tracked
            // closes at the publish event (ADR-0146, ADR-0147). A rename has
            // carried its spans under the new name already. A moved object's
            // is the type it left (ADR-0229 decision 3).
            let old_t = old.type_(&was.type_);
            let tracked_now = new.tracked(t);
            let backfilled = |d: &str| {
                codes
                    .iter()
                    .any(|c| c.starts_with("mapping:backfill:") && c.ends_with(&format!(".{d}")))
            };
            let migrates = !codes.is_empty() || !admits.is_empty() || !discharges.is_empty();
            let position = if migrates {
                alloc.position()
            } else {
                publish_position
            };
            let mut extra = Vec::new();
            for (d, spans) in &mut x.parts_mut()?.spans {
                if !tracked_now.iter().any(|t| t.as_str() == &**d)
                    && let Some(last) = spans.last_mut()
                    && last.left_position.is_none()
                {
                    last.left_position = Some(publish_position);
                    last.left_at = Some(now);
                    extra.push((d.clone(), last.clone()));
                }
            }
            // what each tracked member held before the migration: its open
            // span's value
            let spans_now = &x.parts_mut()?.spans;
            let before: Vec<(String, Value)> = tracked_now
                .iter()
                .filter_map(|d| {
                    spans_now
                        .get(d.as_str())
                        .and_then(|s| s.last())
                        .filter(|sp| sp.left_position.is_none())
                        .map(|sp| (d.clone(), sp.value.clone()))
                })
                .collect();
            for d in &tracked_now {
                // none yet, or one closed where a version stopped tracking it
                if x.parts_mut()?
                    .spans
                    .get(d.as_str())
                    .and_then(|spans| spans.last())
                    .is_none_or(|sp| sp.left_position.is_some())
                {
                    let at = if migrates && backfilled(d) {
                        position
                    } else {
                        publish_position
                    };
                    let sp = opened(&x, d, at, now, who, new.version);
                    x.parts_mut()?
                        .spans
                        .entry(d.as_str().into())
                        .or_default()
                        .push(sp.clone());
                    if !migrates || at == publish_position {
                        extra.push((d.as_str().into(), sp));
                    }
                }
            }
            for (d, sp) in extra {
                change_set.spans.push((x.id.clone(), d.to_string(), sp));
            }
            if migrates {
                positions.push(position);
                // discharged before admitted: a moved object's admission of
                // its old type's invariant is discharged where its target's
                // invariant of the same name is admitted on the same event,
                // which must stand (ADR-0229 decision 4)
                for n in &discharges {
                    x.parts_mut()?.admissions.remove(n);
                    change_set
                        .discharged
                        .push((x.id.clone(), n.clone(), position));
                }
                for (n, reason) in &admits {
                    x.parts_mut()?.admissions.insert(n.clone());
                    change_set
                        .admitted
                        .push((x.id.clone(), n.clone(), position, reason.clone()));
                }
                // what its mappings wrote (ADR-0209 decision 1)
                // a member of an enumeration renamed written by none of them,
                // its stored name unchanged (ADR-0247 decision 1)
                let mut was_attrs: BTreeMap<String, Value> = was
                    .attrs
                    .iter()
                    .map(|(a, v)| (a.clone(), crate::publish::renamed_member(m, v.clone())))
                    .collect();
                // nor a set or a counter the version adds, empty or zero
                for (a, spec) in &t.attributes {
                    if let Some(v) = crate::world::never_absent(spec) {
                        was_attrs.entry(a.clone()).or_insert(v);
                    }
                }
                let wrote = crate::world::wrote_between(&was_attrs, &x.attrs);
                let mut payload = serde_json::json!({
                    "mappings": codes,
                    "admits": admits.iter().map(|(n, _)| n).collect::<Vec<_>>(),
                    "discharges": discharges,
                });
                // a move names the type it leaves and the one it enters, since
                // an event names none (ADR-0229 decision 3)
                if was.type_ != x.type_ {
                    payload["moved"] = serde_json::json!({ "from": was.type_, "to": x.type_ });
                    change_set.moved.push((x.id.clone(), was.type_.clone()));
                }
                let event = event_of(
                    &mut x,
                    Some(&before),
                    Some(was.state.clone()),
                    "migrate",
                    position,
                    now,
                    who,
                    "migrated",
                    old.version,
                    new.version,
                    crate::world::with_wrote(payload, wrote),
                )?;
                // a migration is caused by the publish's event (DESIGN.md §5.9)
                let event = Event {
                    cause: Some(publish_position),
                    ..event
                };
                change_set.writes.push((x.clone(), false, event));
            }
            // an attribute the version newly marks personal, redacted on an
            // object already erased, by a redact event (publish-and-import.md
            // §1 step 5), which admits what the absence breaks, as the
            // erasure it completes does (declaration-syntax.md §6.4)
            let erased = x.parts_mut()?.erased;
            // each judged under the name the version before gave it: a
            // rename's old one, where the version renamed it, or the one a
            // move gives it from (ADR-0146 decision 2)
            let moved = was.type_ != x.type_;
            let before = |n: &str| {
                if moved {
                    return m.given(&was.type_, &x.type_, n).unwrap_or(n).to_string();
                }
                m.renamed_attributes
                    .iter()
                    .find(|(owner, _, to)| to == n && new.is_a(&x.type_, owner))
                    .map_or_else(|| n.to_string(), |(_, from, _)| from.clone())
            };
            let newly: Vec<(String, String)> = t
                .attributes
                .iter()
                .filter(|(_, a)| erased && a.personal)
                .map(|(n, _)| (n.clone(), before(n)))
                .filter(|(_, named)| {
                    old_t
                        .and_then(|ot| ot.attribute(named))
                        .is_some_and(|oa| !oa.personal)
                })
                // what a move copies, its own name's alone: the value it was
                // copied from is kept under its own
                .map(|(n, named)| {
                    let copied =
                        moved && named != n && new.renamed_by_move(old_t, &x.type_, &n).is_none();
                    let named = if copied { n.clone() } else { named };
                    (n, named)
                })
                .collect();
            // redacted once every object has migrated, as publish-and-import.md
            // §1 step 5 orders them; one holding no newly personal attribute
            // walked too where the change marks anything newly, an input or
            // another object's attribute an event of it passed a value into
            if !newly.is_empty() || (erased && marks) {
                redactions.push((x, newly, was.type_.clone()));
            }
        }
        // the earlier versions with the installed one, which a walk along
        // the log reads an event written under it by, made once
        let mut with_installed: Option<BTreeMap<i64, Library>> = None;
        // each other object the walks reach: what it redacted, and each copy
        // an attribute of it holds, with the event that wrote it
        let mut others: BTreeMap<String, Reached> = BTreeMap::new();
        let mut redacted_ids: BTreeSet<String> = BTreeSet::new();
        for (mut x, named, was_type) in redactions {
            let Some(t) = new.type_(&x.type_) else {
                continue;
            };
            let newly: Vec<String> = named.iter().map(|(n, _)| n.clone()).collect();
            // the copies an erasure under the new marking reaches in events:
            // each newly personal input in the object's own, and what its
            // callers passed into those and its own passed on to others
            // (publish-and-import.md §1, ADR-0299)
            let own = read_events(&tx, "object_id = ?1", &x.id)?;
            // read as the store stands, its rows under the new version's
            // columns, each event's step under the version that wrote it
            let mut then = World::new(new, now).reading_from(&tx);
            then.earlier = with_installed.get_or_insert_with(|| {
                let mut all = (*earlier).clone();
                all.insert(old.version, Library::clone(&old));
                all
            });
            let mut taint = crate::request::Taint::default();
            let mut inputs_redacted: BTreeSet<String> = BTreeSet::new();
            let old_t = old.type_(&was_type);
            let moves = crate::request::moves_in(&own);
            for e in own.iter().filter(|e| e.position < publish_position) {
                let type_ = crate::request::type_then(&own, &was_type, e.declaration_version);
                let attrs: BTreeSet<String> = named
                    .iter()
                    .map(|(_, was)| {
                        then.named_between(
                            e.declaration_version,
                            old.version,
                            &was_type,
                            &moves,
                            was,
                        )
                    })
                    .collect();
                let fresh = newly_personal_inputs(old_t, t, &e.transition);
                // a list an each took: each field the change newly marks
                // personal, of each entry, or the list whole where the
                // change takes it as another input it holds personal
                let then_lib = then.library_at(e.declaration_version);
                let then_x = then_lib
                    .type_(&type_)
                    .and_then(|tt| tt.transition(&e.transition));
                // a list judged by its entries is redacted by them alone, as
                // the erasure judges it
                let mut by_entries: BTreeSet<String> = BTreeSet::new();
                for (list, held) in e.payload["inputs"].as_object().into_iter().flatten() {
                    let judged = |lib: &Library, lt: &Type| {
                        crate::request::entry_fields_personal(
                            then_lib,
                            then_x,
                            lib,
                            lt,
                            &e.transition,
                            list,
                            held,
                        )
                    };
                    use crate::request::EntryRedaction as Judged;
                    match (judged(new, t), old_t.map(|ot| judged(&old, ot))) {
                        (Judged::Fields(now), was) => {
                            by_entries.insert(list.clone());
                            let before = match was {
                                Some(Judged::Fields(f)) => f,
                                _ => Vec::new(),
                            };
                            for (n, f) in now.into_iter().filter(|nf| !before.contains(nf)) {
                                taint.entries.push((e.position, list.clone(), n, f));
                                inputs_redacted.insert(list.clone());
                            }
                        }
                        (Judged::Input, _) => {}
                        (Judged::Whole, Some(Judged::Whole)) => {
                            by_entries.insert(list.clone());
                        }
                        (Judged::Whole, _) => {
                            by_entries.insert(list.clone());
                            taint.inputs.push((e.position, list.clone()));
                            inputs_redacted.insert(list.clone());
                        }
                    }
                }
                let tainted: BTreeSet<String> = e.payload["inputs"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| k)
                    .filter(|k| !by_entries.contains(*k))
                    .filter(|k| attrs.contains(*k) || fresh.contains(*k))
                    .cloned()
                    .collect();
                for k in tainted.iter().filter(|k| fresh.contains(*k)) {
                    taint.inputs.push((e.position, k.clone()));
                    inputs_redacted.insert(k.clone());
                }
                // one the transition passes into another object's attribute
                // the change newly marks personal, redacted on this event and
                // followed no further, the value it reached being that
                // object's to erase (ADR-0210 decision 4)
                for k in e.payload["inputs"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| k)
                {
                    if tainted.contains(k) || by_entries.contains(k) {
                        continue;
                    }
                    // the step as the event's version declared it, or as the
                    // version judged declares it, as the erasure judges one
                    let tv = then_lib.type_(&type_);
                    let under = |lib: &Library, lt: Option<&Type>| {
                        tv.is_some_and(|tv| {
                            crate::request::input_personal_then(then_lib, tv, lib, &e.transition, k)
                        }) || lt.is_some_and(|lt| {
                            crate::request::input_personal(lib, lt, &e.transition, k)
                        })
                    };
                    if under(new, Some(t)) && !under(&old, old_t) {
                        taint.inputs.push((e.position, k.clone()));
                        inputs_redacted.insert(k.clone());
                    }
                }
                // every newly personal attribute, as the erasure walks with
                // all it erased, whichever event wrote it
                let holding = attrs;
                if tainted.is_empty() && holding.is_empty() {
                    continue;
                }
                crate::request::walk_down(&then, &mut taint, e, &tainted, &holding)
                    .map_err(StoreError::from)?;
                crate::request::caller_taint(&then, &mut taint, e, tainted)
                    .map_err(StoreError::from)?;
            }
            for (position, n) in taint.inputs.iter().cloned().chain(
                taint
                    .entries
                    .iter()
                    .map(|(p, list, _, _)| (*p, list.clone())),
            ) {
                if let Some(ev) = then.event_at(position).map_err(StoreError::from)?
                    && ev.object_id != x.id
                {
                    others.entry(ev.object_id.clone()).or_default().0.insert(n);
                }
            }
            for (id, a, flowed) in &taint.cleared {
                if *id != x.id {
                    let reached = others.entry(id.clone()).or_default();
                    reached.0.insert(a.clone());
                    reached.1.push((a.clone(), *flowed));
                }
            }
            for (id, a, gone) in &taint.thinned {
                if *id != x.id {
                    let reached = others.entry(id.clone()).or_default();
                    reached.0.insert(a.clone());
                    reached.2.push((a.clone(), gone.clone()));
                }
            }
            drop(then);
            if newly.is_empty() && inputs_redacted.is_empty() {
                continue;
            }
            redacted_ids.insert(x.id.clone());
            let mut names: Vec<String> = newly.clone();
            names.extend(inputs_redacted.into_iter().filter(|k| !newly.contains(k)));
            change_set.redacted_inputs.extend(taint.inputs);
            change_set.redacted_entries.extend(taint.entries);
            change_set.redacted_writes.extend(taint.writes);
            change_set.redacted_elements.extend(taint.elements);
            change_set.redacted_replaced.extend(taint.replaced);
            change_set.redacted_kept.extend(taint.kept);
            let position = alloc.position();
            positions.push(position);
            let was = x.attrs.clone();
            for n in &newly {
                x.attrs.remove(n);
                for sp in x
                    .parts_mut()?
                    .spans
                    .get_mut(n.as_str())
                    .into_iter()
                    .flatten()
                {
                    sp.value = Value::Absent;
                }
            }
            let state = x.state.clone();
            // what it cleared (ADR-0209 decision 1)
            let wrote = crate::world::wrote_between(&was, &x.attrs);
            let event = event_of(
                &mut x,
                None,
                Some(state),
                "redact",
                position,
                now,
                who,
                "erased",
                new.version,
                new.version,
                crate::world::with_wrote(serde_json::json!({ "redacted": names }), wrote),
            )?;
            // a migration is caused by the publish's event (DESIGN.md §5.9)
            let event = Event {
                cause: Some(publish_position),
                ..event
            };
            // its copies in the events a version named it otherwise under,
            // renamed by this one or an earlier, which the pass over the
            // attributes' names does not reach (ADR-0146 decision 2)
            let mut then = World::new(&old, now);
            then.earlier = &*earlier;
            for e in own.iter().filter(|e| e.position < publish_position) {
                let under = crate::request::written_under(e);
                for (n, was) in &named {
                    let name = then.named_under(under, &was_type, &moves, was);
                    if name == *n {
                        continue;
                    }
                    let held =
                        |part: &str| e.payload[part].get(&name).is_some_and(|v| !v.is_null());
                    if held("wrote") || e.payload["corrected"].get(&name).is_some() {
                        change_set.redacted_writes.push((e.position, name.clone()));
                    }
                    if held("inputs") {
                        change_set.redacted_inputs.push((e.position, name.clone()));
                    }
                    // and the interval it opened, left under that name by a
                    // move (§9 step 9)
                    change_set
                        .redacted_kept
                        .push(crate::request::Kept::Intervals {
                            id: x.id.clone(),
                            names: then.names_since(under, &was_type, &moves, &name),
                            entered: vec![e.position],
                            value: None,
                        });
                }
            }
            change_set.redacted.push((x.id.clone(), newly));
            change_set.writes.push((x, false, event));
        }
        // every other object whose events the redaction reaches records a
        // `redact` event naming what it redacted, and a copy an attribute of
        // it holds is cleared, but on one erased before, as the erasure the
        // publish completes would (`DESIGN.md` §8, ADR-0299)
        if !others.is_empty() {
            let w = World::new(new, now).reading_from(&tx);
            for (id, (named, cleared, thinned)) in others {
                if redacted_ids.contains(&id) {
                    continue;
                }
                // as this publish last wrote it, or as the store holds it
                let latest = change_set
                    .writes
                    .iter()
                    .rev()
                    .find(|(o, _, _)| o.id == id)
                    .map(|(o, _, _)| o.clone());
                let mut p = match latest {
                    Some(o) => o,
                    None => {
                        let Some(held) = w.get(&id).map_err(StoreError::from)? else {
                            continue;
                        };
                        w.parts(held).map_err(StoreError::from)?;
                        held.clone()
                    }
                };
                let was = p.attrs.clone();
                // each copy by the name this publish gives it, where it
                // moves the object, and gone from the event that carries it
                let mut named = named;
                let held = w.get(&id).map_err(StoreError::from)?;
                let mut now_named = |a: &str| -> Vec<String> {
                    let Some(held) = held.filter(|h| h.type_ != p.type_) else {
                        return vec![a.to_string()];
                    };
                    let mut out = Vec::new();
                    let left = old.type_(&held.type_);
                    for (k, _) in new
                        .type_(&p.type_)
                        .into_iter()
                        .flat_map(|t| t.attributes.iter())
                    {
                        let from = new.renamed_by_move(left, &p.type_, k).unwrap_or(k);
                        if from == a && p.attrs.get(k) == held.attrs.get(a) {
                            if k != a {
                                named.remove(a);
                                named.insert(k.clone());
                            }
                            out.push(k.clone());
                        }
                    }
                    out
                };
                let cleared: Vec<(String, i64)> = cleared
                    .iter()
                    .flat_map(|(a, flowed)| now_named(a).into_iter().map(|k| (k, *flowed)))
                    .collect();
                let thinned: Vec<(String, Vec<serde_json::Value>)> = thinned
                    .iter()
                    .flat_map(|(a, gone)| now_named(a).into_iter().map(|k| (k, gone.clone())))
                    .collect();
                for (_, _, e) in change_set
                    .writes
                    .iter_mut()
                    .filter(|(o, _, e)| o.id == id && e.source == "migrated")
                {
                    for (a, _) in &cleared {
                        let copy = p.attrs.get(a).map(crate::wire::encode);
                        if let Some(v) = e.payload["wrote"].get_mut(a)
                            && copy.as_ref() == Some(v)
                        {
                            *v = serde_json::Value::Null;
                        }
                    }
                    for (a, gone) in &thinned {
                        if let Some(held) = e.payload["wrote"].get_mut(a) {
                            without(held, gone);
                        }
                    }
                }
                if !p.held_parts().map_err(StoreError::from)?.erased {
                    for (a, flowed) in &cleared {
                        p.attrs.remove(a);
                        // an external identifier it held, which `lookup` no
                        // longer finds it by (`DESIGN.md` §10)
                        if let Some(source) = new
                            .type_(&p.type_)
                            .and_then(|pt| pt.attribute(a))
                            .and_then(|s| s.external.clone())
                            && let Some(v) = was.get(a).and_then(crate::request::external_text)
                        {
                            change_set
                                .external
                                .retain(|(_, _, o, at)| !(*o == id && at == a));
                            change_set.external_removed.push((source, v, id.clone()));
                        }
                        change_set.redacted_writes.push((*flowed, a.clone()));
                        for sp in p
                            .parts_mut()?
                            .spans
                            .get_mut(a.as_str())
                            .into_iter()
                            .flatten()
                            .filter(|sp| sp.entered_position == *flowed)
                        {
                            sp.value = Value::Absent;
                            change_set
                                .redacted_spans
                                .push((id.clone(), a.clone(), *flowed));
                        }
                    }
                    for (a, gone) in &thinned {
                        if let Some(Value::Set(items)) = p.attrs.get_mut(a) {
                            items.retain(|x| !gone.contains(&crate::wire::encode(x)));
                        }
                    }
                    for k in change_set.redacted_kept.iter().filter(|k| k.of() == id) {
                        k.blank(&mut p).map_err(StoreError::from)?;
                    }
                }
                let position = alloc.position();
                positions.push(position);
                let state = p.state.clone();
                let wrote = crate::world::wrote_between(&was, &p.attrs);
                let event = event_of(
                    &mut p,
                    None,
                    Some(state),
                    "redact",
                    position,
                    now,
                    who,
                    "erased",
                    new.version,
                    new.version,
                    crate::world::with_wrote(serde_json::json!({ "redacted": named }), wrote),
                )?;
                let event = Event {
                    cause: Some(publish_position),
                    ..event
                };
                change_set.writes.push((p, false, event));
            }
        }
        // and each invariant a redaction leaves violated, of any object,
        // admitted on it, as the erasure it completes would (D527): every
        // other held, or was admitted, as the mappings left it, but an
        // observation's, which binds what is written alone
        let redacting = |(o, _, e): &(Object, bool, Event)| {
            (e.transition == "redact").then(|| (o.id.clone(), e.position))
        };
        let redacts: BTreeMap<String, i64> =
            change_set.writes.iter().filter_map(redacting).collect();
        if let Some(first) = redacts.values().copied().min() {
            let mut after = World::new(new, now).reading_from(&tx);
            for o in objects.values() {
                after.insert_shared(o.clone())?;
            }
            for (o, _, _) in &change_set.writes {
                after.insert(o.clone())?;
            }
            for id in objects.keys() {
                let Some(o) = after.get(id).map_err(StoreError::from)? else {
                    continue;
                };
                let position = redacts.get(id).copied();
                let observed = new
                    .type_(&o.type_)
                    .is_none_or(|t| t.observation_on.is_some());
                if observed && position.is_none() {
                    continue;
                }
                let standing = &after.parts(o).map_err(StoreError::from)?.admissions;
                let failing = failing_invariants(&after, o).map_err(StoreError::from)?;
                for n in failing.into_iter().filter(|n| !standing.contains(n)) {
                    let at = position.unwrap_or(first);
                    change_set.admitted.push((id.clone(), n, at, String::new()));
                }
            }
        }
        // the other open changes, which the publish supersedes, and the
        // pending proposals it invalidates
        for (code, state, transition) in [
            ("superseded", "SUPERSEDED", "supersede"),
            ("proposals_invalidated", "INVALIDATED", "invalidate"),
        ] {
            for id in affected.get(code).into_iter().flatten() {
                let Some(o) = old_objects.get(id) else {
                    continue;
                };
                let mut x = Object::clone(o);
                let before = Some(vec![(
                    "state".to_string(),
                    Value::State {
                        type_: o.type_.clone(),
                        name: o.state.clone(),
                    },
                )]);
                x.state = state.into();
                let position = alloc.position();
                positions.push(position);
                let event = event_of(
                    &mut x,
                    before.as_ref(),
                    Some(o.state.clone()),
                    transition,
                    position,
                    now,
                    who,
                    "observed",
                    new.version,
                    new.version,
                    serde_json::json!({ "by": change.id }),
                )?;
                // a migration is caused by the publish's event (DESIGN.md §5.9)
                let event = Event {
                    cause: Some(publish_position),
                    ..event
                };
                change_set.writes.push((x, false, event));
            }
        }
        alloc.write(&tx)?;
        write(&tx, new, &self.earlier, &change_set)?;
        // after the mappings: every changed table brought to the version's
        // exact shape, then every foreign key checked
        for t in changed {
            rebuild(&tx, new, t, false)?;
        }
        let dangling: Vec<String> = {
            let mut check = tx.prepare("PRAGMA foreign_key_check")?;
            let rows = check.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        if let Some(table) = dangling.first() {
            return Err(StoreError(format!(
                "the publish left a reference in {table} that names nothing"
            )));
        }
        // a fault made to happen once every object has moved and every key is
        // checked, a test's alone, so a publish whose install fails is seen to
        // install nothing (ADR-0229 decision 10)
        #[cfg(feature = "faults")]
        if crate::request::faults::at("install").is_some() {
            return Err(StoreError(
                "a store fault made to happen at a publish's install".to_string(),
            ));
        }
        let files: serde_json::Map<String, serde_json::Value> = source
            .iter()
            .map(|(n, t)| (n.clone(), serde_json::Value::String(t.clone())))
            .collect();
        tx.execute(
            "INSERT INTO of_declaration (version, module, source, source_ref, source_digest, builtins, \
             published_at, published_by, change_id, report) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                new.version,
                new.modules.last().cloned().unwrap_or_default(),
                serde_json::Value::Object(files).to_string(),
                report.source_ref,
                report.source_digest,
                BUILTINS,
                timestamp_text(now),
                who.id,
                change.id,
                crate::publish::report_json(report).to_string(),
            ],
        )?;
        tx.commit()?;
        positions.sort_unstable();
        Ok(positions)
    }

    /// A version's source reference and digest, as its publish, or a
    /// sandbox's load, recorded them; none for a version the store never
    /// held (ADR-0135).
    pub fn declaration_source(
        &self,
        version: i64,
    ) -> Stored<Option<(Option<String>, Option<String>)>> {
        self.conn
            .query_row(
                "SELECT source_ref, source_digest FROM of_declaration WHERE version = ?1 LIMIT 1",
                params![version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map(Some)
            .or_else(|e| match e {
                e if e.is_no_rows() => Ok(None),
                other => Err(other),
            })
            .map_err(Into::into)
    }

    /// The library a version installed, loaded again from the source it
    /// recorded (`library-api.md` §6, `declaration` at an earlier version):
    /// none for a version the store never published; a source that no
    /// longer loads is the store's failure, since it loaded when published.
    pub fn library_at(&self, version: i64) -> Stored<Option<Library>> {
        library_of(&self.conn, version)
    }

    /// The store's connection, for a test to read its schema.
    #[cfg(test)]
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}

/// A recorded version's library, loaded from its source by this release's
/// loader; none where the store records no such version, and an error
/// naming the version where its source no longer loads.
pub(crate) fn library_of(conn: &Connection, version: i64) -> Stored<Option<Library>> {
    let source: Option<String> = conn
        .query_row(
            "SELECT source FROM of_declaration WHERE version = ?1",
            params![version],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            e if e.is_no_rows() => Ok(None),
            other => Err(other),
        })?;
    let Some(source) = source else {
        return Ok(None);
    };
    let files: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&source)
        .map_err(|e| StoreError(format!("version {version}'s source: {e}")))?;
    let files: Vec<(String, String)> = files
        .into_iter()
        .map(|(n, t)| (n, t.as_str().unwrap_or_default().to_string()))
        .collect();
    // the version alone, the files its examples read carried beside it
    // (ADR-0232 decision 1)
    let mut lib = Library::load(&crate::source::parted(&files).0)
        .map_err(|e| StoreError(format!("version {version}'s source no longer loads: {e}")))?;
    lib.version = version;
    Ok(Some(lib))
}

impl Store {
    /// An object's legacy entries, by ordinal, which `history` returns
    /// before its events (`library-api.md` §6, ADR-0015).
    pub fn legacy_entries(&self, id: &str) -> Stored<Vec<crate::world::LegacyEntry>> {
        read_legacy(&self.conn, id)
    }

    /// An object's events, in its order.
    pub fn history(&self, id: &str) -> Stored<Vec<Event>> {
        let mut stmt = self.conn.prepare(&format!(
            "{EVENT_SELECT} WHERE object_id = ?1 ORDER BY object_seq"
        ))?;
        let rows = stmt.query_map(params![id], event_row)?;
        let events = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)?;
        crate::world::events_counted(events.len());
        Ok(events)
    }

    /// A page of the events of the objects given: after the position `from`
    /// in position order, or with `newest_first` before it, the latest
    /// first, `from` none starting at either end; at most `limit` of them
    /// and [`EVENT_BYTES`] of them, one at least; and the position the next
    /// page goes on from, where the limit or the bytes ended this one
    /// (ADR-0194 decision 6, ADR-0243 decision 1). Never the objects'
    /// history whole (sixth production review HISTORY, ADR-0192 decision
    /// 5).
    ///
    /// Each object's positions are read by `of_event_by_object`, its object
    /// and their position, a page's limit of them at most, and merged; then
    /// the page's events are read whole a few at a time, ending at its
    /// bytes, as the log's export reads them. So a page reads about the
    /// events it holds, never sorting all their events past `from`, and holds
    /// whole no more than its own and one chunk, a group's too (ADR-0243
    /// decision 2).
    pub fn history_page(
        &self,
        ids: &[String],
        from: Option<i64>,
        limit: usize,
        newest_first: bool,
    ) -> Stored<(Vec<Event>, Option<i64>)> {
        let (sql, start) = history_read(newest_first);
        let bound = from.unwrap_or(start);
        let most = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut by_object = self.conn.prepare(&sql)?;
        let mut heads = Vec::new();
        for id in ids {
            for p in by_object.query_map(params![id, bound, most], |r| r.get::<_, i64>(0))? {
                heads.push(p?);
            }
        }
        if newest_first {
            heads.sort_unstable_by(|a, b| b.cmp(a));
        } else {
            heads.sort_unstable();
        }
        heads.truncate(limit);
        let full = heads.len() == limit;
        // a few events whole at a time, as the log's export reads them
        // (tenth production review)
        const CHUNK: usize = 16;
        let order = if newest_first { "DESC" } else { "ASC" };
        let mut out = Vec::new();
        let mut bytes = 0;
        for chunk in heads.chunks(CHUNK) {
            let mut q = self.conn.prepare(&format!(
                "{EVENT_SELECT} WHERE position IN ({}) ORDER BY position {order}",
                marks(chunk.len())
            ))?;
            let rows = q.query_map(
                crate::db::params_from_iter(chunk.iter().copied()),
                event_row,
            )?;
            for row in rows {
                let e = row?;
                crate::world::events_counted(1);
                bytes += event_bytes(&e);
                out.push(e);
                if bytes >= EVENT_BYTES {
                    let next = out.last().map(|e| e.position);
                    return Ok((out, next));
                }
            }
        }
        let next = full.then(|| out.last().map(|e| e.position)).flatten();
        Ok((out, next))
    }

    /// The event at each position, in the order given, while they come to
    /// at most [`EVENT_BYTES`]; past them, how many positions fitted
    /// (ADR-0194 decision 6).
    pub fn events_within(&self, positions: &[i64]) -> Stored<Result<Vec<Option<Event>>, usize>> {
        let mut stmt = self
            .conn
            .prepare(&format!("{EVENT_SELECT} WHERE position = ?1"))?;
        let mut out = Vec::new();
        let mut bytes = 0;
        for p in positions {
            let mut rows = stmt.query_map(params![p], event_row)?;
            let e = rows.next().transpose()?;
            bytes += e.as_ref().map_or(0, event_bytes);
            if bytes > EVENT_BYTES {
                return Ok(Err(out.len()));
            }
            out.push(e);
        }
        Ok(Ok(out))
    }

    /// The event at each position, in the order given (ADR-0151).
    pub fn events(&self, positions: &[i64]) -> Stored<Vec<Option<Event>>> {
        let mut stmt = self
            .conn
            .prepare(&format!("{EVENT_SELECT} WHERE position = ?1"))?;
        let mut out = Vec::new();
        for p in positions {
            let mut rows = stmt.query_map(params![p], event_row)?;
            out.push(rows.next().transpose()?);
        }
        Ok(out)
    }
}

/// How many bytes of events a page of `history` and an answer of `events`
/// hold at most, beside their count, so pages of large inputs bound the
/// service's memory (seventh production review HISTORY, ADR-0194 decision
/// 6).
pub const EVENT_BYTES: usize = 8 * 1024 * 1024;

/// About how many bytes an event answers: what its request sent, what its
/// rules read, its context and the rest.
pub fn event_bytes(e: &Event) -> usize {
    e.payload.to_string().len()
        + e.reads.to_string().len()
        + e.context.as_ref().map_or(0, String::len)
        + 512
}

/// The counters a request allocates from, read at its start and written at
/// its end, so a refused request allocates nothing (§2).
#[derive(Debug)]
pub struct Allocator {
    position: i64,
    txn: i64,
    object: i64,
    txn_taken: bool,
    /// Each sequence's last number, per scope, and the ones this request drew,
    /// which stay drawn though it is refused (`flow-format.md` §4.12).
    sequences: BTreeMap<(String, String), i64>,
    drawn: std::collections::BTreeSet<(String, String)>,
    /// How a new object's id is minted, its store's (ADR-0226).
    ids: Ids,
    /// The last number a scope the store holds no row for is taken to have
    /// drawn: past every restore's margin, since the period a restore lost
    /// may have started it, and 0 in a store never restored (ADR-0207
    /// decision 3).
    floor: i64,
}

impl Allocator {
    fn read(tx: &Connection, ids: Ids) -> Stored<Allocator> {
        // the three counters and the restore's floor in one statement, not
        // one each, which on PostgreSQL would be a round trip each through
        // the one writer (Gate P on PostgreSQL, ADR-0213)
        let (position, txn, object, floor): (i64, i64, i64, Option<i64>) = tx.query_row(
            "SELECT (SELECT value FROM of_counter WHERE name = 'position'), \
                    (SELECT value FROM of_counter WHERE name = 'txn'), \
                    (SELECT value FROM of_counter WHERE name = 'object'), \
                    (SELECT sequence_floor FROM of_restore ORDER BY seq DESC LIMIT 1)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let mut sequences = BTreeMap::new();
        // each sequence's last number drawn, the one before its next
        // read whole and counted here, never in SQL, where a next value an
        // earlier release wrapped would overflow to a REAL and fail every
        // write; such a sequence reads as exhausted, so only a request
        // minting from it is refused (fourth production review A-15)
        let mut stmt = tx.prepare("SELECT name, scope_key, next_value FROM of_sequence")?;
        let rows = stmt.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
        for row in rows {
            let (key, next): ((String, String), i64) = row?;
            let last = next
                .checked_sub(1)
                .filter(|l| *l >= 0)
                .unwrap_or(SEQUENCE_MOST);
            sequences.insert(key, last);
        }
        let floor = floor.unwrap_or(0);
        Ok(Allocator {
            position,
            txn,
            object,
            txn_taken: false,
            sequences,
            drawn: std::collections::BTreeSet::new(),
            floor,
            ids,
        })
    }

    /// The next number of a sequence in a scope, numbered from 1; none once
    /// it has drawn [`SEQUENCE_MOST`], when it is exhausted.
    pub fn draw(&mut self, sequence: &str, scope: &str) -> Option<i64> {
        let key = (sequence.to_string(), scope.to_string());
        let n = self
            .sequences
            .get(&key)
            .copied()
            .unwrap_or(self.floor)
            .checked_add(1)
            .filter(|n| *n <= SEQUENCE_MOST)?;
        self.sequences.insert(key.clone(), n);
        self.drawn.insert(key);
        Some(n)
    }

    /// The numbers drawn, written whatever became of the request.
    fn write_sequences(&self, tx: &Connection) -> Stored<()> {
        for key in &self.drawn {
            let value = self.sequences.get(key).copied().unwrap_or(0);
            tx.execute(
                "INSERT INTO of_sequence (name, scope_key, next_value) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (name, scope_key) DO UPDATE SET next_value = excluded.next_value",
                params![key.0, key.1, value + 1],
            )?;
        }
        Ok(())
    }

    /// The next event's position, allocated as its transition begins.
    pub fn position(&mut self) -> i64 {
        self.position += 1;
        self.position
    }

    /// The writing transaction's number, the same for every event it writes.
    pub fn txn(&mut self) -> i64 {
        if !self.txn_taken {
            self.txn += 1;
            self.txn_taken = true;
        }
        self.txn
    }

    /// A new object's id, as its store mints them (ADR-0226): its type and
    /// a number, readable in a sandbox; a UUIDv7 in a deployment, its random
    /// bits the store's seed hashed with the object's number, which no other
    /// object of the store takes, so two never share them.
    pub fn object_id(&mut self, type_: &str) -> String {
        self.object += 1;
        match self.ids {
            Ids::Numbered => format!("{}-{}", type_.to_lowercase(), self.object),
            Ids::Uuid7 { seed } => {
                use sha2::Digest;
                let mut h = sha2::Sha256::new();
                h.update(seed);
                h.update(self.object.to_be_bytes());
                let digest = h.finalize();
                let mut random = [0u8; 10];
                random.copy_from_slice(&digest[..10]);
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
                uuid7(millis, &random)
            }
        }
    }

    fn write(&self, tx: &Connection) -> Stored<()> {
        // the three in one statement (Gate P on PostgreSQL)
        tx.execute(
            "UPDATE of_counter SET value = CASE name WHEN 'position' THEN CAST(?1 AS INTEGER) \
             WHEN 'txn' THEN CAST(?2 AS INTEGER) ELSE CAST(?3 AS INTEGER) END \
             WHERE name IN ('position', 'txn', 'object')",
            params![self.position, self.txn, self.object],
        )?;
        Ok(())
    }
}

/// A counter's next value, for the upgrade's record (`crate::release`).
pub(crate) fn next_counter(tx: &Connection, name: &str) -> Stored<i64> {
    next(tx, name)
}

fn next(tx: &Connection, name: &str) -> Stored<i64> {
    tx.execute(
        "UPDATE of_counter SET value = value + 1 WHERE name = ?1",
        params![name],
    )?;
    Ok(tx.query_row(
        "SELECT value FROM of_counter WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )?)
}

/// The statement a page of history reads one object's positions by, its
/// object `?1`, the position it goes on from `?2` and its limit `?3`, which
/// `of_event_by_object` answers alone, in either order, without a sort; and
/// the position it starts from without a cursor (ADR-0243 decision 2).
pub(crate) fn history_read(newest_first: bool) -> (String, i64) {
    let (order, start) = if newest_first {
        ("position < ?2 ORDER BY position DESC", i64::MAX)
    } else {
        ("position > ?2 ORDER BY position", 0)
    };
    (
        format!("SELECT position FROM of_event WHERE object_id = ?1 AND {order} LIMIT ?3"),
        start,
    )
}

const EVENT_SELECT: &str = "SELECT position, object_id, object_seq, transition, from_state, to_state, changes_state, \
    source, actor_id, actor_kind, declaration_version, recorded_at, occurred_at, imported, payload, actor_principal, \
    cause_position, reads, context, retries, batch FROM of_event";

fn event_row(r: &crate::db::Row<'_>) -> crate::db::Result<Event> {
    let position: i64 = r.get(0)?;
    let recorded: String = r.get(11)?;
    let occurred: Option<String> = r.get(12)?;
    let payload: String = r.get(14)?;
    let what = |column: &str| format!("event {position}'s {column}");
    Ok(Event {
        position: r.get(0)?,
        object_id: r.get(1)?,
        object_seq: r.get(2)?,
        transition: r.get(3)?,
        from_state: r.get(4)?,
        to_state: r.get(5)?,
        changes_state: r.get::<_, i64>(6)? != 0,
        source: r.get(7)?,
        actor_id: r.get(8)?,
        actor_kind: r.get(9)?,
        principal: r.get(15)?,
        cause: r.get(16)?,
        declaration_version: r.get(10)?,
        recorded_at: time_column(11, &recorded, &what("recorded_at"))?,
        occurred_at: occurred
            .as_deref()
            .map(|t| time_column(12, t, &what("occurred_at")))
            .transpose()?,
        imported: r.get::<_, i64>(13)? != 0,
        payload: serde_json::from_str(&payload).map_err(|_| undecodable(14, &what("payload")))?,
        reads: json_column(r, 17, &what("reads"))?.as_object().map_or_else(
            || serde_json::json!({}),
            |o| serde_json::Value::Object(o.clone()),
        ),
        context: r.get(18)?,
        retries: r.get(19)?,
        batch: r.get(20)?,
    })
}

fn snapshot<'l>(
    conn: &'l Connection,
    lib: &'l Library,
    earlier: &'l BTreeMap<i64, Library>,
    now: i64,
) -> Stored<World<'l>> {
    release_held(conn)?;
    // the objects, the log, the subscriptions' cursors and the admissions
    // are read where an operation reads them (ADR-0162 steps 1 and 2; the
    // last two, `research/write-throughput.md` §6)
    let mut world = World::new(lib, now).reading_from(conn);
    world.earlier = earlier;
    Ok(world)
}

/// Every external identifier the store holds, by source and value, and
/// the object that holds it.
pub(crate) fn read_external_all(conn: &Connection) -> Stored<BTreeMap<(String, String), String>> {
    let mut ids = conn.prepare("SELECT source, value, object_id FROM of_external_id")?;
    let rows = ids.query_map([], |r| {
        Ok((
            (r.get::<_, String>(0)?, r.get::<_, String>(1)?),
            r.get::<_, String>(2)?,
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The object an external identifier names, by its source and value.
pub(crate) fn read_external(
    conn: &Connection,
    source: &str,
    value: &str,
) -> Stored<Option<String>> {
    let mut stmt = conn
        .prepare_cached("SELECT object_id FROM of_external_id WHERE source = ?1 AND value = ?2")?;
    let mut rows = stmt.query_map(params![source, value], |r| r.get::<_, String>(0))?;
    Ok(rows.next().transpose()?)
}

/// The object whose legacy key an external identifier is, a key the import
/// keeps and no attribute holds (`TODO.md` H4).
pub(crate) fn read_legacy_key(
    conn: &Connection,
    source: &str,
    value: &str,
) -> Stored<Option<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT object_id FROM of_external_id WHERE source = ?1 AND value = ?2 AND attribute = ''",
    )?;
    let mut rows = stmt.query_map(params![source, value], |r| r.get::<_, String>(0))?;
    Ok(rows.next().transpose()?)
}

/// An object's legacy entries, by ordinal, a damaged one refused.
pub(crate) fn read_legacy(conn: &Connection, id: &str) -> Stored<Vec<crate::world::LegacyEntry>> {
    let mut entries = conn.prepare_cached(
        "SELECT ordinal, kind, occurred_at, payload, kept FROM of_legacy_entry WHERE object_id = ?1 ORDER BY ordinal",
    )?;
    let rows = entries.query_map(params![id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (ordinal, kind, at, payload, kept) = row?;
        let damaged = |column: &str| {
            StoreError(format!(
                "{id}'s legacy entry {ordinal}'s {column}, which does not decode"
            ))
        };
        out.push(crate::world::LegacyEntry {
            ordinal,
            kind,
            occurred_at: parse_timestamp(&at).ok_or_else(|| damaged("occurred_at"))?,
            payload: serde_json::from_str(&payload).map_err(|_| damaged("payload"))?,
            kept: serde_json::from_str(&kept).map_err(|_| damaged("kept"))?,
        });
    }
    Ok(out)
}

/// The position of each event the import recorded.
pub(crate) fn read_imported(conn: &Connection) -> Stored<std::collections::BTreeSet<i64>> {
    let mut imported = conn.prepare("SELECT position FROM of_event WHERE imported = 1")?;
    let rows = imported.query_map([], |r| r.get::<_, i64>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Each subscription's acknowledged cursor, by its id, a position on SQLite.
pub(crate) fn read_acknowledged(conn: &Connection) -> Stored<BTreeMap<String, i64>> {
    let mut positions =
        conn.prepare("SELECT subscription_id, acknowledged FROM of_subscription_position")?;
    let rows = positions.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (id, cursor) = row?;
        let Ok(at) = cursor.parse::<i64>() else {
            return Err(StoreError(format!("{id}'s acknowledged cursor {cursor}")));
        };
        out.insert(id, at);
    }
    Ok(out)
}

/// The position of each event that recorded an admission.
pub(crate) fn read_admitting(conn: &Connection) -> Stored<BTreeSet<i64>> {
    let mut admitting = conn.prepare("SELECT DISTINCT position FROM of_admission")?;
    let rows = admitting.query_map([], |r| r.get::<_, i64>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The type of an object the store holds, from its directory row alone; none
/// where the directory holds no such id.
pub(crate) fn read_type_of(conn: &Connection, id: &str) -> Stored<Option<String>> {
    let mut directory = conn.prepare_cached("SELECT type FROM of_object WHERE id = ?1")?;
    let mut types = directory.query_map(params![id], |r| r.get::<_, String>(0))?;
    Ok(types.next().transpose()?)
}

/// An object the store holds, with every part of its record; none where
/// the directory holds no such id (ADR-0162 step 2).
pub(crate) fn read_object(conn: &Connection, lib: &Library, id: &str) -> Stored<Option<Object>> {
    let mut directory = conn.prepare_cached("SELECT type FROM of_object WHERE id = ?1")?;
    let mut types = directory.query_map(params![id], |r| r.get::<_, String>(0))?;
    let Some(type_) = types.next().transpose()? else {
        return Ok(None);
    };
    let mut found = read_objects(conn, lib, &type_, Scope::One(id))?;
    match (found.pop(), found.is_empty()) {
        (Some(o), true) => Ok(Some(o)),
        _ => Err(StoreError(format!(
            "the directory names {id}, which {} does not hold once",
            table(&type_)
        ))),
    }
}

/// Every object of a concrete type the store holds, in creation order, in
/// one read of its table and one of each other part of their records.
pub(crate) fn read_type(conn: &Connection, lib: &Library, type_: &str) -> Stored<Vec<Object>> {
    read_objects(conn, lib, type_, Scope::Type(table(type_)))
}

/// The objects of a concrete type the store holds in one of the states
/// given, where any are, and whose columns named each hold the value given
/// or none, in creation order, read through the type's state index and its
/// columns (ADR-0162 step 3); none where a value has no column to compare
/// in, a set's or an absent one; and of them, where `since` names a time or
/// a date attribute, those whose value is at or after the one given, a
/// window's rows read by the column, never the type whole (ADR-0210
/// decision 2).
pub(crate) fn read_type_where_since(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    states: Option<&[String]>,
    columns: &[(&str, &Value)],
    since: Option<(&str, &Value)>,
) -> Stored<Option<Vec<Object>>> {
    if states.is_some_and(<[String]>::is_empty) {
        return Ok(Some(Vec::new()));
    }
    let Some(mut narrowed) = narrowing(conn, lib, type_, states, columns)? else {
        return Ok(None);
    };
    if let Some((n, v)) = since {
        let Some(a) = lib
            .type_(type_)
            .and_then(|t| t.attribute(n))
            .filter(|a| !a.many && comparable(v, &a.declared))
        else {
            return Ok(None);
        };
        match to_sql(v) {
            Ok(Sql::Null) | Err(_) => return Ok(None),
            Ok(sql) => narrowed.since = Some((quote(&column(n, a)), sql)),
        }
    }
    Ok(Some(read_objects(
        conn,
        lib,
        type_,
        Scope::Where(table(type_), narrowed),
    )?))
}

/// The objects of a concrete type after a place in creation order, the
/// first so many of those in the states and holding the values given, each
/// as [`read_type_where_since`] reads it: the next of a read in order from a
/// cursor, never the type whole, which each page of a query read again
/// (READ-PAGES); none where a value has no column to compare in.
pub(crate) fn read_type_from(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    states: Option<&[String]>,
    columns: &[(&str, &Value)],
    after: i64,
    first: usize,
) -> Stored<Option<Vec<Object>>> {
    if states.is_some_and(<[String]>::is_empty) {
        return Ok(Some(Vec::new()));
    }
    let Some(mut narrowed) = narrowing(conn, lib, type_, states, columns)? else {
        return Ok(None);
    };
    narrowed.bound = Some((table(type_), after, first));
    Ok(Some(read_objects(
        conn,
        lib,
        type_,
        Scope::Where(table(type_), narrowed),
    )?))
}

/// What [`read_type_where_since`] narrows a type's rows to, or none where a value
/// has no column to compare in; a column the table holds no null in is
/// compared alone, which its index serves (`storage-schema.md` §5).
fn narrowing(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    states: Option<&[String]>,
    columns: &[(&str, &Value)],
) -> Stored<Option<Narrowed>> {
    let Some(t) = lib.type_(type_) else {
        return Err(StoreError(format!(
            "the directory names a type {type_} the library lacks"
        )));
    };
    let required = if columns.is_empty() {
        BTreeSet::new()
    } else {
        not_null(conn, lib, &table(type_))?
    };
    let mut narrowed = Narrowed {
        states: states.map(<[String]>::to_vec),
        columns: Vec::new(),
        bound: None,
        since: None,
    };
    for (n, v) in columns {
        let Some(a) = t
            .attribute(n)
            .filter(|a| !a.many && comparable(v, &a.declared))
        else {
            return Ok(None);
        };
        let col = column(n, a);
        match to_sql(v) {
            Ok(Sql::Null) | Err(_) => return Ok(None),
            Ok(sql) => {
                let nullable = !required.contains(&col);
                narrowed.columns.push((quote(&col), sql, nullable));
            }
        }
    }
    Ok(Some(narrowed))
}

/// The columns of a table that hold no null, as the table declares them:
/// a required attribute's, unless the table was built relaxed; held by the
/// connection for the library's version on PostgreSQL, so each read of them
/// is no round trip to its catalog (ADR-0213).
fn not_null(conn: &Connection, lib: &Library, name: &str) -> Stored<BTreeSet<String>> {
    Ok(conn.not_null_held(&format!("{name} {}", lib.version), || {
        let mut info = conn.prepare(&format!("PRAGMA table_info({})", quote(name)))?;
        let rows = info.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(3)?)))?;
        let mut out = BTreeSet::new();
        for row in rows {
            let (col, notnull) = row?;
            if notnull != 0 {
                out.insert(col);
            }
        }
        Ok(out)
    })?)
}

/// What a read of a type's objects narrows them to: a state among those
/// given, where any are, and each column holding its value or none, since an
/// absent value compares as unknown and not as unequal; a column marked as
/// holding no null is compared alone.
struct Narrowed {
    states: Option<Vec<String>>,
    columns: Vec<(String, Sql, bool)>,
    /// Where it reads from a place in creation order: its table, the place,
    /// and how many rows at most (READ-PAGES).
    bound: Option<(String, i64, usize)>,
    /// A column holding a time or a date at or after a value, a row with
    /// none passed over, as a window passes it over (ADR-0210 decision 2).
    since: Option<(String, Sql)>,
}

impl Narrowed {
    /// The conditions on a row of the type's table, its columns prefixed as
    /// given, and the parameters they bind: where it reads from a place, the
    /// rows after it in creation order that meet the rest, the first so
    /// many, which a read of each object's sets narrows to alike.
    fn conditions(&self, prefix: &str) -> (String, Vec<Sql>) {
        let Some((table, after, first)) = &self.bound else {
            return self.unbounded(prefix);
        };
        let (inner, mut bound) = self.unbounded("t2.");
        bound.push(Sql::Integer(*after));
        let place = bound.len();
        bound.push(Sql::Integer(i64::try_from(*first).unwrap_or(i64::MAX)));
        let most = bound.len();
        let meets = if inner.is_empty() {
            String::new()
        } else {
            format!("{inner} AND ")
        };
        (
            format!(
                "{prefix}id IN (SELECT t2.id FROM {table} t2 JOIN of_object o2 ON o2.id = t2.id WHERE {meets}o2.rowid > ?{place} ORDER BY o2.rowid LIMIT ?{most})"
            ),
            bound,
        )
    }

    /// The conditions on its states and columns alone.
    fn unbounded(&self, prefix: &str) -> (String, Vec<Sql>) {
        let mut parts = Vec::new();
        let mut bound = Vec::new();
        if let Some(states) = &self.states {
            let marks: Vec<String> = states
                .iter()
                .map(|st| {
                    bound.push(Sql::Text(st.clone()));
                    format!("?{}", bound.len())
                })
                .collect();
            parts.push(format!("{prefix}state IN ({})", marks.join(", ")));
        }
        for (c, v, nullable) in &self.columns {
            bound.push(v.clone());
            let n = bound.len();
            parts.push(if *nullable {
                format!("({prefix}{c} = ?{n} OR {prefix}{c} IS NULL)")
            } else {
                format!("{prefix}{c} = ?{n}")
            });
        }
        if let Some((c, v)) = &self.since {
            bound.push(v.clone());
            parts.push(format!("{prefix}{c} >= ?{}", bound.len()));
        }
        (parts.join(" AND "), bound)
    }
}

/// Every object the store holds, in creation order: each type's rows in one
/// read of its table, and each other part of their records in one read of
/// its table, as a load of the whole store is cheapest. A type the directory
/// names that the library lacks is refused, never passed over.
pub(crate) fn read_all(conn: &Connection, lib: &Library) -> Stored<Vec<Object>> {
    let mut directory = conn.prepare("SELECT DISTINCT type FROM of_object")?;
    let types = directory
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let mut objects = BTreeMap::new();
    for type_ in &types {
        objects.append(&mut read_rows(conn, lib, type_, &Scope::All)?);
    }
    let of: BTreeMap<String, String> = objects
        .iter()
        .map(|(id, o)| (id.clone(), o.type_.clone()))
        .collect();
    let mut parts = read_parts(conn, lib, &Scope::All, &of)?;
    for (id, o) in &mut objects {
        o.parts = parts.remove(id).unwrap_or_default().held();
    }
    let mut all: Vec<Object> = objects.into_values().collect();
    all.sort_by_key(|o| o.order);
    Ok(all)
}

/// Which objects a read of the store fetches: one by id, every one a type's
/// table holds, those of a type's table it narrows to, or every one.
enum Scope<'a> {
    One(&'a str),
    /// The objects of one concrete type named, each by its id.
    Ids(&'a [String]),
    Type(String),
    Where(String, Narrowed),
    All,
}

impl Scope<'_> {
    /// The condition on a type's row: its id, or its state among those given.
    fn on_row(&self) -> String {
        match self {
            Scope::One(_) => "WHERE t.id = ?1".into(),
            Scope::Ids(ids) => format!("WHERE t.id IN ({})", marks(ids.len())),
            Scope::Where(_, narrowed) => format!("WHERE {}", narrowed.conditions("t.").0),
            Scope::Type(_) | Scope::All => String::new(),
        }
    }

    /// The condition a read of a part of the records takes on its
    /// `object_id`, joined to what precedes it by the keyword given; none
    /// for every object.
    fn on_object(&self, keyword: &str) -> String {
        match self {
            Scope::One(_) => format!(" {keyword} object_id = ?1"),
            Scope::Ids(ids) => format!(" {keyword} object_id IN ({})", marks(ids.len())),
            Scope::Type(table) => format!(" {keyword} object_id IN (SELECT id FROM {table})"),
            Scope::Where(table, narrowed) => format!(
                " {keyword} object_id IN (SELECT id FROM {table} WHERE {})",
                narrowed.conditions("").0
            ),
            Scope::All => String::new(),
        }
    }

    /// What a read binds: the one id, or what it narrows by.
    fn bound(&self) -> Vec<Sql> {
        match self {
            Scope::One(id) => vec![Sql::Text((*id).to_string())],
            Scope::Ids(ids) => ids.iter().map(|id| Sql::Text(id.clone())).collect(),
            Scope::Where(_, narrowed) => narrowed.conditions("").1,
            Scope::Type(_) | Scope::All => Vec::new(),
        }
    }
}

/// The ids of a type's objects superseded by an object, by the index on
/// their successor's column (ADR-0191 decision 5).
pub(crate) fn read_superseded_into(
    conn: &Connection,
    type_: &str,
    id: &str,
) -> Stored<Vec<String>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT id FROM {} WHERE superseded_by = ?1",
        table(type_)
    ))?;
    let ids = stmt
        .query_map([id], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

/// The actors whose identities are equal but for the case of their ASCII
/// letters, each group's object ids sorted by their text, across every actor
/// type: which an earlier release took, and this one takes as one actor
/// (eighth production review CASE-PAIR, ADR-0195 decision 2).
pub fn identity_groups(conn: &Connection, lib: &Library) -> Stored<Vec<Vec<String>>> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (tn, t) in &lib.types {
        let Some((attr, _)) = t.actor_identity() else {
            continue;
        };
        let Some(a) = t.attribute(attr).filter(|a| !a.many && !t.abstract_) else {
            continue;
        };
        let mut stmt = conn.prepare(&format!(
            "SELECT id, lower({col}) FROM {} WHERE {col} IS NOT NULL",
            table(tn),
            col = quote(&column(attr, a))
        ))?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, folded) = row?;
            by.entry(folded).or_default().push(id);
        }
    }
    Ok(by
        .into_values()
        .filter(|ids| ids.len() > 1)
        .map(|mut ids| {
            ids.sort();
            ids
        })
        .collect())
}

/// The ids of a type's objects whose text attribute, its ASCII letters
/// folded to lower case, is the text given folded: by the index on the
/// folded column an actor's identity has (ADR-0194 decision 1).
pub(crate) fn read_ids_folded(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    attr: &str,
    text: &str,
) -> Stored<Vec<String>> {
    let Some(a) = lib
        .type_(type_)
        .and_then(|t| t.attribute(attr))
        .filter(|a| !a.many && !a.derived_end())
    else {
        return Ok(Vec::new());
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT id FROM {} WHERE lower({}) = ?1",
        table(type_),
        quote(&column(attr, a))
    ))?;
    let ids = stmt
        .query_map([text.to_ascii_lowercase()], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

/// A read of a concrete type's ids by the values of its attributes, each
/// compared in its column.
pub(crate) struct Keyed {
    table: String,
    conditions: Vec<(String, Sql)>,
}

impl Keyed {
    /// What tells this read from another: two alike find the same ids in a
    /// store not written since.
    pub(crate) fn key(&self) -> String {
        format!("{}\u{1f}{:?}", self.table, self.conditions)
    }
}

/// The read of a concrete type's ids whose attributes hold the values
/// given; none where a value has no column to compare in.
pub(crate) fn keyed(lib: &Library, type_: &str, key: &[(&str, &Value)]) -> Stored<Option<Keyed>> {
    let Some(t) = lib.type_(type_) else {
        return Err(StoreError(format!(
            "the directory names a type {type_} the library lacks"
        )));
    };
    let mut conditions = Vec::new();
    for (n, v) in key {
        let Some(a) = t
            .attribute(n)
            .filter(|a| !a.many && comparable(v, &a.declared))
        else {
            return Ok(None);
        };
        let sql = match to_sql(v) {
            Ok(Sql::Null) | Err(_) => return Ok(None),
            Ok(sql) => sql,
        };
        conditions.push((quote(&column(n, a)), sql));
    }
    if conditions.is_empty() {
        return Ok(None);
    }
    Ok(Some(Keyed {
        table: table(type_),
        conditions,
    }))
}

/// The ids the reads given find, in one statement however many reads
/// there are, never a round trip each on PostgreSQL, which would be one an
/// actor type for each request's actor (`research/write-throughput.md` §6).
pub(crate) fn read_ids_keyed(conn: &Connection, reads: &[Keyed]) -> Stored<Vec<String>> {
    if reads.is_empty() {
        return Ok(Vec::new());
    }
    let mut values = Vec::new();
    let mut selects = Vec::new();
    for r in reads {
        let mut conditions = Vec::new();
        for (c, v) in &r.conditions {
            values.push(v.clone());
            conditions.push(format!("{c} = ?{}", values.len()));
        }
        selects.push(format!(
            "SELECT id FROM {} WHERE {}",
            r.table,
            conditions.join(" AND ")
        ));
    }
    let mut stmt = conn.prepare(&selects.join(" UNION ALL "))?;
    let ids = stmt
        .query_map(crate::db::params_from_iter(values.iter()), |r| {
            r.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

/// The ids of the objects of a concrete type that one of it corrects, read
/// by the index on its stored `corrects` end; none for a type without one.
pub(crate) fn read_corrected(
    conn: &Connection,
    lib: &Library,
    type_: &str,
) -> Stored<BTreeSet<String>> {
    let Some(t) = lib.type_(type_) else {
        return Err(StoreError(format!(
            "the directory names a type {type_} the library lacks"
        )));
    };
    let mut out = BTreeSet::new();
    let Some(a) = t
        .attribute("corrects")
        .filter(|a| !a.many && matches!(a.declared, Declared::Reference(_)))
    else {
        return Ok(out);
    };
    let col = quote(&column("corrects", a));
    let mut q = conn.prepare(&format!(
        "SELECT {col} FROM {} WHERE {col} IS NOT NULL",
        table(type_)
    ))?;
    for id in q.query_map([], |r| r.get::<_, String>(0))? {
        out.insert(id?);
    }
    Ok(out)
}

/// What `exceptions(type)` lists of the concrete types given, as the store
/// holds it: the ids of the objects whose state an assertion last set, read
/// by the asserted-state index, and of those holding a standing admission,
/// by the admissions (`storage-schema.md` §3.2, §5).
pub(crate) fn read_excepted(
    conn: &Connection,
    types: &[&str],
) -> Stored<(BTreeSet<String>, BTreeSet<String>)> {
    let mut asserted = BTreeSet::new();
    for t in types {
        let mut q = conn.prepare(&format!(
            "SELECT id FROM {} WHERE state_source = 'asserted'",
            table(t)
        ))?;
        for id in q.query_map([], |r| r.get::<_, String>(0))? {
            asserted.insert(id?);
        }
    }
    let mut admitted = BTreeSet::new();
    if !types.is_empty() {
        let marks = vec!["?"; types.len()].join(", ");
        let mut q = conn.prepare(&format!(
            "SELECT DISTINCT a.object_id FROM of_admission a JOIN of_object o ON o.id = a.object_id \
             WHERE a.discharged_position IS NULL AND o.type IN ({marks})"
        ))?;
        for id in q.query_map(crate::db::params_from_iter(types), |r| {
            r.get::<_, String>(0)
        })? {
            admitted.insert(id?);
        }
    }
    Ok((asserted, admitted))
}

/// The parts of one object's record beyond its row (ADR-0165).
pub(crate) fn read_parts_of(
    conn: &Connection,
    lib: &Library,
    id: &str,
    type_: &str,
) -> Stored<crate::world::Parts> {
    let types = BTreeMap::from([(id.to_string(), type_.to_string())]);
    Ok(read_parts(conn, lib, &Scope::One(id), &types)?
        .remove(id)
        .unwrap_or_default())
}

/// How many objects' records one read of each part's table takes, by id.
const PARTS_CHUNK: usize = 400;

/// `?1, ?2, …` for a list of `n` values bound in order.
fn marks(n: usize) -> String {
    (1..=n)
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The parts of the records of the objects of a concrete type given, by
/// id, a few hundred to each read of each part's table (ADR-0165), never
/// the records of every object of the type (thirteenth production review
/// N3).
pub(crate) fn read_parts_of_ids(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    ids: &[String],
) -> Stored<BTreeMap<String, crate::world::Parts>> {
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(PARTS_CHUNK) {
        let types: BTreeMap<String, String> = chunk
            .iter()
            .map(|id| (id.clone(), type_.to_string()))
            .collect();
        out.extend(read_parts(conn, lib, &Scope::Ids(chunk), &types)?);
    }
    Ok(out)
}

/// The place in creation order of each object named that the directory
/// holds, a few hundred ids to each read, never each object loaded whole by
/// queries of its own, two round trips an object on PostgreSQL (Gate P on
/// PostgreSQL, ADR-0213).
pub(crate) fn read_orders(conn: &Connection, ids: &[String]) -> Stored<BTreeMap<String, i64>> {
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(PARTS_CHUNK) {
        let mut q = conn.prepare(&format!(
            "SELECT id, rowid FROM of_object WHERE id IN ({})",
            marks(chunk.len())
        ))?;
        let rows = q.query_map(crate::db::params_from_iter(chunk), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (id, order) = row?;
            out.insert(id, order);
        }
    }
    Ok(out)
}

/// The highest place in creation order the store holds, 0 where it holds
/// no object.
pub(crate) fn read_max_order(conn: &Connection) -> Stored<i64> {
    Ok(
        conn.query_row("SELECT COALESCE(MAX(rowid), 0) FROM of_object", [], |r| {
            r.get(0)
        })?,
    )
}

/// The objects of a concrete type in the scope given, in creation order,
/// each with its directory row, its type's row and sets, its flow data, its
/// write index, its standing admissions and whether its own erasure is
/// recorded.
fn read_objects(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    scope: Scope<'_>,
) -> Stored<Vec<Object>> {
    let objects = read_rows(conn, lib, type_, &scope)?;
    let mut all: Vec<Object> = objects.into_values().collect();
    all.sort_by_key(|o| o.order);
    Ok(all)
}

/// The objects of a concrete type in the scope given, by id, each with its
/// directory row and its type's row and sets, the other parts of its record
/// empty.
fn read_rows(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    scope: &Scope<'_>,
) -> Stored<BTreeMap<String, Object>> {
    let Some(t) = lib.type_(type_) else {
        return Err(StoreError(format!(
            "the directory names a type {type_} the library lacks"
        )));
    };
    let name = table(type_);
    let only = scope.bound();
    let of_row = scope.on_row();
    // a type's sets are read whole with its rows, an object's alone, and
    // those of a type's objects in some states by the same condition
    let of_set = match scope {
        Scope::One(_) | Scope::Ids(_) | Scope::Where(..) => scope.on_object("WHERE"),
        Scope::Type(_) | Scope::All => String::new(),
    };
    let scalars: Vec<&(String, Attribute)> = t.attributes.iter().filter(|(_, a)| !a.many).collect();
    let superseding = t.states.iter().any(|(_, s)| s.superseding);
    let mut cols = vec![
        "o.rowid".to_string(),
        "t.id".into(),
        "o.created_at".into(),
        "o.created_by_kind".into(),
        "o.created_dated".into(),
        "o.recorded_from".into(),
        "t.state".into(),
        "t.version".into(),
        "t.state_source".into(),
    ];
    if superseding {
        cols.push("t.superseded_by".into());
    }
    let first = cols.len();
    // each attribute's column, a value's followed by its fields' (ADR-0254)
    let read_cols: Vec<String> = scalars
        .iter()
        .flat_map(|(n, a)| {
            std::iter::once(column(n, a))
                .chain(value_fields(lib, a).iter().map(|(f, _)| field_column(n, f)))
        })
        .collect();
    cols.extend(read_cols.iter().map(|c| format!("t.{}", quote(c))));
    let mut stmt = conn.prepare(&format!(
        "SELECT {} FROM {name} t JOIN of_object o ON o.id = t.id {of_row}",
        cols.join(", ")
    ))?;
    let read = stmt.query_map(crate::db::params_from_iter(&only), |r| {
        let mut values = Vec::new();
        for i in 0..read_cols.len() {
            values.push(r.get::<_, Sql>(i + first)?);
        }
        Ok((
            (
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? != 0,
                r.get::<_, String>(5)?,
            ),
            (
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, String>(8)?,
                if superseding {
                    r.get::<_, Option<String>>(9)?
                } else {
                    None
                },
                values,
            ) as RowFields,
        ))
    })?;
    let mut objects: BTreeMap<String, Object> = BTreeMap::new();
    for row in read {
        let ((order, id, created_at, kind, created_dated, from), fields) = row?;
        let (state, version, source, superseded_by, values) = fields;
        let at = |text: &str, what: &str| {
            parse_timestamp(text).ok_or_else(|| StoreError(format!("{id}'s {what} {text}")))
        };
        let created_at = at(&created_at, "creation time")?;
        let recorded_from = at(&from, "recorded_from")?;
        let mut attrs = BTreeMap::new();
        let mut values = values.into_iter();
        for (n, a) in scalars.iter().map(|x| (&x.0, &x.1)) {
            let v = values.next().unwrap_or(Sql::Null);
            // a value where it is held, of its fields (ADR-0254 decision 6)
            if let Declared::Value(vt) = &a.declared {
                let mut fields = BTreeMap::new();
                for (f, fa) in value_fields(lib, a) {
                    let held = values.next().unwrap_or(Sql::Null);
                    fields.insert(f.clone(), from_sql(held, &fa.declared, lib)?);
                }
                if !matches!(v, Sql::Null) {
                    attrs.insert(
                        n.clone(),
                        Value::Record {
                            value_type: vt.clone(),
                            fields,
                        },
                    );
                }
                continue;
            }
            let v = from_sql(v, &a.declared, lib)?;
            if !v.is_absent() {
                attrs.insert(n.clone(), v);
            }
        }
        for (n, _) in t.attributes.iter().filter(|(_, a)| a.stored_set()) {
            attrs.insert(n.clone(), Value::Set(Vec::new()));
        }
        objects.insert(
            id.clone(),
            Object {
                superseded_by,
                id,
                type_: type_.to_string(),
                state,
                version,
                attrs,
                created_at,
                created_by_kind: kind,
                order,
                // the rest of its record is read on first use (ADR-0165)
                parts: std::cell::OnceCell::new(),
                created_dated,
                recorded_from,
                state_source: Some(source),
            },
        );
    }
    // each set's items, in order
    for (n, a) in t.attributes.iter().filter(|(_, a)| a.stored_set()) {
        let mut set = conn.prepare(&format!(
            "SELECT object_id, value FROM {}{of_set} ORDER BY object_id, ordinal",
            quote(&format!("{name}__{n}"))
        ))?;
        let items = set.query_map(crate::db::params_from_iter(&only), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Sql>(1)?))
        })?;
        for item in items {
            let (id, v) = item?;
            let v = from_sql(v, &a.declared, lib)?;
            if let Some(Value::Set(items)) = objects.get_mut(&id).and_then(|o| o.attrs.get_mut(n)) {
                items.push(v);
            }
        }
    }
    Ok(objects)
}

/// The parts of the records of the objects given, by id with their types,
/// beyond their rows, for the scope given: their flow data, write index,
/// standing admissions and whether their own erasure is recorded, an object
/// with none of a part holding it empty.
fn read_parts(
    conn: &Connection,
    lib: &Library,
    scope: &Scope<'_>,
    types: &BTreeMap<String, String>,
) -> Stored<BTreeMap<String, crate::world::Parts>> {
    let only = scope.bound();
    crate::world::records_counted(types.len());
    let mut parts: BTreeMap<String, crate::world::Parts> = types
        .keys()
        .map(|id| (id.clone(), crate::world::Parts::default()))
        .collect();
    // each name the parts repeat held once for every object read
    let mut names = crate::world::Names::default();
    spans(conn, lib, scope, types, &mut parts, &mut names)?;
    let mut index = conn.prepare(&format!(
        "SELECT object_id, attribute, position FROM of_attribute_write{}",
        scope.on_object("WHERE")
    ))?;
    let rows = index.query_map(crate::db::params_from_iter(&only), |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    for row in rows {
        let (id, attribute, position) = row?;
        if let Some(p) = parts.get_mut(&id) {
            p.writes.insert(names.of(&attribute), position);
        }
    }
    // an object whose own erasure is recorded: not one an erasure of
    // another redacted or a proposal it invalidated, whose events are of
    // its source too (DESIGN.md §8)
    let mut erasures = conn.prepare(&format!(
        "SELECT DISTINCT object_id FROM of_event WHERE source = 'erased' \
         AND transition NOT IN ('redact', 'invalidate'){}",
        scope.on_object("AND")
    ))?;
    let rows = erasures.query_map(crate::db::params_from_iter(&only), |r| {
        r.get::<_, String>(0)
    })?;
    for row in rows {
        if let Some(p) = parts.get_mut(&row?) {
            p.erased = true;
        }
    }
    // the admissions that stand
    let mut standing = conn.prepare(&format!(
        "SELECT object_id, invariant FROM of_admission WHERE discharged_position IS NULL{}",
        scope.on_object("AND")
    ))?;
    let rows = standing.query_map(crate::db::params_from_iter(&only), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, invariant) = row?;
        if let Some(p) = parts.get_mut(&id) {
            p.admissions.insert(invariant);
        }
    }
    Ok(parts)
}

/// The spans of the dimensions named, of every object of a concrete type,
/// from the interval index by the type's table, in each dimension's order
/// as [`spans`] reads them: what a metric over intervals that never reads
/// `held` reads, never each object's record whole (the audit's cost B3,
/// ADR-0205 decision 13).
pub(crate) fn read_type_spans(
    conn: &Connection,
    lib: &Library,
    type_: &str,
    dimensions: &[&str],
) -> Stored<BTreeMap<String, crate::eval::Spans>> {
    let mut out: BTreeMap<String, crate::eval::Spans> = BTreeMap::new();
    let mut names = crate::world::Names::default();
    if dimensions.is_empty() {
        return Ok(out);
    }
    let marks: Vec<String> = (1..=dimensions.len()).map(|i| format!("?{i}")).collect();
    let mut stmt = conn.prepare(&format!(
        "SELECT {SPAN_COLUMNS} FROM of_interval i JOIN {} o ON o.id = i.object_id \
         WHERE i.dimension IN ({}) \
         ORDER BY i.object_id, i.dimension, i.entered_position, i.entered_at",
        table(type_),
        marks.join(", ")
    ))?;
    let rows = stmt.query_map(crate::db::params_from_iter(dimensions), |r| raw_span(r, 0))?;
    for row in rows {
        let raw = row?;
        let id = raw.id.clone();
        if let Some((dimension, span)) = decoded_span(lib, type_, raw, &mut names)? {
            out.entry(id)
                .or_default()
                .entry(dimension)
                .or_default()
                .push(span);
        }
    }
    Ok(out)
}

/// The flow data of the objects given, from the interval index, in each
/// dimension's order.
fn spans(
    conn: &Connection,
    lib: &Library,
    scope: &Scope<'_>,
    types: &BTreeMap<String, String>,
    parts: &mut BTreeMap<String, crate::world::Parts>,
    names: &mut crate::world::Names,
) -> Stored<()> {
    let only = scope.bound();
    let mut stmt = conn.prepare(&format!(
        "SELECT {SPAN_COLUMNS} FROM of_interval i{} \
         ORDER BY i.object_id, i.dimension, i.entered_position, i.entered_at",
        scope.on_object("WHERE")
    ))?;
    let rows = stmt.query_map(crate::db::params_from_iter(&only), |r| raw_span(r, 0))?;
    for row in rows {
        let raw = row?;
        let (Some(type_), Some(p)) = (types.get(&raw.id), parts.get_mut(&raw.id)) else {
            return Err(StoreError(format!(
                "an interval of {}, which the directory lacks",
                raw.id
            )));
        };
        if let Some((dimension, span)) = decoded_span(lib, type_, raw, names)? {
            p.spans.entry(dimension).or_default().push(span);
        }
    }
    // each object's spans held at their length, where a vector grown a row
    // at a time keeps up to half again in capacity, for as long as the
    // object is held: a publish holds every object of the store (MEMORY)
    for p in parts.values_mut() {
        for spans in p.spans.values_mut() {
            spans.shrink_to_fit();
        }
    }
    Ok(())
}

/// An interval's columns, as [`raw_span`] reads them.
const SPAN_COLUMNS: &str = "i.object_id, i.dimension, i.value, i.entered_position, i.left_position, \
     i.entered_at, i.left_at, i.entered_by, i.entered_by_kind, i.migrated, i.declaration_version, \
     i.legacy, i.corrected_by";

/// An interval's row as the store holds it, its value not yet decoded.
struct RawSpan {
    id: String,
    dimension: String,
    value: Sql,
    entered_position: i64,
    left_position: Option<i64>,
    entered_at: String,
    left_at: Option<String>,
    by: Option<String>,
    kind: String,
    migrated: bool,
    declaration_version: i64,
    legacy: bool,
    corrected_by: Option<i64>,
}

/// [`SPAN_COLUMNS`] read from a row, starting at the column given.
fn raw_span(r: &crate::db::Row<'_>, at: usize) -> crate::db::Result<RawSpan> {
    Ok(RawSpan {
        id: r.get(at)?,
        dimension: r.get(at + 1)?,
        value: r.get(at + 2)?,
        entered_position: r.get(at + 3)?,
        left_position: r.get(at + 4)?,
        entered_at: r.get(at + 5)?,
        left_at: r.get(at + 6)?,
        by: r.get(at + 7)?,
        kind: r.get(at + 8)?,
        migrated: r.get::<_, i64>(at + 9)? != 0,
        declaration_version: r.get(at + 10)?,
        legacy: r.get::<_, i64>(at + 11)? != 0,
        corrected_by: r.get(at + 12)?,
    })
}

/// An interval of an object of the type given, its value decoded as the
/// type declares its dimension; none for a dimension the installed version
/// no longer declares, whose intervals stay as history and nothing the
/// version declares reads (§10).
fn decoded_span(
    lib: &Library,
    type_: &str,
    raw: RawSpan,
    names: &mut crate::world::Names,
) -> Stored<Option<(crate::world::Name, Span)>> {
    let RawSpan {
        id,
        dimension,
        value,
        entered_position,
        left_position,
        entered_at,
        left_at,
        by,
        kind,
        migrated,
        declaration_version,
        legacy,
        corrected_by,
    } = raw;
    let value = if dimension == "state" {
        match value {
            Sql::Text(name) => Value::State {
                type_: type_.to_string(),
                name,
            },
            other => return Err(StoreError(format!("{id}'s state interval holds {other:?}"))),
        }
    } else {
        let Some(a) = lib.type_(type_).and_then(|t| t.attribute(&dimension)) else {
            return Ok(None);
        };
        from_sql(value, &a.declared, lib)?
    };
    let at = |text: &str| {
        parse_timestamp(text).ok_or_else(|| StoreError(format!("an interval time {text}")))
    };
    let span = Span {
        value,
        entered_position,
        left_position,
        entered_at: at(&entered_at)?,
        left_at: left_at.as_deref().map(at).transpose()?,
        entered_by: by.map(|b| names.of(&b)),
        entered_by_kind: names.of(&kind),
        migrated,
        declaration_version,
        legacy,
        corrected_by,
    };
    Ok(Some((names.of(&dimension), span)))
}

/// A span as a page of `export`'s intervals reads it: by the event that
/// last wrote it, its object and its type, and the transition whose event
/// opened it.
#[derive(Clone, Debug)]
pub struct CursoredSpan {
    pub cursor: i64,
    pub object_id: String,
    pub type_: String,
    pub dimension: String,
    pub span: Span,
    pub transition: Option<String>,
    /// The object's place in creation order, which orders the spans one
    /// event wrote.
    pub order: i64,
}

/// The event that last wrote an interval: the one that opened it, closed it,
/// relabelled it in a correction, or carried it to its member's new name in
/// a publish, as `of_interval_by_cursor` indexes it.
const SPAN_CURSOR: &str = "max(i.entered_position, coalesce(i.left_position, 0), \
     coalesce(i.corrected_by, 0), coalesce(i.moved_position, 0))";

/// An interval row a later commit deleted or moved, as the `.intervals`
/// export retracts it at that commit's position (ADR-0205 decision 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retraction {
    pub position: i64,
    pub object_id: String,
    pub dimension: String,
    pub entered_position: i64,
    pub entered_at: i64,
}

/// The retractions of the types given whose position is past `after` and
/// at most `upto`, in position order.
pub(crate) fn read_interval_retractions(
    conn: &Connection,
    types: &[String],
    after: i64,
    upto: i64,
) -> Stored<Vec<Retraction>> {
    let marks: Vec<String> = (0..types.len()).map(|n| format!("?{}", n + 3)).collect();
    let mut binds: Vec<Sql> = vec![Sql::Integer(after), Sql::Integer(upto)];
    binds.extend(types.iter().map(|t| Sql::Text(t.clone())));
    let sql = format!(
        "SELECT r.position, r.object_id, r.dimension, r.entered_position, r.entered_at \
         FROM of_interval_retraction r JOIN of_object o ON o.id = r.object_id \
         WHERE r.position > ?1 AND r.position <= ?2 AND o.type IN ({}) \
         ORDER BY r.position, o.rowid, r.dimension, r.entered_position, r.entered_at",
        marks.join(", ")
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(crate::db::params_from_iter(&binds), |r| {
        let at: String = r.get(4)?;
        Ok(Retraction {
            position: r.get(0)?,
            object_id: r.get(1)?,
            dimension: r.get(2)?,
            entered_position: r.get(3)?,
            entered_at: parse_timestamp(&at).unwrap_or(0),
        })
    })?;
    Ok(rows.collect::<crate::db::Result<_>>()?)
}

/// The intervals of the types given whose cursor is past `after` and at
/// most `upto`, each with its object's type and the transition that opened
/// it: a span an event wrote by the cursor's index, and a legacy span, which
/// no event opened, by its object's first imported event, read by the index
/// on imported events. Neither reads the log or a type whole (eleventh
/// production review N1).
pub(crate) fn read_interval_page(
    conn: &Connection,
    lib: &Library,
    types: &[String],
    after: i64,
    upto: i64,
) -> Stored<Vec<CursoredSpan>> {
    let marks: Vec<String> = (0..types.len()).map(|n| format!("?{}", n + 3)).collect();
    let mut binds: Vec<Sql> = vec![Sql::Integer(after), Sql::Integer(upto)];
    binds.extend(types.iter().map(|t| Sql::Text(t.clone())));
    let opened = "(SELECT t.transition FROM of_event t WHERE t.position = i.entered_position)";
    let written = format!(
        "SELECT {SPAN_CURSOR}, o.type, o.rowid, {opened}, {SPAN_COLUMNS} \
         FROM of_interval i JOIN of_object o ON o.id = i.object_id \
         WHERE {SPAN_CURSOR} > ?1 AND {SPAN_CURSOR} <= ?2 AND i.legacy = 0 AND o.type IN ({})",
        marks.join(", ")
    );
    let legacy = format!(
        "SELECT e.position, o.type, o.rowid, NULL, {SPAN_COLUMNS} \
         FROM of_event e JOIN of_object o ON o.id = e.object_id \
         JOIN of_interval i ON i.object_id = e.object_id \
         WHERE e.imported = 1 AND e.position > ?1 AND e.position <= ?2 AND i.legacy = 1 \
         AND o.type IN ({}) \
         AND NOT EXISTS (SELECT 1 FROM of_event f WHERE f.object_id = e.object_id \
         AND f.imported = 1 AND f.position < e.position)",
        marks.join(", ")
    );
    let mut out = Vec::new();
    let mut names = crate::world::Names::default();
    for sql in [written, legacy] {
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(crate::db::params_from_iter(&binds), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
                raw_span(r, 4)?,
            ))
        })?;
        for row in rows {
            let (cursor, type_, order, transition, raw) = row?;
            let object_id = raw.id.clone();
            if let Some((dimension, span)) = decoded_span(lib, &type_, raw, &mut names)? {
                out.push(CursoredSpan {
                    cursor,
                    object_id,
                    type_,
                    dimension: dimension.to_string(),
                    span,
                    transition,
                    order,
                });
            }
        }
    }
    // in cursor order, and the spans one event wrote in its objects' order,
    // each object's by dimension and then as it was entered, as the
    // object's own read orders them
    out.sort_by(|a, b| {
        (
            a.cursor,
            a.order,
            &a.dimension,
            a.span.entered_position,
            a.span.entered_at,
        )
            .cmp(&(
                b.cursor,
                b.order,
                &b.dimension,
                b.span.entered_position,
                b.span.entered_at,
            ))
    });
    Ok(out)
}

/// The indexes an export of a type's intervals and attempts reads by, which a
/// store opened without them is given: the event that last wrote each
/// interval, the imported events, whose positions are a legacy span's
/// cursor, and each attempt's transaction (eleventh production review N1).
/// Beside the schema, as the actor's are.
const EXPORT_INDEXES: &str = "\
CREATE INDEX IF NOT EXISTS of_interval_by_cursor ON of_interval (max(entered_position, coalesce(left_position, 0), coalesce(corrected_by, 0), coalesce(moved_position, 0)));
CREATE INDEX IF NOT EXISTS of_event_imported ON of_event (position) WHERE imported = 1;
CREATE INDEX IF NOT EXISTS of_attempt_by_txn ON of_attempt (txn);
CREATE INDEX IF NOT EXISTS of_attempt_by_object ON of_attempt (object_id) WHERE object_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS of_attempt_by_proposal ON of_attempt (proposal) WHERE proposal IS NOT NULL;
";

/// The indexes on the actor's columns an erasure rewrites, which a store
/// opened without them is given (ADR-0192 decision 4).
const ACTOR_INDEXES: &str = "\
CREATE INDEX IF NOT EXISTS of_event_by_actor ON of_event (actor_id);
CREATE INDEX IF NOT EXISTS of_event_by_principal ON of_event (actor_principal) WHERE actor_principal IS NOT NULL;
CREATE INDEX IF NOT EXISTS of_attempt_by_principal ON of_attempt (actor_principal) WHERE actor_principal IS NOT NULL;
CREATE INDEX IF NOT EXISTS of_attempt_by_folded_actor ON of_attempt (lower(actor_id));
CREATE INDEX IF NOT EXISTS of_attempt_by_folded_principal ON of_attempt (lower(actor_principal)) WHERE actor_principal IS NOT NULL;
CREATE INDEX IF NOT EXISTS of_interval_by_entered ON of_interval (entered_by) WHERE entered_by IS NOT NULL;
";

/// A key of a JSON object as a JSON pointer names it.
fn pointer_key(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// Each event `select` finds, the first parameter `path`, its payload's
/// value at `pointer` rewritten by `f` where `f` gives another: what an
/// event wrote of an erased identity, where SQL's JSON cannot rewrite it in
/// place (ADR-0209 decision 2).
fn rewrite_written(
    tx: &Connection,
    select: &str,
    path: &str,
    pointer: &str,
    f: impl Fn(&serde_json::Value) -> Option<serde_json::Value>,
) -> Stored<()> {
    rewrite_json(
        tx,
        "of_event",
        "position",
        "payload",
        select,
        params![path],
        |_, payload| {
            let Some(next) = payload.pointer(pointer).and_then(&f) else {
                return false;
            };
            if let Some(slot) = payload.pointer_mut(pointer) {
                *slot = next;
            }
            true
        },
    )
}

/// The most text one statement of an erasure's rewrite binds, beside its
/// [`SPAN_ROWS`] rows, an event holding up to [`EVENT_BYTES`].
const REWRITE_BYTES: usize = EVENT_BYTES;

/// Each row `select` finds, its key and its JSON text the first two
/// columns, edited by `edit` and written back where that changed it, in as
/// few statements as [`SPAN_ROWS`] and [`REWRITE_BYTES`] allow: a value an
/// erasure rewrites, its keys kept in the order the engine wrote them on
/// either backend, which PostgreSQL's `jsonb` would not keep, and each row
/// written once a pass, not once for each value erased in it, since each
/// write leaves a version holding the rest until the housekeeping (records
/// F6; personal data on PostgreSQL 1).
fn rewrite_json(
    tx: &Connection,
    table: &str,
    key: &str,
    column: &str,
    select: &str,
    params: impl crate::db::Params,
    mut edit: impl FnMut(&Sql, &mut serde_json::Value) -> bool,
) -> Stored<()> {
    let found: Vec<(Sql, String)> = {
        let mut stmt = tx.prepare(select)?;
        let rows = stmt.query_map(params, |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut changed: Vec<(Sql, String)> = Vec::new();
    for (at, text) in found {
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if edit(&at, &mut value) {
            let next = value.to_string();
            if next != text {
                changed.push((at, next));
            }
        }
    }
    let mut rows = changed.into_iter().peekable();
    while rows.peek().is_some() {
        let mut binds: Vec<Sql> = Vec::new();
        let mut whens: Vec<String> = Vec::new();
        let mut bytes = 0;
        while let Some((at, text)) = rows.next_if(|(_, t)| {
            whens.is_empty() || (whens.len() < SPAN_ROWS && bytes + t.len() <= REWRITE_BYTES)
        }) {
            bytes += text.len();
            whens.push(format!(
                "WHEN ?{} THEN ?{}",
                binds.len() + 1,
                binds.len() + 2
            ));
            binds.push(at);
            binds.push(Sql::Text(text));
        }
        let keys: Vec<String> = (0..whens.len())
            .map(|k| format!("?{}", 2 * k + 1))
            .collect();
        tx.execute(
            &format!(
                "UPDATE {table} SET {column} = CASE {key} {} END WHERE {key} IN ({})",
                whens.join(" "),
                keys.join(", ")
            ),
            crate::db::params_from_iter(binds),
        )?;
    }
    Ok(())
}

/// The value at `path` in `v`, through objects alone, as `json_set` reads
/// a path of keys.
fn at_path<'a>(v: &'a mut serde_json::Value, path: &[&str]) -> Option<&'a mut serde_json::Value> {
    path.iter()
        .try_fold(v, |v, k| v.as_object_mut()?.get_mut(*k))
}

/// The value at `path` in `v` replaced by what `f` gives for it, where it
/// is held and `f` gives one: whether it was.
fn replaced_at(
    v: &mut serde_json::Value,
    path: &[&str],
    f: impl FnOnce(&serde_json::Value) -> Option<serde_json::Value>,
) -> bool {
    let Some(slot) = at_path(v, path) else {
        return false;
    };
    let Some(next) = f(slot) else {
        return false;
    };
    *slot = next;
    true
}

/// A set's elements taken out of a list that holds them: whether one was.
fn without(v: &mut serde_json::Value, gone: &[serde_json::Value]) -> bool {
    let Some(held) = v.as_array_mut() else {
        return false;
    };
    let before = held.len();
    held.retain(|x| !gone.contains(x));
    held.len() != before
}

fn write(
    tx: &Connection,
    lib: &Library,
    earlier: &BTreeMap<i64, Library>,
    change: &Change,
) -> Stored<()> {
    let mut touched: Vec<(&str, &str, &Span)> = Vec::new();
    for (o, created, event) in &change.writes {
        let Some(t) = lib.type_(&o.type_) else {
            return Err(StoreError(format!(
                "a write to a type {} the library lacks",
                o.type_
            )));
        };
        if *created {
            let at = timestamp_text(o.created_at);
            tx.execute(
                "INSERT INTO of_object (id, type, created_at, created_by_kind, created_dated, recorded_from) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    o.id,
                    o.type_,
                    at,
                    o.created_by_kind,
                    i64::from(o.created_dated),
                    timestamp_text(o.recorded_from)
                ],
            )?;
        }
        tx.execute(
            "INSERT INTO of_event (position, txn, object_id, object_seq, transition, from_state, to_state, changes_state, \
             source, actor_id, actor_kind, declaration_version, taint_version, recorded_at, occurred_at, payload, reads, imported, \
             actor_principal, cause_position, context, retries, batch) \
             VALUES (?1, (SELECT value FROM of_counter WHERE name = 'txn'), ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?13, ?14, ?18, ?15, ?16, ?17, ?19, ?20, ?21)",
            params![
                event.position,
                event.object_id,
                event.object_seq,
                event.transition,
                event.from_state,
                event.to_state,
                i64::from(event.changes_state),
                event.source,
                event.actor_id,
                event.actor_kind,
                event.declaration_version,
                timestamp_text(event.recorded_at),
                event.occurred_at.map(timestamp_text),
                event.payload.to_string(),
                i64::from(event.imported),
                event.principal,
                event.cause,
                event.reads.to_string(),
                event.context,
                change.retries,
                event.batch,
            ],
        )?;
        let name = table(&o.type_);
        // a moved object's row leaves its old type's table, its set tables'
        // rows with it, and its directory row names its new type, the row
        // then made afresh in its own, at the write of the event recording
        // the move, a later write of the object, a redaction's, updating
        // the row it made (ADR-0229 decision 3)
        let moved_from = change
            .moved
            .iter()
            .find(|(id, _)| *id == o.id)
            .map(|(_, from)| from.as_str())
            .filter(|_| event.payload.get("moved").is_some());
        if let Some(from) = moved_from {
            let Some(ft) = lib.type_(from) else {
                return Err(StoreError(format!(
                    "a move from a type {from} the library lacks"
                )));
            };
            let old_name = table(from);
            let sets = ft.attributes.iter().filter(|(_, a)| a.stored_set());
            let mut sides: Vec<String> = sets.map(|(n, _)| format!("{old_name}__{n}")).collect();
            // and those an earlier version dropped or set aside, as its
            // row's columns kept so go with the row
            sides.extend(kept_tables(tx, ft)?.into_iter().map(|(side, _, _)| side));
            for side in sides {
                tx.execute(
                    &format!("DELETE FROM {} WHERE object_id = ?1", quote(&side)),
                    params![o.id],
                )?;
            }
            let gone = tx.execute(
                &format!("DELETE FROM {old_name} WHERE id = ?1"),
                params![o.id],
            )?;
            let named = tx.execute(
                "UPDATE of_object SET type = ?2 WHERE id = ?1 AND type = ?3",
                params![o.id, o.type_, from],
            )?;
            if gone != 1 || named != 1 {
                return Err(StoreError(format!(
                    "the move of {} from {from} found no row of it to move",
                    o.id
                )));
            }
        }
        let made = *created || moved_from.is_some();
        let scalars: Vec<&(String, Attribute)> =
            t.attributes.iter().filter(|(_, a)| !a.many).collect();
        let mut cols = vec![
            "id".to_string(),
            "state".to_string(),
            "version".to_string(),
            "declaration_version".to_string(),
            "last_event".to_string(),
        ];
        let mut vals: Vec<Sql> = vec![
            Sql::Text(o.id.clone()),
            Sql::Text(o.state.clone()),
            Sql::Integer(o.version),
            Sql::Integer(event.declaration_version),
            Sql::Integer(event.position),
        ];
        if t.states.iter().any(|(_, s)| s.superseding) {
            cols.push("superseded_by".to_string());
            vals.push(o.superseded_by.clone().map_or(Sql::Null, Sql::Text));
        }
        // the source of the event that last changed the state (§3)
        // a migration leaves it as it was (§3), a moved row's carried
        if moved_from.is_some() {
            if let Some(source) = &o.state_source {
                cols.push("state_source".to_string());
                vals.push(Sql::Text(source.clone()));
            }
        } else if (*created || event.changes_state) && event.source != "migrated" {
            cols.push("state_source".to_string());
            vals.push(Sql::Text(
                match (event.source.as_str(), event.imported) {
                    (_, true) => "imported",
                    ("asserted", false) => "asserted",
                    _ => "observed",
                }
                .to_string(),
            ));
        }
        for (n, a) in &scalars {
            cols.push(quote(&column(n, a)));
            // a value: whether it is held, and each field in its column
            // (ADR-0254 decision 6)
            if let Declared::Value(_) = &a.declared {
                let held = o.attr(n);
                let fields = match &held {
                    Value::Record { fields, .. } => Some(fields),
                    _ => None,
                };
                vals.push(if fields.is_some() {
                    Sql::Integer(1)
                } else {
                    Sql::Null
                });
                for (f, _) in value_fields(lib, a) {
                    cols.push(quote(&field_column(n, f)));
                    vals.push(match fields.and_then(|fs| fs.get(f)) {
                        Some(v) => to_sql(v)?,
                        None => Sql::Null,
                    });
                }
                continue;
            }
            vals.push(to_sql(&o.attr(n))?);
        }
        if made {
            let marks: Vec<String> = (1..=vals.len()).map(|i| format!("?{i}")).collect();
            tx.execute(
                &format!(
                    "INSERT INTO {name} ({}) VALUES ({})",
                    cols.join(", "),
                    marks.join(", ")
                ),
                crate::db::params_from_iter(vals.iter()),
            )?;
        } else {
            // an existing row is updated in place, since its set tables'
            // rows reference it
            let sets: Vec<String> = cols
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, c)| format!("{c} = ?{}", i + 1))
                .collect();
            tx.execute(
                &format!("UPDATE {name} SET {} WHERE id = ?1", sets.join(", ")),
                crate::db::params_from_iter(vals.iter()),
            )?;
        }
        // the spans this event opened or ended, written with it, in the same
        // transaction (storage-schema.md, of_interval)
        // a written object's record was read before it was changed
        let parts = o
            .parts
            .get()
            .ok_or_else(|| StoreError(format!("{}'s record, written without being read", o.id)))?;
        for (dimension, spans) in &parts.spans {
            // and those a correction relabelled or reached (§6.4)
            for sp in spans.iter().filter(|sp| {
                sp.entered_position == event.position
                    || sp.left_position == Some(event.position)
                    || sp.corrected_by == Some(event.position)
            }) {
                touched.push((&o.id, dimension, sp));
            }
        }
        for (n, _) in t.attributes.iter().filter(|(_, a)| a.stored_set()) {
            let side = quote(&format!("{name}__{n}"));
            tx.execute(
                &format!("DELETE FROM {side} WHERE object_id = ?1"),
                params![o.id],
            )?;
            if let Value::Set(items) = o.attr(n) {
                for (i, item) in items.iter().enumerate() {
                    let ordinal = i64::try_from(i)
                        .map_err(|_| StoreError("a set past 64 bits".to_string()))?;
                    tx.execute(
                        &format!(
                            "INSERT INTO {side} (object_id, ordinal, value) VALUES (?1, ?2, ?3)"
                        ),
                        params![o.id, ordinal, to_sql(item)?],
                    )?;
                }
            }
        }
    }
    // the spans the events touched, written once the loop is done, before
    // the merged ones go
    upsert_spans(tx, &touched)?;
    for (id, dimension, position, at, by) in &change.merged {
        tx.execute(
            "DELETE FROM of_interval WHERE object_id = ?1 AND dimension = ?2 \
             AND entered_position = ?3 AND entered_at = ?4",
            params![id, dimension, position, timestamp_text(*at)],
        )?;
        // retracted at the correction, so an export's consumer drops it (the
        // audit's durability V7a, ADR-0205 decision 9)
        tx.execute(
            "INSERT OR IGNORE INTO of_interval_retraction (position, object_id, dimension, entered_position, entered_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![by, id, dimension, position, timestamp_text(*at)],
        )?;
    }
    // the write index, once every event it names is in the log
    write_index(tx, &change.index)?;
    for (id, invariant, position, reason) in &change.admitted {
        tx.execute(
            "INSERT INTO of_admission (object_id, invariant, position, reason) VALUES (?1, ?2, ?3, ?4)",
            params![id, invariant, position, reason],
        )?;
    }
    let spans: Vec<(&str, &str, &Span)> = change
        .spans
        .iter()
        .map(|(id, dimension, sp)| (id.as_str(), dimension.as_str(), sp))
        .collect();
    upsert_spans(tx, &spans)?;
    // a raised flag and an observing clause's would-be refusal, written with
    // the event each is linked to (storage-schema.md §6)
    for a in &change.attempts {
        insert_attempt(tx, a, "(SELECT value FROM of_counter WHERE name = 'txn')")?;
    }
    if let Some((actor, key, digest, first, verdict)) = &change.idempotency {
        let applied = change.writes.first().map_or(0, |(_, _, e)| e.recorded_at);
        tx.execute(
            "INSERT INTO of_idempotency (actor_id, key, request_digest, first_position, verdict, applied_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![actor, key, digest, first, verdict.to_string(), timestamp_text(applied)],
        )?;
    }
    // personal values leave the log and the interval index, the events and
    // their shape kept (§9, steps 2 and 9)
    // the change's own events, which an erasure's redaction of what was
    // written before it leaves: they write what the erasure left
    let first = change
        .writes
        .iter()
        .map(|(_, _, e)| e.position)
        .min()
        .unwrap_or(i64::MAX);
    // on PostgreSQL the vacuum this redaction needs, marked in its own
    // transaction, so a service killed before the vacuum runs it at its
    // next start (durability on PostgreSQL 5)
    if !change.redacted.is_empty() && tx.backend() == crate::db::Backend::Postgres {
        tx.execute(
            "INSERT INTO of_counter (name, value) VALUES ('vacuum_due', 1) \
             ON CONFLICT (name) DO UPDATE SET value = 1",
            [],
        )?;
    }
    for (id, _) in &change.redacted {
        // the digest of the row an import created the object from, which an
        // erasure replaces, so it confirms no guess of what was erased
        // (ADR-0272 decision 2)
        rewrite_json(
            tx,
            "of_event",
            "position",
            "payload",
            "SELECT position, payload FROM of_event WHERE object_id = ?1 AND json_type(payload, '$.row') IS NOT NULL",
            params![id],
            |_, payload| {
                replaced_at(payload, &["row"], |_| {
                    Some(serde_json::Value::String(ERASED_DIGEST.into()))
                })
            },
        )?;
    }
    for (id, attributes) in &change.redacted {
        // what each event before the change wrote of each attribute, a
        // correction's record of the value it replaced and wrote, and the
        // inputs that sent it, nulled in one pass over the object's events,
        // each event written once, not once for each attribute and part,
        // since each write leaves a version holding the rest (ADR-0209
        // decision 2; personal data on PostgreSQL 1, records F6); the query
        // finds every event holding any part, and the edit alone decides
        // what it rewrites, leaving what the change's own events wrote
        let keys: Vec<String> = attributes.iter().map(|a| a.replace('"', "")).collect();
        let mut binds = vec![Sql::Text(id.clone())];
        let mut holds = Vec::with_capacity(keys.len() * 3);
        for k in &keys {
            for part in ["wrote", "corrected", "inputs"] {
                binds.push(Sql::Text(format!("$.{part}.\"{k}\"")));
                holds.push(format!("json_type(payload, ?{}) IS NOT NULL", binds.len()));
            }
        }
        if !keys.is_empty() {
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                &format!(
                    "SELECT position, payload FROM of_event WHERE object_id = ?1 AND ({})",
                    holds.join(" OR ")
                ),
                crate::db::params_from_iter(binds),
                |at, payload| {
                    let before = matches!(at, Sql::Integer(p) if *p < first);
                    let mut nulled = false;
                    for k in &keys {
                        if before {
                            nulled |= replaced_at(payload, &["wrote", k], |_| {
                                Some(serde_json::Value::Null)
                            });
                        }
                        // both parts, either made where it is missing, as
                        // `json_set` makes it
                        if let Some(c) = at_path(payload, &["corrected", k])
                            .and_then(serde_json::Value::as_object_mut)
                        {
                            c.insert("replaced".to_string(), serde_json::Value::Null);
                            c.insert("value".to_string(), serde_json::Value::Null);
                            nulled = true;
                        }
                        nulled |=
                            replaced_at(payload, &["inputs", k], |_| Some(serde_json::Value::Null));
                    }
                    nulled
                },
            )?;
        }
        for a in attributes {
            tx.execute(
                "UPDATE of_interval SET value = NULL WHERE object_id = ?1 AND dimension = ?2",
                params![id, a],
            )?;
            // an erased personal external identifier no longer resolves (§9 step 10)
            tx.execute(
                "DELETE FROM of_external_id WHERE object_id = ?1 AND attribute = ?2",
                params![id, a],
            )?;
        }
        // a row no event of the change writes, a label whose note its
        // subject's erasure redacted as no transition, loses the value too
        // (§9 step 14, declaration-syntax.md §6.8)
        if !change.writes.iter().any(|(o, _, _)| &o.id == id) {
            let type_: Option<String> = tx
                .query_row("SELECT type FROM of_object WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .map(Some)
                .or_else(|e| match e {
                    e if e.is_no_rows() => Ok(None),
                    other => Err(other),
                })?;
            if let Some(t) = type_.as_deref().and_then(|n| lib.type_(n)) {
                for a in attributes {
                    if let Some(spec) = t.attribute(a).filter(|s| !s.many && s.personal) {
                        tx.execute(
                            &format!(
                                "UPDATE {} SET {} = NULL WHERE id = ?1",
                                table(&t.name),
                                quote(&column(a, spec))
                            ),
                            [id],
                        )?;
                    }
                }
            }
        }
    }
    // an erased actor's identity, wherever the store keeps it, replaced by
    // its object's id, which names no person: the events' actor and
    // principal, the attempts', the intervals' entries, the idempotency
    // records and a proposal's or a change's recorded actors, this request's
    // own among them, each by its index (ADR-0192 decision 4)
    // and wherever a copy of it is held: every attribute of type identity,
    // and every input of that type an event recorded, however the value got
    // there (fifteenth and sixteenth production reviews, ADR-0203
    // decision 1)
    let held = if change.renamed_actors.is_empty() {
        Default::default()
    } else {
        lib.identity_held()
    };
    // each copy matched as identities compare, ignoring the case of their
    // ASCII letters (`wire.md`; the audit's personal data S22, ADR-0205
    // decision 6)
    for (identity, id) in &change.renamed_actors {
        // each copy rewritten in Rust, its keys kept in their order (records
        // F6), and matched again there as identities compare
        let renamed = |v: &serde_json::Value| {
            v.as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(identity))
                .then(|| serde_json::Value::String(id.clone()))
        };
        for (tn, name) in &held.inputs {
            let key = name.replace('"', "");
            let path = format!("$.inputs.\"{key}\"");
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                &format!(
                    "SELECT position, payload FROM of_event \
                     WHERE object_id IN (SELECT id FROM {}) AND lower(json_extract(payload, ?2)) = lower(?1)",
                    table(tn)
                ),
                params![identity, path],
                |_, payload| replaced_at(payload, &["inputs", key.as_str()], renamed),
            )?;
            // a proposal of a transition of the type: its own events and the
            // inputs it holds, pending or decided (S18)
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                "SELECT position, payload FROM of_event \
                 WHERE object_id IN (SELECT id FROM t_proposal WHERE target_type = ?3) \
                 AND lower(json_extract(payload, ?2)) = lower(?1)",
                params![identity, path, tn],
                |_, payload| replaced_at(payload, &["inputs", key.as_str()], renamed),
            )?;
            rewrite_json(
                tx,
                "t_proposal",
                "id",
                "inputs",
                "SELECT id, inputs FROM t_proposal \
                 WHERE target_type = ?3 AND json_valid(inputs) AND lower(json_extract(inputs, ?2)) = lower(?1)",
                params![identity, format!("$.\"{key}\""), tn],
                |_, inputs| replaced_at(inputs, &[key.as_str()], renamed),
            )?;
            // and those inputs as its events wrote them, text (ADR-0209
            // decision 2)
            rewrite_written(
                tx,
                &format!(
                    "SELECT position, payload FROM of_event WHERE object_id IN \
                     (SELECT id FROM t_proposal WHERE target_type = '{}') AND json_type(payload, ?1) = 'text'",
                    tn.replace('\'', "''")
                ),
                "$.wrote.inputs",
                "/wrote/inputs",
                |v| {
                    let mut held: serde_json::Map<String, serde_json::Value> =
                        serde_json::from_str(v.as_str()?).ok()?;
                    let slot = held.get_mut(name.as_str())?;
                    if !slot
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(identity))
                    {
                        return None;
                    }
                    *slot = serde_json::json!(id);
                    Some(serde_json::Value::String(
                        serde_json::Value::Object(held).to_string(),
                    ))
                },
            )?;
            // a refused request's, as its attempt recorded it (S21)
            rewrite_json(
                tx,
                "of_attempt",
                "id",
                "request_values",
                "SELECT id, request_values FROM of_attempt WHERE type = ?3 AND json_valid(request_values) \
                 AND lower(json_extract(request_values, ?2)) = lower(?1)",
                params![identity, format!("$.values.inputs.\"{key}\""), tn],
                |_, values| replaced_at(values, &["values", "inputs", key.as_str()], renamed),
            )?;
        }
        // and each held in a field of an entry of a list an each takes, in
        // the events, a proposal's inputs and a refused request's (ADR-0290)
        for (tn, list, field) in &held.entries {
            let key = list.replace('"', "");
            let in_entries = |v: &mut serde_json::Value| -> bool {
                let mut changed = false;
                for entry in v.as_array_mut().into_iter().flatten() {
                    if let Some(slot) = entry.get_mut(field.as_str())
                        && let Some(next) = renamed(slot)
                    {
                        *slot = next;
                        changed = true;
                    }
                }
                changed
            };
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                &format!(
                    "SELECT position, payload FROM of_event \
                     WHERE object_id IN (SELECT id FROM {}) AND json_type(payload, ?1) = 'array'",
                    table(tn)
                ),
                params![format!("$.inputs.\"{key}\"")],
                |_, payload| at_path(payload, &["inputs", key.as_str()]).is_some_and(in_entries),
            )?;
            // a proposal of a transition of the type: its own events, which
            // hold the inputs it proposed (S18)
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                "SELECT position, payload FROM of_event \
                 WHERE object_id IN (SELECT id FROM t_proposal WHERE target_type = ?2) \
                 AND json_type(payload, ?1) = 'array'",
                params![format!("$.inputs.\"{key}\""), tn],
                |_, payload| at_path(payload, &["inputs", key.as_str()]).is_some_and(in_entries),
            )?;
            rewrite_json(
                tx,
                "t_proposal",
                "id",
                "inputs",
                "SELECT id, inputs FROM t_proposal \
                 WHERE target_type = ?2 AND json_valid(inputs) AND json_type(inputs, ?1) = 'array'",
                params![format!("$.\"{key}\""), tn],
                |_, inputs| at_path(inputs, &[key.as_str()]).is_some_and(in_entries),
            )?;
            // and those inputs as its events wrote them, text (ADR-0209
            // decision 2)
            rewrite_written(
                tx,
                &format!(
                    "SELECT position, payload FROM of_event WHERE object_id IN \
                     (SELECT id FROM t_proposal WHERE target_type = '{}') AND json_type(payload, ?1) = 'text'",
                    tn.replace('\'', "''")
                ),
                "$.wrote.inputs",
                "/wrote/inputs",
                |v| {
                    let mut held: serde_json::Map<String, serde_json::Value> =
                        serde_json::from_str(v.as_str()?).ok()?;
                    if !in_entries(held.get_mut(list.as_str())?) {
                        return None;
                    }
                    Some(serde_json::Value::String(
                        serde_json::Value::Object(held).to_string(),
                    ))
                },
            )?;
            rewrite_json(
                tx,
                "of_attempt",
                "id",
                "request_values",
                "SELECT id, request_values FROM of_attempt WHERE type = ?2 AND json_valid(request_values) \
                 AND json_type(request_values, ?1) = 'array'",
                params![format!("$.values.inputs.\"{key}\""), tn],
                |_, values| {
                    at_path(values, &["values", "inputs", key.as_str()]).is_some_and(in_entries)
                },
            )?;
        }
        for (tn, name) in &held.attrs {
            tx.execute(
                &format!(
                    "UPDATE {} SET {} = ?2 WHERE lower({}) = lower(?1)",
                    table(tn),
                    quote(name),
                    quote(name)
                ),
                params![identity, id],
            )?;
            // what an event wrote of it (ADR-0209 decision 2) and a
            // correction's record of it, what it replaced and wrote (S17),
            // in one pass, each event written once (records F6)
            let key = name.replace('"', "");
            rewrite_json(
                tx,
                "of_event",
                "position",
                "payload",
                &format!(
                    "SELECT position, payload FROM of_event WHERE object_id IN (SELECT id FROM {}) \
                     AND (lower(json_extract(payload, ?2)) = lower(?1) \
                     OR lower(json_extract(payload, ?3)) = lower(?1) \
                     OR lower(json_extract(payload, ?4)) = lower(?1))",
                    table(tn)
                ),
                params![
                    identity,
                    format!("$.wrote.\"{key}\""),
                    format!("$.corrected.\"{key}\".replaced"),
                    format!("$.corrected.\"{key}\".value")
                ],
                |_, payload| {
                    replaced_at(payload, &["wrote", key.as_str()], renamed)
                        | replaced_at(payload, &["corrected", key.as_str(), "replaced"], renamed)
                        | replaced_at(payload, &["corrected", key.as_str(), "value"], renamed)
                },
            )?;
        }
        // a set of identities, which holds an element once (S16)
        for (tn, name) in &held.sets {
            // and each set an event wrote, an element once (ADR-0209
            // decision 2)
            rewrite_written(
                tx,
                &format!(
                    "SELECT position, payload FROM of_event WHERE object_id IN (SELECT id FROM {}) \
                     AND json_type(payload, ?1) = 'array'",
                    table(tn)
                ),
                &format!("$.wrote.\"{}\"", name.replace('"', "")),
                &format!("/wrote/{}", pointer_key(name)),
                |v| {
                    let items = v.as_array()?;
                    if !items
                        .iter()
                        .any(|e| e.as_str().is_some_and(|s| s.eq_ignore_ascii_case(identity)))
                    {
                        return None;
                    }
                    let mut out: Vec<serde_json::Value> = Vec::new();
                    for e in items {
                        let e = match e.as_str() {
                            Some(s) if s.eq_ignore_ascii_case(identity) => serde_json::json!(id),
                            _ => e.clone(),
                        };
                        if !out.contains(&e) {
                            out.push(e);
                        }
                    }
                    Some(serde_json::Value::Array(out))
                },
            )?;
            let set = quote(&format!("{}__{name}", table(tn)));
            tx.execute(
                &format!(
                    "DELETE FROM {set} WHERE lower(value) = lower(?1) \
                     AND object_id IN (SELECT object_id FROM {set} WHERE value = ?2)"
                ),
                params![identity, id],
            )?;
            tx.execute(
                &format!("UPDATE {set} SET value = ?2 WHERE lower(value) = lower(?1)"),
                params![identity, id],
            )?;
        }
        // where the engine records an actor, by the identity it holds; an
        // attempt by its name as sent, an unknown actor's in any case, by
        // the folded index; and the approver of a version (S23)
        for sql in [
            "UPDATE of_event SET actor_id = ?2 WHERE actor_id = ?1",
            "UPDATE of_event SET actor_principal = ?2 WHERE actor_principal = ?1",
            "UPDATE of_attempt SET actor_id = ?2 WHERE lower(actor_id) = lower(?1)",
            "UPDATE of_attempt SET actor_principal = ?2 WHERE lower(actor_principal) = lower(?1)",
            "UPDATE of_interval SET entered_by = ?2 WHERE entered_by = ?1",
            // a key the object's id already holds gives way, as SQLite's
            // update or replace would have it, which PostgreSQL has no form of
            "DELETE FROM of_idempotency WHERE actor_id = ?2 AND key IN \
             (SELECT key FROM of_idempotency WHERE actor_id = ?1)",
            "UPDATE of_idempotency SET actor_id = ?2 WHERE actor_id = ?1",
            "UPDATE of_declaration SET published_by = ?2 WHERE published_by = ?1",
        ] {
            tx.execute(sql, params![identity, id])?;
        }
        for (tn, column) in [
            (crate::model::PROPOSAL, "proposer"),
            (crate::model::DECLARATION_CHANGE, "drafted_by"),
            (crate::model::DECLARATION_CHANGE, "approved_by"),
        ] {
            if lib.type_(tn).is_some_and(|t| t.attribute(column).is_some()) {
                tx.execute(
                    &format!(
                        "UPDATE {} SET {} = ?2 WHERE {} = ?1",
                        table(tn),
                        quote(column),
                        quote(column)
                    ),
                    params![identity, id],
                )?;
                // and what its events wrote of it (ADR-0209 decision 2),
                // compared as its column is
                rewrite_json(
                    tx,
                    "of_event",
                    "position",
                    "payload",
                    &format!(
                        "SELECT position, payload FROM of_event \
                         WHERE object_id IN (SELECT id FROM {}) AND json_extract(payload, ?2) = ?1",
                        table(tn)
                    ),
                    params![identity, format!("$.wrote.\"{column}\"")],
                    |_, payload| {
                        replaced_at(payload, &["wrote", column], |v| {
                            (v.as_str() == Some(identity.as_str()))
                                .then(|| serde_json::Value::String(id.clone()))
                        })
                    },
                )?;
            }
        }
        // a guard's consulted key a store wrote before an identity argument
        // was masked in it, in an event and in an attempt (S19, S20)
        masked_consulted(tx, lib, identity)?;
    }
    // the legacy entries an import attaches (ADR-0163)
    for (id, e) in &change.legacy {
        tx.execute(
            "INSERT INTO of_legacy_entry (object_id, ordinal, kind, occurred_at, payload, kept) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                e.ordinal,
                e.kind,
                timestamp_text(e.occurred_at),
                serde_json::Value::Object(e.payload.clone()).to_string(),
                serde_json::json!(e.kept).to_string()
            ],
        )?;
    }
    // what a version kept for history, personal under the version it
    // belongs to, leaves an erased object too (ADR-0146 decision 2), and so
    // does every field of its legacy entries their kind does not keep (§9
    // step 6, ADR-0078)
    for (o, _, _) in &change.writes {
        if o.parts.get().is_some_and(|p| p.erased) {
            clear_kept(tx, lib, earlier, o)?;
            redact_legacy(tx, &o.id)?;
        }
    }
    // what the change redacts of single events, written by one or sent as
    // its inputs, nulled in one pass, each event written once (records F6)
    let mut single: BTreeMap<i64, Vec<(&str, String)>> = BTreeMap::new();
    for (part, redacted) in [
        ("wrote", &change.redacted_writes),
        ("inputs", &change.redacted_inputs),
    ] {
        for (position, name) in redacted {
            single
                .entry(*position)
                .or_default()
                .push((part, name.replace('"', "")));
        }
    }
    // and each personal field of an entry of a list, nulled in the same pass
    // (ADR-0290 decision 3)
    let mut in_entries: BTreeMap<i64, Vec<(String, usize, String)>> = BTreeMap::new();
    for (position, list, n, field) in &change.redacted_entries {
        in_entries
            .entry(*position)
            .or_default()
            .push((list.clone(), *n, field.clone()));
        single.entry(*position).or_default();
    }
    // and each element of a set an event wrote, taken out of it
    let mut in_sets: BTreeMap<i64, Vec<(String, &[serde_json::Value])>> = BTreeMap::new();
    for (position, set, gone) in &change.redacted_elements {
        in_sets
            .entry(*position)
            .or_default()
            .push((set.replace('"', ""), gone));
        single.entry(*position).or_default();
    }
    // and what a correction recorded as replaced
    type Parts<'a> = Vec<(String, Option<&'a [serde_json::Value]>)>;
    let mut replaced: BTreeMap<i64, Parts<'_>> = BTreeMap::new();
    for (position, name, gone) in &change.redacted_replaced {
        replaced
            .entry(*position)
            .or_default()
            .push((name.replace('"', ""), gone.as_deref()));
        single.entry(*position).or_default();
    }
    let positions: Vec<i64> = single.keys().copied().collect();
    for chunk in positions.chunks(SPAN_ROWS) {
        rewrite_json(
            tx,
            "of_event",
            "position",
            "payload",
            &format!(
                "SELECT position, payload FROM of_event WHERE position IN ({})",
                (1..=chunk.len())
                    .map(|k| format!("?{k}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            crate::db::params_from_iter(chunk.iter().copied()),
            |at, payload| {
                let Sql::Integer(at) = at else {
                    return false;
                };
                let mut nulled = false;
                for (part, k) in single.get(at).into_iter().flatten() {
                    nulled |= replaced_at(payload, &[*part, k.as_str()], |_| {
                        Some(serde_json::Value::Null)
                    });
                    // a correction's record of what it replaced and wrote goes
                    // with what it wrote, as the erased attributes' pass takes
                    // it
                    if *part == "wrote"
                        && let Some(c) = at_path(payload, &["corrected", k.as_str()])
                            .and_then(serde_json::Value::as_object_mut)
                    {
                        c.insert("replaced".to_string(), serde_json::Value::Null);
                        c.insert("value".to_string(), serde_json::Value::Null);
                        nulled = true;
                    }
                }
                for (set, gone) in in_sets.get(at).into_iter().flatten() {
                    for path in [
                        &["wrote", set.as_str()][..],
                        &["corrected", set, "replaced"],
                        &["corrected", set, "value"],
                    ] {
                        nulled |= at_path(payload, path).is_some_and(|v| without(v, gone));
                    }
                }
                for (name, gone) in replaced.get(at).into_iter().flatten() {
                    let Some(v) = at_path(payload, &["corrected", name, "replaced"]) else {
                        continue;
                    };
                    match gone {
                        Some(gone) => nulled |= without(v, gone),
                        None => {
                            *v = serde_json::Value::Null;
                            nulled = true;
                        }
                    }
                }
                for (list, n, field) in in_entries.get(at).into_iter().flatten() {
                    if let Some(entry) = payload
                        .get_mut("inputs")
                        .and_then(|i| i.get_mut(list.as_str()))
                        .and_then(|l| l.get_mut(*n))
                        .and_then(serde_json::Value::as_object_mut)
                        && let Some(slot) = entry.get_mut(field.as_str())
                    {
                        *slot = serde_json::Value::Null;
                        nulled = true;
                    }
                }
                nulled
            },
        )?;
    }
    let entry_positions: Vec<(i64, String)> = change
        .redacted_entries
        .iter()
        .map(|(p, list, _, _)| (*p, list.clone()))
        .collect();
    for (position, _) in change.redacted_inputs.iter().chain(&entry_positions) {
        // the key of the request that sent it, its digest made before
        // personal values were masked in one, replays its verdict whatever
        // is sent under it, so its digest confirms no guess of what was
        // erased (fourth production review A-5); a masked digest holds
        // nothing erased and stays (fourteenth production review N2)
        tx.execute(
            "UPDATE of_idempotency SET request_digest = ?2 WHERE first_position = \
             COALESCE((SELECT batch FROM of_event WHERE position = ?1), \
             (SELECT MIN(position) FROM of_event WHERE txn = (SELECT txn FROM of_event WHERE position = ?1))) \
             AND substr(request_digest, 1, length(?3)) != ?3",
            params![position, ERASED_DIGEST, MASKED_DIGEST],
        )?;
        // and a masked digest's half over its personal values, so the key
        // replays nothing once what it sent is erased (ADR-0205 decision 3)
        tx.execute(
            "UPDATE of_idempotency SET request_digest = substr(request_digest, 1, instr(request_digest, '/')) || ?2 \
             WHERE first_position = \
             COALESCE((SELECT batch FROM of_event WHERE position = ?1), \
             (SELECT MIN(position) FROM of_event WHERE txn = (SELECT txn FROM of_event WHERE position = ?1))) \
             AND instr(request_digest, '/') > 0",
            params![position, ERASED_DIGEST],
        )?;
    }
    for (id, dimension, entered) in &change.redacted_spans {
        tx.execute(
            "UPDATE of_interval SET value = NULL WHERE object_id = ?1 AND dimension = ?2 AND entered_position = ?3",
            params![id, dimension, entered],
        )?;
    }
    for k in &change.redacted_kept {
        redact_kept(tx, lib, k)?;
    }
    for (source, value, id) in &change.external_removed {
        tx.execute(
            "DELETE FROM of_external_id WHERE source = ?1 AND value = ?2 AND object_id = ?3",
            params![source, value, id],
        )?;
    }
    for (source, value, id, attribute) in &change.external {
        // a key another object holds as its legacy key is never moved to
        // this one: the change fails whole (`TODO.md` H4); a key an
        // attribute held may pass on, as one an import's refresh left behind
        // does
        let written = tx.execute(
            "INSERT INTO of_external_id (source, value, object_id, attribute) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (source, value) DO UPDATE SET object_id = excluded.object_id, attribute = excluded.attribute \
             WHERE of_external_id.attribute <> '' OR of_external_id.object_id = excluded.object_id",
            params![source, value, id, attribute],
        )?;
        if written == 0 {
            return Err(StoreError(format!(
                "the external identifier {source} {value} is another object's legacy key, which {id} may not take"
            )));
        }
    }
    for (sequence, scope, value) in &change.raised {
        // raised past the legacy system's last value, never lowered
        // (storage-schema.md §6, ADR-0103); its next checked, which the
        // import bounds already (A-15)
        let next = value.checked_add(1).ok_or_else(|| {
            StoreError(format!(
                "the sequence {sequence} raised past its last number"
            ))
        })?;
        tx.execute(
            "INSERT INTO of_sequence (name, scope_key, next_value) VALUES (?1, ?2, ?3) \
             ON CONFLICT (name, scope_key) DO UPDATE SET next_value = max(of_sequence.next_value, excluded.next_value)",
            params![sequence, scope, next],
        )?;
    }
    // each admission recorded before the discharging event, never one that
    // event records itself (ADR-0229 decision 4)
    for (id, invariant, position) in &change.discharged {
        tx.execute(
            "UPDATE of_admission SET discharged_position = ?3 \
             WHERE object_id = ?1 AND invariant = ?2 AND discharged_position IS NULL AND position < ?3",
            params![id, invariant, position],
        )?;
    }
    Ok(())
}

/// That a fold of an object's events reproduces its row: its state, the
/// last event's, and its attributes, each event's `wrote` applied in its
/// order, a null clearing one (ADR-0033 decision 2, ADR-0209 decision 1).
#[cfg(test)]
pub(crate) fn assert_log_folds(s: &Store, id: &str) {
    let history = s.history(id).unwrap();
    let mut folded = serde_json::Map::new();
    for e in &history {
        if let Some(wrote) = e
            .payload
            .get("wrote")
            .and_then(serde_json::Value::as_object)
        {
            for (a, v) in wrote {
                if v.is_null() {
                    folded.remove(a);
                } else {
                    folded.insert(a.clone(), v.clone());
                }
            }
        }
    }
    let w = s.snapshot().unwrap();
    let o = w.whole(id).unwrap().unwrap();
    let held: serde_json::Map<String, serde_json::Value> = o
        .attrs
        .iter()
        .filter(|(_, v)| !v.is_absent())
        .map(|(a, v)| (a.clone(), crate::wire::encode(v)))
        .collect();
    assert_eq!(folded, held, "{id}'s events do not reproduce its row");
    assert_eq!(
        history.last().map(|e| e.to_state.as_str()),
        Some(o.state.as_str())
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A UUIDv7's text, from its milliseconds and random bits, as RFC 9562's
    /// own example gives it (appendix A.6), the version and the variant set
    /// over the bits given (ADR-0226).
    #[test]
    fn a_uuid7_is_written_as_rfc_9562_writes_it() {
        let random = [0xcc, 0xc3, 0x98, 0xc4, 0xdc, 0x0c, 0x0c, 0x07, 0x39, 0x8f];
        assert_eq!(
            uuid7(0x017f_22e2_79b0, &random),
            "017f22e2-79b0-7cc3-98c4-dc0c0c07398f"
        );
        // the version and the variant whatever the random bits
        let id = uuid7(0, &[0xff; 10]);
        assert_eq!(id, "00000000-0000-7fff-bfff-ffffffffffff");
    }

    /// A deployment's store mints each object a UUIDv7, opaque and unique,
    /// two never alike; a sandbox's numbers them by type, as examples and
    /// tests read them; a deployment's seed is the system's, two stores'
    /// unlike (ADR-0226, ADR-0018, ADR-0077 decision 7).
    #[test]
    fn a_deployment_mints_uuid7_ids_and_a_sandbox_numbers_them() {
        let text = "\nmodule: notes\ncategories: [live]\ntypes:\n  Note:\n    attributes:\n      text: { type: string }\n    states:\n      ON: { category: live }\n    transitions:\n      write: { kind: initial, to: ON, required_inputs: [text] }\n";
        let write = |s: &mut Store| {
            let note = crate::request::Request {
                transition: "write".into(),
                actor: crate::model::OPERATOR.into(),
                object_id: None,
                type_: Some("Note".into()),
                inputs: serde_json::from_value(serde_json::json!({"text": "n"})).unwrap(),
                occurred_at: None,
                propose: false,
                expires_at: None,
                expected_version: None,
                target_version: None,
                principal: None,
                idempotency_key: None,
                context: None,
            };
            match crate::request::request(s, &note).unwrap().unwrap() {
                crate::verdict::Verdict::Satisfied { object_id, .. } => object_id,
                v => panic!("{v:?}"),
            }
        };
        let lib = || Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut sandbox = Store::sandbox(lib(), 0).unwrap();
        assert_eq!(sandbox.ids, Ids::Numbered);
        assert_eq!(write(&mut sandbox), "note-1");
        let mut deployed = Store::sandbox(lib(), 0).unwrap();
        deployed.ids = Ids::deployment().unwrap();
        let shape = regex::Regex::new(
            "^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
        )
        .unwrap();
        let ids: Vec<String> = (0..50).map(|_| write(&mut deployed)).collect();
        for id in &ids {
            assert!(shape.is_match(id), "{id}");
            let type_: String = deployed
                .conn
                .query_row(
                    "SELECT type FROM of_object WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(type_, "Note", "{id}");
        }
        let unique: std::collections::BTreeSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        // two deployments' seeds, and so their ids, unlike
        assert_ne!(Ids::deployment().unwrap(), Ids::deployment().unwrap());
    }

    /// The SQLite built in keeps a page cache for each connection, so
    /// concurrent reads do not wait on one another's pages; a library built
    /// where the repository's `.cargo/config.toml` is not read, and its
    /// build script's check passed by hand, fails here (fourteenth
    /// production review M2, ADR-0201, ADR-0202).
    #[test]
    fn each_connection_keeps_its_own_page_cache() {
        assert!(matches!(page_caches_shared(), Ok(false)));
    }

    /// A write meeting another session's lock on PostgreSQL, met at its
    /// statement and not at its transaction's begin, is answered `stale`,
    /// `retries_exhausted`, as SQLite's is; the lock gone, the same write
    /// applies (records on PostgreSQL, F3).
    #[test]
    fn a_write_meeting_another_sessions_lock_is_answered_stale() {
        let config = match std::env::var(SANDBOX_POSTGRES) {
            Ok(c) if !c.trim().is_empty() => c,
            _ => {
                eprintln!(
                    "skipped on SQLite: another session's lock on a PostgreSQL store, which a store in memory has none of"
                );
                return;
            }
        };
        let text = "\nmodule: notes\ncategories: [live]\ntypes:\n  Note:\n    attributes:\n      text: { type: string }\n    states:\n      ON: { category: live }\n    transitions:\n      write: { kind: initial, to: ON, required_inputs: [text] }\n";
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        s.set_busy_timeout(std::time::Duration::from_millis(200))
            .unwrap();
        let note = crate::request::Request {
            transition: "write".into(),
            actor: crate::model::OPERATOR.into(),
            object_id: None,
            type_: Some("Note".into()),
            inputs: serde_json::from_value(serde_json::json!({"text": "n"})).unwrap(),
            occurred_at: None,
            propose: false,
            expires_at: None,
            expected_version: None,
            target_version: None,
            principal: None,
            idempotency_key: None,
            context: None,
        };
        let schema: String = s
            .conn
            .query_row("SELECT current_schema()::text", [], |r| r.get(0))
            .unwrap();
        let other = Connection::postgres(&config).unwrap();
        other
            .execute_batch(&format!(
                "SET search_path TO {schema}; BEGIN; LOCK TABLE t_note IN SHARE MODE"
            ))
            .unwrap();
        let v = crate::request::request(&mut s, &note).unwrap().unwrap();
        assert_eq!(v, crate::verdict::Verdict::RetriesExhausted);
        other.execute_batch("ROLLBACK").unwrap();
        let v = crate::request::request(&mut s, &note).unwrap().unwrap();
        assert!(
            matches!(v, crate::verdict::Verdict::Satisfied { .. }),
            "{v:?}"
        );
    }

    /// A span, or an attribute's last write, named twice in one write keeps
    /// the later, as one statement for each would, though `upsert_spans` and
    /// `write_index` write many rows a statement (Gate P on PostgreSQL), on
    /// either backend.
    #[test]
    fn a_span_or_a_write_named_twice_in_one_write_keeps_the_later() {
        let text = "\nmodule: notes\ncategories: [live]\ntypes:\n  Note:\n    attributes:\n      text: { type: string }\n    states:\n      ON: { category: live }\n    transitions:\n      write: { kind: initial, to: ON, required_inputs: [text] }\n";
        let lib = Library::load(&[("notes.yaml".into(), text.into())]).unwrap();
        let mut s = Store::sandbox(lib, 0).unwrap();
        // a note, so the log holds a second event to name
        let written = crate::request::request(
            &mut s,
            &crate::request::Request {
                transition: "write".into(),
                actor: crate::model::OPERATOR.into(),
                object_id: None,
                type_: Some("Note".into()),
                inputs: serde_json::from_value(serde_json::json!({"text": "n"})).unwrap(),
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
        .unwrap();
        let crate::verdict::Verdict::Satisfied {
            object_id: note,
            events,
            ..
        } = written
        else {
            panic!("{written:?}")
        };
        let (first, later) = (1, events[0]);
        assert!(later > first);
        let span = |left: Option<i64>| Span {
            value: Value::Text("ON".into()),
            entered_position: 1,
            left_position: left,
            entered_at: 0,
            left_at: left.map(|_| 60),
            entered_by: None,
            entered_by_kind: "human".into(),
            migrated: false,
            declaration_version: 1,
            legacy: false,
            corrected_by: None,
        };
        let (open, closed) = (span(None), span(Some(1)));
        upsert_spans(
            &s.conn,
            &[(&note, "state", &open), (&note, "state", &closed)],
        )
        .unwrap();
        let left: Option<i64> = s
            .conn
            .query_row(
                "SELECT left_position FROM of_interval WHERE object_id = ?1 AND dimension = 'state' \
                 AND entered_position = 1",
                params![note],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, Some(1), "the span left open, the earlier kept");
        write_index(
            &s.conn,
            &[
                (note.clone(), "text".into(), first),
                (note.clone(), "text".into(), later),
            ],
        )
        .unwrap();
        let last: i64 = s
            .conn
            .query_row(
                "SELECT position FROM of_attribute_write WHERE object_id = ?1 AND attribute = 'text'",
                params![note],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(last, later, "the earlier write's position kept");
    }

    /// A deployment's store on PostgreSQL is made at version 0 where the
    /// database holds none, written by one service alone, a second refused
    /// while the first holds it, and reopened at its version; its reads go
    /// through connections of their own (ADR-0213).
    #[test]
    fn a_store_on_postgresql_is_made_reopened_and_written_by_one_service() {
        let base = std::env::var(SANDBOX_POSTGRES).unwrap_or_default();
        if base.trim().is_empty() {
            eprintln!("skipped on SQLite: a deployment's store on PostgreSQL");
            return;
        }
        let schema = format!("deployed_{}", std::process::id());
        let admin = Connection::postgres(&base).unwrap();
        admin
            .execute_batch(&format!(
                "DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}"
            ))
            .unwrap();
        let config =
            crate::db::PgConfig::parse(&format!("{base} options='-c search_path={schema}'"), None)
                .unwrap();
        {
            let s = Store::open_postgres(&config, 1_767_225_600, true).unwrap();
            assert_eq!(s.lib.version, 0);
            let e = Store::open_postgres(&config, 0, false).unwrap_err();
            assert!(
                e.to_string().contains("another service holds the store"),
                "{e}"
            );
        }
        let s = Store::open_postgres(&config, 0, false).unwrap();
        assert_eq!((s.lib.version, s.now), (0, 1_767_225_600));
        let readers = Readers::postgres(&config, BUSY_TIMEOUT);
        let r = readers
            .read(
                s.lib.clone(),
                s.earlier.clone(),
                s.now,
                BTreeMap::new(),
                None,
            )
            .unwrap();
        let operators: i64 = r
            .connection()
            .query_row("SELECT count(*) FROM of_object", [], |row| row.get(0))
            .unwrap();
        assert_eq!(operators, 1);
        // a read connection writes nothing
        assert!(r.connection().execute("DELETE FROM of_object", []).is_err());
        drop((r, s));
        // a database a backup was restored into, marked as operate.md says,
        // is opened as a restore, its counters moved past what the lost
        // store may have given out (ADR-0207)
        admin
            .execute_batch(&format!(
                "INSERT INTO {schema}.of_counter (name, value) VALUES ('{COPIED}', 1) \
                 ON CONFLICT (name) DO UPDATE SET value = 1"
            ))
            .unwrap();
        let s = Store::open_postgres(&config, 1_767_225_600 + 3600, false).unwrap();
        assert!(s.restored.is_some(), "a marked copy opened as a restore");
        drop(s);
        // a database holding no store, refused without --create
        admin
            .execute_batch(&format!(
                "DROP SCHEMA {schema} CASCADE; CREATE SCHEMA {schema}"
            ))
            .unwrap();
        let e = Store::open_postgres(&config, 0, false).unwrap_err();
        assert!(e.to_string().contains("holds no store"), "{e}");
        admin
            .execute_batch(&format!("DROP SCHEMA {schema} CASCADE"))
            .unwrap();
    }

    /// A store's file checked with the log beside it keeps both as they
    /// were, which a plain connection's close does not (fourth production
    /// review A-16).
    #[test]
    fn a_checked_store_keeps_its_file_and_log_as_they_were() {
        let dir = std::env::temp_dir().join(format!("objectflow-checked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.sqlite");
        drop(Store::open(&path, 0).unwrap());
        // a write the log holds, which no close carries into the file
        {
            let w = Connection::open(&path).unwrap();
            w.keep_log_on_close().unwrap();
            w.execute_batch("PRAGMA wal_autocheckpoint = 0; CREATE TABLE later (x); INSERT INTO later VALUES (1);")
                .unwrap();
        }
        let wal = dir.join("store.sqlite-wal");
        let file = std::fs::read(&path).unwrap();
        let log = std::fs::read(&wal).unwrap();
        assert!(!log.is_empty(), "a log to keep");
        assert_eq!(Store::checked_file(&path).unwrap(), None);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            file,
            "the check changed the file"
        );
        assert_eq!(
            std::fs::read(&wal).unwrap(),
            log,
            "the check changed the log"
        );
        // as a plain connection's close does not
        drop(
            Connection::open(&path)
                .unwrap()
                .query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
                .unwrap(),
        );
        drop(Connection::open(&path).unwrap());
        assert!(
            std::fs::read(&path).unwrap() != file || !wal.exists(),
            "a plain close carried nothing, so the test shows nothing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The flow the release fingerprint covers loads, every type it
    /// declares hashed, where one that no longer loaded would leave the
    /// fingerprint blind to declared tables without a word (the audit's
    /// durability U6).
    #[test]
    fn the_fingerprints_flow_loads_whole() {
        let lib = Library::load(&[("fingerprint.yaml".into(), FINGERPRINT_FLOW.into())])
            .expect("the fingerprint's flow loads");
        let mut declared: Vec<&String> = lib
            .types
            .iter()
            .filter(|(_, t)| t.module == "fingerprint")
            .map(|(n, _)| n)
            .collect();
        declared.sort();
        assert_eq!(declared, ["Every", "Holder", "Part"]);
        assert_eq!(fingerprint_values().len(), 13);
    }

    /// A store is made in one transaction: a creation that fails part-way,
    /// here at the schema's last table, which the file already holds,
    /// leaves the file as it was (the audit's durability W11).
    #[test]
    fn a_store_is_made_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("objectflow-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE of_interval_retraction (x);")
            .unwrap();
        assert!(Store::open(&path, 0).is_err());
        let tables: Vec<String> = Connection::open(&path)
            .unwrap()
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(tables, ["of_interval_retraction"]);
        // and made whole where nothing stands in its way
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::open(&path, 0).unwrap();
        assert!(s.history(crate::model::OPERATOR).unwrap().len() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A store opened beside a log holding frames, as a process killed
    /// leaves it, is due a cut at the first look, so an erasure's
    /// truncation due at the kill is not forgotten; one opened beside none
    /// is not (the audit's durability W6b).
    #[test]
    fn a_store_opened_beside_frames_is_due_a_cut() {
        let dir = std::env::temp_dir().join(format!("objectflow-frames-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.sqlite");
        let wal = dir.join("store.sqlite-wal");
        let s = Store::open(&path, 0).unwrap();
        let frames = std::fs::read(&wal).unwrap();
        assert!(!frames.is_empty() && !s.checkpoint_due());
        drop(s);
        assert!(!Store::open(&path, 0).unwrap().checkpoint_due());
        // the log a kill left beside it
        std::fs::write(&wal, &frames).unwrap();
        assert!(Store::open(&path, 0).unwrap().checkpoint_due());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A deployment's store cuts its write-ahead log back to its limit when
    /// a checkpoint empties it (third production review N6).
    #[test]
    fn a_deployments_write_ahead_log_is_cut_back() {
        let dir = std::env::temp_dir().join(format!("of-wal-limit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::open(&dir.join("store.sqlite"), 0).unwrap();
        let limit: i64 = s
            .conn
            .query_row("PRAGMA journal_size_limit", [], |r| r.get(0))
            .unwrap();
        assert_eq!(limit, WAL_LIMIT);
        assert_eq!(s.quick_check().unwrap(), None);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An actor type's identity is read without the case of its ASCII
    /// letters by an index on its folded column, which a store's tables are
    /// made with, never a scan of the table (ADR-0194 decision 1).
    #[test]
    fn an_identity_is_read_by_its_folded_index() {
        let text = "module: people\ncategories: [live]\ntypes:\n  Person:\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n    states:\n      ACTIVE: { category: live }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login] }\n";
        let lib = Library::load(&[("people.yaml".into(), text.into())]).unwrap();
        let s = Store::sandbox(lib, 0).unwrap();
        if crate::db::sqlite_only(s.backend(), "its index plans") {
            return;
        }
        let t = s.lib.type_("Person").unwrap();
        let a = t.attribute("login").unwrap();
        let plan: Vec<String> = s
            .connection()
            .prepare(&format!(
                "EXPLAIN QUERY PLAN SELECT id FROM {} WHERE lower({}) = 'ana'",
                table("Person"),
                quote(&column("login", a))
            ))
            .unwrap()
            .query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(plan.iter().any(|p| p.contains("_fold_ix")), "{plan:?}");
    }

    /// A read whose epoch the service moves stops at its next step,
    /// answered as one past its deadline, so an urgent cut of the log never
    /// waits out a long read (ADR-0194 decision 4).
    #[test]
    fn a_read_whose_epoch_moves_is_stopped() {
        let s = Store::sandbox(Library::load(&[]).unwrap(), 0).unwrap();
        let mut w = s.snapshot().unwrap();
        let epoch = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        w.stop = Some((epoch.clone(), 0));
        assert!((0..1000).all(|_| w.on_time().is_ok()));
        epoch.store(1, std::sync::atomic::Ordering::SeqCst);
        let stopped = (0..1000).map(|_| w.on_time()).find(Result::is_err);
        assert!(
            matches!(&stopped, Some(Err(NotRun::TimedOut(m))) if m.contains("log could be cut")),
            "{stopped:?}"
        );
    }

    /// Actors an earlier release took whose identities are equal but for
    /// case are found, and decided by a publish whose migration admits
    /// `identity_taken`, after which each leaves and is erased (eighth
    /// production review CASE-PAIR, ADR-0195 decision 2).
    #[test]
    fn identities_equal_but_for_case_are_found_and_decided_by_an_admission() {
        use crate::request::{Request, request};
        use crate::verdict::Verdict;
        const STAFF: &str = "module: staff\ncategories: [live, closed]\nenumerations:\n  Why: [LEGACY]\ntypes:\n  Employee:\n    description: A person.\n    tracking: record\n    attributes:\n      login: { type: identity, actor_kind: human, unique: true }\n      name: { type: string, personal: true, optional: true }\n    states:\n      ACTIVE: { category: live, description: Here. }\n      LEFT: { category: closed, final: true, description: Gone. }\n    transitions:\n      join: { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [name] }\n      leave: { kind: external, from: ACTIVE, to: LEFT }\n      forget: { kind: erasure, inputs: { reason: { type: string } } }\n";
        let ask =
            |s: &mut Store, xn: &str, target: (&str, bool), inputs: serde_json::Value| -> Verdict {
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
            };
        let made = |v: &Verdict| match v {
            Verdict::Satisfied { object_id, .. } => object_id.clone(),
            other => panic!("{other:?}"),
        };
        let lib = Library::load(&[("staff.yaml".into(), STAFF.into())]).unwrap();
        let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
        let first = made(&ask(
            &mut s,
            "join",
            ("Employee", true),
            serde_json::json!({"login": "Ana", "name": "Ana Lee"}),
        ));
        let second = made(&ask(
            &mut s,
            "join",
            ("Employee", true),
            serde_json::json!({"login": "bob"}),
        ));
        // as an earlier release took it: the second's identity the first's
        // but for case, written past the rule that now refuses it
        let t = s.lib.type_("Employee").unwrap();
        let col = quote(&column("login", t.attribute("login").unwrap()));
        s.connection()
            .execute(
                &format!(
                    "UPDATE {} SET {col} = 'ana' WHERE id = ?1",
                    table("Employee")
                ),
                [&second],
            )
            .unwrap();
        assert_eq!(
            s.identity_pairs().unwrap(),
            vec![vec![first.clone(), second.clone()]]
        );
        // named in a third case, the identity is the actor made first; named
        // exactly, the actor holding it
        let w = s.snapshot().unwrap();
        let named = |n: &str| {
            crate::request::resolve_actor(&w, n)
                .unwrap()
                .map(|who| who.id)
        };
        assert_eq!(named("ANA"), Some("Ana".to_string()));
        assert_eq!(named("ana"), Some("ana".to_string()));
        drop(w);
        // a version, with and without the admission
        let next = |admit: bool| {
            let mut text = STAFF.replace(
                "      name: { type: string, personal: true, optional: true }\n",
                "      name: { type: string, personal: true, optional: true }\n      desk: { type: string, optional: true }\n",
            );
            text.push_str("migration:\n  description: Desks.\n");
            if admit {
                text.push_str(
                    "  admit:\n    - { invariant: Employee.identity_taken, reason: Why.LEGACY }\n",
                );
            }
            text
        };
        let publish = |s: &mut Store, text: &str| -> bool {
            let change = made(&ask(
                s,
                "draft",
                (crate::model::DECLARATION_CHANGE, true),
                serde_json::json!({"source": {"staff": text}, "source_ref": "test:staff"}),
            ));
            let Verdict::Satisfied { version, .. } =
                ask(s, "submit", (&change, false), serde_json::json!({}))
            else {
                return false;
            };
            matches!(
                s.publish(OPERATOR, &change, version).unwrap().unwrap().0,
                Verdict::Satisfied { .. }
            )
        };
        assert!(
            !publish(&mut s, &next(false)),
            "a publish not deciding the pair was accepted"
        );
        assert!(
            publish(&mut s, &next(true)),
            "a publish admitting the pair was refused"
        );
        // each now leaves and is erased
        assert!(matches!(
            ask(&mut s, "leave", (&second, false), serde_json::json!({})),
            Verdict::Satisfied { .. }
        ));
        assert!(matches!(
            ask(
                &mut s,
                "forget",
                (&first, false),
                serde_json::json!({"reason": "asked"})
            ),
            Verdict::Satisfied { .. }
        ));
    }

    #[test]
    fn a_sandbox_holds_its_operator() {
        let lib = Library::load(&[]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        let world = store.snapshot().unwrap();
        let op = world.whole(OPERATOR).unwrap().unwrap();
        assert_eq!(op.type_, "Operator");
        assert_eq!(op.state, "ACTIVE");
        assert_eq!(op.attr("identity"), Value::Text(OPERATOR.into()));
        let h = store.history(OPERATOR).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].to_state, "ACTIVE");
    }

    #[test]
    fn an_object_is_read_on_first_use_and_held_as_changed() {
        let lib = Library::load(&[]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        let mut world = store.snapshot().unwrap();
        assert_eq!(world.held().count(), 0);
        // a change the operation makes outlasts a scan that reads the type
        // from the store again
        world.get_mut(OPERATOR).unwrap().unwrap().state = "CHANGED".into();
        let scanned = world.of_type("Operator").unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].state, "CHANGED");
        assert_eq!(world.in_order().unwrap()[0].state, "CHANGED");
        // an id the store does not hold is none, and is held once made
        assert_eq!(world.get("nobody").unwrap(), None);
        let order = world.next_order().unwrap();
        assert!(order > world.whole(OPERATOR).unwrap().unwrap().order);
        let mut made = world.whole(OPERATOR).unwrap().unwrap().clone();
        made.id = "nobody".into();
        made.order = order;
        made.state_source = None;
        world.insert(made).unwrap();
        assert_eq!(world.whole("nobody").unwrap().unwrap().order, order);
        assert_eq!(world.next_order().unwrap(), order + 1);
        assert_eq!(world.of_type("Operator").unwrap().len(), 2);
    }

    /// A narrowed read compares a column the table holds no null in alone,
    /// which its index serves; one that may hold none keeps its nulls, which
    /// compare as unknown, and its index serves both.
    #[test]
    fn a_narrowed_read_compares_a_column_holding_no_null_by_its_index() {
        let text = r#"
module: desk
categories: [open, closed]
types:
  Desk:
    states:
      OPEN: { category: open }
    transitions:
      add: { kind: initial, to: OPEN }
  Ticket:
    attributes:
      desk: { reference: Desk }
      seat: { reference: Desk, optional: true }
    states:
      OPEN: { category: open }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [desk], optional_inputs: [seat] }
"#;
        let lib = Library::load(&[("desk.yaml".into(), text.into())]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        if crate::db::sqlite_only(store.backend(), "its index plans") {
            return;
        }
        let plan = |columns: &[(&str, &Value)]| -> (String, String) {
            let n = narrowing(&store.conn, &store.lib, "Ticket", None, columns)
                .unwrap()
                .unwrap();
            let (cond, bound) = n.conditions("t.");
            let mut st = store
                .conn
                .prepare(&format!(
                    "EXPLAIN QUERY PLAN SELECT t.id FROM t_ticket t WHERE {cond}"
                ))
                .unwrap();
            let plan: Vec<String> = st
                .query_map(crate::db::params_from_iter(bound), |r| r.get(3))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            (cond, plan.join("; "))
        };
        let desk = Value::Object("desk-1".into());
        let (cond, p) = plan(&[("desk", &desk)]);
        assert!(!cond.contains("IS NULL"), "{cond}");
        assert!(
            p.contains("USING INDEX t_ticket_desk_id_ix") && !p.contains("SCAN"),
            "{p}"
        );
        let (cond, p) = plan(&[("seat", &desk)]);
        assert!(cond.contains("IS NULL"), "{cond}");
        assert!(
            p.contains("t_ticket_seat_id_ix") && !p.contains("SCAN"),
            "{p}"
        );
    }

    /// The built-in label table is read by a label's name through its own
    /// index (`storage-schema.md` §6).
    #[test]
    fn a_label_is_read_by_its_name_through_its_index() {
        let store = Store::sandbox(Library::load(&[]).unwrap(), 1_767_225_600).unwrap();
        if crate::db::sqlite_only(store.backend(), "its index plans") {
            return;
        }
        let late = Value::Text("late".into());
        let n = narrowing(
            &store.conn,
            &store.lib,
            crate::model::LABEL,
            None,
            &[("name", &late)],
        )
        .unwrap()
        .unwrap();
        let (cond, bound) = n.conditions("t.");
        let mut st = store
            .conn
            .prepare(&format!(
                "EXPLAIN QUERY PLAN SELECT t.id FROM t_label t WHERE {cond}"
            ))
            .unwrap();
        let plan: Vec<String> = st
            .query_map(crate::db::params_from_iter(bound), |r| r.get(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            plan.iter()
                .any(|p| p.contains("USING INDEX t_label_by_name")),
            "{plan:?}"
        );
    }

    /// The proposals on an object are read by their target's index, which an
    /// erasure reads them by (found building ADR-0191 decision 5).
    #[test]
    fn the_proposals_on_an_object_are_read_through_their_index() {
        let store = Store::sandbox(Library::load(&[]).unwrap(), 1_767_225_600).unwrap();
        if crate::db::sqlite_only(store.backend(), "its index plans") {
            return;
        }
        let target = Value::Text("job-1".into());
        let n = narrowing(
            &store.conn,
            &store.lib,
            crate::model::PROPOSAL,
            None,
            &[("target", &target)],
        )
        .unwrap()
        .unwrap();
        let (cond, bound) = n.conditions("t.");
        let mut st = store
            .conn
            .prepare(&format!(
                "EXPLAIN QUERY PLAN SELECT t.id FROM t_proposal t WHERE {cond}"
            ))
            .unwrap();
        let plan: Vec<String> = st
            .query_map(crate::db::params_from_iter(bound), |r| r.get(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            plan.iter()
                .any(|p| p.contains("USING INDEX t_proposal_target_ix")),
            "{plan:?}"
        );
    }

    /// An attribute marked `indexed` has an index on its column, which a
    /// read by it goes through, and so has an external identifier, which every
    /// import and publish reads by value (D606); one whose reference or
    /// single-attribute key is indexed already gets no second (D593).
    #[test]
    fn an_indexed_attribute_is_read_by_its_index() {
        let text = r#"
module: post
categories: [open, closed]
types:
  Depot:
    attributes:
      name: { type: string }
    states:
      OPEN: { category: open }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [name] }
  Parcel:
    attributes:
      code: { type: string, indexed: true }
      note: { type: string, optional: true }
      serial: { type: string, unique: true, indexed: true }
      depot: { reference: Depot, indexed: true }
      bill: { type: string, external: ledger, optional: true }
    states:
      OPEN: { category: open }
    transitions:
      send: { kind: initial, to: OPEN, required_inputs: [code, serial, depot], optional_inputs: [note, bill] }
"#;
        let lib = Library::load(&[("post.yaml".into(), text.into())]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        let indexes: Vec<String> = store
            .conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 't_parcel'",
            )
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .filter(|n| !n.starts_with("sqlite_"))
            .collect();
        let mut indexes = indexes;
        indexes.sort();
        assert_eq!(
            indexes,
            [
                "t_parcel_asserted_ix",
                "t_parcel_bill_ix",
                "t_parcel_code_ix",
                "t_parcel_depot_id_ix",
                "t_parcel_serial_key_ix",
                "t_parcel_state_ix",
            ]
        );
        if crate::db::sqlite_only(store.backend(), "its index plans") {
            return;
        }
        let plan: Vec<String> = store
            .conn
            .prepare("EXPLAIN QUERY PLAN SELECT id FROM t_parcel WHERE \"code\" = ?1")
            .unwrap()
            .query_map(["P-1"], |r| r.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            plan.iter().any(|p| p.contains("t_parcel_code_ix")),
            "{plan:?}"
        );
    }

    /// An object's page of history finds its positions by the object's
    /// index on position alone, in either order, with no sort and no event
    /// read (ADR-0243 decision 2).
    #[test]
    fn a_page_of_an_objects_history_is_read_by_its_index_unsorted() {
        let lib = Library::load(&[]).unwrap();
        let s = Store::sandbox(lib, 0).unwrap();
        if crate::db::sqlite_only(s.backend(), "its index plans") {
            return;
        }
        for newest_first in [false, true] {
            let (sql, start) = history_read(newest_first);
            let plan: Vec<String> = s
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap()
                .query_map(crate::db::params!["note-1", start, 100_i64], |r| {
                    r.get::<_, String>(3)
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            let op = if newest_first { "<" } else { ">" };
            assert_eq!(
                plan,
                [format!(
                    "SEARCH of_event USING COVERING INDEX of_event_by_object (object_id=? AND position{op}?)"
                )],
                "newest first: {newest_first}"
            );
        }
    }

    #[test]
    fn a_uniqueness_key_is_indexed_and_read_by_its_index() {
        let text = r#"
module: desk
categories: [open, closed]
types:
  Ticket:
    attributes:
      ref: { type: string, unique: true }
      team: { type: string, optional: true }
      seat: { type: string, optional: true, unique: { with: [team] } }
    states:
      OPEN: { category: open }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [ref], optional_inputs: [team, seat] }
"#;
        let lib = Library::load(&[("desk.yaml".into(), text.into())]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        if crate::db::sqlite_only(store.backend(), "its index plans") {
            return;
        }
        let indexes: Vec<String> = store
            .conn
            .prepare("SELECT sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 't_ticket'")
            .unwrap()
            .query_map([], |r| r.get::<_, Option<String>>(0))
            .unwrap()
            .filter_map(|r| r.unwrap())
            .collect();
        assert!(
            indexes
                .iter()
                .any(|i| i.contains("t_ticket_ref_key_ix") && i.contains("(\"ref\")")),
            "{indexes:?}"
        );
        assert!(
            indexes
                .iter()
                .any(|i| i.contains("t_ticket_seat_key_ix") && i.contains("(\"seat\", \"team\")")),
            "{indexes:?}"
        );
        // and the read by key goes through it, not the table
        let plan: Vec<String> = store
            .conn
            .prepare("EXPLAIN QUERY PLAN SELECT id FROM t_ticket WHERE \"ref\" = ?1")
            .unwrap()
            .query_map(["T-1"], |r| r.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            plan.iter().any(|p| p.contains("t_ticket_ref_key_ix")),
            "{plan:?}"
        );
    }

    #[test]
    fn a_read_by_state_keeps_what_the_operation_holds() {
        let lib = Library::load(&[]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        let mut world = store.snapshot().unwrap();
        world.get_mut(OPERATOR).unwrap().unwrap().state = "CHANGED".into();
        let states = |s: &[&str]| s.iter().map(|x| x.to_string()).collect();
        // the store holds the operator ACTIVE, the operation CHANGED
        assert!(
            world
                .of_type_in("Operator", &states(&["ACTIVE"]))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            world
                .of_type_in("Operator", &states(&["CHANGED"]))
                .unwrap()
                .len(),
            1
        );
        let fresh = store.snapshot().unwrap();
        assert_eq!(
            fresh
                .of_type_in("Operator", &states(&["ACTIVE"]))
                .unwrap()
                .len(),
            1
        );
        assert!(
            fresh
                .of_type_in("Operator", &states(&[]))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_store_upgraded_past_this_release_is_served_no_more() {
        let lib = Library::load(&[]).unwrap();
        let mut store = Store::sandbox(lib, 1_767_225_600).unwrap();
        // created at this release, its first row
        let first: (i64, String) = store
            .conn
            .query_row("SELECT seq, release FROM of_engine_release", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(first, (1, BUILTINS.to_string()));
        assert!(store.snapshot().is_ok());
        // a later release's upgrade commits from another copy
        store
            .conn
            .execute(
                "INSERT INTO of_engine_release (seq, release, installed_at, installed_by) \
                 VALUES (2, 'objectflow-core 9.0.0', '2026-01-01T00:00:00Z', 'operator')",
                [],
            )
            .unwrap();
        // a read, a request, an attempt's row and a maintenance task each
        // refuse with EngineMismatch
        assert!(store.snapshot().err().unwrap().is_mismatch());
        let tried = store.transact(|_, _| Ok::<_, ()>(((), None)));
        assert!(tried.err().unwrap().is_mismatch());
        assert!(store.simulate(|_, _| ()).err().unwrap().is_mismatch());
        store.attempt_retention = Some(0);
        let pruned = store.maintain(
            crate::model::OPERATOR,
            &MaintenanceTask {
                name: "prune_attempts".into(),
                before: 1_767_225_600,
            },
        );
        assert!(pruned.err().unwrap().is_mismatch());
    }

    #[test]
    fn an_object_that_cannot_be_read_stops_the_operation() {
        let lib = Library::load(&[]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        store.conn.execute_batch("DROP TABLE t_operator;").unwrap();
        let world = store.snapshot().unwrap();
        // never read as an object the store does not hold
        let by_id = world.get(OPERATOR).unwrap_err();
        // unavailable storage, never a construct the core does not run
        assert!(matches!(by_id, NotRun::Unreadable(_)), "{by_id:?}");
        assert!(by_id.what().contains(OPERATOR), "{by_id}");
        assert!(world.of_type("Operator").is_err());
        assert!(world.in_order().is_err());
        // nor an identifier as one the store does not hold
        store
            .conn
            .execute_batch("DROP TABLE of_external_id;")
            .unwrap();
        let world = store.snapshot().unwrap();
        assert!(world.external_id("legacy", "Robot:R1").is_err());
        assert!(world.external_all().is_err());
    }

    #[test]
    fn a_type_the_library_lacks_is_refused_not_passed_over() {
        let lib = Library::load(&[]).unwrap();
        let store = Store::sandbox(lib, 1_767_225_600).unwrap();
        store
            .conn
            .execute_batch(
                "INSERT INTO of_object (id, type, created_at, created_by_kind, recorded_from) \
                 VALUES ('ghost-1', 'Ghost', '2026-01-01T00:00:00Z', 'human', '2026-01-01T00:00:00Z');",
            )
            .unwrap();
        let world = store.snapshot().unwrap();
        let whole = world.in_order().unwrap_err();
        assert!(matches!(whole, NotRun::Unreadable(_)), "{whole:?}");
        assert!(whole.what().contains("Ghost"), "{whole}");
        assert!(world.get("ghost-1").is_err());
        // a scan of another type is not affected
        assert_eq!(world.of_type("Operator").unwrap().len(), 1);
    }

    #[test]
    fn a_damaged_row_is_refused_not_read_as_a_default() {
        let sandbox = || Store::sandbox(Library::load(&[]).unwrap(), 1_767_225_600).unwrap();
        // an event's time and its payload
        for (column, text) in [
            ("recorded_at", "later"),
            ("occurred_at", "soon"),
            ("payload", "{oops"),
        ] {
            let store = sandbox();
            store
                .conn
                .execute(&format!("UPDATE of_event SET {column} = ?1"), [text])
                .unwrap();
            let e = store.history(OPERATOR).unwrap_err();
            assert!(e.0.contains(column), "{column}: {}", e.0);
            assert!(!e.0.contains(text), "the text is not named: {}", e.0);
            assert!(store.snapshot().unwrap().log().is_err());
        }
        // an attempt's recorded values: an unknown actor's request is one
        let mut store = sandbox();
        let refused = crate::request::request(
            &mut store,
            &crate::request::Request {
                transition: "anything".into(),
                actor: "nobody".into(),
                object_id: None,
                type_: Some("Operator".into()),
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
        assert!(refused.unwrap().is_ok());
        assert_eq!(store.snapshot().unwrap().attempts().unwrap().len(), 1);
        store
            .conn
            .execute_batch("UPDATE of_attempt SET request_values = '{oops';")
            .unwrap();
        let e = store.snapshot().unwrap().attempts().unwrap_err();
        assert!(matches!(e, NotRun::Unreadable(_)), "{e:?}");
        assert!(e.what().contains("request_values"), "{e}");
        // a legacy entry
        let store = sandbox();
        store
            .conn
            .execute(
                "INSERT INTO of_legacy_entry (object_id, ordinal, kind, occurred_at, payload, kept) \
                 VALUES (?1, 1, 'note', '2026-01-01T00:00:00Z', '{oops', '[]')",
                [OPERATOR],
            )
            .unwrap();
        let e = store.legacy_entries(OPERATOR).unwrap_err();
        assert!(e.0.contains("payload"), "{}", e.0);
    }
}
