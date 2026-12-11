# ADR-0299: What the third cold reading left open, answered

- **Status:** Decisions 1 to 4 and 6 **decided** 2026-12-10 under the author's direction that a confident recommendation be accepted (ADR-0127's status), the author having asked the same day for D516 fixed for the next release ("fix D516 for the next release") and chosen to write every answer and fix every defect the answers find ("Answers + all defects"). Decision 5 **decided by the author** 2026-12-10, each question as recommended ("go with your recommendations"), D715's, put the same day in its register entry, among them as its fifteenth.
- **Date:** 2026-12-10
- **Refines:** ADR-0148 decision 3 (its open questions answered); ADR-0154 decision 5 (C14's first two cases); ADR-0175 decision 2 (stated in the homes that still said otherwise); ADR-0147 decisions 2, 7 and 12 (a proposal's dates, erasure, metrics)
- **Refined by:** ADR-0300 — decision 5's fifteenth: which versions' calls a proposal is read by, and what a target that cannot be read gives
- **Relates to:** `design/cold-reading-3-review.md` §5; D516; D713 to D729; D731 to D744; every home of ADR-0148 decision 1

## Context

ADR-0148 decision 3 left the third cold reading's findings, other than its contradictions, as open questions, each answered when a builder reaches it, the Rust core being the builder. ADR-0154 decision 5 answered the import's twelve and part of a thirteenth. The core has since been built through release 0.34.0, and the other 92 were never recorded as answered (D516).

On 2026-12-10 each of the 92 was read against today's homes, the decision records and the core's code, one reader per area of the review, and every answer below was checked against the code before it was written into its home. Twenty were already answered by a home or a decision, 61 were settled by what the core does while no home said so, one a later decision removed, and ten neither settled, four of them about steps that are not built. About fifteen passages of the homes still stated a rule a later accepted decision replaced: `DESIGN.md` §6 consulted evaluators before the transaction, where ADR-0175 decision 2 has a request learn its calls by attempting. And seventeen places were found where the core, the reference runner or a checker does not do what an accepted text says, three of them letting a personal value be read or kept (D713 to D729).

## Decision

1. **Each answer is written into its rule's home, citing this record, and the passages still stating a replaced rule are corrected there.** Where the core settles a question and no accepted text says otherwise, the home states what the core does. Where the core does not do what an accepted text says, the text stands and the core is fixed (decision 4). The review's areas are A (§1), B (§2), C (§3) and D (§4).

