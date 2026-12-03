# ADR-0296: An offer is decided with the inputs its client gives

- **Status:** **Decided** by the author 2026-12-03 ("go with your recommendations"), as recommended 2026-12-01 for issue #124 at the author's word ("review open issues and let's discuss how to address them"): decision 1, its direction, and decision 2, where it departs from the issue's text by deciding the object's own transitions too, with decision 4's refusal of the read for a value no transition takes, each put with a recommendation. Decisions 3 and 5 to 7 follow from ADR-0152, ADR-0176 and ADR-0240, accepted in advance under the author's direction of 2026-09-28 as confident recommendations. A specialist look on personal data ran on this record before building. What it found open is settled under the same direction: decision 3 tells a simulated refusal as `check` tells it, decision 2 names a refusal's inputs and reads `record` offers, decision 4 refuses the read only for a value every transition taking it would refuse, since one name may be declared two ways, and decision 7 lists the read's new refusal.
- **Date:** 2026-12-03
- **Refines:** ADR-0152 decision 2 (what reads an input waits for it): what reads only inputs given is decided; ADR-0240 decision 2 (a creation offered on an object, decided with the bound input given)
- **Relates to:** PRD F3; ADR-0114 (ObjectFlow records who acted and never evaluates it); ADR-0176 decision 2 (an offer simulated for who asks); ADR-0206 decision 3 (a uniqueness over a personal member names no holder without the opt-in); ADR-0220 (an input judged personal as its transition declares it); ADR-0224 (a refusal names the inputs its rule reads); issue #124, and issue #54, which ADR-0240 answered

## Context

Issue #124, filed 2026-11-30 at 0.33.1, reported that `availability(id)` offers an act to an actor its guard will refuse. A creation offered on an object is decided with only the bound input given, and a guard that reads any other input waits, so the offer is `available_with_input` (ADR-0240 decision 2). Some inputs are never typed by a person: the consumer fills them itself, such as the person making the request. For those, the guard's answer is known when the offer is made, but the engine cannot be told the value.

Restated on the repository's samples: a creation offered on a slot takes the slot and the asker, a person the consumer fills with whoever makes the request, and a `deny` guard refuses an asker who already holds the slot. `availability(slot)` for the slot's holder answers the creation `available_with_input`, and the request is then refused. The object's own transitions meet the same case: an `approve` taking the approver as an input, with a guard refusing the requester, is offered to the requester and refused.

The flow cannot fill such an input itself. Only an effect's value may read `actor`; a condition, an invariant and a default may not, since who may act is decided outside the flow (`flow-format.md` §5, ADR-0114, check 64). So the value is the client's to give, as it gives it to the request.

A screen offering an act decides it with what it already knows. Salesforce lets an action set predefined values beside the record it is placed on, and shows it by visibility rules over the user's profile and the record's data. CMMN decides an act's applicability rule per case (`docs/research/offering-creations-on-a-record.md`, S1, S2 and S6). ObjectFlow's offers already decide what reads only the bound input (ADR-0240) and simulate an actor-dependent offer for who asks (ADR-0176 decision 2).

## Decision

