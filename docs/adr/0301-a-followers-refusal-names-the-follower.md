# ADR-0301: A follower's refusal names the follower

- **Status:** **Decided** 2026-12-11 by the author, as recommended the same day for 0.35.0 ("go ahead and start the session, /loop until you complete the above fixes and anything you find along the way and get 0.35.0 released").
- **Date:** 2026-12-11
- **Refines:** ADR-0292 decisions 2 and 10 (a follower's refusal is its own verdict, which adds no field on the wire)
- **Relates to:** ADR-0299 decision 5 and D737, which decided the same of a cascaded part; ADR-0122 decision 35 (`call refused`); ADR-0295 decision 2 (`<Type>.<reference>_followed`)

## Context

A follower that refuses refuses the request it follows. ADR-0292 decision 2 gave the follower's own verdict, "naming it", as a cascaded part's was then given. The verdict named the follower's type alone: a slot's `cancel` refused by one hold's guard among several answered `unsatisfied`, `clause` `Hold.not_blocked`, `objects` `[]`, so its requester could not tell which hold to act on (`TODO.md`, found 2026-11-21 on the 0.32.0 candidate). One in a state its transition is not taken from answered `unavailable` with that follower's state, as if the slot were in it.

ADR-0299 decision 5 has a part a cascade drives refuse with `call refused`, which names the part. A follow is driven as a cascade is (ADR-0292 decision 2), and since D737 was built the two differ.

## Decision

1. **A follower that refuses gives `call refused`**, as a refused call, creation or part does: its step `follow <Type>.<reference>.<transition>`, its object the follower, and its verdict the follower's own, the clause qualified by the follower's type and the remedy its own.
2. **A refusal of the follow itself is not a follower's.** Too many followers (`over-limit`), a live follower no clause selects (`<Type>.<reference>_followed`) and a clause's input left with no value (`value_in_range`) refuse the transition followed, as they did.
3. **An example names a follower's guard as a called guard's is named**, by `call_refused`. Both checkers refuse one expecting it as `unsatisfied`, at step 3.

## Alternatives rejected

- **The refusing object named in `objects`**, which `TODO.md` recommended when it was found. `objects` names what a failing clause's references evaluate to, and an `unavailable` has none, so a follower refusing by its state would still go unnamed.
- **The follower's own verdict kept.** One refused request then reads in two forms, by whether a whole's end or a follower's reference drove the transition refused.

## Consequences

- An interface change. A client reading a follower's verdict reads it inside `call_refused`, and an example expecting one fails its check until it expects `call_refused`.
- An `unsatisfied` verdict's clause names another type only as `<Type>.<reference>_followed`.
- **The docs:** `flow-format.md` §4.3 and §11.4, `DESIGN.md` §5.5, `library-api.md` and the errors guide.