2. **The answers.**
   - **A, recording, correcting and dating a request:**
     - A3, A4: a request learns its evaluator calls by attempting (ADR-0175 decision 2), its arguments those the attempt resolves over the state produced so far; a request refused before a guard asks nothing, and a function no attempt reaches needs no stub (`DESIGN.md` §5.5, §6; `declaration-syntax.md` §6.2). An endpoint reports no as-of time, so a verdict is recorded as of the request's `now` and `fresh` never refuses it.
     - A6: a request fixes `now` as each attempt takes the writer, never earlier than the store's last, and its checks, as-of times and attempt row read that instant (`DESIGN.md` §6).
     - A7: the idempotency digest holds the occurred time as sent, absent when absent (`library-api.md` §3, already stated).
     - A8: an attempt row keeps an occurred time only where the request gave one, `at` dating the rest (`DESIGN.md` §6).
     - A9, A10: every transition a request takes checks its state and the tracked values its inputs write with its generated guards, before its own; a tracked value an effect computes is checked once the effect, cascades and followers have run, against the value the transition found (`declaration-syntax.md` §4.2).
     - A12: an external correction's new state span opens at the occurred time and carries no `.corrected_by`, which marks only rows it changed (already stated, §6.4).
     - A14, recorded rows: a merge of two recorded rows keeps the earlier, extended, with its entry, actor and version (§6.4). Legacy rows are decision 5's.
     - A16: `.corrected_by` is the last correction in log order (§6.4, §6.9).
     - A17, A18, A20: a recording or correction an effect makes, and a backdated creation's `.created_at` and `recorded_from`, take the request's occurred time (§4.2, §6.8; `storage-schema.md` §2, already stated).
     - A21: an example's `occurred_at` is the occurred time the request's events record, a correction's observation's own being named under `values`; a refusal names no occurred time (`flow-format.md` §11.4).
     - A25: filing refuses an occurred time past its transition's bound, or one given for a transition with none, as `occurred_within`; a proposal filed with none is dated when approved (`DESIGN.md` §9).
     - A27: each part of a setup chain adds its evaluator map before its own steps, a later part overriding an earlier (`flow-format.md` §11.3).
   - **B, erasure, proposals, delivery, the API's shapes and the model:**
     - B3, B4: filing refuses in a request's order, `not proposable` in `not requestable`'s place (ADR-0173), and every input fault step 4 refuses, the `<attribute>_provided` guards waiting for approval; its `expected_version` is checked and not kept; a refused filing is one attempt row of the proposed transition (`DESIGN.md` §9).
     - B5: at approval, `occurred_within` measures the held time from the filing under the declaration then in force; the executed request records the proposer's `context`, the approval's event and a refused approval's row the approver's (§9).
     - B6: a proposal's creation transition is `propose`; `last_verdict` is absent once the prune has removed every row it reads (§9).
     - B7: an expired proposal counts as pending for an erasure's invalidation as for a publish's; an example's `propose` takes no expiry (`DESIGN.md` §9, `flow-format.md` §11.3).
     - B9, B16: an erasure takes its effect, cascades and follows, then its observations' `forget`, collection by collection in declaration order, each in ascending id order, then each group member in ascending id order, each taking its own the same way; a `redact` event is caused by the event of the erasure that redacted the value, follows it and precedes its effect's, and an object the request has already erased gets none (`DESIGN.md` §8).
     - B10: `not_erased` is decided from the inputs given and the steps that assign or add, whatever they compute (already stated, §8).
     - B12, B13: an erasure's admission is recorded at the request's first event, the object it fails on taking no event of its own; erasing again records none for an invariant whose admission still stands (§8).
     - B14, B15: the erasures of a group's types declare the same inputs, every declared input compared by name, type and optionality and none by its default, whatever chain or family joins them; a machine's erasure is its binder's, so a binder declaring another declares two (`flow-format.md` §4.10, §4.19; check 60).
     - B17: an erasure empties each pending proposal on the erased object and redacts from each decided on it the inputs personal to its transition (ADR-0200 decision 2); a proposal on another object loses the inputs flowing into the erased object's personal attributes, and is invalidated if pending (`DESIGN.md` §8).
     - B18, attributes: an erasure reaches a value whose attribute is personal under the installed version or was under the version that wrote it; a publish's redaction reaches erased objects' rows and past events, a forgotten observation's among them (§8). Inputs are decision 5's.
     - B19, case 2: a successor already superseded in the same request is refused, a transition's new state being written before its effect (`flow-format.md` §4.19, already stated). Case 1 is decision 5's.
     - B20: `history` with `follow` puts every member's legacy entries first, member by member in ascending id order, each by ordinal (`DESIGN.md` §10).
     - B21, C41, C42: an upgrade is refused before its first step where a version the store records does not load with the new release; its `upgrade` event changes nothing, has no cause and carries the context `upgrade:<release>`; step 3 is not built, so an upgrade records no version and supersedes no change (`storage-schema.md` §12). When step 3 is built, each change it supersedes takes `supersede` caused by the `upgrade` event, its version records the operator as `published_by` and no `change_id`, and the check runs a publish's over the installed flows under the new built-ins, examples included (PRD F11).
     - B22: a request of a change's `publish` or `supersede` is refused `not_requestable`, naming `publish` (ADR-0196 decision 7); a `publish` with neither `dry_run` nor `expected_version` is a fault (`library-api.md` §6).
     - B23, B24, B25: `subscribe` refuses a threshold not positive, or a `dead_after` before its `lagging_after`; the cursor `"0"` is the log's start; a cursor below it, past the settled cursor or in a restore's gap is `invalid_cursor`; a page holds at most `limit` events and 8 MiB, a full page handing back its last event's position and any other the settled cursor; a subscription's own `subscribe` event is not delivered (`DESIGN.md` §7, `library-api.md` §5, §6).
     - B27, B28: a reference in an aggregate's collection names its object, one inside its `where` or body names none, and an `if` names only what its taken branch reads; each failing invariant's conflicting objects exclude the object it fails on, the refusal naming their union (`DESIGN.md` §5.5, `flow-format.md` §4.12).
     - B30: `CallRefused.step` is `call <target>.<transition>`, `create <Type>.<transition>` or `group erasure`; `OverLimit.loop` is `the loop over <collection>`, `each <list>`, `the cascade on <end>` or `the follow on <Type>.<reference>` (`library-api.md` §4).
     - B31, B32: an inherited invariant keeps its name, a refusal naming it under the failing object's type; an admission of `<Type>.<invariant>` covers that type's family, as a migration's `admit` does; inherited invariants come after the type's own and those its attributes generate, the farthest base's first (`flow-format.md` §4.13, §4.14, §4.16; `DESIGN.md` §5.5).
     - B33, B34: an external identifier is unique across every type holding one of its source, a duplicate failing `<attribute>_unique`; an identifier is minted once the creation's inputs are written and before its effect's first step, so its scope is a required input or has a default (`flow-format.md` §3, §4.12, §4.15; check 44).
     - B35: a loop runs strings, identities and kinds of actor by code point, numbers and amounts by value, times by time, `false` before `true`, enumeration members as declared, files as given and objects by id (`flow-format.md` §4.8).
     - B41, B42: the engine takes `invalidate` and `supersede`, a request of either refused `not requestable`; an approval's `cascaded` lists neither the proposal's `approve` nor the target's own transition (`DESIGN.md` §9; `flow-format.md` §11.4, already stated).
   - **C, publishing, the import, the harness and an engine upgrade:**
     - C4: an object's offers are compared in its state before the publish under the installed version, and in the state the mappings leave under the new one, a gain and a loss each keyed per transition (`publish-and-import.md` §1).
     - C5, C7: observations violating a kind's new invariant are a notice, as are the objects a removed state's or member's mapping moves (§2). An unused `admit` is decision 5's.
     - C6: a required attribute, new or made required, is fatal only on objects the mappings leave lacking it, a default, a set and a counter excepted (§1, §2; check 23).
     - C8: `accepted` is nothing fatal and the change's `admit` covering every decision (§2).
     - C9: a refused `publish` is an attempt, being the change's `publish` transition; a refused import batch names its refusal in its report (`adversarial-harness.md` §1).
     - C11: a backfill reads `declaration_version` as the object held it before the publish, the version of its latest event (`flow-format.md` §4.16).
     - C12: a backfill is keyed by a type, never an observation kind (§4.16).
     - C13: a part is stranded as every mapping leaves it, its own included (`publish-and-import.md` §3).
     - C14, C15, C16: a publish discharges an admission its backfill cures or its version relaxes, on the object's migration event (already stated, D531); every migration event, an admission's or a discharge's alike, takes one ascending id order, the redactions and then the supersessions after them; a backfill writes a member only where it changes its value (§1).
     - C17, the object's record: a backfill skips what the version under publish marks personal on an erased object, and the publish's redaction clears the attribute in the row, the object's own earlier events and its intervals (§1). Callers' and caused events are decision 5's.
     - C21: no backend compiles an invariant, so no publish adds or drops a constraint (`storage-schema.md` §8). When compilation is built, an invariant compiles at a publish where its type is no mirror and no admission of it stands once the publish's admissions are recorded.
     - C25, C26, C27, C30: a silent span runs from its start up to its end, excluded; legacy intervals that overlap each other or the current interval are refused (already stated); a refresh's intermediate values travel as `legacy_intervals`, unmarked `legacy`, an erased object's personal ones redacted, and one is held where an interval has its entry and its value as sent or redacted; a refresh reads no `created_at`, `created_by_kind` or `silent_spans`; a field moves to an object anywhere in the batch (`publish-and-import.md` §4, `library-api.md` §5).
     - C45: an offer is classed as the `availability` query lists it (§1).
     - C46: removed by ADR-0230 decision 4, a backfill running once on a store.
   - **D, metrics and time in a state:**
     - D1: a read judges broadcasting against the dimensions it keeps (`declaration-syntax.md` §6.9).
     - D2: a combined metric has `version` and `actor_kind` only where its `by` names them, and a read keeping one it lacks is refused `unknown_dimension`; a read keeps the declared dimensions by default (§6.9, §6.11; `library-api.md` §6).
     - D3: `over last`, and a reader's `over`, window a combined metric each of whose inputs they window, at any depth (§6.9; check 56).
     - D7: a hop is a reference followed, the final member read and a dataset row's `.object` or an observation's or label's `.subject` being none (§6.9, already stated; `flow-format.md` §4.9).
     - D8: one rule marks a dimension naming an actor, in §6.9, which the other homes cite: an object of an actor type or its `.id`, a tracked reference's value, an `.actor_id`, or an `identity` reached through single references from the row's object; a combined metric's dimensions are its inputs', so binding one takes the opt-in.
     - D10: `sum`, `min` and `max` over a collection are unknown where a selected element's body is (§8.2).
     - D11: the engine reads its clock truncated to the whole second, a time or `over` with a fraction is a fault, and a guard's metric reads the store as the request found it, its window ending at the request's `now` (§6.9; `DESIGN.md` §5.5, §6; `library-api.md` §6).
     - D12: a comparison reads a finer literal exactly; only a sum or difference refuses one (§8.1).
     - D13: a window keeps a piece of zero or no duration whose start lies in it, such a piece having its span's entry as `.piece_start` and no `.piece_end` (§6.9).
     - D16: a refused call's attempt row names the call's clause without its type (`DESIGN.md` §6).
     - D17, D18, D19: a metric page holds every group, so its cursor is none; transition names, clauses, verdicts and remedies order by code point, numbers and times by value, states or members of two types or enumerations by their type's or enumeration's name; a scenario's metric table is compared as a set (`library-api.md` §6, `metric-scenarios.md`).
     - D22: scenario §39's D06 completed 165 days after it opened (`metric-scenarios.md`).