1. **`availability` takes an optional `inputs`**, a mapping from an input's name to its value, written as a request writes it (`wire.md`). Each offer reads the given inputs its transition takes as given.
2. **An offer decides what reads only inputs given**, for the object's own transitions and for each creation offered on it alike, a `record` offer among them, the built-in label's included, since it is a creation offered on its subject (ADR-0240 decision 3). A guard that reads no input but given ones, and the bound one for a creation, is decided as the offer decides a guard that reads no input (ADR-0152 decisions 1 to 4, ADR-0240 decision 2): a failing `deny` guard makes the offer `unavailable` with its verdict, a failing `warn` guard is a flag, an `audit` guard is not listed, and one that would ask an evaluator is listed in `unevaluated`. A refusal so decided names the given inputs its guard reads, as a request's does (ADR-0224). A guard reading an input not given still waits.
3. **An offer with every required input given or bound, and no guard waiting, is `available`.** Where it is `actor_dependent` and asks no evaluator, it is simulated whole for who asks with the given inputs, as ADR-0176 decision 2 simulates the rest. A refusal the simulation meets is told as `check` tells it: without `reads_personal`, a uniqueness or `identity_taken` over a personal member names no holder (ADR-0206 decision 3). This holds for every simulated offer, given inputs or none.
4. **A value every transition taking it would refuse refuses the whole read `invalid_input`**, naming the input and its reason as a request's refusal does (`errors.md`, *Input reasons*): a wrong type, a malformed value, a wrong currency or media type, an object that does not exist or is of another type, a value past its range. A transition that declares the name and would refuse a value another accepts reads it as not given, its guards reading it waiting. A name a transition does not take is passed over for that offer, and a name no offer takes is passed over. A value given for a creation's bound input is passed over for that creation, which binds the object.
5. **The gate on personal values is unchanged.** `availability` is refused without `reads_personal` where a guard deciding an offer reads a personal member, and an input it reads is judged as its own transition declares it (ADR-0220), a given one included.
6. **`available`, the page of objects a transition is open on, takes no inputs**, until a case needs it.
7. **The offers' shape is unchanged, and the read gains one refusal.** `availability`'s request adds `inputs`, and `library-api.md`'s `availability` an optional `inputs`. Each offer is as before. The read may now be refused `invalid_input` (decision 4), a read refusal of its own in `errors.md`. Adding to what `/v1` takes makes the release carrying it a minor (ADR-0180 decision 6, ADR-0214).

```diff
 | `availability` | `actor`, `id` | an offer per transition, or `null` |
+| `availability` | `actor`, `id`, `inputs` (optional) | an offer per transition, decided with the inputs given, or `null` |
```

## Alternatives rejected

- **The consumer restating the guard** to hide the offer. The copy drifts when the flow changes, the case ADR-0240 closed for issue #54.
- **`check` of the creation with the bound input and the client's inputs.** It answers `invalid_input` for the other missing inputs before any guard (ADR-0240, *Alternatives rejected*). Filling them with made-up values to reach the guards is a workaround, and `check` answers one transition where a screen reads them all.
- **The flow reading the actor, in a guard or in an input's default.** It is refused by check 64: who may act is decided outside the flow (ADR-0114).
- **Inputs given to the creations offered on the object alone**, as the issue's text asks. The object's own transitions meet the same case, and one rule for both is one rule to keep.
- **A flow declaring an input its consumer always fills.** The engine would still not know its value, and a client's concern would be declared in every flow.
- **A value one transition would refuse refusing the whole read.** Where two transitions declare one name differently, a reference to one type and to another, no value could be given at all.
- **A value no transition takes refusing that offer alone**, `unavailable` with the `invalid_input` it would meet, while the rest are decided. A client's fault would be hidden in a list of offers a screen may not read whole.
- **The read deciding the offer with an input left out**, as today. An act is shown that will be refused for the very actor looking at it.

## Consequences

- **The docs:** `wire.md` (`availability`'s body), `errors.md` (the read's `invalid_input`), `library-api.md` (`availability`), `DESIGN.md`'s `availability(id)` row, `integrate.md` where it reads offers, the flow-format card, `CHANGELOG.md`.
- **The code:** the core's `reads.rs`, its offers' told inputs among them, and the service's `availability`, whose simulation tells a refusal as `check` does; the reference runner's offers in `flowrun.py`; and the Studio's sandbox. They are held to answer alike by the backends-agree tests and the core's tests on SQLite and PostgreSQL, a uniqueness over a personal member refused in a simulation without the opt-in among them.
- **A client learns no more than `check` tells it**, once a simulated refusal is told as `check` tells it (decision 3): `check` already simulates a request with any inputs the client gives, through the same gate on personal values.
- **A gap the look found and this record does not close:** a guard binding a metric's dimension that names a person to an input is not counted by the gate, which `check` shares today (`TODO.md`).
