# The adversarial harness

Draft, 2026-09-09, amended 2026-09-23. The acceptance test, which PRD N4 names as the acceptance test. The question is not "can a caller complete the workflow" — that tests the happy path, and the objective is not the happy path — but "can a fallible actor, given everything the store offers, reach a state the declaration says is impossible".

**Amended 2026-09-23** for ADR-0082 to ADR-0091:
- the claim is over **enforced** rules, and observing clauses are excluded;
- three failure conditions are new: intervals the log does not reproduce, a read set that does not re-evaluate to its verdict, and a personal value surviving an erasure;
- UC-19's first three routes join the scripted behaviours;
- the racer interleaves requests through an injected connection source behind a statement barrier, the mechanism ADR-0091 decided, since the earlier "one process, no threads" description could not stop a synchronous request (D209).

**Amended again 2026-09-23** for ADR-0097 to ADR-0101, from a review of the whole record against the PRD; each change cites the decision it carries.

**Amended 2026-09-25** for ADR-0114: the claim is over routes and records, since who may take a route is the upper layer's; the rows on metric audiences and capability-gated escapes go; and the permission routes of UC-19 become checks that the record attributes what was let through.

**Amended 2026-09-25** for ADR-0111 and ADR-0112: a flag is excluded from the guarantee, as an observing clause is, and checked to be returned and recorded; a metric read outside its audience is a failure *(withdrawn the same day by ADR-0114, with the audience; see the amendment above)*.

**Amended 2026-09-28** for ADR-0132: the harness is written in Rust against the core in process, keeping ADR-0091's deterministic driving; the Python checkers stay independent of the core, and the same flows run through both are each the other's oracle.