3. **The defects the answers found are register entries**, the core, the runner or a checker fixed to the text:
   - D713: a combined metric's person-naming dimension bound without `reads_personal`.
   - D714: a refresh of an erased object writing its personal values back, in its event and its intervals.
   - D715: an erasure not reaching a proposal on another object whose inputs flow into the erased object's personal attributes.
   - D716: a backfill reading `declaration_version` as the version under publish.
   - D717: `get` not reporting an expired proposal `expired`, and `availability` offering its `approve`.
   - D718: the printed `Proposal` declaration without `propose`, and `invalidate` printed requestable.
   - D719: the standard `transition_counts`, `refusals`, `flags_raised` and `refusal_rate` without `version`.
   - D720: both checkers counting a dimension's final member as a hop.
   - D721: an actor's `.id`, and an identity reached from a dataset row's object or a label's subject, left unmarked.
   - D722: an example calling a function with no stub reported not run, where it fails.
   - D723: a clearable input given null on an erased object's personal attribute refused `not_erased`.
   - D724: the reference runner marking an erasure's event as an override where no admission was recorded.
   - D725: check 60 comparing erasures only along each `supersede` step.
   - D726: a `may_admit` of a base's invariant passing the checker and admitting nothing.
   - D727: check 44 accepting a scope an effect assigns, which the mint before the effect cannot read.
   - D728: the reference runner setting no `loop` on a loop's or a cascade's over-limit.
   - D729: a metric page ordering states of two types, or members of two enumerations, by when their groups were read.

