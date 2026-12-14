# The declaration syntax

> **No longer a written form (ADR-0116, 2026-09-26).** Flows are written in the flow description format, [`flow-format.md`](flow-format.md). This document remains the definition of the declaration model, every construct, what it means and what each publish check refuses; its notation is the internal form a flow description is converted to and the checks read, and the reference for any construct the format cannot yet express (`flow-format.md` Appendix B). Its examples stay in this notation (ADR-0121), and every construct has had a form in the flow description format since 2026-09-26 (`flow-format.md` Appendix B).

Status: **the definition of the declaration model, awaiting author review** (`TODO.md`). The core's checker runs the sixty-four checks of §10 (`check/mod.rs`), and `scripts/check-syntax-doc.py` holds this text, partially enforcing 36 of them. Its last design iteration was 26 (2026-09-25), and 84 commits have amended it since, to 2026-10-21 (`git log`). *(Corrected 2026-10-22: this line said "draft, iteration 26 (2026-09-25)".)* The iterations, which ADRs cite by number: Iteration 26 carries ADR-0114: a declaration never says who may do anything. The `capability` vocabulary, `actor.has`, `provides` and `requires capability`, `visible when` on a type or a metric, `recorded by`, `labels by`, `requests by` and the module's `visible` line are withdrawn; check 63 is withdrawn and checks 7, 14, 19, 29, 33, 35, 54 and 55 lose their clauses on them; check 64 refuses `actor` anywhere but an outcome value. Iteration 25 (2026-09-25) carries ADR-0111 to ADR-0113, from checking the design against the first consumer's PRD as a case study: a guard clause may be marked `flag`, which check 57 now covers; a metric may declare who reads it with `visible when`, a module may set it for a metric it does not declare, splits by person need the eighth built-in capability, `OF_PERSON_METRICS`, and check 63 holds an audience to the actor; the standard metric `flags_raised`; and a norm observed in history is held as data, which needs no new form. Iteration 24 (2026-09-25) carries ADR-0110: an actor's kind is declared on the `identity` attribute that names it, `actor human`, `actor agent` or `actor service`, with check 62, and the example gains an `Agent` type. Iteration 23 (2026-09-24) carries ADR-0109: the publish report lists each creation that lands past its lifecycle's first state, with what it skips, and check 19 resolves a bare state compared with the object's own. Iteration 22 carries ADR-0105 and ADR-0106, from a review of the whole record against PRD revision 5: a seventh built-in capability, `OF_SUBSCRIBE`; the `admit` mapping and the checked migration; `.overrides`; an assertion's reason as an enum; derivations over their own object's flow data; a metric that reads no personal value; `.open` and `.completes` read from the current state; nearest-rank percentiles, ISO weeks and an `avg` that keeps its type; the version and actor-kind dimensions on every metric; and the generated guard `not_erased`. Iteration 21 (2026-09-24) carries ADR-0103, from an audit of the first consumer's production code: `requests by`, `length`, `format` placeholders, the quotient of like quantities, where an unknown filter selects nothing, and a closed state needing no exit. Iteration 20 (2026-09-23). Iteration 20 carries ADR-0097 to ADR-0100: the built-in capabilities, `as <collection>`, request-supplied occurred time with its `occurred_within` clause, `clear` on an optional reference, `backfill` and `removed member`, combined metrics, per-object flow collections, `count(distinct …)`, and the standard metrics as declarations (§6.11). A review of those repairs found what they left, and ADR-0101 closed it in the same iteration: the import writes only mirrors, a mirror may declare `erase`, migrations never reach an observation, and the standard metrics exclude the import's events, clip finished spans and are checked as a block instantiated for `ServiceJob`. Iteration 19 (2026-09-23) added the constructs of ADR-0082 to ADR-0087 and ADR-0092, the decisions of ADR-0095 that spelling them required, and eight checks, with the checker extended to parse them and a fixture for each new check. Iteration 18 was the author's rulings on the open questions. **Ready for author review.** The definition of the ObjectFlow model, of which the readable rule set, the agent tool schemas, the API and the publish-time checks are all projections ([`../DESIGN.md`](../DESIGN.md) §3, §10); since ADR-0116 a flow is written in the flow description format, and this notation is the internal form it converts to.


Two goals shape every choice, and where they conflict the second wins.

1. **The common case should cost nothing to write and nothing to read.**
2. **Everything the design promises to check must be decidable from the text.** §10 lists the checks.

## Iterations

Twenty-six drafts, eighteen review rounds and one coherence pass: engineers building real systems in it, and audits against the model. Each round is summarised by what it changed, because most changes were reversals of the round before.

| # | What it changed |
|---|---|
| 2 | Machines optional; a write may not leave the object being transitioned; references unified; guards named; twelve constructs the model needed and iteration 1 could not express |
| 3 | Reversed two of those. The unlisted authority marking had deleted the guarantee `only via` exists to make, and the implicit machine existed in the runtime but not the file |
| 4 | A machine says what it requires of a binder; `tracking` explicit again; deletion cascades name a transition and a bound; `default` became sugar rather than an ungated write |
| 5 | Reversed the runtime-maintained inverse, which was a second write path; dropped the unlisted authority marking for good; forbade a default on an optional input |
| 6 | Scalar arithmetic so a line total types; evaluator calls usable in a guard; `requires part` and `requires capability`; a binder may declare its own transitions |
| 7 | Rewrote the checker after it was found to verify none of iteration 6's fixes; added the grammar the document relied on and could not write |
| 8 | Made coverage fixture-derived, so it cannot be claimed without being demonstrated; fixed the capability indirection its own machine bypassed |
| 9 | Eight parser bugs, two of which made the tool unusable on any model with a numbered state; joined the delivery and unit examples so the cascades are real |
| 10 | A wrapped transition head parsed with an empty body, so every body check silently passed; `only via` did not resolve machine-supplied parents; the reserved-word rule the document had abandoned was still enforced |
| 11 | Two reviews, both blocking, both finding the same shape of defect: a term used only by the check list. Eleven of them were defined; the line-continuation rule was replaced by indentation after seven of this document's own lines broke it; `accepts` was pinned to the head it had always been written in; three-valued evaluation was stated, having been the trap a first-time user actually fell into; enum literals, `.state` and `.category` acquired the syntax five guards already assumed |
| 12 | Defects the previous repair introduced. A part with an abstract owner could be declared, given cascades and never created, because one check forbade what three others enabled. Decimal accumulation could not publish, since every addition widened the result past its target. The new indentation rule mis-parsed two of this document's own lines, the new unknown rule was illustrated with the enum syntax the same iteration had just required, and three stored ends carried a marking the same iteration had just said they never carry |
| 13 | A payments ledger, the first domain reviewed that is high-volume and short-lived. The pattern §3.2 recommends for a part serving two wholes was rejected by the checker in both spellings, so prose and tool were drifting in opposite directions on one construct. Uniqueness over two attributes could not be written at all: a type-scan matched the object against itself, and the clause that repaired it was not a symmetric shape. `money` had no scale or rounding. The negative of an external verdict, which the document prescribes for a decline, did not type |
| 14 | Three reviewers re-read their own findings; two returned non-blocking. The remaining defects were all one shape, and the audit named it: a rule changed in the body with its check left alone, four times across three iterations. Check 52 now fails a publish when a normative statement in §1 to §9 cites no check, which is the first check on the document rather than on a declaration |
| 15 | Two of three reviewers non-blocking. The swap test of iteration 14 was under-specified: read literally it rejected the two shapes it claimed to accept, because swapping a comparison also reverses its operands. It now names the four normalisations and is a decision procedure. Check 52's own detector recognised seven phrasings and missed seventeen normative statements in this document; a reviewer ran the check against the four defects it was built for and found it catches one, so the claim that it would have caught them is retracted here rather than softened |
| 16 | All three reviewers non-blocking. Check 52's proximity window gave a live false pass, so citation is now scoped to the sentence, which found four more. A check widened to satisfy a citation came out forbidding more than its rule did — the rule-and-check divergence class arriving inside the repair for it, and invisible to check 52 in both directions, since a wrong citation and an overreaching check both pass a presence test. A binder's own `create` now replaces the machine's, without which the document's own remedy for a required part could not be spelled |
| 17 | The creation-replacement rule of iteration 16 broke its own motivating example: replacing a creation orphans the state it reached, which is what an initial state is, so the type the rule was written to make expressible would not publish. Reachability after a replacement is reported rather than failed. Two of the four checks replacement touches had been updated with it and two had not |
| 18 | The author ruled on all thirteen open questions (ADR-0065 to ADR-0072), which added a third tracking mode, arguments on a cascade clause, a comparable type on a reverse reference and both state spellings. Re-expressing the five older case studies then found that `DESIGN.md` had promised since the repair that a value could be cleared deliberately, and the language had no spelling for it; `clear` is ADR-0073 |
| 19 | The data-driven engine (ADR-0082 to ADR-0086, ADR-0092), checked against the PRD. Seven constructs — the observation kind with `unit` and `occurred within`, the label, the `metric` form with flags, the `observe` marking, the `backdatable` marking, the `assignee` marking with its `actor` identity, and the metric reference in a guard — and checks 54 to 61. Spelling them decided six things the ADRs had left to the syntax, recorded as ADR-0095 rather than only here. An independent review of the PRD coverage then found eighteen defects in three passes (ADR-0096), and this iteration carries their repairs: a generated `forget` on every observation kind, corrections bound to their subject, `closed` as a built-in category, the members `.held`, `.created_at` and `.created_by_kind`, metrics that say whether they are complete for their reader, and the smallest flow that publishes, checked like any example. The checker learned the `observation` and `metric` forms before the examples were written, so the examples are checked from the first draft, and each new check was then shown to catch a mutation of the examples as well as its fixture |
| 20 | A review of the whole record against the PRD by five readers, one per slice, found that several PRD needs could be named in prose and not written in the language: the standard metrics, a refusal rate, handoffs per job, a distinct count, a set-valued dimension, the removal of an assignee, a new required attribute on live objects, a removed enum member. Each now has a form, and the standard metrics are declarations checked like the examples (ADR-0097 to ADR-0100) |
| 21 | An audit of the first consumer's production code, and the unit's whole journey written from it (`unit-journey.md`), read against the PRD (ADR-0103). The language gained `requests by <kind> require version, key`, `length` on a string, `format` placeholders with an optional segment, and the quotient of two like quantities; an unknown filter selects nothing in a metric or an outcome loop and keeps a guard closed; check 15 exempts a closed state. The first draft also withheld who acted from readers, which verification found stricter than production and damaging to the assignment metrics, and it was withdrawn |
| 22 | PRD revision 5 made the requirements agree with each other, and five readers then checked the whole record against it (ADR-0105, ADR-0106). A migration is its own route, checked against the invariants, and a publish admits a violation only by an `admit` that is an override; an assertion's reason is an enum, so overrides count per reason; a derivation may count its own object's handoffs; a metric reads no personal value, so erasure changes no count; work is open by its current state and completes each time it closes; percentiles are nearest-rank on both backends. Six examples declared `tracking serial` for things that are records |
| 23 | Deciding D345's question (ADR-0109): a condition every object in a state must meet is an invariant over that state, and the publish report lists what each creation past its lifecycle's first state skips, computed by the checker and verified where a document quotes it. Writing the journey's invariants found that nothing recorded a unit's manufacturer serial or photos after creation (D379), and a planted mistake found that check 19 ignored a bare state compared with the object's own (D380); and, as decisions of their own, a rename that changes its attribute's type or optionality, a mapping into a superseding state, an `admit` naming an observation kind's invariant or one invariant twice, and, over the live objects, a mapping into a final state that would strand a part, a part not in a final state whose end declares no `survives: true`. A dropped attribute and an added one of its type, and an attribute whose type changed, are notices, `migration`, as a possible rename and a drop and an add (ADR-0147) |
| 24 | The author's decision to deploy the engine as an internal service, leave authentication and the mapping of roles to capabilities to upper layers, and declare each actor's kind with its type (ADR-0110). The `actor` marking names a kind, check 62 enforces it, and the example's agents become their own type |
| 25 | The first consumer's PRD, read as a case study, asked for three things the language could not say: a rule everyone sees and nobody is stopped by, a figure only some may read, and a condition against what is normal for the work. The first two are the `flag` marking and a metric's audience (ADR-0111, ADR-0112), with check 57 widened and check 63 new, each shown to catch a mutation of the examples. The third needed no form: a metric may not be read by a condition (check 56), so the norm is held as data and refreshed from the metric by a recorded transition (ADR-0113) |
| 26 | The author decided that ObjectFlow records who acted and never evaluates it (ADR-0114). Every construct that said who may do or see something was withdrawn, and every example lost its permission clauses. One rule survived in another form: one approval per person became an invariant over the recorded approver, since an outcome may still write who acted. Check 64 caught that example before it was rewritten, and a mutation putting the assignee rule back into a guard |

## 1. Shape of a file

A file is a module, extension `.of`. Declarations may appear in any order; forward references are fine. `#` begins a comment.

```text
module inventory
use   commerce.{Customer}

category   inbound, live, closed

enum      RetirementReason version 1 { FAILED, DAMAGED, OBSOLETE, LOST }
sequence  unit_serial version 1
evaluator ledger version 1 { … }
machine   UnitLifecycle version 2 { … }
type      Robot version 3 { … }
observation InspectionResult version 1 on ServiceJob { … }
metric    open_jobs version 1 { … }
```

Ten top-level forms: `module`, `use`, `category`, `enum`, `sequence`, `evaluator`, `machine`, `type`, `observation` (§6.8) and `metric` (§6.9). **None of them says who may do anything.** Who may request a transition, record an observation, label an object or read what, is decided by upper-layer applications, and a condition never reads the actor (check 64, ADR-0114). The `capability` vocabulary, the module rule `requests by <kind> require …` of ADR-0103 and the module line `visible <metric> when …` of ADR-0112 were withdrawn with it.

**What publishing takes** is a module together with the closure of its `use` imports, and every check in §10 runs over that closure. Every top-level declaration is importable; `use` names what a module depends on so that the closure is computable from the text rather than from a directory listing. Categories are **one vocabulary across the closure**, not per module, because a category that meant different things in two modules would make every shared machine's family-wide guards unsafe. A module does not re-export what it imports: a `use` names each name from the module that declares it (check 50, ADR-0122 decision 13).

**`category` declares a vocabulary.** A category is otherwise a bare identifier a typo turns into silence: a mistyped category is a family-wide guard that never matches.

**`closed` is the one category with a meaning of its own**, and every vocabulary has it whether or not a module declares it: work is **open** while its current state is neither `closed` nor terminal, and **completes** on every transition from an open state into one, so reopened work is open again and completes again (ADR-0106). Work completes whatever the outcome — delivered, cancelled or archived — and every standard metric that counts completions carries the state entered, so a reader separates the outcomes by keeping it (ADR-0128). The standard metrics of `DESIGN.md` §5.12 and §5.13 read it — work in progress, the oldest open work, cycle time — and an observation kind's `RECORDED` state is `closed` (§6.8). A terminal state counts as finished whatever its category, so no lifecycle leaves work open forever by accident (ADR-0096).

**The built-ins.** The built-in types, among them `Operator`, whose one object creating the store names so that its first request has an actor (ADR-0126), the `label` kind, the `closed` category and the standard metrics of §6.11 are **declaration version 0**, which a store is created with, and each later version records the built-in module it was published with, so an engine release changes them in a store only through a publish (DESIGN.md §5.9, ADR-0105). There are no built-in capabilities (ADR-0114).

**Versions.** The seven declarations that rules depend on carry one: `enum`, `sequence`, `evaluator`, `machine`, `type`, `observation` and `metric`. A `module`, a `use` and the `category` vocabulary do not, having no content a recorded object could be interpreted against. An object and an event record the **declaration version** of the publish in force, which fixes the version of every type at that instant (DESIGN.md §5.9); advancing a machine, enum, sequence, evaluator, metric or base type requires advancing every type, observation kind and metric that depends on it, which publishing enforces (check 22). Otherwise a recorded version would not identify the rules that applied. A flow description carries no version numbers: publishing computes them from what changed, so this rule binds only the internal form (ADR-0131 decision 2). The engine records none, the declaration version with its recorded source identifying every rule in force, and the numbers and check 22's version clauses retire with the internal form once the core's checks run on the model (ADR-0156).

## 2. Types

```text
type Robot version 3 {
  tracking serial
  machine  UnitLifecycle
  summary  serial, model, state

  attr serial string identifier from unit_serial scoped by model
                     format "RBT-{n}" indexed unique in scope
  attr manufacturer_serial string?
  attr label_printed_at    timestamp?
  attr photos file[]
  attr retirement_reason RetirementReason?

  ref  model : RobotModel
  ref  binding : Delivery? inverse units
  ref  engagement_lines : EngagementLine[] inverse unit

  derive leasable = state == DEVELOPMENT
                and none(l in engagement_lines where l.engagement.state != Engagement.CLOSED)

  invariant one_open_engagement:
            count(l in engagement_lines where l.engagement.state != Engagement.CLOSED) <= 1
}
```

**`tracking`** is `serial`, `quantity` or `record`, and is mandatory on any type with objects (check 42). `record` says the type tracks no physical thing — a delivery, a service job, an audit entry — and declares no counters. Most of an operations platform is records, and before ADR-0067 each had to claim it was one physical thing per row. None is a default, because inferring it from an incidental property is the implicit rule the model rejects by name.

A type body's clauses are conventionally written in one order — `tracking`, `machine` or `states`, `summary`, then attributes, relationships, derivations, invariants, and last the transitions — but the order is a readability convention and nothing checks it, since a declaration whose clauses are shuffled is no less well defined. The head-and-body split of a transition (§5) is a rule, not a convention, because the two positions mean different things.

A **family** is an `abstract` base together with every type extending it. `tracking` is inherited with everything else, so a family states it once on the base; an `abstract` type may state it and needs none, having no objects. A header is written `type <Name> [extends <Base>] version <n> [abstract|mirror]`, in that order.

**`mirror`** says this store holds the type and does not own it: another system does, and here it is written only by the import path (ADR-0075). A mirror declares attributes, states, its external identifier and the invariants the import checks, and **no transitions but `erase`** (ADR-0101, ADR-0146), so the rules about a lifecycle — a state needing an outgoing `do` (check 15), a type needing a creation (check 34), a machine needing a terminal state — do not apply to it. Check 53 is what makes the marking mean something: nothing here may write it but the import, its own erasure and a publish's migration, which moves its objects into the new version's states and members (ADR-0147). **A mirror may compose with and extend other mirrors**, since every type is ported as one (ADR-0101): a delivery and its checklist items, or a family, are mirrors together and are cut over by one publish, and check 53 refuses only a mix, an owned type composing with or extending a mirror. An ordinary type may reference a mirror, read it in a guard and require it in an invariant, which is the point — a migrated delivery can be guarded on a customer that has not migrated yet. Cutting the type over removes the marking and declares the real transitions, which is an ordinary version advance and changes no object's id. A type another system owns for good is **not** a mirror: it is an ordinary type with an `external` identifier whose sync-driven transitions the sync requests, which is what lets it hold local state and supersede on an upstream merge (ADR-0080).

```text
type Customer version 1 mirror {
  tracking record
  states ACTIVE category live, ARCHIVED category closed
  summary legacy_key, name, state

  attr legacy_key string external "legacy" indexed
  attr name       string
}

type Delivery version 2 {
  tracking record
  states PREPARATION category live, DONE category closed terminal
  ref customer : Customer

  create open -> PREPARATION {
    input for_customer : Customer
    require live: inputs.for_customer.state == Customer.ACTIVE because dependent
    set customer := inputs.for_customer
  }
  do finish PREPARATION -> DONE { }
}
```

A mirror also **binds no machine, declares no transitions of its own but `erase`, and extends or is extended only by another mirror** — each alternative would hand it a way to be written and defeat the marking (check 53). `erase` is the exception because erasure is this store's obligation over its own copy, not a write of the state another system owns, and an erased mirror stays erased through every later import (ADR-0101). Two further consequences are worth knowing before one is declared. An **invariant over a mirror** is checked when an import writes it and there is no transition to refuse, so an admission is the only recourse; state the invariant on the type that owns the data instead, where a guard can act on it. And a mirror holding a `personal` attribute must be **erased in both places**: its `erase` here redacts this store's copy and its events, and the system that owns the type has to do its own. Markings elsewhere — on an attribute, a reference, a state — may appear in any order after the part that is required.

`extends` inherits every attribute, relationship, derivation and invariant of the base, and nothing else: a machine is always bound explicitly, and transitions are never inherited. A base must be declared and `abstract`, and the inheritance graph must be acyclic (check 43).

**The smallest flow that publishes** has no guards, no invariants, no formulas and no datapoint kinds (PRD V1). It still records every transition with who made it and when, and it still has the standard metrics of `DESIGN.md` §5.12, so a flow can start here and be refined by publishes as its data shows what it needs (ADR-0085):

```text
type Request version 1 {
  tracking record
  states   OPEN category live, DONE category closed terminal
  create open -> OPEN { }
  do finish OPEN -> DONE { }
}
```

The checker runs this example like every other, so the claim that it publishes is tested, not asserted.

### 2.1 Every type has an explicit lifecycle

A type either **binds** a shared machine or **declares one inline** with `states`, which declares a machine named after the type. Exactly one of the two, unless the type is `abstract`, which has no objects and so needs no lifecycle.

**A type that binds a shared machine may also declare its own transitions.** They are private to it and may read anything it declares. The shared machine's transitions are the shared lifecycle; the type's are what only that type does.

**A `create` is the exception: a binder's own creations replace the machine's, they do not add to them.** The machine's creation **guards** are the part that does not go: they bind every creation of every binder, so a replacement may add conditions and may not drop them, and publishing rejects a replacement when an inherited guard reads an input it does not declare (check 8). Without that, a lifecycle's entry condition — a screening test, say — silently stopped applying to the binder that most wanted its own creation. Publishing reports which ones were replaced, because the deletion happens in the machine and the edit that caused it is in the binder, so nothing in the text you are looking at shows what went away.

Replacing a creation can leave a state the machine's creation was the only way into, which is the ordinary shape of an initial state. **That is reported, not failed** (check 15), along with the transitions out of it, which are equally dead for that binder: it is a state the type carries and can never occupy, which is worth knowing and is not an error — a binder may legitimately not use one of a shared lifecycle's states, and failing would make a machine unshareable by anyone who needed to be born somewhere else. Every other transition it declares is additional. Birth is where a type's obligations are established — its required attributes written, its required parts filled — and a type that says how it is born says so completely. Without this the machine's generic creation would remain available on every binder, so a card payment obliged to hold its card details from birth could still be created without them by the transition the binder was trying to replace, and the third remedy below would say something the model could not deliver. This is what lets two types share a lifecycle without being identical, and it is why `requires` (§4.1) constrains only the machine body: a type-local transition needs no permission from the machine.

A binder whose creation comes from the machine may declare no required attribute, non-optional `ref` or singular `part` of its own, since the machine's creation cannot write or fill one; each must be optional, carry a `default`, or the binder must declare its own `create` (check 8), which replaces the machine's. A card payment that must hold its card details from birth declares `create take_card`, and the machine's generic `request` is then not available on it.

Reachability, name scoping and the terminal-state rule are checked **per binder**, over the machine's transitions plus that type's own.

```text
machine ApprovalFlow version 1 {

  state DRAFT     category live
  state SUBMITTED category live
  state APPROVED  category closed terminal
  state REJECTED  category closed terminal

  do submit DRAFT -> SUBMITTED { }
  do reject SUBMITTED -> REJECTED { }
  do approve SUBMITTED -> APPROVED proposable {
  }
}

type ExpenseClaim version 1 {
  tracking record
  machine  ApprovalFlow

  attr receipt file?
  attr claimant_email string? personal

  create file_claim -> DRAFT accepts claimant_email {
  }
  act attach_receipt at DRAFT {          # this type's own; ApprovalFlow knows nothing of it
    input value : file
    set receipt := inputs.value
  }
  erase forget {
    input reason : string
  }
}
```

```text
type ChecklistItem version 1 {
  tracking record
  states   ACTIVE category live, DELETED category closed terminal

  owner delivery : Delivery inverse checklist_items
  attr  label   string
  attr  checked bool default false

  create add -> ACTIVE only via Delivery.add_checklist_item accepts label {
    input for_delivery : Delivery
    set delivery := inputs.for_delivery
  }
  act tick at ACTIVE {
    set checked := true
  }
  act untick at ACTIVE {
    set checked := false
  }
  do  delete ACTIVE -> DELETED only via Delivery.cancel, Delivery.complete_sale,
                                        Delivery.complete_internal, Delivery.delete { }
}
```

