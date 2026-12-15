# API reference

Every operation of the engine's service: what it takes and what it answers. [Build an application](integrate.md) shows how to use them; [Errors and refusals](errors.md) lists every refusal and fault.

## Basics

- Every operation is `POST /v1/<operation>`, with a JSON object as its body and `Content-Type: application/json`. A body is at most 2 MiB.
- **No text holds U+0000**, and **a name is at most 1 KiB**: an actor's id or principal, a type, a transition, an object's id or a legacy key; an idempotency key is at most 256 bytes (below). Either is refused `400`, since a store on PostgreSQL can hold neither; an input's or an attribute's value holding U+0000 is refused `invalid_input` instead.
- An answer is `200` with the operation's result. **A refusal is also `200`**: a verdict whose `kind` names it.
- A fault is a `4xx` or `5xx` whose body is `{"fault": "<reason>", "code": "<code>"}`. Branch on `code`; the reason is text for people and may change.
- **Unknown keys are refused** `400`, and so is **a key named twice** in one object. `null` is the same as leaving a key out.
- A flag such as `dry_run` is `true` or `false`, never a string; an id, a filter or a cursor is a string; `expected_version` is an integer.
- **An object's id is opaque**: keep it whole and never read meaning from it. A deployment mints a UUIDv7, `0192f1c4-7b2e-7a3d-9c41-5e8f2a6b0d17`; a sandbox numbers by type, `claim-7`, so examples read alike on every run; a store upgraded keeps the ids it holds, whichever form, and mints UUIDv7s after (ADR-0226).
- An object that does not exist reads as `null` from `get`, `history` and `availability`; a request naming it is refused `not_found`.
- `GET /health` and `GET /metrics` serve operators ([Operate](operate.md)). A sandbox also serves `POST /sandbox/<control>` ([below](#sandbox-controls)).

**What `/v1` promises**, from release 1.0.0; a release before it, 0.x, may change `/v1`, each change in the changelog (ADR-0214). Within `/v1` a release only adds: an operation, an optional request key, an answer field, a verdict `kind`, an `invalid_input` reason, a refusal or finding code. It never removes or renames one, changes a field's type or meaning, makes an optional key required, changes a default (such as a page's 100), or changes an operation's status codes. `/health`'s fields, the evaluator call and its answer, and the sandbox's controls are held to the same rule, and a service flag is renamed or removed only in a major release. A change that needs more is `/v2`, served beside `/v1`. [`wire-v1.json`](wire-v1.json) lists the keys each operation takes, and a test of the service holds it to that list.

## The actor

An operation that acts or reads as someone takes `"actor": {"id": "<who>"}`: the actor's identity (an `Employee`'s `user_id`, say) or its object's id. The store's first actor is `operator`. A request made for someone else names them as `principal`, in the actor (`"actor": {"id": …, "principal": …}`) or as the request's own key; the two must agree. The principal is checked as the actor is, and recorded.

An actor the store does not know is refused `unsatisfied`, clause `actor_known`. An actor or principal whose object is in a final state, or in a state that declares `acts: false`, is refused `actor_active`. Both have remedy `dependent`.

## Values

A value is JSON's own where JSON keeps it exactly, and otherwise a string in the flow's notation. No value carries its type: read it from `declaration`.

| Type | On the wire | Example |
|---|---|---|
| absent | `null` | |
| `bool` | a boolean | `true` |
| `int` | a number within ±(2⁵³ − 1); a string of digits beyond | `3` |
| `string` | a string of at most 64 KiB in UTF-8, past which it is `out_of_range`; never U+0000 | `"Taxis"` |
| `identity` | a string, as above, that is not empty, has no whitespace at its ends and none but a space within, holds no character that shows nothing (a control or format character, a variation selector, a combining grapheme joiner, a Hangul filler, a tag, a line or paragraph separator, a blank braille pattern, U+17B4 or U+17B5), no private-use character and no noncharacter, and is not shaped as an object id of the store's types, in any case of its letters (`Staff-2` as `staff-2`); else `malformed`. It names one actor across every actor type, compared ignoring the case of its ASCII letters, a letter outside ASCII as written: a second holder is refused `identity_taken`, and a request naming the identity in another ASCII case is that actor's, recorded under the identity it holds. | `"u10442"` |
| `decimal(p,s)` | a string of digits, at most `s` places and `p` digits in all; an input past that is `out_of_range`, an effect's write past it `value_in_range` | `"19.90"` |
| `money(CCY)` | a string: the currency, one space, the amount in at most its minor unit's places | `"USD 19.99"` |
| `timestamp` | RFC 3339 in UTC (`Z` or `+00:00`), to the second or the minute, no fraction of a second | `"2026-10-04T09:30:00Z"` |
| `date` | `YYYY-MM-DD`, the year 0001 to 9999 | `"2026-10-04"` |
| `duration` | a count and a unit: `s`, `min`, `h`, `day(s)`, `week(s)` | `"30 min"`, `"2 days"` |
| enumeration member, state | its name | `"NEW"` |
| reference | the object's id | `"employee-1"` |
| set | an array, no element repeated and none `null`, each of its element's type; an element that is not, `null` among them, is `wrong_type` | `["a-1", "a-2"]` |
| a list of entries | the input a `create`'s `each` takes: an array of at most the step's `limit` objects, each the inputs the step does not name of the transition it creates by, each of its own type, a field left out or `null` not given; `null` or none is the empty list. An array of more is refused `over_limit` whole. An entry at fault is refused `invalid_input`, the list named with the first fault's reason and each fault in `entries`: a field the transition does not take `unknown_input`, one of the wrong type or form, one required and left out `missing`, a reference naming no object `no_such_object`, an entry that is no object `wrong_type` with `input` `null` (ADR-0290) | `[{"product": "product-1", "qty": 2}]` |
| a value of several fields | an object of its fields, each of its own type, an absent one `null`; a key that names no field is `wrong_type`, and a required field left out `malformed` (`flow-format.md` §4.20) | `{"first": "2026-11-02", "last": "2026-11-04", "note": null}` |
| `file` | an object: the content's SHA-256, its size in bytes and its media type, which is read in lower case; a name is refused `wrong_type`, and a media type its `media_types` does not take `wrong_media_type` (`declaration` answers the list) | `{"hash": "sha256:9f86…", "size": 48213, "media_type": "application/pdf"}` |