4. **No home states what the core does where it contradicts an accepted text.** Each such answer above states the accepted rule, and its defect stays open until the code does.

5. **Decided by the author**, each as recommended, with the reason that decided it:
   1. **A5, check 61.** Recommended: narrow check 61 to a metric's arguments, stated as the general rule and enforced in all its forms. Reason: under ADR-0175 an evaluator call is asked with the arguments its attempt resolves, so "could never agree before the transaction" no longer holds for evaluators, while a metric argument the request wrote still leaves a guard not run. Both checkers enforce one of check 61's three forms today.
   2. **A11, a backdated correction.** Recommended: a correction's listed attributes are not values it changes for `occurred_within`, since it relabels their interval and opens none. Reason: written by an input it is refused, written by an effect it applies, and one correction must not differ by how it is written.
   3. **A14, a correction back to a legacy value.** Recommended: a relabelled interval never merges with a legacy one, which stays as imported. Reason: legacy intervals are read-only imported history (`DESIGN.md` §7, PRD N5); the cost is one more interval counted by `handoffs` (PRD M6).
   4. **A23, `id` in an example's `values`.** Recommended: refuse `id` there at step 3. Reason: an id is opaque (ADR-0226), and the alias already names the object.
   5. **B18, a newly personal input.** Recommended: a publish that newly marks an input personal redacts it in already erased objects' past events, as it does an attribute. Reason: otherwise it stays until an erasure nobody is prompted to request (PRD D8).
   6. **B19, a mirror's superseding state.** Recommended: refuse it at step 3. Reason: the import names no successor, so its objects would be superseded by nothing, which an assertion and a mapping into such a state are refused for already. Flips if legacy merges must port as supersession.
   7. **B29, a cascaded part's refusal.** Recommended: a part a cascade drives that refuses gives `call refused`, naming the cascade as its step, the part as its object and the part's verdict. Reason: no field names the part today, and `CallRefused` already carries step, object and verdict for every other caused refusal. An interface change: examples expecting the part's own verdict move.
   8. **B36, a name bound twice.** Recommended: refuse a name an effect binds while an earlier binding of it is in scope (step 3). Reason: the core shadows silently, so `supersede: n` names the second object.
   9. **C7, an unused `admit`.** Recommended: a notice, `admit_unused:<Type>.<invariant>`, except where the installed version's migration holds it unchanged. Reason: `declaration-syntax.md` §6.6 promises a report and nothing gives one.
   10. **C10, a standing admission.** Recommended: it covers its invariant only while the expression is unchanged, compared parsed; a changed one is a decision again. Reason: an admission records a person's judgement of one rule, and ADR-0229 decision 4 already treats a same-named rule as another rule. Reverses the core, which covers by name.
   11. **C17, a publish's redaction of callers' events.** Recommended: it also redacts the attribute's values that callers' and caused events carry, as an erasure under the new marking would. Reason: what an erasure reaches should not depend on when the marking came.
   12. **C38, harness row 4 at a cutover.** Recommended: exempt a part the import wrote so while its type was a mirror, until a request writes the whole or the part, and read "alive" as "not in a final state". Reason: the import ports such pairs on purpose (`publish-and-import.md` §4, PRD N5).
   13. **D14, `.held` on a backdated span.** Recommended: only a span an import opened reads `.held` from the interval index at its entry; every other, a backdated one included, at its transition's position. Reason: what the core does, and a position is unambiguous. Flips if a backdated span should be attributed by its occurred time (UC-18).
   14. **D15, which version's categories.** Recommended: `.completes` and the closed stretch read each state's category under the installed version, a state it no longer declares counting as open. Reason: metrics are computed on read (`DESIGN.md` §5.12), and §39 of the scenarios already accepts that a version changes what a metric counts. The core does this and the reference runner fixes `.completes` when recorded, so one of them changes either way.
   15. **D715, an erasure reaching a proposal on another object.** Recommended: find, from the declarations alone, the transitions whose effect passes an input into a personal attribute of the erased object's type, read only the proposals of those transitions, and for each evaluate its call's target over the proposal's object and inputs, redacting the inputs that reach the erased object and invalidating the proposal if pending. Reason: it reaches exactly B17's reading (b), and reads no proposal where no declaration can flow so, as in every module today, since reaching such a proposal otherwise costs a read the audit's cost B10 removed. The alternatives were redacting such inputs from every proposal of those transitions whatever its call names, which strips another person's values, and recording the case among `DESIGN.md` §8's known limits, leaving the value held.