## 3. Attributes and references

### 3.1 Attributes

```text
attr    <name> <type>[?] [marking …]
counter <name> [marking …]            # quantity types only
```

`?` means the value may be absent. Without it the value must be present whenever the object exists, checked at creation and at every write (check 8).

| | |
|---|---|
| scalars | `string` `bool` `int` `decimal(p,s)` `money(ccy)` `timestamp` `date` `duration` `identity` `actor_kind` |
| enum, event, file | `RetirementReason`, `event`, `file` |
| set | append `[]`; never absent, and empty until a value is added, a creation that does not supply it creating it empty (ADR-0122) |

A **`counter`** is an attribute of type `int`, never absent, and initialised to zero at creation without being written. It is **not** non-negative by construction: that is a fact about stock rather than about counters, so a type that needs it declares `invariant nonneg: on_hand >= 0` like any other fact about itself (ADR-0072). Everywhere a rule or a check says "attribute", a counter is one; it is a separate keyword only because `tracking quantity` is what makes stock arithmetic legitimate (§7).

A **`decimal(p,s)`** holds `p` digits, `s` of them after the point, with `1 ≤ p ≤ 18` and `0 ≤ s ≤ p`, wherever it is declared: an attribute, a field or an input (check 17, ADR-0143). So a stored decimal, like money and `int`, is a 64-bit integer on both backends, and the widest value an expression computes, `int × decimal(18,s)` of 37 digits (§8.3), fits the core's 128-bit arithmetic.

References are `ref`, `part` or `owner`, never an attribute type. Inputs may be reference-typed.

| Marking | Meaning |
|---|---|
| `identifier from <seq> [scoped by <ref or indexed attr>] format "<pattern>"` | Minted during the creation. A scope names a reference or an indexed attribute the creation writes, and the mint happens after those writes and before every other outcome step, which is the order that lets a serial be scoped by the model it is created under. An attribute is allowed because a tenant is often an identifier mirrored from another system rather than an object here. The pattern holds literal text and placeholders: `{n}`, the number; `{n:<width>}`, the number zero-padded to at least that many digits; `{<attr>}` or `{<ref>.<attr>}`, a `string` or enum attribute of the object or of one a reference names, which every creation must write before the mint, as a scope must, and which an enum fills with its member's name; and `[ … ]`, a segment left out whole when a placeholder inside it is absent, which is the only place an optional attribute may be named. So `format "RBT-[{model.maker_code}-]{n:6}"` mints production's serials, the maker's segment dropped where a model has no code (ADR-0103) |
| `unique` / `unique in scope` / `unique where <expr>` / `unique with <attr>, …` | Sugar for a uniqueness invariant: global, per the sequence's scope, partial, or over the named attributes together. The compound form is what an idempotency key needs, since it is unique per caller and not globally. **`identifier` does not imply any of them**, since a scoped sequence repeats across scopes. Each is enforced by a unique index (`storage-schema.md` §8), so the attribute is indexed without the `indexed` marking and check 7 accepts a type scan over it (ADR-0122) |
| `external "<source>"` | Owned by another system; uniqueness per source is automatic and partial over absent values |
| `personal` | Subject to erasure. A required attribute may not be `personal` (check 9), since erasure writes absence. An invariant may read one; erasure admits every invariant that reads what it erased, and records the admission (§6.4) |
| `indexed` | Available to query filters and type-scan predicates. `.state` and stored relationship ends are always available, so marking one is rejected rather than merely redundant (§8.1, check 7) |
| `not blank` | On a `string`: a text empty once trimmed, as `trim` reads white space (§9), is never written. An input taking it is refused `invalid input`, and every write is held by the invariant `<attribute>_not_blank`, which the engine generates, so a publish over objects holding a blank text decides each. The text written is as sent (ADR-0257) |
| `default <expr>` | Sugar the checker expands into a `set` at the head of every creation that does not write the attribute, so it appears in the rule set and in the event like any other write. It never writes an object that already exists, including when a publish adds the attribute (§6.6, ADR-0099) |
| `actor <kind>` | On an `identity` attribute: this attribute holds the id of the actor the object stands for, and `<kind>` — `human`, `agent` or `service` — is the kind of every actor of this type. A request's actor is the object, in whatever state, whose actor identity its descriptor names, and its kind is this one, never the descriptor's (ADR-0110). An `assignee` reference to this type compares against it (§6.10, checks 59 and 62) |

### 3.2 References and composition

```text
ref   <name> : <Type>[?|[]] [inverse <name>] [stored] [marking …]
      follows on <transition>|{ <transition>, … } [where <expr>] to <Type>.<transition>[(<arg> := <expr>, …)] limit <n>  …
part  <name> : <Type>[?|[]] inverse <name>
      cascade on <transition>|{ <transition>, … } to <Type>.<transition>[(<arg> := <expr>, …)] limit <n>  …
      survives [on { <transition>, … }]
owner <name> : <Type>       inverse <name>

cascade  <part> on <transition>|{ … } to <Type>.<transition>[(…)] limit <n>  # in a subtype
survives <part> [on { <transition>, … }]                                # in a subtype
```

```text
type Delivery version 1 {
  tracking record
  states   PREPARATION category live, DELIVERED category closed terminal,
           CANCELLED category closed, DELETED category closed terminal

  part checklist_items : ChecklistItem[] inverse delivery
       cascade on { cancel, complete_sale, complete_internal, delete }
               to ChecklistItem.delete limit 500
  part approvals : Approval[] inverse subject
       cascade on { cancel, complete_sale, complete_internal, delete }
               to Approval.discard limit 50

  ref  units : Robot[] inverse binding

  attr approved_total money(SGD)?
  attr internal bool default false

  create open -> PREPARATION { }

  act add_checklist_item at PREPARATION {
    input label : string
    create ChecklistItem.add(for_delivery := this, label := inputs.label)
  }
  act bind_slot at PREPARATION {
    input unit : Robot
    call inputs.unit.reserve(slot := this)
  }
  act approve at PREPARATION {
    create Approval.record(for_subject := this, approver := actor.id, at_event := this_event)
  }

  do complete_sale PREPARATION -> DELIVERED {
    require not_internal: not internal                              because unreachable_from_here
    require settled: none(c in checklist_items where not c.checked) because dependent
    require signed:  any(a in approvals
                         where not changed_since([approved_total, checklist_items], a.at_event))
                                                                    because delegable
    for u in units limit 500 { call u.sell() }
  }
  do complete_internal PREPARATION -> DELIVERED {
    require is_internal: internal because unreachable_from_here
    for u in units limit 500 { call u.deliver_internal() }
  }
  do cancel PREPARATION -> CANCELLED { }
  do delete CANCELLED -> DELETED {
    require no_referrers: none(r in referrers where r.state.category != closed) because dependent
  }
}

type Approval version 1 {
  tracking record
  states   RECORDED category live, DISCARDED category closed terminal

  owner subject : Delivery inverse approvals
  attr  approver identity indexed
  attr  at_event event

  invariant once: none(o in Approval where o.subject == subject and o.approver == approver)

  create record -> RECORDED only via Delivery.approve accepts approver, at_event {
    input for_subject : Delivery
    set subject := inputs.for_subject
  }
  do discard RECORDED -> DISCARDED only via Delivery.cancel, Delivery.complete_sale,
                                            Delivery.complete_internal, Delivery.delete { }
}
```

`approve` records who approved by writing `actor.id` into the approval, which is the one place a declaration may read the actor (check 64). That no one approves a delivery twice is then a rule over recorded data, the invariant `once`, and not a rule about who is asking (ADR-0114).

A cascade drives its transition on each part, and **skips a part already in a terminal state**, since its disposition has happened. That is the only skip **on account of state**, and it belongs to a `cascade` clause alone, and to a `follows` clause, which drives its followers as a cascade drives parts (ADR-0292): a `call` to a transition its target cannot take in its current state fails rather than passing over it, which is what makes an erasure's `call c.forget(…)` reliable even though `erase` is the one transition that runs from a terminal state. A `call` does skip when its **path** does not resolve, which is a different thing and is §5.2's second absence rule. A part whose guard fails **aborts the whole request** and rolls it back (ADR-0038), because a cascade that silently passed over a part it could not dispose of would leave exactly the orphan the coverage rule exists to prevent. That is what lets a delivery be cancelled and later deleted without its parts being driven twice.

**Every terminal transition of the whole must be accounted for**, by a `cascade on` clause naming it or by `survives` (ADR-0058). Three forms, because three things are actually meant:

| Written | Meaning |
|---|---|
| `cascade on { a, b } to T.x limit n` | one clause covering several triggers, which is the ordinary case and was four identical lines until iteration 11 |
| `cascade on { a, b } to T.x(reason := "…") limit n` | the same, passing the part's transition its inputs. Arguments read the **whole's** members and the triggering transition's inputs, since the whole is what is being transitioned, and publishing checks them against the part transition's declared inputs (check 2) |
| `survives` | the part outlives the whole through **every** terminal transition |
| `survives on { withdraw }` | it outlives those, and the rest must still be covered by a cascade |

The middle form is deliberately awkward to write, because a part outliving its whole is usually a modelling error. The third exists because the distinction is real: a delivery's audit photographs are kept when it is deleted, while its checklist items are not, so one part survives `delete` and the other does not. Publishing rejects a terminal transition covered by neither form, and rejects a transition named by both (check 37).

**A reference may follow the transitions of the object it names** (ADR-0292). `follows on { a, b } to T.x(…) limit n`, under a `ref` line, says that when the object the reference names takes `a` or `b`, each object holding the reference takes its own `x`, in the same request. `T` is the declaring type itself, written as a cascade writes its part's type. A follower is driven as a part is: one already terminal is skipped and not counted, the refusal of any other aborts the request, and more than `n` are refused `over limit`. `follows on a where e to T.x(…)` drives only the followers `e` holds for, read once as the clause starts, an unknown `e` not holding; a live follower none of a reference's clauses selects aborts the request with `T.<reference>_followed` once the last of them has run (ADR-0295). The arguments and `e` read the **follower's** members, the object the reference names through the reference, and the triggering transition's inputs, each of which every transition in the trigger takes. Such a reference is single, has no `inverse`, and neither its own type nor the type it names is abstract, a machine or a mirror; no trigger is a `create` or an `erase`, and `x` is a `do` or an `act`, never an `assert` or an `erase`. The module declaring the type named does not name the follower, so a module it may not import can follow it. A follow is an edge for check 12, and a parent of `x` for check 13's `only via`.

**A part declared in an `abstract` base carries no cascade clauses**, since the base has no transitions to trigger them. Each concrete subtype supplies its own with the top-level `cascade <part> on …` and `survives <part> …` forms, and publishing holds the subtype, not the base, to the coverage rule. The part's `owner` names the base; its creation's `only via` names the concrete subtypes' transitions, since the base has none; and the top-level `cascade` clause counts as a call site exactly as the inline form does:

```text
type Whole version 1 abstract {
  tracking record                     # inherited by both members of the family
  part notes : Note[] inverse subject
}

type Ticket extends Whole version 1 {
  states OPEN category live, CLOSED category closed terminal
  cascade notes on { close } to Note.file(reason := "the ticket was closed") limit 100
  create raise -> OPEN { }
  act annotate at OPEN {
    input body : string
    create Note.add(on := this, body := inputs.body)
  }
  do close OPEN -> CLOSED { }
}

type Incident extends Whole version 1 {
  states LIVE category live, RESOLVED category closed terminal
  cascade notes on { resolve } to Note.file(reason := "the incident was resolved") limit 100
  create report -> LIVE { }
  act annotate at LIVE {
    input body : string
    create Note.add(on := this, body := inputs.body)
  }
  do resolve LIVE -> RESOLVED { }
}

type Note version 1 {
  tracking record
  states DRAFT category live, FILED category closed terminal
  owner subject : Whole inverse notes
  attr  body string
  attr  filed_reason string?
  create add -> DRAFT only via Ticket.annotate, Incident.annotate accepts body {
    input on : Whole
    set subject := inputs.on
  }
  do file DRAFT -> FILED only via Ticket.close, Incident.resolve {
    input reason : string
    set filed_reason := inputs.reason
  }
}
```

Without this, the abstract base that §4.1 recommends for a part serving two wholes could not be written at all — and until iteration 13 the checker rejected it in both spellings while the prose recommended it, which is the worst state for a rule to be in.

A guard invalidated by a change to a part reads the part relationship by name:

```text
require fresh: not changed_since([approved_total, checklist_items], a.at_event)
               because delegable
```

`part` and `owner` are the two ends of a composition: exclusive membership, lifetime bounded by the whole, re-parentable by writing the `owner`. **`cascade on <transition> to <Type>.<transition>` names which of the whole's transitions drives the cascade, which part transition it drives, and a bound.** A whole with several terminal transitions names them in one clause, as the delivery above does. Iteration 4 named the target and the bound but not the trigger, so a type with both a reject and a withdraw had no answer. A cascade clause **counts as a call site** for the purposes of an `only via` list.

A reference may omit `inverse`, which only means no back-reference is named. It remains visible to `referrers` and to the deletion guard.

### 3.3 Both ends are declared; one of them stores the value

Both ends of a relationship are declared, each in its own type, so a type reads completely on its own. Exactly one end **stores** the value; the other is a derived view the store resolves as a query. Which end stores it follows from the declaration, and is never a matter of reading order:

| The pair | The stored end |
|---|---|
| `part` / `owner` | the `owner`. The child holds the parent, which is what makes re-parenting one write |
| `ref` with one singular end (`T` or `T?`) and one set end (`T[]`) | the singular end |
| `ref` with two singular ends | ambiguous; exactly one must be marked `stored` (check 41). The pair is one-to-one: no two objects hold the same value in the stored end (ADR-0122) |
| `ref` with two set ends | neither end can hold it. Declare a type for the association carrying a `ref` to each side; publishing rejects the pair (check 41) |
| `ref` with **no `inverse`**, so only one end is declared | that end, which must be singular. A set-valued `ref` with no `inverse` has nowhere to live and is rejected (check 41) |

A singular stored `ref` may be marked **`assignee`**, naming it the object's responsibility, which the assignment metrics are over (§6.10, check 59).

So `Robot.binding : Delivery?` stores, and `Delivery.units : Robot[] inverse binding` reads "the robots whose binding is this". Only the stored end is writable: `set binding := inputs.slot` is one write with one event, and the far object's view changes because what it reads changed, not because anything wrote to it. A write naming a derived end is rejected (check 17), and so is a pair with no stored end or two (check 41).

Iteration 9 declared both ends and left which one held the value to the reader, so a set could be `set` in one type and not in another with nothing in the text to say why.

Iteration 3 had the runtime write both ends. That was a second write path: the far event carried no transition name, so no subscription could filter it, `changes_state` was undefined for it, and it stamped the far object's last-written index, so binding a unit invalidated every approval on the delivery. Iteration 2's alternative — a transition per direction — cost the authority twice and made the release path a cascade cycle the checker rejects.

### 3.4 Invariants, and the three forms

```text
invariant <name>: <bool expression>
```

An invariant is checked after every write to the object, and after a write to any other object it reads. Which objects those are is decided by its **form**, which publishing determines and reports, because the three cost very different things to enforce:

| Form | Reads | Re-checked when |
|---|---|---|
| **local** | only members of this object | this object is written |
| **traversal** | through a declared relationship end | this object is written, or any object reachable through that end |
| **type-scan** | every object of a named type | any object of that type is written |

A type-scan names a **type** where an aggregate names a collection — `none(v in Visit where …)` rather than `none(v in visits where …)`. **It ranges over every _other_ object of that type**: the object the invariant is evaluated on, whether written or re-checked because a write reached it, is never in the set (ADR-0122) — and the same holds for a type-scan in a **guard**, where the object being transitioned is excluded, so identical syntax means the same thing in both places — so no `v.id != this.id` clause is needed and writing one is an error (check 6).

That is right for uniqueness and it changes what a **count** means, so the count has to be read as "how many others":

```text
invariant at_most_ten: count(v in Version where v.product == product) < 10   # ten in total
```

Prefer a traversal for a cardinality bound whenever the objects are related — `count(v in product.versions) <= 10` says the same thing over a relationship, reads as the number it is, and is far cheaper than a scan of the type. A type-scan is for when there is no relationship to count over. Without that rule the obvious uniqueness invariant matches the object against itself and is false for every object ever created, so uniqueness over two attributes could not be written at all. The `id != this.id` clause that used to repair it is now redundant rather than wrong — it passes the swap test — and redundancy is the ground check 6 rejects it on. It is the expensive form, and it can be enforced without locking the whole type only if it is **symmetric**: its verdict does not depend on *which* of the objects it relates is the one being written. An asymmetric scan admits a pair that each object accepts on its own turn, and reports a violation on a write that did not cause one.

An invariant may read the object's own `state`, and that is how a condition every object in a state must meet is written: `invariant labelled: state != AVAILABLE or label_printed_at is not null` binds every route into `AVAILABLE`, where a guard binds only the transition it is on (ADR-0109).

Symmetry is decided by the **swap test**, not by a list of blessed shapes. Exchange every reference to a member of `this` with the corresponding one on the bound variable, and the bound variable's with `this`'s. The invariant is symmetric when the predicate that comes back is the same as the one you started with, compared like this:

| Compared | Modulo |
|---|---|
| the conjuncts of an `and` | order; they are a set |
| `==` and `!=` | the order of their operands |
| `<` `>` `<=` `>=` | direction, so `a < b` and `b > a` are one comparison |
| a member of `this` | its spelling, so `subject` and `this.subject` are one reference |

Nothing else is normalised. Two predicates that a human can see are equivalent but that differ in any other way are not symmetric for this purpose, because the test has to be a decision procedure an implementer can build rather than an equivalence a reader can argue for.

```text
invariant one_open_per_kind:                         # symmetric: passes the swap test
          none(v in Visit
               where v.subject == subject and v.kind == kind
                 and v.state.category != closed
                 and   state.category != closed)
```

The consequence worth stating is that **a status filter has to be applied to both objects**. Writing only `v.state.category != closed` is the natural first attempt and it is asymmetric: with one visit planned and one cancelled, cancelling the second reports a conflict with the first, while planning the first saw no conflict with the second. The swap test rejects it and names the member that appears on one side only, which is the whole content of the mistake.

Overlap of two ranges and equality on a shared key pass the test under those four normalisations, and only under them. Overlap is the case that shows why: its two conjuncts are `b.start < end` and `b.end > start`, and swapping gives `start < b.end` and `end > b.start`. Neither swapped conjunct matches the original it came from. Each matches **the other one**, and only once direction is discounted — `start < b.end` is `b.end > start`. So the test needs both the set-comparison of conjuncts and the direction rule, and it needs them together. That is why the table above is part of the rule and not a note on it. These were the shapes iterations 1 to 13 listed. They were listed as the *only* shapes, which excluded "at most one open X per Y" — the commonest type-scan there is, and the one DESIGN.md §5.6 names as canonical.

The test exchanges the two objects over the **whole** invariant, each derived attribute of the object read as its expression, so a member of the object read outside the scan has no counterpart: `open implies none(v in Visit where v.subject == subject)` and `count(v in Visit where v.subject == subject) < cap` each read a member, `open` and `cap`, of one of the two objects only, and the verdict depends on which is written. Written inside the scan on both objects, as above, each passes (check 6).

A traversal invariant may read through any relationship end, its far end declared or not: one end of every relationship stores the value and is always available to a filter (§3.1), so the write that breaks it finds the invariant through that end (ADR-0171). *(Until 2026-10-08 the far end had to be declared, check 4; ADR-0171 withdrew it.)*

### 3.5 Values

```text
value <Name> version <v> {
  field <name> : <type>[?]
  invariant <name>: <bool expression over its fields>
}
attr <name> <Name>[?]
```

A **value** is a group of fields declared once, which an attribute names as its type. It is equal by its fields, with no id, state or events of its own (ADR-0254). A field holds one scalar of §3.1, but `identity` and `actor_kind`, or one member of an enum. An expression reads a field through its holder, `days.first`, and two values of one declaration compare with `==` and `!=` alone (check 24). An outcome sets a value whole from another of its declaration, and clears it whole (check 17). A value's invariant reads its own fields, and holds for each attribute holding the value as that type's invariant `<attribute>_<invariant>`, which holds where the value is absent (ADR-0255). `flow-format.md` §4.20 writes it, and says what this release does not yet take.

## 4. Machines and transitions

```text
enum OverrideReason version 1 { SUPPLIER_EXCEPTION, MIS_SCANNED, REPAIRED_OUTSIDE, LEGACY_DATA }

machine UnitLifecycle version 2 {
  requires attr label_printed_at timestamp?
  requires attr photos file[]
  requires ref  model : RobotModel
  requires ref  binding : Delivery?
  requires attr retirement_reason RetirementReason?
  requires invariant one_open_engagement

  state REQUESTED   category inbound
  state PROCUREMENT category inbound
  state INTAKE      category inbound
  state AVAILABLE   category live
  state RESERVED    category live
  state SOLD        category closed
  state DEVELOPMENT category live
  state RETIRED     category closed terminal
  state CANCELLED   category closed terminal

  create request -> REQUESTED accepts model {
  }
  do ship    REQUESTED   -> PROCUREMENT { }
  do receive PROCUREMENT -> INTAKE      { }

  do inventorize INTAKE -> AVAILABLE {
    require labelled: label_printed_at is not null           because unreachable_from_here
    require photo:    model.label_photo_required
                      implies count(p in photos) >= 1        because unreachable_from_here
  }

  do reserve AVAILABLE -> RESERVED only via Delivery.bind_slot {
    input slot : Delivery
    require open: inputs.slot.state == Delivery.PREPARATION because dependent
    set binding := inputs.slot
  }

  do sell RESERVED -> SOLD only via Delivery.complete_sale { }
  do accept_return SOLD -> AVAILABLE {
  }
  do deliver_internal RESERVED -> DEVELOPMENT only via Delivery.complete_internal { }

  do retire DEVELOPMENT -> RETIRED accepts retirement_reason {
  }
  do cancel { REQUESTED, PROCUREMENT, INTAKE } -> CANCELLED {
  }

  act record_label_print at INTAKE {
    set label_printed_at := now
  }

  assert correct_state -> { AVAILABLE, DEVELOPMENT, RETIRED } {
    input to : state
    input reason : OverrideReason
    input detail : string? personal
    input admits : invariant[]?
    may admit one_open_engagement
  }

  erase forget {                        # the personal detail of a correction (check 60)
    input reason : string
  }
}
```

### 4.1 `requires`

A machine states what a binding type must provide, one requirement per line:

```text
requires attr <name> <type>[?]
requires ref  <name> : <Type>[?|[]]
requires part <name> : <Type>[?|[]]
requires invariant <name>
```

It covers the attributes, references, parts and invariants its transitions and admissions name. Publishing verifies every binder supplies them with compatible types (check 16), and separately that the machine body names nothing it does not require (check 35) — a completeness check, without which the requirement list drifts from the body it describes.

A machine requires no **capability**: its rules never read who is asking, so two types sharing a lifecycle share no authority model to reconcile, and who may request each binder's transitions is the upper layer's (ADR-0114, withdrawing `requires capability` and `provides capability`).

A required **part** whose element type differs per binder is declared against an `abstract` base the binders' part types extend, which is also what lets the part's `owner` name a single type. A required part may be singular, since a type that must hold exactly one of something from birth is ordinary; a machine whose creation cannot write it obliges the binder to declare its own `create` (§2.1).

### 4.2 Transition kinds and markings

| Keyword | From | To |
|---|---|---|
| `create` | nothing | one state |
| `do` | a state, a `{ set }`, or `any` | one state |
| `act` | `at` a state, a set, or `any` | the same state |
| `assert` | `any` | an input drawn from a declared set (§6.3) |
| `erase` | any state, terminal included | the same state |

`any` in a `do` is every non-terminal state other than its target, so no `do` leaves a state for itself and none re-enters one; in an `act` it is every non-terminal state (ADR-0122).

Markings follow the states and precede the body:

```text
do   sell RESERVED -> SOLD only via Delivery.complete_sale, Lease.convert { }
do   approve SUBMITTED -> APPROVED proposable { … }
do   approve SUBMITTED -> APPROVED proposable taken by human { … }
do   receive PROCUREMENT -> INTAKE backdatable within 2 days { … }
```

A transition a machine supplies is named `<Binder>.<transition>`, not `<Machine>.<transition>`, because a request is made of an object of the type, not of the lifecycle it borrows. The same holds in a `cascade on` clause. An `owner` may name an **abstract** base, which is how one part type serves two wholes. The wholes need not share a machine, and each supplies its own cascade clauses for the inherited part (§3.2). An `only via` on the part's creation names the concrete wholes' transitions, not the base's, since the base has none.

