# The flow description format

Status: **format 1**, adopted as draft 2 on 2026-09-26 and named format 1 by ADR-0182 on 2026-10-11, shipped with release 0.3.0 and held to ADR-0180's promise from 1.0.0 (ADR-0214). Under ADR-0180 a description valid under a release stays valid and means the same under every later one of its major version, and the samples as they stood on 2026-10-11 are frozen as format 1's corpus in [`flow-format/format-1/`](flow-format/format-1/), which every release must check and pass. This is the one written form of an ObjectFlow flow (ADR-0116), with its terms taken from UML, SCXML and Kubernetes (ADR-0115, Appendix A). It is the normative definition of how a flow is written. Its machine-readable half is the schema [`flow-format/flow.schema.json`](flow-format/flow.schema.json) (§2), and [`scripts/check-flows.py`](../../scripts/check-flows.py) implements every rule stated here; each rule names the step and the finding code that enforce it. Where this document and the implementation disagree, both are wrong until one is corrected, and `scripts/check-flow-format-doc.py` holds them to each other. The meaning of every form is the meaning of the declaration it converts to, defined in [`declaration-syntax.md`](declaration-syntax.md), which remains the definition of the declaration model; this document does not restate the engine's semantics. The format expresses every construct of the model since 2026-09-26; Appendix B says where each is written.

## 1. Scope and conformance

A **flow description** is one YAML file declaring one **module**: its state categories, its enumerations and its types, and for each type its attributes, states, conditions, transitions and metrics. A description is **valid** when all six steps of §7 accept it with no fatal finding. Only a valid description can be proposed for publication. A module MAY also carry an **examples file**, the claims about its behaviour that the engine runs (§11).

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119 and RFC 8174, when written in capitals.

Every word in a description is one of two kinds, and the examples in this document and in the walkthrough colour them apart:
- **Reserved**: a key or value this format defines, such as `transitions`, `kind`, `external`, `guards` or `deny`, and the words of the expression language. The full list is §10. A reserved word means the same thing in every description.
- **Named by the author**: a name the description itself declares, such as a module, a type, a state, an attribute, a condition, a transition, a metric, an enumeration or one of its values, or a category, and every later use of that name. Descriptions and expressions are the author's text.

## 2. The file

1. A file MUST be UTF-8 YAML holding exactly one document, which is one module. A byte-order mark at its start is no part of it; a bidirectional control or an invisible formatting character anywhere else, U+00AD, U+061C, U+180E, U+200B to U+200F, U+202A to U+202E, U+2060 to U+2064, U+2066 to U+2069 or U+FEFF, MUST NOT appear, since it can make a source read otherwise than it shows; the finding names the first and its line (ADR-0190 decision 9). (step 1, `yaml`)
2. Only `true` and `false` are booleans. `yes`, `no`, `on` and `off` are ordinary words, so a value named `NO` stays a name. No other scalar is resolved by the loader: a timestamp or a date stays a string, read as the type it fills (ADR-0148). (step 1)
3. A mapping MUST NOT contain the same key twice. A YAML loader would otherwise keep the last one silently. (step 1, `yaml`)
4. Inside an inline list `[…]` or an inline mapping `{…}`, a scalar value containing a comma, a question mark, a colon followed by a space, a bracket, a brace or `#` MUST be quoted, as YAML requires; for example `{ type: "decimal(10,3)" }`. A nested inline list or mapping is not a scalar and is written unquoted, as a cascade's `{ on: [pay, reject], transition: close, limit: 20 }`. Unquoted, such a value either fails to parse (step 1, `yaml`) or parses into the wrong structure (step 2, `schema`). Anywhere, a value containing a colon followed by a space MUST be quoted or written as a folded block after `>-`; an aggregate's body does contain one, as in `sum(i in this.intervals: i.duration)` (step 1, `yaml`).
5. Comments begin with `#` and are ignored. A comment's `#` MUST begin its line or follow a space, as YAML requires, or follow an inline mapping's `:`; `"done"#note` is refused (D711). A tab MUST appear only inside a quoted scalar, a block scalar's content or a comment, though YAML 1.2 lets one separate tokens; anywhere else, such as after a key's colon, before a comment or indenting a line, it is refused at its line (D710). (step 1, `yaml`)
6. Nothing in a description has a default: every required key is written, including `tracking` and every condition's `remedy`. (step 2, `schema`)
7. A description SHOULD name its schema on its first line, as `# yaml-language-server: $schema=<path to flow.schema.json>`. Editors built on the YAML language server read this line to validate the description and describe each key as it is typed; a relative path is resolved from the description's own location. (not checked)
8. Each line a quoted scalar continues onto MUST be indented with spaces past the column of the key or `-` of the block collection holding it, as YAML 1.2 requires; a tab does not indent it. Under `- "a`, for example, the next line begins right of the `-` (D711). (step 1, `yaml`)
9. An anchor, an alias and a tag MUST NOT appear: a description writes each thing once, and a value is read as it is written, so `!!str 1` is refused, never read as text (D711, D712). (step 1, `yaml`)

**The schema.** [`flow-format/flow.schema.json`](flow-format/flow.schema.json) is a JSON Schema (draft-07) of a description's structure, versioned with this document's format, format 1, and carrying a description of each key for editors. It is normative for structure only, which is step 2 of §7: what it cannot express, the order of declarations, the names a description declares and uses, and the attributes a state requires, is stated in this document and checked in steps 1, 3 and 4. Its `$id` is the address every release publishes it at, `https://github.com/rxdu/object_flow/releases/latest/download/flow.schema.json`, the latest release's; each release's own is beside its archive, `https://github.com/rxdu/object_flow/releases/download/v<version>/flow.schema.json`. Format 1 only adds (ADR-0180), so the latest schema validates every format-1 description (ADR-0227).

## 3. Names

| What is named | Form | Example |
|---|---|---|
| module | lower case with underscores, starting with a letter | `inventory` |
| type, enumeration, observation kind | upper camel case | `InventoryItem`, `Condition` |
| state, enumeration value | upper case with underscores | `RESERVED`, `DAMAGED` |
| category, attribute, observation, invariant, condition, transition, metric, flag | lower case with underscores | `reserve`, `not_damaged` |

(step 2, `schema`)