Dates and times stay within 0001-01-01 to 9999-12-31T23:59:59Z. An effect that would write one past that is refused `value_in_range`, and so is any arithmetic past its type's bound, wherever it is evaluated: a date or a time computed past the calendar, a date moved by part of a day, an integer past 64 bits. A read that meets one, a `get`, a `query` or a `metric`, answers `{"refused": "value_in_range", "reason": …, "object_id": …}`, naming the object and no value; it was answered `null` before 0.3.0 (ADR-0205 decision 2). `availability` and `check` say it as the transition's verdict. A division by zero is unknown, and reads as `null`. A duration you are given back is written in whichever unit reads best (`"15 days"`, `"1431 h"`): parse the count and the unit. An object's id is `<type in lower case>-<number>`.

## Requests

In each table, the keys before a `;` are required and those after it optional; a request missing a required key is answered `400`.

| Operation | Keys | Answers |
|---|---|---|
| `request` | `actor`, `transition`; `type` to create, or `object_id`, with `type` beside it to require the object be of that type (else `not_found`); `inputs`, `expected_version`, `target_version`, `idempotency_key`, `occurred_at`, `propose`, `expires_at`, `principal`, `context` | a verdict |
| `check` | the same | `{"verdict": …, "unevaluated": […]}`: the verdict the request would get, nothing written; `unevaluated` names the conditions whose evaluators it did not ask, whose guards may still refuse the request. A satisfied verdict names no `events`, and a creation's no `object_id`, each listed in its `not_computed`: what the request would be given, another request may be given first. A check on an object names that object |
| `batch` | `actor`, `requests`; `principal`, `idempotency_key`, `reads_personal` | `{"applied": true, "verdicts": […]}`, every request's verdict in order, where all of them applied; `{"applied": false, "refused_at": <index>, "verdict": …}` where one was refused, none of the batch then applied. Each of `requests` is what `request` takes but `actor` and `principal`, which the batch gives all of them, and `idempotency_key`, `propose`, `expires_at`, `target_version` and `reads_personal`; one that creates may take `lid`, a name for what it creates (below). |
| `check_batch` | `actor`, `requests`; `principal`, `reads_personal` | `{"applies": true, "verdicts": […]}` where every request would apply; `{"applies": false, "refused_at": <index>, "verdict": …}` where one would be refused. It runs the batch and rolls it back whole, keeping no event, no number drawn and no attempt row, so it answers as the batch would on the store as it stands. It holds the writer for as long as the batch would. A satisfied verdict names no `events` and no `created`, and a creation's no `object_id`, each listed in its `not_computed`. A request decided by a personal member needs `reads_personal`. Its `requests` are what `batch` takes. |

```json
POST /v1/request
{"actor": {"id": "u10442"}, "type": "Claim", "transition": "draft",
 "inputs": {"claimant": "employee-1", "title": "Taxis"}, "idempotency_key": "draft-1"}

{"kind": "satisfied", "object_id": "claim-4", "version": 1, "events": [5], "created": ["claim-4"], "replayed": false, "flags": []}
```

A satisfied answer names the object requested, or the one a creation made, as `object_id`, and each object the request created as `created`, in the order made, the request's own first where it is a creation. A transition whose effect creates answers its own object's id, so a screen opening what it made opens `created`; a filed proposal's names the proposal.