**`backdatable within <duration>`** lets a request supply `occurred_at`, when the change actually happened, no further back than the duration and never later than the time the request is recorded (ADR-0083, ADR-0096). The event keeps both times and the interval index uses the occurred one; every expression of the request, a guard's, an effect's and a default's, still reads `now`, the recorded time (ADR-0147). A value the transition changes is one that ends different, but for an attribute a correction lists, whose interval the correction relabels and opens none, whether an input or the effect writes it (ADR-0299). Every transition the request takes checks its state and the tracked values its inputs write with its generated guards, before its own guards (ADR-0147, ADR-0299). A tracked value an effect computes is checked once the transition's effect, cascades and followers have run, against the value the transition found (ADR-0299). The occurred time may not precede the start of the current interval of any state or tracked value the request changes, so no interval is negative, and every transition the request calls, creates or cascades to records the same occurred time, since one request is one change, a recording an effect makes included, whose kind's `occurred within` does not hold it, and a correction an effect records taking its corrected observation's `.occurred_at` (ADR-0095, ADR-0147). The marking is legal on a `create`, a `do` or an `act`, and on an `assert`, an `erase` or an `only via` transition it is a publish error, as is a duration outside §8.3's closed set of units (check 58): an assertion's time is when the store was told, an erasure is not a step of the flow being measured, and an `only via` transition is never requested, so none has an occurred time a request could supply. The bound, both how far back and that the time not precede the current interval, is a generated guard named `occurred_within`, with remedy `self_serviceable`, so a request that exceeds it is refused naming a rule, as any refusal is (ADR-0099). Every transition the request takes checks the second half against what it changes on its own object, when it runs, so an internal transition that changes no state or tracked value checks none; only the requested transition checks the first, and a failure in a call refuses the call and so the request (ADR-0122); a created object has no current interval, so a creation never fails it (ADR-0148). The occurred time arrives as the request's `occurred_at` field, never as an input. Guards read `now` as the clock, but a guard over `entered_at` reads the occurred time, so backdating can shorten a wait by up to the bound; the publish report lists every such guard (§10). Without the marking on the requested transition, the occurred time is the recorded time, and a request that supplies one is refused by the same clause. A **time-driven** transition, such as a warranty's `expire`, may be marked backdatable so the scheduler that requests it can supply the deadline it read, such as `end_date`, and a late sweep does not overstate time in the earlier state (DESIGN.md §7, ADR-0105).