1. A name MUST be unique among the names of its section, and a type, machine, enumeration, sequence or evaluator MUST NOT share its name with one a module in its closure declares, the modules it imports and theirs (step 3, `names`; the model's check 33). A type, machine or enumeration MUST NOT share its name with one any module checked or loaded with it declares, since one store holds them all (step 3, `names`; ADR-0163). A type or an observation kind MUST NOT be named as another one any module checked with it declares, ignoring case, nor as a built-in type, `Operator`, `Proposal`, `DeclarationChange`, `Subscription` or `label`, since a store keeps each type's objects, an observation kind's among them, in a table named by its name in lower case (step 3, `names`; `DESIGN.md` §9; ADR-0265). Nothing a module declares is named `ActorKind`, which qualifies a kind of actor (§5; step 3, `names`; ADR-0269). A repeated key is refused by step 1.
2. **Every name MUST be defined before it is used.** A module declares, in this order, `module`, `imports`, `publishing`, `categories`, `enumerations`, `values`, `sequences`, `evaluators`, `machines`, `types`, `metrics` and `migration`; a machine declares, in this order, `description`, `requires`, `states`, `conditions` and `transitions`; a metric declares, in this order, `description`, `measure`, `state`, `transition`, `source`, `item`, `split_by`, `filter`, `dimensions`, `group_by`, `time_dimension`, `expression` and `flag_when`, and a combined metric `description`, `input_metrics`, `group_by`, `expression` and `flag_when`; a type declares, in this order, `description`, `abstract`, `extends`, `mirror`, `history`, `tracking`, `state_machine`, `taken_by`, `attributes`, `inherited_parts`, `observations`, `states`, `derived_attributes`, `summary`, `invariants`, `conditions`, `transitions` and `metrics`. The machines and types of a module form one group and MAY reference each other in any order, as related types must (ADR-0117); a reference MUST name a type the module declares or imports (step 3, `names`). Every other name is defined before it is used, except that a cascade's `on` and an attribute's `survives`, and those of an entry in `inherited_parts`, name transitions of the type, which follow its attributes (step 3, `order`).
3. Reserved words of the text language MAY be used as names, as `declaration-syntax.md` §9.2 allows, with these exceptions (step 3, `names`):
   - a category MUST NOT be named `any`, `terminal` or `superseding`, and a transition MUST NOT be named `any` (the text language's check 33), nor `migrate`, `import` or `redact`, the names the engine's own events carry (`DESIGN.md` §7, ADR-0148);
   - an attribute, including an observation's, MUST NOT be named `state`, `inputs`, `actor`, `this`, `now`, `referrers` or `this_event`, since an expression resolves those words before any attribute;
   - a member MUST NOT be named `id`, `open`, `created_at`, `created_by_kind`, `recorded_from` or `declaration_version`, which every object has, since it would shadow them, or `imported_at`, kept for a mirror's member withdrawn before 1.0.0 (§5; the model's check 33; ADR-0210 decision 3); a member named `type`, `recorded_by_kind`, `actor_id`, `intervals`, `transitions`, `attempts` or `labels`, which an object answers by a path alone, is the type's own, the object's of that name not read on the type, which step 3 notes (`hides_member`; §5; ADR-0216);
   - an attribute MUST NOT be named `<reference>_id` where `<reference>` is a single reference of its type, its own or inherited, since the store keeps the reference in a column of that name (`storage-schema.md` §3.2; D578): a store could not be created for the type, which before 2026-10-11 only the core found, as a `500` on load;
   - an attribute the store keeps under its own name, a single value that is no reference, MUST NOT be named `version`, `last_event`, `state_source` or `superseded_by`, the columns every row of its type's table has, on every type, and an observation kind's MUST NOT be named `subject_id` or `corrects_id` either (`storage-schema.md` §3.2; ADR-0265);
   - an attribute the store indexes by its own name, marked `indexed` or `external`, holding a single value that is no reference, MUST NOT be named `asserted`, nor `<a>_key` beside an attribute `a` declaring `unique`, nor `<a>_fold` beside the actor identity `a`, since its index would take the name the store gives its own index on the state's source, a uniqueness's key or the identity folded (`storage-schema.md` §5; ADR-0267);
   - a condition MUST NOT be named `<attribute>_provided`, or `actor_known`, `actor_active`, `occurred_within`, `whole_open`, `not_erased`, `successor_not_superseded`, `subject_open`, `corrects_current`, `subject_owned`, `value_in_range` or `proposal_pending`, and an invariant MUST NOT be named `<state>_invariant` with the state in lower case, `<attribute>_unique`, `<attribute>_not_blank` or `identity_taken`, since those are the names of generated guards and invariants (§4.8, §6), and a refusal naming one would not say which it was: `<attribute>_unique` is the invariant a `unique` attribute, an external identifier, or the stored end of a one-to-one relationship generates, and the name a refusal of a duplicate carries, `<attribute>_not_blank` the one an attribute marked `not_blank` generates, the type's own or one it inherits (ADR-0257), and `identity_taken` the one an actor's identity generates, which another actor of any type holds (ADR-0190 decision 4).

## 4. Structure

### 4.1 The module

| Key | Required | Value |
|---|---|---|
| `module` | yes | the module's name |
| `imports` | no | a mapping from another module's name to the list of its types, enumerations, sequences, evaluators and machines this module uses, and the observation kinds its types declare that this module records (§4.8, ADR-0270), never a value (§4.20); where that module is among the files checked, before this one, each name MUST be one it declares (step 3, `names`), and where it is not, step 3 reports an `imports` notice, since steps 2 and 3 cannot check what is imported from it; a module does not re-export the names it imports, so each name is imported from the module that declares it (ADR-0122) |
| `publishing` | no | `taken_by`: the kinds of actor that approve the store's next version, `[human]` or several (§4.1, ADR-0187) |
| `categories` | yes | the list of state categories the module's states use. `closed` is in every vocabulary whether or not it is listed, and has the meaning `declaration-syntax.md` §1 gives it: work is open until it enters a `closed` or final state, which the standard metrics read. Any other category is a name the author chooses, such as `to_do` or `in_progress`, which an expression may read, as `state.category`, and to which the engine gives no meaning |
| `enumerations` | no | a mapping from an enumeration's name to its list of values |
| `values` | no | a mapping from a value's name to its declaration, a group of fields an attribute or an input names as its type (§4.20) |
| `sequences` | no | a mapping from a sequence's name to its `description` (§4.12) |
| `evaluators` | no | the systems outside the store a guard may ask (§4.18) |
| `machines` | no | a mapping from a shared state machine's name to its declaration (§4.10) |
| `types` | yes | a mapping from a type's name to its declaration (§4.2) |
| `metrics` | no | metrics that combine other metrics, across the module's types (§4.9) |
| `migration` | no | how a publish of this version moves the live objects of the version before it (§4.16) |

**Who approves a version.** `publishing: { taken_by: [human] }` says that only an actor of those kinds approves the store's next version, the built-in `DeclarationChange`'s `publish`, as a transition's `taken_by` says who takes it (§4.8): an actor of another kind is refused `invariant_violated`, the invariant `publish_taken_by` on the change, with the remedy `delegable`. It is read from the **installed** version, never from the one under approval, which could otherwise drop its own rule; the store's operator always may approve, so no declaration shuts every approver out. A module that declares it declares the same kinds as every other module of the version that does (`names`); where none does, an agent's approval is refused the same way and any other kind's taken, the application's gateway deciding among them (ADR-0187 decision 1, ADR-0195 decision 4).

### 4.2 A type

| Key | Required | Value |
|---|---|---|
| `description` | yes | one or more sentences saying what an object of the type is |
| `abstract` | no | `true` for a base with no objects of its own (§4.14) |
| `extends` | no | the abstract base the type inherits from (§4.14) |
| `mirror` | no | `true` for a type another system owns, written only by the import (§4.15) |
| `tracking` | unless inherited, or the type is abstract | `record`, `serial` or `quantity` (`declaration-syntax.md` §2) |
| `state_machine` | no | the shared state machine the type binds (§4.10), in place of its own `states` |
| `taken_by` | no | the kinds of actor that may take every transition of the type that declares no `taken_by` of its own, a bound machine's included, `[human]` or several (§4.8); a subtype does not inherit it, as it inherits no transition (ADR-0182 decision 5) |
| `attributes` | no | §4.3 |
| `inherited_parts` | no | on a subtype, how each part it inherits from an abstract base goes with its final transitions (§4.14) |
| `observations` | no | §4.4 |
| `states` | unless the type binds a `state_machine` or is abstract | §4.5 |
| `derived_attributes` | no | §4.11 |
| `summary` | no | the members a listing returns by default, `state` among them (`DESIGN.md` §5.2); each MUST be `state` or a member of the type (step 3, `names`) |
| `invariants` | no | §4.6 |
| `conditions` | no | §4.7 |
| `transitions` | unless the type binds a `state_machine`, is abstract, or is a mirror | §4.8 |
| `metrics` | no | §4.9 |

### 4.3 Attributes

Each attribute is a mapping with exactly one of `type` and `reference`. (step 2, `schema`)

| Key | Value |
|---|---|
| `type` | a built-in type (`string`, `bool`, `int`, `decimal(p,s)`, `money(ccy)`, `timestamp`, `date`, `duration`, `identity`, `actor_kind`, `file`, `event`) or an enumeration's name, which the module declares or imports, or the name of a value the module declares (§4.20) (step 3, `names`), `[]` making the attribute a set of values; or `counter`, on a type tracked by quantity (§4.17). A `decimal(p,s)` holds 1 to 18 digits, its scale within them, wherever a type is declared (step 3, `names`; ADR-0143) |
| `reference` | the name of a type the module declares or imports; `[]` makes the attribute a set of references |
| `opposite` | the attribute of the referenced type that is the other end of this relationship (UML `Property::opposite`) |
| `stored` | `true` on the one of two single ends that holds the value |
| `aggregation` | `composite` on a whole's end: the referenced objects are its parts (UML `AggregationKind::composite`) |
| `cascade`, `survives` | on a composite end: what its parts do when the whole takes a transition (below) |
| `follows` | on a single reference with no `opposite`: the transitions of the object it refers to that this object follows (below) |
| `optional` | `true` if the attribute may be without a value; otherwise it always has one. A set, of values or of references, is never absent: a creation that does not take it as an input creates it empty (ADR-0122). On a set, `optional` lets `clear` empty it (step 4, `check 17`), and on an observation kind's field it lets a recording leave the set out, recorded empty (§4.4, ADR-0275) |
| `default` | the value a creation that does not take the attribute as an input gives it (§4.17) |
| `identifier` | the value is minted from a sequence when the object is created (§4.12) |
| `external` | the system that owns the value, such as `ledger`: its values are unique for each source, a legacy key the import keeps under `legacy` among them, and it MAY be optional, as an object not yet matched to that system has none (§4.15) |
| `unique` | `true` if no two objects of the type may hold the same value; `in_scope`, `with` and `where` restrict it (§4.12) |
| `indexed`, `personal` | as `declaration-syntax.md` §3.1 defines them |
| `not_blank` | on one `string`: `true` if a text empty once trimmed, as `trim` reads white space, is never written. An input taking it by its name is refused `invalid_input`, `malformed`, and every write is held by the invariant `<attribute>_not_blank`, `<attribute> is null or trim(<attribute>) != ""`, which the engine generates after the type's own, so `may_admit` and `admit` name it and a publish over objects holding a blank text decides each (ADR-0146). The text written is as sent. It marks no set, no value's field and no observation's field, and a machine's required attribute takes none (step 3, `names`; ADR-0257) |
| `media_types` | on a `file` or `file[]`: the media types it takes, at least one, each `type/subtype` or `type/*` in lower case with no parameters, none twice (step 2, `schema`); a file of another is refused, and without it any is taken (ADR-0239); on any other type it is refused (step 3, `names`) |
| `actor_kind` | `human`, `agent` or `service`, on the `identity` attribute of a type whose objects make requests; the identity names one actor across every such type, compared without the case of its ASCII letters, a letter outside ASCII as written, as an index on SQLite's `lower` can serve it, and a request naming it in another ASCII case resolved to its holder (ADR-0194 decisions 1 and 5), a second holder refused by the generated invariant `identity_taken`, and is not empty, holds no whitespace at its ends nor any but a space within, no character that shows nothing, and is not shaped as an object's id, else `malformed` (ADR-0190 decision 4, ADR-0192 decision 6) |
| `assignee` | `true` on a reference that names who is responsible for the object |
| `unit` | the unit of a measured value |
| `description` | one sentence, where the name alone does not say what the attribute holds |

`unit` applies only to an observation's attribute, and `unique`, `indexed`, `identifier`, `external`, `default`, `actor_kind`, `assignee`, `opposite`, `stored`, `aggregation`, `cascade`, `survives` and `follows` only to a type's attribute, since the model has no form for them elsewhere. (step 3, `names`)

**Relationships.** Both ends of a relationship are declared, each on its own type, so that a type reads completely on its own, and each names the other with `opposite`; the two ends MUST name each other and be in one module (step 3, `names`). Exactly one end stores the value, as `declaration-syntax.md` §3.3 fixes: of a single end and a set end, the single one; of two single ends, the one marked `stored`; two set ends cannot store a pair, which is then a type of its own with a reference to each side (step 4, `check 41`). An end with no `opposite` is a reference with no named way back, and MUST be single (step 3, `names`), except a set a machine requires, whose opposite its binder's end names (§4.10). Of two single ends, the value the stored end holds is held by no other object of its type: the relationship is one-to-one, and the store refuses a second holder as it refuses a duplicate of a `unique` attribute (ADR-0122).

**Composition.** An end marked `aggregation: composite` makes the referenced objects **parts** of this one, which is their **whole**: a part belongs to exactly one whole, so its end back MUST be single and required (step 3, `names`), and a part lives no longer than its whole. Creating a part MUST be `only_via` a transition of the whole (§4.8; step 4, `check 11`). On the composite end:
- `cascade` is a list of clauses `{ on: [<transition of the whole>, …], transition: <transition of the part>, inputs: { … }, limit: <n> }`: when the whole takes one of the transitions in `on`, each part takes `transition` with the inputs given, which are expressions over the whole and the triggering transition's inputs; `limit` bounds the parts it drives in one request, those passed over in a final state not counted, and a request that would drive more is refused with `over-limit` (ADR-0122). The part transition MUST exist, MUST NOT be initial or an assertion, since an override is requested and never caused (ADR-0163), and MUST receive the inputs it requires, each input reading every name over the whole (step 3, `names`; D709). A part already in a final state is passed over, and a part whose guards refuse aborts the whole request.
- `survives` is `true` if the parts outlive every final transition of the whole, or the list of transitions they outlive.

Every transition of the whole into a final state, an assertion whose `to` lists one included, MUST be covered by a cascade or by `survives`, and none by both (step 3, `names`; the model's check 37, ADR-0058, ADR-0146).

**Following.** A reference may declare `follows`, a list of clauses `{ on: [<transition of the type it refers to>, …], where: <expression>, transition: <transition of its own type>, inputs: { … }, limit: <n> }`, `where` optional (ADR-0292, ADR-0295). When an object takes a transition in `on`, each object holding the reference to it takes `transition` in the same request, so a module the referred-to one may not import can have its objects end or move with another's; the module declaring the type referred to neither imports nor names them. A follower is driven as a cascade's part is: one in a final state is passed over and not counted, and a clause with a `where` drives only the followers it holds for, one it does not hold for not counted, a `where` that is unknown not holding; every follower a clause drives takes `transition`, and its refusal refuses the whole request as `call_refused`, naming the follower, a state `transition` is not taken from included (`DESIGN.md` §5.5, ADR-0301); more followers than `limit` are refused with `over-limit`, never truncated. Once the last of a reference's clauses for a transition has run, each live follower still holding the reference that none of them drove refuses the whole request `unsatisfied`, with the generated clause `<Type>.<reference>_followed`, its remedy `dependent`, naming the follower, so a state added to the follower's type later is refused until a clause covers it (ADR-0295). A follower meant to stay is selected into an internal transition with no effect, whose event records why. Each clause's `inputs` and `where` are expressions over the follower, as its type's other expressions are: the object it refers to is read through the reference, and `inputs.<name>` reads the triggering transition's inputs, each evaluated as its follower is driven, seeing every write the request made before. A follow stands on a single reference with no `opposite`, declared by a concrete type that is no mirror, to a concrete type, since an end with an `opposite` is reached by a `call` already; its `on` names transitions of the type referred to, none initial nor an erasure, and may name an assertion; its `transition` names a transition of the follower's own type that is not initial, an assertion or an erasure, and receives every input it requires and none it does not take; its `inputs` and its `where` read every name over the follower (D709), and each `inputs.<name>` it reads is an input of every transition in `on`; its `where` is a bool, reads `actor` nowhere (check 64), and reads an input optional in any transition of `on` only as the whole of an expression (check 48) (step 3, `names`). A follow is an edge of the graph of transitions, which stays acyclic across modules: the module declaring a follow is checked with the edges of the types it imports (step 3, `names`; the model's check 12). Followers run after the transition's effect and its cascades, clause by clause in the order the flow declares them, each clause reading its followers and its `where` once as it starts, seeing what the clauses before it wrote, and driving them in creation order (`DESIGN.md` §6).

### 4.4 Observations

An observation is a datapoint recorded about an object and never changed afterwards (`declaration-syntax.md` §6.8). Each has a `kind` (a type name), a `description`, its `attributes` (§4.3), and MAY have a `max_recording_delay`, a duration such as `7 days`, the model's `occurred within`, and `invariants` (§4.6). A recording takes `subject` and its fields, a field marked `optional` only where given and a set so marked recorded empty where left out, and optionally `corrects`, the observation it replaces, which MUST be of the same subject, a correction supplying `subject` too; what a recording and a correction record, when, and which generated guards refuse them, are `declaration-syntax.md` §6.8's, and a kind with a personal field has a generated `forget` (ADR-0146, ADR-0147, ADR-0148). A caller requests a recording, or an effect's `create` makes one in the request that causes it, as `create: { type: Custody, transition: record, inputs: { subject: thing, to_whom: inputs.to_whom } }`, dated by that request and stamping its subject's collection alike (§4.8, ADR-0270). Conditions MAY read a type's observations by the observation's name; an invariant MUST NOT, directly or through a derived attribute, since a recorded fact matters to the flow only through a guard (step 3, `names`; ADR-0146).

### 4.5 States

| Key | Required | Value |
|---|---|---|
| `category` | yes | a category the module declares (step 3, `names`) |
| `description` | no | what it means for an object to be in the state |
| `final` | no | `true` if no transition leaves the state: a final state (UML `FinalState`) |
| `superseding` | no | `true` on a final state an object ends in by being superseded by another (§4.19) |
| `acts` | no | `false` on a state that is not final, of a type that marks an actor identity (§4.3) or of a machine (§4.10), in which its actor does not act: a request whose actor or principal is in it is refused `actor_active`, as in a final state, until a transition leaves it (`DESIGN.md` §6 step 1, ADR-0241). A final state acts never and declares no `acts`, and a type whose objects are no actors declares none either (step 3, `names`) |
| `required_attributes` | no | attributes that have a value whenever an object is in the state; this is the state's invariant (UML `State::stateInvariant`) |

Every transition into a state MUST set each attribute the state requires: by requiring it as an input, by assigning it a value that is provably present, by leaving it in place from source states that all require it, or, for a transition from a state, by a `deny` guard of its own whose condition requires the attribute present, `<attribute> is not null` or `this.<attribute> is not null` among its top-level `and` terms, the effect neither clearing nor assigning it, since the guard is decided before the effect (ADR-0227). A value is provably present when it is `now`, `actor.id` or `actor.kind`, which every request has, a literal, a qualified enumeration value, an input that is not optional or has a default (`inputs.<name>`), or an attribute that every source state requires or that is not optional, or a path from such an attribute or a required input through references none of which is optional to an attribute that is not optional, as `cost_centre.fiscal_year` is (ADR-0173 decision 8); any other expression is not counted, even when it would have a value. A transition MUST NOT clear an attribute its target requires. (step 3, `required`)

### 4.6 Invariants

An invariant is a condition that holds for every object of the type at all times. Each has a `description` and an `expression` (§5). A state's `required_attributes` generate invariants of their own (§6); `invariants` is for any other.

### 4.7 Conditions

A condition is a named test that transitions use as guards.

| Key | Required | Value |
|---|---|---|
| `description` | yes | the condition, stated as what holds when it is satisfied |
| `expression` | yes | §5 |
| `remedy` | yes | what a caller can do when it fails: `self_serviceable` (supply or correct an input of the transition requested), `delegable` (another actor must act), `temporal` (only time will satisfy it), `dependent` (another object must change first) or `unreachable_from_here` (nothing the caller supplies, waits for, or asks of another actor or object will satisfy it from here: another transition must come first, such as one that writes the value the condition reads, or none can); `DESIGN.md` §5.5; a condition whose transition takes no input is never `self_serviceable` (step 3 notice `self_serviceable`, ADR-0122). The declared class is carried as written by every refusal the condition makes, whatever state it fails from, but where an evaluator it asks does not answer, or answers too old, which gives `temporal` (`declaration-syntax.md` §6.2, ADR-0148); an engine neither infers nor corrects it (`declaration-syntax.md` §5.1), and a condition whose remedy differs by the state it fails from is written as two conditions where the verdict must say which |

Every condition MUST be used by at least one transition. (step 3, `names`)

### 4.8 Transitions

A transition changes an object, and every change to an object is one. A transition's name is its **trigger** (UML `Transition::trigger`): a request names the transition it asks for. Each transition has a `kind`: one of UML's three, or one of the two the model adds, which UML has no term for (§4.13, ADR-0119):

| `kind` | Means | `from` | `to` |
|---|---|---|---|
| `initial` | a new object comes into being in a state: the transition from UML's initial pseudostate | MUST be absent | the state |
| `external` | the object moves from a state to another (UML `TransitionKind::external`) | one state, a list of states, or `any` | the state it moves to |
| `internal` | the object changes without changing state (UML `TransitionKind::internal`) | the states it may be taken in, or `any` | MUST be absent |
| `assertion` | the request puts the object into a state it names, from any state, overriding the flow | MUST be absent | the states it may put the object in |
| `erasure` | the object's personal attributes are erased, at any state, a final one included | MUST be absent | MUST be absent |

(step 2, `schema`; every state named MUST be declared, step 3, `names`)

`from: any` is every state that is not final other than the transition's target, so a transition that any other state may take, such as Jira's "all statuses can transition to this one", is written once (`declaration-syntax.md` §4.2). No transition leaves a state for itself: an external transition always changes the state, and a change that keeps it is an internal transition, whose `from: any` is every state that is not final (ADR-0122). *(Corrected 2026-09-27: this said the target state was included, which allowed a transition from a state to itself and left open whether it re-entered the state.)* It stands alone, never in a list (step 2, `schema`), and the checks read it as the states it stands for, so a state added later is covered without an edit.

| Key | Required | Value |
|---|---|---|
| `kind`, `from`, `to` | as above | |
| `description` | no | what the transition does, in one sentence |
| `only_via` | no | the transitions, written `Type.transition`, that alone may take this one, by a `call`, a `create`, a cascade or a follow (§4.3, ADR-0292); no caller may request it (step 3, `names`). `[any]` alone lets every transition of any type take it, and still no caller request it, so a module imported says "only as a consequence" without naming the modules that import it, which come after it (ADR-0217); a part's creation names its whole's transitions all the same (check 11) |
| `proposable` | no | `true` if a request for the transition may be filed as a proposal instead, executed as its approver when approved (ADR-0036); never with `only_via`, since no one requests such a transition (step 3, `names`; the model's check 14). When to propose, and who may approve, are the application's (ADR-0114) |
| `offered_on` | no | on an initial transition: its inputs, each a required reference to one object (a declared input with `reference` and no `[]`, not optional and with no default, or a reference it lists in `required_inputs`), whose object's `availability` offers this creation with that input bound to it, decided by the creation's own guards (ADR-0240); never with `only_via`, since no caller requests such a transition (step 3, `names`) |
| `taken_by` | no | the kinds of actor that may take the transition, `[human]`, or several: sugar for an optional attribute `<transition>_by_kind`, of type `actor_kind`, that the effect's first step assigns `actor.kind`, and an invariant `<transition>_taken_by`, that the attribute is absent or one of the kinds, each written `ActorKind.<kind>` so that no member hides it, each after the type's own (ADR-0176, ADR-0269). An actor of another kind is refused `invariant_violated` with the remedy `delegable`, whether it requests the transition or causes it by a `call`, a `create` or a cascade, and an approver executing a proposal takes it as themself, so an agent may propose what a person takes. A transition that declares none takes its type's `taken_by` (§4.2, ADR-0182). On any transition: an initial, external or internal one, a correction among them, the record it generates being no value it corrects (ADR-0190 decision 5), and an erasure and an assertion, the erasure of a person among them (D579). An agent's generated tools offer a transition only where it, or its type, names `agent`, and any other only for proposing where it is proposable (ADR-0189 decision 1), so a transition an agent takes names `agent`, as `reimbursement.yaml`'s `suggest_nature` does; neither name it generates may be declared by the type, and no `may_admit` admits the invariant, since who may take a transition is never admitted (step 3, `names`) |
| `corrects` | no | on an internal or external transition: the attributes it corrects, which it writes exactly (§4.13) |
| `may_admit` | no | on an assertion: the invariants a request may admit breaking, never one `taken_by` generates (§4.13, D579) |
| `required_inputs` | no | attributes the caller MUST supply; each is written to the attribute of the same name |
| `optional_inputs` | no | attributes the caller MAY supply; each is written if supplied, and one given as null is not supplied unless `clearable_inputs` lists it. An attribute that is neither optional nor defaulted is always required; a defaulted one left out of a creation takes its default (§4.17) |
| `clearable_inputs` | no | on a transition from a state: the optional inputs a null clears. Each, given as null, clears its attribute as `clear` does, a write its event records; left out, the attribute keeps its value. Each MUST be one of `optional_inputs`, and its attribute one `clear` may clear, an optional, singular attribute or stored reference that is no composite end, which no state the transition leaves the object in requires (step 3, `names`; ADR-0262). `availability` names them in each offer's `clearable` (`wire.md`) |
| `inputs` | no | declared inputs, which write no attribute of their own name (below) |
| `guards` | no | a mapping from a condition's name to its enforcement, in the order the guards are evaluated |
| `effect` | no | the list of writes the transition makes, in order (UML `Transition::effect`) |
| `backdating_limit` | no | how far in the past a caller may say the change happened, a duration such as `2 days`; what each transition the request takes then records and checks, and how a failure refuses, are `declaration-syntax.md` §4.2's (ADR-0122, ADR-0147, ADR-0148) |

A **declared input** is a value the caller supplies that is not simply written to the attribute of its name: a reason recorded with the event, a value a guard tests, or one an effect writes elsewhere. Each is a parameter of the transition's trigger, in UML's terms:

| Key | Value |
|---|---|
| `type` or `reference` | exactly one: a built-in type, an enumeration or a value (§4.20), or the type of object it names; `[]` makes it a set |
| `optional` | `true` if the caller MAY leave it out; a set is never optional: the caller supplies the empty set, `{}`, or the input's `default` does (step 3, `names`) |
| `personal` | `true` if erasure redacts it from every event that recorded it |
| `not_blank` | on one `string` input: `true` if a text empty once trimmed is refused `invalid_input`, `malformed`, whether a request sends it, a call passes it, a default gives it or a proposal is filed with it; the text written is as sent (step 3, `names`; ADR-0257) |
| `media_types` | on a `file` or `file[]` input: the media types it takes, as an attribute's are (§4.3) |
| `default` | an expression used when the caller leaves it out; not allowed on an optional input (step 4, `check 20`) |
| `description` | what the input is for |

Every input is recorded with the event, and every expression reads it as `inputs.<name>`, as it reads attribute inputs. A declared input MUST NOT share its name with an attribute the transition takes as an input, and every `inputs.<name>` a transition's guards and effect read MUST be an input of that transition; a condition several transitions use is checked against each of them (step 3, `names`). An input is written to an attribute of another name by an effect, `assign: { location: <attribute>, expr: inputs.<name> }`, and counts as a value provably present when it is not optional or has a default. A guard reads the object as it stood before the request, so on a later act an attribute the transition takes as an input reads its old value, and `inputs.<name>` the new. On a creation, whose object has no earlier value, an attribute the creation takes as an input reads the value supplied, by its name and as `this.<name>`, and one its effect alone writes is absent, so one condition guards a creation and a later act alike (ADR-0251).

A guard's **enforcement** is one of the three validation actions of Kubernetes admission policies:
- `deny`: the transition is refused when the condition fails;
- `audit`: the condition is evaluated, each failure is written to the attempt log as a would-be refusal, linked to the event that applied, and it refuses nothing (step 3 notice `audit`);
- `warn`: a failure is reported to the caller with the result, naming the condition and the remedy that would clear it, is written to the attempt log, marked flagged and counted per condition, and the transition goes through (step 3 notice `warn`).

A guard fails when its condition is false or unknown, whatever its enforcement: an unknown `deny` guard refuses, an unknown `audit` guard is recorded and an unknown `warn` guard raised, as a false one would be (`DESIGN.md` §5.5). A condition's `remedy` on an `audit` or `warn` guard is the one that would clear it, which the warning and the attempt log carry. A recorded `audit` failure or a raised `warn` is a row of the type whose guard failed, naming that object and transition, even where another transition's effect or cascade reached it, since that transition applied: a line's warning raised while its claim's `add_line` creates it is a row of the line's type. A refusal is one row of the requested transition, carrying the clause its verdict names, so a refused call counts under the transition requested (`DESIGN.md` §5.5, §6; `metric-scenarios.md` §12). *(Corrected 2026-09-30, the day it was written: it first gave every row, a refusal's included, to the type whose guard failed, which contradicted the scenarios' determined rule for a refused call.)*

An **effect step** is one of:
- `assign: { location: <attribute>, expr: <expression> }`, which writes the value of the expression (§5) to the attribute, as SCXML's `<assign>` does;
- `clear: [<attribute>, …]`, which removes the values of the listed attributes, which MUST be optional (step 4, `check 17`);
- `add: { location: <attribute>, expr: <expression> }` and `remove: { location, expr }`, which add a value to or remove one from a set-valued attribute, one whose type ends in `[]` (step 3, `names`); adding a value the set holds, or removing one it does not, leaves the set as it is, and the transition still applies (ADR-0122);
- `call: { target: <path>, transition: <name>, inputs: { <input>: <expression>, … } }`, which takes a transition of another object: its guards are evaluated and it records its own event, in the same request (UML's `CallOperationAction`, whose object is its `target`). Where the target's type is known, including a type imported from a module checked earlier, the transition MUST be one of that type's, MUST NOT be an initial one or an assertion, since an override is requested and never caused (ADR-0163), and MUST receive every input it requires and none it does not take (step 3, `names`). Its type is known where the target is an attribute or an input, a loop's item over a set end or a set input, or a path from any of them; a target whose type cannot be known is checked by the publish checks;
- `create: { type: <Type>, transition: <name>, inputs: { … }, result: <name> }`, which creates an object by an initial transition of its type, declared in the module or imported, or records an observation by its kind's `record`, of a kind a type of the module declares or one it imports (§4.4, ADR-0270), and MUST pass the inputs that transition requires, each fitting it (step 3, `names`); with `rest: inputs`, each input of that transition the step does not name is an input of the transition making it, of the same name, declared as the target declares it, required only where the target requires it with no default, a set the target need not be given defaulting to the empty set, `{}`, and passed on, within a loop too, a target taking the rest of its own giving those too, each marked with that target, an observation kind's `subject` and `corrects` never among them, and a name the transition takes itself, one two of its creates derive unlike, or a set the target gives a default of its own, MUST be named by the step instead (step 3, `names`; ADR-0271, ADR-0275); with `each: <name>` and `limit: <n>`, it creates one object for each entry of the transition's input `<name>`, a list the step derives as `rest: inputs` derives its inputs, in the order the entries are given, each entry holding the target's inputs the step does not name, each as `rest: inputs` would derive it, an observation kind's `subject` and `corrects` never among them, and the inputs the step names the same for every entry; the list is never optional and defaults to the empty list, an entry may repeat another, each making its own object, and a request giving more entries than `limit` is refused `over_limit` whole (step 2, `schema`, where `each` has no `limit`; ADR-0290); a step with `each` MUST NOT take `rest: inputs` or `result` or stand in a loop, its list MUST be no input the transition takes or derives and no other step's, no expression reads it, a `limit` MUST NOT stand without `each`, and the target MUST take no entries of its own, nor MAY an entry hold a file or a set the target gives a default of its own, nor a `rest: inputs` take the rest of a transition that takes entries, nor a version rename a field an `each` derives (step 3, `names`; ADR-0290); `result` names the new object for the steps after it, within the loop that binds it where a loop does; a name a `create` or a loop binds MUST NOT be a member of the type or a word an expression resolves first or every object has (`state`, `inputs`, `actor`, `this`, `now`, `referrers`, `this_event`, `id`, `open`, `created_at`, `created_by_kind`, `recorded_from`, `declaration_version`), and a name MUST NOT be bound, by a `create` or a loop, while an earlier binding of it is in scope (step 3, `names`; ADR-0146, ADR-0147, ADR-0299) (UML's `CreateObjectAction`);
- `foreach: { item: <name>, array: <expression>, where: <expression>, limit: <n>, steps: [ … ] }`, which runs its steps for each element of a collection that satisfies `where`, or, with `range: <expression>` in place of `array`, for each number from 1 to that value, an `int`, one that is absent or not positive running no step (SCXML's `<foreach>`), a collection of values running in ascending value order, strings, identities and kinds of actor by code point, numbers and amounts of one currency by value, timestamps, dates and durations by time, `false` before `true`, enumeration members in declaration order and files as given, and a range from 1 up (ADR-0147, ADR-0299). `limit` is REQUIRED and bounds the elements that satisfy `where`, one run each; a request that would run more is refused with `over-limit`, never truncated (step 2, `schema`; `declaration-syntax.md` §5.2). The collection and `where` are evaluated once, when the loop starts, and the loop runs over that snapshot in that order, objects in ascending id order, even where its steps change the collection (ADR-0122). A loop's `array` MUST NOT be a type: a loop runs over a set or a range, never over every object of a type, which a client reaches by `available` and `batch` (step 3, `names`; ADR-0266).
- `supersede: <successor>`, which names the object that supersedes this one, in a transition into a superseding state (§4.19).

Every write stays on the object the transition acts on; another object is changed only by calling one of its transitions or creating it, as its whole's cascade drives a part, or as a follow its own type declares drives it when the object it refers to takes a transition (§4.3, ADR-0292). An effect MAY name a type declared later in the module, since a type often creates or calls objects that refer back to it, which no order of declaration could otherwise allow.

A transition MUST NOT both write and clear one attribute. (step 3, `names`) A clearable input writes its attribute or clears it, as each request gives it, which is not both.

An optional input is read in a step only as the whole of an expression, which is skipped when the input is absent; it MUST NOT appear inside a larger expression of a step, since the step would then be conditional on whether it was given, which the model forbids: behaviour that differs by that is two transitions, each taking what it needs (step 3, `names`; the model's check 48; ADR-0122). An optional input given as null is not supplied, unless the transition lists it in `clearable_inputs`, where it clears its attribute: the input's own write, not a step conditional on it (ADR-0262).

**Refusals.** A request is refused with the first verdict that applies, in the order `DESIGN.md` §6 gives, each with its remedy (`DESIGN.md` §5.5); an example's expectation names the verdict, and for `unsatisfied` and `call refused` the clause and remedy (§11.4, ADR-0122, ADR-0148).

### 4.9 Metrics

A metric is a figure computed from the record of many objects (`declaration-syntax.md` §6.9). It is declared under the type whose rows it reads, since every source of rows belongs to one type (ADR-0118), and takes one of two forms: a fixed measure, or a formula in the model's metric language.

**A fixed measure** names one of two figures the model provides:

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the figure is |
| `measure` | yes | `median_time_in_state`, the median `.duration` of the spans in `state`, so an object that entered it twice counts twice (ADR-0146); or `transition_count`, the number of times `transition` is taken |
| `state` or `transition` | as `measure` requires | a declared state or transition (step 2, `schema`; step 3, `names`) |
| `group_by` | no | the dimensions to group by: `month`, `week`, `actor` (the one who took the transition, only for `transition_count`), or an attribute of the type |
| `flag_when` | no | a mapping from a flag's name to an expression over `value`, such as `"value > 60 days"` |

A `transition_count` counts its transition's events by name, leaving out the import's, a publish's migrations and an erasure's redactions, as the standard metrics do, so two transitions between the same states are counted apart (ADR-0146).

A fixed measure groups and windows as service's `time_working` does in the model (`declaration-syntax.md` §6.9, ADR-0139). A `median_time_in_state` is grouped by the `month` or `week` in which a span began, and by an attribute as it was held when the span began if the attribute is tracked, or as it is now if not; it is windowed on the span's entry. A `transition_count` is grouped by the `month` or `week` in which the transition occurred, by `actor`, the id of the actor who requested it, and by an attribute as it was held before the transition's writes if tracked, or as it is now if not; it is windowed on when the transition occurred.

**A formula** aggregates an expression over the rows of a source, grouped by its dimensions:

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the figure is |
| `source` | yes | the rows: `objects`, the type's objects; `intervals`, each span an object spent in one state; `intervals(<member>)`, each span a tracked member held one value; `transitions`, each transition taken; `attempts`, each request of the type that did not apply, each would-be refusal of an `audit` guard and each failure of a `warn` guard (§4.8), which the members `.enforced` and `.flagged` tell apart; `attempt_counts`, their daily counts; `labels`, each label applied to an object of the type; or the name of one of the type's observations as its `observations` section keys it, such as `inspections`, each observation of it. The format names the collection where the model's metric names the kind (step 2, `schema`) |
| `item` | yes | the name each row is read by, as a `foreach` step names its element |
| `split_by` | no | for a source of spans, `intervals` or `intervals(<member>)`: `day`, `week`, `month`, `quarter` or `year`, the UTC bucket each span is cut at, so that each row is one piece of a span, with `.period`, `.piece_start`, `.piece_end` and its own `.duration` (ADR-0142) |
| `filter` | no | an expression over the row; only the rows it holds for are counted |
| `dimensions` | no | a mapping from a dimension's name to an expression over the row; the figure is computed for each combination of their values |
| `time_dimension` | no | a timestamp over the row, by which a guard's `over last <duration>` selects rows; a metric that splits declares none, since a window clips its pieces (ADR-0142) |
| `expression` | yes | the value, combining aggregates over the rows of one group: `count()`, `count(where …)`, `count(distinct …)`, `sum`, `min`, `max`, `avg`, `median` and `percentile(<p>, …)`; `count` of an expression, `count(r)`, answers nothing over the rows and MUST NOT be written (step 3, `names`; D687). The value combines those aggregates, literals and `now` by `+`, `-`, `*`, `/` and a negative, and MUST NOT hold another form: a comparison, a connective, `not`, `if`, `in`, a row's member outside an aggregate, a call of what is no aggregate, or an aggregate over the rows within another, none of which the engine computes (step 3, `names`; the values audit's M2). Where the rows' types can be told, `sum` and `avg` MUST read a number, an amount or a duration, and `median`, `percentile`, `min` and `max` those or a time or a date; `+` and `-` MUST combine values of one type, a decimal of one scale, so `sum(o.w) + 1.00`, not `sum(o.w) + 1` (step 3, `names`, check 24; M2) |
| `flag_when` | no | a mapping from a flag's name to an expression over `value` and the dimensions |

```yaml
inspection_pass_rate:
  description: The share of applicable inspections that pass, per engineer.
  source: inspections
  item: r
  filter: r.outcome != CheckOutcome.NOT_APPLICABLE
  dimensions:
    engineer: r.subject.engineer
  time_dimension: r.occurred_at
  expression: count(where r.outcome == CheckOutcome.PASS) * 1.000 / count()
  flag_when: { low: "value < 0.900" }
```

The source MUST be one the type has, and `intervals(<member>)` MUST name a member the type declares (step 3, `names`) that is tracked: the state, an enumeration attribute or a single stored reference (step 4, `check 58`). The filter, the dimensions, the time dimension and the expression read the row through `item` and read no other name but `now`, and each member of the row they read MUST be one the source's rows have, as `declaration-syntax.md` §6.9 lists them for each source (step 3, `names`). So `item` MUST NOT be a name an expression reads as something else, such as `state`, `now` or `value` (step 3, `names`). A flag reads `value`, the rounded value, and the dimensions `by` declares, `version` and `actor_kind` only where named there (ADR-0147), and so no dimension is named `value` (step 3, `names`).

A metric that declares `split_by` MUST read a source of spans and MUST NOT declare a `time_dimension`, and a metric that does not MUST NOT read `.period`, `.piece_start` or `.piece_end` (step 3, `names`). Its pieces cover each span's duration as `declaration-syntax.md` §6.9 says, a current span cut at `now` or, on a closed object, where that section's closed-stretch rule stops it; `count()` counts a span once in each period it covers; and a guard's `over last` clips each piece to the window, so the time in the last thirty days is exact at any split (ADR-0142). So `time_in_pool`, split by `month` and grouped by `i.period`, is the time in the pool each month, and a utilisation dividing two such metrics by month is the month's.

**Every type also has the standard metrics** of `declaration-syntax.md` §6.11, with nothing to write: among them `<Type>.refusals`, the requests refused, and `<Type>.flags_raised`, each `warn` guard's failures counted per condition, remedy, kind of actor and week. **A dimension whose value names an actor is marked**, as `declaration-syntax.md` §6.9 states which (D565, ADR-0299), so an application can put a figure split by person behind its own door; a filter narrowing a metric to one person also gives a person's figure, which the marking does not show (ADR-0114 decision 4, `declaration-syntax.md` §6.9).

The rest of the model's rules for a metric are its publish checks (step 4, `check 56`): a dimension reaches at most two hops from the row's object, a hop being a reference followed (`declaration-syntax.md` §6.9, ADR-0147), no personal member is read anywhere in a metric, `avg`, `median`, `percentile` and the time buckets `day` to `year` are used in a metric only, and a guard's `metric(…)` binds only the metric's dimensions and windows only a metric with a `time_dimension` or a `split_by`, or a combined one each of whose inputs it windows, at any depth (ADR-0299), and a `percentile`'s `p` is in `(0, 1]` (ADR-0128, ADR-0142, ADR-0146). A filter, value or flag may range over a collection of the object its row belongs to, within two hops; a metric's value is computed exactly and rounded once, half to even, to its expression's scale (ADR-0146); and a dimension path reads each object as it is now, a set end included (ADR-0128). A row whose dimension has no value is counted in a group of its own, the absent value, never dropped; a row whose dimension reaches a set is counted once under each distinct value it reaches; a group whose rows all lack a body is reported, with the value its expression has over no rows (ADR-0123); and an expression names a state of the metric's type bare, as `time_in(MISSING)`, or qualified, as `Robot.MISSING` (ADR-0122).

**Labels.** Every type carries labels without declaring any: a label is a built-in observation with a `name`, a personal `note` and the `subject_state` the object was in, applied by a request, never declared (`declaration-syntax.md` §6.8). A label is read only as a metric's source, `source: labels`, whose rows have `subject`, `name`, `subject_state`, `occurred_at`, `recorded_at`, `recorded_by_kind` and `declaration_version`, and not the note, which is personal; an expression anywhere else that reads labels is refused (step 3, `names`; the model's check 55). A label becomes a rule only by promotion to a state, an attribute or an observation kind, which is a published version.

**A combined metric** combines other metrics' values, joined by their dimensions, as a rate divides one count by another: the model's `combine`, dbt's derived metric (ADR-0098, ADR-0118). It may cross types, so it is declared in the module's own `metrics` section, after the types:

```yaml
metrics:
  problems_per_incident:
    description: Problems opened for each incident opened, by month, which says how much of the incident load is being traced to a cause.
    input_metrics:
      problems: Problem.problems_opened
      incidents: Incident.incidents_opened
    group_by: [month]
    expression: problems * 1.000 / incidents
```

`input_metrics` maps the name the expression reads to a metric, `<Type>.<metric>` or a combined metric declared above, so a combined metric never reaches itself (step 3, `names` and `order`; the model's check 56). `group_by` names dimensions its inputs have, or `version` and `actor_kind`, which every metric has; an input without one of them contributes its value to every group that differs only in that dimension, binding it leaving that input whole, and a group only such a broadcast input has gives no row; one input MUST have every dimension the combination names (step 4, `check 56`; ADR-0147). The expression reads only the input metrics' names and aggregates nothing, since a combined metric has no rows of its own; its flags read `value` and its dimensions (step 3, `names`). A module's metrics, its types' and its own, share one namespace, as the model's metric declarations do, so no two have one name (step 3, `names`; the model's check 33). Each input is aggregated over every dimension the combined metric's `group_by` does not name before the expression combines them, so a combined metric has exactly the dimensions it names, and `version` and `actor_kind` only when it names them (ADR-0122). A read that keeps fewer of them, or binds some, aggregates each input the same way over the rows it selects and combines after (ADR-0124). The inputs are joined over every group any of them has: an input with no rows in a group contributes the value its expression has over no rows, as §5 says, so a model never lent has a loan time of zero rather than none.

The keys are the ones the semantic layers use for the same things (ADR-0118, Appendix A.4): dbt, Cube and Looker call the groups dimensions and narrow the rows with a filter, dbt aggregates a metric against its time dimension, and dbt's derived metric names what it combines `input_metrics`.

### 4.10 Shared state machines

A **state machine** that several types share is declared once, under `machines`, and each type that uses it **binds** it with `state_machine: <name>` (UML's `StateMachine`, the behaviour a class's `classifierBehavior` names; `declaration-syntax.md` §2.1, §4). A machine declares:

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the lifecycle is |
| `requires` | no | what a binding type must declare: `attributes`, each as §4.3 declares one, and `invariants`, by name |
| `states`, `conditions`, `transitions` | as a type's | §4.5, §4.7, §4.8, over the attributes it requires |

The attributes a machine requires are its attributes for every rule of §4.5 to §4.8, so an effect that names any other is refused (step 3, `names`). A machine's states MUST NOT declare `required_attributes`, since the invariant that generates belongs to each binder, which declares it instead and names it under `requires` (step 3, `names`).

A type that binds a machine declares no `states` (step 2, `schema`), and MUST declare every attribute and invariant the machine requires, each attribute with the same `type` or `reference` and the same optionality (step 3, `names`; the model's check 16). It MAY declare transitions of its own, which only it has; an initial transition of its own **replaces** the machine's initial transitions for that type. Any other transition, and any condition, MUST NOT share a name with one of the machine's (step 3, `names`). A machine's erasure is its binder's, so a binder declaring another erasure declares two, which §4.19 refuses (step 3, `names`; ADR-0299). A binder whose objects are created by the machine's initial transition MUST NOT declare a required attribute the machine does not write (step 4, `check 8`), and so declares an initial transition of its own when its objects need one from the start.

### 4.11 Derived attributes

A **derived attribute** is a value computed from the object and never written: UML's derived property (`Property::isDerived`, shown `/name` in a class), whose value OCL states with `derive:`, and the model's `derive` (`declaration-syntax.md` §2, §8.3). A type declares its derived attributes under `derived_attributes`, after its states, whose names an expression reads, and before its invariants and conditions, which read derived attributes:

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the value is |
| `expression` | yes | the value, in the expression language (§5); its type is the expression's |
| `indexed` | no | `true` lets a rule's type scan read it (check 7), and holds it to this object's stored, indexed values and no clock (check 46); a query filters on any derived attribute, indexed or not (`declaration-syntax.md` §7, `storage-schema.md` §3.4). *Corrected 2026-10-21: this said `true` lets a query filter on it, which a query does on any.* |

A derived attribute is read by its name wherever an attribute is: in a condition, an invariant, an effect's expression and another derived attribute. Of its own type, it reads only the derived attributes declared above it (step 3, `order`); one of another type, read through a relationship or a type scan, may be declared anywhere in the module, since types reference each other in any order (§3), and step 3 refuses such reads that form a cycle, so derived attributes never form one (step 3, `order`; the model's check 3; ADR-0122). It reads neither `inputs` nor `this_event`, since it is evaluated outside any request (step 3, `names`). Its name MUST differ from every attribute and observation kind of the type, which share one scope of names (step 3, `names`; the model's check 33). Nothing writes it: a transition that takes it as an input, or assigns, adds to, removes from or clears it, is refused, and so is a state that requires it, since `required_attributes` names stored attributes; an invariant may read it instead (step 3, `names`). `if … then … else` is allowed in its expression (`declaration-syntax.md` §8.3), and like every expression it MUST NOT read `actor` (step 4, `check 64`) or call `metric(…)` (step 4, `check 56`).

An **indexed** derived attribute reads only what the store holds on the object itself: attributes marked `indexed`, single references that store their value (§4.3, Relationships), and `state`. It MUST NOT read `now`, another derived attribute, a set, a path through a reference into another object, or the object's flow data, `entered_at`, `time_in`, `this.intervals` or `this.transitions`, nor call `trim`, `add_months`, `whole`, `is_whole`, `contains`, `starts_with` or `ends_with`, nor read a date's `year`, `month`, `day` or `weekday`, which its generated column's SQL does not compute alike (step 3, `names`; the model's check 46).

A derived attribute is declared in a section of its own rather than among the attributes, where UML lists it, because its expression reads the type's states, which are declared after the attributes; a `derive:` key on an attribute would read a name defined further down (§3).

### 4.12 Sequences and identifiers

A **sequence** is a named counter that mints identifiers, SQL's `CREATE SEQUENCE` and the model's `sequence` (`declaration-syntax.md` §1). Its numbers start at 1 and rise by 1: monotonic, and not gapless, since a number drawn by a request that is then refused is not reused (`DESIGN.md` §14, ADR-0122). A module declares its sequences under `sequences`, each with a `description`, and a type's attribute takes its value from one with `identifier`, when the object is created (`declaration-syntax.md` §3.1):

| Key | Required | Value |
|---|---|---|
| `sequence` | yes | a sequence the module declares or imports (step 3, `names`) |
| `scope` | no | a reference, or an `indexed` attribute, of the type; the sequence numbers each of its values separately |
| `format` | yes | the text minted, with placeholders |

```yaml
number:
  type: string
  identifier: { sequence: delivery_number, format: "DLV-{n:6}" }
  unique: true
```

An identifier is minted during the creation, once its inputs are written and before its effect's first step, so a creation need not write it, an effect step may read it, and a state may require it (the model's check 8 counts the mint as a write; ADR-0299). Its value is text, so its attribute's `type` MUST be `string` (step 3, `names`). A `scope` MUST be a single reference, or an attribute marked `indexed`, that every creation of the type writes before the mint: a required input of every initial transition, or an attribute with a `default` (step 3, `names`; the model's check 44; ADR-0299). A mirror may declare a minted identifier: while the type is a mirror the import gives its value and nothing mints it, and what every creation writes asks nothing of a type with no creation, so its scope and its format's placeholders are held to the rest of check 44 alone; the identifier is minted once the cutover gives the type its creations (§4.15, ADR-0169).

A `format` holds literal text and these placeholders, and MUST contain `{n}` or `{n:<width>}` (step 3, `names`):

- `{n}`, the number; `{n:<width>}`, the number padded with zeros to at least that many digits, at most 20 (ADR-0197);
- `{<attribute>}`, a `string` or enumeration attribute of the object, an enumeration giving its value's name; `{<reference>.<attribute>}`, one of the object a single reference names, and never further (step 3, `names`);
- `[ … ]`, a segment left out whole when a value inside it is absent.

Each attribute or reference a placeholder reads MUST be written by every creation, as a scope must, and an optional attribute MAY be read only inside `[ … ]` (step 3, `names`; the model's check 44). So `format: "{delivery.number}-{n:2}"` numbers a delivery's checklist items `DLV-000123-01`, `DLV-000123-02` and so on, one series for each delivery.

**Uniqueness.** `unique` takes one of four forms, each the model's sugar for an invariant (`declaration-syntax.md` §3.1): a type scan over the other objects, every form partial where any attribute it ranges over, or its scope, is absent, as a unique index treats nulls, so any number of objects may lack one (ADR-0146, ADR-0147). A duplicate fails on the written object and on each existing holder, and the refusal names them all as conflicting, less an object the request was creating (`DESIGN.md` §5.5, ADR-0122, ADR-0299). Each is enforced by a unique index on every backend (`storage-schema.md` §8), so a `unique` attribute is indexed without the `indexed` marking, which it may still carry, and a type scan over it meets the model's check 7 (ADR-0122):

| Form | No two objects hold the same value |
|---|---|
| `unique: true` | across the type |
| `unique: in_scope` | within one value of the identifier's `scope`, which the attribute MUST have (step 3, `names`) |
| `unique: { with: [a, …] }` | together with the attributes listed, which the type MUST declare (step 3, `names`) |
| `unique: { where: <expression> }` | among the objects for which the expression holds; it reads what an invariant may, which is neither `inputs` nor `this_event`, since no check after a write has a request's (step 3, `names`; the model's check 5) |

An identifier implies none of them, since a scoped sequence repeats its numbers across scopes.

### 4.13 Assertions, corrections, erasure and deletion guards

These are the ways the model changes a record other than by the flow's own steps (`declaration-syntax.md` §4.2, §6.3 to §6.5). UML has no term for an assertion or an erasure, so both keep the model's words (ADR-0119).

**An assertion** (`kind: assertion`) puts an object into a state the request names, from any state, when the record is wrong: an override. Its `to` lists the states it may put the object in, and the request names one of them as its input `to`. It MUST declare an input `reason` whose type is an enumeration, so that overrides are counted by reason; an explanation in words is a further input, optional and `personal`, since free text may name someone (step 3, `names`; the model's check 29). It MUST NOT declare an input named `to` or `admits`, which it has already (step 3, `names`). A request whose `to` is not one of the listed states, or is the object's current state, is refused with `invalid input`, since no transition leaves a state for itself; an assertion is never taken at a final state. Its `effect` MAY write the object, as any transition's does, for what the state it puts the object in cannot hold (ADR-0122).

```yaml
correct_state:
  kind: assertion
  to: [PROSPECT, ACTIVE, DORMANT]
  description: Puts the customer into the state they are really in, when the record is wrong.
  inputs:
    reason: { type: OverrideReason }
    detail: { type: string, optional: true, personal: true }
  may_admit: [active_invariant]
```

`may_admit` lists the invariants a request of the assertion is permitted to break; the request names the ones it does break as its input `admits`, and each admission is recorded on the event. An `admits` naming an invariant `may_admit` does not list is refused with `invalid input`; one the request does not in fact break records no admission. An assertion evaluates the generated guards every request does, `occurred_within` among them, so an `occurred_at` it is given is refused, since it has no `backdating_limit`, and then its own guards, and none of the flow's (ADR-0122). An admitted invariant is the type's own, one generated for a state's `required_attributes` included, or `<Type>.<invariant>`, an invariant of a type reachable from it by relationships whose ends name each other (step 3, `names`; the model's check 27). An admission of `<Type>.<invariant>` covers the invariant on objects of that type and of every type extending it, as a migration's `admit` does (§4.16, ADR-0299). Only an assertion may admit (step 3, `names`). Step 3 does not require an assertion to set what its target state requires: the invariant is checked when the assertion applies, and the assertion may admit it.

**A correction** is an internal or external transition marked `corrects: [<attribute>, …]`, whose events carry the `corrected` provenance. It replaces the wrong value for the span it was held, explicitly: how it relabels the index of who held what, which rows carry `.corrected_by`, and what its event records are `declaration-syntax.md` §6.4's (ADR-0146, ADR-0147, ADR-0148). It MUST write exactly the attributes it lists, by its attribute inputs and its effect, and MUST declare an input `reason` (step 3, `names`; the model's check 28).

**An erasure** (`kind: erasure`) erases every `personal` attribute of its object, at any state, a final one included, since requests to erase arrive for closed records (`declaration-syntax.md` §6.4). It declares neither `from` nor `to` (step 2, `schema`) and MUST declare an input `reason` (step 3, `names`; the model's check 29). What it admits, what it reaches beyond its object, and when the generated guard `not_erased` refuses a later write are `DESIGN.md` §8's (ADR-0146, ADR-0148). A type holding a personal attribute, its own or inherited, or taking a personal input in a transition, its own or its machine's, MUST declare an erasure, its own or its machine's, since the erasure of an object is what reaches both (step 3, `names`; the model's check 60; PRD D8, ADR-0133, ADR-0134); an abstract base and a machine need not, a type that binds the machine must, and a type with neither need not. An erasure MUST reach every part type holding a personal attribute, by calling that type's erasure in its effect, on the part's attribute or on a `foreach` item over it, or the person's data would stay in the parts (step 3, `names`; the model's check 39). An observation kind's fields are erased with their subject and need no call. Because an erasure writes absence, a `personal` attribute or field MUST be optional, or a set, which an erasure empties (step 3, `names`; the model's check 9; ADR-0148).

An assertion's and an erasure's guards MUST be `deny`, and neither has a `backdating_limit`: an assertion's time is when the store was told, and an erasure is not a step of the flow (step 4, `check 57`, `check 58`).

**A deletion guard** is an ordinary condition over `referrers`, every object holding a live reference to this one, parts excepted, since they cascade (`declaration-syntax.md` §6.5). A type's `close` guarded by `none(r in referrers where r.state.category != closed)` is refused while an order of the customer's is open.

### 4.14 Families: abstract types and `extends`

A **family** is an abstract base together with every type that extends it (`declaration-syntax.md` §2): UML's abstract class and generalization, and Jira Service Management's asset object types, which "can have a single parent object type" and may be abstract. A type marked `abstract: true` has no objects of its own. It declares `description`, and may declare `extends`, so a base may extend another, and `mirror`, so a family is ported together, every type of it then a mirror (step 3, `names`; ADR-0148), `tracking`, `attributes`, `derived_attributes` and `invariants`, and no `summary`, which each subtype declares for itself, and nothing of a lifecycle: no states, transitions, `state_machine`, conditions, observations or metrics (step 2, `schema`).

A type that declares `extends: <Base>` inherits the base's attributes, derived attributes and invariants, and its `tracking` if it declares none, and nothing else, a `unique` declared on the base spanning the whole family, since the type scan it expands to ranges over every subtype (ADR-0146): it declares or binds its own lifecycle, and inherits no transition. An inherited invariant keeps its name: a refusal names it under the failing object's type, and an example writes it bare where that type is the one requested, else `<Subtype>.<invariant>` (§11.4, ADR-0299). A reference may name a base, so one relationship serves every type of the family, as `Incident.asset` does in the service desk example.

```yaml
Asset:
  description: A configuration item in the asset schema, the base of every kind of asset; it has no objects of its own.
  abstract: true
  tracking: serial
  attributes:
    name: { type: string }

Laptop:
  description: A laptop, assigned to the person who uses it.
  extends: Asset
  state_machine: AssetLifecycle
```

A base MUST be declared in the module or imported and MUST be abstract, and following a type's bases MUST NOT come back to it (step 3, `names`; the model's check 43). A type MUST NOT declare a member it inherits (step 3, `names`; the model's check 33). A type with objects MUST have a tracking mode, its own or inherited (step 2, `schema`; step 3, `names`; the model's check 42). A base's own rules are checked once, at the base, over its own members, so a base's invariant reads no member only a subtype has, and names states by their category, since a base has no states; what depends on each type's creations, such as an inherited identifier's scope, is checked for each type that extends it.

**A part declared on a base.** A composite end declared on an abstract base carries no `cascade` or `survives`, since the base has no transitions to trigger them. Each concrete subtype gives them in `inherited_parts`, one entry for each part it inherits, with the same `cascade` and `survives` an end of its own takes, and it is held to the coverage rule of §4.3 for them: every transition of the subtype into a final state is cascaded on or survived, never both (step 3, `names`; the model's check 37). An entry MUST name a composite end the type inherits, and an abstract type gives none, having no transitions (step 3, `names`). This is the internal form's top-level `cascade <part>` and `survives <part>` (`declaration-syntax.md` §3.2, ADR-0060 §7); until 2026-09-28 the format could not write it, and a subtype's final transition went unchecked against the base's parts (ADR-0133).

```yaml
module: notes
categories: [live, closed]

types:
  Carrier:
    description: The base of anything that carries notes; it has no objects of its own.
    abstract: true
    tracking: record
    attributes:
      notes:
        reference: "Note[]"
        aggregation: composite
        opposite: subject

  Ticket:
    description: A ticket, whose notes are filed when it is closed.
    extends: Carrier
    inherited_parts:
      notes:
        cascade:
          - { on: [close], transition: file, limit: 100 }
    states:
      OPEN:   { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      raise: { kind: initial, to: OPEN }
      annotate:
        kind: internal
        from: OPEN
        inputs:
          text: { type: string }
        effect:
          - create: { type: Note, transition: add, inputs: { for_subject: this, body: inputs.text } }
      close: { kind: external, from: OPEN, to: CLOSED }

  Note:
    description: A note on a ticket, or on anything else that carries notes.
    tracking: record
    attributes:
      subject: { reference: Carrier, opposite: notes }
      body:    { type: string }
    states:
      ACTIVE: { category: live }
      FILED:  { category: closed, final: true }
    transitions:
      add:
        kind: initial
        to: ACTIVE
        only_via: [Ticket.annotate]
        required_inputs: [body]
        inputs:
          for_subject: { reference: Carrier }
        effect:
          - assign: { location: subject, expr: inputs.for_subject }
      file: { kind: external, from: ACTIVE, to: FILED }
```

**A part of an abstract type.** A composite end may name an abstract type, so a whole holds parts of several kinds, but such an end carries no `cascade`: a cascade names a transition of the part's type, and an abstract type has none, whatever the types that extend it declare (step 3, `names`; ADR-0170). It may `survive` its whole's final transitions, as any end may. This refuses whatever the model's check 30 refuses, a cascade to a family some member of which cannot take it.

### 4.15 Mirror types and external identifiers

**An external identifier** is an attribute whose value another system gives, marked `external: <source>`, such as a customer's contact in the ledger: its values are unique for each source, across every type holding an identifier of it, a duplicate failing `<attribute>_unique` (ADR-0037, ADR-0299), and it MAY be optional, as an object not yet matched to that system has none (`declaration-syntax.md` §3.1). It is a value, never a reference (step 3, `names`). A type that holds one is still this store's, and its transitions, such as `link_ledger` in the customers example, are requested by the sync with that system.

**A mirror** is a type another system owns: this store holds it, and only the import writes it, beside its erasure and a publish's migration, which moves its objects into the new version's states and members (ADR-0147) (`declaration-syntax.md` §2, ADR-0075). It is marked `mirror: true`, declares its attributes, its states and its external identifier, which a lookup resolves, while the import matches objects by the legacy key it keeps under source `legacy`, which is not personal and survives erasure (ADR-0147) (step 3, `names`), and MAY declare invariants, which the import checks and its disposition file may admit (ADR-0146), and binds no machine (step 2, `schema`).

```yaml
Employee:
  description: A person employed by the organization, as the HR system records them; the HR system owns the record, and only the import writes it.
  mirror: true
  tracking: record
  attributes:
    employee_id: { type: string, external: hr, indexed: true }
    name:        { type: string, optional: true, personal: true }
  states:
    EMPLOYED: { category: active }
    LEFT:     { category: closed, final: true }
  transitions:
    forget:
      kind: erasure
      description: Erases this store's copy of the person's name; the HR system erases its own.
      inputs:
        reason: { type: string }
```

A mirror takes no transition but an erasure, since erasure is this store's obligation over its own copy (ADR-0101); nothing of this store may write it, by a `call` or a `create`, or join it to a type this store owns by `extends` or a composition, while mirrors may extend and compose with each other (step 4, `check 53`). A mirror MUST NOT declare a superseding state, since the import names no successor and its objects would be superseded by nothing (step 3, `names`; ADR-0299). A type this store owns may reference a mirror, and read it in a guard, as `Laptop.assigned_to` names an `Employee`. A mirror MUST NOT hold a reference to a type this store owns, one with no opposite, marked `stored`, or whose opposite is a set, since a type is cut over only after every type that references it, and such a reference means a referent was cut over before its referrer (step 3, `names`; ADR-0075). The rules about a lifecycle, such as a state needing a way out, do not apply to a mirror, whose states another system moves.

**A history before a freeze.** A type this store owns MAY declare `history: { before: <instant> }`, the instant its legacy system froze, at UTC as `2026-10-01T00:00:00Z` (ADR-0272). While a version declares it, the import creates the type's finished legacy records, and never updates one (`publish-and-import.md` §4). A mirror declares none, a family and a whole with its parts declare the same `history` or none, and an identifier a sequence mints on the type is `unique` or `unique: in_scope` (step 3, `names`). Against the installed version, a history opens only where its type becomes owned, new or a mirror cut over, its `before` does not change while it is open, and no move takes objects into its type (step 3, `names`). The publish refuses a `before` later than itself, `history_after_publish`, and a history opened on a family an earlier version closed, by dropping the marking or by removing, retiring or moving out its type, `history_closed`.

### 4.16 Migrations

A publish changes a live object only by a recorded migration (`declaration-syntax.md` §6.6, ADR-0099). A module's `migration` section says how a publish of this version moves every object of the version before it, final ones included and observations excepted (ADR-0146); it is written with the version that first publishes it, and may be kept in later ones, so one source serves a store at any earlier version, a new one, and one that took it (ADR-0120, ADR-0230):

| Key | Required | Value |
|---|---|---|
| `description` | yes | what this version changes, and how its live objects are moved |
| `removed_states` | no | for each type, each state the previous version had and this one does not, and the state its objects move to |
| `removed_members` | no | for each enumeration, each member the previous version had and this one does not, and the member live values become; a renamed enumeration's under its new name |
| `renamed_enumerations` | no | each enumeration renamed, from its old name to its new, in the module that declares the new one: every attribute typed by it, in any module of the version, keeps its values and their history, each member by its name (ADR-0247) |
| `renamed_attributes` | no | for each type, each attribute renamed, from its old name to its new |
| `moved_types` | no | for each type the previous version had and this one does not, the entries that move its objects into types of this version, each object keeping its id: each entry a `to`, the type it moves objects into; an optional `where`, a condition on the old object choosing the objects it takes; `attributes`, each attribute of the target and the expression over the old object that gives it, one not given carried from the old attribute of its name and type; and `states`, each old state and the target's state its objects enter, one not given entering the target's state of its name (ADR-0229) |
| `retired_types` | no | for each type the previous version had and this one does not, why its objects are retired rather than moved, a sentence (ADR-0229 decision 1) |
| `backfill` | no | for each type, each attribute every object of it is given, and the expression that gives it, which reads this version's members as the mappings before it left them; one filling only an absent value says so, `if x is null then … else x`; an object whose value it replaces, one the object held as the mappings before it left it, a set empty or not, is named under `backfill_rewrites:<Type>.<attribute>` beside `mapping:backfill`, an attribute the version adds, or whose type it changes, starting absent, a set empty and a counter zero (ADR-0231); it skips an erased object's personal attributes, as the import does (ADR-0147) |
| `clear` | no | for each type, each attribute it clears and the condition on which it clears an object's value, a `bool` reading what a backfill reads; it clears what `clear` may, an optional, singular attribute or stored reference that is no composite end; clears run after the backfills, in the order written, each condition reading the object as the backfills left it, so a clear may follow a backfill of its own attribute; it acts where its condition is true and the attribute holds a value, a condition that is `unknown` clearing nothing, and names each object it clears under `mapping:clear:<Type>.<attribute>` (ADR-0268) |
| `admit` | no | invariants objects may still break after the publish, each `{ invariant: <Type>.<invariant>, reason: <Enumeration>.<MEMBER> }`, recorded as an admission with its reason; an actor type's `identity_taken` among them, for actors an earlier release took with identities equal but for case (ADR-0195 decision 2) |

A rename, a backfill or a clear keyed by an abstract base reaches every type of its family, a removed state being keyed by the type that had it, since a base has none (§4.14; `declaration-syntax.md` §6.6, ADR-0147). An `admit` of `<Base>.<invariant>` admits the invariant on every type extending the base (ADR-0299).

A version that marks a text `not_blank` over objects holding blank ones trims each and clears what is left empty, `backfill: { Thing: { code: 'trim(code)' } }` with `clear: { Thing: { code: 'code == ""' } }`, the text optional (ADR-0268).

```yaml
migration:
  description: >-
    Version 2 renames the photo to the completion photo, records the site of
    every job, merges the skills reason for a reassignment into workload, and
    admits the finished jobs from before the photo was required.
  removed_members:
    ReassignmentReason: { SKILLS: WORKLOAD }
  renamed_attributes:
    ServiceJob: { photo: completion_photo }
  backfill:
    ServiceJob: { site: '"HQ"' }
  admit:
    - { invariant: ServiceJob.photo_when_done, reason: MigrationReason.LEGACY_DATA }
```

A version that removes a type moves its objects or retires them. `service-v3.yaml` renames the checklist's type, every entry moving into it:

```yaml
migration:
  description: >-
    Version 3 renames the inspection checklist's type to Checkpoint, moving
    every entry into it, each keeping its id and its history, and the
    results that name an entry still name it.
  moved_types:
    InspectionCheck:
      - to: Checkpoint
```

A split gives a type several entries, each with a `where`, as `where: role == "admin"`, and each object goes to the one entry whose `where` holds; a merge moves two removed types into one. An entry's `attributes` give what the target holds in another form, as `scope: 'if role == "leave.viewer" then "leave" else "identity"'`, and its `states` map an old state the target does not have, as `{ HELD: ACTIVE }`. `retired_types` names a type retired on purpose, with a sentence saying why.

**An entry with nothing to act on changes nothing** (ADR-0230). Over a store whose installed version lacks the type, attribute, state or member an entry names, or holds the type retired, the publish reports a notice, `migration_not_applicable:<key>:<name>`, naming the installed version, and the entry changes nothing; a retired type's objects stay retired. So does a move's `states` naming a state the installed old type lacks, `migration_not_applicable:moved_types:<Type>.<state>`, the move carrying nothing for that state (ADR-0252). So does a move's `attributes` entry whose expression reads a member the installed old type lacks, `migration_not_applicable:moved_types:<Type>.<Target>.<attribute>`: the entry gives nothing, and the attribute is carried by its name, as one the move gives nothing is, so a move giving an attribute from the name an earlier version renamed serves a store before the rename and one past it (ADR-0256). A move's `where` reading what the installed old type lacks is refused, since it decides which entry takes an object. An entry that acts still covers every object, as above. **A backfill runs once on a store**: one the installed version's migration holds, its expression unchanged, ran at that version's publish and is not run again, a notice, `migration_applied:backfill:<Type>.<attribute>`; changed, it runs. So does a clear, its condition unchanged, a notice, `migration_applied:clear:<Type>.<attribute>` (ADR-0268). Keep an entry while any store the source serves may be behind it.

Against this version alone, a mapping MUST name a state, member or attribute this version no longer has and move it to one it has; a backfill MUST be keyed by a type, never an observation kind, which no migration reaches, and MUST write a stored attribute and read only the object's own stored attributes, derived attributes over them, the members of §5 and literals, not `now` or an input, its `declaration_version` being the object's own before the publish, the version of its latest event (ADR-0147, ADR-0299); a clear MUST name an optional, singular attribute or stored reference that is no composite end, and its condition MUST be a `bool` reading what a backfill reads (ADR-0268); and an admission MUST name an invariant of the type, not of an observation kind, and a member of a declared enumeration, and no invariant twice (ADR-0147); an enumeration's rename MUST give a new name this module declares, no new name twice, and an old name no module of the version declares or renames too (ADR-0247); a mapping MUST NOT move objects into a superseding state, which would leave them superseded by nothing; and against the version before it a rename MUST keep its attribute's optionality, and its type but for a change the publish carries, a reference following a type any module of the version moves or an enumeration the version renames, since it carries the values and their history unchanged, and never names an observation kind's field (step 3, `names`; ADR-0146, ADR-0247 decision 2); and an enumeration's rename MUST name an enumeration the version before had and give a name it did not, since a rename does not merge two enumerations (step 3, `names`; ADR-0247). A moved or retired type MUST be one this version does not declare, and none is both; an entry's `to` MUST name a type its module declares, an entry without a `where` MUST be its type's only entry, its `attributes` MUST name stored attributes of `to`, and its `states` MUST map into states of `to`, none superseding (step 3, `names`; ADR-0229).

**A publish leaves no object in an invariant violation nobody admitted** (ADR-0146). How it applies the mappings, which invariants it evaluates over which objects, and how a violation is resolved — fixed by the objects' own transitions first, given a value by a backfill, or admitted, the admission being the preferred placeholder, which discharges when the invariant holds — are `publish-and-import.md` §1 to §3's (ADR-0148).

Against the version before it, which the checker is given as `--previous=<file>` and which the examples' version pairs are checked with, every state a type loses MUST be mapped, every mapping MUST name what the previous version had, a type MUST NOT rename an attribute its base's rename reaches already, and a field added to an observation kind MUST be optional, since an observation is born final (step 3, `names`; the model's checks 22 and 23). A move's `states` MUST name states the old type had; its `where` and `attributes` read what a backfill reads, the old object's own members, a `where` over any store and an attribute given `--previous` (ADR-0256); it MUST keep its tracking; a personal value of the old type MUST NOT reach an attribute of the target that is not personal, by a carry or an expression (the model's check 10); and neither type may be a mirror, an abstract type, a whole or a part in a composition, a type with a superseding state, or one observations are recorded against (step 3, `names`; ADR-0229 decision 6). An actor's type moves only as a rename: one entry without a `where`, into a type new in the version that no other type moves into, whose identity attribute keeps the old one's name and `actor_kind`, is `unique`, and is carried, not given; and only an actor's type moves into one (step 3, `names`; ADR-0253). Each actor keeps its id, its identity and its kind, and its state unless the move's `states` maps it, so every event, attempt and proposal naming it reads as before, and a request naming its identity resolves to the moved object. These rules read the old type in the module of the version before that declared it, this module's own or another's, so a move by a module new in this version is checked too; the publish gives the checker every module of the installed version (ADR-0229 decision 7). So does every rule of this paragraph, for a type or an enumeration a module declares that another module declared in the version before: it moved under its own name and is the same one, so it is checked against what it was there (ADR-0229 decision 7). The installed version may be further along than the version before, so where a publish's mapping names what it lacks, that is the notice below, not a refusal (ADR-0230 decision 5). A reference to a type that any module of the version moves, which this version declares to another reference type, is carried, not a change of type, whichever module declares the reference (ADR-0229 decision 5); the checker reads every module's moves before it checks any (issue #60). So is an attribute typed by an enumeration any module of the version renames, typed by the new name: its values keep their members, a member the version also drops mapped by `removed_members` under the new name, since renames apply first, and a move's or a backfill's value of the old enumeration fits the new one by its member's name (ADR-0247 decision 1). A new invariant of an observation kind applies to recordings after the publish; the observations already recorded that violate it are reported as a notice and never admitted, since no migration reaches an observation (ADR-0146). What depends on the objects, which only a publish can count, is reported as a notice, `migration`: a new required attribute with no backfill, a member gone with no mapping, an attribute gone where one of its type is new, which may be a rename, a move's alike, an old attribute its entry carries into no attribute of the target and gives none from, where the target has one of its type that takes nothing, the publish's notice `possible_rename:<Type>.<attribute>` as a drop in place gives it (ADR-0256), an attribute whose type changed, which is a drop and an add of the same name, an attribute made required with no backfill, which counts as a new required one, and an `admit` of an invariant that fails only in a final state, which no transition can discharge, though a later publish's backfill may, as `service-v2.yaml`'s admission of `photo_when_done` shows; the publish's own notice is per object, an `admit` on an object in a final state (ADR-0147). So are a type gone with neither a move nor a retirement, where no module checked declares it or moves it, since a publish over its objects not in a final state is refused, a moved or retired type the previous version of the module did not have, which the publish checks against every module of the version before, and an old state no entry places, an object in which refuses the publish (ADR-0229). What a publish does with a moved or retired type's objects is `publish-and-import.md` §1 to §3's. A removed attribute needs nothing: its values stay in history (`declaration-syntax.md` §6.6).

### 4.17 Quantity tracking, counters and defaults

A type tracked by `quantity` counts things rather than tracking each: stock, a batch, a balance (`declaration-syntax.md` §7). It declares at least one **counter**, an attribute of `type: counter`, which is an `int`, never absent, and zero when the object is created without being written; a type tracked by `record` or `serial` declares none (step 4, `check 31`). A counter is never optional and has no default (step 3, `names`), is changed by assigning it, as `reserved := reserved + inputs.quantity`, and is never cleared (step 4, `check 17`). An observation has no counter, being born final (step 3, `names`). Whether a counter may go below zero is a fact about what it counts, and an invariant says it: `reserved >= 0 and reserved <= on_hand`.

```yaml
PartStock:
  description: The stock of one spare part, counted rather than tracked one by one.
  tracking: quantity
  attributes:
    on_hand:  { type: counter, indexed: true }
    reserved: { type: counter, indexed: true }
  derived_attributes:
    available:
      description: The parts on hand and not reserved; a query may filter on it.
      expression: on_hand - reserved
      indexed: true
```

A **default** is the value every creation that does not take the attribute as an input gives it, written first, so that it is recorded on the event as any write is; it never writes an object that already exists, and a publish that adds an attribute gives live objects a value by a backfill (§4.16). Being written before anything else, a default reads no member and no input: it is a literal, a qualified value or `now` (step 3, `names`). A required attribute with a default is written by every creation, and so satisfies a state that requires it (step 4, `check 8`). An attribute with a default MAY be an optional input of any transition: left out of a creation it takes its default, and left out of any other transition it keeps its value, as `accepts` does in the model (`declaration-syntax.md` §5.1); listed in `required_inputs`, it MUST be supplied. *(Corrected 2026-09-27: this said a creation takes such an input as the attribute's optionality says, so that it must be supplied, which contradicted the model the form converts to (D398, ADR-0122).)*

A default, like every expression, MAY be written as YAML's own boolean or number, `default: false` or `default: 0` (§5).

### 4.18 External evaluators

An **evaluator** is a system outside the store that a guard may ask, such as the accounting system that owns invoices (`declaration-syntax.md` §6.2). A module declares its evaluators under `evaluators`, each with a `description` and its `functions`; a function declares a `description`, its `arguments` in the order a call passes them, and, optionally, `fresh`, the oldest an answer may be, a duration such as `30 min`, which `declaration-syntax.md` §6.2 defines, with what an answer too old, a call not answered and an argument absent give (ADR-0148). An adapter may cache to save calls only while it stamps its answers honestly (ADR-0146). An argument is declared by its `type` or `reference` and a `description`, and nothing else (step 2, `schema`).

```yaml
evaluators:
  ledger:
    description: The ledger, which owns the business's contacts and invoices.
    functions:
      invoice_valid:
        description: Whether an invoice with this number exists in the ledger and is valid.
        arguments:
          invoice_number: { type: string }
        fresh: 30 min
```

A condition asks one as `<evaluator>.<function>(<argument>, …)`. An evaluator returns a **verdict and never a value**, so the call is the whole condition or its negation, `not ledger.invoice_valid(invoice_number)`, never part of a larger expression, where a verdict would hide which part failed (step 3, `names`; the model's check 24). The call names a declared function and passes as many arguments as it takes (step 3, `names`; the model's check 19). Only a guard asks an evaluator: an invariant, a derived attribute or an effect that calls one is refused (step 3, `names`). Which evaluator guards a request consults, and when, is `DESIGN.md` §6's, a function no consultation reaches needing no stub in an example; an argument may read a value the request wrote before the call, which the attempt resolves (`declaration-syntax.md` §6.2, ADR-0299).

A condition that asks an evaluator is consulted when its transition is requested, before the transaction, and by no read: `availability`, `available` and `check` each name the guards they did not evaluate (`DESIGN.md` §10). It carries no marking of when. *(Changed 2026-09-28, ADR-0133: the marking `evaluation: eager` or `deferred` is withdrawn. `eager` promised a consultation whenever availability was computed, which no read performs, so it behaved as `deferred`.)*

### 4.19 Supersession

An object is **superseded** when another carries on in its place: a duplicate merged into the customer it duplicated, a work item moved to another space, where a new one takes its work (`declaration-syntax.md` §6.1, ADR-0028). The object's type never changes, and its history stays readable under the rules that wrote it; the new object is linked from the old, and a reader follows the chain on request.

A state marked `superseding: true` is final (step 2, `schema`), and a transition into it names the successor with a `supersede` step; a `supersede` step belongs only to such a transition (step 3, `names`; the model's check 26):

```yaml
merged_into:
  kind: external
  from: [PROSPECT, ACTIVE, DORMANT]
  to: MERGED
  only_via: [Customer.merge_in]
  inputs:
    successor: { reference: Customer }
  effect:
    - supersede: inputs.successor
```

The successor is a required input that names an object, or a name a `create` step earlier at the top level of the effect binds, as a move creates the work item that supersedes the one it moves; never `this`. The `supersede` step is written once, at the top level of the effect and not inside a `foreach`, so every request of the transition names exactly one successor (step 3, `names`; the model's checks 26 and 49). **A successor given as an input is neither the object itself nor already superseded**: the generated guard `successor_not_superseded` refuses either when the request is made, with the remedy `self_serviceable` (ADR-0144). Only the data shows a chain that comes back on itself, since a module's types repeat, as a customer merged into a customer does. A transition's new state is written before its effect runs, so the guard also refuses a chain closed within one request, and every chain ends in one object not superseded, which `get(id, follow)` returns. *Corrected 2026-09-26, when this section said step 4 refuses "a cycle among the declared supersession targets", which no step did; ADR-0144 withdrew that clause from the model's check 26 on 2026-09-30.* Erasure reaches the whole group supersession joins, every object whose chain ends in the same survivor, through each member's own erasure, which §4.13 already requires of every type holding personal data, each receiving the requested erasure's inputs by name; the types a supersession joins that declare erasures MUST declare ones taking the same inputs, every declared input compared by name, type and optionality and none by its default (ADR-0299), a type holding nothing personal declaring none and being passed over by the group's erasure, and a type MUST declare at most one erasure (step 3, `names`; the model's check 60; ADR-0146, ADR-0147); an assertion's `to` MUST NOT list a superseding state, a merge being a declared transition (step 3, `names`; the model's check 26). A superseded whole's parts are cascaded or survive its superseding transition as for any final transition (§4.3).

### 4.20 Values

A **value** is a group of fields a module declares once, which an attribute or a declared input names as its type. It is equal by its fields and has no id, state or events of its own, as UML's structured `DataType` (ADR-0254). Proposed dates beside the dates they would replace are two attributes of one value.

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the value is |
| `attributes` | yes | its fields, at least one, each with a `type`, `optional` where it may be absent, and a `description`; a field's type is `string`, `bool`, `int`, `decimal(p,s)`, `money(ccy)`, `timestamp`, `date`, `duration` or an enumeration the module declares (step 2, `schema`; step 3, `names`) |
| `invariants` | no | what holds of every value of it, each a `description` and an `expression` over its own fields (below) |

```yaml
module: bookings
categories: [live, closed]

values:
  DayRange:
    description: A span of days, its first no later than its last.
    attributes:
      first: { type: date }
      last:  { type: date }
      note:  { type: string, optional: true }
    invariants:
      in_order: { description: The first day is no later than the last., expression: first <= last }

types:
  Booking:
    description: A booking of some days, and a proposal of others.
    tracking: record
    attributes:
      days:     { type: DayRange }
      proposed: { type: DayRange, optional: true }
    states:
      OPEN: { description: Held., category: live }
      DONE: { description: Over., category: closed, final: true }
    conditions:
      in_order: { description: The first day is no later than the last., expression: days.first <= days.last, remedy: self_serviceable }
    transitions:
      book: { kind: initial, to: OPEN, required_inputs: [days], guards: { in_order: deny } }
      propose: { kind: internal, from: [OPEN], required_inputs: [proposed] }
      accept:
        kind: internal
        from: [OPEN]
        effect:
          - assign: { location: days, expr: proposed }
          - clear: [proposed]
      finish: { kind: external, from: [OPEN], to: DONE }
```

A value is held whole: it is absent, or present with every field it requires. A request gives it as an object of its fields, each written as its type is (`guides/wire.md`). A key that names no field is refused `wrong_type`, and a required field left out `malformed`. An expression reads a field through its holder, as `days.first` or `inputs.proposed.first`. Two values of one declaration compare with `==` and `!=` alone (step 3, `names`; the model's check 24). An effect assigns a value whole from another of its declaration, and `clear` removes it whole (the model's check 17). An event's payload and every read answer a value as an object of its fields, an absent field as `null`.

The store keeps each field in a column of the holder's table, `<attribute>__<field>`, beside a column saying whether the value is held (`storage-schema.md` §3.1). So no member is named `<attribute>__<field>` for a value it holds (step 3, `names`).

**What this release takes** (ADR-0254 decision 9):
- an attribute holding a value is marked `optional` alone, and is no set;
- a declared input holding one takes no `default`, `personal` or `media_types`;
- no machine's requirement, observation's field or evaluator's argument holds one;
- a module uses the values it declares, and a type of another module holding one is imported with its fields;
- a later version changes no published value's fields, and no attribute's type to or from a value.

**A value's invariant holds for each attribute holding it** (ADR-0255). It is that type's invariant `<attribute>_<invariant>`, such as `days_in_order` above, and holds where the value is absent: `days is null or (days.first <= days.last)`. A write breaking it is refused `invariant_violated`, naming it, and `may_admit` and `admit` name it as any invariant of the type. A value's invariant reads its own fields, literals and enumeration members, and calls `length`, `trim`, `add_months`, `whole`, `is_whole`, `contains`, `starts_with` or `ends_with` alone (step 3, `names`). A finding on it is reported at the value. A type declares no invariant named `<attribute>_<invariant>` for a value it holds, by an attribute of its own or one it inherits (step 3, `names`). A value's conditions, which a guard would name, are to be decided with their slice (ADR-0254 decision 9).

## 5. Expressions

An `expression` is written in the expression language of `declaration-syntax.md` §8, which this format does not change. It MUST NOT nest deeper than 64 levels, parentheses, `not`, `-`, `implies` and `if` each a level, and its tree MUST NOT be deeper than 128, a chain of 200 `or`s being 200 deep where a list of alternatives, `x in {a, b, …}`, is one (step 2, `syntax`; F1, since an unbounded expression exhausted the stack that parsed or evaluated it). Within it:
- an attribute of the object is read by its name, and a value the caller supplies is read as `inputs.<attribute>`;
- every name an expression reads at the start of a path MUST be declared where the expression is evaluated: for a type, one of its attributes, observation kinds or derived attributes (§4.11); for a machine, an attribute it requires (§4.10); for an observation kind's invariant, one of that kind's fields; and in an effect, also the name a `foreach` or `create` step binds. A derived attribute and a uniqueness condition are evaluated outside any request, and read neither `inputs` nor `this_event`. The names an aggregate binds, `count(l in lines where …)`, are declared by it (step 3, `names`);
- `state` is the object's current state, and `now` is the time the request is recorded, in every expression it evaluates, an effect's and a default's included, whatever occurred time it gives (ADR-0147). Every object also has `id`, `open` (true while its state is neither `closed` nor final), `created_at`, `created_by_kind`, `recorded_from` and `declaration_version`, the version of its latest event, so a migration moves it and an object no publish writes keeps its own (ADR-0146), each read by its name as `state` is, a mirror's `imported_at` withdrawn before 1.0.0 (ADR-0210 decision 3) (`declaration-syntax.md` §8, ADR-0096, ADR-0106). An object answers more by a path alone, `this.attempts` or `x.type`: `type`, `recorded_by_kind`, `actor_id`, `intervals`, `transitions`, `attempts` and `labels`, each of which a type's own member of its name comes before, so a member the engine adds never changes what an expression reads (ADR-0216). Step 3 refused them until 2026-09-26, when rewriting `returns-module.md` read `created_at`, which the model admits wherever `state` is;
- `this_event` is the event the current transition will record. An attribute or input of type `event` holds one, and an event-typed input accepts only `this_event`, so a sign-off cannot be recorded against an old event (`declaration-syntax.md` §6.7; step 3, `names`; the model's check 25). `changed_since([<attribute>, …], <event>)` is true when any of the attributes, or any part of a composite end named, has changed since that event, as `signed_off` in the delivery example requires of an approval: `any(a in approvals where not changed_since([price, checklist_items], a.at_event))`;
- a file's `media_type` and `size` are read by a path, `inputs.receipt.media_type`, a string, and `inputs.receipt.size`, its bytes, an `int`; a file has no other member (step 3, `names`; ADR-0239);
- `referrers` is every object holding a live reference to this one, parts excepted, and a category is read by its name, as in `r.state.category != closed` (§4.13);
- an enumeration value and a state of another type are written qualified, `<Enumeration>.<VALUE>` and `<Type>.<STATE>`; a qualified name's owner MUST be an enumeration or a type the module declares or imports, or `ActorKind`, whatever its member's case, a value of an enumeration or of a type the module declares MUST exist, and a bare upper-case name MUST be a state of the type (step 3, `names`, ADR-0282);
- an expression that is a boolean or a number MAY be written as YAML's own, `is_debit: true` or `default: 0`, and stands for that literal, where the schema says an expression goes and no key there takes the value as YAML's own, as `final: true` and `limit: 50` do; any other expression is a YAML string, and a text literal is quoted inside it, `site: '"HQ"'` (step 2, `schema`). A YAML author writes `true` bare, and YAML reads it as a boolean before the format sees it, so refusing it as not a string would be a trap; rewriting the design's examples found the refusal on 2026-09-26, first in a default and then in a creation's inputs;
- a money literal is a currency and an amount, `USD 0.00`, as in the model (`declaration-syntax.md` §8);
- a `date` is a calendar day: dates compare as days, `d1 - d2` is a duration of whole days, a date plus or minus days or weeks is a date, `date(<timestamp>)` is the UTC day of an instant, and `date(<date>)` that date, `date` of anything else not typing (`declaration-syntax.md` §8.3, ADR-0145, ADR-0283);
- over no elements, `count` and `sum` are 0, `all` and `none` are true, `any` is false, and `min`, `max`, `avg`, `median` and `percentile` are absent (ADR-0122);
- absence is tested with `is null` and `is not null`; a comparison with an absent value is unknown, and a guard that is unknown fails as a false one does, so a `deny` guard refuses and an `audit` or `warn` guard is recorded or raised (§4.8, `declaration-syntax.md` §8.2);
- a transition is named by a string, as a row's `t.transition == "approve"`, and the string MUST name a transition of the row's type (step 3, `names`); an actor's kind is written bare, `human`, `agent` or `service`, as a row's `t.actor_kind == agent`, or qualified, `ActorKind.agent`, which no member of a type hides: a bare kind is a member of its name where the type has one, and compared with an actor kind it is refused, naming the member (step 3, `names`; ADR-0269);
- only an effect's value MAY read `actor`, as `assign: { location: handled_by, expr: actor.id }` records who acted; a condition, an invariant, a derived attribute, a default, a metric and every other expression MUST NOT, since who may act is decided outside the flow (ADR-0114; step 4, `check 64`). *(Corrected 2026-09-26: this said that no expression may read `actor`, which overstated the model's check 64 and contradicted the delivery example, whose `approve` writes `actor.id`.)*
- `actor.id` is the identity the request named its actor by, the value the acting object holds in its attribute marked `actor_kind`, and not that object's own `id`; `actor.kind` is that type's actor kind, of the built-in type `actor_kind`, whose values are written bare or qualified by `ActorKind` (`declaration-syntax.md` §3.1, ADR-0122, ADR-0269); an outcome may record it in an attribute of that type, which any rule may then read, since it reads the record, as `invariant: nature is null or nature_confirmed_by == human` does (ADR-0145);

## 6. What a description declares

Each form converts to the text language as follows, and means what that declaration means.

| Description | Text language |
|---|---|
| `values: { V: { description: d, attributes: { f: { type: T, optional: true } } } }` | `value V version 1 { field f : T? }`, an attribute `{ type: V }` written `attr a V` (`declaration-syntax.md` §3.5, ADR-0254) |
| `observations: { o: { kind: K, attributes: …, max_recording_delay: d } }` on a type `T` | `observation K version <v> on T as o { field … occurred within d }`, whose generated `record` takes `subject`, the fields and an optional `corrects` (ADR-0146) |
| `kind: initial`, `to: S` | `create <name> -> S` |
| `kind: external`, `from: [A, B]`, `to: C` | `do <name> { A, B } -> C` |
| `kind: internal`, `from: [A, B]` | `act <name> at { A, B }` |
| `required_inputs: [a]`, `optional_inputs: [b]` | `accepts a, b` |
| `history: { before: t }` on a type | no form of its own: the model's checks read nothing of it, and step 3 holds it (ADR-0272) |
| `clearable_inputs: [b]` | no form of its own: the model's checks read `b` as accepted, and step 3 holds what it clears (ADR-0262) |
| `inputs: { r: { type: T, optional: true, personal: true } }` | `input r : T? personal` |
| `not_blank: true` on an attribute or an input | the marking `not blank`, as `attr a string not blank` and `input r : string not blank` (ADR-0257) |
| `required_inputs: [a]` where `a` is optional or has a default | also the guard `require a_provided: inputs.a is not null because self_serviceable`, evaluated after the other generated guards and before the transition's own, in the order of `required_inputs` (§4.8) |
| `guards: { g: deny }` | `require g: <expression> because <remedy>` |
| `guards: { g: audit }`, `{ g: warn }` | the same, marked `observe` or `flag` |
| `assign: { location: b, expr: e }` | `set b := e` |
| `add: { location: b, expr: e }`, `remove: …` | `add b := e`, `remove b := e` |
| `call: { target: p, transition: t, inputs: { i: e } }` | `call p.t(i := e)` |
| `create: { type: T, transition: t, inputs: { i: e }, result: r }` | `create r = T.t(i := e)` |
| `rest: inputs` on a `create` | `create r = T.t(i := e, ...inputs)`, the rest of `T.t`'s inputs taken from the transition's own (ADR-0271) |
| `foreach: { item: x, array: c, where: w, limit: n, steps: […] }` | `for x in c where w limit n { … }`; with `range: e`, `for x in 1..e limit n { … }` |
| `clear: [a]` | `clear a` |
| `final: true` on state `S` | `state S category … terminal` |
| `required_attributes: [a, b]` on state `S` | `invariant s_invariant: state != S or (a is not null and b is not null)` |
| `backdating_limit: 2 days` | `backdatable within 2 days` |
| `machines: { M: { requires: …, states: …, transitions: … } }` | `machine M version 1 { requires attr …; state …; … }` |
| `state_machine: M` on a type | `machine M` in the type, with only the type's own transitions |
| `summary: [a, b]` | `summary  a, b` |
| `abstract: true`, `extends: B` | `type T extends B version 1 abstract { … }`, with only the type's own members |
| `migration: { removed_states: { T: { A: B } }, removed_members: { E: { X: Y } }, renamed_enumerations: { E: F }, renamed_attributes: { T: { a: b } }, backfill: { T: { a: e } }, clear: { T: { a: c } }, admit: […] }` | `removed state T.A -> B`, `removed member E.X -> Y`, `renamed enum E -> F`, `renamed attr T.a -> b`, `backfill T.a := e`, `clear T.a where c`, `admit T.i because E.M`, at the end of the module |
| `type: counter`; `default: e` | `counter c`; `default e` |
| `metrics: { m: { input_metrics: { a: T.x }, group_by: [d], expression: e } }` | `metric m version 1 { combine a = x; by d; value e }` |
| `superseding: true`; `supersede: s` | `state S category … terminal superseding`; `supersede s` |
| `evaluators: { x: { functions: { f: { arguments: { a: { type: t } }, fresh: d } } } }` | `evaluator x version 1 { fn f(a : t) fresh d }` |
| `mirror: true`; `external: s` | `type T version 1 mirror { … }`; `external "s"` |
| `derived_attributes: { d: { expression: e, indexed: true } }` | `derive d = e indexed` |
| `sequences: { s: … }` | `sequence s version 1` |
| `identifier: { sequence: s, scope: r, format: f }` | `identifier from s scoped by r format "f"` |
| `unique: in_scope`, `unique: { with: [a, b] }`, `unique: { where: e }` | `unique in scope`, `unique with a, b`, `unique where e` |
| `only_via: [W.t]` | `only via W.t` in the transition's head; `only_via: [any]`, `only via any` |
| `reference: T, opposite: e` (and `stored: true`) | `ref <name> : T inverse e` (`stored`) |
| `reference: "T[]", aggregation: composite, opposite: e` | `part <name> : T[] inverse e` |
| the part's end back, `reference: W, opposite: <composite end>` | `owner <name> : W inverse <composite end>` |
| `cascade: [{ on: [a], transition: t, limit: n }]`, `survives: [b]` | `cascade on a to T.t limit n`, `survives on { b }` |
| `inherited_parts: { p: { cascade: [{ on: [a], transition: t, limit: n }], survives: [b] } }` | `cascade p on a to T.t limit n`, `survives p on { b }`, at the top level of the type (`declaration-syntax.md` §3.2) |
| `follows: [{ on: [a], transition: t, limit: n }]` on a reference of a type `T` | `follows on a to T.t limit n` under its `ref` line, `T` the follower's own type (`declaration-syntax.md` §3.2, ADR-0292) |
| `measure: median_time_in_state` | a metric over the type's intervals in the state, valued `median(i.duration)`, by `month(i.entered_at)`, `week(i.entered_at)`, `i.held(<a>)` for a tracked attribute and `i.object.<a>` for another, windowed on `i.entered_at` (ADR-0139) |
| `measure: transition_count` | a metric over the type's transitions where `t.transition` is the transition's name and the event is not imported, migrated or redacted (ADR-0146), valued `count()`, by `month(t.occurred_at)`, `week(t.occurred_at)`, `t.actor_id` for `actor`, `t.held(<a>)` for a tracked attribute and `t.object.<a>` for another, windowed on `t.occurred_at` (ADR-0139) |
| `kind: assertion`, `to: [A, B]`, `may_admit: [i]` | `assert x -> { A, B } { input to : state; input admits : invariant[]?; may admit i }` |
| `from: any` | `do x any -> S`; `act x at any` |
| `proposable: true` | `proposable` in the transition's head |
| `taken_by: [human]` | `taken by human` in the transition's head |
| `kind: erasure` | `erase x { … }` |
| `corrects: [a]` | `corrects a` |
| `source: s`, `item: i`, `filter: f` | `from i in <T>.s where f`; `from i in <T>` for `objects`, and `from i in <Kind>` for an observation kind |
| `dimensions: { d: e }`, `time_dimension: t` | `by d = e`, `window on t` |
| `expression: v`, `flag_when: { n: c }` | `value v`, `flag n when c` |

The generated guards and invariants take the names shown, which §3 reserves. The internal form keeps its own keywords for these forms (`create`, `do`, `act`, `terminal`, `observe`, `flag`); since ADR-0116 no one writes it.

## 7. Validity

A description is checked in six steps, and each stops the check if it finds anything fatal. Every finding names the file, the line and the construct.

| Step | Code | Refuses |
|---|---|---|
| 1. strict loading | `yaml` | a file YAML cannot parse, including a `?` unquoted inside an inline collection, or a key repeated in a mapping |
| 2. structure | `schema` | a missing or unknown key, a value of the wrong form, a name in the wrong case, a transition kind without the `from` and `to` it requires, a metric without the `state` or `transition` its measure requires |
| | `syntax` | an expression the grammar of `declaration-syntax.md` §8 does not accept, such as a comparison that chains, a list in brackets, or a `sum`, `min`, `max`, `avg`, `median` or distinct `count` with no body (the model's check 47), which `scripts/flowexpr.py` parses (ADR-0137) |
| 3. names and order | `order` | sections out of order, an examples file's keys out of order or a setup given one declared after it (§11.1), a derived attribute that reads itself or one of its type declared after it, derived attributes that read each other in a cycle, of several types or of one through a reference, as `depth: parent.depth + 1` on a type whose `parent` is itself (ADR-0197); an expression that unfolds to more than 10,000 reads of derived attributes, each counted as often as it is made, those of the modules it imports among them, as `d1: d0 + d0` on to `d13`, or a derived attribute whose reads go more than 64 deep, each reading the next, as `d1: d0 + 1` on to `d64`, the most an evaluation goes through, either of which refuses its module before any later check reads it (ADR-0198, ADR-0199, ADR-0201) |
| | `names` | a name that is not declared (a state, condition, attribute, category, transition or value), a reserved name (§3), an unused condition, an input a transition reads and does not take, an optional set input, a `create` or `call` that names no such transition or passes the wrong inputs, a `create`'s `rest: inputs` deriving a name its transition takes itself, one another of its creates derives unlike, or a set its target gives a default of its own (ADR-0271, ADR-0275), an `add` or `remove` on an attribute that is not a set, a relationship whose ends do not name each other, a part whose end back is optional or a set, a cascade to a transition the part does not have, a follow of a set of references, of a reference with an `opposite`, declared by an abstract type, a machine or a mirror or referring to an abstract type, on no transition of the type referred to, an initial one or an erasure, to no transition of its own type, an initial one, an assertion or an erasure, passing an input its transition does not take or leaving out one it requires, or reading an `inputs.<name>` a transition in its `on` does not take, a follow's `where` reading a name the follower does not declare, or an input optional in a transition of its `on` inside a larger expression (§4.3, ADR-0292, ADR-0295), transitions that cause each other in a cycle by a `call`, a `create`, a cascade or a follow, or one that causes itself, the types the module imports and their edges in the graph (the model's check 12, ADR-0292 decision 8), an invariant that reads the clock, by `now`, `time_in` or a span's `duration`, itself or through a derived attribute (the model's check 32), a personal value that reaches an attribute not marked `personal`, by a write, an argument of a `call`, a `create`, a cascade clause or a follows clause that the transition reached writes there, or a backfill (the model's check 10), a re-parent, a `do` or `act` writing a part's end back to a whole whose type is abstract (the model's check 36), an invariant reading a request's `inputs` or `this_event`, which a check after a write does not have (the model's check 5), a type-scan invariant that fails the swap test of `declaration-syntax.md` §3.4 or excludes the object itself (the model's check 6), an argument of a `call`, a `create` or an evaluator call whose value does not fit the input it is given to (the model's check 2), an expression that does not type by `declaration-syntax.md` §8.3 where the types it combines can be told, or a condition, invariant, uniqueness condition or clear's condition that is no `bool` (the model's check 24), a final transition of a whole its parts neither cascade on nor survive, an `only_via` naming no transition, an external transition from a state to itself (§4.8), a reference to a type neither declared nor imported, an imported name its module, checked before, does not declare, a binder that lacks what its machine requires, declares it with another type or optionality, or redeclares one of the machine's transitions or conditions, a machine whose condition or effect names an attribute it does not require, a derived attribute that is written, required by a state, reads what only a transition has, or shares a name with another member, an indexed derived attribute that reads what the store does not hold indexed on the object, an identifier from no declared sequence or on an attribute that is not a string, a scope that is not a single reference or indexed attribute every creation writes, a format without a number or with a placeholder §4.12 does not allow, a uniqueness in scope without a scope or with an attribute the type does not declare, a metric over a source its type does not have or reading anything but its item and the members its rows have, a flag reading neither the value nor a dimension, an assertion, erasure or correction without a `reason` input, an assertion's reason that is not an enumeration, an admission of an invariant neither the type's nor a related type's, a correction that does not write exactly what it lists, an erasure that does not reach a part type holding personal data, a personal attribute that is required, a type that extends one that is undeclared or not abstract or comes back to itself, redeclares what it inherits, or has no tracking, a mirror without an external identifier, an external identifier on a reference, a history on a mirror or naming no instant, a history differing across a family or between a whole and its parts, an identifier a sequence mints on a type whose history is open that is not unique (ADR-0272), a counter that is optional, has a default or belongs to an observation, a default that reads a member or an input, a call to an evaluator's undeclared function or with the wrong number of arguments, a verdict inside a larger expression or outside a condition, a proposable transition that is only via others, a `taken_by` generating an attribute or an invariant its type declares (ADR-0176; on an assertion or an erasure it is allowed since ADR-0181 decision 1, which this list said otherwise until 2026-10-11), an event input given anything but `this_event`, a summary naming what is not a member, a metric name two metrics of the module share, a combined metric over an undeclared metric or one not above it, grouped by a dimension its inputs lack, reading beyond its inputs or aggregating, a supersede outside a transition into a superseding state or such a transition without one, a supersede written twice, inside a `foreach` or naming an optional input, a successor that is `this` or neither an object input nor a name a top-level create binds, a type holding personal data or taking a personal input with no erasure, a cascade or survives on an abstract base's part, an entry in `inherited_parts` on an abstract type or naming no part the type inherits, an inherited part a final transition neither cascades on nor survives, a migration mapping that names what this version still has or lacks the target of, or moves objects into a superseding state, a rename that changes its attribute's type or optionality, an admission of an observation kind's invariant or of one invariant twice, a backfill of no stored attribute or one reading beyond the object, a clear of what `clear` may not clear or whose condition reads beyond the object (ADR-0268), an admission of no invariant or reason, and, against the previous version, a history opened on a type it owned without one, a history's `before` changed, a move into a type whose history is open (ADR-0272), a state removed with no mapping, a mapping from what it did not have, or a required field added to an observation kind, a transition that both writes and clears an attribute, a `create`'s `result` or a loop's `item` sharing a name with a member of the type, a `range` that is not an `int`, a type-scan invariant or condition reading an attribute of the scanned type that is neither indexed nor unique, a reference, the state or an indexed derived attribute (the model's check 7), an optional input on an attribute neither optional nor defaulted, a set of references with no opposite outside a machine's requirements, an optional input read inside a larger expression of a step, an attribute key the attribute's kind has no form for (§4.3), a `transition_count` that cannot be told apart, and in an examples file a name of §11 that does not resolve, an alias named before a step gives it, an input of the wrong form, a setup step that cannot apply, or an expectation the request cannot give (§11.5), a proposal of a transition that is not proposable, or a decision on a proposal no step filed (§11.3), or a module declaring its version's approvers, `publishing.taken_by`, otherwise than another module of the version does |
| | `required` | a transition into a state that does not set, or that clears, an attribute the state requires |
| 4. publish checks | `check N` | anything the text language's implemented publish checks refuse, reported at the line of the description it came from |
| 5. logic | `contradiction` | within one type, a transition no request can take, since from its states and with its required inputs its blocking guards cannot all hold, or what it writes makes an invariant of the state it enters false whatever the request; and a state no object can be in, since its invariants cannot hold together while a transition enters it (§7.1) |
| 6. examples | `example` | an example of the module's examples file whose request does not do what its `expect` says, or whose setup does not apply, run by the reference runner, `scripts/flowrun.py` (§11.5) |

Step 3 also reports twenty-four notices, which are not fatal: `hides_member`, for a member a type declares named like one an object answers by a path alone, which it hides on that type (ADR-0216); `audit`, for each guard that audits; `warn`, for each guard that warns; `self_serviceable`, for each guard whose condition is `self_serviceable` on a transition that takes no input; `reason_kept`, for a correction's reason input that is free text, a string not marked personal, on a type an erasure reaches, since its event keeps the reason and an erasure leaves it: mark it personal, which keeps it off the record, or make it an enumeration (production review F7); `unwritten`, for an optional attribute of an owned type that nothing writes, so it is always absent: no transition of its type, a subtype or the machine it binds takes it as an input or sets it in an effect, and no migration backfills it or renames an attribute into it, one with a default, a counter, an identifier, an external identifier or a relationship's end counting as written (D557, added 2026-10-16); `imports`, for a module imported from that is not among the files checked; `metric`, for a declared metric over transitions whose filter compares a transition's `to_state` to a state the version changes the transitions into, or its `from_state` to one it changes the transitions out of, since what it counts changes from that version on (ADR-0129); `coverage`, for the transitions of a module that no example in its examples file takes, and those only a setup, a step or an expected cascade takes, which none requests as the request under test (§11.5); `rule_coverage`, for each deny guard, warn guard and invariant of a module that no example in its examples file expects to act (§11.5, ADR-0304); `neverpasses`, for a guard that audits or warns and can never pass when its transition is taken; `before`, for a guard of a transition other than a creation that reads an attribute the transition takes as an input, by its name alone or as a member of this, and not that input: a guard runs before the transition's writes, so it reads the value from before the request, which a guard reading both, to compare them, means to do, where a creation's guard reads the value supplied (ADR-0251); `unknown`, for a guard, or a filter of a loop, a metric or a follow, that can be `unknown` through an optional it never tests with `is null` or `is not null`: an optional attribute without a default that the states the transition may be taken in do not all require, an optional input, or a derived attribute that can be so, read directly or through a path, since a guard that is unknown refuses and a filter leaves out what it cannot decide (ADR-0103 §6); `absent`, for an assignment whose value can be absent through an optional it never tests, other than a plain read, a name or a path, assigned to an optional attribute, which clears it (ADR-0209 decision 5), read as a guard is read for `unknown`, an attribute every state the transition may be taken in requires being present, one a deny guard of the transition tests being decided before the effect runs, and one a loop's `where` tests being decided before each of its steps runs, within the loops in it too (ADR-0281): an absent value refuses the request `value_in_range` (ADR-0201 decision 7), a copy to a required attribute as arithmetic does, and an optional input assigned as it is, which leaves the attribute as it was, is not noticed (added 2026-10-16); `undecided`, for conditions that expand to more cases than step 5 decides; `notrun`, for an example that reaches a construct the reference runner does not yet execute, so it is reported rather than passed; `migration`, for what a publish over live objects of the previous version would need (§4.16); `veto`, for an invariant a type declares whose every state is final, reading through a reference or its referrers, which no transition of its own can break once the object is made, and which can only refuse a change to what it reads, such as an approval held to the requester's manager refusing the move of the requester to a new manager; it names the reference, and the fix, a copy of the fact the record takes when it is made (`write-a-flow.md` §5, ADR-0176 decision 5); `agent_open`, once for each module, where a module of the version declares an agent kind of actor, an identity attribute with `actor_kind: agent`: the module's transitions a request may name that name no `taken_by`, nor their type, counted by type, which an agent may take on the wire, while its generated tools offer them only for proposing (§4.8, ADR-0189 decision 1); `taken_by_dropped`, against the previous version, for each transition whose `taken_by` it named kinds and this version names none or adds a kind, and for `publishing.taken_by` likewise, or where it names `agent` and the previous version declared none, under which no agent approves, since who may act is widened without a word in the diff of the transition (ADR-0189 decision 1, ADR-0196 decision 5); `unbounded_reach`, for a reach a limit may stop, a `foreach` of a transition, but one with `where` on a transition other than an erasure, whose limit bounds what it keeps, or a cascade a transition sets off, declaring `limit: n` over a set no invariant of its type holds at or below `n`, written `count(x in <set>) <= n`, since past the limit the transition is refused `over_limit` and an object holding more can never take it, an erasure never carried out (ADR-0190 decision 7, ADR-0201 decision 9); `publishing_open`, once, where the version declares an agent kind of actor and no module declares `publishing.taken_by`, so the default decides who approves the next version, an agent refused and any other kind taken (ADR-0190 decision 10, ADR-0195 decision 4); `personal_dropped`, against the previous version, for each attribute it marked `personal` that this one does not, whose values an erasure then no longer reaches (ADR-0196 decision 6); and `rule_changed`, against the previous version, once for each type whose conditions or invariants it removes or rewrites, or whose transitions' guards refused and no longer do, naming each, so whoever approves the version reads them, a draft that makes a guard always true among them (ADR-0191 decision 2).

**A change's source digest.** `scripts/check-flows.py --digest <files>` computes the digest a flow change records beside its source reference: SHA-256 over the files' modules in ascending order of their names, each framed by its name and its length in bytes (ADR-0135). A repository's checks compute it over the files at a commit and compare it with the one a published version records, so the version is traced to the commit and checked against it.


### 7.1 What step 5 decides

Step 5 refuses only what it proves (ADR-0131 decisions 7 to 9, ADR-0137). Each condition is expanded into cases under the three-valued logic of `declaration-syntax.md` §8.2: a guard passes only when true, an invariant holds unless false, and a comparison is unknown when a value it reads is absent. A case is decided when every part of it is one of: a value present or absent; a state, an enumeration value or a boolean within a set; text or an identity equal or not to a literal; or a comparison of numbers, amounts, durations, timestamps or counts over the object's own collections, one side a value of the type or an input and the other a constant or another such value plus a constant. A derived attribute is read as its expression, by its name or through `this`, and `open` as the states it names. Any other part, such as a path to another object, a metric, an evaluator, `all` or arithmetic beyond adding a constant, is left open: it may be true, false or unknown, so it can only make conditions look possible, and a flow is never refused over a clause the step cannot read. A part left open is one value wherever it reads the same values, since a request reads each once. Read after the transition's writes, as an invariant is, each attribute it writes is read as the value written and `state` as the state it enters, so a guard's part and an invariant's are one only where both read one value. Where the value after the writes is not exact, the part read after them is one of its own: an attribute written within a loop, by a set's `add` or `remove`, or from what the effect writes; a `changed_since` naming a written attribute; `entered_at` once the transition enters a state; and a path through another object where the transition calls, creates or cascades (ADR-0279).

Nothing is assumed of what an earlier request wrote beyond what the declaration makes it: a required attribute is present and an optional one may be absent, and an invariant, which may stand violated under an admission (§4.13), counts against a transition only where it reads nothing but what the transition writes and the state it enters, `this.x` read as `x`. A creation reads no earlier value of its object, and an attribute it takes as an input is that input (ADR-0251). Conditions that read no value and no part left open in common are decided apart, each group of them alone, since none constrains another, and a group that cannot hold refuses the module (ADR-0280). A comparison's bounds are decided for each part they join apart from the constant zero, so a whole number between 3 and 4 is refused whatever decimal another clause bounds. A group of conditions that expands to more than 4096 cases is reported as `undecided` rather than decided; it is still enforced when a request is taken. Each `and`, `or` and `implies` it joins, and each value it reads that may be absent, multiplies its cases, so an attribute the state requires in place of an optional one, or fewer clauses in one condition, brings it within the bound. An invariant `taken_by` generates (§4.8) is left out of a state's invariants where no other invariant reads its attribute: absence satisfies it and only its own transition writes the attribute, so it holds together with any other, and each one doubled the cases, so a type taking a dozen transitions by a person was undecided. So is one a text's `not_blank` generates (§4.3), where no other invariant reads the text: it reads its text alone and holds where the text is absent or not blank, and eight optional texts marked so left a type undecided (ADR-0274). In one state, what that state settles is set aside first, the invariant another state's `required_attributes` generate among it, since it holds wherever its state is not, so a lifecycle whose states require what earlier ones set is decided in each state. The checker prints, for each type whose guard conditions it left some of open, how many it decided in full, and a publish report carries the count for each type (`publish-and-import.md` §2).

`scripts/flowlogic.py` implements the step, and its self-test decides small types, each contradiction found and each set that can hold left alone.
## 8. A minimal valid description

```yaml
module: documents
categories: [live, closed]

types:
  Document:
    description: A document that is drafted and then published.
    tracking: record

    attributes:
      title:        { type: string }
      published_at: { type: timestamp, optional: true }

    states:
      DRAFT:
        description: Being written.
        category: live
      PUBLISHED:
        description: Released to its readers.
        category: closed
        final: true
        required_attributes: [published_at]

    transitions:
      start:
        kind: initial
        to: DRAFT
        required_inputs: [title]
      publish:
        kind: external
        from: DRAFT
        to: PUBLISHED
        effect:
          - assign: { location: published_at, expr: now }
```

A full description is [`flow-format/examples/inventory.yaml`](flow-format/examples/inventory.yaml); [`flow-format/examples/service.yaml`](flow-format/examples/service.yaml) adds an import, an assignee and observations.

## 9. Open questions

These are open in `authoring-flows.md` §3 and §7, and an answer would change this document:
1. ~~Whether version numbers are computed at publication~~: *decided 2026-09-28*, they are, and a description carries none (ADR-0131).
2. Whether the generated guards and invariants should carry written descriptions. *Left open past 1.0.0 (ADR-0182 decision 3): either answer would add, which format 1 allows.*
3. Whether a transition whose source state does not require an attribute its target requires should be refused, as now, even when the attribute happens to be kept. *Left open past 1.0.0 (ADR-0182 decision 3): accepting more would not break format 1.* *ADR-0227 decision 3 (2026-10-21) accepts one case: a `deny` guard of the transition's own requiring the attribute present (§4.5); the rest stays open.*
4. ~~How two types that reference each other are ordered~~: *decided 2026-09-26*, the types of a module may reference each other in any order (ADR-0117).
5. ~~The order in which the constructs of Appendix B gain a form~~: *decided 2026-09-26*, the author's order and the placement of the parts outside it, which `TODO.md` records.

## 10. Reserved vocabulary

These words are reserved by the format. `scripts/check-flow-format-doc.py` holds this list equal to the keys and values `flow.schema.json` and the checker define.

**Keys:** `module`, `imports`, `publishing`, `categories`, `enumerations`, `values`, `sequences`, `evaluators`, `functions`, `arguments`, `fresh`, `machines`, `requires`, `state_machine`, `types`, `description`, `abstract`, `extends`, `mirror`, `history`, `before`, `tracking`, `attributes`, `inherited_parts`, `observations`, `states`, `derived_attributes`, `summary`, `invariants`, `conditions`, `transitions`, `metrics`, `category`, `final`, `superseding`, `acts`, `required_attributes`, `type`, `reference`, `opposite`, `stored`, `aggregation`, `cascade`, `on`, `survives`, `follows`, `only_via`, `proposable`, `offered_on`, `taken_by`, `corrects`, `may_admit`, `optional`, `identifier`, `external`, `sequence`, `scope`, `format`, `unique`, `with`, `indexed`, `personal`, `not_blank`, `media_types`, `actor_kind`, `assignee`, `unit`, `kind`, `max_recording_delay`, `expression`, `remedy`, `from`, `to`, `required_inputs`, `optional_inputs`, `clearable_inputs`, `inputs`, `default`, `guards`, `effect`, `assign`, `location`, `expr`, `clear`, `add`, `remove`, `supersede`, `call`, `target`, `create`, `result`, `rest`, `each`, `foreach`, `item`, `array`, `range`, `where`, `limit`, `steps`, `backdating_limit`, `migration`, `removed_states`, `removed_members`, `renamed_enumerations`, `renamed_attributes`, `moved_types`, `retired_types`, `backfill`, `admit`, `invariant`, `reason`, `measure`, `source`, `split_by`, `filter`, `dimensions`, `time_dimension`, `input_metrics`, `state`, `transition`, `group_by`, `flag_when`.

**Values:** `true`, `false`, `closed`, `record`, `serial`, `quantity`, `human`, `agent`, `service`, `initial`, `external`, `internal`, `assertion`, `erasure`, `any`, `deny`, `audit`, `warn`, `self_serviceable`, `delegable`, `temporal`, `dependent`, `unreachable_from_here`, `median_time_in_state`, `transition_count`, `objects`, `intervals`, `transitions`, `attempts`, `attempt_counts`, `labels`, `composite`, `in_scope`, `inputs`, `month`, `week`, `actor`, `day`, `quarter`, `year`.

**In expressions:** the reserved words of the text language, `declaration-syntax.md` §9.5.

**Example keys:** `examples_for`, `setups`, `examples`, `description`, `given`, `before`, `evaluators`, `steps`, `request`, `import`, `publish`, `source`, `version`, `type`, `object`, `transition`, `as`, `creates`, `sequences`, `sequence`, `last`, `scope`, `actor`, `after`, `occurred_at`, `inputs`, `state`, `values`, `expect`, `verdict`, `clause`, `remedy`, `cascaded`, `warned`, `metrics`, `approve`, `proposal`, `propose`, `reject`, `withdraw`.

**Example values:** `operator`, `now`, `satisfied`, `unsatisfied`, `unanswered`, `applied`, `unavailable`, `invalid_input`, `not_requestable`, `over_limit`, `invariant_violated`, `call_refused`, `self_serviceable`, `delegable`, `temporal`, `dependent`, `unreachable_from_here`, `executed`, `pending`, `rejected`, `withdrawn`, `invalidated`, `change`.

## 11. Examples

A claim about what a flow does is an **example** the engine runs, not a sentence (ADR-0131 decision 4, ADR-0136). A module's examples are written in an **examples file** beside its description, named after it with `.examples.yaml` in place of `.yaml`: `service.yaml`'s are `service.examples.yaml`. The file belongs to a flow change's source as the description does, so a change that alters the rules and the examples that describe them is one change, and the source digest covers it, named `<module>.examples` (ADR-0135). An examples file SHOULD name `examples.schema.json` on its first line, as a description names its schema (§2). [`flow-format/examples/service.examples.yaml`](flow-format/examples/service.examples.yaml) is a complete one, and `service-v2.examples.yaml` the same examples as version 2 updates them; `service-migration.examples.yaml` holds what version 2 does to the jobs version 1 left, a file no change carries (§11.3).

### 11.1 The file

| Key | Required | Value |
|---|---|---|
| `examples_for` | yes | the module whose rules the examples exercise, which opens the file, so an examples file is never mistaken for a description |
| `setups` | no | named starting states, each built by requests (§11.2) |
| `examples` | yes | named examples, at least one (§11.4) |

The keys are written in that order, a setup is given only a setup declared before it, and names are unique within `setups` and within `examples` (step 3, `order` and `names`). A setup's and an example's `description` is the author's prose: it is printed beside the example as its rationale, unverified, and nothing checks it.

### 11.2 Setups

A **setup** is a starting state, built by requests from an empty store: one that holds declaration version 0, with its operator, and the version under check (ADR-0126). It is never written directly. A state built by requests is one the flow can reach, so an example proves nothing about an object the rules could never produce, and no second write path into governed state exists, even in a test.

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the state is |
| `given` | no | a setup declared before this one, whose steps come first |
| `evaluators` | no | the stubbed answers of §11.3, for this setup's steps and the steps of every setup and example given it |
| `steps` | yes | the requests and imports that build it, in order (§11.3) |

Every step of a setup MUST apply. A step the rules refuse makes each example given the setup fail, reported as the setup's failure, not as the example's verdict. Step 3 refuses what it can see without running: a step that leaves out a required input, or requests a transition that is only via others (§4.8).

### 11.3 Steps

A step is a `request`, an `import`, a `publish`, a `propose` or a decision on a proposal, `approve`, `reject` or `withdraw`, each as one key.

| `request` key | Required | Value |
|---|---|---|
| `type` | for a creation | the type created, whose transition MUST be its initial one |
| `object` | otherwise | the alias an earlier step gave the object acted on |
| `transition` | yes | a transition the type declares, its own, its machine's or its base's, or one generated for it, `record` on an observation kind and `forget` on a kind with personal fields (ADR-0147) |
| `as` | no | on a creation, the alias later steps name the new object by |
| `creates` | no | aliases for the objects the request's effect creates, other than its own, in the order it creates them, depth-first as the effect runs: a part created only through its whole, such as a checklist item or a subtask, is named so. A list names objects of one type; a mapping from a type to a list names, for each type, its objects in the order they are created, so a request that creates an order and the order's lines names both (ADR-0173 decision 6). Each type MUST be one the transition's effect creates, through its creations and the transitions it calls, at any depth (step 3, `names`); naming more of a type than the request creates fails the example, and the request an example tests names none (ADR-0141) |
| `actor` | no | who makes the request: `operator`, the default, or the alias of an object whose type marks an actor identity (§4.3) |
| `after` | no | a duration the clock advances before the step, such as `1 h` |
| `occurred_at` | no | when the request says the change happened, a timestamp, such as `now - 1 day`, which every transition it takes records; held by `occurred_within` to the requested transition's `backdating_limit` or the recorded kind's `max_recording_delay`, and refused where it has neither or the recording is a correction (§4.4, §4.8, ADR-0146) |
| `inputs` | no | the request's inputs, each one the transition takes (§4.8) |

An `import` writes one object of a `mirror` type, which only the import writes (§4.15), so an example can start from what a legacy system held: its `type`, the `as` alias, the `state` it arrives in, its attribute `values`, an optional `after`, and optional `sequences`, each the last number the legacy system minted from a `sequence` the modules declare, as `last`, and for a scoped sequence the `scope` it was minted in, written as the scope attribute's value is, a reference by its alias (step 3, `names`): the import raises each past it, as `import_batch` does, so the first number minted afterwards follows the legacy system's (`publish-and-import.md` §4, ADR-0173 decision 6). It is a batch of that one object with an empty disposition file, its legacy key the alias, so it admits nothing: an object that leaves a required attribute out or violates an invariant refuses the step, and an example that needs one imports it into a type whose declaration lets it stand (ADR-0154, D526). An `import` whose `as` names an alias an earlier import gave, of the same type, **refreshes** that object, as `import_batch` refreshes one whose legacy key it holds: its `state` and the `values` given are written, the rest left as they are, each tracked value it changes opening its interval at the import, and one that changes nothing writes nothing; so an example can show another system changing its record, a supplier the ERP blocks after it quoted (`publish-and-import.md` §4, ADR-0176 decision 4). An alias given any other way, or one an import gave for another type, is not imported again (step 3, `names`).

A `publish` installs another version over the example's store, so an example can claim what a version does to the objects an earlier one left (ADR-0166 decision 3): its `source`, the files of that version, each a file beside the examples file named by its file name, its `actor`, the operator by default, and an optional `after`. The files are read as a change's source is, each keyed by the name it declares, a module's or `<module>.examples` (ADR-0155), so the version is the files given and a module the store holds that they leave out is retired; the step drafts a `DeclarationChange` with them and the source reference `example:<the examples file's name>`, submits it, which runs the dry run, its step 1 checking the files and running their examples, and approves it as `actor`, and applies once the version is installed. A publish refused at submission or at approval fails the example, as any step that does not apply does. A `publish` is a step and never the request under test: an example claims what a version does through the requests after it, on the objects it migrated. Step 3 checks a `publish` step's `actor`; the steps after it and the request under test name the version it installs, which step 3 does not read, and are checked when they run (§11.5). Read where the examples file has no directory and no change carries the files, they cannot be found, and the step is not run, which a publish refuses `example_not_run` (ADR-0156); a change carries them under their file names (below). A module's examples that test a later version over it are a file of their own, as [`service-migration.examples.yaml`](flow-format/examples/service-migration.examples.yaml) is beside `service.examples.yaml`, since a change publishes its own version and not a later one.

**An example may start at the version before** (ADR-0232), so a change's examples claim what it does to the objects the version before left: `before: { source: [<file>, …] }` names that version's files, read as a `publish` step's are. The example's store holds version 0 and that version, installed as the version under publish is for any other example, and its setups and steps run under it; a file no reader gives leaves the example not run, and files that do not load fail it. A step `publish: { version: change }` installs the version under publish over it, as a `publish` step installs its files, its modules alone, since its examples are the ones running: its dry run reads the objects the steps before it made and migrates them, and the steps after it and the request under test run under the change. A `publish` step names `source` or `version`, not both. Only an example with `before` publishes the change, once, in its own steps, and it publishes it there; a setup takes no `before`, and a setup given only to such examples runs under the version they start at (step 3, `names`). Step 3 checks neither such an example nor such a setup, which name the version before, and they are checked when they run. In a change, the files `before` and a `publish` step name are carried beside the version, each keyed by its file name, `<name>.yaml`, which no module's or examples file's name can be; a carried file is no part of the version, never loaded, checked or installed as a module, and is stored with the version's source (`publish-and-import.md` §1). [`service-v2.examples.yaml`](flow-format/examples/service-v2.examples.yaml)'s last example starts at version 1, `service.yaml`, and publishes version 2 over a job it left.

A `propose` files a request for approval instead of executing it, as a caller does on a transition marked `proposable` (§4.8, `DESIGN.md` §9): it takes a `request`'s `type` or `object`, `transition`, `inputs`, `actor`, `after` and `occurred_at`, held to the transition's `backdating_limit` when the proposal is filed (ADR-0147), and `proposal`, the alias later steps name the proposal by. Its transition MUST be proposable (step 3, `names`). Filing checks what `DESIGN.md` §9 says it checks, refusing as a request would, and leaves the object's state and the guards to approval (ADR-0146, ADR-0148). A decision names the `proposal` and optionally the `actor` who decides and an `after`. `approve` executes the proposal's request as the approver, every guard evaluated as it stands then; where it applies the proposal is `executed`, and where it is refused the proposal stays `pending`, carrying the verdict. `reject` and `withdraw` end a pending proposal. A decision on a proposal no longer pending is refused as `unavailable`. A decision MUST name a proposal an earlier step filed (step 3, `names`). A `propose` step takes no expiry, so an example cannot claim what an expired proposal does (ADR-0299).

**Values.** An input or value is written as the attribute or input it fills declares:
- a reference, by the alias of an object of that type or a subtype, and a set of references as a list of aliases;
- an enumeration value, qualified, as `ReassignmentReason.WORKLOAD`;
- a timestamp, in UTC, as `2026-01-01T09:00Z`, seconds optional, `2026-01-01T09:00:30Z`, and no other form, or as `now`, `now + <duration>` or `now - <duration>`, the clock at that step (ADR-0147);
- a file, by a file name, for which the example supplies a file whose content is that name: its reference, `{hash, size, media_type}`, is the name's SHA-256, its length in UTF-8 bytes and `application/octet-stream`; or as the wire writes a file, that object (ADR-0173 decision 11);
- an `identity`, by the identity itself, such as `ana` or `acct-dev`, which the store compares as a string;
- a list an `each` takes, as a list of mappings, each an entry of the fields it gives, each field written as its input declares it (ADR-0290);
- an `actor_kind`, bare, as `agent`;
- a `date`, as `2026-03-01`;
- an amount, as `SGD 12000.00`, whose currency, where written, is the attribute's, and which compares by value at any scale, as a decimal does;
- anything else as its literal.

A derived attribute's expected value is written as a value of the type its expression has, as a stored one of that type is: a sum of amounts as an amount, a product of decimals as a decimal, compared by value, so `0.75` and `0.7500` are one value (D548).

**Recording.** A datapoint is recorded by requesting its kind's generated creation, `record`, with `subject`, the kind's fields and, for a correction, `corrects` as inputs, as any caller records one (§4.4, `declaration-syntax.md` §6.8).

**The clock and ids.** Every example's clock starts at `2026-01-01T00:00:00Z` and moves only by `after`, and object ids come from an injected source, so an example gives the same result on every run and every machine (ADR-0077).

**Evaluators.** An example never calls another system. `evaluators` maps each evaluator function a step or the request calls, as `<evaluator>.<function>`, to the answer it gives, `satisfied`, `unsatisfied` or `unanswered`, the last refusing the guard as unknown with the remedy `temporal` (§4.18). Each part of a setup chain, from the first setup to the example, adds its map before its own steps run, a later part's answer overriding an earlier's. So a setup's steps never see the maps of the setups and examples given it (ADR-0299). A call with no stubbed answer fails the example.

### 11.4 Examples and their expectations

| Key | Required | Value |
|---|---|---|
| `description` | yes | what the example shows, in the author's words |
| `given` | no | the setup it starts from; none starts from the empty store |
| `evaluators` | no | stubbed answers, §11.3 |
| `steps` | no | further steps, after the setup's, that MUST apply |
| `request` | one of these | the request under test, written as a step's |
| `approve` | one of these | an approval under test, written as a step's: the expectation is of the request it executes |
| `expect` | yes | what the request MUST do |

| `expect` key | Value |
|---|---|
| `verdict` | `applied`, or the refusal: `unsatisfied`, `unavailable`, `invalid_input`, `not_requestable`, `over_limit`, `invariant_violated` or `call_refused` (`DESIGN.md` §5.5) |
| `clause` | for `unsatisfied`, the clause that refuses first: a guard of the transition or a generated guard, written bare, or the generated `<Type>.<reference>_followed` that refuses a follower no clause of a follow of it selects, with the remedy `dependent` (ADR-0295); a guard a call, a creation, a cascade or a follow reaches gives `call_refused` instead (step 3, `names`; ADR-0299, ADR-0301); for `invariant_violated`, the invariant, qualified where it is another type's; for `call_refused`, optional, the refused call's, creation's, part's or follower's clause, always qualified |
| `remedy` | for `unsatisfied`, the refusing clause's remedy class; for `invariant_violated`, optional, the remedy `DESIGN.md` §5.5 infers for the first invariant named; for `call_refused`, optional, the refused call's |
| `state` | for `applied`, the state the object is in afterwards |
| `values` | for `applied`, optional: attributes, derived attributes, the members every object has (§5) but `id`, which is opaque, the alias naming the object (step 3, `names`; ADR-0299), and an observation's own, `occurred_at`, `recorded_at`, `recorded_by_kind`, `subject` and `corrects`, and the values they hold afterwards, written as §11.3's values (ADR-0147, ADR-0148) |
| `occurred_at` | for `applied`, optional: the occurred time the request's events record, a timestamp such as `now - 1 day`; a correction's observation's own `occurred_at` is named under `values` (ADR-0147, ADR-0299) |
| `cascaded` | for `applied`, optional: the exact sequence, in the order each began, of the transitions the request took on other objects, calls, creations, cascades, follows (ADR-0292), a group's erasures and the generated `forget` an erasure takes on each observation of a kind with a personal field, each as `<Type>.<transition>`; a `redact` event and a proposal's invalidation are not transitions the request took, and for an `approve` the list is what the approved request caused, neither the proposal's `approve` nor the target's own transition (ADR-0146, ADR-0147, D523) |
| `warned` | for `applied`, optional: the `warn` guards that failed, which the verdict lists, in the order they were decided, the transition's own by name and a caused transition's as `<Type>.<condition>`; an empty list says none did (ADR-0140) |
| `metrics` | optional, whatever the verdict: what metrics read after the request, each by the name a reader reads it by (`library-api.md` §5), `<Type>.<metric>` for a type's own or a standard one and a bare name for a module's, as either its value over every row it reads, keeping no dimension, or the list of its rows by every dimension it declares, all of them in any order, each its dimensions' values and its `value` (ADR-0173 decision 6). A value is written as §11.3's are, and as the wire writes the rest: a duration as `3 h`, a month as `2026-01`, a week as `2026-W01`, a state or an enumeration member by its name, an object by its alias, and an unknown value as `null`. Its name and dimensions are checked when the example runs, which fails where the read is refused |
| `proposal` | for an `approve`, optional: the state it leaves the proposal in, its name written in lower case, `executed` where it applies, `pending` where its request is refused, and the state it was in where it is refused as `unavailable`, `invalidated` included, which an erasure in an example can cause (ADR-0147) |

An `unsatisfied` expectation MUST name its clause and remedy, and the remedy MUST be the one the clause declares, or `temporal` where an evaluator the clause asks is stubbed `unanswered` (§4.7, ADR-0148); an `applied` one MUST name the state, which MUST be one the transition leaves its object in, or the target of an external transition of the object's type, or of a base, that the request reaches beyond its own at any depth, through its calls, creations, cascades and follows, since a call among them may act back on the object; where it reaches a call whose target's type cannot be known, any state of the type (issue #125, D708); a refusal names no state, values, occurred time, cascaded transitions or warnings (ADR-0299), and only `unsatisfied`, `invariant_violated` and `call_refused` name a clause (step 3, `names`); a warning named is a `warn` guard of the transition, or a condition of the type named (step 3, `names`). A `call` or `create` of the effect that is refused, and a part a cascade drives or a follower a follow drives that refuses, give `call_refused` (`DESIGN.md` §5.5, ADR-0299, ADR-0301). A request that leaves out a required input is refused as `invalid_input`, unless the input's attribute is optional or defaulted, when its generated guard `<attribute>_provided` refuses it after the generated guards before it (§4.8, §6); so an example expecting another verdict for the first kind is refused, and one expecting the second kind to apply (step 3, `names`).

### 11.5 What is checked, and when

**Shape, whenever a description is checked.** The flow checker checks an examples file after the modules it is given, at step 2 against `examples.schema.json` and at step 3 against those modules, every module the check is given and so the store's other modules too, an actor's type included (ADR-0148): every name of §11.1 to §11.4 resolves, each alias is given before it is named and only once, each input is one the transition takes and has the form its type asks, and each expectation is one the request can give, except in an example starting at the version before and a setup given only to such examples, which name the version before and are checked when they run (§11.3). It then reports the notice `coverage`, in two parts: the examined module's transitions that no example takes at all, by its request, a step, a setup or a cascade it expects in `cascaded`, and those that a setup, a step or an expected cascade takes and that no example requests as the request under test, but those only via others, which no request names (§7, ADR-0173 decision 6). A cascade counts where an example expects it, since this check reads what the examples name and does not run them. For the same reason an example starting at the version before counts nothing, and each part of the notice names the file's examples that start at it, as the examples its lists leave unread (ADR-0233). It then reports the notice `rule_coverage`, once for each rule of the examined module's concrete types that no example expects to act (ADR-0304). A `deny` guard of a transition acts where an example expects `unsatisfied` naming it on a request of that transition, or `call_refused` naming `<Type>.<condition>` where its request reaches that transition. A `warn` guard acts where an example expects `warned` naming it so. An invariant a type declares, or one a value gives an attribute holding it, acts where an example expects `invariant_violated` or `call_refused` naming it. A guard is a rule of each transition it guards. An `audit` guard, a generated guard and an invariant `taken_by` or `not_blank` generates are left out. This notice, too, counts nothing of an example starting at the version before and names such examples. Coverage of either kind is reported and never required, so a first draft publishes (ADR-0131 decision 5).

**Running, at every publish.** The engine runs every example of the change's source against an empty in-memory store, holding the version under publish or the version before an example names, with the clock and the id source injected, after the checks of `publish-and-import.md` §1 step 1, so it tests the rules and not the live data. An example whose request does not do what `expect` says, or whose setup does not apply, refuses the publish; since the examples are part of the change, the change that breaks one is refused until it updates it (ADR-0131 decision 6). The publish report lists, for each transition, the examples that request it, applied and refused.

**Running, whenever a description is checked.** The flow checker's step 6 runs every example with the reference runner, `scripts/flowrun.py`, an executable model of a request's execution (`DESIGN.md` §6) and of the expression language's meaning, which shares nothing with the engine but the parser, so each is the other's oracle (ADR-0132 decision 2). An example that does not do what it expects is fatal, `example`. The runner is built in slices (`TODO.md`), and an example that reaches a construct it does not yet execute, such as a metric a guard reads, is reported as the notice `notrun`, naming the construct, never counted as passed.

## Appendix A. Terminology against established conventions

A review of 2026-09-26, at the author's request that this format use existing conventions where they exist rather than invent terms. Every source below was read in its primary form: UML 2.5.1 (OMG formal/2017-12-05, https://www.omg.org/spec/UML/2.5.1/PDF), W3C SCXML (Recommendation, 1 September 2015, https://www.w3.org/TR/scxml/), XState v5 (https://stately.ai/docs), the Symfony Workflow component (https://symfony.com/doc/current/workflow.html), AASM (https://github.com/aasm/aasm), django-fsm 2.8.2 (https://github.com/viewflow/django-fsm/blob/2.8.2/README.rst), Kubernetes ValidatingAdmissionPolicy (https://kubernetes.io/docs/reference/access-authn-authz/validating-admission-policy/), OPA Gatekeeper (https://open-policy-agent.github.io/gatekeeper/website/docs/violations/) and Atlassian Jira (https://support.atlassian.com/jira-cloud-administration/docs/what-is-a-workflow-status/). The author adopted the established terms the same day (ADR-0115); §A.3 records what changed.

### A.1 The terms

| This format | Established term | Source | Assessment |
|---|---|---|---|
| `states`, `transitions` | state, transition | UML §14; SCXML §3.3, §3.5; XState | standard |
| `from`, `to` | `source`, `target` | UML §14.5.11.6; SCXML `target` | both are established: UML's model says source and target, the configuration languages of Symfony and AASM say `from` and `to` |
| `guards` | guard | UML `Transition::guard`; XState `guard`; AASM `guard:`; Symfony `guard` | standard |
| `conditions` | `cond`; conditions; named guards | SCXML `<transition cond>`; django-fsm 2.x `conditions=[…]`; XState `setup({ guards })` | established |
| a transition's name, which a request names | trigger or event | UML `Transition::trigger`; AASM `event`; Symfony applies a transition by name | standard in substance; §4.8 says so |
| `kind: action` (draft 1) | internal transition; targetless transition | UML `TransitionKind::internal`, §14.5.12.3: it "occurs without exiting or entering the source State (i.e., it does not cause a state change)"; SCXML Appendix D; XState "targetless self-transition" | **conflicted**: in UML, SCXML and XState an action is behaviour a transition executes, not a kind of transition; now `internal` |
| `kind: state_change` (draft 1) | external transition | UML `TransitionKind::external`, the default | invented where UML has a term; now `external` |
| `kind: creation` (draft 1) | initial transition, from the initial pseudostate | UML §14.2.4.6; SCXML `<initial>`; XState `initial` | invented; now `initial`, although an initial transition here is named, takes inputs and may be one of several |
| `terminal` (draft 1) | final state | UML `FinalState`; SCXML `<final>`; XState `type: 'final'` | the design's own word; now `final` |
| `required_attributes` | state invariant | UML `State::stateInvariant`, §14.5.9: "conditions that are always true when this State is the current State" | a special case of a standard concept, which §4.5 now names; the generated invariant is `<state>_invariant` |
| `invariants` | invariant | UML and OCL class invariant | standard |
| `outcome` (draft 1) | effect; actions | UML `Transition::effect`, §14.5.11.6; XState `actions`; SCXML executable content | ADR-0046's term; now `effect` |
| `copy` (draft 1) | assign | SCXML `<assign location expr>`, §5.4; XState `assign` | invented; now `assign`, taking an expression |
| `clear` | none | | no standard term; an assignment of no value |
| `enforced`, `observed`, `flagged` (draft 1) | `Deny`, `Audit`, `Warn`; `deny`, `dryrun`, `warn` | Kubernetes `ValidatingAdmissionPolicyBinding.validationActions`; OPA Gatekeeper `enforcementAction` | no state-machine standard has these; Kubernetes' three match the three meanings, Deny refusing, Audit recording the failure, Warn reporting it to the client; now `deny`, `audit`, `warn` |
| `category` | status category | Jira: statuses "must belong to one of three status categories – To do, In progress, or Done" | established outside the state-machine standards |
| `required_inputs`, `optional_inputs` | parameters; event data | UML operation parameters; SCXML `_event.data` | the design's `inputs`, which expressions read as `inputs.<attribute>`; consistent with the expression language |

**The model as a whole** is closest to a UML protocol state machine, which "specifies which BehavioralFeatures of that Classifier can be invoked in a given protocol state and under what conditions" (§14.4.3.1). It departs in one respect: a protocol transition has no effect (§14.4.3.2), and a transition here writes attributes. It is therefore a behavioural state machine whose triggers are named requests.

### A.2 The diagram

UML's notation (§14.2.4) against the walkthrough's diagram as it was drawn for draft 1; §A.3 says what the diagram now does:
- the initial pseudostate is "a small solid filled circle" (§14.2.4.6), as drawn;
- a final state is "a circle surrounding a small solid filled circle" (§14.2.4.5); the double border drawn on `RETIRED` is the automata-theory convention for an accepting state, "denoted graphically by a double circle" (Wikipedia, Deterministic finite automaton);
- an internal transition is listed in the state's internal-transitions compartment (§14.2.4.4) and is "not shown explicitly" as an arrow (§14.2.4.9); a loop drawn outside a state is an external self-transition, which exits and re-enters the state, so the loops drawn for `regrade` read as the wrong kind;
- a transition's label is `trigger [guard] / behavior-expression`, every part optional (§14.2.4.8), so a label of the name alone conforms;
- a frame drawn around states is, in UML, a composite state, which implies a hierarchy this format does not have; the `DELIVERED` frame is also drawn from nothing the description declares, which departs from the rule that the diagram maps onto the description.

### A.3 Adopted

On 2026-09-26 the author answered "adopt standards and update our specs" (ADR-0115):
1. The transition kinds are UML's: `initial`, `external` and `internal`. ADR-0016 carries a note that its "self-transition" is UML's internal transition, and `DESIGN.md` says internal transition where it said action.
2. The walkthrough's diagram lists internal transitions inside the states they occur in, draws a final state as UML does, and replaces the frame around the delivered states with a UML comment anchored to them.
3. `terminal` is `final`, `outcome` is `effect`, and `copy` is `assign`, which takes an expression.
4. The guard enforcements are Kubernetes' `deny`, `audit` and `warn`.
5. §4.5 names `required_attributes` as the state's invariant, generated as `<state>_invariant`, and §4.8 states that a transition's name is its trigger.
6. The delivered grouping is drawn as a comment, which declares nothing, rather than as a frame, which in UML declares a composite state.

The text language kept its own keywords until the author decided that this format replaces it (ADR-0116); it survives only as the internal form the checker reads.

### A.4 Metric terms

On 2026-09-26 the author asked that the metric language's terms be verified before any was adopted, and then accepted them (ADR-0118). Each was checked against the product's current documentation that day:

| This format | The model (§6.9) | dbt (MetricFlow) | Cube | Looker (LookML) |
|---|---|---|---|---|
| a metric under the type it reads | `metric`, at the top level | a simple metric under its semantic model; a ratio or derived one at the top level | a measure in its cube | a measure in its view |
| `dimensions` | `by` | dimensions: "the non-aggregatable columns … that describe or categorize data" | dimensions: "attributes related to measures"; a query's `dimensions`, "An array of dimensions" | `dimension` |
| `filter` | `where`, in `from` | `filter`, "WHERE clause equivalent" | a measure's `filters` | a measure's `filters` |
| `time_dimension` | `window on` | `agg_time_dimension` | `timeDimensions`, "grouping and filtering by a time dimension" | a `dimension_group` of `type: time` |
| `day` … `year`, a week from Monday | the same (ADR-0106) | granularities `day` to `year` | the same; "week (starting on Monday)" | timeframes `date` to `year`; "weeks in Looker start on Monday" |
| `avg`, `median`, `percentile` in an expression | the same | `agg: average`, `median`, `percentile` | `type: avg`; no median or percentile type | `type: average`, `median`, `percentile` |
| `flag_when` | `flag` | none | none | none |
| `input_metrics`, in a module's `metrics` | `combine` | a derived metric: `expr` over `input_metrics` | none | none |

Sources: dbt's [latest spec](https://docs.getdbt.com/docs/build/latest-metrics-spec), [metrics overview](https://docs.getdbt.com/docs/build/metrics-overview), [dimensions](https://docs.getdbt.com/docs/build/dimensions) and [simple metrics](https://docs.getdbt.com/docs/build/simple); Cube's [dimensions](https://docs.cube.dev/reference/data-modeling/dimensions), [measures](https://docs.cube.dev/reference/data-modeling/measures) and [query format](https://docs.cube.dev/reference/core-data-apis/rest-api/query-format); Looker's [measure types](https://docs.cloud.google.com/looker/docs/reference/param-measure-types) and [dimension groups](https://docs.cloud.google.com/looker/docs/reference/param-field-dimension-group). dbt's week start day was not checked. *Retracted 2026-09-26: the Cube cell first quoted a query's "dimensions to group by", wording a summarising fetch produced and the page does not contain; it was invented. Every other quote in this table was then checked against the pages' raw text.*

## Appendix B. Coverage of the declaration model

The declaration model is defined in `declaration-syntax.md`; this table says, for each of its parts, whether this format can write it yet (ADR-0116). No construct is marked *not yet* since 2026-09-26; were one added to the model, a flow that needs it could not be written until the construct had a form, each added with its section here, its schema, its conversion, an example and planted mistakes that prove its checks.

| Part of the model | `declaration-syntax.md` | This format |
|---|---|---|
| module, imports, categories, enumerations | §1 | written (§4.1) |
| values of several fields, held by attributes and inputs | §3.5 | written (§4.20) |
| sequences and identifiers minted from them | §1, §3.1 | written (§4.12) |
| external evaluators | §1, §6.2 | written (§4.18) |
| a type, its tracking mode and description | §2 | written (§4.2) |
| a type's summary, the members a listing returns | §2 | written (§4.2) |
| abstract types, families and `extends` | §2 | written (§4.14) |
| named machines shared by several types, binders | §2, §4 | written (§4.10) |
| mirror types and external identifiers | §2 | written (§4.15) |
| states, categories and final states | §2.1 | written (§4.5) |
| attributes: type, optional, unique, indexed, personal | §3.1 | written (§4.3) |
| attributes: scoped, compound and partial uniqueness | §3.1 | written (§4.12) |
| attributes: counters and defaults | §3.1, §7 | written (§4.17) |
| references, including an assignee | §3.2, §6.10 | written (§4.3) |
| parts, composition, inverse ends and cascades | §3.2, §3.3 | written (§4.3) |
| invariants over one object | §3.4 | written (§4.6, §4.5) |
| invariants over relationships and type-scans | §3.4 | written, in the expression language (§4.6, §5) |
| transitions: initial, external and internal | §4, §4.2 | written (§4.8) |
| transition markings: `only via` | §4.2 | written (§4.8) |
| transitions of kind `assert` and `erase` | §4.2 | written (§4.13) |
| transition markings: proposable | §4.2 | written (§4.8), with backdating |
| transition markings: taken by | §4.2 | written (§4.8), sugar for a record and an invariant (ADR-0176) |
| inputs that write an attribute of the same name | §5.1 | written (§4.8) |
| inputs that write nothing, or another name | §5.1 | written (§4.8) |
| guards, and their enforcement | §5.1 | written (§4.8) |
| eager and deferred evaluation of guards | §5.1 | withdrawn (ADR-0133): a guard that asks an evaluator is consulted when its transition is requested |
| effect steps: assign, clear | §5.2 | written (§4.8) |
| effect steps: create, call, for, add, remove | §5.2 | written (§4.8) |
| effect step: supersede | §5.2, §6.1 | written (§4.19) |
| derivations | §2 | written (§4.11) |
| assertions and admissions | §6.3 | written (§4.13) |
| erasure and correction | §6.4 | written (§4.13) |
| deletion guards | §6.5 | written (§4.13) |
| migrations: removed and renamed members, backfill | §6.6 | written (§4.16) |
| `this_event` and extension | §6.7 | written (§5; extension is `extends`, §4.14) |
| observations | §6.8 | written (§4.4) |
| labels | §6.8 | written (§4.9): applied by request, read as a metric's source |
| metrics: median time in a state, transition counts | §6.9 | written (§4.9) |
| metrics: the metric language, sources, dimensions, filters and flags | §6.9 | written (§4.9) |
| metrics: combined metrics, `combine` | §6.9 | written (§4.9) |
| standard metrics | §6.11 | provided for every type, with nothing to write |
| quantity tracking and its counters | §7 | written (§4.17) |
| expressions | §8 | written: the same language (§5) |