- `inputs`: the transition's inputs, by name, in the notation above.
- `expected_version`: the version the caller read. If the object has moved on, the request is refused `stale`.
- `idempotency_key`: at most 256 bytes. The same request under the same key, from the same actor, answers its first verdict with `"replayed": true`; a different request under it is a `409 key_reused` fault. An actor, or a principal the request names, that the store does not know or that is in a state it does not act in is refused first, `actor_known` or `actor_active`, as the request without its key is. The key belongs to the actor: another actor's request under it is a request of its own. A different request under the key, one differing in a personal value included, is `key_reused`. Once an erasure has removed what its request sent, every request under the key is `key_reused`, so a key confirms no guess of what was erased (ADR-0205 decision 3); a key release 0.2.0 recorded, whose digest held personal values, is refused so too, where it replayed whatever was sent. An erasure does not reach the key itself: make keys of ids or random values, never of a name or other personal data.
- `target_version`: on a proposal's `approve` only, the version of the proposed object its approver read. An approval finding the object moved since is refused `stale`, so what a person approves is what runs; without it, the approval runs on the object as it stands. On any other request it is a `400`.
- `occurred_at`: when the change happened, if earlier than now, within the transition's `backdating_limit`.
- `propose`: `true` files the request as a `Proposal` instead of taking it, for a transition marked `proposable`. The verdict names the proposal. A person approves it with `{"object_id": "<proposal>", "transition": "approve"}`, which takes the request as the approver. `reject`, and `withdraw` by anyone but its proposer, are held to the kinds the transition's `taken_by` names. The proposal records its `proposer` by identity. A second pending proposal from the same actor, of the same transition on the same object, is refused `unsatisfied` `proposal_pending`, naming the pending one.
- `expires_at`: when a proposal lapses, with `propose` only.
- `context`: at most 16 KiB, the caller's reason, kept with the event. It is kept through an erasure, which removes only values marked `personal`: never put personal data in it.
- `reads_personal`: `true` where the caller may read by a personal value: its refusal by one, a uniqueness or `identity_taken`, then names the object holding it. A read takes it too (Filters and order).

**A batch** (ADR-0228) applies its requests in order, in one transaction, each judged as it would be alone against the state the ones before it left. All of them apply, or none does. Each applied request is recorded as if it had been sent alone. The first request refused ends the batch, and nothing of it is applied. Two things stay, as for any refused request: the numbers its requests drew, and the refused request's row in the attempt log. A batch holds at most 50 requests, or it is answered `400` `over_limit`. It holds no proposal, no request on a `Proposal` or a `DeclarationChange`, and no request with a key of its own: each is answered `400` before any request runs. A request that would ask an evaluator is answered `501`, none of the batch applied, since the writer cannot be left mid-batch; send it alone. Its `idempotency_key` is the batch's, its actor's. A batch that applied, sent again under its key, answers its verdicts again, each with `"replayed": true`. A refused batch records no key, so sent again it is judged again. A different batch, or a request, under the key is a `409 key_reused` fault. An erasure of anything a batch sent leaves its key replaying nothing after.

**Naming what an earlier request creates** (ADR-0238). A request of a batch that creates may give a `lid`, a name of your choosing, unique in the batch. A later request names that object `{"lid": "<name>"}` wherever it would give the object's id: as its `object_id`, as a reference input, or as an element of a set of references. The batch puts the object's id in its place before that request runs, so the request is judged as it would be with the id. Each request is recorded with the id, and a refused request's attempt row keeps the `lid` as sent. A `lid` given twice, a `lid` on a request that creates nothing, and a name no earlier request gives are each answered `400` before any request runs. A request sent alone takes no `lid`. `check_batch` resolves names as `batch` does.

```json
POST /v1/batch
{"actor": {"id": "operator"}, "requests": [
  {"type": "User", "transition": "add", "inputs": {"login": "ana", "name": "Ana"}, "lid": "ana"},
  {"type": "ServiceJob", "transition": "open", "inputs": {"engineer": {"lid": "ana"}}, "lid": "job"},
  {"object_id": {"lid": "job"}, "transition": "start"}]}
```

**Naming what a request's effect creates** (ADR-0242). A request of a batch may give `creates`, names for the objects its effect creates other than its own, as an example's step names them. Give a list where they are of one type, or a mapping from each type to a list, each in the order made, the order its answer's `created` lists them. A part made only through its whole is named so. A later request names each `{"lid": "<name>"}`, as it names a `lid`'s object. A name given twice, by a `lid` or by `creates`, and an empty one are answered `400` before any request runs. A request that created fewer objects than it names, or objects of more than one type where it names them by a list, is answered `400` once it runs, none of the batch applied. A request sent alone takes no `creates`.

```json
POST /v1/batch
{"actor": {"id": "operator"}, "requests": [
  {"object_id": "workitem-7", "transition": "add_subtask", "inputs": {"title": "Check the seals"}, "creates": ["seals"]},
  {"object_id": {"lid": "seals"}, "transition": "assign", "inputs": {"assignee": "user-2"}}]}
```

### Verdicts