**`only via`** makes a transition unrequestable and names the transitions that may cascade to it, a follow's among them (ADR-0292); **`only via any`** names none, and lets every transition of any type take it, so a type a module imports from another may be kept to consequences without naming the modules that import it (ADR-0217). Publishing verifies the list against the call sites it derives: a `create`, or a `call` whose target names its type, from a transition not named is an error, and a name that never calls it is an error too (check 13). A transition not named that reaches it where publishing cannot tell the target, a `call` through a reference or a loop's item, or by a cascade, is refused when it runs, `not_requestable`, at any depth (the audit's write path R-05). *(Corrected 2026-10-15: publishing verified only the names, so a `create` from a transition not named published and was refused when it ran.)*

Iteration 2 offered an unlisted variant instead, and iteration 4 kept it. Both deleted the guarantee: with no declared list, every call site becomes an authorised parent by construction, so a new module could write `call unit.sell()` and grant itself the power to sell a unit with no delivery, and no publish could refuse it. There is now no unlisted form. A transition either names the transitions that may cause it, or it is requestable, and then who may request it is the upper layer's (ADR-0114).

An `only via` transition may not be `proposable` (check 14), since an unrequestable transition can never yield the verdict that makes a proposal meaningful.

**`taken by <kind>, …`** names the kinds of actor that may take the transition. It is sugar for what an author would otherwise write by hand (ADR-0176): an attribute `<transition>_by_kind : actor_kind?` that the transition's first step sets to `actor.kind`, and an invariant `<transition>_taken_by` that it is null or one of the kinds, each written `ActorKind.<kind>`, which no member hides (ADR-0269). The engine evaluates no condition over the actor (ADR-0114): it judges the record, so an actor of another kind is refused `invariant_violated` with the remedy `delegable`, and the marking with `proposable` is "an agent proposes, a person decides", since an approver executing a proposal takes it as themself. It is legal on a `create`, a `do` or an `act`, and neither generated name may be declared by the type.

`terminal` means no `do` may leave the state and no `act` may be declared at one, since a disposed object admits no further transitions. A **terminal transition** is a `do` whose to-state is terminal; a creation into a terminal state is not one. The coverage rule of §3.2 is about **the whole's** terminal transitions, so a type whose objects are born final has none of its own and asks nothing of anything it owns.

It says nothing about being *owned*. A whole with a terminal transition whose parts are born final has no cascade available — check 18 rejects a cascade naming a transition the child does not have — so that part is marked `survives`, and that is the one shape where `survives` is not a modelling error but the only correct answer. A journal of posted entries, a statement of settled lines, an audit log under the thing it audits: the records outlive the container by design. `at any` therefore means any non-terminal state, and `erase` is the one transition that runs at a terminal state; a publish's migration, which is the publish's own recorded change and not a transition the object takes, is the other thing that reaches one (§6.6, ADR-0101).

**`terminal` is not the same as `closed`, and choosing it early is the mistake this rule invites.** A category says where in the lifecycle a state sits; `terminal` says nothing further will ever be recorded. An object that is finished operationally but must still accept recorded activity — a trial subject who has completed and may still have an adverse event reported against them, an order that is delivered and may still be reviewed — belongs in a `closed` state that is **not** terminal, with a genuinely final state after it if one is needed. A closed state needs no outgoing `do`, since it is finished work and not stuck work, so a lifecycle may end in one that still takes actions and recordings (check 15, ADR-0103); a machine still needs a terminal state somewhere. Marking the first closed state terminal and discovering the conflict at the first `act` costs a lifecycle restructure and a fresh set of cascade clauses.

## 5. Inside a transition

`accepts` and `only via` are part of the transition **head**, before the `{`, alongside the states and the other markings. Inside the body, clauses appear in one order: `input`, `require`, `corrects` or `may admit`, then the outcome. Iteration 10 listed `accepts` as a body clause, which every example contradicted.

### 5.1 Inputs and guards

```text
<kind> <name> <states> [only via …] [accepts <attribute>, …] [proposable] [taken by <kind>, …] [backdatable within <duration>] {   # the head
  input     <name> : <type>[?|[]] [personal]
  input     <name> : <type> default <expr>
  require   <name>: <expression> [observe|flag] [because <remedy class>]
  corrects  <attribute>, …                                     # §6.4
  may admit <invariant>, …                                     # assert only, §6.3
  …                                                            # outcome steps, §5.2
}
```

**A `default` may not be given for an optional input** (check 20). An optional input carrying a default is never unsupplied, so the skip rule below could never fire for it, and a partial edit would clear the field it meant to leave alone.

An input may be **set-valued**, written `<type>[]`, and a set may be of a reference type — which is how a transition takes a selection, such as the slots to move to a new delivery. The `admits` input of an assertion is the same form over `invariant`.

An input may be marked **`personal`**: erasure then redacts it from every payload that recorded it, whether or not it was written to an attribute, and a write of it into a non-personal attribute is rejected like any personal value (check 10, ADR-0078). An input that flows into a personal attribute is personal without the marking. An input of type `string` may be marked **`not blank`**: a text empty once trimmed is then refused `invalid input`, whoever gives it (ADR-0257).

**`accepts`** declares that these attributes are supplied by the caller and written directly. `accepts comment` is exactly `input comment : <the attribute's type>` plus `set comment := inputs.comment`, optionality included. It is available on `create`, `do` and `act`, and it accepts a reference as readily as an attribute.

A `default` applies **at creation only**. An accepted attribute not supplied to a `create` takes its default; not supplied to a `do` or an `act`, it is **not written at all**, and the stored value stands. The alternative silently overwrites: a partial edit that omits a field would reset it to the default someone chose for new objects, which is the opposite of what omitting a field means in an edit.

**`observe`** puts a clause on trial (ADR-0085). The clause is evaluated like any other and never refuses: where it would have refused, the request proceeds and the would-be refusal is recorded in the attempt log, linked to the event that applied. The rule set prints it as not enforced, the adversarial harness treats it as absent, and the publish report lists it, so no guarantee is ever claimed for one; enforcing it is a publish that removes the marking.

**`flag`** makes a clause a rule a deployment wants seen and never enforced (ADR-0111, PRD F9). It is evaluated on every request and never refuses: where it fails, the request proceeds, the satisfied verdict names it with its remedy class, `availability` lists it beside the transition it would be raised on, and it is recorded in the attempt log, marked `flagged` and linked to the event that applied, and counted by the standard metric `flags_raised` (§6.11). The rule set prints it as a flag, the adversarial harness treats it as absent, and the publish report lists it, so no guarantee is claimed for one. It differs from `observe` in intent, not in evaluation: a trial is on its way to being enforced, and a flag is permanent.

```text
require within_policy: inputs.amount <= inputs.category.policy_amount flag because self_serviceable
```

A clause marked both `observe` and `flag`, and either marking on a clause of an `assert` or an `erase`, is a publish error (check 57), since the escape hatch and erasure are enforced whole or not at all.

**Guard names are always required.** A verdict carries the failing clause's name, and that name should not appear or change shape when someone adds a second guard.

**A guard that calls an external evaluator is consulted when its transition is requested**, before the write transaction, and by no read: `availability`, `available` and `check` each name the guards they did not evaluate (`DESIGN.md` §10). *(Changed 2026-09-28, ADR-0133: the `eager` and `deferred` markings are withdrawn. `eager` promised a consultation whenever availability was computed, which no read performs since ADR-0054 and ADR-0077, so the two behaved alike.)*

**The five remedy classes** say what the caller can do about a failure, and every verdict carries one — a guard's is declared or inferred, and the other verdicts' are fixed by DESIGN.md §5.5 (ADR-0105): `self_serviceable` (correct something in the request, an input of the transition requested), `delegable` (another actor must act, such as giving an approval), `temporal` (**wait, and it will pass**), `dependent` (another object must change first), `unreachable_from_here` (nothing the caller supplies, waits for, or asks of another actor or object will satisfy it from here: another transition must come first, such as one that writes the value the clause reads, or none can, as for a window that has closed).

`temporal` and `unreachable_from_here` both arise from a clock and mean opposite things. A window that has not opened is `temporal`; a **window that has closed** is `unreachable_from_here`, because waiting is exactly what will not help. No inference can tell them apart, since both are a comparison against `now`, so **declare the class on any guard about a deadline**. It matters beyond the wording: the publish report singles out the sweepable transitions worth polling by their guards being declared `temporal`, and an upper-layer scheduler polls that list. A closed window left to inference puts a legally dead transition on a scheduler forever.

`because` is optional. Omitted, the checker infers one by the first rule that matches, in this order: one comparing against `now` or a duration is `temporal`; one reading another object, through a relationship or a type scan, is `dependent`; one comparing against an input is `self_serviceable`; anything else is `unreachable_from_here`. The order is what makes the inference deterministic, since most real guards match several rules. `delegable` is never inferred: no clause reads who is asking, so a clause that waits on another actor, such as one counting approvals, declares it (ADR-0114).

**The inference never contradicts a declared class.** A declared one is the author's statement about their own domain, and the checker has no standing to overrule it — an earlier draft had it do so, and the rule as written rejected this document's own stock guard. Check 20 verifies only that a declared class is one of the five.

### 5.2 Outcome steps

```text
set    <attribute or relationship end> := <expression>     this object only
clear  <optional attribute or optional stored reference>  write absence, this object only
add    <attribute> := <expression>                         this object only
remove <attribute> := <expression>                         this object only
call   <path>.<transition>(<arg> := <expr>, …)
create [<name> =] <Type>.<transition>(<arg> := <expr>, …[, ...inputs])
create <Type>.<transition>(<arg> := <expr>, …) each <name> limit <n>
supersede <expression>
for    <name> in <collection> [where <expr>] limit <n> { … }
for    <name> in 1..<expression> limit <n> { … }
```

**Every write stays on `this`**, and its target may be an attribute or a stored relationship end; writing an `owner` re-parents a part, which is what makes splitting an object expressible. Reaching another object is `call`, which runs its transition, evaluates its guards and records an event on it.

A path may be rooted at `this`, a relationship, a loop binder or an input.

**`...inputs` takes the rest of a creation's inputs from the transition's own**, each of the same name, declared as the creation declares it (`flow-format.md` §4.8, ADR-0271).

**`each <name> limit <n>` creates one object for each entry of the transition's list `<name>`**, each entry holding the creation's inputs the step does not name, at most `<n>` entries (`flow-format.md` §4.8, ADR-0290).

**`clear` writes absence**, and is the only way to. An unsupplied optional input *skips* its write, leaving the stored value alone, which is what a partial edit means; `clear` is the opposite and says so, so the two cannot be confused. It is a write like any other: it stamps the attribute's last-written index, appears in the event, and invalidates an approval that read the attribute. It reaches an optional, singular, stored `ref` end as well, which is how an assignee is removed or a binding released. Publishing rejects a `clear` on a required attribute, a counter, a required or set-valued end, a `part` or an `owner` (check 17, ADR-0099).

Without it a bug that is reopened keeps the resolution it was closed with, which is what `case-study-tickets.md` needed and could not write.

**Absence skips a step, and only in two places.** A step or argument whose expression is *exactly* an unsupplied optional input, or `actor.principal` where the request names no principal, is skipped *(the principal added 2026-10-15: no request need name one, and its write refused the request `value_in_range`; D687)*, and a `call` whose path runs through an absent optional relationship end is skipped. The second is what makes an erasure's `call card.forget(…)` correct when the card is optional and absent; everywhere else absence in a path is an error, since it would otherwise hide a missing write (check 48). Neither is the state-based skip of §3.2, which belongs to a cascade: a `call` on an object that exists and cannot take the transition fails rather than being passed over. Any larger expression containing one is a publish error (check 48), so `set amount := inputs.amount` and `set amount := inputs.amount + 0` cannot be confused. A skipped write does not stamp the attribute's last-written index, so a no-op edit does not invalidate an approval. A `set` whose expression is exactly a name or a path, with no operator, call or `if`, and whose value is absent, is not skipped: it clears an optional attribute, as `clear` does, and stamps its index, so an optional value can be moved where there may be none (`set procured_for := peg`, ADR-0209 decision 5); to a required attribute it is refused `value_in_range`.

`limit` is mandatory on every loop and on every cascade clause (checks 21 and 47), and bounds **that loop**. Publishing reports each loop's own bound and the observed maximum fan-out over the live objects (ADR-0071). It does not report a product across nested loops: multiplying bounds an author invented produces a precise number that means nothing. A request exceeding a loop's bound is refused with `over-limit` naming that loop. The limit counts what the loop acts on: the elements that satisfy its `where`, or the parts a cascade drives, those passed over in a terminal state not counted. A loop's collection and `where` are evaluated once, when it starts, and it runs over that snapshot even where its steps change the collection. An optional input given as null is not supplied (ADR-0122).

## 6. The remaining constructs

### 6.1 Supersession

```text
state MERGED category closed terminal superseding

do merged_into ACTIVE -> MERGED only via Contact.merge_in {
  input successor : Contact
  supersede inputs.successor
}
```

The successor is a required input or a name bound by a `create` earlier at the top level of the outcome, and `supersede` is written once, at the top level and not inside a `for`, so every request names exactly one successor. Self-supersession is a publish error (check 26). A successor given as an input is neither the object itself nor already superseded, which the generated guard `successor_not_superseded` refuses when the request is made, with the remedy `self_serviceable`, so a chain of successors never comes back on itself. Only the data can show such a cycle: the types repeat, as this example supersedes a `Contact` with a `Contact` (ADR-0144).

### 6.2 External evaluators

```text
evaluator ledger version 1 {
  fn invoice_valid(order_id : string) fresh 30 min
  fn contact_exists(id : string)
}
```

A guard calls one as `<evaluator>.<fn>(<arg>, …)`, the one call to something outside the store; the other calls an expression may make — `metric(…)`, the time functions of §8.3 and the time buckets of §6.9 — read the store's own data:

```text
require invoiced: ledger.invoice_valid(order_id) because dependent
```

A function declares its argument types and how stale a verdict may be. Every evaluator returns a **verdict and never a value**, so no return type is written, and a guard may be a `verdict` as well as a `bool`. The consequence is worth stating where it is met rather than leaving it to be discovered: where an external system *decides* something — a randomisation service choosing a treatment arm, a pricing service quoting — the caller supplies the value as an input and the evaluator can only be asked whether it is consistent. The store records such a value as governed data it did not verify. Open question 8 is whether that boundary should move.

**Freshness, and a call that fails** (ADR-0146, ADR-0147, ADR-0148). The engine asks on every request and keeps no answer for another. A function's `fresh` bounds an answer's age: the as-of time the evaluator reports is compared with the request's `now`, an answer reporting none being taken as of its consultation. A deployment's endpoint reports no as-of time (ADR-0175 decision 4), so its verdict is recorded as of the request's `now` and `fresh` never refuses it (ADR-0299). A function without `fresh` does not read the stamp, using only an answer obtained for this request, and an example's stub is live. A verdict too old for its bound, and an evaluator that does not answer, leave the guard unknown, refused as `unsatisfied` with the remedy `temporal` whatever the condition declares, since it may answer a moment later: the one exception to a condition carrying its declared remedy, which an example's expectation follows (ADR-0138). An argument that is absent makes no call, and the guard is unknown, refused with its condition's remedy. Which evaluator guards a request consults, and when, is `DESIGN.md` §6's.

**A request learns its calls by attempting** (ADR-0175 decisions 2 and 3, ADR-0178, ADR-0299). A call's arguments are those the attempt resolves, over the state the request has produced so far. A call the request's answers lack stops the attempt, which is rolled back while the service asks the evaluator outside the transaction. The request is then attempted again with the verdict; past sixteen calls for one request, a call is unknown. An answer is held by the call, then by its function, so a sandbox's stub for a function answers each of its calls. An argument may read a value an outcome applied earlier in the same request writes, which only a metric's argument may not (§6.9, check 61, ADR-0299).

### 6.3 Assertions and admissions

`may admit` lists the invariants an assertion is *permitted* to violate; the `admits` input carries the ones a particular request actually admits, so an admission names an object and an invariant rather than blanket-admitting on every use. An assertion must declare a `reason` input **of a declared enum type**, so overrides are counted per reason (check 29, ADR-0106, PRD M1), and records who asserted; who may request one is the upper layer's (ADR-0114); an explanation in words is a further optional input, marked `personal` since free text may name someone, as `detail : string? personal` is in every example here.

An admitted invariant may be **this type's, or one on a type reachable from it by a declared inverse**, written `<Type>.<invariant>`. The invariant an assertion breaches is often not its own: putting a subject back into an enrolled state breaks the site's cap on enrolment, and the site is where that rule belongs. Restricting admission to the asserting type's own invariants left those assertions with no path at all, which is how a declared override becomes an out-of-band database edit.

### 6.4 Erasure and correction

```text
erase forget {
  input reason : string
  for a in approvals limit 1000 { call a.forget(reason := inputs.reason) }
}

act correct_delivery_date at any {
  input value  : timestamp
  input reason : string
  corrects date
  set date := inputs.value
}
```

An `erase` transition erases every `personal` attribute of its object, writing absence, or emptying a personal set (ADR-0148), runs from **any** state including a terminal one, since erasure requests arrive for closed accounts, and may cascade into parts. Every concrete type holding a personal attribute, or taking a personal input in a transition, its own or its machine's, declares one, since its erasure is what reaches both (check 60, ADR-0133, ADR-0134), and it must reach every part type that holds personal attributes, which publishing checks (check 39). Otherwise an erasure returns success and leaves the person's identity in the parts.

**Erasure follows the supersession chain** (ADR-0087): erasing any member erases the whole group supersession joins, every object whose chain ends in the same survivor, each through its own type's `erase`, in one request (ADR-0146), the erasures of a group's types taking the same inputs, by name, type and optionality, and a type declaring at most one `erase` (ADR-0147). In what order a group's members are erased, what reaches a member holding nothing personal, and what erasing again does, are `DESIGN.md` §8's (ADR-0148). Each member is erased through its own type's `erase`, which check 60 requires of every type holding personal data. Erasure also reaches the caller's events and the proposals whose inputs flowed into what it erases, by check 10's taint analysis, and the notes of the object's labels (DESIGN.md §8).

**Erasure records an event on every object it changes, and what it erased stays erased** (ADR-0105): which objects get an event, and when the generated guard **`not_erased`**, remedy `unreachable_from_here`, refuses a write, are `DESIGN.md` §8's (ADR-0148). The guard is how an externally owned type's sync is kept from restoring a value the other system still holds, and an object the taint analysis reached was not itself erased, and may be given a new value like any other.

**Erasure admits the invariants it breaks.** Writing absence can violate an invariant that reads what was erased, and refusing the erasure is not an option the law leaves open. So an `erase` carries an automatic admission for every invariant it leaves violated, as `DESIGN.md` §8 records it (ADR-0146, ADR-0148). This is what makes an invariant asserting that a consent signature is present both writable and erasable; without it the only safe model is one where nothing personal may be asserted at all. `corrects <attribute>, …` produces the `corrected` provenance; the outcome must write exactly the attributes named, and a `reason` input is required. **A correction replaces the wrong value for the span it was held, explicitly** (ADR-0146, ADR-0147, ADR-0148). It reaches the value each attribute it lists holds now. For a tracked attribute, the index of who held what reads the corrected value from the start of its current interval, which the correction relabels and opens no interval of its own, a relabelled interval equal in value to the one before it merging with it, so a correction never counts as a change of holder, a merge of two recorded rows keeping the earlier, extended, with its entry, actor and version, and a legacy interval never merged with, staying as imported (ADR-0299); a span or a transition begun in that interval credits the corrected value, the correction's own transition row included; and every interval row whose value or `.held` it changes, a state span included, carries the last correction in log order that changed it as `.corrected_by` (ADR-0299). An untracked attribute has no interval, and its correction changes only its value and its event. The original write's event is never changed; the correction's event names each attribute, the value it replaces, the new value, the span it corrects, the reason and the actor; its own occurred time dates its event only, not the corrected attribute's interval; and it is a write, so `changed_since` counts it.

### 6.5 Deletion guards

```text
do delete ACTIVE -> DELETED {
  require no_referrers: none(r in referrers where r.state.category != closed)
                        because dependent
}
```

`referrers` is every object holding a live reference to this one, derived from every declared reference, and it binds its element like any aggregate. Parts are excluded, since they cascade.

### 6.6 Migration mappings

```text
removed state  Robot.LEGACY_HOLD -> AVAILABLE
removed member RetirementReason.OBSOLETE -> FAILED
renamed enum   ReasonCode -> RetirementReason
renamed attr   Robot.old_name -> new_name
backfill       Robot.manufacturer_serial := "UNKNOWN"
clear          Robot.label_printed_at where manufacturer_serial == "UNKNOWN"
admit          Robot.one_open_engagement because OverrideReason.LEGACY_DATA
```

A publish that drops a state carries its mapping. A dropped attribute merely hides, its recorded values staying in history, so only a rename needs one. Each line names the type it maps, as `removed member` names its enumeration and `admit` its invariant's type, since two types of one module may share a state's or an attribute's name (ADR-0120). *(Corrected 2026-09-30: `removed state`, `renamed attr` and `backfill` named no type, which was ambiguous in a module such as `issues.yaml`, whose types share state names.)*

**A publish changes an object only by a recorded migration** (ADR-0099), one transition per object whose row the mappings change, which `publish-and-import.md` §1 step 5 applies, in the order it gives (ADR-0146, ADR-0148). DDL never writes a row: a new column is added nullable, and a `default` applies at creation only. So:
- a new **required attribute** on a type with live objects needs a `backfill`, whose expression reads the object's own members and literals, and publishing applies it to every object of the type as a migration transition with provenance `migrated`, a backfill filling only an absent value saying so, `if x is null then … else x`. Without one, the publish is refused and the report counts the objects (check 23);
- a removed **enum member** that live objects hold needs a `removed member` mapping, applied the same way. Events keep the old value, which is read under the version that wrote it (check 23);
- a field added to an existing **observation kind** must be optional, since an observation is born final and nothing could fill it (check 22); a new invariant of a kind applies to recordings after the publish, the observations already recorded that violate it being reported as a notice, since nothing can change them (ADR-0146);
- a new required singular **reference** is filled by `backfill` in the same way, from an expression the object's own members yield; a new required singular **part** on a type with live objects is refused, since filling it means creating an object per whole, so it is declared optional or set-valued (check 23, ADR-0101);
- a migration reaches **every object the change affects, terminal ones included**, a mirror's too, and every object of a family where a mapping names its abstract base, a concrete type's mapping naming an inherited member as well; a retired type's objects are not migrated (ADR-0147): it is the publish's own recorded change, not a transition the object takes, and so the second exception, beside erasure, to a terminal state admitting nothing further (ADR-0101). It never reaches an **observation**, which is born final (PRD D4), so a publish removing an enum member any observation holds is refused (check 23);
- a `backfill` expression is a write like any other for check 10, so it may not copy a personal value into a non-personal attribute;
- **`clear <Type>.<attribute> where <condition>`** gives the attribute no value on each object where the condition holds, after every backfill, the condition reading what a backfill reads and the object as the backfills left it; it clears what an outcome's `clear` may, and runs once on a store, as a backfill does (`flow-format.md` §4.16, ADR-0268);
- a removed **type** or **observation kind** is retired: nothing is created in it and no transition applies but its erasure, so the personal data its objects hold can still be erased, and its objects, table and history stay readable under the versions that wrote them; *(corrected 2026-10-14: its erasure was dropped with its other transitions, so nothing could erase what it held; the audit's personal data S14)* a removed type holding an object not in a final state is retired only where the version says so, and a version may instead move its objects into types of its own, each keeping its id, which the flow format writes as `retired_types` and `moved_types` (`flow-format.md` §4.16, ADR-0229);
- **a migration is checked against every invariant** (ADR-0105), and **a publish leaves no object in a violation nobody admitted** (ADR-0146), a violation being resolved by the objects' own transitions before the publish, by a mapping or a `backfill`, or by an **`admit`**, the preferred placeholder; over which objects, and when, is `publish-and-import.md` §1's (check 23, ADR-0148);
- **`admit <Type>.<invariant> because <Enum>.<MEMBER>`** records an admission, with the reason, a member of a declared enum as an assertion's reason is, so overrides stay countable per reason, on each object that violates the invariant after the publish, on that object's migration event — an object no other mapping changes receives a `migrated` event carrying only the admission. It is an override, authorised by the publish's approval: `exceptions(type)` lists the object and `override_counts` counts it (§6.11). An `admit` naming an invariant the publish does not leave violated on any object is reported, as the notice `admit_unused` (`publish-and-import.md` §2, ADR-0299), and one naming no invariant of the closure, or a reason that is no member of a declared enum, is refused (check 19). An `admit` of an invariant compiled to a database constraint drops the constraint before the migration writes, since a constraint cannot yield for one row, and the invariant stays uncompiled while any admission of it stands (`storage-schema.md` §8, §10, ADR-0074);
- a member the publish makes **tracked** — a new enum attribute or singular stored reference, or one newly declared on an existing type — is tracked from the publish: its current interval opens, for every object, at the event that first gives it a value in the publish, the object's migration where a backfill writes it and else the publish event, and time before it is not tracked; a member a publish stops tracking has its open intervals closed at the publish event (DESIGN.md §7, ADR-0106, ADR-0146);
- a **rename** keeps its attribute's optionality, and its type but for a change the publish carries, a reference following a type the version moves or an enumeration it renames, and carries its values and history, its intervals included, unchanged, and never names an observation kind's field (ADR-0247 decision 2);
- a **renamed enumeration** names one the version before had and a name it lacked, declared by the module carrying the line, and the old name no module of the version declares; every attribute typed by it, in any module, keeps its values, each member by its name, with their intervals and history, writing no row and recording no event, and a member the version also drops is mapped by its `removed member` line under the new name (check 23, ADR-0247); a mapping into a **superseding** state is refused, since it would leave its objects superseded by nothing, and one into a final state drives no cascade, so objects it would leave with stranded parts refuse the publish (check 23, ADR-0146).

### 6.7 `this_event` and extension

`this_event` yields the event the current transition will record, and an `event`-typed **input accepts only `this_event`**, which is what stops an approval being forged with an old one.

**Visibility is not declared.** A type has no `visible when`: who may see which objects is the upper layer's, and it narrows a read by passing a filter (ADR-0114, superseding ADR-0030).

```text
type Bug version 1 abstract { … }
type BugInPlatform extends Bug version 1 { machine PlatformWorkflow  … }
```

### 6.8 Observations and labels

```text
observation <Name> version <n> on <Type> as <collection> {
  field       <name> : <type>[?] [unit "<unit>"] [personal]
  occurred within <duration>
  invariant   <name>: <bool expression>
}
```

An **observation kind** records a fact about an object without a transition for each kind of fact (ADR-0082, PRD D3). It is declared once, `on` its subject type, and names the collection it adds to the subject with `as`. Adding a kind is that one declaration: the subject's text is not edited, and the subject's version does not advance (ADR-0099).

```text
enum CheckOutcome version 1 { PASS, FAIL, NOT_APPLICABLE }

type InspectionCheck version 1 {
  tracking record
  states   ACTIVE category live, RETIRED category closed terminal
  attr     title string
  create add -> ACTIVE accepts title { }
  do retire ACTIVE -> RETIRED { }
}

observation InspectionResult version 1 on ServiceJob as inspections {
  field check   : InspectionCheck
  field outcome : CheckOutcome
  field value   : decimal(10,3)? unit "V"
  field note    : string?
  occurred within 7 days
  invariant in_range: value is null or (value >= 0.0 and value <= 60.0)
}
```

`InspectionCheck` is a catalogue: its objects list what to check, so changing a checklist creates and retires objects and needs no publish (DESIGN.md §5.11, PRD D7).

**Declare a kind on the object whose gate reads it.** `changed_since` reaches only `this` (§8.3), so a sign-off on a delivery is invalidated by a later result only if the results are the delivery's, not a kind on each robot. PRD UC-4's pre-delivery inspection is written that way, with its checklist kept per configuration as data, and a gate that requires a result for every check the configuration's checklist holds:

```text
type Configuration version 1 {
  tracking record
  states   ACTIVE category live, RETIRED category closed terminal
  attr     name string
  create add -> ACTIVE accepts name { }
  do retire ACTIVE -> RETIRED { }
}

type PdiCheck version 1 {
  tracking record
  states   ACTIVE category live, RETIRED category closed terminal
  attr     title string
  ref      configuration : Configuration
  create add -> ACTIVE accepts title, configuration {
  }
  do retire ACTIVE -> RETIRED { }
}

observation PdiResult version 1 on Handover as pdi_results {
  field check   : PdiCheck
  field outcome : CheckOutcome
  field reading : decimal(10,3)? unit "V"
  field photo   : file?
  field remark  : string?
  occurred within 3 days
}

type Handover version 1 {
  tracking record
  states   PREPARING category live, HANDED_OVER category closed terminal
  ref      unit          : Robot
  ref      configuration : Configuration
  create open -> PREPARING accepts unit, configuration {
  }
  do hand_over PREPARING -> HANDED_OVER {
    require all_checked: all(c in PdiCheck where c.configuration == configuration
                                             and c.state == PdiCheck.ACTIVE:
                             any(r in pdi_results where r.check == c))           because unreachable_from_here
  }
}
```

`Handover` is a delivery reduced to its gate. *(Corrected 2026-09-27: the gate said `because self_serviceable`. Since ADR-0122 decision 30 that class means correcting an input of the transition requested, `hand_over` takes none, and a missing result is written by a recording, another request, which is `unreachable_from_here`; writing the metric scenarios found it (D446).)* The gate scans the catalogue, so the event of each hand-over records, in its read set, the checks the scan matched and the results it read (PRD UC-4, L2). Retiring a check is a transition on the catalogue, so a gate is loosened only through a recorded, attributed change, which is UC-19's fourth route (PRD D7); who may retire one is the upper layer's. Changing a checklist creates and retires `PdiCheck` objects and needs no publish.

**A kind is sugar for a type**, and the rule set prints what it expands to:
- a `tracking record` type of the same name, with one state, `RECORDED`, of category `closed` and `terminal`;
- on the subject, `part <collection> : <Kind>[] inverse subject`, and on the kind `owner subject : <Type>`;
- each `field` as a member of the same optionality and markings: a field whose type names a declared type is a singular `ref` with no inverse, which stores it, and any other field is an `attr`;
- a creation, `create record -> RECORDED`, taking each field as an input, optional exactly where the field is, plus `subject`, which a correction supplies too, the corrected observation's, and an optional `corrects`, an observation of the same kind and subject that this one replaces, whose occurred time it takes for its `.occurred_at`, its own event and `.created_at` being dated by the request that records it, an effect's in a backdated request by that request's occurred time (§4.2; ADR-0146, ADR-0147, ADR-0299);
- for a kind with a personal field, an erasure, `erase forget`, taking a `reason`, a string, which erases the observation's personal fields; a kind with none has no `forget` (ADR-0096, ADR-0148).

Every observation also has `.recorded_at`, the time its event was recorded; `.recorded_by_kind`, the kind of actor that recorded it; and `.occurred_at`, when the fact happened, stored in its own column.

The creation carries four guards, named in a verdict like any other, and evaluated in this order:
- `occurred_within`, that the request's `occurred_at`, if it supplies one, is no further back than the kind's `occurred within` bound and no later than the time it is recorded (ADR-0099);
- `subject_open`, that the subject is not in a terminal state, for a new observation, the subject read as the request found it, so an outcome may record on its own object as it enters a final state, and a subject the request created read as it stands (ADR-0146, ADR-0147). A correction is exempt, since it adds no fact to a settled whole but replaces one already recorded, and PRD D4 allows no exception (ADR-0096);
- `corrects_current`, that a `corrects` names an observation which nothing has corrected yet, so a correction cannot branch a chain; one naming an observation of another subject is refused before it, as `invalid input` (ADR-0147);
- `subject_owned`, that the subject is not a `mirror`. A mirror's observations and labels are written by the import alone, as its attributes are, so a mirror has one writer until it is cut over; labelling a mirror's object is refused the same way (ADR-0101).

**Recording is a request.** `record` is requested like any creation, by a caller or by an outcome step — `create InspectionResult.record(subject := this, check := c, outcome := CheckOutcome.PASS)` — so it has an actor, an event, an idempotency key and a place in `history`, and there is no second write path. `availability(subject)` offers it beside the subject's own transitions, and `check` answers for it given the type in place of an id (ADR-0099, PRD F3).

**Recording stamps one thing on the subject**: the position of its collection, which is what `changed_since([inspections])` reads (§8.3). It advances no version and writes no attribute, so it conflicts only with a transition whose guard read that collection, which serialisable isolation then retries (ADR-0099).

**Two part rules bend, for observation kinds only.** An ordinary part is created only via a transition of its whole, and a terminal transition of its whole must say what happens to it (check 11, check 37). An observation is exempt from both: it is recorded directly, and it is implied `survives`, since a born-final object has no transition for a cascade to drive. What check 11 protects is kept by `subject_open`: nothing new is added to a settled whole. That is why §4.2 advises a `closed` state that is not `terminal` for an object that must still accept new records.

**`as` is mandatory**, and a subject that declares a part of an observation kind itself is a publish error (check 54): the collection is what erasure reaches (check 39) and what `changed_since` names. Who may record a kind is the upper layer's (PRD D12, ADR-0114). The record says who recorded each observation, so a gate opened by a result nobody should have recorded is attributable (PRD UC-19).

**Fields.** A numeric field may declare a `unit`: a label that the rule set prints and a read returns beside the value, which arithmetic neither converts nor checks. A `unit` on a field that is not `int` or `decimal` is a publish error, as is a field named `subject`, `corrects`, `occurred_at`, `recorded_at`, `recorded_by_kind`, `created_at` or `created_by_kind`, the members every observation already has (check 54). A field may be `personal`, and check 9 and check 10 apply to it as to any attribute. A field added to a kind that already exists must be optional (check 22), since an observation is born final and nothing could fill it (§6.6).

**A kind's invariants may read its own fields only** (check 54). They are checked when the observation is recorded, and they are local by construction, so recording one re-checks nothing else; and no type's invariant may read an observation collection, directly or through a derived attribute, since a recorded fact matters to the flow only through a guard (ADR-0146).

**`occurred within <duration>`** bounds how far back the request's `occurred_at` may reach, and a duration outside the closed set of units of §8.3 is a publish error (check 58). Omitted, a requested recording's occurred time is the recorded time, and a request that supplies one is refused by `occurred_within`; a recording an effect makes takes its request's occurred time, which the bound does not hold (§4.2, ADR-0299). A correction takes the occurred time of the observation it corrects, so a correction supplying one of its own is refused by `occurred_within` too, and the bound does not apply to the time it takes (ADR-0146).

**Nothing is edited.** A correction is a new observation naming the one it replaces in `corrects`. Every read of a kind, through the subject's collection or as a metric's source, sees only the observations nothing has corrected; `history` and `export` keep both (ADR-0095). A correction says a record was wrong. A later result says the thing changed, and is recorded as a new observation, not a correction, so the first result stays readable and a first-pass yield can be measured (ADR-0099). A gate that must pass on the latest result per item reads the latest one, as §6.10's example does. Erasure is the one exception to "nothing is edited", and removes only personal values.

**The erasure is reached, not written.** The subject's `erase` takes `forget` on every observation of such a kind in its collection, corrected ones included, after its own declared steps and cascades, in ascending id order, passing its own `reason`, as transitions it causes; it redacts its labels' notes, each label with a `redact` event of its own caused by the erasure, as `DESIGN.md` §8 has every object whose value an erasure redacts; neither needs a step saying so (ADR-0147, ADR-0148). *(Corrected 2026-10-14: this said the notes were redacted on the subject's own event, as no transition, so a label's version did not advance and its history showed nothing; the audit's write path A-01.)*, and check 39 counts an observation part as reached. `forget` may also be requested on one observation, which is how a personal value recorded about someone other than the subject is removed without erasing the subject (ADR-0096, ADR-0100, PRD D8).

**Labels.** Every type carries labels without declaring any. A label is an observation of the built-in kind `label`, with a `name`, normalised to lower case and trimmed, a name empty once normalised refused as `invalid input` (ADR-0161); an optional `note`, which is personal (ADR-0078's limit on free text); and `subject_state`, the subject's state when it was applied. The name is vocabulary, not personal, and erasure does not reach it, which is the known limit on free text (DESIGN.md §8, ADR-0106). Its occurred time is its recorded time, since a label records that someone noticed something then; where when a thing happened matters, the fact is an observation kind with `occurred within` (ADR-0106). Its `forget` redacts the note, so a note is erasable on a type that declares no `erase` of its own. Labelling is therefore the kind's `record`, `label.record`, requested with the `subject`, of any type, a `name` and an optional `note`, and offered by `availability(subject)` on every type (ADR-0099); `subject_state` is written by the recording and is not an input. Who may label is the upper layer's (PRD D6, ADR-0114).

**A label is readable only as a metric's source**, `<Type>.labels` in a `from` (§6.9), and naming one anywhere else — a guard, an invariant, a derivation or an outcome value — is a publish error (check 55). ADR-0082 names the first two. ADR-0095 closes the other two as well, because each would carry a label into a guard at one remove: a derivation the guard reads, or an attribute an outcome copied it into. A label becomes logic by promotion to a state, an observation kind or an attribute, which is a publish (DESIGN.md §5.11).

### 6.9 Metrics

```text
metric <name> version <n> {
  from      <binder> in <source> [split by <bucket>] [where <bool expression>]
  combine   <name> = <metric>, …                 # in place of from (below)
  by        <dimension> = <expression>, …          # a combined metric lists names only
  window on <timestamp expression>
  value     <expression>
  flag      <name> when <bool expression>
}
```

A **metric** is a declared formula across many objects, grouped and windowed as it declares; a formula over one object is a derived attribute (ADR-0084, PRD C1, PRD §5). It has either a `from` or a `combine`, and a `value`; `by`, `window on` and each `flag` are optional. A `combine` aggregates each input over every dimension its `by` does not name before combining them, and keeps `version` and `actor_kind` only when named; a row whose dimension has no value is counted under the absent value, never dropped; the inputs are joined over every group any of them has, an input with no rows in a group contributing its value over no rows (ADR-0122). An input whose `by` lacks a dimension the combination names contributes its one value to every group that differs only in that dimension, and a group that only such a broadcast input has gives no row (ADR-0146). A read judges this against the dimensions it keeps: an input having every kept dimension contributes its groups, and one lacking a kept dimension is broadcast (ADR-0124, ADR-0299). Binding a dimension a broadcast input lacks leaves that input whole, and one input has every dimension the combination names (check 56, ADR-0147).

```text
metric time_working version 1 {
  from      i in ServiceJob.intervals where i.state == ServiceJob.WORKING
  by        engineer = i.held(engineer), month = month(i.entered_at)
  window on i.entered_at
  value     median(i.duration)
  flag      slow when value > 10 days
}

metric inspection_pass_rate version 1 {
  from      r in InspectionResult where r.outcome != CheckOutcome.NOT_APPLICABLE
  by        engineer = r.subject.engineer
  window on r.occurred_at
  value     count(where r.outcome == CheckOutcome.PASS) * 1.000 / count()
  flag      low when value < 0.900
}
```

**The source** is one of eight, and a `from` naming anything else is a publish error (check 56):

| Source | One row per | Row members |
|---|---|---|
| `<Type>` | current object of the type or family | the type's members, `.id`, `.state`, `.open`, `.created_at`, `.created_by_kind`, `.recorded_from`, `.declaration_version`, and the object functions `o.entered_at(…)` and `o.time_in(…)`, and the collections `o.intervals`, `o.intervals(<member>)`, `o.transitions` and `o.attempts` |
| `<Kind>`, an observation kind | observation nothing has corrected | its fields, `.subject`, `.corrects`, `.occurred_at`, `.recorded_at`, `.recorded_by_kind`, `.declaration_version` |
| `<Type>.labels` | label on an object of the type | `.subject`, `.name`, `.subject_state`, `.occurred_at`, `.recorded_at`, `.recorded_by_kind`, `.declaration_version`; the note, being personal, is not readable |
| `<Type>.intervals` | span in one state | `.object`, `.state`, `.entered_at`, `.left_at`, `.duration`, `.entered_by_kind`, `.declaration_version`, `.legacy`, `.migrated`, `.corrected_by`, `.held(<member>)` |
| `<Type>.intervals(<member>)` | span holding one value of a tracked member | as above, with `.value` in place of `.state` |
| `<Type>.transitions` | event of a transition on the type | `.object`, `.transition`, `.from_state`, `.to_state`, `.completes`, `.returns`, `.occurred_at`, `.recorded_at`, `.actor_id`, `.actor_kind`, `.asserted`, `.overrides`, `.imported`, `.migrated`, `.redacted`, `.reason`, `.declaration_version`, `.held(<member>)` |
| `<Type>.attempts` | request that did not apply, an observing clause's would-be refusal, or a raised flag | `.object`, `.transition`, `.verdict`, `.clause`, `.remedy`, `.unknown`, `.enforced`, `.flagged`, `.actor_id`, `.actor_kind`, `.at`, `.declaration_version` |
| `<Type>.attempt_counts` | UTC day, object, and each combination of the members | `.day`, `.object`, `.transition`, `.verdict`, `.clause`, `.remedy`, `.actor_kind`, `.enforced`, `.flagged`, `.declaration_version`, `.count` |

`.duration` is a span's exit less its entry, a span still current running to `now`, with two rules for an object that has been in a `closed` or terminal state (ADR-0101, ADR-0146, ADR-0147, ADR-0148):
- **a member's span accrues only while its object is open**: its duration is the time within it that the object spent in states neither `closed` nor terminal, so an engineer still named on a job accrues nothing while the job is closed, whether the span is current, ends after the close, or outlasts a closed stretch the object reopened from, and a member's span with no open time has no duration, each state's category read under the installed version, a state it no longer declares counting as open (ADR-0299) *(decided by the author, 2026-10-04: it first stopped only a span still current, so a reassignment after the close credited the closed days retroactively)*;
- **a state's span keeps its exit less its entry**, a closed state's included, so time spent done is measured, but the span of the closed or terminal state the object is in now has no duration while it is current.

Open and closed are judged by occurred time, so no duration is ever negative. `time_in` is real elapsed time, not this rule's: every span in the state, a current one up to `now` (§8.3). *(Corrected 2026-10-04 by ADR-0147: this said `time_in` follows the rule, which read zero on a closed state and blocked a guard such as an auto-close a week after resolution; and its example read as if a span that had ended in a closed state had no duration.)* An aggregate leaves out a row whose body is absent, so time in a final state is never counted and an engineer still named on a closed job is not accruing time (ADR-0101). A group whose rows all lack a body is still reported, with the value its expression has over no rows, so a state objects sit in without accruing is told apart from one no object is in (ADR-0122, ADR-0123). The datasets are those of ADR-0083 and DESIGN.md §7; an attempt row holds the request's non-personal inputs and never a personal one (ADR-0105), and a metric reads none of them. The members ADR-0096 added answer the questions the PRD's use cases ask of them:

**A span split across the periods it covers** (ADR-0142). `from i in <Type>.intervals split by <bucket>`, or `intervals(<member>)`, with a bucket of `day`, `week`, `month`, `quarter` or `year`, makes each row one **piece** of a span: the part of it inside one UTC bucket, the span cut at every bucket boundary it crosses, each piece half-open, from its start up to and not including its end, so no piece of no length is made at a boundary (ADR-0146). A piece has every member of its span, and `.period`, the bucket it falls in, as the bucket function writes it, `.piece_start` and `.piece_end`, its bounds; its `.duration` is the piece's, a member's piece counting only the open time within it (ADR-0148), so `sum(i.duration)` by `i.period` is the time per period, and a span's raw exit less entry is `.left_at - .entered_at`, absent for a current span. The pieces cover the span's duration as above and no more, and a span with no duration is one piece, in the bucket it began, with none, and a span of zero length is one piece of zero duration, in the bucket it began (ADR-0147). `count()` counts a span once in each period it covers. A split metric's time is its pieces', so it declares no `window on`, and `over last` clips each piece to the window before anything reads it, a filter included, leaving out one with no part in it and keeping one of zero or no duration whose start lies in the window (ADR-0146, ADR-0299). A piece with no duration has its span's entry as `.piece_start` and no `.piece_end` (ADR-0299). Splitting any other source, `window on` beside a split, or reading `.period`, `.piece_start` or `.piece_end` without one is a publish error (check 56).
- `.held(<member>)` is, on a span, the value a tracked member held when the span began, after the writes of the transition that began it, read at that transition's position, and, on a transition, the value before the transition's own writes (ADR-0146), a correction's own row reading the corrected value (§6.4); on a span an import opened, a port's or a refresh's, it is the value the interval index holds at the entry, legacy intervals included, absent where none covers it (ADR-0147), and every other, a backdated one included, reads it at its transition's position (ADR-0299); so time in a state is attributed to whoever was assigned then, not to whoever is now, and a reassignment to whoever it took the object from; on a creation's transition row it is absent (UC-18, ADR-0106); A path in a dimension reads each object as it is now, and a set end is not tracked (PRD D11), so a split by one, such as a delivery's units' model, reports today's membership for every past span (ADR-0128, `edge-cases.md`).
- `.created_at` is when the creation happened, its occurred time, or for a port that could not date it the earliest time the port knows of, the object then being undated (§8.1), and `.created_by_kind` the kind of actor that created it, so work can be split by who created it (UC-16); `.recorded_from` is from when the object's record is continuous (DESIGN.md §11, ADR-0106);
- `.corrected_by`, on an interval row, is the event of the last correction, in log order, that changed its value or its `.held`, absent where none did (§6.4, ADR-0147, ADR-0299), and `.migrated` is true on a span a publish opened, at an object's migration or at the publish event, entered by the publishing actor's kind under the new version, which the standard metrics count, the time in it being real (ADR-0146, ADR-0147);
- `.imported` marks the import's events, which keep the provenance `asserted` that ADR-0015 requires, so an override count can exclude them (UC-3);
- on an attempt, `.enforced` marks a request refused and `.flagged` a `flag` clause raised; an `observe` clause's would-be refusal is neither. A flag or a would-be refusal is a row of the type whose clause failed, and its `.object`, `.transition` and `.clause` are that transition's, so a flag a part's creation raises inside its whole's request is a row of the part's type; a refusal is one row of the requested transition, carrying the clause its verdict names, the first invariant named for a refusal of violated invariants (ADR-0147), so a refused call counts under the transition requested (DESIGN.md §5.5; `metric-scenarios.md` §12). *(Corrected 2026-09-30, the day it was written: it first gave a refusal's row to the type whose clause failed.)*
- `.transition` is compared with a transition's name written as a string, `t.transition == "approve"`, which must name a transition of the type (check 56), since a misspelt name would select nothing, silently;
- `.reason` is the reason an override carries: an assertion's `reason` input, which check 29 requires to be a declared enum; an `admit`'s enum member (§6.6); or, on an erasure's events, the fixed value `erasure`, since an erasure's own reason is free text that may name the person. Free text is never a dimension, since it groups nothing and may hold personal data (UC-3, ADR-0105, ADR-0106);
- `.redacted` marks the event an erasure records on an object the taint analysis reached, which the standard metrics leave out as they leave out imports and migrations, except `override_counts` where it carries an admission (§6.4, ADR-0105);
- `.overrides` is true on an override's event: an assertion's, and any event that records an admission — an assertion's, an erasure's, or a publish's `admit` (ADR-0105);
- `.migrated` marks a publish's migration events, which are not flow either (ADR-0101);
- `.open` is true while the object's current state is neither `closed` nor terminal (§1); `.completes` marks every transition from an open state into a closed or terminal one, which is what throughput and cycle time count, each state's category read under the installed version, as a span's open time is (ADR-0299), and `.returns` a transition that changes state into one the object held before, fixed when its event is recorded, over every interval the index held then, legacy ones included, a span a migration opened counting as the state it entered, which is rework; a span keeps the state it recorded, read under the version that recorded it, a removed state included (ADR-0147) — an `act` is never one (ADR-0098, ADR-0101, ADR-0106);
- `.actor_id` is the requesting actor's id on a transition or attempt row, and `<reference>.actor_id` reads the `actor` identity of the object a reference names, so "someone other than the assignee acted" is `t.actor_id != t.held(engineer).actor_id` (ADR-0098). Acting means requesting a transition on the object; a recording on it is counted by the kind's own `.recorded_by_kind` (ADR-0106);
- every source's rows carry `.declaration_version`, so any metric can be split by version (PRD M3);
- `<Type>.attempt_counts` holds the attempt log's daily counts per object, which are kept permanently while its rows are pruned after the deployment's retention period, so refusals can be counted per week over the whole history (PRD T3, UC-2). A refused creation has no object, and is counted under an absent object. A tracked member is the state, an enum attribute or a singular stored relationship end, and `intervals(<member>)` naming anything else is a publish error (check 58). A personal enum is tracked, and erasure redacts its values in the interval index as in the events; as a personal value, no metric reads it (ADR-0096, ADR-0106).

**Dimensions** are expressions over the binder: a path of at most two hops, which is as far as any guard in the first consumer reaches (DESIGN.md §5.7), a kind of actor, a declaration version, or a time bucket — `day`, `week`, `month`, `quarter` or `year` of a timestamp, in UTC calendar time whatever a session's time zone, a week being the ISO 8601 week that begins on Monday, each bucket a string, `YYYY-MM-DD`, `YYYY-Www` of the ISO week-year, `YYYY-MM`, `YYYY-Qn` or `YYYY` (ADR-0106, ADR-0146); a `date` is bucketed by its own calendar, and a window places it at the start of its day, UTC (ADR-0145). **Every metric has the dimensions `version` and `actor_kind`** unless it declares them, taken from its rows — the declaration version, and the kind of actor that created the object, entered the interval, requested the transition or attempt, or recorded the observation or label — and a combined metric has them only where its `by` names them (ADR-0122) (PRD M3, M4, UC-16, ADR-0106). A legacy row whose record names no actor has the kind `unknown`. A hop is a reference followed, the final attribute read being none, and a path's hops are counted from the row's object, so `.object` on a dataset row, and `.subject` on an observation's or a label's, is not a hop (ADR-0147), and a dimension path longer than two hops is a publish error (check 56). **A set-valued dimension** — a path through a set, such as a delivery's configurations — counts the row once under each distinct value its path reaches: once under each member where the path ends at the set, and once under a value two members reach where it goes past it, as `units.model` does (ADR-0098, ADR-0123, PRD UC-1). A member whose path reaches no value counts the row under the absent value too. Two set-valued dimensions through one set are taken per member, never crossed, so a delivery of an arm of one model at one site and a rover of another at a second counts under each pair one unit reaches and not under the other two; two through different sets are a publish error (check 56, ADR-0146). A dimension whose value names an actor is **marked** in the declaration a reader reads, so an upper layer can put reads that keep it behind its own door (PRD T7, ADR-0114). It names an actor where its value is an object of a type that marks an `actor` identity, or that object's `.id`, a tracked reference's value in an interval of it included; an `.actor_id`; or an `identity` attribute reached through single references from the row's object, a dataset row's `.object` or an observation's or label's `.subject` (ADR-0147, ADR-0299). A combined metric's dimensions are its inputs', marked there, so binding one is refused as binding the input's would be (ADR-0299).

**The value** combines aggregates arithmetically. In a metric the aggregates range over the rows of one group, so they take no binder of their own: `count()`, `count(where <filter>)`, and `sum`, `min`, `max`, `avg` and `median` of a body, and `percentile(<p>, <body>)`, and `count(distinct <body>)`, which counts distinct values, so "how many jobs carry the label" counts jobs rather than labels. Each aggregate reads the rows of its group where its own body is present, as SQL leaves out a null, and `count()` counts rows (ADR-0146). `percentile(p, …)` is **nearest-rank**: the smallest value whose rank in the group, ascending, is at least `p × n`, that rank being the smallest integer at least `p × n`, computed exactly and passed to either backend as an integer, selected by row number on both backends, rows of equal value kept apart as rows, so both give the same value, `p` being a literal (ADR-0147), and a `p` outside `(0, 1]` being a publish error (check 56, ADR-0146); `median` is `percentile(0.5, …)`, the lower middle of an even count. `avg` keeps its body's type: an average duration is a duration and an average amount an amount of its currency, rounded half to even, and the average of decimals a decimal of their type; the average of integers is a `decimal(19,6)`, as a quotient of like quantities is (ADR-0106, ADR-0139). **A row's own flow data is a collection** an aggregate in the row may range over — `o.intervals(engineer)`, `o.transitions` — which is how a per-object measure is summarised across objects: handoffs per job are `avg(count(i in o.intervals(engineer) where i.value is not null) - 1)` (ADR-0098). So is a collection of the object a row belongs to — an observation's or a label's subject, an interval's or a transition's object — as a guard on that object would read it: its observation kinds, set ends, intervals and transitions, within the two-hop limit of a path, so a first result is `none(s in r.subject.pdi_results where s.unit == r.unit and s.check == r.check and s.recorded_at < r.recorded_at)` (ADR-0128). `avg`, `median`, `percentile` and the time buckets exist in a metric alone, and one used anywhere else is a publish error (check 56). §8.3's arithmetic applies unchanged, which is why the pass rate above multiplies by `1.000`: `int / int` truncates toward zero at the operator, inside a metric as everywhere, exactness concerning only the rounding, which happens once (ADR-0147). A metric's value is rounded half to even to the scale of its expression's type, as a `set` of it would be: three places for that pass rate, six for a quotient of two like quantities (ADR-0128). It is computed exactly and rounded once, at the end, so neither an `avg` within it nor a combined metric's inputs are rounded first; a `sum` is not bounded by its element's precision; and a duration's resolution is the second, a timestamp being held to the second, the engine reading its clock truncated to the whole second, so a duration is whole seconds and exact (ADR-0146, ADR-0147, ADR-0299).

**A flag** is a named condition over `value` and the dimensions, declared once so that a scheduler or an agent queries the flag rather than restating the threshold (PRD C2). It is evaluated on the rounded value, as a guard compares it, on each group of the dimensions `by` declares, whatever a read keeps, over the rows the read selects, bound, windowed and filtered, and a read returns each flag raised with the group it was raised on, on the one page that holds every group (`library-api.md` §6, ADR-0299); a flag reads `version` or `actor_kind` only where `by` names it (ADR-0147); a flag whose condition is `unknown`, as over a group whose value is, is not raised and is reported as unknown (§8.2, ADR-0146). A business exception across many objects is a flag (DESIGN.md §5.12).

**Who may read a metric is not declared** (ADR-0114, superseding ADR-0112). An upper layer decides who may read which metric, and which may keep a dimension that names a person, bind one or filter on the value it reads, each of which gives a person's figure (D451), and narrows any read with `filter`.

**A derived attribute in a row counts every object it reads**, as everywhere it is read, so a metric over a derived stock count counts every unit (ADR-0098, ADR-0114).

**Personal values stay out.** A metric reads no personal attribute or field — in its filter, a `count(where …)`, a `count(distinct …)`, a dimension, a flag or its value — and one that does is a publish error (check 56). It counts rows, and erasure removes no row and changes no value a metric reads, so every count over what was recorded before an erasure is the same after it (PRD UC-17, ADR-0106), and erasure needs nothing from any metric. The erasure's own events are rows like others: its `erase` request is a transition, and the events it records on other objects are `.redacted` (above).

**A metric is computed on read over every row its source and filter select**, stores nothing, and is retroactive by construction (DESIGN.md §5.12). Every reader of a definition over the same filter gets the same value (PRD C2), and a reader an upper layer limits to part of the data gets the value over the rows its filter selects (PRD M2, T5, ADR-0114). **Each row also reports `gaps`**, the objects for which it read something from before what their record vouches for — a window beginning before the `.recorded_from` of an object that existed then, its `.created_at` earlier, an interval that began before it, an undated `.created_at`, or a member read from before its tracking began, a piece having its span's gap (ADR-0146) — and the result says whether any row has one, so a reader over a silent stretch of legacy history is told so (DESIGN.md §5.12, ADR-0106). A `filter` passed to `metric()` narrows the rows before they are aggregated. A declared metric and a type's standard ones (DESIGN.md §5.12, §5.13) are read the same way, by `metric()` and in the rule set.

**In a guard**, a metric is referenced with its dimension values bound from the object, the inputs and any loop binder in scope — so a delivery's guard can read each unit's model's rate inside `all(u in units: …)` — and optionally a window and a freshness bound:

```text
require pass_rate: metric(inspection_pass_rate, engineer := engineer, over last 30 days) >= 0.900 because dependent
```

- `over last <duration>` restricts the rows to those whose `window on` timestamp falls within that long before `now`, from `now` less the duration to `now`, both included, and a row whose timestamp is absent is in no window (ADR-0139); `over last` on a metric that declares no `window on` is a publish error (check 56), except on a metric that splits its spans, whose window clips its pieces (ADR-0142), and on a combined metric whose every input declares one, splits, or is a combined metric whose own inputs do (ADR-0147), where the window selects each input's rows by its own and the inputs combine over them (ADR-0124, ADR-0128).
- A declared dimension the reference does not bind is aggregated over: the value is computed over every row matching the bound ones. So a guard can read a monthly metric over its window without a second definition (PRD C2).
- The result has the value's type, and is `unknown` where no row matches and the value divides by a count of zero (§8.2), so a guard over a metric with no data is unsatisfied and says `unknown`.
- A dimension bound to a value that is `unknown`, such as the engineer of a job that has none, leaves the metric `unknown`, rather than reading the rows whose dimension is absent, which a reader asks for by keeping the dimension (ADR-0139).
- A refusal by the clause carries the value in the verdict's `consulted` (PRD UC-10). The clause, which the verdict names, holds the threshold. The attempt log records the value too, so a refused decision re-evaluates from the record as an applied one does (ADR-0096, PRD UC-10).
- A metric in a guard is computed over every row its source holds, as a type-scan guard reads every object of its type. The value and its as-of time are recorded on the event, and every later reader is shown them (ADR-0084, ADR-0114).
- It reads the store as the request found it, its window ending at the request's `now` (`DESIGN.md` §6; ADR-0084, ADR-0299). Its arguments are resolved over that store and again over the request's own state, which differ only where the request wrote what an argument reads. An argument that reads a value an outcome applied earlier in the same request writes is a publish error (check 61): an input a caller binds from what its own outcome sets, in a transition reached by a `call` or `create`, at any depth, or a member that a caller's or a whole's outcome wrote before a call or a cascade reached the guard. A transition's own writes are not such a value, since they follow its guards (ADR-0147, ADR-0299).
- `fresh <duration>`, written last, bounds the value's age; a guard's metric is computed as the request is decided, so `fresh` never refuses it (ADR-0299).

**`metric(…)` is usable only in a `require` clause** of a `create`, `do` or `act`, and anywhere else — an invariant, a derivation, an outcome value or another metric — is a publish error (check 56). ADR-0084 rules out the invariant. The rest would carry the value past the two rules that make a metric guard sound: its arguments resolved twice, and its value recorded on the event. Where a sweepable transition or a person's judgement needs the value, a declared transition writes it into an attribute and guards read the attribute (ADR-0084 §7). A transition with a metric guard is not sweepable, and the publish report says so (§10). **A norm observed in history** that a business-exception condition compares against, such as the usual time a kind of work waits, is held the same way: an attribute, on a catalogue object per state or kind of work, which an upper-layer job or a person refreshes from the metric by a declared transition, so the condition reads a value on the record (ADR-0113, PRD M7).

**A reader reads a metric as a guard does** (ADR-0098), with one difference in what it gets back. `metric()` takes the same arguments a guard's reference does — dimension values to bind and an `over last` window — and a `filter`, a boolean expression over the declaration's own binder that narrows the rows before they are aggregated. A guard needs one value, so it aggregates over every dimension it leaves unbound. A reader keeps every declared dimension by default and gets one row per group, and may name the dimensions to keep with `keep`, aggregating over the rest (ADR-0101). A combined metric has no rows, so it is read by aggregating each input over the rows the read selects to the dimensions it keeps, and combining after, never by aggregating combined values, since a rate of rates is not a rate (ADR-0124). A `filter` on a combined metric is refused, since it has no binder to read; a reader narrows the inputs instead, reading each with its own filter and combining them (ADR-0146). A reader's `over` on a metric a guard's `over last` could not window is refused as invalid, as a guard's is at publish, a combined metric being judged through its inputs (ADR-0147, ADR-0299). So a screen, an agent and a rule read one value from one definition over the same data, and the person a guard refused can read the value it was decided on. A reader asking which jobs changed hands gets one row per job (PRD C2, UC-10, UC-11, UC-18).

### 6.10 Assignment

```text
type User version 1 {
  tracking record
  states   ACTIVE category live, LEFT category closed terminal
  attr     login identity actor human unique
  create add -> ACTIVE accepts login { }
  do leave ACTIVE -> LEFT {
    require no_open_jobs: none(j in ServiceJob where j.engineer == this
                                              and j.state.category != closed)   because dependent
  }
}

type Agent version 1 {
  tracking record
  states   ACTIVE category live, REVOKED category closed terminal
  attr     key_id identity actor agent unique
  attr     name   string
  create issue -> ACTIVE accepts key_id, name { }
  do revoke ACTIVE -> REVOKED { }
}

type ServiceJob version 2 {
  tracking record
  states   OPEN category inbound, WORKING category live,
           DONE category closed terminal
  ref      engineer : User assignee
  attr     photo file?
  create open -> OPEN accepts engineer {
    require active: inputs.engineer.state == User.ACTIVE because self_serviceable
  }
  act reassign at { OPEN, WORKING } accepts engineer {
    require active: inputs.engineer.state == User.ACTIVE because self_serviceable
  }
  do start OPEN -> WORKING backdatable within 2 days {
  }
  do finish WORKING -> DONE accepts photo {
    require none_failed: none(r in inspections where r.outcome == CheckOutcome.FAIL
                                and none(s in inspections where s.check == r.check
                                                            and s.recorded_at > r.recorded_at))
    require photo_taken: inputs.photo is not null observe because self_serviceable
  }
}
```

**`assignee`** marks a singular stored `ref` as the object's responsibility: who is answerable for it at a given time, as distinct from whoever acts on it (ADR-0086, PRD D10). Its target type marks exactly one `identity` attribute **`actor`**, holding the actor's id, so the engine can tell when someone other than the assignee acts. No guard compares it with who is asking: requiring the assignee to act is the upper layer's, which reads the object and sends the version it read (DESIGN.md §5.8, ADR-0114). `assignee` on a set-valued `ref`, a `part`, an `owner` or an end that does not store its value (§3.3), or on a reference whose target does not mark exactly one `actor` attribute, is a publish error, and so is `actor` on an attribute that is not `identity` (check 59). A type may mark more than one reference, such as an engineer-of-record and a reviewer, and each is a separate dimension named by its reference.

**Each kind of actor is its own type** (ADR-0110). `User` holds people and `Agent` holds agents, each naming its kind on its actor identity, so a request's kind is its type's and no caller can claim another. The first consumer keeps its agents as users with the role `AGENT`; the port makes each one an `Agent`, so an agent cannot be named engineer-of-record at all, since `engineer` references a `User`. **A declaration holds no roles**, the requester's or anyone else's (ADR-0114): a person's roles, and so who may be assigned which work, stay in the upper layer's user system, and `User` holds only who the person is. Where that system owns the people, as the first consumer's does, `User` is externally owned and kept in step by a sync (ADR-0080): only the sync requests `add`, `rename` and `leave`, which the upper layer ensures, since the engine evaluates no actor (ADR-0114). The flow format's `people` module declares it so (`flow-format/examples/people.yaml`); this text keeps the two transitions the example needs.

**The marking adds no write path.** Assignment is whatever declared transitions write the reference, each with its own guards over the data, such as `reassign`'s that the engineer is still active; who may assign, and who may be assigned, are the upper layer's (ADR-0114). Every singular stored reference has intervals from its object's creation, absence included, marked or not (DESIGN.md §5.2), so a marking added in a later version reads assignment history back to the first. What the marking adds is the standard assignment metrics over that reference (DESIGN.md §5.13).

`finish` shows the other constructs in place: `none_failed` reads the observations of §6.8, `photo_taken` is on trial (§5.1), and `start` may be recorded up to two days late (§4.2).


### 6.11 The standard metrics

Every concrete type has these without declaring any, an abstract base having none and declaring none, a figure over a whole family being a combined metric over its subtypes' (ADR-0148), and every assignee reference has the second table's (PRD M1, M6, ADR-0098). They are declarations like any other, given here over a type parameter `<T>` and, for assignment, a reference parameter `<r>`; the block after the tables instantiates them for `ServiceJob` and its `engineer`, and the checker runs it as it runs every example. Each is read by name — `<T>.<name>`, or `<T>.<name>.<r>` for an assignment metric — through `metric()` and the metrics tool, and printed with the type in the rule set. A declared metric is named without a type and a standard one with its type, so the two never collide.

| Name | Source and filter | Dimensions | Window on | Value |
|---|---|---|---|---|
| `time_in_state` | `i in <T>.intervals` | `state = i.state`, `month = month(i.entered_at)` | `i.entered_at` | `median(i.duration)` |
| `time_in_state_p80` | as `time_in_state` | as `time_in_state` | as `time_in_state` | `percentile(0.8, i.duration)` |
| `throughput` | `t in <T>.transitions where t.completes and not t.imported and not t.migrated` | `state = t.to_state`, `week = week(t.occurred_at)`, `actor_kind = t.actor_kind` | `t.occurred_at` | `count()` |
| `work_in_progress` | `o in <T> where o.open` | `state = o.state` | none | `count()` |
| `oldest_open` | `o in <T> where o.open` | `state = o.state` | none | `max(now - o.entered_at(state))` |
| `transition_counts` | `t in <T>.transitions where not t.imported and not t.migrated and not t.redacted` | `transition = t.transition`, `week = week(t.occurred_at)`, `version = t.declaration_version`, `actor_kind = t.actor_kind` | `t.occurred_at` | `count()` |
| `refusals` | `a in <T>.attempt_counts where a.enforced` | `transition = a.transition`, `clause = a.clause`, `remedy = a.remedy`, `week = week(a.day)`, `version = a.declaration_version`, `actor_kind = a.actor_kind` | `a.day` | `sum(a.count)` |
| `flags_raised` | `a in <T>.attempt_counts where a.flagged` | `transition = a.transition`, `clause = a.clause`, `remedy = a.remedy`, `week = week(a.day)`, `version = a.declaration_version`, `actor_kind = a.actor_kind` | `a.day` | `sum(a.count)` |
| `refusal_rate` | `combine refused = <T>.refusals, applied = <T>.transition_counts` | `transition`, `clause`, `week`, `version`, `actor_kind` | its inputs' | `refused * 1.000 / (refused + applied)` |
| `override_counts` | `t in <T>.transitions where t.overrides and not t.imported` | `state = t.to_state`, `reason = t.reason`, `week = week(t.occurred_at)` | `t.occurred_at` | `count()` |
| `rework` | `t in <T>.transitions where t.returns and not t.imported and not t.migrated` | `state = t.to_state`, `week = week(t.occurred_at)` | `t.occurred_at` | `count()` |

| Name | Source and filter | Dimensions | Window on | Value |
|---|---|---|---|---|
| `open_work` | `o in <T> where o.open` | `assignee = o.<r>` | none | `count()` |
| `time_unassigned` | `i in <T>.intervals(<r>) where i.value is null` | `month = month(i.entered_at)` | `i.entered_at` | `median(i.duration)` |
| `time_to_first_assignment` | `o in <T> where any(i in o.intervals(<r>) where i.value is not null)` | `month = month(o.created_at)` | `o.created_at` | `median(min(i in o.intervals(<r>) where i.value is not null: i.entered_at) - o.created_at)` |
| `time_with_assignee` | `i in <T>.intervals(<r>) where i.value is not null` | `assignee = i.value` | `i.entered_at` | `sum(i.duration)` |
| `cycle_time_by_assignee` | `t in <T>.transitions where t.completes and not t.imported and not t.migrated` | `assignee = t.held(<r>)`, `state = t.to_state`, `month = month(t.occurred_at)` | `t.occurred_at` | `median(t.occurred_at - t.object.created_at)` |
| `time_in_state_by_holder` | `i in <T>.intervals` | `state = i.state`, `assignee = i.held(<r>)` | `i.entered_at` | `median(i.duration)` |
| `handoffs` | `o in <T> where any(i in o.intervals(<r>) where i.value is not null)` | `month = month(o.created_at)` | `o.created_at` | `avg(count(i in o.intervals(<r>) where i.value is not null) - 1)` |
| `reassigned_back` | `o in <T>` | `month = month(o.created_at)` | `o.created_at` | `count(where count(distinct i in o.intervals(<r>) where i.value is not null: i.value) < count(i in o.intervals(<r>) where i.value is not null))` |
| `acted_by_non_assignee` | `t in <T>.transitions where t.held(<r>) is not null and not t.imported and not t.migrated and not t.redacted` | `transition = t.transition` | `t.occurred_at` | `count(where t.actor_id != t.held(<r>).actor_id) * 1.000 / count()` |
| `handoffs_by_object` | `o in <T>` | `object = o.id` | none | `sum(count(i in o.intervals(<r>) where i.value is not null) - 1)`; flag `changed_hands_more_than_once when value > 1` |
| `returns_by_object` | `o in <T>` | `object = o.id` | none | `sum(count(i in o.intervals(<r>) where i.value is not null) - count(distinct i in o.intervals(<r>) where i.value is not null: i.value))`; flag `returned_to_earlier when value > 0` |

**Every standard metric has the dimensions `version` and `actor_kind`**, as every metric does (§6.9), written out here, which a reader drops with `keep` to aggregate over them, since a reader keeps the dimensions a metric declares by default (ADR-0299); a combined one has them only where its `by` names them, as `refusal_rate` does (§6.9; PRD M3, M4, ADR-0101, ADR-0106). **None counts the import's events, a publish's migrations or an erasure's redactions of other objects**, which are the port, the publish and the erasure, not the flow: a ported object's history enters through its legacy intervals, marked as such. The one exception is `override_counts`, which counts a migration that records a publish's `admit` and a redaction that records an erasure's admission, since each admission is an override (ADR-0105). `throughput` and `cycle_time_by_assignee` keep the state entered, so a cancellation and a finish are counted apart and a reader chooses which closed states are success (ADR-0106). `handoffs_by_object` and `returns_by_object` name the objects, so `metric()` returns the jobs that changed hands more than once or went back to an earlier assignee, with the flag saying which (PRD UC-18). `acted_by_non_assignee` reads `.actor_id` against the assignee's `actor` identity, which check 59 guarantees the target type marks. **A standard metric whose rows carry a time windows on it**, so `over last` and a reader's `over` take the rows of a window ending now: the time its month or week dimension buckets, or else its row's own time (ADR-0303 decision 4). `work_in_progress`, `oldest_open`, `open_work`, `handoffs_by_object` and `returns_by_object` count what is open now, declare none, and `over last` on one is a publish error (check 56); `refusal_rate` is windowed through its inputs.

The same definitions for `ServiceJob` and its `engineer`, named here without the `ServiceJob.` prefix and, for the assignment metrics, the `.engineer` suffix:

```text
metric time_in_state version 1 {
  from      i in ServiceJob.intervals
  by        state = i.state, month = month(i.entered_at), version = i.declaration_version, actor_kind = i.entered_by_kind
  window on i.entered_at
  value     median(i.duration)
}

metric time_in_state_p80 version 1 {
  from      i in ServiceJob.intervals
  by        state = i.state, month = month(i.entered_at), version = i.declaration_version, actor_kind = i.entered_by_kind
  window on i.entered_at
  value     percentile(0.8, i.duration)
}

metric throughput version 1 {
  from      t in ServiceJob.transitions where t.completes and not t.imported and not t.migrated
  by        state = t.to_state, week = week(t.occurred_at), version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     count()
}

metric work_in_progress version 1 {
  from      o in ServiceJob where o.open
  by        state = o.state, version = o.declaration_version, actor_kind = o.created_by_kind
  value     count()
}

metric oldest_open version 1 {
  from      o in ServiceJob where o.open
  by        state = o.state, version = o.declaration_version, actor_kind = o.created_by_kind
  value     max(now - o.entered_at(state))
}

metric transition_counts version 1 {
  from      t in ServiceJob.transitions where not t.imported and not t.migrated and not t.redacted
  by        transition = t.transition, week = week(t.occurred_at), version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     count()
}

metric refusals version 1 {
  from      a in ServiceJob.attempt_counts where a.enforced
  by        transition = a.transition, clause = a.clause, remedy = a.remedy, week = week(a.day), version = a.declaration_version, actor_kind = a.actor_kind
  window on a.day
  value     sum(a.count)
}

metric flags_raised version 1 {
  from      a in ServiceJob.attempt_counts where a.flagged
  by        transition = a.transition, clause = a.clause, remedy = a.remedy, week = week(a.day), version = a.declaration_version, actor_kind = a.actor_kind
  window on a.day
  value     sum(a.count)
}

metric refusal_rate version 1 {
  combine   refused = ServiceJob.refusals, applied = ServiceJob.transition_counts
  by        transition, clause, week, version, actor_kind
  value     refused * 1.000 / (refused + applied)
}

metric override_counts version 1 {
  from      t in ServiceJob.transitions where t.overrides and not t.imported
  by        state = t.to_state, reason = t.reason, week = week(t.occurred_at), version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     count()
}

metric rework version 1 {
  from      t in ServiceJob.transitions where t.returns and not t.imported and not t.migrated
  by        state = t.to_state, week = week(t.occurred_at), version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     count()
}

metric open_work version 1 {
  from      o in ServiceJob where o.open
  by        assignee = o.engineer, version = o.declaration_version, actor_kind = o.created_by_kind
  value     count()
}

metric time_unassigned version 1 {
  from      i in ServiceJob.intervals(engineer) where i.value is null
  by        month = month(i.entered_at), version = i.declaration_version, actor_kind = i.entered_by_kind
  window on i.entered_at
  value     median(i.duration)
}

metric time_to_first_assignment version 1 {
  from      o in ServiceJob where any(i in o.intervals(engineer) where i.value is not null)
  by        month = month(o.created_at), version = o.declaration_version, actor_kind = o.created_by_kind
  window on o.created_at
  value     median(min(i in o.intervals(engineer) where i.value is not null: i.entered_at) - o.created_at)
}

metric time_with_assignee version 1 {
  from      i in ServiceJob.intervals(engineer) where i.value is not null
  by        assignee = i.value, version = i.declaration_version, actor_kind = i.entered_by_kind
  window on i.entered_at
  value     sum(i.duration)
}

metric cycle_time_by_assignee version 1 {
  from      t in ServiceJob.transitions where t.completes and not t.imported and not t.migrated
  by        assignee = t.held(engineer), state = t.to_state, month = month(t.occurred_at), version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     median(t.occurred_at - t.object.created_at)
}

metric time_in_state_by_holder version 1 {
  from      i in ServiceJob.intervals
  by        state = i.state, assignee = i.held(engineer), version = i.declaration_version, actor_kind = i.entered_by_kind
  window on i.entered_at
  value     median(i.duration)
}

metric handoffs version 1 {
  from      o in ServiceJob where any(i in o.intervals(engineer) where i.value is not null)
  by        month = month(o.created_at), version = o.declaration_version, actor_kind = o.created_by_kind
  window on o.created_at
  value     avg(count(i in o.intervals(engineer) where i.value is not null) - 1)
}

metric reassigned_back version 1 {
  from      o in ServiceJob
  by        month = month(o.created_at), version = o.declaration_version, actor_kind = o.created_by_kind
  window on o.created_at
  value     count(where count(distinct i in o.intervals(engineer) where i.value is not null: i.value)
                  < count(i in o.intervals(engineer) where i.value is not null))
}

metric acted_by_non_assignee version 1 {
  from      t in ServiceJob.transitions where t.held(engineer) is not null and not t.imported and not t.migrated
                                         and not t.redacted
  by        transition = t.transition, version = t.declaration_version, actor_kind = t.actor_kind
  window on t.occurred_at
  value     count(where t.actor_id != t.held(engineer).actor_id) * 1.000 / count()
}

metric handoffs_by_object version 1 {
  from      o in ServiceJob
  by        object = o.id, version = o.declaration_version, actor_kind = o.created_by_kind
  value     sum(count(i in o.intervals(engineer) where i.value is not null) - 1)
  flag      changed_hands_more_than_once when value > 1
}

metric returns_by_object version 1 {
  from      o in ServiceJob
  by        object = o.id, version = o.declaration_version, actor_kind = o.created_by_kind
  value     sum(count(i in o.intervals(engineer) where i.value is not null)
                - count(distinct i in o.intervals(engineer) where i.value is not null: i.value))
  flag      returned_to_earlier when value > 0
}
```

## 7. Quantity tracking

```text
type Order version 1 {
  tracking record
  states   PLACED category live, SHIPPED category closed terminal

  attr placed_at timestamp

  create place -> PLACED accepts placed_at {
    input stock : Stock
    input qty   : int
    call inputs.stock.reserve(qty := inputs.qty)
  }
  do ship PLACED -> SHIPPED { }
}

type Stock version 1 {
  tracking quantity
  states   ACTIVE category live, CLOSED category closed terminal

  ref     model : ProductModel inverse stock
  counter on_hand  indexed
  counter reserved indexed

  derive available = on_hand - reserved indexed
  invariant reserved_bounded: reserved >= 0 and reserved <= on_hand

  create open -> ACTIVE accepts model {
  }
  act reserve at ACTIVE only via Order.place {
    input qty : int
    require enough: on_hand - reserved >= inputs.qty because dependent
    set reserved := reserved + inputs.qty
  }
  do close ACTIVE -> CLOSED {
    require empty: on_hand == 0 because dependent
  }
}
```

A `quantity` type declares at least one `counter`. A `derive` may be `indexed` when it reads only stored indexed attributes of the same object and no clock, which is what makes a low-stock query possible. *(As built, 2026-10-21: a query filters on any derived attribute, computing it for each object it reads, and `indexed` lets a rule's type scan read one (check 7); the index that would make the query cheap is `storage-schema.md` §3.4's design, not yet built.)*

`reserved_bounded` is a **local** invariant, reading only this object.

## 8. Expressions and types

### 8.1 The types

Every attribute type of §3.1, and four more that only expressions have, plus `invariant`:

| Type | Values | Members |
|---|---|---|
| a **reference** | an object of a named type | `.id`, and every attribute, counter, derivation and relationship end that type declares |
| **`state`** | a member of one machine's state set | `.category` |
| **`category`** | one of the declared categories | none |
| **`verdict`** | what an evaluator returns | none; usable only as a whole guard clause, or under a single `not` (check 24) |

`invariant` is the type of a name in an `admits` input. `identity` is an ordinary scalar, the type of `.id` and of `actor.id`, which is why an approver is stored in one.

**A member of a family satisfies its base's type** wherever a reference type is expected — an input, a relationship end, a `create` argument — so a machine shared by two payment types may pass `this` to something declared over their common base. Nothing goes the other way: a base-typed value does not satisfy a subtype.

**Every object has `.state`**, of type `state`, alongside its declared members and counting as one wherever a rule says *member* — the swap test of §3.4 and the resolution order of §9.2 both reach it. It is readable, never writable, and always available to a query filter and a type-scan without being marked `indexed`. The same holds for a stored relationship end, which the store indexes because it is how the object is found. `indexed` is therefore a marking for attributes, counters and derivations only.

**Every object also has `.created_at`**, a `timestamp`, and **`.created_by_kind`**, the kind of actor whose request created it, both taken from its creation event, or from the import mapping for an object ported from the legacy system (`publish-and-import.md` §4), and readable wherever `.state` is (ADR-0096). `.created_at` is when the creation **happened**: the event's occurred time for a backdated creation, the legacy creation where the port supplies one, and otherwise the earliest time the port knows of the object, or the port itself, the object then being **undated**, so a measure from its `.created_at` counts it as a gap rather than reporting a short cycle (ADR-0106). A member declared as `id`, `state`, `created_at` or `created_by_kind` would shadow one of them, and is a publish error (check 33). They are what a cycle time is measured from and what work is split by when people and agents both create it.

**Every object also has `.open`**, a `bool`, true while its current state is neither `closed` nor terminal (§1), so reopened work is open again, which is what work in progress and the oldest open work count (ADR-0106). `entered_at(state)` is when it entered its current state, so "oldest in its current state" can be filtered and ordered by one query (ADR-0098, PRD UC-1). **Every mirror object also has `.imported_at`**, the time its last import wrote it, which a guard reading a mirror may bound: `require fresh: customer.imported_at + 1 h >= now because temporal` (ADR-0100). *(Withdrawn 2026-10-16 by ADR-0210 decision 3: no store kept it, and "the last import that wrote it" meant the last that changed it, which no freshness guard can use; the checkers refuse reading it and keep the name.)* A member declared as `open` or `imported_at` would shadow one of these, and is a publish error (check 33).

**Literals.** A state of another type is `<Type>.<STATE>`; an enum member is `<Enum>.<MEMBER>`; an invariant on another type, which only `may admit` and an `admits` argument name, is `<Type>.<invariant>`. All three are qualified for the same reason, that a bare name would be ambiguous across declarations. A kind of actor may be qualified too, `ActorKind.agent`, which no member hides (ADR-0269). A bare state name of *this* type's machine is legal and resolves by §9.2. A category is written bare, since categories are one global vocabulary. Also `42`, `19.99`, `30 min`, `USD 19.99`, `"text"`, `true`, `false`, `{A, B}`. A bare number with no point is an `int`, and one past 64 bits has no value: a publish refuses it (check 24), and a reader's filter holding it is refused `malformed_filter`, so the least `int` is written `-9223372036854775807 - 1`. *(Corrected 2026-10-15: it was read as a decimal of scale 0; the values audit's L3.)* One with a point is a `decimal`, and it takes the scale of whatever it is compared or combined with, so `balance > 0.5` types against a `decimal(10,4)` without the literal having to be written to four places. A literal with more places than its partner keeps them in a comparison, which reads it exactly, so `value < 0.9005` holds for a value of `0.900`; only a sum or a difference refuses one (check 24, ADR-0299).

`actor` is readable in an **outcome value** only, to record who acted: `.id` of type `identity`, `.kind` of the built-in type `actor_kind`, whose values `human`, `agent` and `service` are written bare, or qualified as `ActorKind.human`, which a member of the type named `human` cannot hide (ADR-0269), which the engine takes from the type holding the actor and never from the caller (§3.1, ADR-0110, ADR-0145), and `.principal` of type `string`. A guard, an invariant, a derivation, a filter or a metric reading `actor` is a publish error (check 64), since the rules never read who is asking (ADR-0114). An attribute of type `actor_kind` an outcome wrote from `actor.kind` records who acted, and any rule may read it, since it reads the record, as one approval per person reads the recorded approver: an invariant that a line's nature was confirmed by a `human` refuses a request whose outcome the flow does not accept, and who may make the request stays the upper layer's (ADR-0145). There is no `.has(…)`: capabilities were withdrawn with it.

`referrers` (§6.5) is a set whose elements are of **no single type**, so an element carries `.id`, `.state` and `.type`, and nothing else. `.type` compares against a declared type name, which is enough for a deletion guard to treat one referencing type differently — notes that do not block, delivery items that do — without opening member access on a value whose type is not known until runtime. Open question 2 asked for full filtering; ADR-0072 gave the type name instead, as the smallest thing that answers the deletion guard. `.state` on one carries `.category` but cannot be compared to a `<Type>.<STATE>` literal, because which machine it belongs to is not known until runtime. That is exactly enough to write a deletion guard and not enough to write anything that would need the machine.

### 8.2 Absence, and why a guard can be unknown

An expression yields a value of its type **or `unknown`**. Reading an absent optional attribute yields `unknown`, and so do reading an unsupplied optional input and dividing by zero.

**An arithmetic past its type's bound is never `unknown`** (ADR-0205 decision 2). An `int` past 64 bits, a decimal or an amount past 38 digits, a duration, a time or a date past its range, a date moved by part of a day, and `whole` of a decimal with a fraction or past 64 bits have no value. Wherever such an arithmetic is evaluated, it refuses, naming the object it was evaluated on and no value:
- a request is refused as the generated guard `value_in_range`, `unsatisfied` with the remedy `unreachable_from_here`, from a guard, an invariant, a derivation it reads, a loop's filter or an effect alike;
- a read, a `get`, a query, an `availability` or a metric's, is refused `value_in_range`.

The side of an `and`, an `or` or an `implies` that does not decide is the one exception: it refuses nothing, since the answer stands without it. *(Corrected 2026-10-14: such an arithmetic was `unknown`, so a derivation answered null, a filter left its object out of the matches and of their negation, and an invariant held and admitted the write it should refuse; the audit's values U1 to U5.)*

- Any operator with an `unknown` operand yields `unknown`, with three exceptions.
- `is null` and `is not null` always yield `bool`. They are the only way to test presence.
- `and` yields `false` if either side is `false`, even when the other is `unknown`. `or` yields `true` if either side is `true`.
- `sum`, `min` and `max` over a collection yield `unknown` where a selected element's body is `unknown`, wherever they are evaluated; a metric's own aggregates over its group's rows leave such a row out instead (§6.9, ADR-0299).

The places an expression is evaluated each need an answer, and they are not the same answer:

| Where | An `unknown` result means |
|---|---|
| a **guard** | unsatisfied, and the verdict says `unknown` rather than `false`, so a caller can tell "not yet known" from "no" |
| an **invariant** | it holds. This is what a database `CHECK` does, and the only rule under which a partially filled object is workable |
| a **derivation** | absent, so a reader of the derived attribute sees the same absence that produced it |
| a **filter** in a metric's `from` or `count(where …)`, in an aggregate over a row's own collections inside a metric's value, in a reader's `filter` argument to `metric()`, or in a `for` of an outcome | the element is not selected, as a SQL `WHERE` leaves out a row (ADR-0103, ADR-0106). Inside a guard, an invariant or a derivation, an aggregate is not a place of its own: an element whose filter is `unknown` makes `all`, `any` and `none` unknown unless another element decides them, and `count`, `sum`, `min` and `max` unknown, so a guard over it fails closed and an erased approver cannot satisfy `none(a in approvals where a.approver == inputs.approver)` (ADR-0047). *(Corrected 2026-09-30: the example compared with `actor.id`, which check 64 refuses in a guard since ADR-0114.)* |
| a metric's **flag** | not raised, and reported as unknown on its group, so a reader can tell a figure it cannot judge from one within bounds (ADR-0146) |
| an **effect**'s expression: a `set`, an `add` or a `remove`, a call's or a creation's argument, a `for`'s collection, an `if`'s condition | where a division by zero left it unknown, written in it, read through a derived attribute it reads, or passed by a cascade or a follow as an input, the request is refused as the generated guard `value_in_range`, `unsatisfied` with the remedy `unreachable_from_here`, naming the object, a follow's follower its expression is read over, since no value can be stored for it (ADR-0185, ADR-0277, ADR-0293); a division a presence test, a decided condition or a decided `and`, `or` or `implies` read is answered there, and refuses nothing more; otherwise an argument is not passed, and a `set`, an `add` or a `remove` of an absent value is refused so too, but for a `set` of a plain read, a name or a path, to an optional attribute, which clears it (ADR-0209 decision 5); only an unsupplied optional input, whose step is skipped, leaves the attribute as it was. *(Corrected 2026-10-14: this said a `set` of an absent value stopped its request `not run`, which the engine had refused `value_in_range` since the fourteenth production review; an `add` or a `remove` answered `not run` until the audit's values W6.)* |

This is the trap the language most invites, so it is worth stating in the shape it arrives in. `derive serious = severity == Severity.SEVERE or outcome == Outcome.FATAL`, where `outcome` is absent until the case closes, is `unknown` for a mild case rather than `false`. A later guard `require routine: not serious` is then `unknown`, and the transition can never be taken by anyone. Write the presence test: `severity == Severity.SEVERE or (outcome is not null and outcome == Outcome.FATAL)`. Publishing reports, without failing, every guard and every filter whose value can be `unknown` through an optional it does not test (ADR-0103); the flow checker reports each as the notice `unknown` (`flow-format.md` §7).

### 8.3 Operators

- `+` and `-` take two operands of one type: `int`, `decimal` of one scale, `money` of one currency, or `timestamp - timestamp` yielding a `duration`; `timestamp ± duration` yields a `timestamp`. On `decimal(p1,s)` and `decimal(p2,s)` the result is `decimal(max(p1,p2), s)`.
- `*` and `/` take a scalar — `int` or `decimal` — on at least one side, except the quotient of two like quantities below. With one non-scalar operand the result is that operand's type, scale preserved. With two scalars, `int * int` is `int`, `decimal(p1,s1) * decimal(p2,s2)` is `decimal(p1+p2, s1+s2)`, and `int * decimal(p,s)` is `decimal(p+19, s)`. `money * money` is an error, as is `duration * duration` (check 24). A duration so made is a whole number of seconds, rounded half to even, as a quotient of like quantities is: `5 s / 2` is `2 s`, `7 s / 2` is `4 s` and `1 s * 1.5` is `2 s` (the values audit's A5).
- `/` takes its scalar on the **right** and yields the left operand's type, so `money / int` is money and `int / money` is an error (check 24). **A quotient of two like quantities** — two `duration`s, or two amounts of one currency — is a `decimal(19,6)`, rounded half to even, so a utilisation or a share of revenue can be declared; quantities of different kinds, or of different currencies, remain an error (ADR-0103). **`int / int` is `int` and discards the remainder**, truncating toward zero (ADR-0147), which is stated because it is a trap in any domain where the quotient is money; divide a `decimal` if you need the fraction. **An `int` divided by a `decimal` is an error** (check 24), since whether its `int` quotient would truncate or round is a trap either way: `n * 1.0 / rate` divides a decimal. *(Added 2026-10-15: the engine did not run it and the reference runner answered a decimal; ADR-0202 decision 8.)* Division by zero yields `unknown` (§8.2), never an error, so a guard containing one is unsatisfied rather than a failed request.
- A `set` whose result **scale** differs from the target's is a publish error (check 17), except that a product or quotient rounds half to even to the target's scale, as money does. It is computed exactly and rounded once: `set unit := total / 3` into a `decimal(12,4)` with `total` 10.00 writes 3.3333. *(Corrected 2026-10-14: the engine rounded such a quotient at its dividend's scale first and wrote 3.3300; the audit's values W4, ADR-0205 decision 1.)* An `int` written to a `decimal` is written at its scale, and a value of another type than the target's is refused `value_in_range` where a publish check has not refused it. Rounding is permitted exactly where it is unavoidable and refused where it would be silent loss: addition of two scales is already an error, so nothing is quietly truncated. Precision is checked at runtime instead, and a value that overflows its declared precision refuses the request the way an over-limit loop does. Making precision a publish rule looked stricter and meant that `set total := total + inputs.amount` on a `decimal(8,2)` could never publish, since every addition widened the result. A running total is the commonest thing a decimal is for. A set attribute holds a set and no other does, and a state or a category is written to none (check 17); a decimal literal keeps its places beside an `int` or another literal, so `count + 1.5` is a decimal and is not written to an `int`; a division by a literal zero, and a date moved by a literal that is no whole number of days, `due + 1 h`, have no value (check 24) *(added 2026-10-15: each published and was refused on every object at run time, the differential battery)*.
- Comparison needs both sides of one type and is not associative. `is null` and `is not null` take anything. **An enumeration's members compare only for equality**: `<`, `<=`, `>` and `>=` on one is an error (check 24), since an enumeration has no order, and so is `min` or `max` over its members; nor has a state or a set *(added 2026-10-15: `state < OPEN` and `tags < tags` published, the engine did not run them and the reference runner ordered states by name, the differential battery)*. **A set of values** is of its element's type (`tags: string[]`): it is counted by `length`, asked for membership by `in`, compared with a set for equality, ranged over by an aggregate or a loop, and neither added, multiplied, negated nor taken as a condition (check 24) *(added 2026-10-15, the differential battery; it was typed as nothing, so `tags + 1` published and was not run)* *(added 2026-10-15: the engine did not run it, and the reference runner answered by name, the values audit's R4)*. **A negative**, `-x`, is of a number, an amount or a duration only (check 24). *(Added 2026-10-15: the engine did not run either, and the reference runner ordered members by name; the values audit's K-4 and K-5.)*
- `and`, `or`, `not`, `implies` take and yield `bool`. An evaluator call yields a `verdict`, usable **only as a whole guard clause** or under a single `not` (check 24), so a guard is a `bool`, an evaluator call, or a negated evaluator call, and never a mixture. A conditional external check is therefore written as two transitions with opposite guards, and `not` is what lets the second one exist: without it a decline could not be gated on the authority having said no, only on nobody having asked. A verdict too stale to use is refused as `temporal` whichever way it is written, since `not stale` is not `satisfied`.
- `count` yields `int`, `sum`/`min`/`max` the element type, `all`/`any`/`none` `bool`. Over no elements, `count` and `sum` are 0, `all` and `none` true, `any` false, and `min`, `max`, `avg`, `median` and `percentile` absent (ADR-0122).
- `length(<string>)` yields an `int`, the number of Unicode code points, and `unknown` for an absent value, so a text attribute or field can be bounded like a number (PRD D12, ADR-0103); an `indexed` derivation may use it over an `indexed` attribute (check 46). It, `trim`, `contains`, `starts_with` and `ends_with` are the string operations beside equality and membership. A string value never contains U+0000, which is refused as an invalid value, since PostgreSQL cannot store it and SQLite's `length` stops at it. Whether text matches a pattern is left to the caller's edge or to an evaluator, since a pattern's meaning differs between Python and each backend's SQL.
- `trim(<string>)` yields the `string` without the white space around it, the characters of Unicode's `White_Space` property and no other, and `unknown` for an absent value, as `length` does, so a guard `trim(inputs.reason) != ""` refuses a reason of white space alone from every writer, what is written staying as it was sent. An `indexed` derivation may not use it (check 46), since the generated column its index is to be (`storage-schema.md` §3.4) would compute it in SQL, whose `TRIM` removes spaces alone (ADR-0249).
- `contains(<string>, <string>)`, `starts_with(<string>, <string>)` and `ends_with(<string>, <string>)` yield a `bool`: whether the second text's code points occur in the first, anywhere, at its start or at its end. The comparison is exact, with no case folding, no Unicode normalisation and no locale, and an empty second text is held by every text. An absent argument gives `unknown`, as `length` does. Each takes two strings (check 24), and an `indexed` derivation may not call them (check 46), since its generated column's SQL would compute them as each backend does (ADR-0285).
- `add_months(<date>, <int>)` yields the `date` moved by that many calendar months, back for a negative count. **The day of the month is kept where the target month has it, and is that month's last day where it does not**, a start on a month's last day moving as any other: 2026-01-31 plus a month is 2026-02-28, 2026-04-30 plus a month 2026-05-30, and 2028-02-29 plus twelve months 2029-02-28. So a move twice need not equal one by the sum, 2026-01-31 plus a month and a month again being 2026-03-28 where plus two months is 2026-03-31, and a move back need not undo a move, 2026-03-31 plus a month and less a month being 2026-03-30: a rule computes an end from its start, `ends_on == add_months(starts_on, months)`, never a start from its end. An absent argument gives `unknown`, as `length` does, and a date moved outside the calendar, 0001-01-01 to 9999-12-31, has no value (§8.2). It reads its arguments alone, so an invariant may call it, an observation kind's and a value's among them, and the length holds for every writer; an `indexed` derivation may not (check 46), since the generated column its index is to be would compute it in SQL, where SQLite moves a day a month lacks into the next month and PostgreSQL makes a timestamp. It takes a date and an `int` alone, a timestamp having a month only in a zone, so `add_months(date(now), 1)` moves the UTC day (ADR-0276).
- **A date has the members `year`, `month`, `day` and `weekday`**, each an `int`: `month` from 1, January, to 12, `day` the day of the month, and `weekday` from 1, Monday, to 7, Sunday, as ISO 8601 numbers it, so `due.weekday <= 5` holds on a working day. A timestamp's are read through `date(<timestamp>)`, its UTC day, so no zone enters. A member of an absent date gives `unknown`, a date has no other member (check 24), and an `indexed` derivation may not read them (check 46) (ADR-0285).
- `whole(<decimal>)` yields the `int` a decimal equals where it has no fraction, whatever its scale: `whole(3.00)` is 3. A decimal with a fraction, or a whole one past 64 bits, has no value, and refuses wherever it is evaluated, as an arithmetic past its bound does (§8.2), never `unknown`, but on the side of an `and`, an `or` or an `implies` that does not decide. So a loop `range: whole(quantity)` never opens fewer units than were sold. `is_whole(<decimal>)` yields whether a decimal has no fraction, and never refuses: a rule that a counted quantity is whole is `by_time or is_whole(quantity)`, an invariant every writer meets. A derivation over values some of which have a fraction reads `whole` under the test, `if by_time then 0 else whole(quantity)`, since a conditional evaluates the branch it takes alone. Each takes a decimal alone, and gives `unknown` for an absent value, as `length` does; an `int`, an amount or a duration given either, or `whole` of a literal with a fraction, does not type (check 24). An `indexed` derivation may use neither (check 46), since its generated column would compute it in SQL, where PostgreSQL's cast to an integer rounds (ADR-0278).
- `changed_since([<attribute>, …], <event expression>)` yields `bool`. Each name is an attribute of `this`, **or a part relationship**, which means "any change to any of those parts" — without which an approval on a whole cannot be invalidated by an edit to one of its lines, the single most-cited guard in the model. An observation kind's part is a part relationship like any other, so a sign-off naming `inspections` is invalidated by a later result (ADR-0082).
- `entered_at(<STATE>)` yields the `timestamp` at which the object most recently entered that state, `unknown` if it never has; `entered_at(<member>)`, for a tracked member, when it took its current value; and `time_in(<STATE>)` a `duration`, the total over every span in that state, a current one counted up to `now` whatever state the object is in, so a guard such as `time_in(RESOLVED) >= 7 days` on a closed state can pass (ADR-0147). They read the object's own intervals (ADR-0083, ADR-0084). A tracked member is the state, an enum attribute or a singular stored relationship end, and naming anything else is a publish error (check 58). `time_in` reads the clock, so an invariant may not use it (check 32), and neither may an `indexed` derivation (check 46); `entered_at` does not. A query may filter on `entered_at(<member>)`, whose current value is stored and indexed, so a per-object ageing condition such as `unit is null and entered_at(unit) + 14 days <= now`, declared once as a derived attribute, is found by one query naming that attribute, which the store rewrites to a filter on the stored operand (ADR-0048, ADR-0084, PRD M7). *(As built, 2026-10-21: the query computes the attribute for each object it reads, no rewrite made, its answer the same; `storage-schema.md` §3.4.)*
- **A derivation may aggregate over its own object's flow data**: `this.intervals`, `this.intervals(<member>)` and `this.transitions`, whose elements have the members those datasets have in a metric (§6.9), so the handoffs on one job are `derive handoffs = count(i in this.intervals(engineer) where i.value is not null) - 1`, a derived datapoint of that job (PRD C1, ADR-0106). Such a derivation reads the clock where it reads a current span's `.duration`, so an invariant may not use it (check 32), and it is never `indexed` (check 46); `intervals(…)` naming what is not tracked is a publish error (check 58). **An expression outside a metric does not read an object's attempts** (check 24, step 3): the attempt log is appended by requests that did not apply and pruned after the retention period, so a value read from it would change without a write. A guard counts refusals through a metric over `<Type>.attempts` or `<Type>.attempt_counts` (ADR-0286).
- `metric(<name>, <dimension> := <expression>, … [, over last <duration>] [, fresh <duration>])` yields a declared metric's value, and is usable only in a guard (check 56, §6.9).
- **These are all the functions.** Outside a metric an expression calls `length`, `trim`, `date`, `whole`, `is_whole`, `entered_at` and `time_in`, each with one argument, `add_months`, `contains`, `starts_with` and `ends_with` with two, and the member functions `intervals`, `entered_at`, `time_in` and a row's `held`; a metric adds its aggregates and the time buckets (§6.9). A call of anything else, such as `abs`, `round`, `upper` or `coalesce`, or an aggregate called on values, `max(a, b)`, does not type (check 24). A member function is called on what has it: `held` on a row of intervals or transitions, `intervals`, `entered_at` and `time_in` on an object, and `intervals(m)` names the state or a member the object's type tracks; `entered_at` and `time_in` name a state or a tracked member, never a literal such as `"OPEN"` (check 24) *(added 2026-10-15: `this.held(n)`, `s.entered_at(OPEN)`, `this.intervals(s)` of an untracked `s` and `time_in("OPEN")` each published and the engine did not run them, the values audit's K-8)*.
- `if <bool> then <a> else <b>` yields the common type of `a` and `b`, and is allowed in a derived attribute and in the value expression of an outcome step. It is not allowed in a guard (check 21), where a conditional would hide which clause failed. Allowing it in an outcome value is what stops a single two-valued choice — a debit or a credit, a rise or a fall — from splitting into two transitions and then splitting every caller of them in turn.
- `in` is membership: an element on the left, and on the right a collection literal, a set-valued member, or an enum name meaning any of its members. **A collection is a set**: an element written twice is held once, and two sets are equal when each element of either equals one of the other, in any order, so `{1, 2} == {2, 1}` and `{2} == {2.0}`. Over a literal, `x in {a, b}` is `x == a or x == b`: true where a known element equals `x`, and `unknown` where none does and one is unknown. Anywhere else a literal holding an unknown element is `unknown`, as an operand makes its operator (§8.2). *(Corrected 2026-10-15: sets compared in order, a literal held an element twice, and an unknown element equalled nothing, so `not (2 in {1, code})` held with `code` absent; the values audit's A8.)*

Aggregates are `agg(<name> in <collection> [where <filter>][: <body>])`. The body is required for `sum`, `min` and `max`, and for `avg` and `median` where a metric writes them so, since each one's value is its body, and for `all`, whose body is the condition each element meets, since a `where` only selects and `all(x in c where p)` would hold whatever the elements are (check 47, ADR-0273). It is optional for `count`, `any` and `none`, where it is a condition each element meets: `any(x in c: p)` is `any(x in c where p)`, `count(x in c: p)` counts the elements meeting `p`, and `all(x in c: p)` holds when every element meets it. *(Corrected 2026-10-14: the engine and the reference runner ignored a body on `any`, `none` and `count`, so `any(f in flags: f)` was true over `[false]`; the audit's values G1, ADR-0205.)* `count(distinct <name> in <collection> [where <filter>]: <body>)` counts the distinct values of the body, which it therefore requires too (ADR-0098).

**Precedence**, highest first: paths and calls; unary `not`; `* /`; `+ -`; comparison, `in`, `is null`; `and`; `or`; `implies`; `if`. Binary operators are **left-associative**, except `implies`, which is right-associative; comparison does not chain.

**Units.** A duration literal is a number and one of `s`, `min`, `h`, `day` or `days`, `week` or `weeks` — a closed set, with no months or years, because neither has a fixed length and a guard that silently changes meaning in February is worse than one that cannot be written. A date moves by calendar months through `add_months` (§8.3), which names the move and its rule at each use (ADR-0276).

**Money.** `money(ccy)` names an ISO 4217 three-letter code, and its scale is that currency's minor unit: two for `USD`, zero for `JPY`, three for `BHD`. The currency is fixed at declaration, so one attribute holds one currency and a value of another is a type error rather than a silent conversion; a model whose currency is chosen at runtime was open question 9, and ADR-0068 refused it: a declaration-time currency makes a mismatch a publish error rather than a production one. Addition and subtraction require the same currency. Multiplying or dividing money by a scalar **rounds half to even** to the currency's minor unit, stated rather than left to a backend because the alternative is a rounding difference that appears as a reconciliation break months later. Half to even is the rule for financial arithmetic because, unlike half up, it does not bias a long run of roundings upward. Splitting an amount into parts that must sum back exactly is not expressible; that is an allocation, and it belongs to the caller that decides the split. **A value in another currency** than the one a flow computes with is recorded beside it, as a `decimal` amount and a currency code, which the engine stores and shows and never computes with; the amount the rules and the metrics read is in the declared currency, as a claim line carries the home-currency amount reimbursed and records the amount spent and its currency (ADR-0145).

**Dates.** A `date` is a calendar day, with no time and no zone. Dates compare as days; `d1 - d2` is a duration of whole days, and a date plus or minus a duration of days or weeks is a date, the date written first, while one moved by part of a day is a type error. `add_months` moves one by calendar months (§8.3). Any other arithmetic with a date is an error, a date and a timestamp mixed among it, and neither a date nor a timestamp is multiplied or divided (check 24). `date` takes a timestamp or a date, any other argument a type error (check 24, ADR-0283), and `date(<date>)` is that date. `date(<timestamp>)` is the UTC calendar day of an instant: a guard comparing a date a person gives with `date(now)` compares it with the UTC day, a day behind the local one east of UTC for part of each day, so a flow that must accept a local today allows a day, as `expense_date <= date(now) + 1 day` does (ADR-0145).

## 9. Lexical rules

### 9.1 Where a clause ends

A clause ends at the end of a line, **unless the next line is indented more deeply than the line the clause began on**, in which case it continues. One rule, and it covers every wrapped construct in this document: a comma-separated list, a guard that runs past the margin, a transition head with a long `only via` list, and a derivation whose operator opens the next line rather than closing the previous one.

```text
states   OPEN category inbound, WORKING category live,
         DONE category closed terminal                   # continues: indented deeper

derive leasable = state == DEVELOPMENT
              and none(l in engagement_lines where l.open)   # continues

do ship    REQUESTED   -> PROCUREMENT { }
do receive PROCUREMENT -> INTAKE      { }     # a new clause: same indent
```

Iteration 10 said instead that a line continues while it **ends** in an operator or an open bracket. Seven lines of this document broke that rule and every comma-separated list broke it, because the operator that joins two lines usually opens the second one. Indentation is what the examples were already doing.

Inside a `{ … }` block the same rule applies to the block's own clauses. For it to be decidable, **a body that does not close on its opening line begins its clauses on the next line**:

```text
act tick at ACTIVE { set checked := true }  # a one-line body

act untick at ACTIVE {                      # opens and does not close, so the body starts below
  set checked := false
}
```

A one-line body is fine, since nothing after it can be a continuation. What is not allowed (check 51) is a body whose first clause sits on the `{` line and whose second clause sits below it: the second is indented deeper than the first began, so the rule would read it as continuing the first, and the guard would swallow the write that follows it.

### 9.2 Names

A name is a letter or `_` followed by letters, digits or `_`. **Reserved words may be used as names**, because a name's position in the grammar always determines that it is one. Three exceptions, each a genuine collision rather than a precaution:

- a **state** may not be named `any`, `terminal` or `superseding`, which would collide with the wildcard and the state markings (check 33);
- a **category** may not be named `any`, `terminal` or `superseding`, for the same reason (check 33);
- a **transition** may not be named `any` (check 33).

A bare name in an expression resolves in this order, the first match winning:
1. a loop binder in scope;
2. one of `inputs`, `actor`, `this`, `now`, `referrers`, `this_event`;
3. `state`, or an attribute, counter, derivation or relationship end of `this`, inherited ones included;
4. a state of this type's machine;
5. a category.

Outside an expression a name resolves to a declaration **of the kind the grammar requires in that position** — a machine after `machine`, a sequence after `from`, a type after `:`, an evaluator before a `.` in a guard call, an invariant after `requires invariant` — which is why those kinds appear in check 19 and not in the list above.

The order is a resolution rule, not a disambiguation rule: publishing rejects a type whose state names collide with its member names, or a category colliding with either, so no declaration reaches the ambiguous case (check 33). A member an object answers by a path alone, added after format 1 (`type`, `recorded_by_kind`, `actor_id`, `intervals`, `transitions`, `attempts`, `labels`), yields to a type's own member of its name, which check 33 notes rather than refuses (ADR-0216). An aggregate is distinguished from a member of the same name by the `(` that must follow it, which is why `count` and `min` are legal attribute names.

### 9.3 Symbols

`->` is a to-state, an assertable-state set and a migration mapping; never implication, never a reference type. `implies` is implication. `inputs.<name>` reads an input. `:=` assigns and binds an argument; `=` binds a created name and defines a derivation; `==` compares. `:` ascribes a type and names a guard or invariant.

**A string literal** is every character between its two `"`, as written. It has no escapes: a backslash is kept, so `"a\nb"` is four characters, and `\"` is a backslash and a quote, the backslash only keeping the quote from ending the literal, which therefore cannot end with a backslash (the values audit's L5).

`{a, b}` is a **collection literal**, `{}` the empty set, and `{ … }` a **block**; a set is never written `[a, b]`. Where the two are adjacent, as in `assert fix -> { RECORDED } { … }` and `act poke at { A, B } { … }`, the first group is the collection and the second is the body. A body is always written, empty as `{ }` if the transition has no clauses, which is what makes the rule decidable by position alone. Iteration 10 claimed the two never occupy the same position; these two forms are where they do.

Bare comma-separated lists are taken by `summary`, `accepts`, `corrects`, `category`, `states`, `only via`, `may admit` and `unique with`. All of them wrap by §9.1 like anything else. An **`enum` body is a braced list**, not a block of clauses, so it wraps the same way and the layout rule of §9.1 — which is about clauses — does not apply to it. `changed_since` brackets its list, matching the model, and a trigger set in a `cascade on` or a from-state set is braced.

### 9.4 Notation, and every form

In grammar lines, `<x>` is a placeholder, `[x]` is optional, `x…` repeats, `a|b` alternates, and `…` elides. These are the document's notation and are not part of the language.

The forms with their own sections are declared there: attributes and counters in §3.1, relationships and cascades in §3.2, invariants in §3.4, `requires` in §4.1, transition heads in §4.2, transition bodies in §5.1, outcome steps in §5.2, and the constructs of §6. The rest are here, so that every form in the language has a production somewhere and check 21 has something to decide against:

```text
module     <name>
use        <module>.{ <name>, … }
category   <name>, …
enum       <Name> version <n> { <MEMBER>, … }
sequence   <name> version <n>
evaluator  <name> version <n> { fn <name>(<arg> : <type>, …) [fresh <duration>] … }
machine    <Name> version <n> { … }
type       <Name> [extends <Base>] version <n> [abstract | mirror] { … }
observation <Name> version <n> on <Type> as <collection> { … }   # §6.8
metric     <name> version <n> { … }                               # §6.9

tracking     serial|quantity|record
machine      <Name>
states       <STATE> category <name> [terminal] [superseding], …   # either spelling,
state        <STATE> category <name> [terminal] [superseding]        # in either place
summary      <member>, …
derive       <name> = <expression> [indexed]
removed state  <Type>.<STATE> -> <STATE>                          # §6.6, at the top level of a publish
removed member <Enum>.<MEMBER> -> <MEMBER>
renamed enum   <Enum> -> <Enum>
renamed attr   <Type>.<name> -> <name>
backfill       <Type>.<attribute> := <expression>
clear          <Type>.<attribute> where <expression>
admit          <Type>.<invariant> because <Enum>.<MEMBER>
```

Where a grammar line and an example disagree, the example is authoritative and the line is a defect, because the examples are what publishing checks (§10).

### 9.5 The reserved words

`module use capability category enum sequence evaluator machine type version inputs survives tracking serial quantity record states state abstract requires provides attr counter ref part owner inverse cascade follows derive invariant unique scope where from scoped by format default external personal indexed identifier summary visible when extends create do act assert erase removed renamed only via proposable taken terminal superseding supersede input accepts require because set clear add remove call for limit corrects may admit in at is null not and or implies if then else true false any all none count sum min max now actor this this_event referrers changed_since fn fresh stored with string bool int decimal money timestamp duration event file identity verdict on observation field unit recorded occurred within labels metric window value flag over last backdatable observe assignee entered_at time_in held combine distinct backfill member mirror as avg median percentile day week month quarter year requests key length trim add_months whole is_whole`

`s`, `min`, `h`, `days` and `weeks` are duration units only directly after a numeric literal, which is the one position the aggregate `min` cannot occupy.

`capability`, `provides`, `visible` and `requests` stay reserved although their forms were withdrawn (ADR-0114), so a declaration written for an earlier iteration fails at publish rather than parsing them as names.

## 10. What the checker verifies

Each check names the file, line and declaration. Publishing runs them over the module and the closure of its `use` imports (§1).

**Thirty-six of the sixty-four are implemented today**, checks 45 and 63 being withdrawn, most of them only in part, listed by `scripts/check-syntax-doc.py` on every run; the rest are specified and not yet built, and the document does not distinguish them in the table because which are built is a property of the tool at a moment, not of the language. Read the tool's output for that. Checks 54 to 60, 62 and 64 are also held against eighteen mutations of this document's own examples, each a mistake an author would make, which the tool applies on every run and which the check claiming the rule must catch.

Four things are needed beyond that text, and nothing else is. Checks 22 and 23 need the **previously published declaration**. The report line naming which invariants compile to a database constraint needs the **backend configuration**. The new-invariant scan, the pending-proposal count, and check 23's `backfill` and `removed member` findings need the **live objects**. Every other check is decidable from the closure alone.

| # | Check |
|---|---|
| 1 | A guard or outcome names an undeclared input |
| 2 | A `call`, `create` or evaluator call with an unknown argument, a missing required one, or one of the wrong type, where the argument's kind and the input's can both be told, as check 17 tells a write's value and its target: a computed argument by the type its expression has, as a write's value is *(added 2026-10-16: `-i` passed to a time input, or an amount to an int, was taken and refused when run, the differential battery)* |
| 3 | Derived attributes form a cycle |
| 4 | **Withdrawn** (ADR-0171). It refused a traversal invariant reading through an end whose far end is not declared; a write finds such an invariant through the relationship's stored end |
| 5 | An invariant fitting none of the three forms of §3.4; the report says which form it decided. In the flow format, an invariant reading a request's `inputs` or `this_event`, which no write after it has: what else fits no form has a check of its own, an evaluator a guard's alone, the actor check 64, the clock check 32, a metric check 56, a label check 55, and `referrers` is a traversal its referrers' stored ends find |
| 6 | A type-scan invariant that fails the swap test of §3.4; the report names the member that appears on one side only. Also a type-scan carrying an `id` exclusion, which the self-exclusion rule makes redundant. The test exchanges the two objects over the whole invariant, its own derived attributes read as their expressions, so a member of the object read outside the scan is read on one side only |
| 7 | A traversal or type-scan invariant, or a type-scan guard, reading an attribute that is not `indexed`; an `indexed` marking on a stored relationship end, which already is one. A local invariant reads its own row and needs none, and `.state` and stored relationship ends never need one (§8.1). Its clauses on `visible when` were withdrawn with visibility (ADR-0114) |
| 8 | A creation that replaces a machine's and does not carry its guards, or one where an inherited guard reads an input the replacement does not declare; a required attribute or non-optional `ref` that **any** creation of the type does not write, or one written only from an optional input; a required singular `part` **a creation** does not **fill**, filling meaning a `create` step for the child in the same outcome, since the `part` end is derived and check 17 forbids assigning it. Every creation of the type must fill it. Where a binder declares its own creations those are the ones checked, the machine's having been replaced (§2.1); where it declares none, the machine's creation is the one that must fill it, which is why a required part on such a binder is only satisfiable by declaring a `create`. Set-valued attributes and counters begin present and need no creation write; a creation supplied by the bound machine counts as one |
| 9 | A required attribute marked `personal` |
| 10 | A personal value reaching a non-personal attribute, by a write, by an argument to a `call` or `create`, or through a derivation. The taint follows values transitively, a loop's item carrying what the loop's array does; an input marked `personal` is a personal value for this purpose, and one written to a personal attribute is personal without the marking (ADR-0078). A `backfill` expression is a write for this purpose (§6.6, ADR-0101). An expression carries a personal value where it reads one anywhere in it, a test of its presence and a function's argument included, of its own object, another's through a path or an observation's field; a value passed to an input the transition reached holds personal itself is checked where that transition writes it |
| 11 | A `create` of a part that is not `only via` a transition of its whole, so a part could be added to a settled whole. Where the `owner` names an abstract base, the whole is each concrete type in its family, which declares the part or inherits it. An observation kind's `record` is exempt: it is recorded directly, and `subject_open` keeps what this check protects (§6.8). A `do` or `act` that writes an `owner` on an existing object — a re-parent — carries a generated guard, `whole_open`, which does the same for it (ADR-0100, ADR-0101) |
| 12 | A cascade cycle, a transition causing itself on another object of its type included (ADR-0019). The edges are `call` steps, `create` steps, `part … cascade` clauses, a subtype's for the parts it inherits among them, `ref … follows` clauses, and loop bodies; a module is checked with the edges of the types it imports, through which a follow may close a cycle (ADR-0292 decision 8) |
| 13 | A `create`, or a `call` whose target names its type, to an `only via` transition from a transition it does not name, the caller's type or a base of it, or for a machine each type binding it *(enforced 2026-10-15; until then the names alone were)*; a named transition that neither calls, creates nor cascades to it, nor drives it by a follow of this type's (ADR-0292), or that the binder replaced, which the report says in those words rather than calling it undeclared; an `only via` transition nothing reaches; an `only via` naming `<Machine>.<transition>` where it must name `<Binder>.<transition>` (§4.2) |
| 14 | `only via` with `proposable` (§4.2). Its clause on an actor guard was withdrawn with actor guards (ADR-0114) |
| 15 | A non-terminal state with no outgoing `do`, unless it is `closed` (ADR-0103); a state nothing can reach, **except** one that only a creation this binder replaced used to reach, which is reported instead, and is fatal at publish while objects are in it (`publish-and-import.md` §2, ADR-0148) (§2.1); a `do` leaving a `terminal` state; a machine with no `terminal` state; a state with no category. An `act` is a self-transition and does not count as outgoing, and being an `assert` target does not count as reached |
| 16 | A non-abstract type that neither binds a machine nor declares `states`, or does both; a machine `requires` a binder does not satisfy. A binder satisfies one by declaring a member of that name and an identical type, optionality included, directly or inherited |
| 17 | A write whose target is not an attribute, counter or stored relationship end of `this`; a `clear` whose target is neither an optional attribute nor an optional, singular, stored `ref` end of `this`; a write whose value does not fit the target — a differing scale where §8.3 does not round, or a precision the target cannot hold; an `add` or `remove` on a target that is not set-valued; a `decimal(p,s)` declared with more than 18 digits, or a scale beyond its precision (ADR-0143); and a transition other than a creation or an erasure writing an actor's identity, by an input or a step, since the record names actors by it (ADR-0205 decision 5). In the flow format, a value's fit is decided by the type check 24's typing infers where the value's kind is not plain to see, and a differing scale is refused but for a product or a quotient. *(Implemented 2026-10-14: both checkers decided a write's fit only for a literal, an attribute, an input, `this` or `actor.id`, and compared kinds and not scales, so a decimal computed into an int and a plain write to a narrower decimal were accepted; the audit's values W2, W3 and W5.)* |
| 18 | A `part`/`owner` pair disagreeing on name; a `create` of a part that never writes its `owner`; a `part` whose `cascade` names a transition the child does not have. An `owner` is always singular and required, so there is no cardinality to compare |
| 19 | A name that resolves to nothing under §9.2: a category, state, attribute, counter, relationship end, derivation, enum member, type, machine, sequence, evaluator, invariant, observation kind, metric, remedy class or imported name; an `admit` naming no invariant of the closure, or a reason that is no member of a declared enum (§6.6, ADR-0105); a bare state compared with the object's own `state` that names none of its states (ADR-0109) |
| 20 | An unnamed guard; a `default` on an optional input; a `because` that is not one of the five classes of §5.1 |
| 21 | A `for` without `limit`; a bare `null` in a comparison; an unbound aggregate; a keyword beginning a clause it does not belong to; `if` in a guard, which would hide which clause failed; `if` anywhere but a derived attribute or an outcome value (§8.3) |
| 22 | A version that did not advance while its content changed, content being the declaration's text without comments or blank lines; a type, observation kind or metric whose machine, enum, sequence, evaluator, metric or base type advanced without it; a field added to an observation kind that already existed, and is not optional (§6.6, ADR-0099). The version clauses apply only to the internal form: a flow description's versions are computed by publishing (ADR-0131), and they retire with that form (ADR-0156) |
| 23 | A state removed with no mapping. A **rename is reported, not failed**: a rename with no mapping is textually identical to a drop plus an add, and no information in either declaration distinguishes them, so publishing lists each dropped and added pair as a notice, and the change maps the pair if it is a rename (ADR-0147). Also a required attribute or singular reference, new or made required, on each object that lacks it as the mappings leave it, unless it has a `default`, is a set or is a `counter`, so one every object holds is no finding (ADR-0299); a new required singular part on a type with live objects; a removed enum member that any observation holds; and a removed enum member that live objects hold with no `removed member` mapping; these need the live objects, like the new-invariant scan (§6.6, ADR-0099). Reported as a decision, which blocks the publish until resolved and is not a defect of the declaration: every invariant an object would violate after the publish, a new one included, over every object as the mappings leave it, with the objects, until an `admit` covers it or a mapping, a backfill or the objects change (§6.6, ADR-0105, ADR-0146) |
| 24 | An expression that does not type (§8). In the flow format it is decided where the types an expression combines can be told, inferred from literals, members and inputs, paths through typed references, aggregates over typed collections, an object's observations of a kind (§6.8) and its spans and events, `o.intervals`, `o.intervals(<member>)` and `o.transitions`, as rows (§6.9) among them, and the functions of §8.3, a type it cannot tell refusing nothing *(observations, spans and events added 2026-11-18: a binder over them typed as nothing, so a member compared across types loaded clean)*; a condition is a `bool` or a verdict, an invariant and a uniqueness condition a `bool`. A condition that reads `inputs` is typed with each transition guarding with it, its inputs that transition's, as an effect is with its own, and a finding names the transition (ADR-0284). A loop's filter is typed with its item bound, as the loop's steps see it *(added 2026-11-18: it was typed without, so its item's members typed as nothing)*. A state's category is a category, of whatever object the state is read, where that object's type cannot be told, as a referrer's *(added 2026-11-18: it typed as nothing)*. A metric's value takes the form `flow-format.md` §6 gives, its aggregates combined by arithmetic alone *(added 2026-10-15, the values audit's M2)*, and is typed where its rows' types can be told: an aggregate's body over an object's members, or a row's own members and `held` values, `sum` and `avg` reading a number, an amount or a duration and `median`, `percentile`, `min` and `max` a time or a date besides; and a sum or a difference of two values of one type, a decimal of one scale, a decimal literal taking a decimal's scale, so `sum(o.w) - sum(o.qty)` or `sum(o.w) + 1` does not type where the engine could not place a fractional value, and a time or a date in it is neither multiplied nor divided, a date less a date being a duration and a date moved by one a date *(added 2026-10-15: each published and was not run, the values audit's M2; a metric's other expressions, its filter and dimensions, are not typed)*. Two states, or an identity and a string, are taken as comparable. Date and time arithmetic is typed as §8.3 says *(corrected 2026-10-15: it was left untyped, as §8.3 once left it unsaid, and the engine did not run what it refuses; the values audit's K-1, K-2)*. A literal the engine cannot hold exactly does not type: an amount with more places than its currency's minor unit, or in a currency the engine has no minor unit for; a duration that is no whole number of seconds; and a number in a sum or a difference with more places than the decimal it is combined with, which takes that decimal's scale (§8.1). *(Added 2026-10-14: each was rounded at run time; the audit's values L1, L2, L6 and W5.)* An amount in a currency the engine has no minor unit for does not type in a metric's value either, wherever it stands *(added 2026-11-17: the metric was not run)*. An `int` literal past 64 bits does not type, having no value (§8.1), and neither does `changed_since` given a value of a type the checker can tell, since none it can tell is an event (§8.3). *(Added 2026-10-15: the first was read as a decimal, the second as a position in the log; the values audit's L3 and G7.)* Nor does a duration literal past 64 bits of seconds, or an `int` divided by a `decimal` (§8.3), which the engine did not run *(added 2026-10-15, ADR-0202 decision 8)*; nor a call of a function the language does not have, one of its functions given other than one argument, or a member function other than `intervals`, `entered_at`, `time_in` and a row's `held` *(added 2026-10-15: each typed as nothing and was not run; the values audit's K-7 and K-8)*; nor an enumeration ordered, a negative of what is no number, amount or duration, or membership in a single value *(added 2026-10-15, K-4 to K-6)*; nor a name or a member that resolves to no value: an enumeration's name where a value goes, a mixed-case name naming nothing, `T.foo` naming no state of a type, a member of a value that has none, a member of a state besides its `category`, and a metric's own `count(where …)` or `count(distinct …)` outside a metric *(added 2026-10-15, K-9)*; nor an aggregate over what is no collection, a single value or the object itself, or over a literal whose elements share no type, an element of a set of values taking that set's type, so `sum` over strings does not add, or a loop over what is no collection *(added 2026-10-15, K-10)*. |
| 25 | An `event`-typed input receiving anything but `this_event` |
| 26 | A `supersede` outside a `superseding` to-state, a `superseding` state entered without one, a `supersede` written twice, inside a `for` or naming an optional input, any of which lets a request name no successor or several, or self-supersession; an assertion whose `to` lists a `superseding` state, since a merge is a declared transition (ADR-0147). A chain of objects that comes back on itself is refused by a generated guard when the request is made, since a declaration cannot show one (ADR-0144) |
| 27 | A `may admit` naming an invariant that is neither the binding type's own nor on a type reachable from it by a declared inverse (§6.3) |
| 28 | `corrects` naming attributes the outcome does not write, or the reverse; a `corrects` with no `reason` input |
| 29 | An `assert` with no `reason` input, or one whose type is not a declared `enum` (§6.3, ADR-0106); an `erase` with no `reason` input. Its clause requiring an actor guard was withdrawn (ADR-0114) |
| 30 | A `cascade` naming `<Type>.<transition>` where that type is `abstract` and some member of its family (§2) does not have that transition, so the cascade would reach a part it cannot drive. In the flow format a cascaded part is of a concrete type, which refuses every cascade this check does (ADR-0170) |
| 31 | A `quantity` type with no `counter`; a `counter` on a `serial` or `record` type |
| 32 | An invariant reading `now`, which no after-write check can enforce: the clock read directly, `now`, `time_in` or a span's `duration` (§6.9, §8.3), or through a derived attribute that reads it, of the invariant's type or another's reached through a path. `entered_at` is not a read of the clock |
| 33 | Duplicate names in one scope. The scopes are separate per kind, so a machine may declare `requires attr answer` and `do answer` without collision: members (attributes, counters, relationship ends, derivations) in one; transitions in another; invariants in a third — each over a type with its bases and its bound machine, counting only the machine transitions that binder actually has, so a binder replacing `create request` may reuse the name; where a `requires` line names the binder's member rather than declaring a second one; a machine, for its states; the closure, for top-level declarations and categories. Also a state name colliding with a member name of the same type, or a category with either; and a state or category named `any`, `terminal` or `superseding`, or a transition named `any`, which would collide with the wildcard and the state markings — the transition case is only `any`, since `terminal` and `superseding` never appear where a transition name is expected (§9.2). A member named `id`, `state`, `open`, `created_at`, `created_by_kind`, `recorded_from`, `declaration_version`, which every object already has (§8.1), or `imported_at`, kept for a mirror's member withdrawn before 1.0.0 (ADR-0210 decision 3) |
| 34 | A non-abstract type with no creation transition, counting one its machine supplies only where the binder declares none of its own (§2.1) |
| 35 | A machine body naming a type-level attribute, counter, reference, part or invariant it does not `require`. Naming means reading it in a guard, an outcome or an admission; a type-local transition is exempt (§2.1) |
| 36 | A `part`/`owner` pair whose types disagree; a **re-parent** — a `do` or `act` writing an `owner` on an existing object — whose declared owner type is `abstract`, so which source whole's invariants must be re-checked is not determined by the text (ADR-0058). A creation writing its `owner` is not a re-parent: it has no source whole, and forbidding it would make a part with an abstract owner uncreatable. In the flow format a re-parent writes the end by an `assign` or by naming it among its inputs, and the first clause is the rule that a relationship's ends name each other |
| 37 | A `part … cascade` whose trigger names a transition the whole does not have; a transition of the whole into a terminal state, an assertion whose `to` lists one included, covered by neither a `cascade on` clause nor `survives`, or covered by both (ADR-0146). An observation kind's part is exempt, being implied `survives` (§6.8) |
| 38 | An `assert` with `may admit` but no `admits` input, or with no `state`-typed target input |
| 39 | A part type holding a personal attribute, inherited ones included, that the whole's `erase` body does not reach — reaching meaning a `call` to that type's own `erase`, directly or through another part's. An observation part is reached without a call, since the subject's `erase` erases its observations (§6.8) |
| 40 | An `act` declared at a terminal state |
| 41 | A `ref` pair with two set ends; two singular ends with neither or both marked `stored`; a `stored` on a set end; a set-valued `ref` with no `inverse`, which has no end to be stored on; an `inverse` the far type does not declare, or whose far end names a different near end |
| 42 | A non-abstract type with no `tracking`, inherited or declared, or one that is none of `serial`, `quantity` and `record`; an `enum`, `sequence`, `evaluator`, `machine`, `type`, `observation` or `metric` with no `version` |
| 43 | An `extends` naming a base that is undeclared, not `abstract`, or part of a cycle |
| 44 | An `identifier` naming an undeclared sequence; a `scoped by` naming a reference or attribute that any one of the type's creations does not write, which asks nothing of a type with no creation, a mirror (ADR-0169) — the same set check 8 uses, the machine's having been replaced where the binder declares its own — or an attribute that is not `indexed`; a `format` with no `{n}` or `{n:<width>}`; a `format` placeholder naming an attribute that is not a `string` or an enum, reaching more than one hop, through a reference or attribute any creation does not write, or naming an optional attribute outside `[ … ]` (ADR-0103); `unique in scope` with no `scoped by`; a `scoped by` or a `format` placeholder naming a personal attribute, since a sequence keeps its scope's value and an identifier is kept past an erasure *(added 2026-10-14; the audit's personal data S27, S28)* |
| 45 | *(Withdrawn 2026-09-28 with the `eager` and `deferred` markings, ADR-0133.)* An `eager` or `deferred` on a guard that calls no evaluator |
| 46 | An `indexed` derivation reading a clock, an unindexed attribute, another object, or its own object's flow data, or calling `trim`, `add_months`, `whole`, `is_whole`, `contains`, `starts_with` or `ends_with`, or reading a date's part, which its generated column's SQL does not compute alike (§7, §8.3) |
| 47 | A `sum`, `min`, `max`, `avg` or `median` with no body, or a distinct `count` with none, since the value of each is its body (§8); an `all` with no body, since its `where` only selects and it would hold whatever its elements are (ADR-0273); a cascade clause with no `limit`. In the flow format the body is the grammar's, refused at step 2 as an expression it does not accept |
| 48 | An unsupplied optional input appearing as a sub-expression rather than as the whole step or argument; a path through an absent optional anywhere but the two places §5.2 permits absence to skip a step |
| 49 | A `supersede` whose operand is neither an input nor a name bound by an earlier `create` at the top level of the outcome |
| 50 | A `use` importing a name its module does not declare; a `default` expression reading an input or another attribute, which would make the expansion order-dependent |
| 51 | A body that does not close on its opening line and puts a clause on that line; a line that can only be a continuation and is not indented deeper than the clause it continues (§9.1) |
| 52 | A normative statement in §1 to §9 — anything the text says is rejected or is a publish error — that does not cite the check enforcing it. It verifies that a citation is **present**, never that it is **right**: two of the first twelve named a check whose text did not cover the statement, and both were found by reading rather than by running. Its reach is bounded in one way worth knowing: it recognises a fixed list of phrasings. A proximity window used to shield any statement near a citation, which gave a demonstrated false pass, so the citation must now be in the same **sentence** as the statement. An earlier draft of this row claimed it would have caught the four rule-and-check divergences that motivated it; running the predicate over those four shows it catches **one**, and the two it misses are the two that produced blocking defects. What it does is enforce the discipline going forward, for the phrasings it knows |
| 53 | A `mirror` that binds a machine or declares a transition other than `erase`, each of which would give it a way to be written; an `extends` or a `part`/`owner` pair joining a mirror to a type this store owns, in either direction — a composition binds the part's lifetime to the whole and a mirror's lifetime belongs to another system, and a mirror composing with or extending another mirror is allowed, since they are ported and cut over together; an outcome that `call`s or `create`s into a `mirror` type (§2, ADR-0075, ADR-0101). An observation kind's collection on a mirror is not such a pair: an observation is this store's record about the object, not the other system's state, and only the import writes one there (§6.8); a `mirror` whose `ref` stores its value and names a type this store owns, since a type is cut over only after every type referencing it (ADR-0075) |
| 54 | An observation kind with no `as`; a subject that declares a part of an observation kind itself, which the kind's `as` adds; a `unit` on a field that is not `int` or `decimal`; a field named `subject`, `corrects`, `occurred_at`, `recorded_at`, `recorded_by_kind`, `created_at` or `created_by_kind`; a kind's invariant reading anything but its own fields, an aggregate, a scan of a type, a metric or a call but `length`, `trim`, `add_months`, `whole`, `is_whole`, `contains`, `starts_with` or `ends_with` among them, decided over the parsed expression (§6.8, ADR-0164, ADR-0276, ADR-0285) |
| 55 | A label named anywhere but a metric's `from` — a guard, an invariant, a derivation or an outcome value (§6.8) |
| 56 | A metric with neither `from` nor `combine`, or with no `value`; a `combine` naming an undeclared metric, or itself directly or through another; a `from` naming none of the eight sources; a dimension path longer than two hops; a personal attribute or field read anywhere in a metric — its filter, a `count(where …)`, a `count(distinct …)`, a dimension, a flag or its value (§6.9, ADR-0106) — and, where an actor type marks its identity personal, any attribute of type `identity`, a copy of an identity being the identity *(added 2026-10-14; the audit's personal data R8)*; `avg`, `median`, `percentile` or a time bucket outside a metric; `metric(…)` anywhere but a `require` clause of a `create`, `do` or `act`, another metric included; `over last` on a metric with no `window on`, other than one that splits its spans or a combined one each of whose inputs it windows, at any depth (ADR-0128, ADR-0142, ADR-0299); `split by` on a source that is not a type's spans, `window on` beside `split by`, or `.period`, `.piece_start` or `.piece_end` read without it (ADR-0142); a reference binding a dimension the metric does not declare (§6.9); a comparison of a row's `.transition` with a string naming no transition of the type; a `percentile` whose `p` is not a numeric literal, or is outside `(0, 1]`; a combined metric no one of whose inputs has every dimension it names (ADR-0148), or two set-valued dimensions through different sets (ADR-0146) |
| 57 | `observe` or `flag` on a clause of an `assert` or an `erase`; a clause marked both `observe` and `flag` (§5.1, ADR-0111) |
| 58 | A `backdatable` or an `occurred within` without a duration in the closed set of §8.3; `backdatable` on an `assert`, an `erase` or an `only via` transition (§4.2); `entered_at`, `time_in`, `held` or `intervals(…)`, in a metric or over `this` in a derivation, naming what is not tracked — the state, an enum attribute or a singular stored reference — `time_in` taking a state only (§8.3, §6.9). In the flow format both checkers decide `entered_at` and `time_in` wherever an expression is typed, a derived attribute, an invariant, a uniqueness condition and a backfill included. *(Implemented 2026-10-14: they were decided in a transition's guards and effects alone, and `time_in` of a member in a derivation answered `0 s`; the audit's values G2.)* |
| 59 | `assignee` on a set-valued `ref`, a `part`, an `owner` or an end that does not store its value; an `assignee` whose target type does not mark exactly one `identity` attribute `actor`; `actor` on an attribute that is not `identity` (§6.10) |
| 60 | A concrete type with a personal attribute, inherited ones included, or with a transition taking a personal input, a bound machine's included, that declares no `erase`, its own or its machine's, so every personal value can be erased (PRD D8, ADR-0133, ADR-0134); a machine is not held to it, its binders are; until ADR-0133 only a type taking part in supersession was held to it (§6.4, ADR-0087). An attribute or input personal under any earlier version counts, so a type keeps its `erase` once it has needed one; a type taking part in supersession that holds nothing personal needs none, and the group's erasure passes over it; any two types of one group, however a chain or a family joins them, that each declare an `erase` declare the same inputs, by name, type and optionality, a default not compared (ADR-0299); and a type declares at most one `erase` (ADR-0147) |
| 61 | A metric reference in a guard whose argument reads a value an outcome applied earlier in the same request writes: an input a caller binds from what its own outcome sets, in a transition reached by a `call` or `create`, at any depth, or a member a caller's or a whole's outcome wrote before a call or a cascade reached the guard, which publishing finds through a reference of the guard's object and a request finds otherwise, reporting it not run; a transition's own writes, which follow its guards, are not such a value. The store as the request found it cannot hold it (§6.9, ADR-0092, ADR-0147, ADR-0299) |
| 62 | An `actor` identity with no kind of `human`, `agent` or `service`; a type marking more than one `identity` attribute `actor`, since a type holds one kind of actor, named by one identity (§3.1, ADR-0110) |
| 63 | **Withdrawn** (ADR-0114). It held a metric's audience to the actor, and metrics no longer declare an audience |
| 64 | `actor` read anywhere but an outcome value: in a guard, an invariant, a derivation, a filter, a metric, or any clause of a type or an observation kind (§8.1, ADR-0114) |

Reported without failing: each creation into a state other than its lifecycle's first — the first state its declaration lists — with the `do` transitions into that state it skips, from the states the first leads to without passing through it; for each, which of its clauses the creation carries, which the type holds as invariants of the same name and which nothing carries; and every invariant the creation is checked against (ADR-0109); which transitions enter a closed-category state with no `only via` list, so the choice is visible where it is made rather than mandatory (ADR-0070); which of a machine's creations a binder has replaced by declaring its own, named one by one along with the guards carried over from each, since adding a creation to a binder silently removes them and nothing in that type's own text shows it; a `cascade` whose target transition's from-states do not cover every non-terminal state of the part's machine, naming the uncovered ones — the strict form, deliberately, since whether an uncovered state is reachable when the trigger fires depends on guards on other transitions and nothing tracks that; a declared input nothing reads; a guard whose remedy class was inferred, and what was inferred; a guard, or a filter, whose value can be `unknown` through an optional it never tests (§8.2, ADR-0103); which invariants compile to a database constraint on this backend; which transitions are **sweepable** (ADR-0048), meaning their guards decompose into an indexable prefilter over stored attributes, state and category, plus a residual evaluated only on the candidates that prefilter returns — a transition that is not sweepable is refused by `available` rather than silently scanning a type, so a time-driven transition that is not sweepable has nothing to find its objects. Of those, the ones worth polling are the ones with a guard declared `temporal` and none declared `unreachable_from_here`, which is what excludes a window that has already closed (§5.1); which derived attributes are queryable; each loop's declared bound, attributed to the loop, and the **observed** maximum fan-out over the live objects, replacing the worst-case product across nested loops, which multiplied invented numbers into a total that looked authoritative and meant nothing (ADR-0071); each dropped-and-added attribute pair that may be a rename; every `observe` clause, so a trial is never mistaken for a rule (ADR-0085); every `flag` clause, so a flag is never mistaken for one either (ADR-0111); each metric dimension whose value names an actor, so an upper layer can put reads split by person behind its own door (ADR-0114); every guard reading `entered_at` of a state a backdatable transition enters, or of a member one writes, since backdating can shorten the wait it measures, within the bound (ADR-0099, ADR-0101); each transition a metric guard makes unsweepable (§6.9); how many pending proposals a publish would invalidate; the objects each mapping will rewrite, and the invariants a mapping would leave violated, with each object and whether an `admit` covers it; and every other open change the publish will supersede (ADR-0105).

## 11. Questions the author has answered

All thirteen were ruled on by the author on 2026-09-08, after a survey of the first consumer's production code supplied the evidence.

| # | Question | Answer | Where |
|---|---|---|---|
| 13 | What a replacing creation owes the machine whose creation it replaced | **Changed.** The machine's creation guards bind any creation that replaces it. The hole was live in production: a warranty contract is creatable under a delivery permission by a principal holding no warranty permission at all | ADR-0065 |
| 7 | Whether a `cascade on` clause should carry arguments | **Changed.** It may. The first-consumer walkthrough already wrote one, and the production cascades carry behaviour for the same reason | ADR-0066 |
| 12 | Whether `serial` and `quantity` are the right two tracking modes | **Changed.** A third, `record`. Three of the first consumer's entities are serial-identified, twelve or more are not physical things, and none is quantity-tracked with counters. *(Corrected 2026-09-24: its bulk accessories are a stock level counted down by service, which the design models as a `quantity` lot with a counter (question 10, D279, D336).)* | ADR-0067 |
| 9 | Whether `money` should carry its currency at runtime | **Refused.** The currency stays in the declaration, so a mismatch is a publish error rather than a production one, and a multi-currency model declares an account per currency as ledgers do anyway | ADR-0068 |
| 8 | Whether an evaluator should return a value | **Refused.** A verdict only. An external system that assigns is an externally owned type *(the term ADR-0080 gave what this answer first called a mirror; a `mirror` is now only the cutover marking)*, which is what the first consumer's own design intent for its accounting system already proposes | ADR-0069 |
| 1 | Whether `only via` should be mandatory into a closed state | **Refused, and reframed.** Two of the first consumer's own transitions into closed states must stay requestable. Its real authority boundary is the undo of a committed decision. Reported, not mandated | ADR-0070 |
| 4 | Whether mandatory `limit` and guard names earn their friction | **Kept, and the report changed.** Both stay; the worst-case product across nested loops goes, replaced by each loop's own bound and the observed maximum over live objects | ADR-0071 |
| 2 | Whether `referrers` should be filterable by type | **Changed, smallest version.** An element gains a comparable `.type` | ADR-0072 |
| 3 | Whether inline `states` and a shared `machine` should look alike | **Changed.** Both spellings, in both places | ADR-0072 |
| 5 | Whether declaring an inverse should imply an index | **Already answered; closed.** §3.1 says a stored end is always available to a filter and rejects marking it, which is an index | ADR-0072 |
| 6 | Whether confidentiality should be per-attribute | **Refused.** No need in the first consumer: no field-level access control anywhere, and no cost, margin or salary column to protect | ADR-0072 |
| 10 | Whether a `counter` should hold `money` and go negative | **Deferred.** Non-negativity does move out of `counter` and into an invariant. *(Corrected 2026-09-24: this answer first said the counter is unexercised by the first consumer, which "stores no stock level". It keeps one for bulk accessories, counted down when a service consumes them, which the design models as a `tracking quantity` lot with a counter and `nonneg`, so the counter is exercised; whether it should hold money stays deferred, D279, ADR-0103.)* | ADR-0072 |
| 11 | Whether `only via` needs a form naming a family | **Agreed, not built.** No family in the first consumer needs it; issue tracking does. The family must be named explicitly when it is built | ADR-0072 |

Two answers moved because of the survey rather than the argument. Per-attribute confidentiality looked likely and turned out to have no need at all. The money counter turned out to rest on a mechanism the first consumer was then thought not to use. *(Corrected 2026-09-24: it keeps a stock level for bulk accessories, question 10, D279.)*

## 12. What is still open

Not questions about the language, which is settled, but things the record knows it has not established.

- **A counter someone maintains as the remedy for a slow scan.** The first consumer keeps one, for bulk accessories counted down by service (question 10, D279), so the counter is exercised. No one yet maintains one to replace a scan, which is what ADR-0072 offers it for, and the money counter stays deferred until someone does. *(Corrected 2026-09-24, D336: this bullet said nothing in the record exercises the counter at all.)*
- **Whether `quantity` earns its place.** The survey that produced the third tracking mode found no quantity-tracked type in the first consumer; the audit of 2026-09-24 found one, the bulk-accessory lot (D279). The orders case study needs it too and ADR-0050's reasoning holds, so it stays. *(Corrected 2026-09-24, D336.)*
- **The commitment boundary.** ADR-0070 records that a deployment's authority attaches to undoing a commitment, and that nothing in the model distinguishes that from any other transition. One deployment names the concept; a second would justify a construct.
