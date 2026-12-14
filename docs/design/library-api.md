# Library API

Draft, 2026-09-09, amended 2026-09-23. The request and verdict shapes of [`../DESIGN.md`](../DESIGN.md) §6 and the read surface of §10, as one interface a program calls. Transport bindings come after and are not here.

**Amended 2026-09-25** for ADR-0110: the engine is deployed as an internal service, which exposes these operations one-to-one; the actor descriptor carries no kind, which the store takes from the declared type holding the actor, and an actor who is not live is refused as `actor_live` *(withdrawn the same day by ADR-0114: liveness is not checked, and a departed actor's request is recorded as theirs)*; `EngineMismatch` joins the faults.

**Amended 2026-09-25** for ADR-0111 and ADR-0112: a `Flag`, which `Satisfied`, a `TransitionOffer` and an `Event` carry and an `Attempt` marks `flagged`; and `MetricPage.refused` for a reader outside a metric's audience.

**Amended 2026-09-25** for ADR-0114: the engine records who acted and never evaluates it. `Actor` loses `capabilities` and an unknown actor is refused as `actor_known`; `Unsatisfied`, `Flag` and `InvariantViolated` lose what hid objects from a requester; `Object` loses `partial`; `ReadSet` loses `capabilities` and `withheld`; `MetricPage` loses `complete` and `refused`, and `Diagnostic` its `complete`; `versioned`, `keyed` and a subscription's reader are withdrawn; and no read is filtered by who asks.

**Amended 2026-09-27** for ADR-0122: the verdicts `Unavailable`, `UnknownTransition` and `InvalidInput`; `CallRefused`, which carries a called transition's or creation's refusal and the step that made it; and `InvariantViolated` names each failing invariant on each object, with the remedy inferred for it.

**What is verified.** The Python below executes, and `scripts/check-api-doc.py` compares the operations it offers against the read surface DESIGN.md §10 declares, so the two cannot drift apart silently. It is **not** typechecked — there is no mypy in the environment this was written in, and the annotations are therefore reviewed and not proven.

**Amended 2026-09-23** for ADR-0082 to ADR-0094: `metric`, `diagnostics` and `export`; `publish` of a `DeclarationChange`; the settled cursor for `pull` and `acknowledge`; the read set, writing transaction, occurred time and retry count on an event; the attempt and interval shapes; `Unsatisfied` naming what its remedy points at, and `Stale` its cause; and the injected dependencies, including the connection source.

**Amended again 2026-09-23** for ADR-0097 to ADR-0101, from a review of the whole record against the PRD; each change cites the decision it carries.

**Amended 2026-09-24** for ADR-0103, from an audit of the first consumer's production code: the `versioned` and `keyed` clauses and whom they bind, `prune_idempotency` and the idempotency retention, and an import batch's sequence marks.

**Amended 2026-09-24** for ADR-0105 and ADR-0106, from a review of the whole record against PRD revision 5: a remedy class on every verdict; `context` as the caller's reason; an attempt's request values; `pull` and `acknowledge` for a subscription's reader only; `DeclarationError` for a failed load alone, since a store begins at version 0; derivations marked partial; a metric's `gaps`; the `unknown` actor kind; an import's entry times, silent spans and `recorded_from`; and two more export sources.

**Amended 2026-10-05** for ADR-0154, from building the import in the Rust core: `DispositionFile` defined as the list of `publish-and-import.md` §6's classes; `ImportBatch.admitted` and `Admission` removed, the file being the one way an import admits; `ImportedObject.recorded_from` removed, since the import computes it; `ImportBatch.sequences` keyed by sequence and scope; `ImportReport.refusal`; and `lookup` named as how a caller finds what it imported.

## 1. Why Python, and what that does not mean

*(Amended 2026-09-28 for ADR-0132: the core is written in Rust, and the Python below is the interface's executable specification, which `scripts/check-api-doc.py` holds to the read surface. The Rust core implements the same operations with the same meanings, the HTTP service exposes them one to one, and the adversarial harness drives the core in Rust. The reasons the Python was written first stand as history.)*

The core is library-shaped: a call goes in, guards evaluate, a transition and its record come out (§2 of the model). The first consumer is a FastAPI and SQLAlchemy system being rebuilt on this, so a Python interface is the one that will be exercised first and is the one written here.

Since ADR-0110 this interface is what the engine's internal service exposes, one-to-one, and what the adversarial harness drives, in Rust against the core in process (ADR-0132); callers in other languages reach it through the service, not through bindings. That is a **binding**, not the design. The operations, their arguments and their results are the API; the dataclasses are one rendering of it. A second binding should offer the same twenty operations with the same meanings, and the checker's comparison against §10 is written against the operation set rather than against Python.

## 2. Three rules the shapes follow

**A refusal is a value, never an exception.** Every verdict of §5.5 — including `not found`, `stale` and `invariant violated` — is returned. Exceptions are for a fault: the database is gone, the declaration will not load, the caller passed something the type system should have caught. The reason is that a refusal is an ordinary outcome a caller must handle, and an exception is the thing a caller writes `except: pass` around.

**Every operation takes an actor.** There is no ambient identity and no session. The actor is a value the deployment's authentication produced, validated for shape and never for truth (ADR-0025). A write records it; no rule reads it and no read is filtered by it (ADR-0114).

**Nothing returns a mutable view of stored state.** Every shape is frozen. An object returned by `get` is what was true at the moment it was read, and writing to it would be the second write path the model exists to refuse.

## 3. The actor, the request, and what the store is built from

```python
from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime, timedelta
from enum import Enum
from typing import Any, Iterator, Mapping, Protocol, Sequence

# ---------------------------------------------------------------- the actor

class ActorKind(Enum):
    HUMAN = "human"
    AGENT = "agent"
    SERVICE = "service"
    UNKNOWN = "unknown"   # a legacy row whose record names no actor, or the attempt of a
                          # request naming an actor the store does not hold, which is
                          # refused; never an applied request's actor (ADR-0106, ADR-0125)


@dataclass(frozen=True)
class Actor:
    """Produced by the upper layer's authentication, which also decides what the
    actor may do and see (ADR-0114). The store validates its shape, never its
    truth (ADR-0025), and carries no kind: it resolves `id` to the object holding
    that actor identity and takes the kind that object's type declares, refusing
    an actor it does not know as `actor_known` (ADR-0110, ADR-0114), and one
    whose object is in a state it does not act in, a final one or one
    declaring `acts: false`, as `actor_active` (ADR-0182, ADR-0241). The store
    records the actor and evaluates nothing else of it."""

    id: str
    principal: str | None = None


# ---------------------------------------------------------------- requests

@dataclass(frozen=True)
class Request:
    """One transition on one object, or a creation when `object_id` is None
    and `type` names the type to create."""

    transition: str
    actor: Actor
    object_id: str | None = None
    type: str | None = None
    inputs: Mapping[str, Any] = field(default_factory=dict)
    expected_version: int | None = None
    idempotency_key: str | None = None
    context: str | None = None            # why, and by which route: the caller's reason (ADR-0105)
    occurred_at: datetime | None = None   # a backdatable transition's, or an observation's
                                          # record's; checked by `occurred_within` (ADR-0099);
                                          # held to the second, one with a fraction of a
                                          # second a fault, never rounded (ADR-0299)
    propose: bool = False                 # file it as a Proposal instead of executing it;
                                          # Satisfied names the proposal (ADR-0147)
    expires_at: datetime | None = None    # a proposal's expiry, with `propose` only


# ------------------------------------------- what the store is built from

class IdSource(Protocol):
    def new_id(self) -> str: ...          # a UUIDv7 in a deployment, numbered by type in a sandbox (ADR-0077, ADR-0226)


class Clock(Protocol):
    def now(self) -> datetime: ...        # read once per request, and recorded


class ConnectionSource(Protocol):
    """Where the store gets its database connections (ADR-0091). Production
    passes a pool. The harness's racer, not built, is to pass connections
    whose every statement waits at a barrier it controls, which is how it
    would interleave requests (adversarial-harness.md §4). Corrected
    2026-10-22: this said the harness passes them."""

    def connect(self) -> Any: ...


class EvaluatorSource(Protocol):
    """The implementations of the declared evaluators (ADR-0100). Production
    passes the real integrations; the harness passes deterministic ones, so a
    run with an external guard reproduces from its seed."""

    def verdict(self, evaluator: str, fn: str, args: Mapping[str, Any]) -> Any: ...


```

A creation names a `type` and no `object_id`; every other transition names an `object_id`. `expected_version` is the optimistic check of ADR-0023, `idempotency_key` makes a retry safe by replaying the first result rather than refusing it (ADR-0041), for as long as the store's idempotency retention keeps the record (ADR-0103); what tells a retry from another request under the key is a digest of everything the request carries but the key and `expected_version`, since a retry replays whatever version it names and its occurred time belongs to what the key identifies (`DESIGN.md` §6, ADR-0076), and `context` is the caller's statement of why the request was sent and by which route — for an upper-layer application, the rule or job that caused it, such as `ops-app/sweep:leases-overdue` — recorded in the event's provenance and on an attempt row, and what PRD UC-20's "recorded with its reason" reads (ADR-0105). A request carrying both a key and an `expected_version` is matched on its key first: a replay returns the recorded verdict whatever version the retry supplies, and `Stale` is possible only for a request that has not been applied (ADR-0076). `occurred_at` is accepted by a transition marked backdatable and by an observation kind's `record`, and is checked by the generated guard `occurred_within`, so a time outside the bound is refused naming that clause (ADR-0083, ADR-0099). An upper layer that requires some kinds of actor to send a version and a key enforces it at its own edge (ADR-0114, withdrawing ADR-0103's `requests by`); `publish` keeps its own required `expected_version`.

A store is built from a backend, an `IdSource`, a `Clock`, a `ConnectionSource` and an `EvaluatorSource`, all injected, and the deployment's attempt retention and idempotency retention, the durations `maintain` will not prune inside (ADR-0101, ADR-0103); so a test controls everything nondeterministic about a request (ADR-0077, ADR-0091). The core is **synchronous**: an operation runs to completion on its caller's thread, and the engine's HTTP service, the one asynchronous layer, wraps it (ADR-0132).

**A sandbox** (PRD F13, ADR-0150) is a store built the same way over a fresh backend, whose `Clock` and `EvaluatorSource` its caller holds. Four controls drive it, and none is an operation of this interface: `load` builds the store from the modules given, `reset` empties it, `clock` sets or advances its time, and `evaluators` sets the answers its external evaluators' functions give, which the store's `EvaluatorSource` returns when a guard asks. A service that hosts a sandbox serves them as `POST /sandbox/<control>`, beside `POST /v1/<operation>` for every operation here, which a sandbox answers as any store does; a deployment's service routes none of them. Every session in the Flow Studio is these operations and controls alone, so it replays the same on the Python reference and on the core (`flow-studio.md` §5, §6).

## 4. The verdict

One of eleven, and the caller must handle all eleven. A `match` over them is exhaustive by construction, which is the reason for a union of frozen shapes rather than one class with an optional field per outcome.

```python

class Remedy(Enum):
    SELF_SERVICEABLE = "self_serviceable"
    DELEGABLE = "delegable"
    TEMPORAL = "temporal"
    DEPENDENT = "dependent"
    UNREACHABLE_FROM_HERE = "unreachable_from_here"


class StaleCause(Enum):
    EXPECTED_VERSION = "expected_version"
    RETRIES_EXHAUSTED = "retries_exhausted"


@dataclass(frozen=True)
class Flag:
    """A clause marked `flag` that failed, and refused nothing (ADR-0111)."""

    clause: str
    remedy: Remedy                        # what would clear it
    unknown: bool                         # it read something absent, rather than was false
    objects: Sequence[str] = ()           # what a dependent remedy points at


@dataclass(frozen=True)
class Satisfied:
    object_id: str
    version: int
    events: Sequence[int]
    created: Sequence[str] = ()           # each object it created, its own first where it is a creation
    replayed: bool = False
    flags: Sequence[Flag] = ()            # every flag the request raised, cascades included


@dataclass(frozen=True)
class Unsatisfied:
    clause: str
    remedy: Remedy
    unknown: bool
    objects: Sequence[str] = ()           # the objects DESIGN.md §5.5 says the failing clause
                                          # names, a generated guard's included, in id order
                                          # (ADR-0092, ADR-0122, ADR-0148)
    proposable: bool = False              # whether a proposal would be accepted
    inputs: Sequence[str] = ()            # each input the clause reads, a form's fields to
                                          # mark, in the order its transition declares them;
                                          # none for a clause over no input, the engine's own
                                          # or another object's (ADR-0224), but the fields of
                                          # the entry a CallRefused names (ADR-0294)
    consulted: Mapping[str, Any] = field(default_factory=dict)
                                          # the metric values and evaluator verdicts
                                          # the clause was decided on (ADR-0096)


@dataclass(frozen=True)
class Stale:
    cause: StaleCause
    remedy: Remedy                        # SELF_SERVICEABLE for a moved version: re-read and
                                          # resend; TEMPORAL for exhausted retries (ADR-0105)
    expected: int | None = None           # present for EXPECTED_VERSION only
    actual: int | None = None


@dataclass(frozen=True)
class NotFound:
    remedy: Remedy = Remedy.UNREACHABLE_FROM_HERE   # no object has the id named


@dataclass(frozen=True)
class NotRequestable:
    parents: Sequence[str]
    remedy: Remedy = Remedy.UNREACHABLE_FROM_HERE   # request one of the parents instead


@dataclass(frozen=True)
class NotProposable:
    """A request filed as a proposal of a transition not marked proposable (ADR-0173)."""
    remedy: Remedy = Remedy.SELF_SERVICEABLE        # send it as a request instead


@dataclass(frozen=True)
class OverLimit:
    loop: str                             # `the loop over <collection>`, `each <list>`,
                                          # `the cascade on <end>` or `the follow on
                                          # <Type>.<reference>` (ADR-0299)
    bound: int
    remedy: Remedy = Remedy.UNREACHABLE_FROM_HERE   # the request must be split


@dataclass(frozen=True)
class Unavailable:
    state: str                            # the state the object is in, which the transition does not leave
    remedy: Remedy = Remedy.UNREACHABLE_FROM_HERE   # (ADR-0122)


@dataclass(frozen=True)
class UnknownTransition:
    transition: str                       # no transition of that name the request can take
    remedy: Remedy = Remedy.SELF_SERVICEABLE        # (ADR-0122)


@dataclass(frozen=True)
class InvalidInput:
    inputs: Sequence[str]                 # every input at fault, by name (ADR-0122)
    reasons: Mapping[str, str]            # why each is: unknown_input, missing, wrong_type,
                                          # malformed, wrong_currency, no_such_object,
                                          # out_of_range or not_allowed (ADR-0173)
    remedy: Remedy = Remedy.SELF_SERVICEABLE        # (ADR-0122)


@dataclass(frozen=True)
class InvariantFailure:
    object_id: str | None                 # none for the object the refused request was creating,
                                          # which does not exist, and whose id a later object
                                          # takes (D581)
    type: str                             # the object's type, which no read gives for an
                                          # object the refused request would have created
                                          # (ADR-0151)
    invariant: str
    remedy: Remedy                        # DELEGABLE where the transition writes a value from the
                                          # actor that the invariant reads (ADR-0173); else
                                          # SELF_SERVICEABLE where it takes an input it writes to a
                                          # value the invariant reads; else DEPENDENT where it reads
                                          # another object; else UNREACHABLE_FROM_HERE, on any
                                          # object it fails on (DESIGN.md §5.5, ADR-0122, D547)


@dataclass(frozen=True)
class InvariantViolated:
    failures: Sequence[InvariantFailure]  # by object id, then in the order the type declares them
    objects: Sequence[str]                # every object in the conflict the store holds
    remedy: Remedy                        # the first failure's (ADR-0122)
    proposable: bool                      # whether the transition takes a proposal, as a
                                          # `taken_by` refusal's does (D582)


@dataclass(frozen=True)
class CallRefused:
    step: str                             # the step whose call, creation, cascade or follow was refused:
                                          # `call <target>.<transition>`, the target as the step
                                          # writes it, `create <Type>.<transition>`, `group
                                          # erasure`, `cascade <attribute>.
                                          # <transition>` for a part a cascade
                                          # drives (ADR-0299), or `follow
                                          # <Type>.<reference>.<transition>` for
                                          # a follower a follow drives (ADR-0301)
    object_id: str | None                 # the object it targeted, a loop's element, a part or a follower among them;
                                          # None for a creation that was refused
    verdict: "Verdict"                    # that call's or creation's refusal
    remedy: Remedy                        # that refusal's (ADR-0122)
    entry: int | None = None              # the entry, from 0, a creation an `each` made was
                                          # for (ADR-0290)


Verdict = (
    Satisfied | Unsatisfied | Stale | NotFound | Unavailable | UnknownTransition
    | InvalidInput | NotRequestable | NotProposable | OverLimit | InvariantViolated | CallRefused
)


```

**Every refusal carries a remedy class**, so a caller always knows its next move, which is what PRD F4 asks (ADR-0105). `Unsatisfied` says most: its remedy class, and what that remedy points at — the objects to work on first, whether a proposal would be accepted (ADR-0092). `unknown` is the one field that repays explanation: a guard that read something absent is unsatisfied, and not the same answer as a guard that was false (§8.2 of the syntax).

`Stale` carries its cause. Only a stale `expected_version` has an expected and an actual version; exhausted retries — a contended row on PostgreSQL, a busy timeout on SQLite (ADR-0090) — have neither.

`Satisfied.events` is the positions of every event the request appended, the parent's first. A cascade of three parts returns four. `events` reads them, so a caller learns what its request caused, its events after the first but a `redact` (ADR-0151). `Satisfied.created` names each object the request created, in the order its first events were appended, which puts the request's own object first where it is a creation, so a caller opens what it made without reading its events or guessing from its parent's (E16, ADR-0211 decision 3): a proposal filed names the proposal, its approval what the request it runs created, and a replay what the first created, read from its events.

`Satisfied.flags` is every flag the request raised, at any depth of its cascades: the request proceeded, and the caller is told what a deployment wants seen (PRD F9, ADR-0111). A replay returns the original's flags. A flag is not a refusal, so it is never a verdict of its own, and a caller that ignores it has lost nothing the store enforced.

## 5. Reading

```python

class Availability(Enum):
    AVAILABLE = "available"
    AVAILABLE_WITH_INPUT = "available_with_input"
    UNAVAILABLE = "unavailable"


@dataclass(frozen=True)
class TransitionOffer:
    transition: str
    availability: Availability
    creates: str | None                   # the type an offered creation creates: an
                                          # observation kind's record, a label (ADR-0101), or
                                          # a creation marked offered_on (ADR-0240)
    binds: str | None                     # the input that takes this object: `subject` for a
                                          # recording, the marked input for a creation, none
                                          # for the object's own transitions (ADR-0240)
    verdict: Verdict | None
    inputs: Mapping[str, str]
    unevaluated: Sequence[str]
    flags: Sequence[Flag] = ()            # the flags taking it would raise, as it stands (ADR-0111)
    actor_dependent: bool = False         # it writes who takes it into what an invariant
                                          # reads, so it may be refused for who takes it
                                          # (ADR-0173); one available, taking no input or
                                          # given every input it requires, and asking no
                                          # evaluator is simulated for who asks with the
                                          # inputs given, as check does, and unavailable
                                          # where refused; a simulation that would ask one
                                          # leaves it (ADR-0176 decision 2, ADR-0296)


@dataclass(frozen=True)
class Object:
    id: str
    type: str
    state: str
    version: int
    declaration_version: int              # the version its last event was written under
    declaration_type: str                 # the type it was of under that version, its own
                                          # unless a later version moved it (ADR-0244)
    created_at: datetime                  # when the creation happened: its occurred time, the
                                          # legacy creation, or the port (ADR-0096, ADR-0106)
    created_by_kind: ActorKind
    attributes: Mapping[str, Any]
    recorded_from: datetime               # from when its record is continuous (ADR-0106)
    created_dated: bool = True            # False where a port could not date the creation


@dataclass(frozen=True)
class Page:
    items: Sequence[Any]
    cursor: str | None                    # the next page's, none where this is the last; at most
                                          # `limit` items a page, 1 to 1000, 100 unless asked,
                                          # after the last object given in the read's order
                                          # (ADR-0179)
    actor_dependent: bool = False         # available's: rows may be refused for who takes
                                          # the transition, which a sweep does not simulate
                                          # (ADR-0176 decision 2)
    refused: str | None = None            # a query it cannot answer, a value: unknown_type,
                                          # malformed_filter, one that does not parse, reads a
                                          # reference as text or compares a member with a literal
                                          # its type cannot hold (D580), unknown_order_key, unknown_field,
                                          # malformed_cursor, a cursor of another read (ADR-0179)
                                          # malformed_filter too where a filter compares a
                                          # reference with a string or computes with one;
                                          # a reference is compared by its .id (D556)


@dataclass(frozen=True)
class ReadSet:
    """What the rules evaluated for an event read (ADR-0088): enough to
    re-evaluate them from the record."""

    objects: Mapping[str, int]            # object id -> the version read
    scans: Mapping[str, Mapping[str, Sequence[str]]]   # each guard -> each type it scanned ->
                                          # the ids satisfying the scan's `where`, an empty
                                          # match recorded as empty (ADR-0088, ADR-0158)
    now: datetime                         # fixed once per request


@dataclass(frozen=True)
class Event:
    position: int
    object_id: str
    object_seq: int
    transition: str
    from_state: str | None
    to_state: str
    changes_state: bool
    source: str
    actor_id: str
    actor_kind: ActorKind
    principal: str | None
    context: str | None
    cause: int | None
    declaration_version: int
    declaration_type: str                 # the type its object was of under that version (ADR-0244)
    renamed: dict[str, str]               # each name its payload holds a later version renamed, to today's (ADR-0250)
    taint_version: int
    txn: int                              # the writing transaction, a number (ADR-0089, ADR-0106)
    recorded_at: datetime
    occurred_at: datetime | None          # when a backdated change happened (ADR-0083)
    retries: int                          # serialisation retries its request took
    batch: int | None                     # the first event of the batch its request came in (ADR-0228)
    imported: bool                        # written by import_batch (ADR-0100)
    payload: Mapping[str, Any]            # inputs, what the request sent; wrote, each attribute it changed, its value
                                          # after, None where cleared, which folded give the row (ADR-0209)
    reads: ReadSet
    consulted: Mapping[str, Any]          # per evaluator or metric guard, by its call: the verdict or value given; an
                                          # argument or binding reading anything personal written (personal) (ADR-0200)
    as_of: Mapping[str, datetime]         # per evaluator or metric guard: when its value was given
    flags: Sequence[Flag] = ()            # each flag its transition raised, its clause as that transition names
                                          # it; none recorded by 0.30.0 or earlier (ADR-0111, ADR-0288)


@dataclass(frozen=True)
class LegacyEntry:
    """History that predates the store, attached at import (ADR-0015);
    `history` returns an object's entries, by ordinal, before its events
    (ADR-0163), and newest first after them, reversed (ADR-0243)."""

    object_id: str
    ordinal: int
    kind: str                             # its entry kind, whose kept fields an erasure leaves
    occurred_at: datetime
    payload: Mapping[str, Any]


@dataclass(frozen=True)
class Checked:
    """What `check` returns: a verdict, and the external guards it did not
    evaluate, so the verdict is explicitly partial (ADR-0054)."""

    verdict: Verdict
    unevaluated: Sequence[str]


@dataclass(frozen=True)
class EventPage:
    events: Sequence[Event]
    settled: str                          # the settled cursor: acknowledge this, and
                                          # never anything past it (ADR-0089)
    refused: str | None = None            # "revoked", "unknown" or "invalid_cursor", with no
                                          # events and the log's settled cursor as the read
                                          # found it: a refusal is a value (ADR-0147, ADR-0299)
    more: bool = False                    # the page ended at its limit or its 8 MiB, so the
                                          # next may hold more now (ADR-0179, ADR-0196)


@dataclass(frozen=True)
class MetricRow:
    """One row of a metric (ADR-0084)."""

    dimensions: Mapping[str, Any]
    value: Any                            # unknown is None, as division by zero is
    gaps: Sequence[str] = ()              # the ids of the objects read whose record does not cover
                                          # the span this row measures; a combined row's, the union
                                          # of its inputs' (ADR-0106, ADR-0147)
    time_basis: str = "UTC calendar"      # every metric says so, ISO weeks from Monday (PRD C6)


@dataclass(frozen=True)
class RaisedFlag:
    """A metric's flag on one of its declared groups (ADR-0146)."""

    flag: str
    group: Mapping[str, Any]              # the declared dimensions' values
    unknown: bool = False                 # its condition is unknown there: not raised


@dataclass(frozen=True)
class MetricPage:
    """A metric over every row its source and filter select (ADR-0114)."""

    rows: Sequence[MetricRow]
    cursor: str | None                    # always None: a page holds every group, so its
                                          # flags and history_complete cover the read
                                          # (ADR-0299)
    flags: Sequence[RaisedFlag]           # each declared flag raised, or unknown, on a declared
                                          # group, whatever the read keeps (ADR-0146)
    history_complete: bool                # no row has gaps: the record covers every span it
                                          # measures (ADR-0106)
    refused: str | None = None            # why the read cannot be answered, with no rows:
                                          # "unknown_metric", "unknown_dimension",
                                          # "filter_on_combined", "no_window", "personal" or
                                          # "malformed_filter", a filter reading a name its
                                          # rows do not bind (D569);
                                          # a refusal is a value (ADR-0148)


@dataclass(frozen=True)
class Diagnostic:
    """One place a flow and reality disagree (ADR-0085)."""

    kind: str                             # e.g. "unused_transition", "top_refusal", "reassignment_loop"
    subject: str                          # its dimensions' values in order, joined by ", ",
                                          # an absent one left out, for display (ADR-0303)
    dimensions: Mapping[str, Any]         # what it concerns, part by part, named as the
                                          # standard metrics name each part (ADR-0303)
    measure: Any                          # the count, duration or rate that put it on the list,
                                          # absent for a state with no measured wait (ADR-0303)
    names_actor: bool = False             # the subject names an actor, as a marked dimension
                                          # does, so an upper layer can keep it behind its door (D451)


@dataclass(frozen=True)
class Attempt:
    """A request that did not apply, an observing clause's would-be
    refusal, or a raised flag (ADR-0083, ADR-0111). No personal value: the request values its failing
    clause read, with personal ones named and withheld (ADR-0105)."""

    at: datetime
    actor_id: str
    actor_kind: ActorKind
    principal: str | None
    context: str | None
    type: str | None                      # the type it was made on, kept through a later move
                                          # (ADR-0244); None where the request named an unknown id
    object_id: str | None
    transition: str | None                # None for a request naming no transition
    verdict: str                          # the verdict kind, or the fault's name
    clause: str | None
    remedy: Remedy                        # every refusal names one (ADR-0105)
    unknown: bool
    enforced: bool                        # False for an observing clause or a flag
    flagged: bool                         # True for a raised flag (ADR-0111)
    reads: ReadSet | None                 # all the request had read when refused (ADR-0088, ADR-0105)
    applied_position: int | None          # the applied event of an observing clause or a flag
    call: Mapping[str, str] | None        # a refused call's target and its verdict kind (ADR-0159)
    proposal: str | None                  # for an approval its held request refused, the proposal,
                                          # whose last verdict the row is (ADR-0157)
    consulted: Mapping[str, Any]          # its metric values and evaluator verdicts (ADR-0096)
    request_values: Mapping[str, Any]     # every non-personal input, and the occurred time,
                                          # of the request; a replay re-evaluates it (ADR-0105)
    withheld_inputs: Sequence[str]        # personal inputs it read, by name only
    declaration_version: int
    batch_index: int | None               # for a batch's request, its index, the batch refused there (ADR-0228)


@dataclass(frozen=True)
class Interval:
    """A span during which an object held one state, or one value of a
    tracked member (ADR-0083, ADR-0086)."""

    object_id: str
    dimension: str                        # "state", or the tracked member's name
    value: Any                            # None for absence: time unassigned is one
    entered_at: datetime                  # occurred time where backdated
    left_at: datetime | None              # None while it is the current value
    entered_by: str | None                # who made the change; a legacy row's where known
    entered_by_kind: ActorKind            # UNKNOWN where a legacy record names no actor
    transition: str | None                # the transition that set it; None if legacy
    declaration_version: int
    declaration_type: str                 # the type its object was of under that version (ADR-0244)
    legacy: bool = False                  # supplied by the import mapping


@dataclass(frozen=True)
class LegacyInterval:
    """A span the legacy record gives, of a value the object held before its
    current one. The object's id and the declaration version are the
    import's; where the record names no actor, the kind is UNKNOWN (ADR-0106)."""

    dimension: str
    value: Any
    entered_at: datetime
    left_at: datetime | None
    entered_by: str | None = None         # who made the change, where the record says
    entered_by_kind: ActorKind | None = None   # their kind, where the record says


@dataclass(frozen=True)
class EvidenceRef:
    """A metric or diagnostic a flow change cites; `submit` snapshots what it
    reads (ADR-0097, ADR-0101)."""

    metric: str | None = None             # a metric's name, or
    diagnostics: str | None = None        # a type whose diagnostics are cited
    bind: Mapping[str, Any] = field(default_factory=dict)
    keep: Sequence[str] | None = None
    over: timedelta | None = None
    filter: str | None = None


@dataclass(frozen=True)
class PublishResult:
    """What `publish` returns: the verdict on the `publish` transition, and
    the report it was decided on (ADR-0101, ADR-0114)."""

    verdict: Verdict                      # Stale if the change moved since it was read
    report: "PublishReport"


@dataclass(frozen=True)
class EnteredAt:
    """When an imported object took its current value of one dimension, and
    who changed it, where the legacy record says (ADR-0106)."""

    at: datetime
    by: str | None = None
    by_kind: ActorKind | None = None      # recorded as given; UNKNOWN where the record is
                                          # silent, the store's own actors not consulted (ADR-0154)


@dataclass(frozen=True)
class ImportedEntry:
    """A legacy entry as a batch gives it (ADR-0163): the import gives it its
    ordinal, after those the store holds for the object."""

    kind: str
    occurred_at: datetime
    payload: Mapping[str, Any]            # its fields
    about: Mapping[str, str] = field(default_factory=dict)
                                          # a field describing another object -> that object's
                                          # "<Type>:<key>"; moved to its history where the store
                                          # or the batch holds it, a FIELD class otherwise


@dataclass(frozen=True)
class ImportedObject:
    """One object of a port, or of a mirror's refresh, as the mapping
    produced it (ADR-0100, ADR-0106)."""

    type: str
    legacy_key: str
    state: str
    attributes: Mapping[str, Any]         # references by legacy key; one that may name any
                                          # type, a label's subject, as "<Type>:<key>"
    legacy_entries: Sequence["ImportedEntry"] = ()     # its own fields, and in `about` other objects'
    legacy_intervals: Sequence["LegacyInterval"] = ()  # earlier values only; on a refresh,
                                          # the values since the last import
    entered: Mapping[str, EnteredAt] = field(default_factory=dict)
                                          # "state" or a tracked member -> when it took its
                                          # current value; the import's interval opens then
    created_at: datetime | None = None    # the legacy creation, where known; else undated
    created_by_kind: ActorKind | None = None   # else UNKNOWN, whether or not a time is given
    silent_spans: Sequence[tuple[datetime, datetime]] = ()
                                          # where the legacy record is silent, from its start
                                          # up to its end: no legacy interval may overlap one
                                          # (publish-and-import.md §4, ADR-0106, ADR-0299)
    occurred_at: datetime | None = None   # an observation's occurred time, where known


@dataclass(frozen=True)
class SequenceValue:
    """The last value the legacy system minted from a sequence in a scope;
    the store raises the sequence past it, so the next number minted is the
    one after it, and never lowers it (ADR-0103, ADR-0154)."""

    sequence: str
    last: int
    scope: str = ""                       # empty for an unscoped sequence


@dataclass(frozen=True)
class ImportBatch:
    objects: Sequence[ImportedObject]
    sequences: Sequence[SequenceValue] = ()
    # each entry kind's fields kept through an erasure, written with each entry;
    # a kind it does not list keeps nothing (ADR-0078, ADR-0163)
    legacy_kinds: Mapping[str, Sequence[str]] = field(default_factory=dict)
    # an object's admissions come from its disposition file's ADMIT classes
    # alone (ADR-0154)


# The violation classes of publish-and-import.md §6, as a person decided
# them; a class is matched by its type, kind, rule and shape (ADR-0154).
DispositionFile = Sequence["ViolationClass"]


@dataclass(frozen=True)
class ImportRefusal:
    """The first object an import could not place, and why (ADR-0154)."""

    type: str
    legacy_key: str
    reason: str


@dataclass(frozen=True)
class ImportReport:
    written: int                          # zero on a dry run and on a refused batch
    findings: Sequence["ViolationClass"]  # the classes found, each with the file's decision
    refused_types: Sequence[str] = ()     # types the batch named that the import may not write, owned ones
                                          # whose history is not open and retired ones, listed on a dry run
                                          # and a refused batch alike
    refusal: ImportRefusal | None = None  # why the batch is refused, where it is
    created: Sequence[str] = ()           # each object the batch creates, or on a dry run would,
                                          # by `<Root>:<key>`, in the batch's order (ADR-0272)


@dataclass(frozen=True)
class MaintenanceTask:
    """`prune_attempts`, `prune_idempotency` or `archive_events`, older than
    `before` (ADR-0100, ADR-0103)."""

    name: str
    before: datetime


@dataclass(frozen=True)
class ExportPage:
    """JSON lines, one row per line, every personal value omitted (ADR-0094)."""

    lines: Sequence[str]
    cursor: str                           # the settled cursor to continue from


```

An `Event` carries what the log stores and no more: the actor's id, kind and principal rather than a descriptor; the declaration and taint versions in force; its writing transaction; its read set; and, per evaluator or metric guard, the verdict or value it was given and that value's as-of time (ADR-0049, ADR-0088, ADR-0089, ADR-0095). No rule reads the actor, so `reads` holds no answer about one (ADR-0114).

`EventPage.settled` is a **settled cursor**: the last position the reader returned, drawn only from transactions that had finished when its snapshot was taken, so a later commit can never sort before it (ADR-0089). One writer writes one transaction at a time on both backends, so position order is commit order and the cursor is the position (`DESIGN.md` §7). A reader acknowledges exactly that. *(Corrected 2026-10-22: this said the cursor is not a position but a (transaction, position) pair, the design for several writing instances, ADR-0213 decision 4.)*

`TransitionOffer.unevaluated` is what makes the read surface honest about external evaluators: `availability`, `available` and `check` never call one, and each says which guards it therefore did not evaluate (ADR-0048, ADR-0049). A caller that treats an offer as a promise is wrong, and the field is there so it cannot claim it was not told.

## 6. The store

```python

@dataclass(frozen=True)
class LocalNames:
    """A request of a batch's local names (ADR-0238): the name it gives the
    object it creates, the name an earlier request gave the object it acts
    on, in place of its object_id, and the names it gives the objects its
    effect creates, other than its own, a list of one type's or a list for
    each type, in the order made (ADR-0242). An input names such an object
    as {"lid": <name>}, alone or as an element of a set, where it would give
    the object's id; the batch resolves each to the id before the request
    runs, and binds `creates` once its request applies."""
    lid: str | None = None
    object_lid: str | None = None
    creates: Sequence[str] | Mapping[str, Sequence[str]] | None = None


class Store(Protocol):
    """One API. Every operation names an actor, which a write records; no read
    is filtered by it (ADR-0114)."""

    def request(self, req: Request) -> Verdict: ...

    def batch(self, reqs: Sequence[Request], idempotency_key: str | None = None,
              names: Sequence[LocalNames] = ()) -> Sequence[Verdict]:
        """Applied whole or not at all, in one transaction (ADR-0228): on a
        refusal the verdicts end at the refused request's, and nothing of
        the batch is applied. Under a key its actor applied it under before,
        its first verdicts, each replaying. `names` holds each request's
        local names by its index, or none (ADR-0238)."""
        ...

    def check_batch(self, reqs: Sequence[Request],
                    names: Sequence[LocalNames] = ()) -> Sequence[Verdict]:
        """What batch would answer on the store as it stands, nothing written
        (ADR-0228 decision 12): the batch run and rolled back whole, keeping
        no event, no number drawn and no attempt row, so it holds the writer
        for as long as the batch would."""
        ...

    def get(self, actor: Actor, id: str, follow: bool = False) -> Object | None: ...

    def query(self, actor: Actor, type: str, filter: str | None = None,
              order: str | Sequence[str] | None = None, cursor: str | None = None,
              fields: Sequence[str] | None = None) -> Page: ...

    def lookup(self, actor: Actor, source: str, value: str) -> Object | None: ...

    def availability(self, actor: Actor, id: str,
                     inputs: Mapping[str, Any] | None = None) -> Sequence[TransitionOffer] | None: ...
    # None where no object has the id, as get's (ADR-0173 decision 12); each offer
    # decided with the inputs given that its transition takes, and the read refused
    # invalid_input for one every transition taking it would refuse (ADR-0296)

    def available(self, actor: Actor, type: str, transition: str,
                  cursor: str | None = None) -> Page: ...

    def check(self, actor: Actor, id_or_type: str, transition: str,
              inputs: Mapping[str, Any],
              occurred_at: datetime | None = None) -> Checked: ...

    def history(self, actor: Actor, id: str, follow: bool = False,
                newest_first: bool = False) -> Iterator[Event | LegacyEntry] | None: ...
    # None where no object has the id, as get's (ADR-0173 decision 12)
    # follow: the whole group supersession joins, every member whose chain ends where
    # this object's does, in position order (ADR-0147)
    # on the wire the iterator is read a page at a time, `limit` events and the cursor of
    # the next, as a query's (`guides/wire.md`, ADR-0192 decision 5)
    # newest_first: the same entries reversed, the latest event first and the legacy
    # entries last (ADR-0243)

    # one entry per position, in the order given: the event the log holds there, or None
    # where it holds none, as `get` gives None for an id no object has (ADR-0151)
    def events(self, actor: Actor, positions: Sequence[int]) -> Sequence[Event | None]: ...

    def exceptions(self, actor: Actor, type: str,
                   cursor: str | None = None) -> Page: ...

    # which of the file hashes given the store still holds anywhere it keeps a value, in the
    # order given: the application deletes the bytes of the rest (ADR-0211 decision 1)
    def referenced(self, actor: Actor, hashes: Sequence[str]) -> Sequence[str]: ...

    def declaration(self, actor: Actor, type: str,
                    version: int | None = None) -> Mapping[str, Any]: ...

    # the tools an agent of the kind is handed, sorted by name (renderers.md §3, ADR-0173 decision 10)
    def tools(self, actor: Actor, actor_kind: str) -> Sequence[Mapping[str, Any]]: ...

    # from the cursor given, else the acknowledged one; refused for a revoked subscription (ADR-0146)
    def pull(self, actor: Actor, subscription: str,
             cursor: str | None = None) -> EventPage: ...

    # back as well as forward: moving it back makes the next pull without a cursor read
    # from there again (ADR-0146); "revoked", "unknown" or "invalid_cursor" where it is
    # refused (ADR-0147, ADR-0299)
    def acknowledge(self, actor: Actor, subscription: str,
                    cursor: str) -> str | None: ...

    def metric(self, actor: Actor, name: str,
               bind: Mapping[str, Any] | None = None,
               keep: Sequence[str] | None = None,     # dimensions to group by; the declared
                                                      # ones if None (ADR-0299)
               over: timedelta | None = None,
               filter: str | None = None,
               cursor: str | None = None) -> MetricPage: ...   # a cursor given is refused

    def export(self, actor: Actor, source: str,
               cursor: str | None = None) -> ExportPage: ...

    def diagnostics(self, actor: Actor, type: str,
                    window: timedelta) -> Sequence[Diagnostic]: ...

    # one transaction per batch, applying the decided disposition file by class (ADR-0146)
    def import_batch(self, actor: Actor, batch: "ImportBatch",
                     disposition: "DispositionFile",
                     dry_run: bool = False) -> "ImportReport": ...

    def maintain(self, actor: Actor, task: "MaintenanceTask") -> int: ...   # rows it moved or removed

    def publish(self, actor: Actor, change: str,
                expected_version: int | None,         # required unless dry_run (ADR-0101)
                dry_run: bool = False) -> "PublishResult": ...
```

`PublishReport` is defined in [`publish-and-import.md`](publish-and-import.md) §2, which owns it: publishing is where its shape is decided and one shape should have one home.

Twenty operations: the seventeen of §10, the write path of §6, and the operational calls that are not object operations, `acknowledge` and `publish`. `import_batch` and `maintain` are the only other ways anything writes the database (ADR-0100). The checker holds this list against §10 rather than trusting it.

- `get` of a proposal carries, among its attributes, `last_verdict`: the verdict, clause and remedy of the latest approval its request refused, and when, read from that approval's attempt row and absent until one is refused; it is computed on read and never stored, since the refusal records no event on the proposal (ADR-0044, ADR-0157).
- `metric` returns a `MetricPage`, and `diagnostics` a short fixed list, each computed over every row its source and filter select (ADR-0114); the list's kinds, in ADR-0160's order, each rows in descending measure and then by subject, a row with no measure last. ADR-0303 decision 1 names each kind's dimensions. `top_refusal`, `would_be_refusal` and `top_flag` group their attempts by them, and `longest_wait` measures a wait as `.duration` does.
- `import_batch` writes a port through the built-in assertion, and only into a type declared `mirror` and the observations and labels on a mirror's objects; it never rewrites a personal value an erasure removed, redacts the legacy entries and intervals it attaches to an erased object as the erasure would have, and marks every event it writes `imported` (ADR-0100, ADR-0101). It applies its disposition file by class, the only way it admits, and a batch it cannot place is refused whole, written as nothing, its report's `refusal` naming the first object and why; it names no object it wrote, so a caller finds one by `lookup` with the source `legacy` and the legacy key qualified by its family's root type (ADR-0154). Its event opens each current interval at the time `entered` gives, so a stay is not split at the port; a refresh does the same for what changed since the last import; and no legacy interval may overlap a silent span, as `publish-and-import.md` §4 bounds one (ADR-0106). A legacy interval pages in the export by the cursor of the import event that wrote its object. `maintain` refuses a prune inside the store's attempt or idempotency retention, changes no governed state or history, and is never needed for correctness (ADR-0100, ADR-0101, ADR-0103). The idempotency retention must cover the longest period over which any caller repeats a key, a scheduler's periodic sweep and an at-least-once reader's re-delivery included, since a repeat after the prune is a new request.
- A draft's `evidence` is a list of `EvidenceRef`s (§5), each the arguments of the read it names: `{metric, bind?, keep?, over?, filter?}`, or `{diagnostics, over}` with the window as `over`; `submit` and `refresh` keep each read's page as it answered, rows, flags, `complete` and as-of time, or its refusal (ADR-0097, ADR-0159).
- `available`'s page names, on each object's item, the guards it did not evaluate for that object (ADR-0048, ADR-0159).
- `export` pages an attempt source by its writing transaction's settled cursor, and an interval source by the cursor of the event that last opened or closed each row, so a closing re-emits the row and a reader keeps the latest per object, dimension and entry (ADR-0100); a correction that marks a row re-emits it too, by its own position (ADR-0159); and `<Type>.attempt_counts` pages by UTC day, a day's counts exported once the day is over and never changing after, the cursor the last day exported (ADR-0160).
- `export` takes a source — `log`, `<Type>.intervals`, `<Type>.transitions`, `<Type>.attempts`, `<Type>.attempt_counts`, `<Type>.labels`, or an observation kind — and returns JSON lines of the corresponding shape above, with every personal value omitted, so the permanent refusal counts and the labels can leave the store after a prune (ADR-0094, ADR-0106).
- `pull` and `acknowledge` take a subscription's id; who may use one is the upper layer's (ADR-0114). The core posts nothing: a relay that posts to an endpoint is an upper-layer application pulling as its own actor (ADR-0105). The cursor `"0"` is the log's start: a `pull` given it reads every event its filter selects, and acknowledging it replays the log (ADR-0299). Each refuses `invalid_cursor` a cursor below it, past the settled cursor, or in a gap a restore skipped (ADR-0203 decision 3, ADR-0207 decision 5). A cursor that does not parse is a fault, as §2 treats a call the type system should have caught, answered `400` on the wire (ADR-0299).
- `get` and `query` evaluate a derived attribute that reads other objects over every object it reads (ADR-0114). `query` accepts a time-dependent derived attribute the publish report lists as queryable, and filters on the stored operand it compares against `now` (ADR-0048).
- `history`, `pull` and `export` return the `reads` and `consulted` of an event or an attempt whole, and a refusal's `Unsatisfied.consulted` gives its requester the value it was decided on (ADR-0114).
- A `Subscription` is requested like any type: `subscribe` takes `target_type`, and optionally `target_family`, `transitions`, `changes_state_only`, `lagging_after` and `dead_after`, the names `DESIGN.md` §7 gives its filter and thresholds; its acknowledged cursor starts at its own creation's position, so it starts with nothing old, not even its own `subscribe` event; and `get` of one carries `lag`, `lagging` and `dead`, derived (settled building the core's subscriptions, 2026-10-06). A page of `pull` holds at most `limit` events, 1 to 1000, 100 where none is asked, and ends at 8 MiB as at its limit (ADR-0179, ADR-0196). A page that ended so says `more`, and its settled cursor is its last event's; any other page's is the log's, past the events the filter skipped (ADR-0299).
- `query`'s `fields` may name `entered_at(<tracked member>)`, the entry time of the object's current interval of that member, as its `order` may; a page carries the fields asked for and no order-key value or gaps of its own (ADR-0161).
- `query` refuses as a value, in its page's `refused`, a type the store does not know, a filter that does not parse, an order key it does not take (ADR-0127, ADR-0194, ADR-0289), and a field the type does not have, as `metric` and `pull` refuse (settled building the core's query, 2026-10-06).
- A `Page` of objects ascends by object id unless `query` names an `order`, a key or a list of keys, each an attribute holding one value, `created_at`, `entered_at(<tracked member>)` or `state`, by its place in its type's declared states and on a family only where its types declare the same states in the same order, ascending unless marked `desc`, with the id breaking ties and an absent value last (ADR-0194 decision 7, ADR-0289; *corrected 2026-11-21: this said each key was an indexed attribute, which ADR-0194 decision 7 amended*); a `MetricPage` ascends by the dimensions kept, in the order `keep` names them, or by the declared dimensions in their declared order when `keep` is none, a time bucket in time order and an absent value last, states and enumeration members in declaration order, `actor_kind`'s kinds as human, agent, service, unknown, a state or member the installed version no longer declares, which history from before a publish holds, after those it does, by name (D536), strings by code point, transition names, clauses, verdicts and remedies among them, numbers, amounts, durations, timestamps and dates by value, `false` before `true`, and objects by id (ADR-0127, ADR-0147, ADR-0299). States of two types, or members of two enumerations, at one place are ordered by the type's or the enumeration's name, and a string among enumeration members, as an erasure's `.reason`, comes before them. A `MetricPage`'s flags come group by group, the declared groups so ordered by the declared dimensions, each group's flags as declared, and a row's `gaps` ascend by code point (ADR-0299).
- `metric` aggregates every row its source selects, after narrowing them by `filter`, which is how an upper layer scopes a read to what its user may see (PRD C2, M2, T5, ADR-0114). A `filter` on a combined metric is refused, since it has no rows to narrow; the reader reads each input with its own filter and combines them (ADR-0146). A read keeping no dimension returns one row, over no rows the value its expression has there, as a guard's read gives one value; and a bare `name` names the metric of the one module declaring it, `<Type>.<metric>` a type's own or standard one (settled building the core's read, 2026-10-05). A `keep` left out keeps the declared dimensions, never the implicit `version` and `actor_kind`, which a read keeps by naming them (ADR-0299). A `keep` or `bind` naming a dimension the metric does not have is refused `unknown_dimension`, a combined metric having only the dimensions it names (`declaration-syntax.md` §6.9). An `over` is whole seconds, and one with a fraction of a second is a fault, never rounded. A page holds every group, so its `cursor` is none, a cursor given is refused, and its flags and `history_complete` cover the whole read (ADR-0299).
- `declaration(type, version)` returns, with the rule set, the version's `source_ref` and `source_digest`, where its source came from and the digest the repository's side checks it by, neither for version 0 (ADR-0135); a `DeclarationChange`'s own are read by `get`. On the wire they sit beside the type's declaration and its enumerations with `version`, the version read, the installed one where none is named, both null for version 0, and a version the store never held is refused as missing (settled building it, 2026-10-08).
- `declaration(type)` marks every metric dimension whose value names an actor, so an upper layer can put reads that keep one, bind it or filter on the value it reads behind its own door, since each gives a person's figure (PRD T7, ADR-0114, D451). The marks are `person_dimensions`, as a publish report's are: each `<Type>.<metric>.<dimension>`, the metric named as `metric` names it, one the type declares or a standard one, an assignment metric with its reference, in ascending order. Which dimension names an actor is `declaration-syntax.md` §6.9's; a combined metric's dimensions are its inputs', marked there, and binding one is binding a person, refused `personal` without the opt-in (`DESIGN.md` §5.12, ADR-0299).
- `declaration(type)` gives each input a `create`'s `rest: inputs` derives among its transition's `inputs`, as the target declares it, with `derived_from` naming the target, as `Custody.record`, so a form or a tool may show them as one group; the `create` stays as written (ADR-0271 decision 2, settled building it, 2026-11-12). A set the target need not be given has `default: "{}"`, and an input a target derived from another is marked with that target, the step's own (ADR-0275).
- `declaration(type)` gives each list a `create`'s `each` takes among its transition's `inputs`, by `entries`, each field the inputs of the target the step does not name described as an input is, `limit`, `default`, the text `"[]"` as a derived set's is `"{}"`, and `derived_from` naming the target, as `Line.add`, and no `type` or `reference`; its `enumerations` list those its entries' fields read (ADR-0290 decision 5).
- Creating a store is not an operation of this protocol. It installs version 0 and the store's operator, named by the identity the creation is given, and the first `publish` or `import_batch` names that operator as its actor (ADR-0126).
- `publish` takes the id of a `DeclarationChange` (ADR-0085, ADR-0097): with `dry_run` it produces the impact report `submit` and `refresh` attach, and without it it requests the change's `publish` transition, which is the approval and installs the version. `expected_version` is the version of the change the approver read, required unless `dry_run`, and a change that has moved since, by a `refresh`, is refused as `stale`. A `publish` with neither is a fault, as §2 treats a call the type system should have caught, answered `400` on the wire. A `request` of the change's `publish` or `supersede` transition is refused `not_requestable`, naming `publish`, so this operation stays the one route to an approval (ADR-0196 decision 7, ADR-0299). The result carries the verdict — `Satisfied`, `Stale`, or `Unsatisfied` naming `current`, `fatal`, `impact_unchanged` or `decision_unresolved` (ADR-0147) — beside the report (ADR-0097, ADR-0101). Who may approve, and that the approver is not the drafter, are the upper layer's; the change records both (ADR-0114).

Three of them are worth reading twice.

**`check` is advice, not a reservation.** It simulates the same sequence internally, takes no locks and has no effect, so the answer can be stale before the caller acts on it. It also costs what the request would cost: simulating a cascade over five hundred parts evaluates five hundred guards. It returns a `Checked`: the verdict, and the external guards it did not evaluate, since `availability`, `available` and `check` call no evaluator (ADR-0054, ADR-0077). It does compute internal metrics.

**`available` answers for every requestable transition.** It reads the objects in the states the transition is taken from, a family's objects of every state, and evaluates each one's guards, a chunk at a time to the page (ADR-0048, ADR-0179). This query is how all time-driven work in the system finds its objects, so its cost is that of the objects in those states. *(Corrected 2026-10-22: this said `available` requires the transition to be sweepable, its guards decomposing into an indexable prefilter plus a residual, and refuses one that is not; nothing in the core checks sweepability.)*

**`batch` is N transactions, not one.** There is no atomic batch; atomic multi-object semantics are declared cascades. The verdicts come back in request order and any of them may differ from what a single-request caller would have seen, because the requests are independent.

## 7. What is an exception

Everything in §4 is a value. These are the five things that raise, and the list is closed so that a second binding cannot differ on it.

| Raised | When |
|---|---|
| `DeclarationError` | the installed declaration will not load. A store is created at declaration version 0, holding the built-ins, so there is always one installed (ADR-0105) |
| `StorageUnavailable` | the database is unreachable, or a transaction failed for a reason that is neither a serialisation conflict nor, on SQLite, a busy timeout. Both of those are retried and then become `stale`, which is a verdict (ADR-0090). A read an operation makes as it goes that fails, a row that does not decode among the reasons, is this too, and never a construct not run, so a caller retries it as it would the database's (ADR-0164) |
| `SchemaMismatch` | the installed declaration and the tables disagree, which means a publish did not complete |
| `EngineMismatch` | the store records a different engine release from this core's: an upgrade has run, or is due, and this copy of the service must be replaced. Every request reads the release in its transaction, so no two releases serve one store at once (ADR-0110); on the wire, a `503` with `engine_mismatch`, and a copy started on a store an earlier release made serves only `upgrade` (ADR-0177) |
| `KeyReused` | this actor applied the idempotency key before, to a different request. A retry is the same request, so a different body under a used key is a defect in the caller's key generation, and neither replaying the other request's result nor applying this one under its key would be honest (ADR-0077) |

Note what is not there. An unknown object id is `NotFound`, a transition the type does not declare is `UnknownTransition`, and a malformed input is `InvalidInput` (ADR-0122). Those are answers about the request that the caller must handle, so they are values. `KeyReused` is a fault, and it is also recorded in the attempt log, with the remedy `self_serviceable` (ADR-0105), since it is a mistake a caller makes (ADR-0083). *(Corrected 2026-09-28, D466: this section listed `UnknownTransition` among the exceptions, as the first draft had it, after ADR-0122 made it a verdict, and gave a malformed input as `Unsatisfied`.)*

## 8. Decided since the first draft

Each followed from a decision the record already carried, or from what the design made unavoidable.

- **Streaming stays as it is:** an iterator for `history`, a page for everything else. History is the only unbounded result, and a cursor is what a caller can hold across a request boundary while an iterator is not.
- **The declaration is loaded from the store**, not from a file. `publish` writes it to `of_declaration` and a starting process reads the installed version, which keeps a recorded event's declaration version resolvable and makes a process that disagrees with the store impossible rather than unlikely. The flow descriptions stay in version control as the input to a publish (ADR-0131), and a change is to record the source reference it was drafted from, which is still to be designed (`TODO.md`).
- **The exception list is closed** at the five of §7.
- **The core is synchronous** (ADR-0091). The asynchronous question this section once left open is settled: a synchronous core with the engine's HTTP service as its asynchronous layer (ADR-0132), and the connection source injected, which is what the harness's racer, not built, needs to interleave requests at statement boundaries (`adversarial-harness.md` §4).
- **Cursors are opaque strings.** A settled cursor encodes a position on both backends, their writers serial (ADR-0213 decision 4), and a caller never parses it (ADR-0089). *(Corrected 2026-10-22: this said it encodes a (transaction, position) pair on PostgreSQL.)*