A verdict is `{"kind": …, "remedy": …}` with the fields of its kind; a satisfied one has no `remedy`. The kinds, their fields and the five remedies are in [Errors and refusals](errors.md#verdict-kinds).

```json
{"kind": "invalid_input", "remedy": "self_serviceable", "inputs": ["amount", "expense_date"],
 "reasons": {"amount": "wrong_currency", "expense_date": "malformed"}}
```

**`not_computed`.** A field the design names but the engine does not compute yet is listed in the answer's `not_computed` instead of being given a misleading value: today an offer's `consulted` (an offer asks no evaluator) and an event's `taint_version` and `txn`. The reference runner a sandbox runs on lists more of an event's fields. Read a field only where it is not listed.

## Reads

| Operation | Keys | Answers |
|---|---|---|
| `get` | `id`; `actor`, `follow` | the object, or `null`. With `"follow": true`, the object its supersession chain ends at. |
| `history` | `id`; `actor`, `follow`, `newest_first`, `limit`, `cursor` | `{"events": […], "cursor": …, "not_computed": […]}`, a page of the object's events in order, its imported legacy entries first on the first page; or `null`. With `"follow": true`, the events of every object whose chain ends where this one's does. With `"newest_first": true`, the same from the latest down, the legacy entries last, on the page whose `cursor` is `null` (ADR-0243). |
| `events` | `positions`; `actor` | `{"events": […]}`: each position's event, or `null`, in the order asked. At most a page's worth of positions, none twice, and at most 8 MiB of events, past which it is a `400` saying how many fit. |
| `availability` | `actor`, `id`; `inputs` | an offer per transition, or `null`; `{"refused": "invalid_input", "inputs": […], "reasons": {…}}` for an input every transition taking it would refuse |
| `referenced` | `actor`, `hashes` | `{"referenced": […], "refused": …}`: which of the file hashes given the store still holds, anywhere it keeps a value, the log included, in the order given. At most a page's worth, none twice, each `sha256:<64 lowercase hex digits>`. Your blob store deletes the bytes of the rest; an erased person's file is held by nothing once no one else holds it. `refused` is `actor_known` or `actor_active` for an actor it cannot take |
| `query` | `actor`, `type`; `filter`, `params`, `order`, `fields`, `cursor`, `limit` | `{"items": [{"id", "type", "fields"}…], "cursor": …, "refused": …}`; `order` names at most 8 keys and `fields` at most 256, each once |
| `available` | `actor`, `type`, `transition`; `cursor`, `limit` | a page of the objects the transition is available to, with `actor_dependent` |
| `exceptions` | `actor`, `type`; `cursor` | a page of at most 100 of the objects holding an admitted violation of an invariant, in creation order, `{"items": [{"id", "type", "fields"}…], "cursor": …}`, the `cursor` going on from its last where more follow |
| `declaration` | `type`; `actor`, `version` | the type as declared, with its enumerations, `version`, `source_ref`, `source_digest` and `person_dimensions`; a type a version retired lists its erasure alone among its transitions, the one it still takes; an input a `create`'s `rest: inputs` derives is among its transition's `inputs`, marked `derived_from`, and so is a list a `create`'s `each` takes, described by its `entries`, `limit`, `default` and `derived_from` (`library-api.md` §6) |
| `tools` | `actor_kind`; `actor` | `{"tools": [{"name", "description", "request", "input_schema"}…]}`: the tools an actor of that kind is handed, sorted by name ([Agents](agents.md)) |
| `metric` | `actor`, `name`; `bind`, `keep`, `over`, `filter`, `params`, `cursor` | `{"rows": [{"dimensions", "value"}…], "flags": […], "history_complete": …, "refused": …}` |
| `lookup` | `source`, `value`; `actor` | the object an external identifier names, or `null`. `source` is an external system, or `legacy` with `"<Type>:<key>"`. |
| `export` | `actor`, `source`; `cursor`, `limit` | `{"lines": […], "cursor": …, "more": …}`: JSON lines of `log` (the event log), an observation kind, or `<Type>.intervals`, `.attempts`, `.transitions` or `.labels`, with personal values left out: each value personal under the installed version, or under the version that wrote it for the type the object was of then. A row of the log, of an observation kind and of `.intervals` names that type, `declaration_type`, beside its `declaration_version`, and an attempt's `type` is the type it was made on. A row of the log answers `renamed` as an event does, for the names its payload keeps. An `.intervals` row is keyed by `object_id`, `dimension`, `entered_position` and `entered_at`, and a line `{"retracted": true, …}` with that key removes a row a later commit deleted or moved, a correction merging it or a version renaming or retyping its member, before the rows that commit wrote: fold the lines by their key in order, and you hold what the store holds (ADR-0205 decision 9) |
| `diagnostics` | `actor`, `type`, `window` | `{"diagnostics": […]}`: where the flow and its record disagree, each row `{kind, subject, dimensions, measure, names_actor}`. `dimensions` names what the row concerns, part by part, as the standard metrics name each part (ADR-0303), such as `{"transition": "start", "verdict": "unsatisfied", "clause": "small", "remedy": "self_serviceable", "actor_kind": "human"}` for a `top_refusal`. `subject` joins those values for display. |

A metric's `over` and diagnostics' `window` are positive durations, and a metric's `keep` names each dimension once; anything else is a `400`. The built-in attributes that hold JSON, a `DeclarationChange`'s `source`, `report` and `evidence` and a `Proposal`'s `inputs`, are answered as JSON.

### An object

```json
{"id": "claim-4", "type": "Claim", "state": "DRAFT", "version": 2, "declaration_version": 1, "declaration_type": "Claim",
 "created_at": "2026-01-01T00:00:00Z", "created_by_kind": "human", "created_dated": true,
 "attributes": {"number": "EXP-00001", "claimant": "employee-1", "title": "Taxis", "lines": ["claimline-5"],
                "submitted_at": null, "total": "USD 120.00", "over_policy_lines": 0},
 "recorded_from": "2026-01-01T00:00:00Z", "open": true}
```

Every attribute is there, derived ones included. A set holds its members' ids, `[]` when empty.

`declaration_version` is the version its last event was written under, and `declaration_type` the type the object was of under that version. The two differ from `type` and the installed version once a version moves the object's type into another (`moved_types`). Send the pair to `declaration`, `{"type": <declaration_type>, "version": <declaration_version>}`, to read the declaration its values were written under, and what was personal in it (ADR-0244).

### An offer

One per transition, as `availability` answers it:

```json
{"transition": "add_line", "creates": null, "binds": null, "availability": "unavailable",
 "verdict": {"kind": "unavailable", "remedy": "unreachable_from_here", "state": "SUBMITTED"},
 "inputs": {"amount": "money(USD)", "category": "ExpenseCategory", "expense_date": "date", "receipt": "file"},
 "clearable": [], "unevaluated": [], "flags": [], "actor_dependent": false}
```

- `availability` is `available`, `available_with_input` or `unavailable`, with the `verdict` it would meet.
- `inputs` are the input types to build a form from; which are required is in `declaration`. A list a `create`'s `each` takes is typed `entries(<Type>.<transition>)`, its entries' fields read from `declaration` (ADR-0290).
- `clearable` names the inputs a `null` clears: send one as `null` to clear its attribute, and leave it out to keep the value. Any other input sent `null` is not supplied (ADR-0262).
- `flags` are the warnings taking it would raise; `unevaluated`, the evaluators it would ask.
- **`inputs`** gives the offers the inputs you already know, by name, written as a request writes them, such as the person asking. A guard reading only inputs given, and the object, is decided by them, naming the inputs it reads in its refusal, and an offer given every input it requires is `available`. A value one transition would refuse is not given to it, and one no transition takes is passed over; a value every transition taking it would refuse refuses the read, naming each input with its [reason](errors.md#input-reasons). A check only the request makes keeps an offer `available_with_input` where it reads an input given: a part moved into a finished whole, a personal input on an erased object, a successor, a correction, an assertion's `to` and a list past its limit (ADR-0296).
- A transition taking no input, or given every input it requires, and asking no evaluator is decided for the actor asking: the request is simulated with the inputs given, as `check` would, so an agent sees an approval marked `taken_by: [human]` as `unavailable` with the refusal it would meet. **`actor_dependent: true`** marks one awaiting inputs that may still be refused for who takes it: give them in `inputs`, `check` it, or let the request answer.
- **A creation of another type** that takes the object is offered where its transition marks the input `offered_on` (ADR-0240): `"creates": "<Type>"` names the type it creates and `"binds": "<input>"` the input that takes this object, so it is requested as `{"actor": …, "type": "<Type>", "transition": "<name>", "inputs": {"<input>": "<this object's id>", …}}`. It is decided by the creation's own guards that read no input but that one and those given, the rest waiting, and its `inputs` leave that one out; a value given for that input is passed over. An offer of the object's own transition has `"creates": null` and `"binds": null`.
- Every object offers the built-in `record`, `"creates": "label"`, `"binds": "subject"`: a label anyone may put on any object, which metrics read. It is a request of the type `label`, its object named by the input `subject`: `{"actor": …, "type": "label", "transition": "record", "inputs": {"subject": "claim-7", "name": "checked"}}`, with an optional `note` and an optional `corrects`, naming an earlier label it corrects.

### An event

As `history`, `events` and `pull` answer it:

```json
{"position": 3, "object_id": "transfer-2", "transition": "settle", "from_state": "SENT", "to_state": "SETTLED",
 "changes_state": true, "actor_id": "operator", "actor_kind": "human", "principal": null, "declaration_version": 1,
 "declaration_type": "Transfer", "recorded_at": "2026-10-10T09:31:02Z", "occurred_at": "2026-10-10T09:31:02Z", "imported": false,
 "payload": {"inputs": {}, "wrote": {"settled_at": "2026-10-10T09:31:02Z"}}, "cause": null, "context": null,
 "reads": {"objects": {}, "scans": {}, "now": "2026-10-10T09:31:02Z"},
 "consulted": {"cleared": {"bank.cleared(T-1)": "satisfied"}}, "as_of": {"cleared": "2026-10-10T09:31:02Z"},
 "flags": [], "retries": 0, "batch": null}
```

`declaration_version` and `declaration_type` name the declaration the event was written under, as an object's do. `payload.inputs` holds what the request sent, and `payload.wrote` each attribute the event changed, with its value after and `null` where it cleared one, so an object's events folded in order give its attributes (ADR-0209); an event that changed none has no `wrote`, nor has one recorded before 2026-10-16. Both are under the names the event's version gave, so where a later version renamed one, `renamed` maps each such name to the installed version's, `{"cover": "cover_note"}`, a chain of renames composed; an event with no name renamed since has none (ADR-0250). An object a `create`'s `each` made records `payload.entry`, the place of its entry in the act's list, counted from 0 (ADR-0290). `reads` holds what its rules read, and `consulted` and `as_of`, by guard, each outside answer or metric value it used and when. `flags` holds each warning its transition raised, in the shape the request's verdict gave it: `{"clause": "was_checked", "remedy": "self_serviceable", "unknown": false, "objects": []}`. A call's or a cascade's warning is on that transition's own event, its clause unqualified; `context` beside it says why the caller went ahead (ADR-0288). An event that raised none has `[]`, as has one recorded by 0.30.0 or earlier, whose warnings are only in the attempt log until it is pruned. The operator's `upgrade` event to the first release after 0.30.0 marks where a store's events begin to name them. `retries` counts the times the request waited out another process's lock on the store. `batch` is the position of the first event of the batch its request came in, `null` for a request sent alone (ADR-0228).

### Pages

`query`, `available`, `history`, `pull` and `export` answer at most `limit` items, from 1 to 1000, **100 unless asked**, with the `cursor` of the next page, `null` on the last; a page of `query`, `history`, `pull` or `export` also ends at 8 MiB, one item at least, with a cursor going on. Send the cursor back, with the same read, until it is `null`. A cursor continues only the read it came from: another `query` or `available` refuses it `malformed_cursor`. A page continues after the last object it gave, in the read's order, so an object created between pages is met once and none twice, unless an object's order key changes between pages. A page of `history` newest first goes on before the last event it gave, so an event recorded after its first page is met only by reading again without a cursor.

`pull` and `export` page through a log that grows, so their cursor is never `null`: `more` is `true` where a page ended at its limit or its 8 MiB, so ask again at once, and `false` where it holds everything there is now, so the cursor you keep reads what is added later. Read `more`, not the page's length: a page ended by its bytes holds fewer than `limit` items while more wait. A page of `export` never ends among the rows that share one cursor, an `.attempts` source's rows of one transaction or an `.intervals` source's rows of one event, so it may pass `limit` by those rows. A metric's read and `exceptions` answer one page.

### Filters and order

A `filter` is a boolean expression of the flow's language over the type's members ([`declaration-syntax.md`](../design/declaration-syntax.md) §8):

- a state or an enumeration member by name: `state == Claim.SUBMITTED`;
- a reference by its id: `claim.id == "claim-4"`;
- money, numbers and text as literals: `amount > USD 100.00`, `claim.number == "EXP-00001"`;
- a time against `now`, for a window that moves with the clock: `submitted_at <= now - 30 days`;
- a **parameter**, `:name`, whose value `params` gives, for a date, an instant, an object's id or any value stated as data: `day >= :from and day <= :to` with `"params": {"from": "2026-11-09", "to": "2026-11-22"}`. Each is read as the member it is compared with is declared, as a request's input of that type is read: a date as `2026-11-09`, an instant in RFC 3339, a reference by the object's id, the state by a state's name, and among a set's elements, `site in {:a, :b}`. The value never passes through the filter's text, so a caller escapes nothing, and an absolute day answers the same whatever the engine's clock says (ADR-0218). A parameter is read where it is compared with a member of the type, or one reference away, or among the elements of a set a member is compared with; `params` naming one the filter does not, a parameter it does not give, one compared with nothing that says how to read it, and a value not of its member's type are each refused `malformed_filter`, naming the parameter and never its value. A metric's filter takes them too (below);
- a set of literals for a list of alternatives, up to 1,000: `number in {"C-1", "C-2"}`.

A filter is refused `malformed_filter`, with a `reason` naming what it did but never a value an object holds, when it: does not parse; compares a member with a literal its type cannot hold (a time with text, a reference with a string, the state with text); is not a boolean or adds text to a number; gives `and`, `or`, `implies` or `not` an operand that is not a boolean, such as `title == "x" and title`; holds a literal past what its type holds; calls an evaluator or a metric; reads the request (`actor`, `inputs`, `this_event`); divides by a zero; nests deeper than 64 levels or has a tree deeper than 128; nests aggregates more than two deep; writes a set of more than 1,000 members; or holds more than 256 terms, a set of literals counting as one and a comparison of a member with a value three, so about 64 such comparisons chained by `or`.

`order` is a key or a list of keys, each ascending unless followed by ` desc`: `created_at`, `entered_at(<tracked member>)`, `state`, or an attribute holding one value. `state` orders by each state's place in its type's declared states, not by name, and over a family only where its types declare the same states in the same order. The object id breaks ties, and an absent value sorts last. Any other key is refused `unknown_order_key`.

A **metric's filter** reads its rows through the metric's item, such as `i.state == Claim.SUBMITTED` for `time_in_state`, and may call the language's functions on them, such as `date(t.occurred_at) >= date(now) - 30 days`. One naming anything else, or calling a function no row can answer, is refused `malformed_filter`, and so is one past a query filter's bounds: more than 256 terms, aggregates nested more than two deep, a set of more than 1,000 members, or a metric called within it (ADR-0205 decision 15). It takes parameters as a query's filter does, each read as the field of the rows it meets is typed ([`declaration-syntax.md`](../design/declaration-syntax.md) §6.9): `t.occurred_at >= :from and t.to_state == :state` over `transitions`, with `"params": {"from": "2026-11-01T00:00:00Z", "state": "PAID"}`, a day's count's `.day` as a date, a span's `.object` or a path through it, `i.object.claimant == :who`, by the object's id. A field with no one type, an override's `.reason`, reads no parameter (ADR-0221).

**A read that selects by a personal value is opted into** with `"reads_personal": true` in its body: a query whose `filter` or `order` reads one, a `lookup` by a personal identifier, `available`, `availability` and `check` where a guard or an invariant deciding the answer reads one, and a metric whose `filter` reads one or whose `bind` names a dimension that names a person. Without it, whoever asks, each is refused `personal`, before anything is evaluated. A personal value is one a flow marks `personal`, a derived value reading one, and, where an actor type marks its identity personal, any value of type `identity`. A query judges each member as the type it belongs to declares it: a bare member as the queried type's, `host.name` as the referenced type's, `g.name` in `count(g in guests where …)` as the guests' type's, so a room's own `name` is not personal because a contact's is; only a member whose type the filter does not tell is judged by its name in any type (ADR-0219). The guards and invariants deciding `available`, `availability` and `check` are judged the same way, and an input they read, `inputs.<name>`, as its own transition declares it (ADR-0220). They are every guard of each transition the request may take, through its calls, creations, cascades and follows (ADR-0292), and every invariant of each type those write or that reaches what they write (ADR-0260). A value the request reads from a personal member decides them too where it reaches what can refuse: an input it is passed, by the guards that read it and by its own checks, a call's target or a `foreach`'s array, an argument computed from it, and a write of it (ADR-0263). It decides nothing only read plainly into an optional input or attribute, not `not_blank`, of one string, integer, boolean, date, timestamp or enumeration member, which takes every such value (ADR-0264). The invariant a text's `not_blank` generates decides none of them where every transition of its type writes the text by an input refused blank (ADR-0259). An invariant `<attribute> is not null` over a stored scalar decides none of them where no transition of its type may write the attribute absent: by a `clear`, by an update's `assign` of anything but an input it always takes, or by a creation's `assign` of anything but an input (ADR-0261). The gateway sets the opt-in where the caller may read by such a value; a request may set it too, so that a refusal by a personal value, a uniqueness or `identity_taken`, names the object holding it, which it otherwise leaves out (ADR-0206). Where an actor type marks its identity personal, a metric's rows name each actor by its object, never its identity.

## Subscriptions

A subscription is an object: `{"actor": …, "type": "Subscription", "transition": "subscribe", "inputs": {"target_type": "Claim"}}`, optionally with `target_family`, `transitions`, `changes_state_only`, `lagging_after` and `dead_after`. `revoke` ends it. It is refused `invalid_input`, the input `not_allowed`, where it would select nothing or its durations make no sense: a `target_type` no type of the installed version has, by its exact name; a transition in `transitions` no type it selects declares; a `lagging_after` or `dead_after` that is not positive; or a `dead_after` before its `lagging_after` (ADR-0205 decision 10).

| Operation | Keys | Answers |
|---|---|---|
| `pull` | `actor`, `subscription`; `cursor`, `limit` | `{"events": […], "settled": "<cursor>", "more": …, "refused": …}` |
| `acknowledge` | `actor`, `subscription`, `cursor` | `{"refused": …}`: everything up to the cursor is handled. `"0"` replays the log from its start; a cursor is a string, as the store hands it out. |

There is no push: a consumer polls `pull` and acknowledges what it has handled.

## Changing the flow, importing, and housekeeping

| Operation | Keys | Answers |
|---|---|---|
| `publish` | `actor`, `change`; `dry_run`, `expected_version` | `{"verdict": …, "report": {…}}`: a `DeclarationChange`'s dry run and impact report (`"dry_run": true`), or its approval at the version read, which installs the new version. An approver of a kind the installed version's `publishing.taken_by` does not name, the operator excepted, is refused `invariant_violated`, `publish_taken_by`, `delegable`. |
| `import_batch` | `actor`, `batch`; `disposition`, `dry_run` | `{"written": …, "findings": […], "refused_types": […], "refusal": …, "created": […]}` |
| `maintain` | `actor`, `task` | `{"moved": …, "refused": …}`. `task` is `{"name": "prune_attempts" \| "prune_idempotency" \| "archive_events", "before": "<timestamp>"}`, or `{"name": "rebuild_indexes"}`, which rebuilds every index once an erasure has been recorded since the last rebuild, `moved` the number rebuilt. |

A **change** is an object: `{"type": "DeclarationChange", "transition": "draft", "inputs": {"source": {"<module>": "<its YAML>", "<module>.examples": "<its examples>", "<file>.yaml": "<a file its examples read>"}, "source_ref": "git:…"}}`, then `submit`, which runs the dry run, then `publish` with `expected_version` to approve it. [`publish-and-import.md`](../design/publish-and-import.md) is the whole procedure.

A **batch** writes objects of `mirror` types, each referencing others by their legacy key:

```json
{"objects": [
   {"type": "PurchaseOrder", "legacy_key": "4300", "state": "OPEN",
    "attributes": {"number": "PO-04300", "supplier": "S-12", "legacy_key": "4300"},
    "created_at": "2025-11-02T08:00:00Z", "created_by_kind": "human",
    "entered": {"state": {"at": "2025-11-03T10:00:00Z", "by": "u20117", "by_kind": "human"}},
    "legacy_intervals": [{"dimension": "state", "value": "DRAFT", "entered_at": "2025-11-02T08:00:00Z",
                          "left_at": "2025-11-03T10:00:00Z", "entered_by": "jo@corp", "entered_by_kind": "human"}],
    "legacy_entries": [{"kind": "note", "occurred_at": "2025-11-02T09:00:00Z", "payload": {"text": "…"},
                        "about": {"customer": "Customer:C-7"}}],
    "silent_spans": [["2025-12-20T00:00:00Z", "2026-01-05T00:00:00Z"]]}],
 "sequences": [{"sequence": "order_number", "last": 4300, "scope": ""}],
 "legacy_kinds": {"note": ["text"]}}
```

`type`, `legacy_key` and `state` are required, and a key a batch, an object, an `entered` time, a legacy entry or interval, a sequence's raise, or a disposition's class does not take is refused `400`, naming it, so a misspelt `atributes` is not read as none; the rest is what the old record can say: when the object was created and by what kind of actor, when it took its current state or value and who changed it (`entered`), its earlier values (`legacy_intervals`), its audit rows (`legacy_entries`, with `legacy_kinds` listing, for each kind, the fields an erasure keeps, so list none that may hold personal data; a kind it does not list keeps nothing), the spans the record is silent over, and each sequence's last number. A batch's `sequences` raise only a sequence a module declares, to a `last` from 0 to 2⁶³ − 3; anything else refuses the batch, which then writes nothing. The **disposition** is a dry run's `findings`, each given a `disposition`: `clean_upstream`, `admit` (an invariant), `exclude` or `drop` (a reference or a field), optionally with `decided_by` and `reason`. A reference to a legacy key neither the batch nor the store has is a finding, `"<Type>.<reference>: names nothing"`, so one dry run lists them all. Each finding's `uncovers` says what excluding it would uncover: `[{"id": "Interview.application: names an excluded object", "type": "Interview", "rule": "application", "count": 2}, …]`, the classes of references naming what it excludes, and theirs in turn, so a chain is decided in one round; a disposition sending it back is taken, and the value left aside.

## Upgrade

| Operation | Keys | Answers |
|---|---|---|
| `upgrade` | `actor`; `dry_run` | the steps from the store's engine release to this one, run, or with `"dry_run": true` run and rolled back |

A service started on a store an earlier release made answers every operation but `upgrade` with `503 engine_mismatch`. The store's operator runs it:

```json
POST /v1/upgrade
{"actor": {"id": "operator"}, "dry_run": true}

{"from": "objectflow-core 0.35.1", "to": "objectflow-core 0.36.0", "dry_run": true, "upgraded": false,
 "steps": [{"release": "objectflow-core 0.36.0", "changes": "sixteen standard metrics window on their time, so a guard reading one over a window decides where 0.35.1 answered not_run, and nothing in the store's own tables: the step records the release alone and re-records no flow (ADR-0305)"}],
 "restored": null}
```

`restored` is the restore the upgrade did, where the store was a backup's marked copy: its margin and each counter's gap, as the start says one (ADR-0207). Another actor is answered `409`. A store already at this release answers `"upgraded": false` with no steps. A store of a release this one does not upgrade from, a later one included, does not start. [Operate](operate.md#upgrading-the-engine) gives the procedure.

## The evaluator endpoint

A deployment posts each evaluator call to the endpoint `--evaluator <name>=<url>` names, with `Authorization: Bearer <token>` where `--evaluator-token` gives one:

```json
{"evaluator": "ledger", "function": "bill_paid", "arguments": ["BILL-0042"]}
```

The arguments come in the order the function declares, in the notation above. Answer `200` with `{"verdict": "satisfied"}` or `{"verdict": "unsatisfied"}`. A check still pending answers `{"verdict": "unanswered"}`. Anything else, including no answer within `--evaluator-timeout`, makes the guard unknown, refused `temporal`, and the service logs why. An `unsatisfied` answer is refused with the condition's own remedy.

## Sandbox controls

A sandbox serves these beside every operation; a deployment serves none of them.

| Control | Keys | Answers |
|---|---|---|
| `/sandbox/load` | `files` (each `name` and `text`, imported modules first), `attempt_retention`, `idempotency_retention`, `unchecked` | `{"loaded": true, "modules": […], "notices": …, "types": […], "evaluators": […], "now": …}`. It checks the flow first, as a publish does but for its examples, and where the checker finds it wrong answers `{"loaded": false, "findings": [{"file", "line", "code", "message"}, …]}` and installs nothing; `"unchecked": true` installs it as written, a flow the checker refuses failing where a request reaches what it names. It empties the store. |
| `/sandbox/reset` | none | `{"now": …}`: every object gone, the flow kept |
| `/sandbox/clock` | `advance` (a duration) or `set` (a timestamp) | `{"now": …}` |
| `/sandbox/evaluators` | `answers`: each `"<evaluator>.<function>"` to `satisfied`, `unsatisfied` or `unanswered` | the answers held |
