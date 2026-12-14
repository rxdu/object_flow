# ADR-0304: A notice names each rule no example sees act

- **Status:** **Decided** 2026-12-14, accepted in advance under the author's direction of 2026-09-28 as a confident recommendation, addressing issue #142 at the author's word ("address the two open issues").
- **Date:** 2026-12-14
- **Relates to:** issue #142; PRD F11; ADR-0131 decision 5 (example coverage is reported, not required); ADR-0173 decision 6 and ADR-0233 (the `coverage` notice, which it stands beside); `flow-format.md` §11.4 (the expectations), §11.5 (what is checked); ADR-0176 decision 1 and ADR-0257 (invariants a marking generates); ADR-0255 (a value's invariant)

## Context

Issue #142, filed 2026-12-12 at 0.33.1, reported that the checker's `coverage` notice names each transition no example takes, and no rule that no example sees act. A `deny` guard every example passes can be deleted, or its expression inverted, and every example still passes, so the examples prove the act and not the rule. The consumer reported that writing an example for each such rule found defects its examples had passed.

PRD F11 has an author claim a flow's behaviour as examples run against its rules. The `coverage` notice already tells an author which transitions no example claims anything of (ADR-0173 decision 6). Nothing tells which rules.

The checker already reads what each expectation names, and checks it against the rules (`flow-format.md` §11.4): an `unsatisfied` refusal names the requested transition's own guard that refuses, bare; `call_refused` names the clause of a call, a creation, a part or a follower it refused, qualified by its type; `invariant_violated` names the invariant, qualified where it is another type's, as one a call breaks is; and `warned` lists the `warn` guards that failed. A draft notice built on that reading was run over the repository's samples before this decision was fixed. It named 44 rules over the repository's twelve examples files, ten of them naming at least one, after leaving out the invariants a marking generates (below). Each one read was a real gap: `service`'s `engineer_active` refuses `reassign` in an example, and nothing refuses `open` by it.

How proven systems do it: a business-rules engine's test runner reports which rules its scenarios fire (Drools' scenario coverage report). Mutation testing, which deletes or inverts each rule and reruns the tests, is the exact check, and costs a run per rule.

## Decision

1. **A notice of its own, `rule_coverage`, names each rule of the examined module that no example of its examples file expects to act**, one notice for each rule, so a reader can keep one with why it stands, such as an invariant no request can reach. The rules are the module's concrete types':
   - each `deny` guard of a transition, which an example sees act where it expects `unsatisfied` naming it on a request of that transition, or `call_refused` naming `<Type>.<condition>` where its request reaches that transition by a call, a creation, a cascade or a follow;
   - each `warn` guard of a transition, which an example sees act where it expects `warned` naming it on a request of that transition, or `<Type>.<condition>` where its request reaches that transition;
   - each invariant a type declares, and each a value gives an attribute holding it, which an example sees act where it expects `invariant_violated` naming it, bare or qualified, or `call_refused` naming it qualified.
2. **A guard is a condition on one transition**, so one used by two transitions is two rules, each to be seen act on its own. A qualified name counts for each transition of that type the request reaches with the guard, and for each such transition of the type where the request reaches a call whose target cannot be known, as `flow-format.md` §11.4 reads a reached state.
3. **The notice reads what the examples name, as `coverage` does, and runs nothing.** An example starting at the version before counts nothing, and the notice names such examples, as ADR-0233 has `coverage` do. It is reported and never required, so a first draft publishes (ADR-0131 decision 5).
4. **It leaves out what no expectation can name, or the module does not write as a rule**: an `audit` guard, whose would-be refusal no expectation names; a generated guard, such as `<attribute>_provided`; and an invariant a marking generates, `taken_by`'s `<transition>_taken_by` and `not_blank`'s `<attribute>_not_blank`, which the engine declares from the marking rather than the module writing it; `taken_by`'s are watched by the `agent_open` and `taken_by_dropped` notices.

## Alternatives rejected

- **A part of the `coverage` notice.** `coverage` is one notice for each module and part, a list of transitions. A rule kept as one notice with its reason needs one notice for each rule, and a code of its own lets a reader keep the transitions' notice apart.
- **One rule for each condition, seen where any transition it guards is seen refusing.** Deleting the guard from another transition passes every example: `engineer_active` above is that case.
- **Mutation testing in the checker.** Exact, but a run of every example for each rule, at every check. It is a stronger check than a notice, which a repository can run on its own.
- **Counting `taken_by`'s and `not_blank`'s invariants.** Every transition naming `taken_by` would add one, and in `reimbursement` they were 32 of 46 notices, burying the rules the module writes.

## Consequences

- Both checkers report `rule_coverage`: `check-flows.py` and the core's `check/examples.rs`. The oracle compares it, and a plant of each rule and each way of seeing it holds it.
- `flow-format.md` step 3's notices grow to twenty-four, and §11.5 says what the notice reads. `core-checker.md` C4 lists it.
- The samples keep their 44 notices. Writing an example for each is left as a follow-up in `TODO.md`, since coverage is not required.
