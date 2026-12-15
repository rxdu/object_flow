# Changelog

What each release of ObjectFlow's engine changed, for whoever runs it or builds on it. Releases follow semantic versioning (ADR-0180 decision 6), and from 1.0.0 the wire `/v1`, flow format 1 and the store's upgrade are held to ADR-0180's promise; a change that may refuse what an earlier release accepted is listed under its own heading. Each release is tagged `v<version>`, its service built from the tag with a SHA-256 checksum (`.github/workflows/release.yml`), from 0.3.0 on; 0.1.0 and 0.2.0 were never tagged.

## 0.36.0, 2026-12-15

A release before 1.0.0, as 0.35.1 was (ADR-0214), and a minor, since it refuses what 0.35.1 accepted, listed below. It carries ADR-0303, by which a diagnostic names its parts, a wait is measured as time in state is, and the standard metrics are windowed (#141), with D766 and D767; ADR-0304, the flow checker's notice `rule_coverage` (#142); and ADR-0305, with D768. It changes none of the store's own tables. It changes sixteen standard metrics, so a guard reading one over a window decides where 0.35.1 answered `not_run`. Its step from 0.35.1 records the release alone and re-records no flow (ADR-0305).

### Changed, and may refuse what 0.35.1 accepted

- A diagnostic's `top_refusal`, `would_be_refusal` and `top_flag` rows are grouped by transition, and a `top_refusal` row by its verdict too, so one clause refusing two transitions gives two rows. Their `subject` names the transition first: `"start, unsatisfied, small, self_serviceable, human"` where 0.35.1 gave `"small, self_serviceable, human"` (ADR-0303 decision 2, #141).
- `longest_wait` measures a wait as an interval's `.duration` does, as `time_in_state` reads it. The span of a closed or terminal state an object is in now waits for nothing, so such a state has no measure, `null`, and comes last, where 0.35.1 measured it to now (ADR-0303 decision 3, #141).
- Check 19 and check 56 check a guard's standard metric, `metric(<Type>.<name>)` or `metric(<Type>.<name>.<reference>)`, as they check a declared one: a name no standard metric has, an assignment metric over a reference that is no assignee, a dimension the metric lacks, and `over last` on one that counts what is open now. 0.35.1 loaded each, and answered every request of the transition `not run` (D767).

### Added

- The flow checker's notice `rule_coverage` names each deny guard, warn guard and invariant of a module that no example in its examples file expects to act, one notice for each, since an example that never sees a rule act proves nothing of it. It refuses nothing (ADR-0304, #142).
- Each diagnostic has `dimensions`, what it concerns part by part, named as the standard metrics name each part: `transition`, `state`, `label`, `assignee`, `verdict`, `clause`, `remedy`, `actor_kind` (ADR-0303 decision 1, #141).
- Every standard metric whose rows carry a time declares `window on` it, so a reader's `over` and a guard's `over last` take the rows of a window ending now, as `refusals` over the last 30 days. `work_in_progress`, `oldest_open`, `open_work`, `handoffs_by_object` and `returns_by_object` count what is open now and still declare none (ADR-0303 decision 4, #141).

### Fixed

- A metric's filter calls the language's functions on its rows, as `date(t.occurred_at) >= date(now) - 30 days`, where both engines refused every call `malformed_filter`. A function no row answers is refused `malformed_filter` as a row meets it, and the reference runner now refuses so where it answered `501` (D766).
- The store's fingerprint, which a test holds to the registry of releases, digests each standard metric's definition beside its name. A release changing one now names the change in its upgrade step, and 0.35.0's step names its four (D768, ADR-0305).

## 0.35.1, 2026-12-14

A release before 1.0.0, as 0.35.0 was (ADR-0214), and a patch. It moves the service's TLS from *ring* to aws-lc-rs, with rustls 0.23.49 and ureq 3.6.0 (ADR-0302). It refuses nothing 0.35.0 accepted. It changes neither the store's own tables nor its built-ins, so its step from 0.35.0 records the release alone.

### Changed

- The service's TLS, to a PostgreSQL store and to an evaluator's `https://` endpoint, runs on aws-lc-rs in place of *ring*, which rustls 0.23.48 deprecated (ADR-0302). Each connection offers the hybrid post-quantum key exchange X25519MLKEM768 first, and a server without it negotiates a classical group as before. Certificates are verified as before, against the machine's trust store. The service's binary is about 2.2 MB larger.
- An evaluator's calls go through ureq 3.6.0, whose changelog says it holds a connection to its deadline during a proxy's `CONNECT` and while falling back from one address to the next (#132).

## 0.35.0, 2026-12-11

A release before 1.0.0, as 0.34.0 was (ADR-0214), and a minor, since it refuses what 0.34.0 accepted, listed below. It carries ADR-0299, which answered the third cold reading's open questions (D516), with the defects found answering them (D713 to D744); ADR-0301, by which a part's or a follower's refusal names that object (D737, D752); the two YAML loaders reading alike (D710 to D712); what an erasure and a publish's redaction leave of a person's value, and which rules an erasure admits (D745 to D751, D753 to D757, D759, D760, D765); and what a publish makes of an attribute or a set a version adds or drops (D758, D761 to D763). It changes neither the store's own tables nor its built-ins, so its step from 0.34.0 records the release alone.

*Corrected 2026-12-15: this release changed four standard metrics, which gained a `version` dimension (D719), so its built-ins did change. Its step re-records no flow (D768, ADR-0305).*

### Changed, and may refuse what 0.34.0 accepted

- An erasure admits only a rule it breaks, one that holds with what it took put back, every other write of the request standing. A rule its own effect breaks is refused, where the core and the runner admitted one that named an erased attribute or a reference to the erased object, whatever broke it (D765).
- Check 61 refuses a metric guard's argument that reads a value an earlier outcome of the same request writes in each of its forms: an input a call, a creation or a cascade binds so, at any depth, and a member of a reference's object such an outcome writes, where both checkers found only an input a creation bound from the caller's own member. It no longer refuses an evaluator's argument, which the request resolves as it attempts it (D731).
- Check 10 refuses a personal value a loop writes to an attribute that is not personal, or passes to a call or a creation that does: an expression reading a loop's item carries what the loop's array holds, where both checkers read the item as carrying nothing (D756).
- A standing admission covers its invariant only while a publish leaves the invariant unchanged, its expression compared parsed: a version changing it discharges the admission and holds the violation a decision again, which an `admit` resolves, where the admission covered any invariant of its name (D740).
- A part a cascade drives, or a follower a follow drives, that refuses gives `call_refused`, its `step` `cascade <attribute>.<transition>` or `follow <Type>.<reference>.<transition>`, its `object_id` the part or the follower and its `verdict` that object's own, as a refused call does, where the request gave that verdict and named no object. An example expecting a part's or a follower's guard as `unsatisfied` is refused at step 3 and expects `call_refused` instead (D737, ADR-0301).
- An effect may not bind a name, by a `create`'s `result` or a loop's `item`, while an earlier binding of it is in scope: the core took the later binding, so `supersede: n` named the second object (D738).
- A mirror may not declare a superseding state, since the import names no successor and would leave its objects superseded by nothing (D736).
- An example's expected `values` may not name `id`, which is opaque: an example names an object by its alias (D734).
- A metric dimension reading an actor's `.id`, or an actor's identity past a transition's, a span's or an attempt's `.object`, a label's `.subject`, a span's `.value`, what a member held or a many-valued reference, is marked as naming an actor, so binding it is refused `personal` without `reads_personal` (D721).
- Every two types a supersession joins into one group that each declare an erasure must take the same inputs, however a chain or a family joins them, where both checkers compared only a type with its direct successor (D725).
- A minted identifier's scope, and each value its format reads, must be a required input of every initial transition or have a default, since the identifier is minted before the creation's effect. A module whose effect alone assigns one, which both checkers accepted and whose creation then failed to mint, is refused at step 3 (D727).
- A metric over an observation kind, spans, transitions, labels or attempts that reads a personal value through its row's object, as `r.subject.engineer.name` where a user's name is personal, is refused at step 3, as a metric over objects already was, and so is one reading a personal value through what a member held, `t.held(engineer).name`, or a span's `.value` of a personal tracked member (D730).
- A read binding a dimension of a combined metric that names a person, as `engineer` on a metric combining `Job.passes`, is refused `personal` without `reads_personal`, as binding it on the input is, and so is such a binding on any metric however its name is written, bare or spaced, as `passes` or `Job . passes`. 0.34.0 answered each with that person's figure (D713).
- A tab is refused outside a quoted scalar, a block scalar's content and a comment, as the flow checker refuses it, at its line and in its words: after a key's colon, between an inline collection's entries, in or ending a plain value, before a comment, alone on a line, and on a block scalar's header. A module holding one loaded in the core where the flow checker refused it, and saphyr-parser 0.4.1 loads more such tabs than 0.3.4 did (D710).
- A tag is refused, as `!!str 1`, `!!map` or `!note`, at its line: a value is read as it is written. The core read a tagged value as if it had none, where the flow checker read it by its tag, so `!!str 1` was the number 1 to one and the text `1` to the other (D712).
- A quoted value written over several lines is refused unless each line it continues onto is indented with spaces past the key or `-` of the block collection holding it, as YAML 1.2 requires. The core loaded one whose lines reached its sequence entry's `-`, as `- "b` above a line beginning at the `-`'s column, or, inside an inline list or mapping, its key's column (D711).

### Fixed

- An erasure clearing a copy of the erased person's value that another object's attribute holds drops it from the lookup index too, where `lookup` still found the other object by it (D741).
- An erasure reaches a proposal on another object whose call passes an input into the erased object's personal attributes: the proposal loses that input, and is invalidated if pending, where only proposals on the erased object were read. Only the proposals of transitions whose effect can so pass one are read, each by the versions from the one it was filed under to the one that decided it, and the call's target decides, so another person's proposals are left as they are (D715, D745, D746).
- The adversarial harness checks its row 4, a part alive under a whole in a final state, but one its end lets survive and one the import wrote so until a request writes the whole or the part; its text said it checked every row, and it checked no such pair (D742).
- A publish newly marking an attribute or an input personal redacts, on objects already erased, what an erasure under the new marking would: an input it newly marks in the objects' own events, a list's newly personal fields, and the copies their callers' events passed in and the events they caused took, each other object it reaches recording a `redact` event and a copy an attribute of it marks personal cleared, where it cleared the attribute in the objects' own events alone (D735, D741).
- An erasure, a publish redacting what it newly marks personal and an export find a value under the name an earlier version gave its attribute, where a version since moved its object to another type and that or a later one renamed the attribute, and the publish where an earlier version renamed it. Each left the value in the log, and the export gave it, where no version marked the attribute personal until after the move or the rename (D747, D749).
- An erasure, and a publish completing one, clears the copy of the person's value another object holds where a version since moved that object and renamed the attribute, and redacts it in the event of a migration that carried it under another name (D750).
- An erasure takes out of a set another object holds only the elements the erased person's own events gave it, where it emptied the set of every person's elements, or left theirs in it (D755).
- An erasure clears a copy another object holds of the person's value wherever the store keeps it: in the index of who held what, written over since or not; in a column or a set's table a version kept once it dropped the attribute or changed its type; and in a correction's record of what it replaced. It also follows a value whose attribute the erased object's own type has since dropped. Each was left (D753, D754, D757).
- A list input a loop writes to a personal attribute, an element at a time, is personal, as one written whole is: an erasure redacts it and follows it, and an export and an attempt leave it out (D756).
- A publish may move a type whose set an earlier version dropped or whose element type one changed, where it failed with an internal error (D758).
- An erasure admits each rule it leaves broken however the rule reads what it erased: through a derived attribute, `this`, a set's members, a query of the type, two references, or a copy on another object or that copy's interval. The core admitted only a rule naming the attribute, here or one reference away, and refused the erasure for any other (D759).
- A publish completing an erasure admits each rule its redaction leaves broken, of any object, as the erasure would have, where it admitted only the erased object's rules naming the attribute, and another object's next write was refused for the rule it left broken (D760).
- An attribute a version adds under a name an earlier version dropped starts absent, the old attribute's column, set table and intervals set aside under `<name>__v<n>`, where each object took the old value back, unjudged by the publish, read as the new type, or refused by PostgreSQL (D761).
- A set or a counter a version adds, or gives another type, is empty or zero when the publish judges its rules, as every row then holds it. An approval writing such an object, and an import of a type with a counter, failed with an internal error, and both checkers asked a backfill for a new counter (D762).
- A member a publish tracks again, after an earlier version stopped tracking it, opens its current interval for every object, as one newly tracked does, where an object holding an earlier interval of it got none (D763).
- An example may expect `call_refused` with the clause `<Type>.<reference>_followed`, where a call takes a transition a live follower no clause selects follows; both checkers refused it (D752).
- The reference runner's publish clears the copies other objects hold of what it newly marks personal on an erased object, as the core's does, and its erasure follows a value no longer marked personal into them (D751).
- A publish reports an `admit` no object's violation needs as the notice `admit_unused:<Type>.<invariant>`, but one the installed version's migration holds unchanged, as the declaration syntax promised; nothing reported it (D739).
- The reference runner's refresh records on its event what the object held before it, so its transition row's `.held` reads it, as the core's does, where it read every member absent (D744).
- The reference runner reads a transition's `.completes` under the installed version on each read, as the core does, where it kept what the version recording the event said, so a version recategorising a state changed the core's throughput and not the runner's (D743).
- A backdated correction whose listed attribute an input writes relabels its interval, as one whose effect writes it does, where `occurred_within` refused it for preceding the interval it relabels (D732).
- A correction back to the value a legacy interval holds relabels the current interval and leaves the legacy one as imported, where it merged into it, reopening the imported interval (D733).
- The reference runner counts an erasure as an override where it records an admission, on whatever object, and not where an admission already stands, as the core does (D724).
- An assertion admitting `<Base>.<invariant>` admits the invariant on every type extending the base, as a migration's `admit` does; it admitted nothing, though the checker passed the `may_admit` that named it (D726).
- A metric page orders states of two types, or members of two enumerations, at one place in their declarations by the type's or the enumeration's name, where it kept the order it read them in (D729).
- The reference runner names the loop and the bound of a loop's or a cascade's over-limit refusal, as the core does (D728).
- A clearable input given null on an erased object's personal attribute clears it, as a `clear` step does, where `not_erased` refused it (D723).
- An example calling an evaluator function its chain stubs no answer for fails, as the flow format says, where the core reported it not run; a publish whose examples hold one is refused (D722).
- A metric's dimension may follow two references whatever it reads at their end: both checkers counted the member read last, and an observation's or a label's `.subject`, as hops, so `r.subject.engineer.login`, one hop, was refused as three (D720).
- The standard `transition_counts`, `refusals`, `flags_raised` and `refusal_rate` have the `version` dimension the standard metrics' table gives them, so a default read keeps it and `refusal_rate` is read by version, which 0.34.0 refused `unknown_dimension` (D719).
- The printed `Proposal` declaration names `propose`, the transition its creation's event records, and its `invalidate`, like `DeclarationChange`'s `supersede`, says that only the engine takes it (D718).
- `get` reports a proposal past its expiry in the state `expired`, and `availability` no longer offers its `approve`, which the approval refuses; its `reject` and `withdraw` stay offered (D717).
- A backfill, and a clear's condition, may read the members every object has, `id`, `open`, `created_at`, `created_by_kind`, `recorded_from` and `declaration_version`, as the flow format says; both checkers refused all but `state`. A backfill's `declaration_version` is the object's own before the publish, where the core read the version being published (D716).
- A refresh of an erased object no longer writes the personal values the erasure removed back into the store: the batch's in the import event's inputs, and a personal tracked member's intermediate values in its intervals (D714).
- The core's YAML loader reads three forms as the flow checker does, with saphyr-parser 0.4.1 (#118). A finding on a block scalar's value names its key's line, where it named the scalar's first line of text. A block scalar with neither `+` nor `-` after its `|` or `>`, whose text ends in a line of indentation alone, holds one line break at its end, where it held two. A plain value in an inline list may end in `-`, as `[x -]`, which was refused.
- The flow checker refuses what the core's loader refused and it read, at the core's line and in its words: a comment no space separates from what comes before it, as `"x"#c`; an anchor or an alias; and a quoted value whose next line reaches its key's column, as `a: "b` above a line beginning at column 0 (D711).

## 0.34.0, 2026-12-08

A release before 1.0.0, as 0.33.1 was (ADR-0214), and a minor, since `availability` takes a new key, `inputs` (issue #124, ADR-0296 decision 7; ADR-0180 decision 6). It also lets a follow clause select its followers by a condition (issue #123, ADR-0295), and an applied example state the state its request moves its object on to (issue #125, D708). It refuses one thing 0.33.1 accepted, listed below: a cascade's or a follow's `inputs` reading a name its type does not declare (D709). It changes neither the store's own tables nor its built-ins, so its step from 0.33.1 records the release alone. It raises `serde_json` past two advisories (*Security*).

### Added

- A follow clause may declare `where`, an expression over the follower, so followers of one transition react by their state or a condition: each clause drives only the followers its `where` holds for, read once as the clause starts. A live follower none of a reference's clauses selects refuses the request `unsatisfied`, with the generated clause `<Type>.<reference>_followed`, its remedy `dependent`, naming the follower, so no follower is left silently referring to an object that moved on. A clause with no `where` drives every live follower, as before (issue #123, ADR-0295).
- `availability` takes optional `inputs`, the inputs a client already knows, by name, such as the person asking, so an act its guard refuses for that person is offered `unavailable` instead of `available_with_input`. Each offer, of the object's own transitions and of each creation offered on it alike, decides the guards reading only the inputs given, naming them in its refusal, and is `available` once every input it requires is given, simulated for who asks where `actor_dependent`. A value one transition would refuse is not given to it, one no transition takes is passed over, and one every transition taking it would refuse refuses the read `{"refused": "invalid_input", …}`. A check only the request makes, such as `whole_open`, keeps an offer `available_with_input` where it reads an input given (issue #124, ADR-0296).

### Changed, and may refuse what 0.33.1 accepted

- A cascade's and a follow's `inputs` are read for the names they read, a cascade's over the whole and a follow's over the follower, as the type's other expressions are. A module whose clause reads a name its type does not declare, as `inputs: { why: nosuch.label }`, is refused at step 3, where both checkers loaded it (D709).

### Fixed

- An applied example may state the state its object reaches through a transition its request reaches, by a call, a creation, a cascade or a follow, such as a follower's own transition calling back the object it follows. The checks allowed only the states the transition itself leaves its object in, while the run moved the object on, so no state the example could state was accepted by both. A state no transition the request reaches leaves the object in is still refused (issue #125, D708).

### Security

- JSON parsing is updated past two advisories published on 2026-12-06: `serde_json` 1.0.157 (RUSTSEC-2026-0649, a `RawValue` read from a map that skipped JSON's validation, and RUSTSEC-2026-0650, a value nested under serde_json's private `RawValue` key past its depth limit, which could overflow the stack). The service reads a request's body with its own reader, which takes that key as any other: 0.33.1 answered the advisory's payload in a request's body and did not abort (checked on `/v1/request` and `/v1/get`). 0.33.1's binary carries the earlier `serde_json`. `pin-project-lite` is raised to 0.2.19 as well, 0.2.17 having been yanked.

## 0.33.1, 2026-11-26

A release before 1.0.0, as 0.33.0 was (ADR-0214), and a patch. It fixes the checks of a type moved to another module under a new name, which noted it gone from the module it left (issue #117, D707). It refuses nothing 0.33.0 accepted. It changes neither the store's own tables nor its built-ins, so its step from 0.33.0 records the release alone.

### Fixed

- A type moved to another module under a new name, the move declared in the `moved_types` of the module that declares its target, was noted `migration`, gone from the module it left, though the version moves it. It is now noted only where no module checked declares it or moves it (issue #117, D707).

## 0.33.0, 2026-11-26

A release before 1.0.0, as 0.32.2 was (ADR-0214), and a minor, since a refusal of an entry's creation now names the entry's fields its rule reads, where 0.32.2 named none (issue #115, ADR-0294; ADR-0180 decision 6). It also brings a dry run back below 0.30.0's time, which 0.32.0 had made grow with the library for every request (issue #116, D706). It refuses nothing 0.32.2 accepted. It changes neither the store's own tables nor its built-ins, so its step from 0.32.2 records the release alone.

### Changed

- A creation an `each` made for an entry, refused by a guard of the transition it creates by, now names in its `call_refused`'s `verdict.inputs` each field of the entry that guard reads, so a form marks the field in that entry. It never names an input the step gives. 0.32.2 named none there (issue #115, ADR-0294).

### Performance

- Each request judged afresh which names the library marks personal, and from 0.32.0 each judgment read every type for each composite part. A dry run on a library of 61 types with composite parts took 10.0 s of CPU at 0.32.2, against 4.6 s at 0.30.0. A library now judges them once, and the same dry run takes 3.6 s (issue #116, D706).

## 0.32.2, 2026-11-25

A release before 1.0.0, as 0.32.1 was (ADR-0214), and a patch. It fixes a keyed retry by an actor that no longer acts, the order an object's uniqueness failures are named in, two faults of the Flow Studio, and the checks of a type moved to another module under its own name (issue #114, D701 to D705). It refuses two things 0.32.1 accepted, each listed below: a keyed retry by an actor or a principal that no longer acts, and a version dropping a moved type's state with no mapping. It changes neither the store's own tables nor its built-ins, so its step from 0.32.1 records the release alone.

### Changed, and may refuse what 0.32.1 accepted

- A retry under an idempotency key, of a request or a batch, whose actor or named principal is now in a state it does not act in is refused `actor_active`, as the request without its key is; 0.32.1 answered it the first verdict again. A retry naming a principal the store does not know is refused `actor_known`, where 0.32.1 answered it as a reused key (D702).
- A type or an enumeration a module declares that another module declared in the version before, moved under its own name, is checked against what it was there, as one changed in place is. A state it drops with no mapping is refused, and an attribute whose type changed, a member gone or a rule rewritten is noticed. 0.32.1 compared it with nothing (D705).

### Fixed

- A type moved to another module under its own name was noted `migration`, gone from the module it left, though a module of the version declares it. It is now noted only where no module checked declares it, so a module checked alone with `--previous` still notes it (issue #114, D705).
- An object breaking an external identifier's uniqueness and a declared uniqueness was refused naming the identifier's `<attribute>_unique` after every declared one, whatever the order the type declares them in. The failures now come by attribute in declaration order, as `DESIGN.md` §5.5 says, and the refusal's remedy is the first named one's (D703).
- The Flow Studio's sandbox on the reference runner refused a set of references given as a request's input, reading each id as a set, where the core took it (D704).
- The Flow Studio's page named an input refused for its media type "undefined", since it lacked the reason `wrong_media_type` that both of its backends answer (D701).

## 0.32.1, 2026-11-23

A release before 1.0.0, as 0.32.0 was (ADR-0214), and a patch, fixing two ways a filter or an expression aborted the service (D699, D700). It refuses an expression chaining more than 63 `implies`, which 0.32.0 parsed against `flow-format.md` §5. A store whose recorded flow version holds such a chain does not load with 0.32.1's loader, so its upgrade is refused, naming that version, and the store stays at its release (the audit's durability U4). It changes neither the store's own tables nor its built-ins, so its step from 0.32.0 records the release alone.

### Fixed

- A long chain of `implies` in a query's filter, or in a module's expression, exhausted the parser's stack and aborted the service, where a chain of 20,000 was enough. `flow-format.md` §5 counts each `implies` as a level of the 64 an expression may nest, but neither the core's parser nor the reference parser counted one. Each `implies` now nests a level, as `not` does. A chain of more than 63 `implies` is refused, `malformed_filter` for a filter and a `syntax` finding for a module, where one of up to 127 parsed before (D699).
- A filter or an expression whose tree passes the 128 levels it may hold, such as a chain of 200,000 `or`s, aborted the service when the refused tree was freed. The parser now builds no tree past the bound. Such an expression is refused with the same message as before, and a syntax fault after it is still the one named (D700).

## 0.32.0, 2026-11-22

A release before 1.0.0, as 0.31.0 was (ADR-0214), with a `create` making one object for each entry of a list its act is given (issue #102, ADR-0290, ADR-0291), `query` ordering by its objects' state (issue #101, ADR-0289), and an object following a transition of the object it refers to (issue #103, ADR-0292, ADR-0293). It fixes three gaps a cascade had before it, each found with the follow: an erasure, an attempt row and a refusal's read set each missed what a cascade's parts were passed or read. It refuses nothing 0.31.0 accepted. It changes neither the store's own tables nor its built-ins, so its step from 0.31.0 records the release alone.

### Added

- A `create` may take `each: <name>` with a required `limit`, and creates one object for each entry of the act's input `<name>`, a list, in the order given (issue #102, ADR-0290, ADR-0291). The step derives the list, as `rest: inputs` derives inputs: each entry holds the target's inputs the step does not name, each as the target declares it, and the inputs the step names are the same for every entry. The list is never optional, `[]` when left out, and more entries than the limit are refused `over_limit`, its `loop` `each <name>`, before any rule runs. On the wire the list is an array of objects; an entry at fault is refused `invalid_input`, `inputs` naming the list and the new `entries` giving each fault as `{entry, input, reason}`, and a creation refused for an entry is `call_refused` with the new `entry`, counted from 0. The request is all or nothing. Each created object's event records `payload.entry`, by which an erasure redacts a personal field inside the entry in the act's event, as it would a personal input, under the version the event was written under or the installed one; an export leaves such a field out. An entry is read so only where the event's own version took the name as a list; a value another version reads otherwise is judged whole, and redacted whole where unclear. `declaration` describes the list by `entries`, `limit`, `default` and `derived_from`, an offer types it `entries(<Type>.<transition>)`, and an agent's tool takes it as an array of objects. This release refuses at step 3: a step with `each` and `rest: inputs` or `result`, or in a loop; a list the act takes or derives itself, or two steps read; a target taking entries of its own; an entry holding a file, or a set its target gives a default of its own; an expression reading the list; a `limit` with no `each`; a `rest: inputs` whose target takes entries; and a version renaming a field an `each` derives. A batch resolves no local name inside an entry. The text form writes `create T.t(…) each <name> limit <n>`.
- `query` takes `state` as an order key, ordering objects by their state's place in their type's declared states, not by name, ` desc` reversing it and the object id breaking ties (issue #101, ADR-0289). A list showing each object's state can now sort by it, page by page. On a family, it orders where every type with objects declares the same states in the same order, as types binding one state machine do, and is refused `unknown_order_key` otherwise, its reason saying why.
- A reference may declare `follows`, a list of clauses `{ on, transition, inputs, limit }`: when the object it refers to takes a transition in `on`, each object holding the reference takes its own `transition` in the same request (issue #103, ADR-0292). A module the referred-to type's module may not import can so have its objects end or move with another's, and that module neither imports nor names them. A follower is driven as a cascade's part is: one in a final state is passed over and not counted, every other takes `transition`, and any refusal refuses the whole request with the follower's own verdict, a guard's clause qualified by its type, a state `transition` is not taken from included; more followers than `limit` are refused `over_limit`, its `loop` `the follow on <Type>.<reference>`, and nothing is written. A clause's `inputs` are expressions over the follower, the referred-to object read through the reference and `inputs.<name>` the triggering transition's. Followers run after the transition's effect and its cascades, clause by clause in the order the flow declares them, each clause's followers in creation order, each event caused by the one it follows; a follower's transition may be `only_via` the transition it follows. A follow stands on a single reference with no `opposite`, of a concrete type that is no mirror, to a concrete type, naming no initial transition or erasure, and step 3 refuses any other; check 12's graph takes each follow as an edge, with the edges of the types a module imports. Followers are found by the index on the reference's column, and a transition no clause names reads nothing more. Nothing on the wire is new but the `loop` text.

### Fixed

- An erasure did not reach what a cascade clause passed, a gap the walk over a follow's shares (issue #103). A personal value a cascade's `inputs` copied from the whole into a part's personal attribute outlived the whole's erasure, on the part and in the part's event, with no `redact` event. An input the whole's transition passed into a part's personal attribute stayed in the whole's event when the part was erased. Each walk now reads a cascade clause's arguments as it reads a `call`'s, and a follow's alike.
- An input a cascade clause passed into a part's personal attribute was not personal for the whole's transition (issue #103). A refused request's attempt row kept its value, where it withholds a personal input by name; the log exported held it; and a later erasure of the whole left it in the whole's event. It is now personal as an input a `call` passes is, a part's type read through its whole family, as the version its event was written under or the installed one declares it.
- A refusal by a cascade's parts, more than its `limit` or a part refusing, named no part in its attempt row's read set, `reads` (issue #103). Decided again from what it read, the refusal had no part to refuse it. The row now names each part the cascade read, with its version, as it names a follow's followers (ADR-0210 decision 5).
- An input `rest: inputs` derives was not personal where the target transition passes it, one hop on, into another object's personal attribute (ADR-0271). A refused request's attempt row kept its value, the log exported held it, and an erasure of the creating object left it in its event. It is now personal there as the target transition holds it, its own hops included: the attempt row withholds it by name, the export leaves it out, and the erasure redacts it from the creating object's event, following it no further, as an input a `call` passes into a personal attribute (ADR-0210 decision 4).

## 0.31.0, 2026-11-18

A release before 1.0.0, as 0.30.0 was (ADR-0214), with a text's tests and a date's parts in the expression language (ADR-0285), check 24 taught four constructs whose operands it could not tell, and each event naming the flags its request raised (issue #100, ADR-0288). The typer's four may refuse what 0.30.0 accepted, a comparison across types that loaded clean. It changes neither the store's own tables nor its built-ins, so its step from 0.30.0 records the release alone.

### Added

- A text's `contains(<string>, <string>)`, `starts_with(<string>, <string>)` and `ends_with(<string>, <string>)`, each a `bool`, exact by code points, an empty part held by every text; and a date's members `year`, `month`, `day` and `weekday`, each an `int`, the weekday ISO 8601's, 1 for Monday, a timestamp's read through `date(<timestamp>)`. Check 24 types each, and an `indexed` derivation may not use them (ADR-0285).

### Changed, and may refuse what 0.30.0 accepted

- Check 24 types a binder over an object's observations, `o` in `any(o in approvals where o.approver == a)`, as an observation of its kind, reading the kind's fields, `subject`, `corrects`, `occurred_at`, `recorded_at` and `recorded_by_kind`. So it refuses a field compared across types, as `o.score == label` with `score` an `int`, and a field the kind does not declare. Such a binder typed as nothing, and the module loaded clean: the core answered such an `==` false on every observation, and did not run such an ordering.
- Check 24 types a binder over an object's spans and events, `i` in `count(i in this.intervals where i.state == WorkItem.IN_REVIEW)`, `this.intervals(<member>)` or `this.transitions`, as one row, reading its members as a metric's rows read them, `held` among them. So it refuses a member compared across types, as `i.state == Tier.GOLD`, and an object's function called on a row, as `i.time_in(OPEN)`. Such a binder typed as nothing, and the module loaded clean.
- Check 24 types a loop's filter with its item bound, as the loop's steps see it, so it refuses `where: e.amount == label` over a set of entries, `amount` an `int`. The filter was typed without its item, whose members typed as nothing, and the module loaded clean.
- Check 24 types a state's category as a category, of whatever object the state is read, so it refuses `none(r in referrers where r.state.category == count)`, `count` an `int`. A referrer's type cannot be told, and its state's category typed as nothing.

### Fixed

- An event did not name the warnings its request raised, though the design said it did (issue #100). A `warn` guard's flag was in the verdict and the attempt log alone, so once the attempt log was pruned, nothing recorded which warning an act passed, while its event kept the caller's `context`. Each event now names each flag its transition raised, in the shape the verdict gives a flag, `{clause, remedy, unknown, objects}`; `history`, `events` and `pull` give it as the event's `flags`, and no longer list `flags` in `not_computed`; `export` gives it in the payload. An event recorded by 0.30.0 or earlier names none: export a type's `.attempts` source before the prune to keep those flags with their `applied_position`, though without the objects a remedy named, which an attempt row does not keep (ADR-0288).
- Check 24 and step 3 refused `this.attempts` outside a metric, saying the type did not declare it, which pointed an author at declaring an attribute that would hide the attempt log from the type's metrics. They now say the attempt log is a metric's to read; they refuse nothing they did not refuse before (ADR-0286).

## 0.30.0, 2026-11-17

A release before 1.0.0, as 0.29.0 was (ADR-0214), with the two gaps a check of the checks against the engine found, each decided by the author: check 8 reads a required reference no creation writes, and check 24 reads an amount's currency anywhere in a metric's value. Each may refuse what 0.29.0 accepted, a module whose creation or metric could never succeed. It fixes three defects besides: a creation leaving a required attribute absent is refused, not faulted; the sandbox's reset reads its body first; and step 3 reads an input where the expression's tree reads it. It changes neither the store's own tables nor its built-ins.

### Changed, and may refuse what 0.29.0 accepted

- Check 8 refuses a creation that never writes a required reference its type stores, as it refused one leaving a required attribute unwritten, and as `declaration-syntax.md` §10 defines the check. Such a module loaded clean, and every creation of the type faulted `500`, or, from this release, is refused (below); since no creation of the type could succeed, nothing that ran is refused.
- Check 24 refuses an amount in a currency the engine has no minor unit for anywhere in a metric's value, such as `count() * PHP 1.00`, as it refused one in every other expression. Such a metric loaded clean and was answered `501`, not run.

### Fixed

- A creation that left absent an attribute the store holds required, such as a required reference no creation writes, faulted `500`, "NOT NULL constraint failed"; the store's constraint kept it from being written. Both runners now refuse it `value_in_range`, naming no object, as an absent value assigned is refused (ADR-0201 decision 7).
- The sandbox's `/sandbox/reset` answered before reading its request's body, so a client writing the headers and the body apart could meet a broken pipe on a request that was answered. It now reads the body first, within the bound every route reads one in.
- Step 3 read an input wherever an expression's text named `inputs.<name>`, a string literal's among them, so a guard `title != "see inputs.note"` was refused, "close takes no input 'note'". It now reads the inputs the expression's tree reads; a module it refused so loads.

## 0.29.0, 2026-11-17

A release before 1.0.0, as 0.28.0 was (ADR-0214), with four findings where a flow passed the checks and then misbehaved when it ran: step 3 reads a qualified name whatever its member's case (ADR-0282), `date` takes a timestamp or a date (ADR-0283), a condition is typed with each transition guarding with it (ADR-0284), and the core answers a metric's `date(…)` as a date. The first three may refuse what 0.28.0 accepted, the third a module 0.28.0 ran. It fixes four defects besides, a notice, a publish's wording, and two in the Flow Studio's runner backend.

### Changed, and may refuse what 0.28.0 accepted

- Step 3 of the flow checker reads a qualified name whatever its member's case, so it refuses `Foo.bar` where nothing declares `Foo`, as it refused `Foo.BAR`; `Kind.small` where the enumeration `Kind` has no `small`; and `Bundle.size`, `Bundle` a value, whose name owns nothing an expression names. Each loaded clean, and the core stopped every request its expression reached as not run (ADR-0282).
- Check 24 types `date`'s argument, a timestamp or a date, so it refuses `date(title)`, `title` a string, `date(5)` and `date(true)`, which loaded clean; the core stopped a request reaching the date of a text as not run, and the reference runner failed on it. The reference runner now answers `date` of anything but a timestamp or a date not run, as the core does (ADR-0283).
- Check 24 types a condition that reads `inputs` with each transition guarding with it, so it refuses an input compared across types, as `inputs.count == "three"` with `count` an `int`, which refused every request; a file input's member other than `media_type` and `size`, which the core did not run; and an `int` input compared with a decimal, which the core compared by value though two such attributes are refused. A module 0.28.0 accepted and ran may be refused by the last, and is mended by declaring the input a `decimal` (ADR-0284).

### Fixed

- The core answered a metric whose value is the date of an instant, such as `min(date(p.created_at))`, as a count of seconds, `1767225600`, where the reference runner answered the date, `2026-01-01`. It now answers the date, as it does a metric over `add_months`; a deployment reading such a metric gets a date where it got a number (ADR-0145).
- Step 3's `unknown` notice reads an optional attribute given a call by its bare name, as `length(reason)` or an evaluator's `ledger.knows(reason)`, as it reads `this.reason`: such a guard went unnoticed. A state or a tracked member named to `entered_at` or `time_in` is no value read and draws none. It is a notice, so no module is newly refused; the design's `customers.yaml` now draws one on `invoice_valid_in_xero`, which passes the optional `invoice_number` to Xero.
- A publish refused by a value its mapping cannot hold named the value's kind with a doubled article and the declared type in the core's own notation, `a a member of an enumeration where Scalar("Binding") is held`. It now writes `a member of an enumeration where Binding is held`, the type as a module writes it, and the reference publish words it alike.
- The Flow Studio's runner backend, and the reference publish behind it, carried a rename of an attribute an earlier version had removed, writing the removed value under the new name, where the core renames nothing (F2). It now carries a rename only where the installed type declares the old name, as the core does.
- The Flow Studio's sandbox held a file an import gave a mirror's object in its wire form, so a read of the object faulted `500`, "cannot encode a value … of type ('file',)". It now holds the file as one a request writes, as the core does.

## 0.28.0, 2026-11-16

A release before 1.0.0, as 0.27.0 was (ADR-0214), with issues #98 and #99: step 5 of the flow checker decides each group of rules that share nothing alone (ADR-0280), first keying a part it cannot read by the values it reads after a transition's writes, which closes the paths by which it refused a transition a request can take (ADR-0279); and the `absent` notice reads a loop's `where` as it reads a deny guard (ADR-0281). Step 5 may refuse what 0.27.0 accepted, as its heading lists.

### Changed, and may refuse what 0.27.0 accepted

- Step 5 of the flow checker decides each group of rules that share nothing alone, the bound of 4096 cases applying to each group, so it may refuse a contradiction it left `undecided`: rules reading no common value or part no longer multiply each other's cases, as six invariants `is_whole(q<n>) or item.f<n>` on one type did (issue #98, ADR-0280). It also decides a comparison's bounds for each part they join, so a whole number held between 3 and 4 is refused where a decimal bounded elsewhere in the rules hid it.
- Step 5 of the flow checker reads a derived attribute through `this` as its expression, and an opaque part as the values it reads, so it finds a contradiction it missed where one value is spelt two ways: `this.big` against a guard on `big`'s expression, or `is_whole(this.q1)` against `not is_whole(q1)` (ADR-0279).

### Fixed

- The `absent` notice reads a loop's `where` as it reads a deny guard, so an assignment within a loop filtered on the optional value it reads, such as `where: "model.months is not null"`, is no longer noticed; a loop within that loop counts it too (issue #99, ADR-0281).
- Step 5 refused a transition a request can take where a guard and an invariant read one part before and after the transition writes it, as `not is_whole(q1)` guarding a transition that takes `q1` beside an invariant `is_whole(q1)` (issue #98's review, ADR-0279). It now reads each part after the writes as the value written, and as a part of its own where it cannot follow that value: an attribute written within a loop or by a set's `add` or `remove`, and a path through another object the transition calls, creates or cascades on. It also counted an invariant reading `this.p` against a transition that does not write `p`.

## 0.27.0, 2026-11-15

A release before 1.0.0, as 0.26.0 was (ADR-0214), with issue #97: `whole(<decimal>)` uses a decimal with no fraction as an `int`, and `is_whole(<decimal>)` tests that it has none (ADR-0278). A division by zero an effect reads through a derived attribute or a cascade's input now refuses the request, which may refuse what 0.26.0 accepted (ADR-0277).

### Added

- `whole(<decimal>)` yields the `int` a decimal equals where it has no fraction, and `is_whole(<decimal>)` whether it has none (issue #97, ADR-0278). `whole` of a decimal with a fraction, or of a whole one past 64 bits, refuses as `value_in_range` wherever it is evaluated, as an arithmetic past its bound does, so a loop `range: whole(quantity)` never opens fewer units than were sold. An invariant may call either, an observation kind's and a value's among them, so `by_time or is_whole(quantity)` holds for every writer; an indexed derivation may call neither (check 46).

### Changed, and may refuse what 0.26.0 accepted

- A division by zero an effect reads through a derived attribute, or a cascade passes as an input, refuses the request as `value_in_range`, naming its object, as one written in the effect does (ADR-0277). A loop over it ran no step, an argument was not passed, a cascade drove its transition without the input, and a `set` of it cleared the stored value.

### Fixed

- A division by zero that `is null`, a decided `if` condition or a decided `and`, `or` or `implies` read refuses nothing more: an effect's value absent for another reason is not passed, where it was refused `value_in_range` (ADR-0277).

## 0.26.0, 2026-11-15

A release before 1.0.0, as 0.25.0 was (ADR-0214), with issue #96: `add_months(<date>, <int>)` moves a date by whole calendar months, so an invariant can hold an end date a whole number of months after its start (ADR-0276).

### Added

- `add_months(<date>, <int>)` moves a date by whole calendar months, back for a negative count: the day of the month kept where the target month has it, and that month's last day where it does not, so 2026-01-31 plus a month is 2026-02-28 (issue #96, ADR-0276). An invariant may call it, an observation kind's and a value's among them, so a rule such as `ends_on == add_months(starts_on, months)` holds for every writer; an `indexed` derivation may not (check 46). A date moved outside the calendar refuses as `value_in_range`, as a date moved by days does.

### Fixed

- Both checkers' message for a call of no function the language has lists `trim`, which it left out.
- A kind's invariant calling `trim` passes check 54 in `check-syntax-doc.py`, as it passes the core's.

## 0.25.0, 2026-11-13

A release before 1.0.0, as 0.24.0 was (ADR-0214), with issue #90: a `create`'s `rest: inputs` deriving a set its target need not be given as a set defaulting to the empty set, and carrying through a target that takes the rest of its own (ADR-0275).

### Fixed

- A `create` with `rest: inputs` derives a set its target need not be given as a set input defaulting to the empty set, `{}`: an observation kind's optional set field derived an optional set input, which step 3 refuses, since a set input is never optional (issue #90, ADR-0275). A request leaving it out records the set empty, as the target would. A set the target gives a default of its own is named by the step instead.
- A `create` with `rest: inputs` of a transition that takes the rest of its own inputs derives those too, each marked `derived_from` that transition: it derived only what the target declares, and step 3 then refused the create for the inputs the target derives (issue #90, ADR-0275).
- A set written as a list, `[a, b]`, is refused with a message naming the collection literal, `{a, b}`, and the empty set, `{}`, which `declaration-syntax.md` §8 now states.
- Step 3's notice `unwritten` says an optional set nothing writes is always empty, where it said always absent.

## 0.24.0, 2026-11-12

A release before 1.0.0, as 0.23.0 was (ADR-0214), with issues #86 to #89: an owned type's finished history before a freeze imported beside its live objects (ADR-0272); a `create` taking the rest of its target's inputs from the act's (ADR-0271); an `all` with no body refused (ADR-0273); step 5 leaving out a `not_blank` invariant no other reads (ADR-0274); and holes the import's reviews found, closed: a legacy entry about an owned object, a request taking a key the import holds, and a retired type still importable.

### Added

- A type this store owns may declare `history: { before: <instant> }`, the instant its legacy system froze, and the import then creates its finished legacy records while it takes requests (issue #89, ADR-0272). Each row is in a final state, gives its creation and the time it entered its state, every time before the freeze, and is created, never updated: the same row sent again writes nothing, and another row of its key is the class `legacy_key_held`, which only exclusion decides. A history opens where its type becomes owned, on a freeze already past, and once closed stays closed; a family and a whole with its parts declare it alike, and an identifier a sequence mints on the type is unique. `operate.md`'s *History after a freeze* gives the steps.
- `import_batch`'s answer lists in `created` each object the batch creates, and on a dry run each it would create, by its legacy key as the store keeps it (ADR-0272 decision 3).
- A `create` may take the rest of its target's inputs from the act's, `rest: inputs`: each input of the created transition the step does not name becomes an input of the act, of the same name, declared as the target declares it, required only where the target requires it with no default, and passed on (issue #88, ADR-0271). An observation kind's `subject` and `corrects` are never derived, and a name the act takes itself, or one two creates derive unlike, is refused. The text form writes `create T.t(subject := thing, ...inputs)`. `declaration` gives each derived input among its act's `inputs`, marked `derived_from` its target, as `Custody.record`.

### Fixed

- Step 5 leaves out the invariant a text's `not_blank` generates where no other invariant reads the text, as it leaves out `taken_by`'s: it reads its text alone and holds where the text is absent or not blank. A type with eight optional `not_blank` texts was reported `undecided` in every state, so step 5 decided nothing of its invariants there (issue #87, ADR-0274).

### Changed, and may refuse what 0.23.0 accepted

- A type a version retired takes no import, a mirror's included: an import created and refreshed a retired mirror's objects, where nothing creates or changes a retired type's (`storage-schema.md` §10). Its batch is refused, the type listed in `refused_types`.
- No import reaches a type this store owns through a legacy entry: a field an entry says is `about` an object of an owned type is a `FIELD` class, `is about an object of a type this store owns`, decided by `DROP` or `EXCLUDE`, where it was attached to that object's history. A batch with such an entry is refused until its file decides the class.
- An external identifier's value equal to another object's legacy key, which the import keeps under `legacy`, is refused `<attribute>_unique` on a request, and is the import's `<attribute>_unique` class `is shared`. The key passed to the request's object, so the legacy object could no longer be refreshed and a lookup of its key answered the other object. The store refuses to move a legacy key to another object whatever writes it, failing the write whole.
- An `all` with no body is refused at step 2, by check 47 in both checkers: a `where` only selects, so `all(x in c where p)` held whatever its elements were, and a guard written so refused nothing (issue #86, ADR-0273). Write `all(x in c: p)`. `count`, `any` and `none` keep an optional body.

## 0.23.0, 2026-11-12

A release before 1.0.0, as 0.22.0 was (ADR-0214), with issues #84 and #85: an effect may record an observation, and a module import an observation kind (ADR-0270); and a kind of actor may be written qualified, `ActorKind.service`, which no member hides, so a type with a member named like a kind may declare `taken_by` (ADR-0269).

### Added

- An effect may record an observation, as `declaration-syntax.md` §6.8 says, by a `create` of its kind's `record`: `create: { type: Custody, transition: record, inputs: { subject: thing, to_whom: inputs.to_whom } }`. The recording is dated by the request and stamps its subject's collection, as a caller's does. A module may import an observation kind by name from the module whose type declares it, so another module's act may record it. The checks hold its inputs to the record's, each fitting, and a personal value to a personal field (issue #84, ADR-0270).
- A kind of actor may be written qualified, `ActorKind.service`, wherever a bare one may, and no member of a type hides it (issue #85, ADR-0269). The invariant `taken_by` generates writes its kinds so, so a type with a member named `human`, `agent` or `service`, such as a line's `service`, may declare `taken_by`; it was refused, its invariant comparing an actor kind with the member. A bare kind reads as before, and one a member hides, compared with an actor kind, is refused naming the member and the qualified spelling.

### Changed, and may refuse what 0.22.0 accepted

- Nothing a module declares is named `ActorKind`, which qualifies a kind of actor: a type, an observation kind, an enumeration, a value, a sequence, an evaluator or a machine (ADR-0269).

## 0.22.0, 2026-11-11

A release before 1.0.0, as 0.21.0 was (ADR-0214), with issue #83: the examples' checkers take an `unsatisfied` example's clause only as the request's refusal names it, and say where a guard a call or a creation reaches gives `call_refused`.

### Changed, and may refuse what 0.21.0 accepted

- The examples' checkers take an `unsatisfied` example's clause only as the request's refusal names it: the transition's own guard or a generated guard bare, or `<Type>.<condition>`, a guard of a part a cascade of the transition drives, at any depth (issue #83). They took any other type's condition, and the own guard qualified, so such an example passed the checks and failed only when it ran. A guard a call or a creation reaches refuses the request as `call_refused`; the finding now says so and names the clause it takes.

## 0.21.0, 2026-11-07

A release before 1.0.0, as 0.20.0 was (ADR-0214), with issue #82: a version's migration may clear an attribute where a condition holds (ADR-0268). Step 3 also refuses an attribute the store indexes named so that its index takes a name the store gives another, found addressing #72 (ADR-0267).

### Added

- A version's migration may `clear` an attribute where a condition holds, as `clear: { Thing: { code: 'code == ""' } }`, so a store that kept an empty text for "none" can move its objects to an optional text marked `not_blank` (issue #82, ADR-0268). It clears what an effect's `clear` may, its condition a `bool` reading what a backfill reads. Clears run after the backfills, so a backfill trimming a text may be followed by a clear of what is left blank. Each object cleared is named under `mapping:clear:<Type>.<attribute>`, and a clear runs once on a store, as a backfill does. A module without the key behaves as before.

### Changed, and may refuse what 0.20.0 accepted

- Step 3 refuses an attribute the store indexes, marked `indexed` or `external`, named so that its index takes a name the store gives another: `asserted`, `<a>_key` beside a unique `a`, or `<a>_fold` beside the actor identity `a`. The first two were published with an index lost, the actor identity's folded one among them; the third was refused by the dry run in the store's words (ADR-0267).

## 0.20.0, 2026-11-07

A release before 1.0.0, as 0.19.0 was (ADR-0214), with issues #72 to #75 and a defect found addressing #72: a module could name a type as one of the store's built-in types, and a store that published `Operator` answered every request `500` after it. Step 3 now refuses a name the store keeps a table or a column under, a built-in type's among them (ADR-0265), and a loop over every object of a type, which no request could run (ADR-0266). The examples' checkers take an input named `to` as the transition's own, and `scripts/mirror-version.py` writes `taken_by` where the format declares it.

### Fixed

- A module could declare a type named as one of the store's built-in types, `Operator`, `Proposal`, `DeclarationChange` or `Subscription`, which `DESIGN.md` §9 says are not user-definable. Both checkers and the dry run passed it. A version declaring `Operator` was published, and every request after it was answered `500`, the store's operator no longer readable. Step 3 refuses it now (ADR-0265).
- The examples' checkers read an input named `to` as an assertion's target state, and skipped the value of one named `admits`, on every kind of transition, where the request path holds both to an assertion. So an example of a transition taking its own input `to` could not be written (issue #74).
- `scripts/mirror-version.py` wrote a type's `taken_by` after its other keys, and the checker refused its output at `order`. It now writes the type's keys in the checker's own order (issue #75).

### Changed, and may refuse what 0.19.0 accepted

- Step 3 refuses a name the store keeps a table or a column under, which the publish refused only in the store's words, or not at all (ADR-0265, issue #72):
  - an attribute kept under its own name named `version`, `last_event`, `state_source` or `superseded_by`, on every type, and an observation kind's named `subject_id` or `corrects_id`;
  - a type or an observation kind named as another, ignoring case, or as a built-in type, `label` among them.
- Step 3 refuses a `foreach` over a type, every object of it, which neither the core nor the reference runner runs: every request reaching it was answered `501 not_run`. A loop runs over a set or a range; a client reaches every object of a type by `available` and `batch` (ADR-0266, issue #73).

## 0.19.0, 2026-11-06

A release before 1.0.0, as 0.18.0 was (ADR-0214), with issue #71, the two follow-ups of #70 and a defect found addressing them. A transition may list the optional inputs a `null` clears, so one edit can set some fields and clear others (ADR-0262). A personal attribute's `<attribute> is not null` makes no offer personal that it cannot refuse (ADR-0261), and a value an effect passes from a personal member is judged where it decides the answer, failing closed (ADR-0263, ADR-0264). Nothing in the store's own tables changes: the step from 0.18.0 records the release alone.

### Added

- A transition may list in `clearable_inputs` the optional inputs a null clears: sent as `null`, each clears its attribute as `clear` does, and left out, the attribute keeps its value, so one edit can set some fields and clear others (issue #71, ADR-0262). Each is one of the transition's `optional_inputs`, on a transition from a state, over an attribute `clear` may clear. `availability` names them in each offer's `clearable`, and a transition's tool takes `null` for each. Every other input sent `null` is still not supplied.

### Changed

- A personal attribute's invariant `<attribute> is not null`, over a stored scalar, no longer makes its type's `available`, `availability` and `check` need `reads_personal`, where no transition of the type may write the attribute absent from a value an object holds: by a `clear`, by an update's `assign` of anything but an input it always takes, or by a creation's `assign` of anything but an input (ADR-0261). The reimbursement sample's `Claim.has_title` made every offer of `Claim` personal; they are answered without the opt-in.

### Changed, and may refuse what 0.18.0 accepted

- `available`, `availability` and `check` without `reads_personal` are refused `personal` where a value read from a personal member decides the answer through what the request passes on (ADR-0263): an input a call, a creation or a cascade passes it, read by a guard or refused by its own checks; a call's target or a `foreach`'s array read from one; an argument computed from one; and a write of one (ADR-0263, ADR-0264). 0.18.0 answered each, and its answer told the value. A personal value read plainly into an optional input or attribute of one string, integer, boolean, date, timestamp or enumeration member, which takes every such value, still decides nothing.

## 0.18.0, 2026-11-06

A release before 1.0.0, as 0.17.0 was (ADR-0214), with issue #70 and two defects found building it. A personal text marked `not_blank` makes no offer personal that its invariant cannot refuse (ADR-0259). `available`, `availability` and `check` are judged by every guard and invariant their request may evaluate (ADR-0260). A subtype holds the invariants its bases' attributes generate. A store of 0.17.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that records the release alone; a store of 0.16.0 takes 0.17.0's step first. Some reads 0.17.0 answered without `reads_personal` are refused `personal`, and a subtype's invariant named as one its base's attribute generates is refused, as listed below.

### Changed

- A personal text marked `not_blank` no longer makes its type's `available`, `availability` and `check` need `reads_personal`, where every transition of the type writes the text by an input refused blank, its own or one marked `not_blank`. Its generated invariant then refuses no request by a value an object holds. Where a transition may write the text blank, by an input not so refused or by any other value, the reads are refused `personal` without the opt-in, as before (#70, ADR-0259).

### Changed, and may refuse what 0.17.0 accepted

- `available`, `availability` and `check` are refused `personal` without `reads_personal` where the request may evaluate a guard or an invariant reading a personal member through what it takes or reaches. That is a guard of a transition a `call`, a `create` or a cascade takes, an invariant of a type those write, or another type's invariant reaching what they write. Only the transition's own guards and its type's invariants were judged. So a check of a transition calling another type's transition guarded on a personal salary was answered by that salary, and a member's raise under a team's budget over its members' salaries recovered the others' sum by halving the input (ADR-0260).
- A type's own invariant named as one an inherited attribute generates, a marked text's `<attribute>_not_blank` or a value's `<attribute>_<invariant>`, is refused by both checkers and when the library is read, as one named after the type's own attribute was. It took the generated invariant's place in the subtype, so a text marked `not_blank` was written blank there, and a value's rule was not held (ADR-0257 decision 3, ADR-0255).

## 0.17.0, 2026-11-05

A release before 1.0.0, as 0.16.0 was (ADR-0214), with issues #68 and #69. A move's attribute reading what a store's installed version lacks is a notice, and a move leaving an attribute behind is noticed (ADR-0256), and a text may be declared never blank (ADR-0257). A store of 0.16.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that records the release alone; a store of 0.15.0 takes 0.16.0's step first. Nothing it changes refuses what 0.16.0 accepted of a module that does not mark a text `not_blank`.

### Added

- A `string` attribute or declared input may be marked `not_blank: true`: a text empty once trimmed, as `trim` reads white space, is never written. Its input, sent, passed by a call, given by a default or filed in a proposal, is refused `invalid_input`, `malformed`, the input named, and an attribute so marked holds the invariant `<attribute>_not_blank`, so an effect's write is refused `invariant_violated` and a publish over objects already holding a blank text decides each. The text written stays as sent. The text language writes it `not blank` (#69, ADR-0257).

### Changed

- A move's `attributes` entry whose expression reads a member the installed version's old type lacks is a notice in a publish, `migration_not_applicable:moved_types:<Type>.<Target>.<attribute>`, and the attribute is carried by its name, so one source moving a type gives an attribute from the name an earlier version renamed over a store before the rename and one past it. Given `--previous`, the checker still refuses it, and a `where` so reading stays refused over any store. A move that carries an old attribute into no attribute of its target, where the target adds one of its type that takes nothing, is noticed as the same drop in place is: the checker's `migration` notice, and the publish's `possible_rename:<Type>.<attribute>` (#68, ADR-0256).

## 0.16.0, 2026-11-04

A release before 1.0.0, as 0.15.0 was (ADR-0214), with issues #66 and #67, and #65's value of several fields. A version may rename an actor's type (ADR-0253), a move's state map over a store already past the state is a notice (ADR-0252), and a module may declare a value of several fields once, with its invariants (ADR-0254, ADR-0255). A store of 0.15.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that records the release alone; a store of 0.14.0 takes 0.15.0's step first. Nothing it changes refuses what 0.15.0 accepted.

### Added

- A module may declare a value of several fields once, `values: { <Name>: { description, attributes: { <field>: { type, optional } } } }`, which an attribute or a declared input names as its type. A request gives it as an object of its fields, an expression reads a field through its holder, as `days.first`, an effect assigns or clears it whole, and every read and event answers it as an object, an absent field as `null`. The store keeps its fields as columns of the holder's table. A value's invariant, over its own fields, holds for each attribute holding it as that type's invariant `<attribute>_<invariant>`, such as `days_in_order`, and holds where the value is absent (ADR-0255). In this release a field is a scalar or an enumeration, and a later version changes no published value's fields (#65, ADR-0254).
- A version may rename an actor's type by a move: one entry without a `where`, into a type new in the version that no other type moves into, whose identity attribute keeps the old one's name and `actor_kind` and is `unique`. Each actor keeps its id, its identity and its kind, and acts after the publish as before it. A split, a merge, a renamed identity, a change of kind and a given identity stay refused, each naming why (#66, ADR-0253).

### Changed

- A move's `states` naming a state the installed version's old type lacks is a notice in a publish, `migration_not_applicable:moved_types:<Type>.<state>`, and carries nothing for it, so one source moving a type serves a store that still has a state an earlier version renamed and one already past it (#67, ADR-0252). Given `--previous`, the checker still refuses it.

## 0.15.0, 2026-11-04

A release before 1.0.0, as 0.14.0 was (ADR-0214), with issues #62, #63 and #64. An expression trims the white space around a string (ADR-0249), each event read names what a later version renamed of its payload (ADR-0250), and a creation's guard reads a member the creation takes as the value supplied (ADR-0251). A store of 0.14.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that records the release alone; a store of 0.13.0 takes 0.14.0's step first. One change may refuse what 0.14.0 accepted, listed under its heading.

### Added

- An expression may call `trim(<string>)`, the string without the white space around it, Unicode's `White_Space` characters alone, and `unknown` for an absent value, so a guard `trim(inputs.reason) != ""` refuses a reason of white space alone from every writer. What is written stays as sent. An `indexed` derivation may not call it (ADR-0249, issue #63).
- Each event read, `history`, `events` and `pull`, and each row of `export`'s log answers `renamed` beside its payload: each name the payload holds that a later version renamed, mapped to the installed version's name, a chain composed, and none where nothing was renamed. The payload stays as written, under the declaration its `declaration_type` and `declaration_version` name (ADR-0250, issue #62).

### Changed, and may refuse what 0.14.0 accepted

- On a creation, a guard reading a member the creation takes as an input reads the value supplied, by its name and as `this.<name>`, where it read no value, the object having none before it. One condition, such as `person.state == Person.ACTIVE`, then guards a creation and a later act over the stored value alike. A guard that read such a member as absent, `n is null or n > 0`, now refuses `n: -1`. A member the creation writes only in its effect stays absent to its guards, and the checker no longer notices `before` on a creation. Two guards of a creation contradicting over a member and its input refuse the publish, as two over one value do (ADR-0251, issue #64).

## 0.14.0, 2026-11-04

A release before 1.0.0, as 0.13.0 was (ADR-0214), with issue #58 and the second ask of #59. A version may rename an enumeration, and a rename keeps a change of type the publish carries (ADR-0247). A change's dry run runs the approval's table changes on an empty copy of the tables they touch, and on PostgreSQL counts their locks (ADR-0248). A store of 0.13.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that records the release alone; a store of 0.12.0 takes 0.13.0's step first. One change may refuse what 0.13.0 accepted, listed under its heading.

### Added

- A version may rename an enumeration, `migration.renamed_enumerations: { <Old>: <New> }`, in the module that declares the new one. Every attribute typed by it, in any module of the version, keeps its values, intervals and history, each member by its name, and the publish writes no row for it. A member the version also drops is mapped by `removed_members` under the new name. Over a store whose installed version lacks the old enumeration, the entry renames nothing, a notice, `migration_not_applicable:renamed_enumerations:<Old>`. Where 0.13.0 noticed each such attribute as a change of type, its values starting absent, and refused a required one (ADR-0247, issue #58).
- A rename whose only change of type the publish carries is accepted: a reference following a type the version moves, or an enumeration the version renames. Its optionality must still be unchanged, and any other change of type is refused, as before (ADR-0247 decision 2, issue #58).
- On PostgreSQL a change's dry run notices, `table_change_locks`, a version whose approval takes more locks in its one transaction than the server's settings size its lock table for, with the count and the setting to raise. Its approval may fail `out of shared memory`, as 0.13.0's did with no warning, and installs nothing (ADR-0248 decision 2).

### Changed, and may refuse what 0.13.0 accepted

- A change's dry run runs the approval's table changes on an empty copy of the tables they touch, and rolls it back. A statement the database refuses is fatal, `table_change:<Type>`, naming it, so the submit is refused `dry_run_clean` where 0.13.0's approval failed. A copy that cannot be made is a notice, `table_change_not_run`. On PostgreSQL the copy is made on a connection of its own, in a schema named `of_dry_copy_<pid>` (ADR-0248 decision 1, issue #59).

## 0.13.0, 2026-11-03

A release before 1.0.0, as 0.12.0 was (ADR-0214), with issues #59, #60 and #61. Every read that answers a `declaration_version` names the type the object was of under it, and `export` leaves out what was personal when it was written (ADR-0244). A store of 0.12.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step carrying the write index a renamed set or end left under its old name (ADR-0246); a store of 0.11.0 takes 0.12.0's step first. Three changes may refuse what 0.12.0 accepted, listed under their heading.

### Added

- Every read that answers a `declaration_version` answers `declaration_type` beside it, the type the object was of under that version: `get`, each event of `history`, `events` and `pull`, and each row of `export` that holds a version. After a version moved a type (`moved_types`), an object's type and its `declaration_version` named no declaration, or, after a merge into a type the earlier version declared, that type's own. Send the pair to `declaration` to read the declaration the values were written under (issue #61, ADR-0244).

### Changed, and may refuse what 0.12.0 accepted

- A version renaming a set of values, a `string[]` such as a card's `tags`, renamed its table and kept its write index under the old name, so `changed_since` of the new name read no change, and a guard reading it let through what it refused before the publish. A composite end renamed alone kept its write index, which its parts write on their whole, under the old name alike (issue #59). Each rename now carries its write index, as it carries a column's, so a guard reading `changed_since` of the new name refuses what 0.12.0 let through.
- A store renamed at 0.12.0 or before kept the write index of a renamed set of values, or of a to-many end with no column of its own, under the old name, so a guard reading `changed_since` of the new name let through what it refused before the rename. The upgrade to 0.13.0 carries each such row to the new name, bounded by the publish that renamed it, through a chain of renames, so such a guard refuses again after the upgrade (ADR-0246).
- A version renaming a column was judged by its dry run as though nothing had written the attribute under its new name. A new invariant reading `changed_since` of it held there, so the approval installed the version, and an object the invariant failed on was refused `invariant_violated` at its next request, a violation nobody admitted. The report could also name a transition gained, `gained:<Type>.<transition>`, that a guard reading the new name still refused after the approval. The dry run now carries each renamed attribute's write index as the approval does, a column's, a set's and a derived end's, so such an object is a decision, as it is where the version keeps the name (ADR-0146).

### Fixed

- `export` judged each value personal by the installed version alone. It gave a value that was personal under the version that wrote it, once a later version dropped the attribute, moved its type into one without it, or stopped marking it personal. It now leaves out a value personal under either version, for the type the object was of then, as an erasure judges it (ADR-0244 decision 3).
- A version renaming the derived end of an opposite pair, a `Note[]` whose notes each name their book, beside another changed column of its type was accepted by the dry run and refused `500` by its approval, which sent the end, which has no column, to `RENAME COLUMN`; the approval installed nothing. It now applies (issue #59).
- A reference to a type that another module of the version moves was reported by both checkers as a change of type, `check:migration`, "every object's value starting absent", though the publish carries every value to the moved object, as `flow-format.md` §4.16 says. Each checker read only the checked module's own moves; each now reads every module's before it checks any, so a reference follows another module's move whichever module is checked first (issue #60).

## 0.12.0, 2026-11-03

A release before 1.0.0, as 0.11.0 was (ADR-0214), with issue #57. `history` reads an object's events newest first, by an index on their position (ADR-0243). A store of 0.11.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step rebuilding `of_event_by_object` by position over the whole log; a store of 0.10.0 takes 0.11.0's step first. Nothing 0.11.0 accepted is refused.

### Added

- `history` takes `newest_first`: the same events from the latest down, its `cursor` the position the page ended at and the next page reading the events before it, the legacy entries last, on the page whose `cursor` is `null` (ADR-0243, issue #57).

### Changed

- A page of `history` reads each object's events by an index on their position, in either order, where it sorted every event of the object past its cursor on SQLite and scanned the log on PostgreSQL. The index replaces `of_event_by_object`, which repeated the unique constraint's, so the upgrade from 0.11.0 builds it over the whole log, about a second for a million events with the log in memory (ADR-0243).

## 0.11.0, 2026-11-02

A release before 1.0.0, as 0.10.0 was (ADR-0214), with issues #55 and #56. A state that is not final may say its actor does not act (ADR-0241). A request of a batch names what its effect creates (ADR-0242). A store of 0.10.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step recording the release alone; a store of 0.9.0 takes 0.10.0's step first. Nothing 0.10.0 accepted is refused.

### Added

- A state that is not final may declare `acts: false`, on a type that marks an actor identity or on a machine: an actor or principal whose object is in it is refused `actor_active`, as in a final state, at a request, an offer, a publish's approval, an import and the store's maintenance, until a transition leaves it. A flow that declares none behaves as before. Step 3 refuses `acts` on a final state and on a type whose objects are no actors (ADR-0241, issue #55).
- A request of a batch may give `creates`, names for the objects its effect creates other than its own, as an example's step names them: a list, where they are of one type, or a mapping from each type to a list, in the order made. A later request names each `{"lid": "<name>"}`, as it names a `lid`'s object, so a part made only through its whole can be named in the batch that makes it. A name given twice is answered `400` before any request runs, and a request that created fewer objects than it names, or objects of more than one type named by a list, is answered `400` once it runs, none of the batch applied. The batch's key digests `creates`, and a batch giving none digests as before (ADR-0242, issue #56).

### Changed

- An import by an actor in a final state is refused with the reason `actor_active: the actor <id> is in a state it does not act in`, where 0.10.0 said `is in a final state`, since a state declaring `acts: false` refuses it too (ADR-0241).

## 0.10.0, 2026-11-01

A release before 1.0.0, as 0.9.0 was (ADR-0214), with issues #43, #44 and #54. A request of a batch names what an earlier request of it creates (ADR-0238). A file attribute or input says which media types it takes, and an expression reads a file's media type and size (ADR-0239). An object's offer holds each creation marked as offered on it (ADR-0240). A draft on PostgreSQL sends 22 statements where 0.9.0 sent 29. A store of 0.9.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step recording the release alone; a store of 0.8.0 takes 0.9.0's step first. Two changes may refuse what 0.9.0 accepted, listed under their heading below.

### Added

- A request of a batch names what an earlier request of it creates: a request that creates gives a `lid`, and a later one writes `{"lid": "<name>"}` where it would give the object's id, as its `object_id`, a reference input or a set's element. `check_batch` resolves names alike, and a name the batch cannot resolve is a `400` before any request runs (ADR-0238, issue #43). In the library, `request::batch_named` and `request::check_batch_named` take the names; `batch` and `check_batch` are unchanged.
- A `file` attribute or input may declare `media_types`, each `type/subtype` or `type/*`, and every write is held to it: an input of another media type is refused `invalid_input`, reason `wrong_media_type`; an effect's `assign` or `add` `value_in_range`; an import's value is not of its type; and a migration's is fatal. `declaration` answers the list, and an expression reads a file's `media_type` and `size`. A version narrowing a list keeps what is held and notices `media_types_narrowed:<Type>.<attribute>` (ADR-0239, issue #44). The engine checks the media type a caller states, never the bytes.
- An initial transition may declare `offered_on`, inputs each a required reference to one object, and `availability` of such an object then offers the creation, decided by its own guards with that input bound: `creates` names the type and the new `binds` the input, `subject` for a recording and `null` for the object's own transitions (ADR-0240, issue #54). A flow that marks nothing is offered as before.

### Changed

- An operation reads the subscriptions' acknowledged cursors and the events that recorded an admission only where it uses them. Every request and read read both before, so a draft on PostgreSQL sends 25 statements where it sent 29 (`docs/research/write-throughput.md` §6). A damaged cursor fails only an operation that reads it, where it failed every operation.
- An actor named by its identity is read from every actor type in one statement, and an operation reads a type's objects by the same key once. A draft on PostgreSQL sends 22 statements where the change above left 25 (`docs/research/write-throughput.md` §6).
- `scripts/profile/load.py`'s report readers and agents pause before their first read as before every later one, so Gate P starts them spaced as their pace keeps them, where every reader read at once as the load began (ADR-0234).
- `scripts/profile/load.py` samples the machine's threads and each process's every second of a run, and prints with its result the threads the service, its store's server, `load.py` and other work used. A run whose other work passed 0.5 threads in any 10 s is not decided, exiting 3, and is run again (ADR-0235).
- `scripts/profile/idle.py`, Gate I, samples its runs as `load.py` does, and a run that other work shared is not decided, exiting 3. `throughput.py` prints the same parts beside its figures and says where other work shared its run (ADR-0236).

### Changed, and may refuse what 0.9.0 accepted

- A version's backfill that cannot hold the value it writes for an object is fatal whatever order the backfill meets its objects in, so the change's submit is refused `dry_run_clean`, as a value its attribute cannot hold always was meant to be (ADR-0205 decision 1). 0.9.0 refused it only where that object was the first the backfill met: where the value fitted an earlier object, the dry run reported a notice, the version installed, and the later object was left unwritten with nothing said. 0.9.0 has this defect.
- A rule reading a member of a file other than its `media_type` and `size` is refused by the checker, check 24 (ADR-0239 decision 4). 0.9.0's checker accepted it, and a request reaching it was answered `501 not_run`.

## 0.9.0, 2026-10-27

A release before 1.0.0, as 0.8.0 was (ADR-0214), with the fixes found after 0.8.0. A rename keyed by an abstract base reaches every type of its family (ADR-0147), and a value renamed into a newly personal attribute is redacted on an object already erased. The `coverage` notice names the examples it does not read (ADR-0233). A write that has committed is answered its verdict when the PostgreSQL server then refuses a connection. A store of 0.8.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step recording the release alone; a store of 0.7.0 takes 0.8.0's step first. A version in which a type renames an attribute its abstract base's rename reaches already is refused, listed under its heading below.

### Added

- `scripts/profile/load.py --writes N` offers N writes a second across the sessions, past the profile's 50 at each scale, to find the writer's ceiling (`docs/research/write-throughput.md` §7 item 4).

### Changed

- The checker's `coverage` notice names, in each of its parts, the examples starting at the version before, which it counts nothing of since it does not run them, so the notice says which examples its lists leave unread (ADR-0233). A file with no such example is noticed as before.

### Changed, and may refuse what 0.8.0 accepted

- A version in which a type renames an attribute that its abstract base's rename reaches already is refused, `names`, since both would rename one column (ADR-0147). 0.8.0 ignored the base's rename and applied the type's own.

### Fixed

- A rename keyed by an abstract base reaches every type of its family, as `publish-and-import.md` §1 step 5 says (ADR-0147). The core's publish renamed the column only in a table of the mapping's own type, which a base has none of, so each member's values were dropped, and noticed only as `possible_rename:<Type>.<attribute>`. An erasure after such a rename now finds the value's copies under its old name too. The checkers count a base's rename and backfill for each member, where they noticed the attribute as gone or as needing a backfill. They check a base's rename against the version before as a type's own.
- A publish redacts, on an object already erased, an attribute it renames into one it newly marks personal, as it redacts one it marks personal under its own name (`publish-and-import.md` §1 step 5). The core judged the attribute under its new name, which the version before lacked, so it kept the value and recorded no `redact` event; it now also clears the value's copies in the object's earlier events, under their old name. The Flow Studio's runner backend missed the same case for a rename keyed by an abstract base.
- The checker no longer notices an attribute a rename carries values into as `unwritten`, always absent: a rename counts as writing it, as a backfill does.
- A dry run notices `possible_rename` on each type of an abstract base's family whose value no rename carries, and not on the base, which holds no objects, as the checker notices it. Renames keyed by every type of the family carried each value, and the base was still noticed.
- A request or a batch that has committed is answered its verdict. The service took a read connection after the commit to shape the answer, so a PostgreSQL server refusing one, at its connection limit, answered the applied write `503` or `500`, and a client sending no idempotency key sent it again.
- A request or a batch whose `reads_personal` is neither true nor false is refused before it applies, where it applied and was then answered `400`.
- A connection a PostgreSQL server refuses at its connection limit (`53300`) answers the read, or the writer's reopening of the store, `503 unavailable`, which a client may retry, where it answered `500 internal`.

## 0.8.0, 2026-10-26

A release before 1.0.0, as 0.7.0 was (ADR-0214), answering issue #42 and a comment on issue #41. A change can test what it does to the objects the version before left (ADR-0232), and a dry run tells a backfill rewriting a held value from a fill (ADR-0231). A store of 0.7.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step recording the release alone; a store of 0.6.0 takes 0.7.0's step first. A draft holding only the files its examples read is refused, where 0.7.0 drafted it and could not publish it, listed under its heading below.

### Added

- A change can test what it does to the objects the version before left, run by the service at every publish (#42, ADR-0232). An example may start at the version before, `before: { source: [<file>, …] }`, and publish the change over it with a step `publish: { version: change }`; its setups and steps run under the version before, the change's dry run migrates the objects they made, and the request under test runs under the change. A change carries the files such an example reads beside its modules, each keyed by its file name, `<name>.yaml`, which is no part of the version: never loaded or installed as a module, and stored with the version's source and counted in its digest. Where a change does not carry them, the publish refuses the example `example_not_run`, as before. The checker reads them beside the examples file.
- A backfill that replaces a value an object holds names the object under a notice of its own, `backfill_rewrites:<Type>.<attribute>`, beside `mapping:backfill:<Type>.<attribute>`, which still names every object a backfill writes, so a dry run tells a rewrite from a fill of an absent value (#41's comment, ADR-0231). A value a rename or a move carried counts as held, and so does a set, empty or not; an attribute the version adds, or whose type it changes, is filled.

### Changed, and may refuse what 0.7.0 accepted

- A change's draft whose source holds only files its examples read, each keyed `<name>.yaml`, is refused `invalid_input`, its `source` `malformed` (ADR-0232 decision 1). 0.7.0 drafted it, and its dry run refused it `check:schema`, so a draft refused now is one 0.7.0 could not publish.

## 0.7.0, 2026-10-25

A release before 1.0.0, as 0.6.0 was (ADR-0214), answering issue #41: one flow source, its migration kept in it, publishes over an empty store, a store at any earlier version, and one that took the change (ADR-0230), with the fixes found after 0.6.0. A store of 0.6.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step recording the release alone; a store of 0.5.3 takes 0.6.0's step first. A publish accepts what 0.6.0 refused where a migration's entry has nothing to act on, and a backfill kept in the source no longer runs at every publish, each listed under its heading below.

### Changed

- A version's migration may stay in its source, so one source publishes over an empty store, a store at any earlier version, and one that took the change (#41, ADR-0230). An entry with nothing to act on, a moved or retired type the installed version does not declare or holds retired, or a renamed attribute, a removed state or a removed member it does not have, is a notice, `migration_not_applicable:<key>:<name>`, naming the installed version, and changes nothing, where 0.6.0 refused the publish, `moved_type` or `check:names`. A retired type's objects stay retired. An entry that acts still covers every object, and a removed type, state or member holding objects still needs a mapping. The checker given `--previous` refuses such a mapping as before.
- A backfill the installed version's migration holds, its expression unchanged, runs no more, a notice, `migration_applied:backfill:<Type>.<attribute>`, so a backfill kept in the source runs once on a store, and again once its expression changes, where 0.6.0 ran it at every publish (ADR-0230 decision 4).

### Fixed

- A refused request's row in the attempt log names no object the store does not hold, in its `object_id`, its `reads` and a refused call's `call`. The row's read set named the request's own would-be object where its invariant read it, and a refused batch's row the objects the batch's earlier requests made, which the rollback left unmade; in a sandbox the next object took the id, so the row named another object. `request_values` keeps the inputs as the request sent them (ADR-0181 decision 2, `storage-schema.md` §6). 0.6.0 has this defect, and 0.5.3 has it for a single creation.
- The Flow Studio's runner backend, and the reference runner behind it, fit a backfill's and a move's given value to its attribute as the core does, and refuse one it cannot hold: a value of another kind, an amount in another currency, a duration or a time that is not one, a decimal past its digits, an integer that is not whole. The runner installed each as it came, where the core refused the publish, and a decimal it did not round left the object unreadable there.
- The Flow Studio's runner backend, and the reference runner behind it, follow an erasure up to the callers that passed the erased value in, as the core does, and record a `redact` event on each (`storage-schema.md` §9 step 3), where the runner walked down alone.
- The Flow Studio's runner backend, and the reference runner behind it, check a version that renames an attribute and moves a type, where its checker answered `500`: the rename's check reused the name of the version before's other types, which the move's rules then read.

## 0.6.0, 2026-10-25

A release before 1.0.0, as 0.5.0 was (ADR-0214), answering the two issues filed since 0.5.2: an atomic batch of requests (#30, ADR-0228) and a version moving a removed type's objects into types of its own (#31, ADR-0229), with the fixes its security review found. A store of 0.5.3, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step adding two columns, an event's `batch` and an attempt's `batch_index`, which an earlier event and row hold empty. A store of 0.5.2 takes 0.5.3's step first. A publish removing a type with live objects, and a backfill giving a reference another type's object, are refused where 0.5.3 accepted them, each listed under its own heading below.

### Added

- `/v1/batch` applies several requests whole or not at all, in order and in one transaction, each judged as it would be alone against the state the ones before it left (ADR-0228). The first refused ends it: its index and verdict are answered, and nothing of the batch applies but what any refused request keeps, its row in the attempt log and the numbers drawn. A batch holds at most 50 requests, measured against PRD C5, and takes an idempotency key of its own. It holds no change to the flow, no proposal and no request with a key of its own, and one reaching an evaluator applies none of it.
- `/v1/check_batch` answers what a batch would on the store as it stands: it runs the batch and rolls it back whole, keeping no event, no number drawn and no attempt row, so it holds the writer for as long as the batch would (ADR-0228).
- An event names the batch its request came in, by the batch's first event's position, `batch` on the wire and in the log's export, and a refused batch's attempt row the refused request's index, `batch_index` (ADR-0228).
- A version moves the objects of a type it removes into types of its own, `migration.moved_types`: a rename, a split by each entry's `where`, or a merge, each object keeping its id, its history and its version, with one recorded `migrate` event naming both types, its attributes given or carried and its state mapped, and every reference to it kept where the reference now names the type it enters (ADR-0229). `migration.retired_types` retires a removed type on purpose, with its reason.

### Changed, and may refuse what 0.5.3 accepted

- A publish whose backfill gives a reference an object of a type it does not reference is refused, `mapping_reference:<Type>.<attribute>`, naming the objects, as a move's attributes are, where 0.5.3 installed the reference on a PostgreSQL store and failed the approval on a file store, the value fitting a reference by its kind alone (`publish-and-import.md` §2). 0.5.3 has this defect.
- A publish removing a type that holds an object not in a final state is refused, `removed_type:<Type>`, naming those objects, unless the version moves them with `moved_types` or retires the type on purpose with `retired_types`, where 0.5.3 retired the type without a finding, its live objects taking no transition again (ADR-0229 decision 1). A retired type's objects are named in the report, `retired:<Type>`.

### Fixed

- An erasure follows a value its object's events passed on, into other objects and up to the callers that passed it in, by each step as the version that ran it declared it, where it read the installed version's: once a later version changed or removed the step, or moved the object's type, the copies the step made kept the value, on the object and in its events (`storage-schema.md` §9 steps 3 and 12). 0.5.3 has this defect.
- `/v1/declaration` of a type a version retired lists the transitions it still takes, its erasure alone, where it listed every transition of the version that last declared it, each of which a request is refused (ADR-0229).
- A rollback that fails gives its connection up, on both backends, and a begin on a connection whose transaction was never ended is refused, where a failed rollback's error was ignored: on PostgreSQL the next request's commit could have committed what the failed rollback left with its own writes. A PostgreSQL store given up is opened again at the next write; a file store is refused `store_connection_discarded` until a restart, a failing disk being the likely cause (ADR-0228, `operate.md`).

## 0.5.3, 2026-10-24

A patch release of 0.5.2 (ADR-0214): four fixes to what an erasure clears of an object's history, each a defect 0.5.2 has, and `ctutils` past RUSTSEC-2026-0385, which a PostgreSQL store's sign-in reaches. It refuses nothing 0.5.2 accepted. A store of 0.5.2, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that changes nothing in it but its release.

### Fixed

- An erasure clears what an object's earlier events wrote that was personal under the version they were written under, where a later version had dropped or retyped the attribute: the event that set it kept its value in `wrote`, though the erasure cleared its column and its inputs (ADR-0209). 0.5.2 has this defect.
- An erasure judges a value a migration wrote under the version the migration installed, where it judged it under the version before, which the migration's event names: a backfill's value, personal when written, was kept in the object's row once a later version unmarked or renamed the attribute, and in the migration's `wrote` once a later version unmarked, dropped, retyped or renamed it. A rename's carried value is not a write, and an erasure judges it as before (`storage-schema.md` §9). 0.5.2 has this defect.
- An erasure reaches a value renamed into an attribute the installed version marks personal in the events written before the rename, under the name they gave it, what each wrote, sent and corrected, and follows such a value into the objects it was passed to, where the events kept it under the old name though the erasure cleared the attribute (`storage-schema.md` §9). 0.5.2 has this defect.
- An erasure clears a correction's record of what it replaced and wrote with what the correction wrote, where a value personal under the version it was written under, then unmarked or dropped by a later version, was left in the record (`storage-schema.md` §9). 0.5.2 has this defect.

### Security

- Constant-time comparison is updated past an advisory published on 2026-10-23, a comparison that could branch on a secret value and so leak it through timing: `ctutils` 0.4.5 (RUSTSEC-2026-0385), through which a PostgreSQL store's SCRAM sign-in checks the server's signature. 0.5.2's binary carries the earlier `ctutils`.

## 0.5.2, 2026-10-21

A patch release of 0.5.1 (ADR-0214): a version whose backfill writes every object of a type approved in time that grows with the store, the flow format's schema published with each release, and a transition's own `deny` guard on `<attribute> is not null` accepted by both checkers as setting what its target state requires (ADR-0227), which a description 0.5.1 refused may now use and none it accepted is refused. A store of 0.5.1, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that changes nothing in it but its release.

### Added

- The flow format's schema is published with each release, at `https://github.com/rxdu/object_flow/releases/latest/download/flow.schema.json`, its `$id`, for an editor to complete and check a module outside the repository (ADR-0227).

### Changed

- A transition from a state sets what its target state requires by a `deny` guard of its own on `<attribute> is not null` among its condition's top-level `and` terms, where its effect neither clears nor assigns the attribute; both checkers accept it, and the finding names it as a way to meet the rule. A flow they refused may now pass, none they passed is refused (ADR-0227).

### Fixed

- A version whose backfill writes every object of a type is approved in time that grows with the store, where it grew with the square of the objects it wrote: three steps each sought every object's id in a list naming every one, now a lookup. On the six-year profile store, 108,616 objects, such an approval, which holds writes for its whole run, took 16.3 s where it took 32.5 s, and its dry run 10.2 s where it took 13.1 s; a version writing no object is as fast as it was.

## 0.5.1, 2026-10-21

A patch release of 0.5.0 (ADR-0214): certificate verification updated past three advisories, a deployment's new object ids made UUIDv7s as ADR-0018 and ADR-0077 decided, an id's form being opaque and so no promised outcome (ADR-0180 decision 6), and a restored file's refusal saying to restore the copy alone. A store of 0.5.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that changes nothing in it but its release, every id it holds kept.

### Changed

- A deployment's store, a file or a PostgreSQL database, mints each new object's id as a UUIDv7, `0192f1c4-7b2e-7a3d-9c41-5e8f2a6b0d17`, globally unique and opaque as ADR-0018 decided, where it minted `<type>-<n>`, unique in one store and naming its type; a sandbox's, where examples and tests run, numbers them as before, and a store upgraded keeps every id it holds. An id was never to be parsed (`wire.md`, Basics); a client that read a type or a number from one meets the new form (ADR-0226).

### Fixed

- A store file copied without its log and restored beside a later state's log, an empty database beside a log holding frames, is refused saying to restore the copy alone, as a restored store's other refusals say, where its start advised `--create`, which would take that log in.

### Security

- Certificate verification is updated past three advisories published on 2026-10-19 and 2026-10-20, a distrusted intermediate or bundled root that could be trusted: `rustls-webpki` 0.103.16 (RUSTSEC-2026-0382), which verifies a PostgreSQL store's TLS connection and an evaluator's HTTPS, and `webpki-roots` 1.0.10 (RUSTSEC-2026-0381), the roots an evaluator's HTTPS trusts; `webpki-root-certs` 1.0.10 (RUSTSEC-2026-0383) too, which the Linux build does not compile in. 0.5.0's binary carries the earlier `rustls-webpki` and `webpki-roots`.

## 0.5.0, 2026-10-21

A release before 1.0.0, as 0.4.0 was (ADR-0214), with the three issues filed since 0.4.0 fixed (#27 to #29), a metric's filter taking parameters, and a publish holding far less memory. A store of 0.4.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that changes nothing in it but its release, and on a file store a dry run and then the upgrade now run on one service, as `operate.md` has them (#27). An `unsatisfied` verdict gains an answer field, `inputs` (#28); nothing 0.4.0 accepted is refused.

### Fixed

- On a file store, an upgrade after its dry run on the same service, as `operate.md`'s steps 4 and 5 have it, upgrades the store, where it was refused `503 store_replaced` and the service then served nothing until a restart, telling the operator to restore a store nothing had harmed: the dry run's connection, the only one open on a store due an upgrade, removed the write-ahead log as it closed, which the service then took for one replaced under it (issue #27).
- `available`, `availability` and `check` judge the guards and invariants deciding them as a query judges its filter, each member as the type it belongs to declares it, and an input as its own transition declares it, where a name personal in any type or transition refused them to every caller without `reads_personal`: a guard on a room's own `name` once a contact's was personal, or on a room's own input `name` once a contact's `add` took a personal one (ADR-0220).
- `storage-schema.md` §8 and §11 say that an overlap invariant is enforced by the engine on both backends, at serialisable isolation, with no exclusion constraint on PostgreSQL, as ADR-0213 decision 7 decided; they said one was compiled (issue #29).

### Changed

- A publish holds far less memory at its peak: on a store of 36.6k objects its approval peaked at 305 MiB resident where it peaked at 833 MiB, the install's objects moved out of the simulation rather than copied, each object's spans held at their length, an object the version leaves as it was held once, shared, rather than copied for the simulation (ADR-0222), and the names an object's spans and write index repeat held once for every object a read gives (ADR-0223); a dry run likewise, 600 to 303 MiB, and faster, 3.8 s to 3.4 s. `operate.md` sizes a publish from these measurements.

### Added

- An `unsatisfied` verdict names the inputs its clause reads, `inputs`, in the order its transition declares them, on `request` and `check`, so a form marks the fields a guard refused as it marks an `invalid_input`'s: a rule over the days of a booking names both days, a generated `<attribute>_provided` its input, and a rule over no input, the engine's own or another object's, none (issue #28, ADR-0224).
- The Flow Studio's runner backend, and the reference runner behind it, read a metric's filter's parameters as the core does, where a metric read carrying `params` was refused `400` there, the studio's key list not holding the key the core's took (ADR-0221).
- A metric's filter names parameters, `:name`, whose values `/v1/metric`'s `params` gives, each read as the field of the metric's rows it is compared with is typed, as a query's are by its members since 0.4.0: a report of a month's transitions or a day's refusals states its days as data, where it stated them as offsets from the engine's clock (issue #24's rest, ADR-0221).

## 0.4.0, 2026-10-19

A release before 1.0.0, as 0.3.0 was (ADR-0214), with the five issues the operations platform's developer filed against 0.3.0 fixed (#22 to #26) and a read on PostgreSQL held to its deadline by a database that stops answering. A store of 0.3.0, a file or a PostgreSQL database, is upgraded by `/v1/upgrade`, a step that changes nothing in it but its release; a service started on one serves the upgrade alone until it runs (`operate.md`, Upgrading the engine). One change may refuse what 0.3.0 accepted, a sandbox's load of a flow the checker finds wrong, listed under its own heading.

### Added

- A query's filter names parameters, `:name`, whose values its body's `params` gives, each read as the member it is compared with is declared: a date, an instant, an object's id or a text stated as data, never written into the filter, where a day could be stated only as an offset from the engine's clock and every caller escaped its values (issue #24, ADR-0218).
- `only_via: [any]`: a transition taken only as another transition's consequence, by a `create`, a `call` or a cascade from any transition of any type, and refused to a direct request, so a module imported states it without naming the modules that import it, which it cannot (issue #25, ADR-0217).
- `/health` answers `503 store_stalled` when the store has not answered its read within 5 s, as when a PostgreSQL database stops answering without closing its connections, where `/health` waited on it with every other request and said nothing (the durability area on PostgreSQL, finding 3).
- An upgrade runs on a store on PostgreSQL as on a file: a release started on a PostgreSQL store at an earlier release serves `/v1/upgrade` alone until it runs, where it refused the store at its start, and the upgrade holds the store's lock, refused while another service writes it (the durability area on PostgreSQL, finding 6; ADR-0214 decision 3).

### Changed, and may refuse what 0.3.0 accepted

- `/sandbox/load` checks the flow first, its modules without their examples, and answers `{"loaded": false, "findings": […]}` for one the checker finds wrong, where it installed it and the first request reaching what the checker names faulted `500`; `"unchecked": true` installs it as written, on the core's service and the Flow Studio's alike (issue #26).

### Fixed

- A query's filter and order judge a member personal as the type it belongs to declares it, the queried type's or the one a path or an aggregate reaches, where a member was personal by its name in any type, so marking a contact's `name` personal refused ordering rooms by their own `name` (issue #23, ADR-0219).
- A type's own member named `type`, `recorded_by_kind`, `actor_id`, `intervals`, `transitions`, `attempts` or `labels`, members an object answers by a path, is read as the type's, where the object's shadowed it in every expression and a guard on a counter named `attempts` was silently false; the checkers note the hidden member, `hides_member` (issue #22, ADR-0216).
- On PostgreSQL, a read is answered `503 read_timeout` at its deadline by a database that stops answering with its connections open, frozen or stalled on its disk, where it waited with the database past its deadline, as did every new connection's making (the durability area on PostgreSQL, finding 3; ADR-0215). The facade calls `tokio-postgres` itself, which the `postgres` crate wrapped, and the `postgres` crate leaves the tree; writes still wait for the database.
- On PostgreSQL, an erasure's rewritten payloads keep their keys in the order the engine wrote them, where they came back in `jsonb`'s order, the shortest key first, on `/v1/history` and every read of the log; and an erasure writes each row it rewrites once, where it wrote an event once for each personal value in it, every version holding the rest until the housekeeping (the personal-data area on PostgreSQL, records F6).

## 0.3.0, 2026-10-18

A release before 1.0.0 (ADR-0214): what the first deployment, the operations platform, runs while it is built, on SQLite or on PostgreSQL. 1.0.0, from which ADR-0180's promise binds, follows a working operations system, after ADR-0204's soak and confirming review; until then a 0.x release may change `/v1`, each change listed here, and every release carries an upgrade from the one before. Stores made by development builds since 0.2.0, which named their release 1.0.0, are not opened by this release: make them again.

### Changes to what 0.2.0 answered

- The checker notices an optional attribute of an owned type that nothing writes, so it is always absent (`unwritten`, D557).
- The checker notices an assignment whose value can be absent through an optional it never tests, which refuses its request `value_in_range` (`absent`, ADR-0201 decision 7), other than a plain read moved into an optional attribute.
- The `undecided` notice says the invariants or conditions it could not decide are still enforced, and how to bring them within the bound.
- An inline value cut at a comma is named as one where it holds an apostrophe, or where two are cut in one mapping, where the schema's raw message was given.
- A member read through a reference that its type does not declare is refused by the checkers, where it was accepted and a guard reading it refused every request (D695).
- A mirror's `imported_at` is withdrawn: the checkers refuse reading it, and keep the name (ADR-0210 decision 3).
- An erasure redacts on the erased object's own events an input they passed into another object's personal attribute, and nothing it flowed into (ADR-0210 decision 4).
- A refused request's attempt row records, under `effect`, what its effects read before they stopped (ADR-0210 decision 5).
- A request creating an object of a type the installed version does not declare is answered `unknown_type`, naming the type, where 0.2.0 answered `unknown_transition`; its remedy is `unreachable_from_here` where no version is installed (ADR-0210 decision 6).
- `scripts/profile/load.py` plays Gate P's readers at the profile's pace, `--stress` back to back (ADR-0210 decision 1).
- A metric over objects read with `over` reads only the objects whose own time or date falls in the window, by its column, where it read every object of the type (ADR-0210 decision 2).
- A deployment's store may be a PostgreSQL database, `--store postgresql://…` with its password from `--store-password-file` or `OBJECTFLOW_STORE_PASSWORD`, over TLS where `sslmode=require` asks, one service writing it; SQLite stays beside it, and the whole suite runs on both (ADR-0213). An erasure on PostgreSQL vacuums what it rewrote; `operate.md` says what backups and the write-ahead log keep.
- An invariant's scan of a type leaves out the object written, as ADR-0061 decision 1 has it, in both backends: a rule that no two live bookings of a room overlap refused every booking, the first included, since a booking overlaps itself (D696).
- A refusal by an invariant whose scan the core narrows by an index names what the scan selects alone, where it named the values its `where` compared too, the room of a booking (D697).
- A read, `referenced`, answers which of the file hashes given the store still holds anywhere it keeps a value, so an application deletes the bytes of the rest after an erasure; nothing told it which bytes an erasure had freed (ADR-0211 decision 1).
- Each class an import's dry run reports says what excluding it would uncover, `uncovers`: the reference classes its exclusion would add, followed through references to a fixed point, each with its count, where those classes appeared only in the dry run after the decision (E24, ADR-0212).
- A satisfied verdict names each object its request created, `created`, in the order made, its own first where it is a creation, in both backends; a transition whose effect creates answered its own object's id and nothing of what it made (E16, ADR-0211 decision 3).
- A second pending proposal from the same proposer, of the same transition on the same object, is refused `unsatisfied` `proposal_pending`, remedy `dependent`, naming the pending one, where 0.2.0 filed it; a flow's condition may no longer be named `proposal_pending` (ADR-0211 decision 5).
- Each event's payload records what it wrote, `wrote`: each attribute of its object it changed, with its value after and `null` where it cleared one, so a fold of an object's events reproduces its row, where only the inputs were recorded (D692, ADR-0209). An erasure redacts a personal value there as in the inputs, and `export` omits it. Events recorded before hold no `wrote`.
- A plain read of an absent value, a name or a path, assigned to an optional attribute clears it, as `clear` does, where 0.2.0 refused the request `value_in_range`; arithmetic on an absent value, and an absent value assigned to a required attribute, are still refused (ADR-0209 decision 5).
- The checker types a computed argument of a `call` or a `create`, refusing one of another kind than its input, an int passed to a time or an amount to an int, which the engine refused when run (the differential battery).
- The service refuses an option given where a value belongs, naming both (`--store takes a value, and is given the option --create`), where `--store --create --create` made a store file named `--create` and served it.
- A set input with a `null` element is refused `wrong_type`, where it reached the store and the service answered `500` naming the store's constraint; an import with one reports it as a class, `is not of its type` (the differential battery).
- A metric's `min`, `max` or `median` over dates is answered as a date, where it was the day's seconds as an integer, and a date less a date in a metric is a duration; the checker refuses a time or a date multiplied or divided in a metric's value, which the engine did not run or answered as seconds (the differential battery).
- The checker refuses a scalar written to a set attribute or a set to another, a state or a category written to an attribute, a division by a literal zero, a date moved by a literal part of a day, and an integer and a decimal literal written where the literal's places do not fit, each of which the engine refused when run (the differential battery). The Flow Studio's sandbox refuses such writes as the engine does, where it held them.
- An integer 0 times a duration or an amount is its zero, where the engine answered `not_run` (`i * du` with `i` 0, `m * 0`). The checker types a set of values, refusing one added, multiplied, ordered, negated or taken as a condition, and refuses an order over states, each of which the engine answered `not_run` (the differential battery). The Flow Studio's sandbox refuses a date moved by part of a day, writes a date's difference as a duration and an `if`'s literal 0 as the engine does.
- The checker refuses a member function called on what does not have it (`held` on an object, `entered_at` on a text), the intervals of a member its type does not track, and `entered_at` or `time_in` given a literal, each of which the engine answered `not_run` (the values audit's K-8).
- The checker types a metric's value: an aggregate over a text, a boolean, an enumeration's member, an identity or a state, a sum of times, and a sum or difference of a decimal and an integer or of two scales are refused at publish, where the engine answered `not_run` (the values audit's M2). A flow that published such a metric is refused; write `sum(o.w) + 1.00` for `sum(o.w) + 1`.
- The Flow Studio's sandbox writes a year below 1000 with four digits, reads a derived `this.intervals` or `this.transitions` as the engine's rows, writes a category by its name, and types an `if` by the branch it takes, where each failed or differed from the engine (the values audit's R7 to R9).
- The checker refuses `min` or `max` over an enumeration's members, which has no order and which the engine answered `not_run` (the values audit's R4); the Flow Studio's sandbox refuses a duration, a time, a decimal or an amount past what the engine holds, as the engine does (R5).
- The Flow Studio's sandbox rounds a quotient where the engine does, so a derived quotient that does not terminate is read, where it failed `500`, and a sum of a decimal and an integer reads as a decimal (the values audit's R1, R7).
- The checker refuses a loop over what is no collection, and an element added to or removed from a set that does not fit its elements' type, which the engine answered `not_run` or refused when run (the values audit's K-10).
- An import refuses a key a batch, an object, an `entered` time, a legacy entry or interval, a sequence's raise, or a disposition's class does not take, `400` naming it, a misspelt `sequence` having raised no sequence, where a misspelt key was read as absent and its value dropped without a word.
- The checker refuses a metric's value holding a comparison, a connective, `not`, `if`, `in`, a row's member outside an aggregate, a call of what is no aggregate, or an aggregate over the rows within another, which the engine answered `not_run` (the values audit's M2).
- The checker refuses an aggregate over what is no collection and over a literal whose elements share no type, and gives an element of a set of values its set's type, so `sum` over strings is refused; each was answered `not_run` (the values audit's K-10).
- The checker refuses a name or member that resolves to no value: an enumeration's name where a value goes, a name naming nothing, a type's member that is none of its states, a member of a plain value or of a state besides `category`, and a metric's own `count(where …)` outside a metric, each of which the engine answered `not_run` (the values audit's K-9).
- The checker types date and time arithmetic as §8.3 says, refusing a duration plus a date, a date mixed with a timestamp, and any product or quotient of a time or a date, which the engine answered `not_run` (the values audit's K-1, K-2).
- The checker refuses an enumeration ordered with `<`, `<=`, `>` or `>=`, a negative of what is no number, amount or duration, and membership in a single value, which the engine answered `not_run` (the values audit's K-4 to K-6).
- The checker refuses a call of a function the language does not have, such as `abs`, `round`, `coalesce` or `max(a, b)`, a function given other than one argument, and an unknown member function, each of which published and was answered `not_run` (the values audit's K-7, K-8).
- A step or argument that is exactly `actor.principal` skips its write where the request names no principal, as one that is exactly an unsupplied optional input does, where the request was refused `value_in_range` (D687).
- The checker types `actor.id`, `actor.kind` and `actor.principal`, so `"by " + actor.id` is refused at publish, where the engine answered `not_run` and the reference runner joined the strings; and it refuses a metric's `count` of an expression, which the engine answered `not_run` (D687).
- The checker refuses a `create`, or a `call` whose target names its type, into an `only via` transition from a transition the list does not name, which published and was refused when it ran (check 13's converse, the write path audit's R-05).
- The checker refuses a duration literal past 64 bits of seconds and an `int` divided by a `decimal`, which the engine answered `not_run`; a reader's filter holding such a duration is refused `malformed_filter` (ADR-0202 decision 8).
- A flow description holding a character outside YAML's printable set, such as U+FFFF or DEL, is refused at its line, where the engine's checker read it; and one whose escape makes a surrogate is refused by both checkers, where the reference checker crashed (the values audit's C2).
- An `int` literal past 64 bits is refused at publish (check 24), and a reader's filter holding one is refused `malformed_filter`, where it was read as a decimal (the values audit's L3).
- A collection is a set: `{1, 2} == {2, 1}` and `{2} == {2.0}` are true, `{1, 1}` holds one element, and `x in {a, b}` is `unknown` where `b` is unknown and `a` is not `x`, so `not (2 in {1, code})` no longer holds with `code` absent; a literal holding an unknown element is `unknown` elsewhere (the values audit's A8).
- The checker refuses `changed_since` given anything but an event, such as an int, which the engine read as a position in the log (the values audit's G7).
- The checker refuses `avg`, `median`, `percentile` and the time buckets `day` … `year` in an attribute's or an input's default, a `create`'s or a `call`'s inputs, a loop's `where` and a migration's backfill, as check 56 says ("outside a metric"), where it refused them only in a derived attribute, an invariant, a condition and an effect's `set`, `add` and `remove` (the values audit's G8). A flow that wrote one there no longer publishes.
- An input a create or a call passes into another object's personal attribute is personal on the caller's request too: `export` omits it from the caller's event, a refused attempt withholds it, and a request's digest masks it, where it was exported and kept in clear (caller taint, found probing the write path audit's last minor). What an erasure reaches through such an input is unchanged.
- A publish changing an attribute's type names, in its `type_changed` notice, each object holding a value it sets aside, and gives each a `migrate` event naming the change, where the notice said nothing was affected and the objects' histories said nothing (the audit's write path A-06).
- `declaration`'s and a publish report's `person_dimensions` mark a metric dimension reading an `identity` copied into an observation, as one on the type's own objects is, where it was left unmarked for the gateway (the audit's personal data R8).
- A part's `taken_by` that its whole's cascade breaks is refused with the remedy `delegable`, as through a call, where it said `unreachable_from_here`, telling an agent the request could never be done rather than to hand it to a person (the audit's write path A-04).
- A satisfied `check` names no `events`, and a creation's no `object_id`, each in the verdict's `not_computed`, where it named the positions and the id its simulation took, which the next real request was given for something else (the audit's write path A-05).
- The service sample's two examples that publish version 2 over version 1 moved to `service-migration.examples.yaml`, a file no change carries, since a publish step reads its files beside the examples file and a publish refused them `example_not_run`; `service.examples.yaml` now publishes with its module, as every shipped sample set does, which a deployment test holds (the guides' audit G-18).
- An event read by `history`, `events` or `pull` answers its `object_seq` and `source`, which it listed as not computed while `export` answered them (the guides' audit G-96). `/health` in a sandbox answers `writer_held_seconds` as `0.0`, as a deployment's fraction; a cursor sent as a number, and an operation asked by another method, are told what they take. A change drafted without its `source_ref` or `source` names it `missing`, not `malformed`. The guides' example identities are opaque, `u10442`, and the start's note on a log beside a restored copy says how to restore again.
- One object's rules reading its own transitions, attempts, declaration version or an observation collection read each by an index, never the whole log, attempt log or kind, and such a `get`, `availability` or `check` waits among the objects' reads; a `get` reads its object's last event alone for its version; a proposal's last verdict reads its approvals' attempts by index (the audit's cost B1, B11, B14; ADR-0205 decision 12).
- Metrics over attempts and attempt counts read their family's attempts by type, merged by key and stopped at the read's deadline, never the owner type or the whole attempt log; one over transitions reads the family's events by their index a page at a time (B3 to B5). `export` of an observation kind or a type's labels reads a page by an index on each record's last event, and `.attempt_counts` comes a day at a time to its limit and 8 MiB, where each read the whole log, or answered every day in one page (B12, B13).
- A read stops at its next step when its client goes, giving back its slot (D656, ADR-0205 decision 16); an urgent cut of the `-wal` bars every pool before waiting, and stops only the reads of a pool that did not drain in its moment (E4, decision 14).
- A store the service finds lost, its file or `-wal` replaced or removed, its file written over, or a read or a write meeting SQLite's words for a corrupt file, is served no more until a restart: every later read and write answers `503` `store_unreadable` or `store_replaced`, and the stop skips its checkpoint, where writes went on answering `200` into a log no start would read (ADR-0205 decision 8, D688).
- The `.intervals` export retracts a row a later commit deleted or moved, a correction merging it into the span before it or a version renaming or retyping its member, with a line `{"retracted": true, …}` at that commit's cursor, and gives each row its `entered_position`, so a consumer folding rows by their key holds what the store holds (ADR-0205 decision 9).
- A start binds its addresses before it touches the store, so one refused for a busy address changes no file; checks a store due an upgrade before the upgrade writes it; cuts back at its first look a log a killed process left, so an erasure's truncation due at the kill happens; says the restore's advice only beside a log holding frames; and a stop whose socket is gone stops all the same. `acknowledge` waits out another process's lock as a request does, and is refused `stale` past its retries, where it answered `500`. The start's note on a log beside a restored copy says how to restore again, where following it left the restore undone.
- A store started from a backup's copy, marked as `operate.md`'s backup commands now mark each copy, hands out no object number, event position, transaction or flow number the live store may have handed out after the copy: it advances each past the most it recorded in any period as long as the copy's age, doubled, says so at its start, and records the gap in `of_restore` (ADR-0207, the audit's durability B4). The store's release is 1.0.0; the upgrade from 0.2.0 adds `of_restore`, and restores a marked copy before it records its act. The backup commands open the store read-only, so a mistyped path is refused rather than copied empty.
- An erasure of an actor whose identity is personal replaces it in every copy, in any case of its letters (ADR-0205 decision 6): sets, a proposal's inputs and events, a refused request's attempt, a guard's consulted key, a correction's record and the approver of a version. A consulted argument of type `identity` is written `(personal)` there.
- An erasure records a `redact` event on each label whose note it removes, and on an object erased before whose history it redacts. A refused `publish` writes an attempt.
- Where an actor type marks its identity personal, a metric's rows name each actor by its object, never its identity.
- A dropped type keeps its erasure, and its objects stay readable after a restart, where they answered `500` (D690). An object a later erasure redacted no longer counts as erased itself (D691).
- A quotient written to a decimal is computed exactly and rounded once at the target's scale, half to even: `total / 3` with `total` 10.00 writes 3.3333 into a `decimal(12,4)`, where 0.2.0 wrote 3.3300 (ADR-0205 decision 1).
- A decimal literal combined with a wider decimal takes its scale, as `declaration-syntax.md` §8.1 says: `2.5 / w` with `w` 10.00 is 0.25, where it was 0.2.
- The body of `any`, `none` and `count` is a condition each element meets: `any(f in flags: f)` over `[false]` is false, where it was true, in both backends.
- Two decimals, and two rationals in a metric, compare exactly at any scale. Where they did not align within 128 bits, 0.2.0 compared them by sign alone, so `0.000…01 == 1000000000` held, and a metric compared them as floats.

### Changes that may refuse what 0.2.0 accepted

- A request's text holding U+0000 outside an input's or an attribute's value, or a name past 1 KiB (an actor's id or principal, a type, a transition, an object's id, a legacy or an idempotency key), is refused `400`, on both backends, where SQLite stored it and PostgreSQL answered 500 (the records area on PostgreSQL, F4 and F5).
- On PostgreSQL, a version whose generated names would pass the 63 bytes PostgreSQL keeps of a name, and a value of a unique, indexed or identity attribute past the 2,704 bytes an index's entry holds, are refused `409`; SQLite takes both (F1, F4).

- `declaration` with no `type` is refused `400`, where it was read as a type with no name and answered `404`; `wire-v1.json` now records each operation's required keys, which a test sends each request without (the guides' audit G-93).
- A sandbox refuses `--busy-timeout`, which is a deployment's; its clock moved by `advance` and `set` at once; and an evaluator stubbed with an answer other than `satisfied`, `unsatisfied` or `unanswered`, in both backends (the guides' audit G-46).
- A metric's filter is refused `malformed_filter` past a query filter's bounds: more than 256 terms, aggregates nested more than two deep, a set of more than 1,000 members, or a metric called within it, where 0.2.0 ran it to the read's deadline (the audit's cost B6, ADR-0205 decision 15).
- `subscribe` is refused `invalid_input` where its filter selects nothing of the installed version or its durations make no sense: a `target_type` no type has by its exact name, a transition no selected type declares, a duration not positive, or a `dead_after` before its `lagging_after` (ADR-0205 decision 10, D689). A store due an upgrade that fails SQLite's quick check is refused at the start, where 0.2.0 upgraded it.
- A cursor in the gap a restore skipped is refused `invalid_cursor` by `pull`, `export` and `acknowledge`, where 0.2.0 honoured it once the log passed it and passed over the events written since (ADR-0207, the audit's durability B5); and an `.attempt_counts` cursor naming a day not over, or one a restore recounts, where 0.2.0 answered nothing until then (V5).
- A read that selects by a personal value is refused `personal` unless its body sets `"reads_personal": true`, whoever asks (ADR-0206). That covers:
  - a query's filter or order;
  - a `lookup` by a personal identifier;
  - `available`, `availability` and `check` decided by a guard or an invariant reading one;
  - a metric's filter and its binding of a dimension that names a person.

  0.2.0 answered a person's, a service's and the operator's, and refused only an agent's query, by its kind. Where an actor type marks its identity personal, every value of type `identity` counts. A request's refusal by a personal value names its holder only with the opt-in.
- An actor's identity is written only at its creation, refused `identity_unchanged` after it, and by both checkers at publish (ADR-0205 decision 5).
- A version adding a type whose ids would name an identity an actor holds is refused `identity_shadowed` (D669). An actor string naming both an object and another actor's identity names no actor.
- A key replays only the request it was first sent with: a different personal value is `key_reused`, and once an erasure removed what it sent, so is every request under it, a key 0.2.0 recorded included (ADR-0205 decision 3).
- `type` beside a proposal's or a change's id is held, refused `not_found` outside its family, and a proposal of either's transitions is refused `not_proposable`.
- More routes are refused:
  - `whole_open` refuses an effect moving a part, and a creation placing one, into a finished whole;
  - `not_erased` reads a step at any depth;
  - `only_via` holds through a call, a creation and a cascade;
  - an import is refused when its writes break an invariant of an object it does not place.
- Both checkers refuse:
  - a sequence scoped by a personal attribute;
  - an identifier format reading one;
  - a metric reading a value of type `identity` where actors' identities are personal;
  - a transition other than a creation or an erasure writing an actor's identity.
- An arithmetic past its type's bound is never unknown (ADR-0205 decision 2). That is an integer past 64 bits, a decimal or an amount past its digits, a date moved by part of a day, or a time past the calendar.
  - A guard, an invariant or a loop's filter reading one refuses the request `value_in_range`. An invariant held on one and admitted the write it should refuse, and a loop dropped the element.
  - A `get`, a `query` or a `metric` meeting one is refused `value_in_range`, naming the object and no value. A derived value was answered `null`, and a filter left the object out of its matches and of their negation.
  - A division by zero stays unknown, and only the side of an `and` or an `or` that does not decide refuses nothing.
- A value an effect, a default, a creation's argument or a backfill writes is held as its attribute's type holds it (ADR-0205 decision 1):
  - An integer written to a decimal is written at its scale. A store 0.2.0 wrote may hold `5` read as `0.05`, and the upgrade cannot tell those from values written so.
  - A decimal written to an integer is written only where it is whole. 0.2.0 stored `10.50` as `1050`.
  - A value of another type is refused `value_in_range`. 0.2.0 wrote it: an amount's currency relabelled, text into a number, and a date into a time column that left the object and its type's queries unreadable.
  - A backfill writing one refuses the publish.
- An `add` or a `remove` of an absent value is refused `value_in_range`, as a `set` of one is, where it answered `501 not run`.
- Both checkers refuse at publish, by the type their typing infers (ADR-0205 decision 1):
  - a write of a value of another type than its target's, such as a decimal computed into an int or an int into a string, where only a value whose kind was plain to see was checked;
  - a write that would round a decimal to fewer places unless it is a product or a quotient, as §8.3 says;
  - a number literal in a sum or a difference with more places than the decimal it is combined with;
  - an amount with more places than its currency's minor unit, or in a currency the engine has no minor unit for;
  - a duration literal that is no whole number of seconds;
  - a `count` whose body is no condition, `count(a in T: a.n)`, as `all`, `any` and `none` already were;
  - `time_in` naming no state, or `entered_at` neither a state nor a tracked member, in a derived attribute, an invariant, a uniqueness condition or a backfill, as check 58 already refused them in a transition's guards and effects.

  At run time a write that would round its decimal is refused `value_in_range`, and each literal and each such `time_in` is not run, where 0.2.0 rounded them or answered `0 s`.
- A metric over objects reaching a personal value through a reference or a derived attribute, `d.owner.name` or `d.owner_name`, is refused in both checkers, and a metric read's filter on a derived attribute reading one is refused `personal`; `pull` refuses a cursor past the log `invalid_cursor`, as `export` and `acknowledge` do (sixteenth production review, ADR-0203).
- An identity shaped as an object's id in any case of its letters, `Staff-2` as `staff-2`, is `malformed`, in both backends; a query by an actor the store does not know is refused `personal` where its filter or order reads a personal member, as an agent's is; a date moved by part of a day has no value, so an effect writing it is refused `value_in_range`, in both backends, where it answered `501 not_run`; a build of the engine from outside the repository stops unless `LIBSQLITE3_FLAGS` holds `-USQLITE_ENABLE_MEMORY_MANAGEMENT` (fifteenth production review, ADR-0202).
- A derived attribute whose reads go more than 64 deep, each reading the next, is refused `order` in both checkers, its first link past the depth named, and a read past it in a version installed before is `not_run`, where a chain of 9,500 that both checkers accepted answered all past the 65th as null; an agent's query whose `filter` or `order` reads a member marked personal is refused `personal`, as a metric's filter is; an assignment whose arithmetic has an absent operand refuses its request `value_in_range`, in both backends, where it answered `501 not_run`; an import's entry time for a dimension its type does not track is refused, where it was taken and dropped; a `--socket` path past 107 bytes is refused with the arguments, before `--create` makes a store (fourteenth production review, ADR-0201).
- A request naming a `type` beside its `object_id` is refused `not_found` where the object is of another family, and each write tool names the `request` it is sent as; `--max-connections` past 4,096 is refused at start; a publish preview's `expected_version` is an integer (thirteenth production review, ADR-0200).
- What an expression unfolds to counts the derived attributes of the modules it imports, so a doubling chain split across modules is refused by its first link past 10,000 reads; a request taking more than 64 transitions each caused by the one before is not run, where it overflowed the stack (twelfth production review, ADR-0199).
- An expression unfolding to more than 10,000 reads of derived attributes, each counted as often as it is made, as `d1: d0 + d0` on to `d13`, is refused `order` in both checkers before any later check reads its module; a decimal an effect writes past its digits refuses its request `value_in_range`, where it answered `501`; a dry run's checks past `--dry-run-timeout` answer it late, as its impact did (eleventh production review, ADR-0198).
- A derived attribute that reads itself through a reference, `parent.depth + 1` on a type whose `parent` is itself, is a cycle both checkers refuse, and an identifier's `{n:<width>}` is at most 20 digits; an agent's `submit` of another's draft is refused `publish_taken_by`, in both backends; `target_version` on any request but a proposal's `approve` is a `400` (tenth production review, ADR-0197).
- On a change another actor drafted, only an actor that may approve the next version may revise, reopen, refresh, withdraw or reject it, refused `invariant_violated`, `publish_taken_by`, `delegable`, in both backends, where an agent moved on a person's change; a request of a change's `publish` is `not_requestable`, naming `publish`, where it answered `501`; a query's `order` names at most 8 keys and its `fields` at most 256, each once, else `400`; an evaluator token holding a control character is refused at the start (ninth production review, ADR-0196 decisions 5, 7 and 9).
- Where no module declares `publishing.taken_by`, an agent's approval of the next version is refused `invariant_violated`, `publish_taken_by`, `delegable`, and any other kind's taken, in both backends, where the agent a version declared approved its own change; a request's `actor`, on every route that takes one, is an object of an `id` and a `principal`, else `400`, in both backends, where a read took one of any JSON type (eighth production review, ADR-0195 decisions 4 and 7).
- An identity holding a blank braille pattern, U+17B4 or U+17B5, a private-use character or a noncharacter is `malformed`; an import batch naming a kind of actor other than `human`, `agent`, `service` or `unknown`, or an actor past 64 KiB or breaking an identity's rules, is refused and writes nothing; a metric read keeping a dimension twice is a `400`; a query filter giving `and`, `or`, `implies` or `not` an operand that is no boolean is refused `malformed_filter`, where `title == "x" and title` answered an empty page (seventh production review, ADR-0194 decision 6).
- An identity is not empty, holds no whitespace at its ends nor any but a space within, no character that shows nothing, a variation selector, a combining grapheme joiner, a Hangul filler, a tag or a separator among them, and is not shaped as an object's id, `<type>-<number>`, else `malformed`; `identity_taken` compares identities without case; and an import may not admit `identity_taken`; in both backends, where each made another actor than the one it showed (ADR-0192 decision 6).
- `history` answers pages, at most `limit` events, 100 unless asked, with the `cursor` of the next, its legacy entries on the first, where one object's history answered 164.6 MB at once; `history` and `events` wait their turn in a pool of their own, `objects` (ADR-0192 decision 5, ADR-0195 decision 5).
- A query filter calling a metric, or holding more than 256 terms, is refused `malformed_filter`, where a metric per object and an `or` of 10,000 comparisons ran to the read's deadline (ADR-0192 decision 3).
- A proposal's `reject`, and its `withdraw` by any but its proposer, are held to the kinds of actor the proposed transition's `taken_by` names, refused as approving it would be, `invariant_violated`, `<transition>_taken_by`, `delegable`, in both backends, where an agent could reject what a person proposed (ADR-0191 decision 1).
- Money an effect writes past what an input holds, eighteen digits at its currency's minor unit, refuses its request `value_in_range`, in both backends, where an amount no request could send back was stored; a metric's `over` and a diagnostics' `window` are a positive duration, else `400`, where "-5 days" answered an empty page (ADR-0191 decision 3).
- An actor's identity names one actor: a creation or a write giving an identity another actor holds, of any type whose objects are actors, is refused `invariant_violated`, `identity_taken`, the holder named first, in both backends, where an agent issued a person's login was taken and the first made of the two answered for both; an identity holding a control, zero-width or bidirectional formatting character is `malformed`; and no module's invariant may be named `identity_taken` (ADR-0190 decision 4).
- A query filter nesting aggregates more than two deep, or writing a set of more than 1,000 members, is refused `malformed_filter`, where six nested aggregates ran past 30 s and a set of 10,000 values took 7.8 s, each holding a read's slot (ADR-0190 decision 3).
- A flow's source holding a bidirectional control or an invisible formatting character is refused, a `yaml` finding at its line, in both checkers, where a source could read otherwise than it shows (ADR-0190 decision 9).
- A body naming a key twice is `400`, where the last one won, a second `actor` changing who was recorded; `events` takes each position once, a repeat `400`, where one position named a thousand times answered 201 MB, in both backends (fifth production review, ADR-0190).
- Reads wait their turn in three pools: worklists (`query`, `available`, `pull`) and analytics (`metric`, `exceptions`, `diagnostics`, `export`), each at most `--max-reads` at once, and a change's dry run, a submit's, a preview's or a check's, one at a time; a `submit` or `refresh` of anything but a `DeclarationChange` takes no slot, where a claim's submit waited up to 29 s behind metrics and was refused `503`, and a worklist waited behind them too; four concurrent submits of a change peaked at 6.2 GB and six checks of one at 9.3 GB (fifth production review N-1, DRYRUN-MEMORY, ADR-0190).
- An effect writing a date or a time past the calendar, 0001-01-01 to 9999-12-31T23:59:59Z, refuses its request `value_in_range`, and a date moved past it has no value, in both backends, where `ends_at + 30 days` from the legacy "no end" 9999-12-31 stored year 10000, which no read took back, so its object, its type's scans and every later change of the flow answered `500` for good (fifth production review BRICK, ADR-0190).
- An import refuses a record's creation, entry into a state, interval or silent span after the import, as it refused an occurred time, and any of its times before 1900-01-01, a legacy system's empty date, where one in 0001 skewed a metric for good (fourth production review).
- A money input is a currency, one space and an amount, and a decimal one its digits, with nothing around them, as a date is read: `"USD  1.00"`, `"USD 1.00 "` and `" 1.00"` are `malformed`, in both backends, where they were taken (fourth production review).
- A query filter calling an evaluator, reading the request's `actor`, `inputs` or `this_event`, or dividing by a literal zero is refused `malformed_filter`, where it answered an empty page, and one with a literal past its type's range, where it answered `501` (fourth production review).
- `acknowledge` refuses `invalid_cursor` a cursor below 0 or past the log's last, where any integer was taken and one past the log skipped every later event; `export` refuses one past what the store has handed out, where a forged one answered an empty page for ever (fourth production review).
- An agent's generated tools offer a transition only where its `taken_by`, or its type's, names `agent`, and any other only for proposing where it is proposable: an agent held to its tools takes only what the flow names it for, where it was handed every transition a flow left open; the wire is as the flow says (ADR-0189). A flow whose agents take transitions names `agent` on them, as `reimbursement.yaml`'s `suggest_nature` now does.
- The reads that grow with the store, `query`, `available`, `metric`, `exceptions`, `diagnostics`, `pull`, `export` and a change's dry run, run at most `--max-reads` at once, 4 unless given, a read waiting its turn within its deadline and answered `503 read_timeout` past it, where any number ran at once and 32 metrics on six years took 3.3 GB (ADR-0189).
- The operator's retirement is refused `not_requestable`, as its creation is, where it was irreversible (ADR-0184).
- An import batch's `sequences` raise only a sequence a module declares, with a `last` that leaves it a next number, else the batch is refused, where `last` = i64::MAX was stored wrapped and stopped every write for good; a store an earlier release left so takes every write but a creation minting from that sequence, refused `value_in_range` (D607).
- A flow may declare who approves its versions, `publishing: { taken_by: [human] }`: read from the installed version, it refuses an approver of another kind `invariant_violated`, `publish_taken_by`, `delegable`, the store's operator always excepted; modules of a version that declare it differently are refused by both checkers; the samples declare `[human]` (ADR-0187 decision 1, third production review AGENT-APPROVE).
- A string value holds at most 64 KiB in UTF-8, past which an input or an import's value is refused `out_of_range`, alike in the reference runner; `/health` answers `503 disk_low` below 64 MiB free on the store's volume (ADR-0188).
- A `decimal(p,s)` holds `p` digits, as the syntax says: an input past them is refused `out_of_range` and an effect's write `value_in_range`, alike in the reference runner, where 18 were taken whatever `p`; an `idempotency_key` holds at most 256 bytes and a request's `context` 16 KiB, past which they are `400` (third production review, minors).
- A store whose file fails SQLite's quick check does not start, where a copy restored beside another state's `-wal` answered health while its reads failed; a prune where the service has no retention for it is refused `no_retention`, where it said `inside_retention`; an upgrade asked of a store with none due is refused to anyone but an operator (`409`) (third production review).
- A date or a timestamp is read as RFC 3339 writes it, each field its digits exactly and the year 0001 to 9999, at UTC: a space, a sign, a one-digit month, a year past 9999, the year 0 and the offset `+0000` are refused `malformed`, alike in the reference runner, which took a one-digit month and any offset.
- A request's own `principal` is read, typed and checked as the actor is, a principal naming no one refused `actor_known`, where it was taken and dropped; it and `actor.principal` must agree (third production review PRINCIPAL).
- A change's dry run that passes `--read-timeout`, a `submit`'s or a `publish` preview's, is answered `503 read_timeout` and records nothing, where a submit's was computed again under the writer's lock and a preview held the writer throughout (third production review PUBLISH-SCALE, D604).
- An effect whose arithmetic of present values has no value, an integer past 64 bits, a negation of the least or a division by zero among them, refuses its request as the generated clause `value_in_range`, `unsatisfied` with the remedy `unreachable_from_here`, naming the object, where the core answered `501 not run` and the reference runner stored the value; a condition may not be named `value_in_range` (ADR-0185, production review F5). The least integer leaves the wire as a string, as every integer past 2⁵³ does, where a release build sent it as a number (D601).
- `events` takes 1,000 positions at most.
- A file that holds something other than a store, another application's database among them, is refused with `--create` too, where it was given the store's tables and served.
- A description nesting its collections deeper than 64 levels is refused, a `yaml` finding, where 300,000 levels aborted the service (D598).

- A deployment's store path that holds no store, absent or empty, is refused unless the start gives `--create`, so a mistyped path is never served as an empty store (ADR-0183 decision 3).
- `dry_run` and `propose` take `true` or `false`, and `inputs` an object; anything else is `400`, where `"dry_run": "true"` was read as false and installed a version (ADR-0183 decision 6). Every other key is typed too: a value of another JSON type is `400`, where a numeric `filter` returned every object unfiltered, and `actor` takes `id` and `principal` alone.
- `maintain` names an actor the store knows, as a request does: one it does not know is refused `actor_known`, and one in a final state `actor_active`, where any name was taken (ADR-0183 decision 5).
- An expression nests at most 64 levels and its tree is at most 128 deep, in a request's filter and in a module, where a deep filter overflowed the stack and stopped the service (production review F1).
- A decimal written by an effect, an input or a default is rounded half to even to its declared scale, as `declaration-syntax.md` §8.3 states, where the core stored unscaled units (production review F4).
- A request whose actor or principal is in a final state is refused `actor_active`; a type may declare `taken_by` for every transition declaring none; a query's filter may read any member of its type; every built-in attribute holding JSON is answered as JSON (ADR-0182).
- `taken_by` marks any transition a request takes; a refusal names no object that does not exist; a query's filter is typed against its literals; an attribute named `<reference>_id` beside a single reference is refused (ADR-0181).
- `query`, `available`, `pull` and `export` answer pages of 100 unless asked otherwise, a client that ignores the cursor reading the first page (ADR-0179 decision 5).

### Added

- `/metrics` exports `objectflow_read_wait_seconds`, how long reads waited for their turn, by pool, where only how many were waiting was said.
- `maintain`'s `rebuild_indexes`: once an erasure has been recorded since the last rebuild, every index is rebuilt, one at a time, so an erased value an index page's free space kept is gone; `operate.md`'s daily housekeeping runs it (ADR-0204 decision 9.5, the audit's personal data F3).
- The adversarial harness the PRD names as its acceptance test (N4, ADR-0204): a fallible actor driven from a seed against the core over the shipped example flows, checking after each request for a state the declaration or ADR-0204's promises say cannot happen, and reducing a failing run to its shortest transcript; it runs in `scripts/check-all`.
- An approval may name `target_version`, the version of the proposed object its approver read, and is refused `stale` where the object moved since, in both backends, where an approval ran on what its approver never saw (tenth production review PROPOSAL-RACE, ADR-0197 decision 3).
- `pull` and `export` answer `more`, true where a page ended at its limit or its bytes, so a consumer reads it rather than the page's length; the checkers notice `personal_dropped`, a version that drops `personal` from an attribute, and `taken_by_dropped` notices a version naming `agent` in `publishing` after none; `/health` answers `503 store_unreadable` for a store file it cannot read, where it answered `500`; the start says where no `--attempt-retention` is given (ninth production review, ADR-0196).
- A migration may admit `identity_taken`, in both checkers, so a store an earlier release left with two actors whose identities are equal but for case is decided by a publish, after which the two leave and are erased; the start names such a pair by its objects' ids, with the remedy, and a request naming the identity in a third case acts as the actor made first (eighth production review CASE-PAIR, ADR-0195 decision 2). `/health` says `writes_failing` once three writes in a row were answered `500`, where it answered `200` while every write failed; reads have a fifth pool, `objects`, for `history` and `events`, which waited 2.4 to 4.8 s behind the worklists' scans (ADR-0195 decisions 5 and 6).
- `--dry-run-timeout`, 2 min unless given, bounds a change's dry run, its submit, refresh, preview and a check of its submit, where it shared `--read-timeout`'s 30 s, so a store whose publish outgrew 30 s needed every read's deadline loosened to publish (seventh production review PUBLISH-SLOW, ADR-0194 decision 2).
- The guides are rewritten for people and for agents (ADR-0193): an index, a quickstart that runs the engine and meets a refusal in ten minutes, concepts on one page, building an application, agents, operating a deployment, the API reference, and every refusal and fault code with what to do about it; `llms.txt` at the repository's root indexes them for an agent. `scripts/check-guides.py`, in `check-all`, runs the tutorials' commands against the service and compares each answer with the page, and fails where a reference page misses a code, a flag or a metric the source has.
- At its start the service refuses a store it cannot write, and says a second service on its store, `<store>.lock` held while it runs; `--version` and `objectflow_build_info` name the commit a release's build was given (ADR-0192 decision 7).
- An agents' read pool: every read that waits its turn, made by an actor of the kind `agent`, waits among the agents' own `--max-reads`, never in a person's worklist slot; `/metrics`' pools name `agents` (ADR-0192 decision 3).
- The checkers' notice `rule_changed`, naming against the previous version each type's conditions and invariants removed or rewritten and guards that no longer refuse, so whoever approves a version reads them (ADR-0191 decision 2).
- `/metrics`' `objectflow_build_info` and `objectflow_start_time_seconds`; `WATCHDOG=1` under a unit's `WatchdogSec`; a `malformed_filter` page's `reason`; at the start, a `--create` over a store that exists, an unclean last stop and an evaluator's token over plain http beyond loopback said, and argument errors stamped (ADR-0191 decision 4).
- The checker's notices `unbounded_reach`, for an erasure's reach a limit may stop, a set no invariant holds within the limit, and `publishing_open`, for a version declaring an agent kind of actor and no rule for who approves its versions; the samples bound their erasures' sets and `people.yaml` declares `publishing: { taken_by: [human] }` (ADR-0190 decisions 7, 10).
- `--metrics-bind <host:port>`, serving `GET /metrics` and `GET /health` alone; `sd_notify` `READY=1` and `STOPPING=1` for a unit of `Type=notify`; a fault's `code` beside its reason, which a client branches on; `/health`'s `503` for a store file moved or replaced (`store_replaced`, every write refused alike), a blocked log (`log_blocked`) and writes stalled behind another process's lock (`writes_stalled`); `/metrics`' verdicts by kind, evaluator failures, dropped log lines and a duration histogram by route (fourth production review).
- The checker's notices `agent_open`, for each module's transitions an agent may take on the wire where the version declares an agent kind of actor, and `taken_by_dropped`, for a `taken_by` or `publishing` rule a version drops or widens against the previous one, in both checkers (ADR-0189).
- `--max-reads <n>` and `/metrics`' `objectflow_reads_running`, `objectflow_reads_waiting` and `objectflow_reads_most` (ADR-0189); `--help` names `--evaluator-token` and `--max-reads`, where it lacked the first (fourth production review).
- `--evaluator-token <name>=<file>`: an evaluator's bearer token, read at start from a file its owner alone reads and sent with every call, never logged; `/health`'s `disk_free_bytes` and `/metrics`' `objectflow_disk_free_bytes`, the free space on the store's volume (ADR-0188).
- `get` and `history` follow a supersession with `"follow": true`, which the wire listed and neither backend built, the key taken and ignored: `get` answers where the chain ends, `history` the whole group's events in position order; `follow` of another type is a `400`.
- `/metrics` gives the store's file and its `-wal` in bytes; the `-wal` is cut back to 64 MiB when a checkpoint empties it, where it grew to six times the store and stayed; a start that cannot make its store or socket, or bind its address, names the path (third production review N6).
- `--socket <path>`: the service on a Unix socket, made `0660`, in an address's place, so the socket's owner and group are its only callers (ADR-0183 decision 4).
- One line on stderr for each answer, its time, method, route, status and duration; `GET /metrics`, the answers by route and status, the store's version and the clock's lead, in Prometheus's text format; `/health` reading the store's file and answering `clock_lead_seconds` (ADR-0183 decision 8).
- On SIGTERM or SIGINT the service takes no new connection, answers the requests in flight for up to 30 s and exits, where it stopped at once (ADR-0183 decision 9).
- `/health` and `/metrics` say how long the writer has been held and the requests in flight, `/metrics` the process's resident memory; `/health` is `503` while an upgrade is due; a 5xx's reason is logged (OBSERVE-2).
- A clean stop carries the write-ahead log into the store's file; a socket a live service answers on is refused, never taken over; start errors are sentences.
- At `--max-connections` the oldest connection answering nothing is closed to make room, where silent connections reset every newcomer, `/health` among them; a newcomer is answered `503 busy` only when every connection is answering a request; `/health` says `connections_open` and `/metrics` the connections open, closed to make room and refused (ADR-0186, third production review C-1).
- `--idle-timeout`, `--max-connections` and `--read-timeout`: a connection whose request does not arrive is closed, a body that does not is `408`, connections are capped, and a deployment's read passing its deadline is stopped and answered `503 read_timeout` (ADR-0184).
- A request that panics holding the writer no longer leaves every later write `500`: the next write takes the lock back and reopens the store from its file.
- `--version`.
- The checkers notice a correction's free-text reason on a type an erasure reaches, `reason_kept`, since its event keeps the reason and an erasure leaves it (production review F7).
- A refusal tells its caller what its remedy points at (ADR-0179).
- The wire's baseline, `docs/guides/wire-v1.json`, and format 1's frozen corpus, each held by a check (ADR-0180 decision 7).

### Fixed

- On PostgreSQL: a database folding text beyond ASCII is refused, where an erasure of one person renamed another's identity; a lock wait is answered `stale` or `503`, not `500`; a lost connection is answered `503` and the store opened again for the next write, where every write failed until a restart; a database that is not the one the store was last opened in, a restore or a promoted standby, is refused until marked a copy, and a restore is said at the start; a transaction a failed statement aborted is never taken as committed; an erasure's vacuum cleans indexes and the planner's samples, waits for every older snapshot, standbys' and slots' among them, is kept due across a restart, and the daily housekeeping writes every table anew, so no erased value stays in the store's files past it (the three areas taken again on PostgreSQL, `docs/design/audit/*-postgresql.md`; ADR-0213 decision 8 refined).

- The reimbursement sample's agent no longer may take a claim's or a line's transitions on the wire: both types are `taken_by: [human, service]`, as the sample says the agent never commits a financial write.
- A refused call's `object_id` is `null` where the call targeted an object its own refused request was creating, which never exists, as the refusal's other ids already were (D581's residue).
- A subtype's `inherited_parts` run: a part an abstract base declares goes with the subtype's final transitions as its entry says, where the engine answered every request of such a subtype `not_run` (`flow-format.md` §4.14's own sample among them; the values audit's K-11).
- The log says once when the store's volume falls below the 64 MiB a checkpoint needs, and once when it recovers, where only `/health` and `/metrics` said it.
- An erasure reads the pending proposals on the erased object through an index on their target, where it scanned every proposal under the writer; a store gets the index at its next start.
- Every line the service logs is one line stamped with its time: a refused start's fault in SQLite's words, which holds a line break, took two lines, the second unstamped.
- `recorded_from` and `declaration_version` are read by their bare names as `state` is, as `flow-format.md` §5 says, in the engine and the reference runner, where the engine did not run them and the runner answered a type name (the values audit's G9).
- The reference runner refuses an `only_via` transition a call, a creation or a cascade takes from a transition it does not name, `not_requestable`, as the core does since the write path audit's R-05.
- An upgrade, its dry run too, is refused `409` naming each recorded flow version this release's loader does not read, so the store stays at the release that reads it, where it was carried on and every request touching that version answered 500 (the audit's durability U4).
- The release fingerprint covers a declared type's table and how a value of every type is held in its column, not only the built-ins' tables, so a release changing either is a new release; and `of_engine_release` records the commit each row's build was made from, where its build was told, as a release's is (U6, U7).
- A crash while `--create` made a store left a half-made one that every later start refused as "not an ObjectFlow store", `--create` included. A store is now made in one transaction, and a file holding an empty database, what a crash leaves, is no store: a start without `--create` says so, and one with it makes the store (the audit's durability W11).
- An erasure of an actor whose identity is personal replaces it by value in every attribute and every recorded input of type `identity`, however it got there, in both backends, where an order's requester copied from a request kept the erased person's address (sixteenth production review, ADR-0203).
- An erasure of an actor whose identity is personal replaces it in every attribute an effect sets to `actor.id` or `actor.principal`, and every input a `create` or `call` passes either, in both backends, where a memo's author kept the erased person's address; a `metric` read bound on the wire to one claimant reads only that claimant's objects; the repository's `.cargo/config.toml` is read by a build anywhere inside it (fifteenth production review, ADR-0202).
- A `get` waits for a pool only where its type's derived attributes grow with the store, an `availability` where they or its conditions do, and a `check` where its invariants do too, each among the objects' reads, never behind reports, where every `get` of a type with one metric guard waited up to 25.5 s behind per-person metrics; a metric over objects bound to an attribute its item stores reads only the objects holding the value; a query computing a field that grows with the store waits among the analytics; a request's idempotency digest counts its personal inputs by name alone, so a different request under a key is `key_reused` after an erasure too, where it replayed a verdict for a request that never ran; a cascade or a loop over a set that no invariant bounds is noticed on every transition, where only an erasure's was, an object past its limit never taking it (fourteenth production review, ADR-0201).
- A page reads the records of the objects it holds, never every object of their type, where a worklist ordered by when each entered its state cost 0.8 s a page on six years; an evaluator's argument or a metric's binding reading anything personal is recorded `(personal)`, never its value, and an erasure redacts the personal inputs of the proposals decided on its object; a `get`, `availability` or `check` whose rules grow with the store waits among the analytics; a change's checks are linear in the types they refuse, 60,000 in 5.9 s where 374 s, which ADR-0198's deadline, read only while derived attributes unfold, had not bounded; an import's dry run decides every check of its writes (thirteenth production review, ADR-0200).
- A query whose filter aggregates over a collection for each object waits among the analytics, where it held a person's worklist slot 8 s a read; a page of `available` reads from its cursor to its limit, where it read every object in its states; a string literal's upper-case text names no state in either checker, where a default of `"EU"` was refused; a long `--socket` path and a store copied in readable by others are said with their limit and their `-wal` and `-shm` (twelfth production review, ADR-0199).
- A chain of derived attributes each reading the one before twice is checked in milliseconds, where 40 held the dry run's slot past six minutes, and a published one is read computing each value once, where 20 cost a second of a core a read; a derived attribute reading itself through a set answers a leaf's read, where typing its empty sum aborted the service; a page of a type's intervals or attempts reads the store by its indexes, a window at a time under the read's deadline and stop, where it read the whole log or attempt log, 15 to 19 s and a gigabyte a page at six years and past an erasure's urgent cut; a page of the log's export holds no event's object, where the tenth review's "as they go" held for the events and not their objects, 550 MB for 178 KB of changes; SIGHUP is said and ignored, where it ended the service; the log says how many lines it dropped; `--store` naming a directory says so; a store reading as no database beside a `-wal` is given the restore's advice (eleventh production review, ADR-0198).
- A derived value reached through more than 64 references has none, where a derived attribute reading itself through a reference overflowed the stack and aborted the service on a `get`; a request's panic is answered `500` and its connection's place let go, where twelve panics answered every request `503 busy`; the log is written by a thread of its own, so a reader that stops reading stops no request, where it froze every one, `/health` included; a subscription's lag reads no event whole, and `pull` and `export` read a page's events as they go, where a page read its limit before cutting at its bytes (tenth production review, ADR-0197).
- A page of `query`, `pull` or `export` ends at 8 MiB as at its limit, where one answered 197 MB and eight at once 4.78 GB; a query that reads its type whole waits among the analytics, never in a person's worklist slot; a stalled write is said in the log as it waits, where only once it gave up; the operator is the identity `operator` in any ASCII case for an approval and `upgrade` too; a metric filter a row cannot answer is `malformed_filter`, where it answered `501`; the dry run's slot, a late dry run, an evaluator's timeout and a store directory that is missing or unwritable are said by their own flags and words (ninth production review, ADR-0196).
- A write waiting for another process's lock is said as it waits: `/health`'s `writes_stalled` from its first retry, where only a write refused after its retries, 40 s on, said it; `writer_held_seconds` counting from that retry across the writes refused after it, where it began again at each; and one line in the log. A backup restored beside a later state's `-wal` is refused with the advice to restore the copy alone, where the check that the file holds a store gave SQLite's words alone (eighth production review, ADR-0195 decisions 6 and 7).
- A page of `history` ends at 8 MiB of events as at its limit, one at least, a cursor going on, and `events` past 8 MiB is a `400` saying how many positions fit, where a page of 1,000 events of large inputs answered 123 MB; an answer its client does not read within `--idle-timeout` closes its connection, where eight held 750 MB for 40 s; a store refused at its start beside a `-wal` or `-shm` says to restore the copy alone, where SQLite's "malformed database schema" read as a broken backup (seventh production review, ADR-0194 decision 6).
- The write-ahead log's cut holds new reads that grow with the store for at most a second, where it held them until the longest running read ended, a person's worklist 25 s behind an agent's sweep: a cut a read still runs past is left for the next look, unless it is urgent, after an erasure or past 256 MiB, when the reads running are stopped and answered `503 read_timeout`; `objectflow_wal_cuts_deferred_total` counts the cuts left (seventh production review CUTSTALL, ADR-0194 decision 4).
- `referrers` reads each stored reference that may name the object by its column's index, where it read the store whole for each object: a filter over a type ran to its deadline at 1 GB, a guard held the writer 2.9 s a write on six years and its publish 130 s, and `availability`, which waits in no pool, took 2.5 s (seventh production review REFERRERS, ADR-0194 decision 3).
- An identity's check, and a request naming an actor, read an index on the identity's folded value, where comparing identities without case swept every actor for each actor checked: a publish adding an attribute took 48 to 55 s of approval on six years, 70 s with 3,600 actors, holding every write (seventh production review PUBLISH-SLOW, ADR-0194 decision 1). Identities compare without the case of their ASCII letters, as SQLite's `lower` folds them; a letter outside ASCII compares as written.
- A request naming its actor's identity in another ASCII case is that actor, recorded under the identity it holds, where it was refused `actor_known` and recorded under the text sent, out of an erasure's reach (ADR-0194 decision 5).
- A query filter an object cannot answer, ill-typed among them, is refused `malformed_filter` with its reason, and no fault's reason holds a value an object holds, its kind named instead, where `name` or `purpose + 1 > 0` answered `501` and wrote a person's text into the log; a division by a money zero and a set within a set are `malformed_filter`, where they answered empty pages; a derived time past the calendar is `null` in a query's fields as in `get` (ADR-0192 decision 7).
- A read of a store moved, gone or replaced answers `503 store_replaced`, as a write does, where it answered `500`; `/health`'s upgrade-due `503` carries `code: upgrade_due`; a write refused for a full volume is said by `/health`, `503 disk_full`, until one commits, where a volume full though its free space did not show it left `/health` `200` (ADR-0192 decision 7).
- A supersession group's erasure walks the group once, where each member's erasure walked it again, a chain of 1,201 holding the writer 66.5 s; an idempotency key sent by an actor named by its object and then by its identity is one request, where it answered `409 key_reused`; an evaluator's answer naming a key twice is no verdict, where the last one won (ADR-0192 decision 7).
- An erased actor's identity, where its type marks it personal, is replaced by the actor's object's id in every event, attempt, interval entry, idempotency record and a proposal's or a change's recorded actors, in both backends, where a person's email given as their identity stayed in the log and `history` and `export` answered it (ADR-0192 decision 4); a store opened by this release is given the indexes it reads by.
- The reference runner names a proposal's own events' actor by identity, as every other event and the core, where it named the actor's object (D613).
- An invariant reading related objects is checked from what a request wrote, along each chain of relationship ends it reads, as `DESIGN.md` §5.6 states, where every write of the store re-checked every object of its type: on a go-live of the shipped reimbursement flow a draft took 2.8 s, now 8.7 ms, and a write to an unrelated type 2.3 s, now 10 ms; with a one-hop path invariant on lines, 13 ms a draft (ADR-0192 decision 1).
- `--metrics-bind` answers `/health` and `/metrics` whatever the main listener holds, where it refused them `503 busy` once the main listener held 16 connections (ADR-0192 decision 2).
- A derived time past the calendar is answered `null` in both backends, where the core answered year 2,739,933 and the reference runner answered `500`; `/health` answers a store gone from its path `503 store_replaced`, as a write is, where it answered `500` (ADR-0191 decisions 3, 4).
- A proposal names its proposer by identity in both backends, as every event names its actor, where the core kept what the request named and the reference runner the actor's object id (D611).
- The core's checker reads a byte-order mark at a source's start as no part of it, as the reference checker does, where it took the mark into the first key and refused the file (D610).
- A correction may take `taken_by`, its own or its type's, where the checker refused it as writing more than it corrects, so a type's `taken_by: [human]` could not hold on a type with a correction and an agent rewrote a recorded bill, in both checkers (fifth production review NEW-CORRECTION, ADR-0190). A log whose reader has gone drops its lines, where `eprintln!` panicked on the broken pipe, losing answers to writes already committed and holding `/health` at `log_blocked` until a restart.
- A start refused for a store failing SQLite's quick check leaves the store's file and its `-wal` as they were: every connection the start opens before the store is served, the one reading the store's release and the check's, carries no log into the file as it closes, where a refused start wrote another state's `-wal` into a restored copy and emptied it (fourth production review). **Corrected:** the first fix, at `879fb2c`, covered the check's connection alone, and this entry, `integrate.md` §9 and the start's message claimed the copy untouched while the release's connection still wrote it, as the fifth production review measured (D609).
- A full disk answers a write `503 disk_full`, which a client may retry, where it answered `500`, and a fault of one code is written to the log at most once a second, the rest counted; every log line is stamped, the start's among them; a log no one reads holds one line and then drops lines, counted, so no request waits on it, where the service stopped at its next line; listening beyond loopback is said at the start; an evaluator's address is logged with its password hidden; what a run of short requests freed is given back once the service is idle (fourth production review).
- A publish report shows each of the checks' findings, where it kept the first of each code, so a second module's notice or a second refusal of one code was never shown (D608).

### Performance

- A write's counters, the spans it touched and its write index are written in a few statements of many rows, where each was a statement of its own: about twelve fewer a write, which on PostgreSQL are as many round trips. At the profile's steady load on one machine, writes' p95 on PostgreSQL went from 103.4 ms to 94.5 ms, within C5's 100 ms; on a file's store it is 35.4 ms.
- On PostgreSQL, a catalog read before every narrowed read of an object, a quarter of the database's time under the profile's load, is held by the connection, and a metric's groups are ranked by reading the directory's places in one statement, where each object they name was loaded whole (Gates P and I on PostgreSQL).

- A metric over intervals that never reads `held`, the standard `time_in_state` among them, reads the state's spans and the member's by type, where it read each object's record whole and built each row's `held`: `time_in_state` idle on the two-year synthetic store from 782 ms to 374 ms, its answer the same.
- Requests that wait for the writer while it commits are committed together, each on a savepoint of one transaction and each answered only after its flush, so the writer is no longer one flush per request. Measured on the reference machine's two-year synthetic store, writes alone at twice the steady rate: 87 a second answered at p95 406 ms before, every one of 101 a second at p95 34 ms after (ADR-0208). `/metrics` counts the groups and the requests they held.
- A metric over more than 256 rows reads as a scan: a type its rows reach, by reference or as a member's other end, is read whole once instead of object by object, and a type they never reach is not read. Throughput, and any metric whose filter keeps only transitions that complete their object, reads only the events entering a finished state. Measured idle on a two-year synthetic store (12,000 claims) on a shared machine: the per-claimant reimbursement metrics from about 1.2 s to 0.45 s, the per-category one from 0.84 s to 0.35 s, throughput from 1.6 s to 0.14 s (`scripts/profile/idle.py`).
- Heavy reads at once each cost what one alone does: the bundled SQLite is built without `SQLITE_ENABLE_MEMORY_MANAGEMENT`, which put every connection's page cache behind one lock for the process, so four filters taking 2.2 s alone took 11.2 s each at once, and now 2.2 s each; the repository's `.cargo/config.toml` sets it for any build inside it, a build without it stops, a test fails a library without it, and the start's log says so (fourteenth production review M2, ADR-0201).
- A change's checks are linear in a type's transitions and in a chain of derived attributes, and a dry run's impact in the types a change adds: 8,000 transitions check in 0.57 s, where 70 s and an approval holding writes 71 s; 1,000 derived attributes in a chain, where 171 s; 1,000 added types dry-run in 2.2 s on a 37k-object store, where 14.5 s (tenth production review, ADR-0197 decision 5).
- A change's source parses, and its checks run, in time growing with what it holds, where a mapping's keys and a module's types each cost their square: a draft of 100,000 keys held every write 37.8 s and parses in 0.1 s, and a change of 8,000 types ran past eleven minutes in the dry run's slot and checks in 3.3 s (ninth production review N-4, N-8, N-10, ADR-0196 decision 1).
- A supersession group's erasure finds each member's predecessors by an index on their successor's column, which a store opened without it is given, where it read every superseding type whole for each member, 1.43 s for a group of 41 (ADR-0191 decision 5).
- An erasure reads the events it walks by the log's indexes, its object's own, those they caused and those that called them, where it read the whole log under the writer (fourth production review).
- `pull` and `export` read a page from their cursor by position, never the whole event log and every object: on six years of claims an empty pull takes 1 ms and 15 MB where 1.1 s and 462 MB, and twenty export pages of 1,000 1.4 s where 90.6 s and 1.9 GB; a subscription's lag reads its first pending event alone (fourth production review FEED).
- An external identifier is indexed whatever its marking, and a store opened without the index is given it: a go-live's import batch takes the same time at its last batch as its first, where 3,000 objects took 1.6 s at the start and 4.2 s at 36k objects (D606).
- After a publish, an import batch or any request of half a second or more, the service gives back to the system what it freed, which glibc kept: ten seconds after a publish it holds 25 MB on 37k objects where it held 975 MB, and 36 MB on 110k where 2.95 GB; `objectflow_memory_given_back_total` counts it (ADR-0187 decision 2).
- A query's page in creation order reads from its cursor, a chunk at a time, where each page read and filtered its type whole: a filter on a derived attribute read page by page over 12k claims took 1.6 s where 44.4 s, and its first page 0.03 s where 1.03 s (third production review READ-PAGES).
- A publish's dry run is linear in the store, where checking each object's optional identifiers swept every object without one: on 110k objects a publish adding one attribute submitted in 6.4 s where 41.5 s, and its approval held writes 9.1 s where 44.5 s (D605).
- A submit's dry run runs beside the writes, where every write waited for it: 83 s for a module of 3,000 types, which also checks ten times faster (D599, D600).
- A person's or an agent's submit of a version, which resolved its submitter by reading every actor for each object, took 6 s where it passed 20 minutes on 37k objects (D594); a per-person metric and a filter on a derived attribute 1 to 1.5 s where 77 to 83 s (D595); `available` reads only the objects its transition is taken from (D596); an erasure's truncation of the write-ahead log waits on no reader, where it made every write take 5 s while a read was open (D597).
- An attribute marked `indexed` has an index, which no release before made, and opening a store makes one it lacks: the go-live import of 36k objects took 36 s where 145 s (D593).
- Reads by index, not by reading a type whole: on a store of 36.7k objects a `get` took 1 ms where it took 184 ms, a 50-claim worklist 11 ms where 737 ms, a write about 10 ms where about 200 ms, and a publish adding one attribute 4 s of dry run and 5 s of approval where 214 s and 220 s held every write (production review PERF-SCAN, PUBLISH-FREEZE).

### Security

- A change's dry run holds no read of the store while its checks run, and its simulation stops at an urgent cut of the write-ahead log, where an erasure's values stayed in the store's files for as long as a dry run ran, 38.7 s for a check of a large change; the evaluator's transport follows no redirect, where a `302` from the configured endpoint sent a call to another host, whose answer decided a guard (eighth production review ERASE-WAL-DRYRUN and EV-REDIRECT, ADR-0195 decisions 1 and 3).
- The write-ahead log is cut back within 5 s of an erasure, and whenever it passes 64 MiB, new long reads held back while those running end: reads that always overlapped kept an erasure's values in it, and kept it growing, 3.2 GB in 150 s; on six years at 124 writes a second beside two six-second reads it now peaks at about 300 MiB (fourth production review).
- An idempotency key whose request an erasure redacted answers its first verdict whatever is sent under it, where it answered `409` to a wrong guess of the erased value and replayed the right one (fourth production review). A fault's reason is written to the log at most 1 KiB long, where a filter of 1.9 MB was written whole.
- A release's workflow refuses a tag whose commit's `check-all` has not passed, and runs the core's and the service's tests on the runner that builds the binary it ships (third production review).
- A store `--create` makes is `0600`, its `-wal` and `-shm` too; the service says at its start where a store's file is readable by others.
- An evaluator's failure is logged by its function, never its arguments or the endpoint's answer.
- An erasure leaves nothing it erased in the store's files (ADR-0181 decision 4).

## 0.2.0, 2026-10-10

- The store records the engine release that made it and each that upgraded it, and every operation reads it, so no copy of an earlier release serves a store once it is upgraded; `POST /v1/upgrade` carries a store from 0.1.0 (ADR-0177).

## 0.1.0

- The engine's Rust core and its HTTP service, first numbered 2026-10-04 (ADR-0153): a sandbox's store, and from 2026-10-10 a deployment's on one SQLite file (ADR-0174), with evaluators over HTTP (ADR-0175) and reads beside a writer (ADR-0178). Every store made before 0.2.0 is of this release.