6. **The places where the core, the reference runner, a checker or the harness does not do what decision 5 decided are register entries**, each fixed to its answer as decision 4 has it, with D715:
   - D731: check 61 counting an evaluator's argument, and a metric's only where a caller binds it (A5).
   - D732: a correction whose listed attribute an input writes held to `occurred_within` (A11).
   - D733: a correction back to a legacy interval's value merging with it (A14).
   - D734: an example's `values` naming `id` (A23).
   - D735: a publish newly marking an input personal redacting nothing (B18).
   - D736: a mirror declaring a superseding state (B19).
   - D737: a cascaded part's refusal giving the part's own verdict (B29).
   - D738: an effect binding a name an earlier binding in scope holds (B36).
   - D739: an unused `admit` not reported (C7).
   - D740: a standing admission covering a changed invariant (C10).
   - D741: a publish's redaction leaving the attribute's values in callers' and caused events (C17).
   - D742: the harness checking no part alive under a whole in a terminal state, its row 4, which its text says it checks (C38).
   - D743: the reference runner fixing `.completes` when an event is recorded (D15).
   - D744: the reference runner's refresh recording no value its event's `.held` reads, which D14's answer reads (D14).

## Alternatives rejected

- **Writing the core's behaviour where it contradicts an accepted text**, which would reverse decisions no one reviewed; each such case is a defect instead.
- **Recording the answers and leaving the defects for later**, which the author declined.
- **A further round of reading**, which ADR-0148 rejected for the counts that did not fall.
- **For the answers**, the readings the review lists beside each, among them: for A10, checking a computed value at each step that writes it, which refuses a transient write that leaves no interval; for A16, the latest by occurred time, which may tie; for B9, one id order across collections, which neither backend runs; for B12, an event on the object the erasure did not write, which advances its version for nothing it changed; for C6, a refusal whenever the type has objects, which refuses a publish no row would fail; for C11, the installed version for every object, which makes the member one constant in a backfill; for D1, broadcasting judged against the declared dimensions, which hides a group the read keeps; for D10, an absent body skipped, which answers a guard over missing data as if it were whole; for D12, a finer literal rounded, which moves a written threshold.

## Consequences

- D516 is resolved: decision 5's questions were decided on 2026-12-10 and written into their homes.
- The core, the reference runner, the checkers and the harness are fixed to the homes, each defect with a test that fails without its fix (D713 to D730, D731 to D744).
- `cold-reading-3-review.md` §5 names this record as answering its open questions.