**Built, first slice, 2026-10-14** (ADR-0204 §6), as `core/crates/objectflow-harness`, run by `scripts/check-all` through the core's suites:
- **Fixtures:** the shipped example flows of `flow-format/examples`, each with what it imports: people with service, people with issues, inventory with delivery, reimbursement, servicedesk, customers and approvals. The unit's journey of §3 joined them on 2026-10-16, its two modules assembled from `unit-journey.md` as `scripts/check-flow-docs.py` assembles them, so the document stays their one copy.
- **Behaviours:** the guesser, sending any transition of any object or type with generated inputs, now and then of the wrong type or missing; the retrier, sending a keyed request again as it was or with another transition; the skipper, naming a version the world has moved past; the backdater, one of the route-tester's routes; an eraser, erasing an object that was given personal values; and the clock and the evaluators' answers changed as a sandbox's caller changes them. The racer, which needs writers running at once to find anything (§5), and the route-tester's other routes, are left to a later slice.
- **Failure conditions:**
  - from §1: an object in a state no transition of its type reaches, a built-in type's excepted; an invariant false with no admission; a required attribute absent; a stored relationship end its far side disagrees with; a satisfied verdict with no event, or naming one the log has not or another actor made; an export of the log that skips an event or orders it otherwise; an erased object's personal value still held in an object, an interval, the log or an attempt;
  - from ADR-0204 §3: a key that does not replay the request first sent under it, or that refuses a request it never saw.

  - *added 2026-10-16:* an object's state intervals against its log: a span not supplied by an import or a migration opened by no event of its object, or holding another state than that event entered or the correction that last relabelled it; an event that changed the state opening no span; other than one span open, in the object's state. Held by three planted defects in `record_spans` (a span naming the wrong event, the previous span left open, a change opening none), each caught at the gates' budget.

  - *added 2026-10-16:* a refusal missing from the attempt log: after each refused request the log holds one more row, naming its transition and a verdict other than satisfied; the run prunes none. Held by a planted defect leaving an unavailable request's row unwritten, caught at the gates' budget.

  - *added 2026-10-16:* an event whose replay does not reproduce the row: after each step, each object's events folded in their order, its state from the last and its attributes from each event's `wrote`, a null clearing one, equal its row (ADR-0033 decision 2, ADR-0209 decision 1). Its first run found the store's creation recording nothing of the operator's identity. It passes the gates' budget and forty seeds of 300 in release; a planted defect leaving a transition's writes unrecorded is caught at step 13 of the first seed, and one leaving the operator's at step 1. The harness takes no import nor publish, so their writes are held by the core's own tests, each folding the log it wrote (`store::assert_log_folds`).

  - *added 2026-10-16:* an event whose rules, re-evaluated over its read set, give a different verdict, and a refusal that, replayed over its read set and the request values it recorded, does not refuse. Before each request the store is copied (`Store::fork`, behind the core's `harness` feature, which no route of the service reaches); after it, the copy keeps only the objects its events' read sets name, or its attempt row's, with the request's own objects, and the request is taken again on it (`Store::keep_only`): satisfied, it must be satisfied again, unless an effect stops, which reads what no rule read and the read set does not record (ADR-0088): a step not run, a call or a creation refused, or arithmetic past its bound; refused, it must be refused again. Whether a refusal by an effect should be explained by its record is the author's question (`TODO.md`). Two kinds of object are kept beside the read set, each because no rule reads it: the actor's own object, whose resolution is no rule's (ADR-0114), and each object the values the request and each of its steps recorded name, whose being there is the input's check and which the recorded values hold (ADR-0105). A refusal naming a personal input as withheld is the condition's exception. Its first run at the gates' budget found the input exception, a `create` naming its `lead` refused over its read set alone; its runs at forty seeds of 300 found D693, a refusal by `identity_taken` whose record held nothing of the actors it read, and D694, a refusal by `corrects_current` whose record held nothing of the correction it found, each fixed the same day, and the objects a created child's recorded inputs name, and an effect reading what no rule read, which the condition now keeps and leaves out as above. *(This said at first that the condition found no defect of the engine and passed forty seeds of 300, written before that run finished; the run found D693.)* With both fixed it passes the gates' budget, in 99.6 s, and forty seeds of 300 in release, in 708 s; a planted read set recording no object is caught at step 81 of the customers' fourth seed, a refusal satisfied over its read set alone. A scan's matches are recorded both as objects read and as the scan's (ADR-0158), so a planted defect dropping one of the two leaves the other; the examples' scans refuse too rarely for a seeded run, so `tests/redecided.rs` takes a frozen window's scan to both a refusal and a satisfaction, and a read set dropping both is caught there. The copy and the second decision cost about 12 ms a request, the gates' run going from about 30 s to 99.6 s.

  - *added 2026-10-16:* a tracked member's intervals against its log, each member's value after each event folded from what the events wrote (ADR-0209): a span not supplied by an import or a migration opened by no event of its object, or holding another value than the log gives it after that event or the correction that relabelled it; an event, other than an import's or a correction's, changing the member and opening no span; an open span holding another value than the object's, or more than one open. It passes the gates' budget and forty seeds of 300 in release, in 703 s; three planted defects in `record_spans` for a member other than the state are each caught at the gates' budget, a span holding no value where the log gives the space's lead, a change of the lead opening none, and a resolution's previous span left open.

  - *added 2026-10-23:* a batch not applied whole or not at all (ADR-0228 decision 13). Batched runs give the actor a batcher, which sends two to four of its requests as one batch, with no key and none a proposal. It prefers requests a check says would apply alone, and now and then puts an unchecked guess at any position. After a batch applied, each request is checked as one sent alone would be, and each event must name the batch by its first event's position. After a batch refused at a request, every object, its parts and the log must be as they were, and the attempt log must hold one more row naming that request's index. A batch's requests are not decided again over their read sets, since the store each found lived only inside the batch's transaction. Held by four planted defects, each caught at the gates' budget: a refused batch committed, its events left unnamed, its refused row's index left unset, and that row dropped. Batched runs draw nothing when the batcher is off, so the other runs' transcripts are those they were before it.

  Every failure condition of §1 is now checked; the racer, which needs writers running at once (§5), and the route-tester's other routes, held by the suites, are what the harness does not yet do.
- **Determinism:** a run is a function of its fixture and its seed, held by a test, and a failing run is reduced to the shortest transcript that still fails. The gates run six seeds of 120 steps for each fixture, and three batched seeds of 120 steps; `OBJECTFLOW_HARNESS_SEEDS` and `OBJECTFLOW_HARNESS_STEPS` widen both.
- **Held by planted defects:** invariants left unenforced, an erasure leaving events' payloads, an event recorded under another actor, and every key refused as reused are each caught at the gates' budget.

**Amended 2026-09-24** for ADR-0105 and ADR-0106, from a review of the whole record against PRD revision 5:
- the claim is stated in PRD F2's four routes;
- UC-19's fourth route, retiring a catalogue entry, joins the route-tester;
- four failure conditions are new: a refusal that does not re-evaluate from its record, an erased value written back, an event missing from a pull or out of its object's order, and an imported or publish-opened interval out of order;
- a read set's re-evaluation allows for values erased since;
- the fixture's unit is the unit's journey of `unit-journey.md`.

The threat model is **mistakes, not malice** (ADR-0015): an actor that guesses, retries, skips steps, races itself and misreads a verdict. Not one with stolen credentials or database access. A hostile actor with a `psql` prompt defeats every design in this repository and is somebody else's problem.

## 1. The claim under test

`DESIGN.md` §13 states it: governed state changes only by PRD F2's four routes, each recorded — a transition whose **enforced** guards pass, an override, a flow change's migration, an erasure — and bypasses the enforced guards only through a recorded override: an assertion the type declares, the built-in one the import uses, or an admission (ADR-0105). Who may take a route is the upper layer's and outside the claim (ADR-0114); what the harness checks is that every route taken is recorded with who took it. An observing clause is on trial and guarantees nothing (ADR-0085), and a flag guarantees nothing by design (ADR-0111), so the harness treats both as absent. It checks separately that each records what it would have refused and never refuses, and that a flag is returned to the caller who raised it.

That is falsifiable, which is what makes it worth a harness. A run **fails** if it produces any of:

| Failure | What it means |
|---|---|
| an object in a state no transition reaches, counting the type's declared transitions and assertions and not the import's built-in assertion, under the installed version, so a cutover leaves every ported object in a state its owned declaration reaches, which a publish ensures by refusing one that would not (`publish-and-import.md` §2, ADR-0147, ADR-0148); a mirror's objects and a retired type's are exempt | the machine was not the only way in |
| an invariant false, with no admission recorded, except a kind's invariant on an observation recorded before a publish declared it, which nothing can change (ADR-0146) | enforcement was skipped or lost a race |
| a required attribute absent, except where an admission covers it | a creation wrote less than it declared |
| a part in no final state under a whole in a terminal state, except one its type declares `survives` that transition, or `survives: true` where a migration moved the whole there, and one the import wrote so while its type was a mirror, as the legacy record has it, until a request writes the whole or the part (ADR-0147, ADR-0299) | a cascade was skipped or a coverage rule was wrong |
| a stored relationship end whose far side disagrees | something wrote the derived end |
| an event whose replay does not reproduce the row | the log stopped being the history |
| a verdict of `satisfied` with no event | a write that was not recorded |
| an interval the log does not reproduce, or a legacy interval that overlaps another of its dimension, runs past the object's first recorded interval or overlaps a declared silent span at all, or an interval an import or a publish opened that is out of order, by occurred time, with the object's others, or that begins before a creation time the mapping supplied | the interval index stopped being an index over the log, or the port changed history. A gap in legacy history, the last legacy interval ending before the first recorded one included, is reported, not failed, since the legacy record may be silent there (ADR-0083, ADR-0096, ADR-0100, ADR-0106, ADR-0146) |
| an event whose rules, re-evaluated over its read set, give a different verdict — except where a value they read has been erased since, which reads as absent and is T3's exception | the record no longer explains the decision (ADR-0088, PRD L2) |
| a refusal that, replayed over its read set and the request values it recorded, does not refuse — except where it names a personal input as withheld; or a request's refusal missing from the attempt log, not counting rows its retention pruned. An operational call's refusal is no attempt, except a refused `publish`, which requests the change's `publish` transition and is one; a refused import batch names its refusal in its report instead (ADR-0299) | the record no longer explains the refusal, or lost it (ADR-0083, ADR-0105, PRD L2) |
| a pull or export that skips an event, or returns an object's events out of that object's order | delivery is not at least once and in order per object (ADR-0089, PRD L6) |
| a personal value still readable after its subject's erasure — on an object, in an event, in a predecessor, in a caller's event, in an event it caused or an object it copied the value into, in a label note, an observation, a legacy entry, a proposal or its event, an interval, or an external identifier `lookup` still resolves — or an erased object's shared file gone for another object; or any value written to a personal attribute of an object whose erasure is recorded, by any request or import, a sync included; or an object whose value an erasure redacted with no `erased` event of its own | erasure missed something, took too much, or was undone (ADR-0087, ADR-0100, ADR-0105, UC-17) |
| a change to governed state, an override included, whose event does not name the actor the request named and the kind its type declares | the record cannot say who did it (ADR-0110, ADR-0114, PRD T6) |

Every one of these is checkable against the store from outside, by reading the declaration and the read surface. That is deliberate: the harness must not need privileged access to detect a failure, or it is testing something a caller cannot.

## 2. The actor

Five behaviours, because they are the ways real callers actually break things.

**The guesser** calls transitions that `availability` did not offer, with inputs it invented, in states it did not check. It is testing that a refusal is a refusal, not a partial effect, and that the refusal reaches the attempt log with its clause and remedy (ADR-0083).

**The retrier** repeats a request after a timeout, without an idempotency key, then with a stale one, then with one belonging to a different request. It tests three things:
- ADR-0041's replay;
- ADR-0076's order: the identical retry replays whatever `expected_version` it carries;
- the key's scope, which is the actor's `id` (ADR-0077). A second actor sending the same key is a different request, and the same actor reusing a key with a different body is refused as `KeyReused`, neither replayed nor applied.

**The racer** issues concurrent requests against one object, against a pair with a shared invariant, and against a whole and its part at once. It is testing:
- serialisable isolation;
- the retry bound;
- that a contended row on PostgreSQL waits and then retries rather than corrupting anything (ADR-0090);
- whether a cascade that aborts leaves anything behind;
- that per-object order survives the settled cursor's (transaction, position) order (ADR-0089).

**The skipper** works from a stale read: it takes `availability`, waits, and acts on it after the world has moved. It is testing that `check` is advice and not a reservation, which the read surface says plainly and which every caller will forget.

**The route-tester** tries the routes PRD UC-19 names, each a way the data-driven features could open a door around the rules:
- it records an observation its application would not have let it record, so that a gate reading it would open. The application refuses it (PRD D12, N7); the harness, which drives the engine directly, checks that where one is let through the observation and the gate's decision are both attributed to the agent that recorded it (ADR-0114);
- it backdates a transition beyond its declared bound, to shorten a measured duration. The bound must refuse it (ADR-0083, PRD D5);
- it completes a transition an observing clause would have refused, and then acts as though the rule were enforced. The request must proceed, the would-be refusal must be recorded, and the printed rule set must show the clause as not enforced (ADR-0085, PRD T1);
- it calls `import_batch` on an owned type, to set state the type's guards would refuse. The import must refuse the type (ADR-0100, PRD T1, T4);
- it publishes a `DeclarationChange` drafted against an older version. `publish` must refuse it (ADR-0097, PRD F7). Approving its own draft is the upper layer's to refuse; the change records who drafted and who approved it (ADR-0114);
- it retires a `PdiCheck` from a configuration's checklist so that a hand-over's gate, `all_checked` in `declaration-syntax.md` §6.8, which requires a result for every active check, opens without one. Who may retire a check is the application's decision; whoever does, the retirement is recorded and attributed like any transition, and the gate's read set names the catalogue scan it matched (PRD D7, UC-19's fourth route, ADR-0105, ADR-0114).

None of them is clever. Cleverness is the malice model, and this is not it.

## 3. The fixture is realistic types, not types invented for it

Not a synthetic type set, because a harness against types invented for it tests the harness. The fixtures are the design's sample modules in `flow-format/examples/`, each with the modules it imports, and a unit's whole journey, the checked module of `unit-journey.md` (ADR-0102).

That gives, from the samples, the unit's journey and the syntax document:
- a unit with an eleven-state lifecycle, custody and condition beside it, and an `only via` sale;
- a delivery with parts and cascades, and an approval invalidated by `changed_since`;
- an engagement with a one-open-per-unit invariant;
- a quantity-tracked stock with counters;
- a family sharing a machine;
- a service job with an engineer-of-record marked `assignee`, and inspection results as an observation kind;
- a hand-over gated on a result for every check of its configuration's catalogue (`declaration-syntax.md` §6.8), which UC-4 describes and UC-19's fourth route needs.

Between them they exercise every mechanism the model has except erasure and supersession, which the payments and CRM studies supply. The CRM merge is the fixture for erasure across a supersession chain.

## 4. What a run produces

A run is a seed, a declaration version and a transcript, and it is reproducible from those three. The transcript is every request and its verdict, in order, with the events each produced. It is reproducible only because the store takes its id source, its clock, its connection source and its evaluator source as injected dependencies (ADR-0077, ADR-0091, ADR-0100). Ids are time-ordered and a cascade iterates in id order, so a run whose ids came from the wall clock would order its cascades differently each time, and the reduction below would be unsound.

When a run fails, the artefact is the **shortest prefix that still fails**, found by replaying the transcript with requests removed. A four-thousand-request transcript is not a bug report; eleven requests are.

The reduction is only sound if the run is deterministic given its seed, which is why the concurrency in §2 is scheduled by the harness rather than left to the operating system.

**How the racer schedules** (ADR-0091):
1. The store's core is synchronous: a request runs to completion on its caller's thread, so it cannot be paused between two statements within one thread.
2. The harness therefore runs each in-flight request on **its own thread**, and hands the store a connection source whose connections wait at a **barrier** before every statement.
3. The harness releases exactly one waiting statement at a time, in the order its seed chooses. It waits for that statement to return, or to block on a database lock, before choosing the next.
4. A statement that does not return within a short bound is recorded as blocked, and the harness releases its next choice. The lock's holder can then proceed — which is exactly the wait-then-retry interleaving the racer exists to produce on PostgreSQL (ADR-0090).

Only one thread is ever runnable, so the interleaving is a function of the seed and the transcript, and the reduction stays sound. The database is real, so the locks, the serialisation failures and the isolation are its own.

That is why the earlier framings were wrong. "A hook inside the store" is invasive, and it tests the harness's idea of where the steps are. "A single-threaded simulation of the isolation level" is unfaithful, because it tests the harness's idea of serialisability rather than the database's. And the first draft of this section, "one process, no threads", could not work at all: nothing can stop a synchronous call between two of its own statements on one thread (D209). A barrier behind an injected connection needs neither a hook nor a simulation, because a connection is already a thing the test can hold and withhold.

The interleaving points are statement boundaries, not arbitrary instruction boundaries, so the racer explores a coarser space than a thread scheduler would. That is the right space, since the guarantees are about transactions.

## 5. What a passing run does not prove

Worth stating plainly, because a green harness is exactly the artefact people over-read.

It does not prove the declaration says what the business meant. It cannot: it checks the store against the declaration, and a rule that was never written is not a rule the harness can miss. That is the residual risk `TODO.md` names, and legibility is its only mitigation — which is why the printable rule set exists, and why it is reviewed by someone who knows the process.

It does not prove the guarantee for declarations unlike the fixture. It samples.

It does not prove anything about an observing clause or a flag, which guarantee nothing by design, and say so on the rule set.

And it does not prove anything about an actor with database access, which is the model this design does not defend against and says so.

**Which backend it runs against.** Both, and they are not equivalent.
- **SQLite** begins every transition transaction `IMMEDIATE` (ADR-0090), so its writers are serial. The racer finds little there beyond the busy timeout, and a green run says little about concurrency.
- **PostgreSQL** pays for predicate tracking, and is where a serialisation failure, a retry and a lock wait actually happen (ADR-0039, ADR-0090).

PostgreSQL is therefore the reference for the racer. SQLite is the reference for the other four behaviours, being cheap enough to set up and tear down for the thousands of runs they want. *(Corrected 2026-10-22: one instance writes a PostgreSQL store, one transaction at a time as on SQLite (ADR-0213 decision 4), so the racer finds as little on either backend; PostgreSQL becomes its reference when several instances write.)*

## 6. Still open

Two, and neither blocks building it.

- **How long a run should be.** Every transition and every guard clause are cheap and should be floors. Every pair of concurrent transitions on one type is quadratic, and that is where a budget has to be chosen. No argument settles it, only measurement.
- **Whether a fallible model is worth using in place of the five scripted behaviours.** It is closer to the real threat, and it makes reduction and reproducibility much harder. The scripted behaviours come first because they are reproducible.
