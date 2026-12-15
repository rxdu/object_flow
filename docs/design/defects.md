# Defect register

Findings from every review of this design. It began as the implementation-readiness review of 2026-09-08 and has since absorbed nine further rounds — re-expression, a coherence pass, sixteen review rounds on the declaration syntax, and the corpus audit that follows the author's rulings. Each provenance section below says which round found its entries. Every entry was verified against the file cited; the review ran as four independent passes (one direct, three delegated) and only findings confirmed by reading the source are recorded here.

**A note on citations.** Every `file:line` below was correct when the defect was recorded. The documents have since been repaired and re-expressed, so line numbers have drifted; the quoted text is the reliable locator.

**Two kinds of closure.** *Resolved by* means the design now does the thing. *Refused by* means the design decided not to, and the case is recorded in `edge-cases.md` instead. D15 and D17 are refusals.

**How to read this.** `D37`–`D41` were found on 2026-09-08 by re-expressing the case studies against the repaired grammar, which is the test the repair called for. `D01`–`D10` break the model or a running system and must be resolved before a runtime is built. `D11`–`D26` are things the design cannot express or has no algorithm for. `D27`–`D36` are contradictions and scope errors. `C01`–`C05` are cosmetic. A closure is `Resolved`, `Refused by decision` with the case recorded in `edge-cases.md`, or `Recorded as open question N` for a finding the author later ruled on. One is open — D764, the stored end of a one-to-one relationship the core does not time, found 2026-12-11, waits on the author. D745 to D763, what an erasure and a publish's redaction missed over names since changed and took of other people's, and what a publish made of an attribute a version adds, found reviewing D715's and D741's fixes, were resolved 2026-12-11; D715 and D731 to D744, where the core, the reference runner, a checker or the harness did not do what ADR-0299 decided, its decision 5 by the author on 2026-12-10, were resolved by 2026-12-11; D516, the third cold reading's open questions, was resolved by ADR-0299 the same day, and D713 to D730, found answering them, were resolved but D715; D711 and D712, the core's YAML loader refusing three forms the flow checker reads and dropping a tag it reads, found 2026-12-10 fixing D710, were resolved the same day, as D710 was; of the procurement review of 2026-10-10 (`procurement-cold-draft.md`), still open: none, its second round's (`procurement-second-review.md`) none; D529, two modules checked together declaring the same type, found 2026-10-07, was resolved the same day by ADR-0163; its fixes and the conversion to one normative home per rule, D514 and D515, are resolved. D505 to D513, the areas of the cold reading of 2026-10-04 (`cold-reading-2-review.md`), were each decided by ADR-0147 and resolved the same day as their documents and tools came to say so. D495 to D504, the areas of the cold reading of 2026-09-30 (`cold-reading-review.md`), were each decided by ADR-0146 and resolved on 2026-10-01. D395 to D442, found on 2026-09-27 reviewing whether a builder can recover the robot inventory and the Jira flows from the specification and the YAML (`flow-recoverability-review.md`), were resolved the same day by ADR-0122 and in place, D410 to D416 after a second review, D417 to D420 after a third, D421 and D422 after a fourth, D423 to D427 after a fifth, D428 to D433 after a sixth, D434 and D435 after a seventh, D436 to D438 after an eighth, D439 and D440 after a ninth and D441 and D442 after a tenth; D443 and D444, found writing the metric scenarios the same day, were resolved by ADR-0123, D445 to D448 in place, D449 by ADR-0124, D450 by ADR-0125, D451 in place, D452 by ADR-0126, D453 and D454 in place, D455, D456 and D461 by ADR-0133, and D457 to D460 in place; D383, found extending the walkthrough's inventory item on 2026-09-25, was resolved in place the same day at the author's direction; an operations review of the worked example on 2026-09-24 found D289, corrected in place; an audit of the first consumer's production code the same day found D275 to D281, of which D280 and D281 were corrected in place, reviewing the design against the PRD with the unit's journey found D282 and D283, and verifying ADR-0103's first draft found D284 to D288; ADR-0103 resolved D275 to D279, D282 and D284 to D288, and D283 was corrected in place; the design review and design evaluation of 2026-09-23 found D202 to D215, and ADR-0082, ADR-0083, ADR-0085 and ADR-0087 to ADR-0093 resolved them the same day; mapping the design against the PRD found D216 and D217, and ADR-0095 resolved them; an independent review of that mapping found D218 to D229, a second pass over the repairs found D230 to D234, and a third found D235, all resolved by ADR-0096; five reviewers, one per slice of the PRD, the decision record and the documents' agreement, then found D236 to D260, which ADR-0097 to ADR-0100 and in-place corrections resolved; their verification found D261 to D268, and further passes D269 to D274, which ADR-0101 resolved, while the design was iterated until every PRD requirement was covered; the three before them, D190, D193 and D194, were ruled on 2026-09-09 at the author's direction as ADR-0078 to ADR-0080. The index above is generated from the entries, so it cannot fall behind them again.

**Provenance.** ADR-0019 to ADR-0037 and the five case studies were produced in the autonomous design iterations of 2026-09-07/08. Defect density is highest there, and the case-study notation problem (`D11`–`D18`) originates entirely in that work.

| ID | Defect | Closure |
|---|---|---|
| [D01](#d01) | Cascaded transitions cannot see each other's writes | Resolved by ADR-0038 |
| [D02](#d02) | Reads outside the lock set are unisolated | Resolved by ADR-0039 |
| [D03](#d03) | The guarantee is false as written, and the override path is undeclared | Resolved by ADR-0040 |
| [D04](#d04) | The lock set cannot be computed when the spec says | Resolved by ADR-0039 |
| [D05](#d05) | Availability both does and does not list only-via transitions | Resolved by ADR-0041 |
| [D06](#d06) | Idempotent replay is specified as both refuse and replay | Resolved by ADR-0041 |
| [D07](#d07) | The built-in Subscription cannot be operated under its own rules | Resolved by ADR-0043 |
| [D08](#d08) | Proposals across declaration versions are undefined | Resolved by ADR-0044 |
| [D09](#d09) | Free attributes have no write path | Resolved by ADR-0042 |
| [D10](#d10) | Two different invariant-enforcement specifications | Resolved by ADR-0045 |
| [D11](#d11) | Cascaded transitions cannot take inputs | Resolved by ADR-0046 |
| [D12](#d12) | An outcome cannot name an object it creates | Resolved by ADR-0046 |
| [D13](#d13) | `this_event` is undefined and chronologically impossible | Resolved by ADR-0046 |
| [D14](#d14) | Repeat-N creation is not expressible | Resolved by ADR-0046 |
| [D15](#d15) | Map-typed inputs and dynamic writes are not expressible | Resolved by ADR-0046 |
| [D16](#d16) | `sum` over a type is required but not granted | Resolved by ADR-0047 |
| [D17](#d17) | Grouped aggregation is used but undefined | Resolved by ADR-0047 |
| [D18](#d18) | There is no event-reference attribute type | Resolved by ADR-0046 |
| [D19](#d19) | Division by zero yields a verdict, not a value | Resolved by ADR-0047 |
| [D20](#d20) | Null semantics are unstated | Resolved by ADR-0047 |
| [D21](#d21) | Derived attributes are not required to be acyclic | Resolved by ADR-0047 |
| [D22](#d22) | Expression scoping and name resolution are unstated | Resolved by ADR-0047 |
| [D23](#d23) | Parameter-schema derivation has no algorithm | Resolved by ADR-0047 |
| [D24](#d24) | Remedy-class assignment has no rule | Resolved by ADR-0047 |
| [D25](#d25) | The availability query has unbounded cost | Resolved by ADR-0048 |
| [D26](#d26) | `changed_since` has no index story | Resolved by ADR-0048 |
| [D27](#d27) | The spec's definition of an action is the option ADR-0016 rejected | Resolved by ADR-0041 |
| [D28](#d28) | Files are both never touched and deleted | Resolved by ADR-0041 |
| [D29](#d29) | Splitting is both uncovered and expressible | Resolved by ADR-0046 |
| [D30](#d30) | Derived attributes cannot be queried | Resolved by ADR-0048 |
| [D31](#d31) | Constraint compilation is mis-cited and backend-dependent | Resolved by ADR-0041 |
| [D32](#d32) | External evaluators have no slot in the execution sequence | Resolved by ADR-0049 |
| [D33](#d33) | Quantity and serial tracking are incompatible | Resolved by ADR-0050 |
| [D34](#d34) | Three Proposed ADRs are load-bearing | Resolved |
| [D35](#d35) | Erasure has no taint rule and may collide with uniqueness | Resolved by ADR-0051 |
| [D36](#d36) | `self-serviceable` is misused for the fan-out cap | Resolved by ADR-0041 |
| [D37](#d37) | Iteration cannot take a collection-valued expression | Resolved by ADR-0052 |
| [D38](#d38) | A creation does not name which creation transition it uses | Resolved by ADR-0052 |
| [D39](#d39) | A write from an unsupplied optional input clears the field | Resolved by ADR-0052 |
| [D40](#d40) | `this` is not stated to be available in a creation outcome | Resolved by ADR-0052 |
| [D41](#d41) | Type-scan invariants have no affected-set rule | Resolved by ADR-0052 |
| [D42](#d42) | Three-valued logic left no way to test for absence | Resolved by ADR-0053 |
| [D43](#d43) | ADR-0038 never says when the parent's own outcome applies | Resolved by ADR-0054 |
| [D44](#d44) | `check` both simulates the real verdict and skips evaluators | Resolved by ADR-0054 |
| [D45](#d45) | A type without a declared assertion cannot be imported or migrated | Resolved by ADR-0054 |
| [D46](#d46) | An admitted invariant violation freezes the object | Resolved by ADR-0054 |
| [D47](#d47) | Superseded rules restated as current across the record | Resolved by the coherence pass of 2026-09-08 |
| [D48](#d48) | Single-object invariants are rejected by the model | Resolved by ADR-0055 |
| [D49](#d49) | A set-valued attribute can only be replaced wholly | Resolved by ADR-0055 |
| [D50](#d50) | Runtime-maintained inverses were a second write path | Resolved by ADR-0056 |
| [D51](#d51) | `supersede` was missing from the outcome grammar | Resolved by ADR-0056 |
| [D52](#d52) | A composition's delete cascade had no declaration site | Resolved by ADR-0056 |
| [D53](#d53) | Versions did not propagate from a machine to its binders | Resolved by ADR-0056 |
| [D54](#d54) | A machine could not state what it requires of a binding type | Resolved by ADR-0056 |
| [D55](#d55) | A deletion guard had to hand-enumerate every referencing type | Resolved by ADR-0056 |
| [D56](#d56) | Erasure could not run on a deleted object | Resolved by ADR-0056 |
| [D57](#d57) | The conditional `? :` collided with `?` as optionality | Resolved by ADR-0056 |
| [D58](#d58) | Implication `→` collided with the to-state arrow in ASCII | Resolved by ADR-0056 |
| [D59](#d59) | Remedy class names contain hyphens, which lex as subtraction | Resolved by ADR-0056 |
| [D60](#d60) | An approval could not be invalidated by an edit to a part | Resolved by ADR-0057 |
| [D61](#d61) | A part is orphaned by any terminal transition its cascade does not name | Resolved by ADR-0058 |
| [D62](#d62) | Re-parenting escapes the source whole's invariants | Resolved by ADR-0058 |
| [D63](#d63) | `accepts` is documented in two mutually exclusive positions | Resolved by ADR-0060 decision 2 |
| [D64](#d64) | The line-continuation rule does not admit a trailing comma | Resolved by ADR-0060 decision 1 |
| [D65](#d65) | Seven continuation lines begin with an operator after a line that ends in an identifier | Resolved by ADR-0060 decision 1 |
| [D66](#d66) | Braces mean three things and the cascade group is written two ways | Resolved |
| [D67](#d67) | A bare state literal is indistinguishable from an attribute of the same name | Resolved |
| [D68](#d68) | A state may legally be named `any`, which collides with the wildcard | Resolved |
| [D69](#d69) | Operator associativity is never stated | Resolved |
| [D70](#d70) | Header clause order is contradicted by adjacent examples | Resolved |
| [D71](#d71) | The compilation unit is undefined | Resolved by ADR-0060 decision 12 |
| [D72](#d72) | There is no syntax for an enum member literal | Resolved by ADR-0060 decision 10 |
| [D73](#d73) | `.state` and `.category` are read in five guards and granted by no member rule | Resolved by ADR-0060 decisions 9 and 10 |
| [D74](#d74) | Three-valued evaluation is absent from §8 | Resolved by ADR-0060 decision 4 |
| [D75](#d75) | Duration units, currencies and decimal precision are given by example only | Resolved |
| [D76](#d76) | `this.id` and `identity` arguments to an evaluator are unstated | Resolved |
| [D77](#d77) | `referrers` has a heterogeneous element type on which `.state` is read | Resolved |
| [D78](#d78) | `counter` has no marking slot in the grammar and no stated relation to `attr` | Resolved by ADR-0060 decision 8 |
| [D79](#d79) | `owner` has no marking slot, and nothing says whether the state and stored reference ends are indexed | Resolved by ADR-0060 decision 9 |
| [D80](#d80) | A part declared in an abstract base cannot declare its cascades | Resolved by ADR-0060 decision 7 |
| [D81](#d81) | `survives` is all-or-nothing where the need is per-transition | Resolved by ADR-0060 decision 7 |
| [D82](#d82) | A cascade clause is repeated once per terminal transition | Resolved by ADR-0060 decision 7 |
| [D83](#d83) | `terminal` and `closed` pull in opposite directions with no warning | Resolved |
| [D84](#d84) | No personal attribute can be required, and no invariant can assert one is present | Resolved by ADR-0060 decision 5 |
| [D85](#d85) | `may admit` cannot name the invariant an assertion actually breaches | Resolved by ADR-0060 decision 6 |
| [D86](#d86) | `accepts` plus `default` silently resets a value on a non-creation transition | Resolved by ADR-0060 decision 3 |
| [D87](#d87) | `visible when` has no typing, traversal or indexing rules | Resolved |
| [D88](#d88) | `sweepable` is reported by the publish report and defined nowhere | Resolved |
| [D89](#d89) | The identifier rule contradicts itself on scope | Resolved |
| [D90](#d90) | Mandatory `limit` produces invented numbers and an unactionable report | Recorded as evidence for open question 4, and resolved by the ruling |
| [D91](#d91) | Confidentiality is per-object, and the common need is per-attribute | Recorded as open question 6, and refused by the ruling |
| [D92](#d92) | An evaluator cannot return a value, and the common integration assigns one | Recorded as open question 8, and refused by the ruling |
| [D93](#d93) | The §10 preamble's decidability claim is wrong in three ways | Resolved |
| [D94](#d94) | Fourteen checks are ambiguous, fire on the document's own examples, or cannot be built | Resolved |
| [D95](#d95) | Eleven terms are used by §10 and defined nowhere in §1–9 | Resolved by ADR-0060 |
| [D96](#d96) | Seventeen rules stated in §1–9 have no check | Resolved |
| [D97](#d97) | The new indentation rule does not parse the document's own compressed bodies | Resolved |
| [D98](#d98) | A sentence surviving the cascade rewrite contradicted the example six lines above it | Resolved |
| [D99](#d99) | A part with an abstract `owner` could be declared, given cascades, and never created | Resolved |
| [D100](#d100) | The worked example teaching the unknown trap used the enum syntax the same iteration made mandatory | Resolved |
| [D101](#d101) | Three stored relationship ends carried `indexed` after the same iteration said stored ends are never marked | Resolved |
| [D102](#d102) | `survives on { … }` was justified by an example its own rules reject, and had no subtype form | Resolved |
| [D103](#d103) | Check 50 was filed among the checks needing the previous declaration | Resolved |
| [D104](#d104) | DESIGN.md contradicted the syntax document on the rule the unknown fix depends on | Resolved |
| [D105](#d105) | The unknown rule was stated for two of the four contexts | Resolved |
| [D106](#d106) | Decimal accumulation could never publish | Resolved |
| [D107](#d107) | The list of clauses taking bare comma-separated lists omitted four that the examples use | Resolved |
| [D108](#d108) | The literal list omitted numbers | Resolved |
| [D109](#d109) | Check 33 put transitions in one namespace with attributes | Resolved |
| [D110](#d110) | Whether a cascade skips a part whose guard fails was answered differently in two documents | Resolved |
| [D111](#d111) | Nine checks retained gaps after the §10 rewrite | Resolved |
| [D112](#d112) | A claimed check clause was not demonstrated by any fixture | Resolved |
| [D113](#d113) | The new-invariant scan was named in the §10 preamble and absent from the report list | Resolved |
| [D114](#d114) | The abstract-base part pattern had no spelling that publishes | Resolved |
| [D115](#d115) | A wrapped `provides capability` line was read as declaring only its first line | Resolved |
| [D116](#d116) | `money` had no scale and no rounding rule | Resolved |
| [D117](#d117) | `money` fixes its currency at declaration, so a multi-currency ledger cannot be typed | Recorded as open question 9, and refused by the ruling |
| [D118](#d118) | Idempotency, an advertised runtime capability, had no declarable form | Resolved |
| [D119](#d119) | The negative of an external verdict did not type | Resolved |
| [D120](#d120) | A required reference or singular part was unchecked at creation | Resolved |
| [D121](#d121) | A `ref` with only one end declared had no stored-end rule | Resolved |
| [D122](#d122) | Whether a family member satisfies a base-typed input was never stated | Resolved |
| [D123](#d123) | The cascade skip rule did not say whether it governs a `call` | Resolved |
| [D124](#d124) | "Terminal transition" was never defined | Resolved |
| [D125](#d125) | A sequence could be scoped only by a reference | Resolved |
| [D126](#d126) | `tracking` was not inherited and an abstract type had to declare it | Resolved |
| [D127](#d127) | No remedy class distinguished a window that has not opened from one that has closed | Resolved |
| [D128](#d128) | A single two-valued branch multiplied into four transitions | Resolved |
| [D129](#d129) | A money balance cannot be a counter | Recorded as open question 10, and deferred by the ruling |
| [D130](#d130) | `only via` on a shared child scales as binders times triggers | Recorded as open question 11, and agreed but not built |
| [D131](#d131) | `serial` and `quantity` fit neither a payment, a posting nor an account | Recorded as open question 12, and resolved by the ruling |
| [D132](#d132) | Whether an `enum` body may wrap was unclear | Resolved |
| [D133](#d133) | The prohibition on marking a stored end `indexed` lived only in §8.1 and a check | Resolved |
| [D134](#d134) | Check 21 rejected the construct §8.3 had just been rewritten to permit | Resolved |
| [D135](#d135) | The symmetric-shape whitelist excluded the commonest type-scan there is | Resolved |
| [D136](#d136) | The booking case study still carried the `id` exclusion the same day's rule made an error | Resolved |
| [D137](#d137) | Check 8's new singular-`part` clause was unsatisfiable | Resolved |
| [D138](#d138) | A type-scan `count` silently changed meaning | Resolved |
| [D139](#d139) | `tracking` inheritance was stated twice and implemented nowhere | Resolved |
| [D140](#d140) | A wrapped `enum` body was legal by §9.3 and rejected by check 51 | Resolved |
| [D141](#d141) | The terminal-transition gloss reasoned from the wrong type | Resolved |
| [D142](#d142) | Four defects across three iterations were a rule changed without its check, and nothing linked the two | Resolved by check 52 |
| [D143](#d143) | Five smaller gaps from the same audit | Resolved |
| [D144](#d144) | A decimal product could never be assigned | Resolved |
| [D145](#d145) | Time-gated was a static report line with a runtime condition | Resolved |
| [D146](#d146) | A cascade's target was checked for existence and not for from-state coverage | Resolved as a publish report |
| [D147](#d147) | The abstract-base worked example had one concrete whole | Resolved |
| [D148](#d148) | Two wording residues | Resolved |
| [D149](#d149) | The swap test rejected the two shapes it claimed to accept | Resolved |
| [D150](#d150) | Check 52 claimed to catch the defects it was built for, and catches one of four | Resolved by retraction in the document |
| [D151](#d151) | Check 52's detector recognised seven phrasings and missed seventeen normative statements in this document | Resolved |
| [D152](#d152) | Two normative rules had no check to cite | Resolved |
| [D153](#d153) | A scale mismatch on a write cited a check about expressions that type | Resolved |
| [D154](#d154) | The cascade-coverage check's verdict on a legitimate cascade could not be predicted | Resolved |
| [D155](#d155) | The design document's outcome grammar had gone stale in three of six lines | Resolved |
| [D156](#d156) | Check 8's two clauses used different quantifiers, and the weaker one was silent | Resolved |
| [D157](#d157) | Two paragraphs each claimed to state the only skip rule and contradicted each other on `call` | Resolved |
| [D158](#d158) | A clause left behind by the swap-test rewrite gave a false reason | Resolved |
| [D159](#d159) | A binder's own `create` did not replace the machine's, so the document's own remedy could not be spelled | Resolved |
| [D160](#d160) | Check 52's proximity window gave a live false pass | Resolved |
| [D161](#d161) | A check widened to satisfy a citation came out forbidding more than its rule did | Resolved |
| [D162](#d162) | The overlap illustration defending the normalisation table was wrong on its own terms | Resolved |
| [D163](#d163) | Check 8's two clauses still stated their quantifier with different precision | Resolved |
| [D164](#d164) | Two smaller items | Resolved |
| [D165](#d165) | The creation-replacement rule broke its own motivating example | Resolved |
| [D166](#d166) | Two checks were not updated alongside the two that were | Resolved |
| [D167](#d167) | Inserting an open question renumbered four others and invalidated six references | Resolved |
| [D168](#d168) | A rename invented a new word for an established concept and redefined it | Resolved |
| [D169](#d169) | Twenty-five findings across the five older case studies and the walkthrough, none of which had ever been checked | Resolved |
| [D170](#d170) | `DESIGN.md` promised a construct the language did not have | Resolved by ADR-0073 |
| [D171](#d171) | A scripted edit put four answer paragraphs in the wrong lists | Resolved |
| [D172](#d172) | Fifty refinement links were one-way, over twenty-six records | Resolved |
| [D173](#d173) | Five decisions were reversed on one side only | Resolved |
| [D174](#d174) | Six of thirty-two rules stated in both the model document and the specification had drifted to the superseded version | Resolved |
| [D175](#d175) | The defect index listed 62 of 170 entries | Resolved |
| [D176](#d176) | Most counts in the status documents were wrong | Resolved |
| [D177](#d177) | Seven register entries read "Not resolved" after the author had ruled on the question each was carried to | Resolved |
| [D178](#d178) | The mediated guarantee named one exception and there are two | Resolved |
| [D179](#d179) | Nine case-study statements described the model as it no longer is | Resolved |
| [D180](#d180) | Two pairs of documents contradicted each other on substance | Resolved |
| [D181](#d181) | The sequence table would have made sequences gapless, which a decision rejected | Resolved |
| [D182](#d182) | Four tables were missing a column a decision requires | Resolved |
| [D183](#d183) | A compiled constraint cannot yield to an admission, and nothing said so | Resolved |
| [D184](#d184) | Three rules about absence and identity were unstated | Resolved |
| [D185](#d185) | The blob store's lifecycle expiry must be disabled and the schema did not say so | Resolved |
| [D186](#d186) | Four routes to a writable mirror | Resolved |
| [D187](#d187) | On SQLite the sequence mint deadlocks against the request that needs it | Resolved by ADR-0076 |
| [D188](#d188) | A retry carrying both its idempotency key and its `expected_version` is refused as `stale`, not replayed | Resolved by ADR-0076 |
| [D189](#d189) | The idempotency key is scoped to an optional `principal`, and two documents disagree on whether that was decided | Resolved by ADR-0077 |
| [D190](#d190) | Erasure does not reach legacy entries, proposal inputs, or inputs never written to a personal attribute | Resolved by ADR-0078 |
| [D191](#d191) | Two-pass import cannot insert a row whose required reference is `NOT NULL` | Resolved by ADR-0077 |
| [D192](#d192) | The disposition file offers `ADMIT` for guard-class violations nothing can admit | Resolved by ADR-0077 |
| [D193](#d193) | The actor's optional attributes are unreadable, readable and absent, in three documents | Resolved by ADR-0079 |
| [D194](#d194) | "Mirror" names two mechanisms with different write paths, and the model document carries neither | Resolved by ADR-0080 |
| [D195](#d195) | Two version numbers share the name "declaration version" | Resolved by ADR-0077 |
| [D196](#d196) | Six API and schema shapes do not carry what the model says they carry | Resolved by ADR-0077 |
| [D197](#d197) | An action would clear an object's `asserted` marking | Resolved by ADR-0077 |
| [D198](#d198) | The id format is undecided while cascade order and harness reproducibility rest on it | Resolved by ADR-0077 |
| [D199](#d199) | Check 7's stored-end clause is unimplemented and the specification's own example violates it | Resolved |
| [D200](#d200) | Eight summaries are stale again, one day after D176 | Resolved |
| [D201](#d201) | ADR-0075 breaks a cycle by the optionality of its edges, which answers the import question and not the stage question | Resolved |
| [D202](#d202) | `changed_since` over a part is answered from one position per whole, so the specification's own approval is invalidated by its own creation | Resolved by ADR-0082 |
| [D203](#d203) | At serialisable isolation on PostgreSQL a row lock does not make a contended row queue; the waiter blocks and is then aborted | Resolved by ADR-0090 |
| [D204](#d204) | Nothing says how a SQLite transaction begins, and a deferred one turns an ordinary race into a storage fault | Resolved by ADR-0090 |
| [D205](#d205) | Every imported object is listed by `exceptions(type)` until it next changes state, and a terminal one for ever | Resolved by ADR-0083 |
| [D206](#d206) | The stage order counts references only; the legacy system's cross-type writes put the operational core in one stage | Resolved by ADR-0093 |
| [D207](#d207) | Erasing one object's file deletes every other object's identical file | Resolved by ADR-0087 |
| [D208](#d208) | Erasure stops at the object's boundary, across supersession and into a caller's event, where ADR-0078 says it follows | Resolved by ADR-0087 |
| [D209](#d209) | The deterministic racer cannot interleave a synchronous `request()`, and the async question cites the harness the wrong way round | Resolved by ADR-0091 |
| [D210](#d210) | The settled position has no mechanism in the schema | Resolved by ADR-0089 |
| [D211](#d211) | An event row is completed at commit, and the schema says no event row is ever updated | Resolved by ADR-0089 |
| [D212](#d212) | The publish event has no object to belong to | Resolved by ADR-0085 |
| [D213](#d213) | On PostgreSQL the mint's second connection can exhaust the pool it is drawn from | Resolved by ADR-0090 |
| [D214](#d214) | Three verdict and schema shapes cannot carry what the model says | Resolved by ADR-0092 |
| [D215](#d215) | ADR-0049 consults an evaluator before the transaction and never says what happens when its argument depends on state the transaction changes | Resolved by ADR-0092 |
| [D216](#d216) | A read set discloses the ids of objects its reader cannot see | Resolved by ADR-0095 |
| [D217](#d217) | A metric guard's value is not recorded on the event, only its as-of time | Resolved by ADR-0095 |
| [D218](#d218) | An observation kind's personal fields cannot be erased | Resolved by ADR-0096 |
| [D219](#d219) | A correction is not validated, cannot be made on a terminal subject, and cannot be made by an agent | Resolved by ADR-0096 |
| [D220](#d220) | A metric path, an attempt's read set and a refusal's value can reveal what their reader cannot see | Resolved by ADR-0096 |
| [D221](#d221) | A refusal does not carry the value it was decided on, and the attempt log does not record it | Resolved by ADR-0096 |
| [D222](#d222) | Overrides cannot be counted per reason, or with the import's excluded | Resolved by ADR-0096 |
| [D223](#d223) | Cycle time cannot be attributed to the assignee who held the work, or split by who created it | Resolved by ADR-0096 |
| [D224](#d224) | An occurred time has no upper bound | Resolved by ADR-0096 |
| [D225](#d225) | Permanent refusal counts are monthly and nothing reads them | Resolved by ADR-0096 |
| [D226](#d226) | Legacy intervals contradict "the log can rebuild it" | Resolved by ADR-0096 |
| [D227](#d227) | A failed file deletion waits on a sweep that no operation owns | Resolved by ADR-0096 |
| [D228](#d228) | An approval publishes on the dry run's impact report, however stale | Resolved by ADR-0096 |
| [D229](#d229) | Four statements stale after ADR-0095, three underspecified points, and five rows citing no implementation | Resolved by ADR-0096 |
| [D230](#d230) | Two repairs of D220 and D225 still let a metric reveal what its reader cannot see | Resolved by ADR-0096 |
| [D231](#d231) | A result on a finished subject can never be corrected | Resolved by ADR-0096 |
| [D232](#d232) | An erased personal enum survives in the interval index | Resolved by ADR-0096 |
| [D233](#d233) | The standard metrics' "open" and "completion" are undefined | Resolved by ADR-0096 |
| [D234](#d234) | Six gaps left by the first repairs | Resolved by ADR-0096 |
| [D235](#d235) | Withholding a metric group broke M2, leaked dimension values, and three smaller gaps | Resolved by ADR-0096 |
| [D236](#d236) | The flow change had states and no lifecycle, and its authority was named nowhere | Resolved by ADR-0097 |
| [D237](#d237) | A stale flow change could reinstall text that drops a newer guard | Resolved by ADR-0097 |
| [D238](#d238) | The impact report said nothing about changed guards, and the evidence was not recorded | Resolved by ADR-0097 |
| [D239](#d239) | A proposal's actor guards were re-evaluated in the model and not in the decision | Resolved by ADR-0097 |
| [D240](#d240) | The standard metrics were phrases, not definitions, and some could not be written | Resolved by ADR-0098 |
| [D241](#d241) | A reader could not read the value a rule reads | Resolved by ADR-0098 |
| [D242](#d242) | Most sources could not be split by version, and attempts had no actor | Resolved by ADR-0098 |
| [D243](#d243) | Set-valued dimensions, distinct counts and derived attributes in rows were undefined | Resolved by ADR-0098 |
| [D244](#d244) | C2, UC-8 and UC-10 were read in a way that departs from their wording, with no revision proposed | Resolved by ADR-0098 |
| [D245](#d245) | Adding a datapoint kind took two edits | Resolved by ADR-0099 |
| [D246](#d246) | An observation's occurred time had two channels, no column and no verdict | Resolved by ADR-0099 |
| [D247](#d247) | Recording could not be discovered | Resolved by ADR-0099 |
| [D248](#d248) | What recording writes to the subject was unsaid | Resolved by ADR-0099 |
| [D249](#d249) | An optional reference could never be cleared | Resolved by ADR-0099 |
| [D250](#d250) | A publish met live objects without recording what it did to them | Resolved by ADR-0099 |
| [D251](#d251) | The import had no operation and nothing limited it | Resolved by ADR-0100 |
| [D252](#d252) | Pruning and archiving had no operation | Resolved by ADR-0100 |
| [D253](#d253) | Erasure missed six copies of a person | Resolved by ADR-0100 |
| [D254](#d254) | Verdicts named objects their requester could not see | Resolved by ADR-0100 |
| [D255](#d255) | Three execution steps were missing, and one was wrong | Resolved by ADR-0100 |
| [D256](#d256) | The export and subscriptions still assumed positions | Resolved by ADR-0100 |
| [D257](#d257) | Mirror reads had no as-of time, and evaluators were not injected | Resolved by ADR-0100 |
| [D258](#d258) | The port and the cutover assumed more than the first consumer has | Resolved by ADR-0100 |
| [D259](#d259) | Fourteen older decisions were contradicted by the current model with nothing marking it | Resolved by annotation and back-links |
| [D260](#d260) | Smaller drift between the documents | Resolved by correction |
| [D261](#d261) | The import could still write an owned type nobody had created an object of | Resolved by ADR-0101 |
| [D262](#d262) | An approval could install a report its approver never read | Resolved by ADR-0101 |
| [D263](#d263) | The flow change showed what verdicts hide | Resolved by ADR-0101 |
| [D264](#d264) | Pruning had no floor | Resolved by ADR-0101 |
| [D265](#d265) | Migrations could not fill a reference, and their reach was unsaid | Resolved by ADR-0101 |
| [D266](#d266) | A mirror could not be erased | Resolved by ADR-0101 |
| [D267](#d267) | Four standard metrics counted the wrong thing | Resolved by ADR-0101 |
| [D268](#d268) | Residues of the repairs | Resolved by ADR-0101 |
| [D269](#d269) | Porting every type as a mirror contradicted check 53, so wholes, parts, families and datapoints could not be ported | Resolved by ADR-0101 |
| [D270](#d270) | An approval's version was optional, and a publish had no verdict | Resolved by ADR-0101 |
| [D271](#d271) | A value written after an object first closed had a negative duration | Resolved by ADR-0101 |
| [D272](#d272) | A reader's metric collapsed its groups, and the per-object metrics were not aggregates | Resolved by ADR-0101 |
| [D273](#d273) | A publish's migrations were counted as flow | Resolved by ADR-0101 |
| [D274](#d274) | Observations on a mirror contradicted check 53, and four residues | Resolved by ADR-0101 |
| [D275](#d275) | A duration cannot be divided by a duration, so a utilisation cannot be declared | Resolved by ADR-0103 |
| [D276](#d276) | What an unknown filter does inside an aggregate or a loop is unsaid | Resolved by ADR-0103 |
| [D277](#d277) | Idempotency records have no operation that removes them | Resolved by ADR-0103 |
| [D278](#d278) | Check 15 makes a closed state need an exit that §4.2 calls optional | Resolved by ADR-0103 |
| [D279](#d279) | The record says the first consumer keeps no stock level, and it does | Resolved by ADR-0103 |
| [D280](#d280) | The walkthrough has drifted from the grammar and from production | Resolved in place |
| [D281](#d281) | The syntax checker refused two legal forms | Resolved in place |
| [D282](#d282) | The unit's journey broke UC-6: its receipt could not be backdated | Resolved by ADR-0103 |
| [D283](#d283) | The checker counted an action as a way out of a state | Resolved in place |
| [D284](#d284) | ADR-0103's first draft let an unknown filter satisfy an exclusion in a guard, reopening D20 | Resolved by ADR-0103 |
| [D285](#d285) | ADR-0103's first draft withheld who acted more strictly than production, and left the assignment metrics incomplete | Resolved by ADR-0103 |
| [D286](#d286) | ADR-0103's first draft minted serials with no port path and no rule for an absent maker | Resolved by ADR-0103 |
| [D287](#d287) | ADR-0103's first draft declared a monthly utilisation that buckets spans by when they began | Resolved by ADR-0103 |
| [D288](#d288) | Residues of ADR-0103's first draft | Resolved by ADR-0103 |
| [D289](#d289) | A unit bought out of a lease could not be serviced for its buyer | Resolved in place |
| [D290](#d290) | The core kept a push delivery worker, against N6 and UC-20 | Resolved by ADR-0105 |
| [D291](#d291) | Subscription and Proposal had no declared authority, and a proposal no visibility | Resolved by ADR-0105 |
| [D292](#d292) | An empty store could not install its first declaration, and the built-ins were unversioned | Resolved by ADR-0105 |
| [D293](#d293) | A migration was called an assertion, was never checked against the invariants, and "or admitted" had no form | Resolved by ADR-0105 |
| [D294](#d294) | Erasure changed other objects with no event, and a sync could write an erased value back | Resolved by ADR-0105 |
| [D295](#d295) | Only an unsatisfied verdict carried a remedy class | Resolved by ADR-0105 |
| [D296](#d296) | A refusal decided on a request value could not be re-evaluated from its record | Resolved by ADR-0105 |
| [D297](#d297) | An upper-layer application's reason had no field | Resolved by ADR-0105 |
| [D298](#d298) | A late or stopped scheduler misdated time-driven transitions for good | Resolved by ADR-0105 |
| [D299](#d299) | A tracked member added by a publish had no intervals | Resolved by ADR-0106 |
| [D300](#d300) | Gaps in legacy history were promised as "incomplete" with no mechanism, and `.created_at` was undefined for a backdated or ported creation | Resolved by ADR-0106 |
| [D301](#d301) | The port split every current stay in two, and a mirror's refresh lost who and when | Resolved by ADR-0106 |
| [D302](#d302) | A derived attribute reading other objects had no visibility rule under `get` and `query` | Resolved by ADR-0106 |
| [D303](#d303) | Override counts per reason existed only for enum reasons, and admissions were not counted | Resolved by ADR-0106 |
| [D304](#d304) | A metric could read a personal value, so erasure changed counts | Resolved by ADR-0106 |
| [D305](#d305) | A declared combined metric could not be split by version or actor kind, and silent legacy rows took the importer's kind | Resolved by ADR-0106 |
| [D306](#d306) | Cancellations counted as completions, and reopened work was undefined | Resolved by ADR-0106 |
| [D307](#d307) | Percentiles and buckets differed by backend | Resolved by ADR-0106 |
| [D308](#d308) | `.held` on a transition was ambiguous, and "acting" undefined for recordings | Resolved by ADR-0106 |
| [D309](#d309) | `avg` of a duration lost its unit | Resolved by ADR-0106 |
| [D310](#d310) | The unknown-filter rule missed a reader's filter and a row's own collections | Resolved by ADR-0106 |
| [D311](#d311) | The export could not read the permanent refusal counts or labels | Resolved by ADR-0106 |
| [D312](#d312) | A formula over one object's own flow data could be written only as a metric grouped by object | Resolved by ADR-0106 |
| [D313](#d313) | Three limits were unstated: label names, labels' occurred time, multi-choice attributes | Resolved by ADR-0106 |
| [D314](#d314) | Pruning lost who a rule on trial would have refused | Resolved by ADR-0106 |
| [D315](#d315) | The writing transaction was typed TEXT, so a cursor ordered it as text | Resolved in place |
| [D316](#d316) | The refusal rollup could not hold an attempt with no type | Resolved in place |
| [D317](#d317) | The release map contradicted PRD §10 revision 5 | Resolved in place |
| [D318](#d318) | data-driven-engine.md stated superseded design beyond its release map | Resolved in place |
| [D319](#d319) | The harness missed UC-19's fourth route, three failure rows and the erasure exemption | Resolved in place |
| [D320](#d320) | A metric was still defined "across many objects or over time" | Resolved in place |
| [D321](#d321) | DESIGN's dimensions omitted the creator's kind | Resolved in place |
| [D322](#d322) | DESIGN left who rewrites a time-dependent query, so a caller would restate the threshold | Resolved in place |
| [D323](#d323) | Two cosmetic slips: the renderers omitted the p80, and DESIGN dropped "stored" | Resolved in place |
| [D324](#d324) | edge-cases.md stated a database clock, no replay, uncovered grouping and different notes options | Resolved in place |
| [D325](#d325) | N3's measurement before cutover had no owner | Resolved in place |
| [D326](#d326) | DESIGN did not state D7's rule that catalogues are governed | Resolved in place |
| [D327](#d327) | README said the engine does not compete "on flows" | Resolved in place |
| [D328](#d328) | ADR acceptance status disagreed between documents | Resolved in place |
| [D329](#d329) | "Consumer" meant three things, and the glossary lacked the PRD's terms | Resolved in place |
| [D330](#d330) | DESIGN defined a flow more narrowly than the PRD | Resolved in place |
| [D331](#d331) | DESIGN's glossary said a business identifier is consumer-minted | Resolved in place |
| [D332](#d332) | Six examples declared `tracking serial` for records | Resolved in place |
| [D333](#d333) | flow-review gave the store worklists and notifications | Resolved in place |
| [D334](#d334) | G4's proposed revision was tracked nowhere | Resolved in place |
| [D335](#d335) | DESIGN §4 and the harness fixture pointed at the superseded walkthrough | Resolved in place |
| [D336](#d336) | The syntax document's §12 and Q12 still said the counter is unexercised | Resolved in place |
| [D337](#d337) | README and TODO carried stale revisions and counts | Resolved in place |
| [D338](#d338) | TODO said no questions were open | Resolved in place |
| [D339](#d339) | Amendment bullets sat under the wrong headings, and a paragraph split a table | Resolved in place |
| [D340](#d340) | A refused requester was said to read the value a metric guard used | Resolved in place |
| [D341](#d341) | DESIGN did not state L6's per-object order | Resolved in place |
| [D342](#d342) | The impact report omitted what mappings rewrite and the changes a publish supersedes | Resolved in place |
| [D343](#d343) | A list filter on a derived status was recorded as a decision, not a gap in the core | Resolved in place |
| [D344](#d344) | UC-4's subject was stated three ways, and its gate was never written | Resolved in place |
| [D345](#d345) | The opening-stock creation skipped production's serial rule without counting as an override | Resolved in place |
| [D346](#d346) | The first consumer's module omitted the engineer-of-record rule | Resolved in place |
| [D347](#d347) | UC-20's coverage rested on undecided declarations, and the appendix reused version numbers | Resolved in place |
| [D348](#d348) | The walkthrough found low stock by filtering a counter a unit cannot have | Resolved in place |
| [D349](#d349) | Traceability rows were not re-traced after revision 5 | Resolved in place |
| [D350](#d350) | Two case studies described the read surface as it no longer is | Resolved in place |
| [D351](#d351) | Legacy history was said to be preserved while fields were dropped and carrying it left open | Resolved in place |
| [D352](#d352) | L1 was narrowed to exclude labels without a PRD revision | Resolved in place |
| [D353](#d353) | The PRD's proposed C2 said "consumer" | Resolved in place |
| [D354](#d354) | A refusal by an invariant or a cascade could not be re-evaluated from its record | Resolved by ADR-0105 |
| [D355](#d355) | Overrides were counted per free-text reason again, by an `admit` and by an erasure | Resolved by ADR-0105 |
| [D356](#d356) | A gap in coverage could go unreported: an undated creation, and a current stay across a silent span | Resolved by ADR-0106 |
| [D357](#d357) | An `admit` could not yield for an invariant compiled to a constraint | Resolved by ADR-0105 |
| [D358](#d358) | The release map deferred rules the first release needs | Resolved in place |
| [D359](#d359) | `not_erased` had no stated scope | Resolved by ADR-0105 |
| [D360](#d360) | "Every count is the same after an erasure" was false, and the erasure's events had no place in the metrics | Resolved by ADR-0106 |
| [D361](#d361) | Superseded statements survived the repair | Resolved in place |
| [D362](#d362) | D5 was marked covered while labels and overrides do not meet it | Resolved by ADR-0106 |
| [D363](#d363) | Creating a store was a write with no operation and no attribution | Resolved by ADR-0105 |
| [D364](#d364) | Pinning the built-ins was said to pin the language's meaning | Resolved by ADR-0105 |
| [D365](#d365) | ADR-0105 said UC-20 was met only within the backdating bound | Resolved by ADR-0105 |
| [D366](#d366) | An assertion's explanation was said to be personal and marked so nowhere | Resolved by ADR-0106 |
| [D367](#d367) | ADRs still presented push delivery, migration as an assertion, and the first-entry completion rule as current | Resolved in place |
| [D368](#d368) | "Consumer" survived in its three old senses across the implementation documents | Resolved in place |
| [D369](#d369) | Three slips of the first repair: unmarked text, a serial record, a creation without the engineer rule | Resolved in place |
| [D370](#d370) | Counting and structural slips in the repair | Resolved in place |
| [D371](#d371) | The worked example claimed a guard `User.leave` did not declare | Resolved in place |
| [D372](#d372) | Five of the worked example's cases rested on declarations no checked module held | Resolved in place |
| [D373](#d373) | `RobotModel`, which the journey's rules read, was declared nowhere | Resolved in place |
| [D374](#d374) | The syntax checker ignored `use`, so a module was never checked against the closure it imports | Resolved in place |
| [D375](#d375) | Check 19 never resolved a state literal | Resolved in place |
| [D376](#d376) | Check 56 read only the first line of a wrapped guard | Resolved in place |
| [D377](#d377) | The journey's purpose paragraph split its status paragraph | Resolved in place |
| [D378](#d378) | A type's printed rules did not show a cascade declared on another type | Resolved by ADR-0108 |
| [D379](#d379) | Nothing recorded a unit's manufacturer serial or photos after its creation | Resolved by ADR-0109 |
| [D380](#d380) | Check 19 ignored a bare state compared with the object's own state | Resolved by ADR-0109 |
| [D381](#d381) | Nothing stopped two engine releases from serving one store | Resolved by ADR-0110 |
| [D382](#d382) | Nothing said how a new engine release is installed over an existing store | Resolved by ADR-0110 |
| [D383](#d383) | The rule set prints no invariant | Resolved in place |
| [D384](#d384) | The flow format refused the members every object has, and reserved none of their names | Resolved in place |
| [D385](#d385) | The flow format refused a boolean or numeric default written as YAML's own | Resolved in place |
| [D386](#d386) | The flow format said no expression may read the actor, which its own example does | Resolved in place |
| [D387](#d387) | Two sentences of the unit's journey survived the withdrawals of ADR-0114 | Resolved in place |
| [D388](#d388) | The flow checker resolved no import | Resolved by ADR-0121 |
| [D389](#d389) | The flow review's appendix read an observation kind from a shared machine | Resolved in place |
| [D390](#d390) | The flow checker read a money literal's currency as a state | Resolved in place |
| [D391](#d391) | D385's resolution covered defaults and backfills and no other expression | Resolved in place |
| [D392](#d392) | The tickets study's fix-version validator read the resolution its own transition writes | Resolved in place |
| [D393](#d393) | The approvals study's edit claimed to skip writes of required attributes | Resolved in place |
| [D394](#d394) | A value cut at a comma was reported as an unexpected key | Resolved in place |
| [D395](#d395) | A loop's limit does not say what it counts | Resolved by ADR-0122 |
| [D396](#d396) | A loop's collection has no stated moment of evaluation | Resolved by ADR-0122 |
| [D397](#d397) | A transition from any status taken in its own target is not said to re-enter it | Resolved by ADR-0122 |
| [D398](#d398) | The format contradicts the model on a defaulted attribute a creation takes | Resolved by ADR-0122 |
| [D399](#d399) | A pair of single ends is not said to be one-to-one | Resolved by ADR-0122 |
| [D400](#d400) | A combined metric does not say what becomes of the input dimensions it does not group by | Resolved by ADR-0122 |
| [D401](#d401) | A dimension's absent value has no stated group | Resolved by ADR-0122 |
| [D402](#d402) | A sequence's start, step and gaps are not stated | Resolved by ADR-0122 |
| [D403](#d403) | Several refusals have no verdict | Resolved by ADR-0122 |
| [D404](#d404) | An explicit null for an optional input has no stated meaning | Resolved by ADR-0122 |
| [D405](#d405) | The checker lets a loop's where make a step conditional | Resolved by ADR-0122 |
| [D406](#d406) | The checker lets a set reference with no opposite through | Resolved by ADR-0122 |
| [D407](#d407) | The diagram notation promises guards it does not draw | Resolved in place |
| [D408](#d408) | The robot inventory example leaves objects stuck | Resolved in place |
| [D409](#d409) | The Jira catalogue's flows have defects | Resolved in place |
| [D410](#d410) | The robot inventory imported from a module that declares its own types | Resolved in place |
| [D411](#d411) | A required input of a defaulted attribute converted to an input that could be left out | Resolved by ADR-0122 |
| [D412](#d412) | Refusals had no order, and two had no verdict | Resolved by ADR-0122 |
| [D413](#d413) | unreachable_from_here was defined two ways | Resolved by ADR-0122 |
| [D414](#d414) | An aggregate over no elements and a combined metric's join were unstated | Resolved by ADR-0122 |
| [D415](#d415) | The second review found defects of both examples | Resolved in place |
| [D416](#d416) | The schema and the declaration order lagged the prose | Resolved in place |
| [D417](#d417) | Some requests had no verdict, and the generated guards no order | Resolved by ADR-0122 |
| [D418](#d418) | actor.id was two things | Resolved by ADR-0122 |
| [D419](#d419) | Assertions, set writes, uniqueness names and a forward reference were unstated | Resolved by ADR-0122 |
| [D420](#d420) | An assertion left a unit's claims behind | Resolved in place |
| [D421](#d421) | An assertion's guards and admissions, and the order of a refusal's causes, were unstated | Resolved by ADR-0122 |
| [D422](#d422) | Wording that misled a builder | Resolved in place |
| [D423](#d423) | A set attribute's value before anything writes it was unstated | Resolved by ADR-0122 |
| [D424](#d424) | Whether a backdated request's calls check the occurred time against their own objects was unstated | Resolved by ADR-0122 |
| [D425](#d425) | The order of an invariant refusal that fails on several objects was unstated | Resolved by ADR-0122 |
| [D426](#d426) | `self_serviceable` declared where no input of the request can satisfy the guard | Resolved by ADR-0122 |
| [D427](#d427) | Two descriptions that misled a builder | Resolved in place |
| [D428](#d428) | ADR-0122's decision 28 checked an internal transition's own interval, against the model | Resolved by ADR-0122 |
| [D429](#d429) | A cycle of derived attributes across types passed every step | Resolved by ADR-0122 |
| [D430](#d430) | An invariant refusal's remedy had two readings | Resolved by ADR-0122 |
| [D431](#d431) | `dependent` had two definitions, and two of the journey's remedies were false | Resolved by ADR-0122 |
| [D432](#d432) | Wording that misled a builder, and a reserved category §10 did not list | Resolved in place |
| [D433](#d433) | The library API's verdicts lagged ADR-0122 | Resolved by ADR-0122 |
| [D434](#d434) | ADR-0122's decision 33 told a duplicate another object must change, and read an input left out two ways | Resolved by ADR-0122 |
| [D435](#d435) | Two Jira names and descriptions that misled a builder | Resolved in place |
| [D436](#d436) | Whether a `unique` attribute needs `indexed` was unstated | Resolved by ADR-0122 |
| [D437](#d437) | Which objects a refusal names was unstated | Resolved by ADR-0122 |
| [D438](#d438) | Three descriptions and an admission that misled a builder | Resolved in place |
| [D439](#d439) | ADR-0122's decision 38 left four cases of a refusal's objects open | Resolved by ADR-0122 |
| [D440](#d440) | Three of the journey's descriptions that misled a builder | Resolved in place |
| [D441](#d441) | ADR-0122's decision 39 contradicted itself on an empty collection and left a compared reference undefined | Resolved by ADR-0122 |
| [D442](#d442) | The journey's `Lease` read as ending by itself | Resolved in place |
| [D443](#d443) | Whether a set-valued dimension counts a row per member or per value was unstated | Resolved by ADR-0123 |
| [D444](#d444) | Whether a group whose rows all lack a body is reported was unstated | Resolved by ADR-0123 |
| [D445](#d445) | No agent could act on the journey's store | Resolved in place |
| [D446](#d446) | The model's inspection gate declared a remedy decision 30 rules out | Resolved in place |
| [D447](#d447) | The format's metric source named an observation's kind where it takes its collection | Resolved in place |
| [D448](#d448) | No service could act on the journey's store | Resolved in place |
| [D449](#d449) | How a combined metric is read by fewer dimensions than it groups by was unstated | Resolved by ADR-0124 |
| [D450](#d450) | What the attempt log records for a request naming an unknown actor was unstated | Resolved by ADR-0125 |
| [D451](#d451) | The door for per-person reads covered a read that keeps a person's dimension, not one that binds it | Resolved in place |
| [D452](#d452) | No new store could take a request: nothing held its first actor | Resolved by ADR-0126 |
| [D453](#d453) | The journey let a user with open service jobs leave | Resolved in place |
| [D454](#d454) | The operations review's `filled` did not wait for a unit bought for the delivery | Resolved in place |
| [D455](#d455) | An evaluator guard marked `eager` behaved as `deferred` | Resolved by ADR-0133 |
| [D456](#d456) | The flow format could not write a part on an abstract base, and let a subtype leave it uncovered | Resolved by ADR-0133 |
| [D457](#d457) | An invariant reading a personal attribute was compiled to a constraint an erasure would break | Resolved in place |
| [D458](#d458) | A base was narrowed to abstract types with no decision recording it | Resolved in place |
| [D459](#d459) | Leaving deleted and superseded objects out of default reads was dropped without a record | Resolved in place |
| [D460](#d460) | DESIGN.md still inferred an omitted remedy class and had types carry written versions | Resolved in place |
| [D461](#d461) | A type with a personal attribute could declare no erasure, against PRD D8 | Resolved by ADR-0133 |
| [D462](#d462) | ADR-0133's erasure rule reached the check tables and not the prose | Resolved in place |
| [D463](#d463) | A personal input could be declared where nothing erases it | Resolved by ADR-0134 |
| [D464](#d464) | The operator's creation could not be stored as ADR-0126 wrote it | Resolved by ADR-0134 |
| [D465](#d465) | The documents did not give a reused key the remedy ADR-0105 decided | Resolved in place |
| [D466](#d466) | `library-api.md` §4 and §7 disagreed with the verdicts `DESIGN.md` states | Resolved in place |
| [D467](#d467) | Two checker gaps and a latent crash | Resolved in place |
| [D468](#d468) | The PRD disagreed with itself | Resolved by PRD revision 15, with two revisions proposed in PRD §12 |
| [D469](#d469) | The traceability map had not followed the decisions since revision 10 | Resolved in place |
| [D470](#d470) | The evaluation and the first-consumer check stated what later decisions changed | Resolved in place |
| [D471](#d471) | Capabilities, the text language and the pre-Rust plan survived in the implementation documents | Resolved in place |
| [D472](#d472) | Counts and rules the implementation documents had wrong | Resolved in place |
| [D473](#d473) | The worked examples still waited on decisions the author had closed | Resolved in place |
| [D474](#d474) | The authoring documents lagged ADR-0116 and ADR-0131 | Resolved in place |
| [D475](#d475) | The case studies, the walkthrough and `TODO.md` misstated the record | Resolved in place |
| [D476](#d476) | DESIGN.md read whole was out of step in places | Resolved in place |
| [D477](#d477) | The decision records from ADR-0081 on still stated what ADR-0114 withdrew | Resolved in place |
| [D478](#d478) | An example wrote a membership in brackets, which the grammar does not have, and both checkers passed it | Resolved in place |
| [D479](#d479) | `DESIGN.md` §5.5 listed no verdict for a refused call | Resolved in place |
| [D480](#d480) | `flow-format.md` §11 refused every left-out required input as invalid input, where §4.8 refuses one of an optional attribute by its generated guard | Resolved in place |
| [D481](#d481) | The issues example could not estimate a work item created without an estimate, so it could never be reviewed or done | Resolved in place |
| [D482](#d482) | The issues example's `schedule` compared with a start date no transition wrote, so it never applied | Resolved in place |
| [D483](#d483) | No checker reports a guard or filter that can be unknown through an optional it never tests, which ADR-0103 has the publish report list | Resolved in place |
| [D484](#d484) | A declared decimal's precision has no bound, while SQLite stores it as a 64-bit integer | Resolved by ADR-0143 |
| [D485](#d485) | A superseding transition could name no successor or several: an optional successor, a `supersede` in a loop, or two, passed both checkers | Resolved in place |
| [D486](#d486) | Nothing refuses a successor that is the object itself or already superseded, so a supersession chain can close on itself, and the customers example lets one request do it | Resolved by ADR-0144 |
| [D487](#d487) | The flow format omitted that an `audit` or `warn` failure is written to the attempt log, what its remedy means, whose log holds it, the standard metrics that count it, and the marking of a figure that names a person | Resolved in place |
| [D488](#d488) | The flow format and the checker's notice said an unknown guard refuses, where an unknown `audit` or `warn` guard is recorded or raised and refuses nothing | Resolved in place |
| [D489](#d489) | `declaration-syntax.md` §8.2 illustrated a guard reading `actor`, which check 64 refuses | Resolved in place |
| [D490](#d490) | A transition named in a metric's filter was never checked, so a misspelt one counted nothing | Resolved in place |
| [D491](#d491) | The flow checker let an enumeration's member be written to a `string` attribute, against check 17 | Resolved in place |
| [D492](#d492) | Four small gaps in the flow format and its checker: the quoting rule, other categories, an identity in an example, and what the checker reports | Resolved in place |
| [D493](#d493) | A type name no module declares passed the flow checker, taken as some type nothing checked | Resolved in place |
| [D494](#d494) | The strict loader read a date, or a timestamp with seconds, as a Python date, and the names check read a singular `day` or `week` as a name, unlike the parser and the core | Resolved in place |
| [D495](#d495) | Recording and correcting a datapoint or an attribute left their occurred time, what an invariant may read and what a correction replaces unsettled | Resolved by ADR-0146 |
| [D496](#d496) | Publishing with a migration left what refuses it, the order of its writes, its report's severities, proposals across it and what "live" means unsettled | Resolved by ADR-0146 |
| [D497](#d497) | The import left its transaction, a refresh, the disposition file, a mirror's declaration, an erased object's values and a port-opened interval's actor unsettled | Resolved by ADR-0146 |
| [D498](#d498) | An evaluator's freshness, reuse, absent arguments and declared arguments were unsettled | Resolved by ADR-0146 |
| [D499](#d499) | Erasure's reach over a merged group, across versions and to callers, its admissions, a group's inputs and a repeated erasure were unsettled | Resolved by ADR-0146 |
| [D500](#d500) | Filing a proposal, a refused approval, a proposal's expiry and the flow change's lifecycle were unsettled | Resolved by ADR-0146 |
| [D501](#d501) | Delivery left events that are no transition, a pull's cursor and lag's clock unsettled | Resolved by ADR-0146 |
| [D502](#d502) | Four of the adversarial harness's failure conditions could pass and fail the same engine differently | Resolved by ADR-0146 |
| [D503](#d503) | Metrics could compute different values over the same history: a combined metric's broadcast, `.held` on a span, gaps, closed stretches, flags, split pieces, percentiles, fixed measures and rounding | Resolved by ADR-0146 |
| [D504](#d504) | Coverage, uniqueness, `range`, bound names, an abstract `summary`, `cascaded`, and the objects and order a refusal names were unsettled in the model's details | Resolved by ADR-0146 |
| [D505](#d505) | Recording, correcting and dating a request left a correction's subject and times, a caused transition's interval failure, what "changes" means, `now` in an effect, and what an expectation can state unsettled | Resolved by ADR-0147 |
| [D506](#d506) | When an evaluator is consulted, how `fresh` measures an answer's age, what a verdict too old gives, and check 61's scope were unsettled | Resolved by ADR-0147 |
| [D507](#d507) | An attribute correction left where its span begins, whether it opens or merges intervals, which rows carry `.corrected_by`, its own row's `.held`, `changed_since` and its provenance unsettled | Resolved by ADR-0147 |
| [D508](#d508) | Erasure left its admissions, `not_erased` on `clear`, a group's order and inputs, erasing again, the reach per version, and supersession's edges unsettled | Resolved by ADR-0147 |
| [D509](#d509) | Proposals and subscriptions had no shape to file, decide or manage them, a refused `pull` could not be expressed, and filing, expiry, the `DeclarationChange` lifecycle and cursors were unsettled | Resolved by ADR-0147 |
| [D510](#d510) | Uniqueness over an absent `with`, the order of inherited and machine invariants, the objects a refusal names, `cascaded`, the effect's order, bound names and a loop over values were unsettled | Resolved by ADR-0147 |
| [D511](#d511) | Publishing left renames, unchanged backfills, mirrors, standing admissions, cross-object invariants, `CHECK` order, the impact categories and a dozen mappings' edges unsettled | Resolved by ADR-0147 |
| [D512](#d512) | The import left the built-in assertion's guards, refreshes, re-sent batches, a port's changers and `recorded_from`, silent spans, the new classes and its matching key unsettled, and the harness its declaration and mirrors' parts | Resolved by ADR-0147 |
| [D513](#d513) | Metrics left the closed stretch's reach, `time_in`, `.held` on a port's span, percentile selection, integer division, flags' groups and rows, broadcast binding, `gaps`, row order, hops and abstract bases unsettled | Resolved by ADR-0147 |
| [D514](#d514) | The text written for ADR-0147 contradicted other passages and regressed in about thirty places, among them which objects a publish's invariants are evaluated over | Resolved by ADR-0148 |
| [D515](#d515) | One rule was stated in full in up to five documents, so each decision had to land in all of them and the copies drifted | Resolved by ADR-0148 |
| [D516](#d516) | The third cold reading's other findings are edges a builder reaches, recorded as open questions | Resolved |
| [D517](#d517) | The flow checker read a left-out input as deciding a request a state refuses first | Resolved |
| [D518](#d518) | The flow checker accepted an external transition from a state to itself | Resolved |
| [D519](#d519) | The reference runner held a base's uniqueness along one line of its family | Resolved |
| [D520](#d520) | The storage design gave a reference into a family no table to name | Resolved |
| [D521](#d521) | The built-in Proposal's states were spelt two ways | Resolved |
| [D522](#d522) | The interval index had no column for a row's `.corrected_by` | Resolved |
| [D523](#d523) | An approval's `cascaded` read as listing the target's own transition | Resolved |
| [D524](#d524) | `import_batch` took a disposition file no document defined | Resolved by ADR-0154 |
| [D525](#d525) | A refused import batch had nowhere to say why | Resolved by ADR-0154 |
| [D526](#d526) | An example's import admitted whatever it violated | Resolved by ADR-0154 |
| [D527](#d527) | A publish's redaction could break an invariant after the invariants were checked | Resolved by ADR-0155 |
| [D528](#d528) | A type-changed attribute's intervals had nowhere to go | Resolved by ADR-0155 |
| [D529](#d529) | Two modules checked together each declare a type `Service`, and a store holding both keeps one | Resolved by ADR-0163 |
| [D530](#d530) | A publish's rename did not carry the attribute write index | Resolved |
| [D531](#d531) | A publish left standing an admission its version cures | Resolved |
| [D532](#d532) | A kind's new invariant its old observations violate refused every later request | Resolved |
| [D533](#d533) | `lookup` missed an identifier a publish made one | Resolved |
| [D534](#d534) | The reference runner took a flow function for an evaluator wherever every evaluator is left unanswered | Resolved |
| [D535](#d535) | A pending proposal offered none of its decisions | Resolved |
| [D536](#d536) | A metric's page had no place for a state or member the installed version no longer declares | Resolved |
| [D537](#d537) | The core's dry run read the metric a guard reads | Resolved |
| [D538](#d538) | A dry run counted a refused offer as waiting, by its guards' order | Resolved |
| [D539](#d539) | The runner held recordings made before a publish to the kind's new invariant | Resolved |
| [D540](#d540) | The runner's erasure left a personal enumeration's intervals holding their values | Resolved |
| [D541](#d541) | The runner's import required an end of a relationship the other end stores | Resolved |
| [D542](#d542) | The runner's dry run stopped on a guard naming no condition | Resolved |
| [D543](#d543) | The runner's sandbox declared each type as the loaded version wrote it after a publish | Resolved |
| [D544](#d544) | Check 44 refused a mirror's minted identifier, counting no creation as writing nothing | Resolved |
| [D545](#d545) | The core's checker oracle compared findings as sets, so a finding made twice agreed with one made once | Resolved |
| [D546](#d546) | The core read a derived amount or decimal summed over nothing as the integer 0, where the runner read its zero | Resolved |
| [D547](#d547) | The core answers an invariant that fails on an object the request creates with no remedy | Resolved |
| [D548](#d548) | The two backends compare an example's expected value with a derived attribute by different rules | Resolved |
| [D549](#d549) | Check 24 does not type a product of decimals, so a scale mismatch after `*` passes | Resolved |
| [D550](#d550) | The checkers refuse `i.held(<member>)` in a formula metric, which the reference documents | Resolved |
| [D551](#d551) | Check 13 refuses a creation that names its result when the created transition is only via its creator | Resolved |
| [D552](#d552) | `get` answers `null` for a set reference, which is never absent | Resolved |
| [D553](#d553) | No verdict is named for proposing a transition that is not proposable, and the backends differ | Resolved |
| [D554](#d554) | An amount past the store's range is a fault, not a refusal | Resolved |
| [D555](#d555) | The wire's faults and reads break ADR-0150's shapes, and unknown keys are ignored | Resolved |
| [D556](#d556) | A filter compares a reference with a string silently, and reads an unquoted id as a subtraction | Resolved |
| [D557](#d557) | `approvals.yaml`'s `PurchaseRequest` declares `item`, which nothing writes | Resolved |
| [D558](#d558) | The README and the engine's entry points mislead a newcomer | Resolved |
| [D559](#d559) | A `file` attribute's wire form is unspecified, and the core takes any string | Resolved |
| [D560](#d560) | The reference runner's wire refuses an actor named by its identity, and faults on a login given as a reference | Resolved |
| [D561](#d561) | The README says a deployment's service is not yet built | Resolved |
| [D562](#d562) | An event's consulted verdicts sit inside its payload, not at the top level the library's `Event` gives them | Resolved |
| [D563](#d563) | A slow evaluator endpoint holds every request | Resolved |
| [D564](#d564) | The generated tools cannot read, though each tells the agent to call availability first | Resolved |
| [D565](#d565) | A metric by a recorded identity is not marked as naming a person | Resolved |
| [D566](#d566) | Who acts does not count as provably present for what a state requires | Resolved |
| [D567](#d567) | The coverage notice asks for examples of transitions no request may name | Resolved |
| [D568](#d568) | A metric expectation reads a value that is also an alias as the alias's object | Resolved |
| [D569](#d569) | A metric read's filter naming what its rows do not bind answers nothing | Resolved |
| [D570](#d570) | A `get` or `history` naming no object answers null | Resolved |
| [D571](#d571) | A tool's money pattern accepts more places than its currency has | Resolved |
| [D572](#d572) | The import batch's JSON is documented only in a test and the core's source | Resolved |
| [D573](#d573) | The evaluator endpoint's call is shown only in an ADR | Resolved |
| [D574](#d574) | The guide's pattern for who acted, written through references, vetoes later changes to what it reads | Resolved |
| [D575](#d575) | The go-live's constraints on the model are found only by trying | Resolved |
| [D576](#d576) | The built-in label offer on every object is unmentioned in the guides | Resolved |
| [D577](#d577) | A required input left out arrives in two shapes, unsaid to an application | Resolved |
| [D578](#d578) | An attribute named `<reference>_id` beside the reference cannot be stored | Resolved |
| [D579](#d579) | `taken_by` could not mark an erasure or an assertion | Resolved |
| [D580](#d580) | A query's filter was not typed | Resolved |
| [D581](#d581) | A refusal named the would-be id of an object its request was creating | Resolved |
| [D582](#d582) | A `taken_by` refusal did not tell `proposable` | Resolved |
| [D583](#d583) | The agent's `query_objects` tool could not page | Resolved |
| [D584](#d584) | An erasure left what it erased in the store's files | Resolved |
| [D585](#d585) | An import batch sent again unchanged was refused | Resolved |
| [D586](#d586) | `mirror-version.py` wrote a go-live version the checker refused | Resolved |
| [D587](#d587) | The format card wrote `unique`'s `with` and `where` as one form | Resolved |
| [D588](#d588) | The README said reads do not page, and drew PostgreSQL | Resolved |
| [D589](#d589) | That the store never reads an actor's state was unsaid | Resolved |
| [D590](#d590) | Running a deployment was unsaid | Resolved |
| [D591](#d591) | A deadline was copied into the application's scheduler | Resolved |
| [D592](#d592) | The wire left unsaid what an application relies on | Resolved |
| [D593](#d593) | The core made no index for an attribute marked `indexed` | Resolved |
| [D594](#d594) | An actor named by its identity was found by reading every actor | Resolved |
| [D595](#d595) | The in-memory column index was rebuilt whenever an object was held | Resolved |
| [D596](#d596) | `available` computed every object's every offer | Resolved |
| [D597](#d597) | An erasure's truncation waited on every reader under the writer's lock | Resolved |
| [D598](#d598) | A module's YAML nesting was unbounded | Resolved |
| [D599](#d599) | The core's check copied the library for each type | Resolved |
| [D600](#d600) | A submit's dry run ran under the writer's lock | Resolved |
| [D601](#d601) | The least integer's magnitude overflowed in the core's encoders | Resolved |
| [D602](#d602) | The reference runner refused the least integer as an input | Resolved |
| [D603](#d603) | The reference runner held a string-carried integer input as a string | Resolved |
| [D604](#d604) | A dry run's simulation ran past the read's deadline | Resolved |
| [D605](#d605) | An exact lookup gathered every object holding no value | Resolved |
| [D606](#d606) | An external identifier had no index unless marked | Resolved |
| [D607](#d607) | One import batch could stop every write for good | Resolved |
| [D608](#d608) | A publish report kept one of the checks' findings of each code | Resolved |
| [D609](#d609) | A refused restore's fix claimed and not made whole | Resolved |
| [D610](#d610) | The core's checker took a source's byte-order mark into its first key | Resolved |
| [D611](#d611) | A proposal's proposer named two ways, and one way in neither backend | Resolved |
| [D612](#d612) | The reference's self-test reported a plant by another's result | Resolved |
| [D613](#d613) | The reference runner named a proposal's actor by its object | Resolved |
| [D614](#d614) | An identity's check swept every actor for each actor checked | Resolved |
| [D615](#d615) | `referrers` read the store whole for each object | Resolved |
| [D616](#d616) | `query`'s order took any attribute where its decision said an indexed one | Resolved |
| [D617](#d617) | The guide's `time-sync.target` waited for nothing | Resolved |
| [D618](#d618) | A dry run held an erased value in the store's files | Resolved |
| [D619](#d619) | Identities equal but for case, from an earlier release, could not be decided | Resolved |
| [D620](#d620) | The evaluator's transport followed redirects | Resolved |
| [D621](#d621) | A change's source parsed in time growing with the square of a mapping's keys | Resolved |
| [D622](#d622) | A page of `query`, `pull` or `export` had no bound in bytes | Resolved |
| [D623](#d623) | A change's checks grew with the square of the types it declares | Resolved |
| [D624](#d624) | A stalled write's log line waited for the writer it was about | Resolved |
| [D625](#d625) | A derived attribute reading itself through a reference aborted the service | Resolved |
| [D626](#d626) | A subscription's reads held whole events they did not answer | Resolved |
| [D627](#d627) | An approval ran on what its approver never saw | Resolved |
| [D628](#d628) | A request's panic kept its connection's place for good | Resolved |
| [D629](#d629) | A change's checks and a dry run's impact grew faster than what they read | Resolved |
| [D630](#d630) | A log reader that stopped reading froze every request | Resolved |
| [D631](#d631) | A chain of derived attributes each reading the one before twice held the dry run's slot | Resolved |
| [D632](#d632) | A page of a type's intervals read the whole log for each of its objects | Resolved |
| [D633](#d633) | A derived attribute reading itself through a set still aborted the service | Resolved |
| [D634](#d634) | A published chain of derived attributes cost a second of a core on each read | Resolved |
| [D635](#d635) | A decimal written past its digits answered `501` | Resolved |
| [D636](#d636) | A page of the log's export held each event's object whole | Resolved |
| [D637](#d637) | A doubling chain split across modules passed each module's bound | Resolved |
| [D638](#d638) | A query aggregating for each object waited among the worklists | Resolved |
| [D639](#d639) | A page of `available` read every object in its states | Resolved |
| [D640](#d640) | A chain of calls had no depth bound at run time | Resolved |
| [D641](#d641) | Both checkers read a string literal's upper-case text as a state | Resolved |
| [D642](#d642) | Reading the records of more than eight objects of a type read every object's | Resolved |
| [D643](#d643) | An erasure missed an evaluator's argument and a decided proposal's inputs | Resolved |
| [D644](#d644) | An agent's tool was not bound to its type | Resolved |
| [D645](#d645) | Object reads whose rules grow with the store ran in no pool | Resolved |
| [D646](#d646) | A change's checks grew with the square of the types they refused | Resolved |
| [D647](#d647) | Requests holding every runtime thread kept `/health` waiting | Resolved |
| [D648](#d648) | An import's dry run answered clean a batch the run refused | Resolved |
| [D649](#d649) | A read of one object waited among the analytics where any rule of its type grew | Resolved |
| [D650](#d650) | A metric bound to one claimant read every object of its type | Resolved |
| [D651](#d651) | Heavy reads at once each cost what all of them did | Resolved |
| [D652](#d652) | An agent's query could filter and order by personal members | Resolved |
| [D653](#d653) | Derived attributes chained past 64 deep answered null | Resolved |
| [D654](#d654) | After an erasure, a reused key replayed a verdict for another request | Resolved |
| [D655](#d655) | An assignment of no value answered `501 not_run` | Resolved |
| [D656](#d656) | Work for a client that has gone runs to its end in its pool | Resolved by ADR-0205 |
| [D657](#d657) | A query computing a field that scans its type waited among the worklists | Resolved |
| [D658](#d658) | A limit over an unbounded set left objects past it stuck, unnoticed | Resolved |
| [D659](#d659) | An import dropped an entry time of an untracked dimension | Resolved |
| [D660](#d660) | A long `--socket` path was refused after `--create` made the store | Resolved |
| [D661](#d661) | The guide's backup timer kept every copy | Resolved |
| [D662](#d662) | A process id's file was committed | Resolved |
| [D663](#d663) | An erased actor's identity survived where an effect wrote it | Resolved |
| [D664](#d664) | The concurrency fix lived in the build's environment | Resolved |
| [D665](#d665) | An unknown actor's query passed the personal guard | Resolved |
| [D666](#d666) | A metric read bound on the wire read its type whole | Resolved |
| [D667](#d667) | A date moved by part of a day answered `501 not_run` | Resolved |
| [D668](#d668) | An identity shaped as an object's id in another case was taken | Resolved |
| [D669](#d669) | A type added later may make an identity name an object | Resolved by ADR-0205 |
| [D670](#d670) | An agent's `check` revealed personal values and left no trace | Resolved |
| [D671](#d671) | A per-person metric's value travels in events' `consulted` | Resolved |
| [D672](#d672) | The start's `-wal` message read as advice to delete it after a crash | Resolved |
| [D673](#d673) | A restore brings back what was erased, unsaid | Resolved |
| [D674](#d674) | `operate.md` lacked a prune unit, the socket's order and other steps | Resolved |
| [D675](#d675) | `agents.md` named the wrong refusal code | Resolved |
| [D676](#d676) | A busy `--metrics-bind` port was refused without the flag's name | Resolved |
| [D677](#d677) | An erased identity survived where the flow copied it | Resolved |
| [D678](#d678) | A metric read a personal value through a reference or a derived attribute | Resolved |
| [D679](#d679) | A `pull` past the log answered an empty page | Resolved |
| [D680](#d680) | The guide's socket calls needed the service's user, unsaid | Resolved |
| [D681](#d681) | A build from the root took rustup's default toolchain, unsaid | Resolved |
| [D682](#d682) | An erased value stayed in an index page's free space | Resolved |
| [D683](#d683) | A page's memory followed what it read, unsaid | Resolved |
| [D684](#d684) | `export` names a personal identity as `actor_id`, unsaid | Resolved |
| [D685](#d685) | `errors.md` gave the wrong code for a decimal's places | Resolved |
| [D686](#d686) | Any actor may run `import_batch`, unsaid | Resolved |
| [D687](#d687) | Both checkers accept three constructs the core refuses at run time | Resolved |
| [D688](#d688) | Writes answered while `/health` found the store unreadable | Resolved by ADR-0205 |
| [D689](#d689) | A subscription to nothing is taken and delivers nothing | Resolved by ADR-0205 |
| [D690](#d690) | A dropped type's objects unreadable after a restart | Resolved |
| [D691](#d691) | An object an erasure redacted counted as erased itself | Resolved |
| [D692](#d692) | The log does not reproduce a row: an event records its inputs, never its effects' writes | Resolved by ADR-0209 |
| [D693](#d693) | An actor's identity another actor holds is refused with nothing in its record of what it read | Resolved |
| [D694](#d694) | A second correction of an observation is refused with nothing in its record of the correction that refused it | Resolved |
| [D695](#d695) | A member read through a reference that its type does not declare was accepted | Resolved |
| [D696](#d696) | An invariant's scan of a type included the object written, so a booking overlapped itself | Resolved |
| [D697](#d697) | A scan narrowed by an index named what its narrowing read | Resolved |
| [D698](#d698) | The harness's oracle scanned the object written, so a booking overlapped itself there too | Resolved |
| [D699](#d699) | A chain of `implies` counted as no level of nesting, so a long one exhausted the stack | Resolved |
| [D700](#d700) | A tree past the depth bound was built whole, and its drop exhausted the stack | Resolved |
| [D701](#d701) | The Flow Studio's page lacked the input reason `wrong_media_type`, so it named a file of the wrong type "undefined" | Resolved |
| [D702](#d702) | A key replayed a request to an actor or a principal that no longer acts, before refusing it | Resolved |
| [D703](#d703) | An external identifier's uniqueness was named after every declared one, against declaration order | Resolved |
| [D704](#d704) | The Flow Studio's sandbox on the reference runner refused a set of references given as an input | Resolved |
| [D705](#d705) | A type moved to another module under its own name was noted as gone, and compared with nothing where it went | Resolved |
| [D706](#d706) | Every request walked the whole library for the names it marks personal, each walk dearer from 0.32.0 | Resolved |
| [D707](#d707) | A type moved to another module under a new name was noted as gone from the module it left | Resolved |
| [D708](#d708) | An example could not state the state its object reaches through a transition its request reaches | Resolved |
| [D709](#d709) | A cascade's or a follow's inputs were not read for the names they read | Resolved |
| [D710](#d710) | The core's YAML loader accepts a tab where the flow checker's refuses it | Resolved |
| [D711](#d711) | The core's YAML loader refuses three forms the flow checker's reads | Resolved |
| [D712](#d712) | The core's YAML loader drops a tag the flow checker's reads | Resolved |
| [D713](#d713) | A combined metric's dimension naming a person is bound without the opt-in | Resolved |
| [D714](#d714) | A refresh of an erased object writes its personal values back | Resolved |
| [D715](#d715) | An erasure misses a proposal on another object that holds the erased person's values | Resolved |
| [D716](#d716) | A backfill may read no member every object has but `state`, and the core reads `declaration_version` in one as the version under publish | Resolved |
| [D717](#d717) | An expired proposal is read as pending, and its approval offered | Resolved |
| [D718](#d718) | The printed `Proposal` declaration lacks `propose`, and prints `invalidate` requestable | Resolved |
| [D719](#d719) | Four standard metrics have no `version` dimension | Resolved |
| [D720](#d720) | Both checkers count a dimension's final member as a hop | Resolved |
| [D721](#d721) | An actor's id, and an identity read from a dataset row's object or a label's subject, are left unmarked | Resolved |
| [D722](#d722) | An example calling a function with no stub is not run in the core, where it fails | Resolved |
| [D723](#d723) | A clearable input given null on an erased object's personal attribute is refused | Resolved |
| [D724](#d724) | The reference runner marks an erasure's event an override where no admission was recorded | Resolved |
| [D725](#d725) | Check 60 compares erasures only along each `supersede` step | Resolved |
| [D726](#d726) | A `may_admit` of a base's invariant passes the checker and admits nothing | Resolved |
| [D727](#d727) | Check 44 accepts a scope an effect assigns, which the mint cannot read | Resolved |
| [D728](#d728) | The reference runner names no `loop` for a loop's or a cascade's over-limit | Resolved |
| [D729](#d729) | A metric page orders states of two types, or members of two enumerations, by when it read them | Resolved |
| [D730](#d730) | A metric over observations, spans, events, labels or attempts reads a personal value through its row's object unrefused | Resolved |
| [D731](#d731) | Check 61 refuses an evaluator's argument the request wrote, and a metric's only where a caller binds it | Resolved |
| [D732](#d732) | A correction whose listed attribute an input writes is held to `occurred_within` | Resolved |
| [D733](#d733) | A correction back to a legacy interval's value merges with it | Resolved |
| [D734](#d734) | An example's `values` may name `id` | Resolved |
| [D735](#d735) | A publish newly marking an input personal redacts nothing | Resolved |
| [D736](#d736) | A mirror may declare a superseding state | Resolved |
| [D737](#d737) | A cascaded part's refusal gives the part's own verdict, which names no part | Resolved |
| [D738](#d738) | An effect may bind a name that an earlier binding in scope holds | Resolved |
| [D739](#d739) | An unused `admit` is not reported | Resolved |
| [D740](#d740) | A standing admission covers a changed invariant | Resolved |
| [D741](#d741) | A publish's redaction leaves the attribute's values in callers' and caused events | Resolved |
| [D742](#d742) | The harness checks no part alive under a whole in a terminal state | Resolved |
| [D743](#d743) | The reference runner fixes `.completes` when an event is recorded | Resolved |
| [D744](#d744) | The reference runner's refresh records no value its event's `.held` reads | Resolved |
| [D745](#d745) | An erasure reading an earlier version's call misses a name a move and a rename changed, and one its callee writes into an attribute renamed since | Resolved |
| [D746](#d746) | Erasing one person empties another person's proposals, and invalidates the pending ones | Resolved |
| [D747](#d747) | A publish redacting what it newly marks personal misses a value an earlier version, or the move it makes, renamed | Resolved |
| [D748](#d748) | An erasure misses a proposal whose call looped over a set a later version dropped, and follows a reference cleared before one dropped it | Resolved |
| [D749](#d749) | An erasure and an export read a moved object's old events by names it never had | Resolved |
| [D750](#d750) | An erasure leaves a copy another object holds where a migration since carried it to another name | Resolved |
| [D751](#d751) | The reference runner's publish leaves the copies other objects hold of what it newly marks personal | Resolved |
| [D752](#d752) | An example cannot name a follower no clause selects where a call takes the transition followed | Resolved |
| [D753](#d753) | An erasure leaves a person's value in the index of who held what | Resolved |
| [D754](#d754) | An erasure misses a copy whose attribute a version dropped or retyped, and judges one a move renamed by a stale index | Resolved |
| [D755](#d755) | An erasure empties a set another object holds, or leaves the person's element in it | Resolved |
| [D756](#d756) | A list a loop writes from is not read as personal | Resolved |
| [D757](#d757) | An erasure leaves the copy a correction on another object replaced | Resolved |
| [D758](#d758) | A publish moving a type whose set an earlier version dropped or retyped fails | Resolved |
| [D759](#d759) | An erasure is refused for a rule that reads what it erased other than by name | Resolved |
| [D760](#d760) | A publish completing an erasure leaves a rule its redaction breaks unadmitted | Resolved |
| [D761](#d761) | An attribute added under a name an earlier version dropped takes the old values back | Resolved |
| [D762](#d762) | A publish judges a set or a counter it adds as absent | Resolved |
| [D763](#d763) | A member tracked again opens no interval | Resolved |
| [D764](#d764) | The core does not time the stored end of a one-to-one relationship | Open |
| [D765](#d765) | An erasure admits a rule its own effect breaks | Resolved |
| [D766](#d766) | A metric's filter refuses every function call | Resolved |
| [D767](#d767) | The checkers check no guard's reference to a standard metric | Resolved |
| [D768](#d768) | 0.35.0's upgrade step says its built-ins are unchanged, though four standard metrics changed | Resolved |
---

## Severity 1: breaks the model or a running system

### D01
**Cascaded transitions cannot see each other's writes.**
`docs/adr/0019-outcomes-cascade-across-relationships-atomically.md:14` requires "All guards first ... evaluated before anything is written", and `docs/DESIGN.md:167`/`:169` separate guard evaluation (step 5) from writing (step 7).

Breaks three things:
1. `IntakeBatch.commit` cascades `inventorize` then `reserve` (`docs/design/first-consumer-walkthrough.md:191`). Reserve requires the unit `AVAILABLE`, which only the first cascade produces. Against a pre-write snapshot the guard always fails. This is ADR-0019's own motivating example (`0019:8`) and the scenario that closes the double-booking window.
2. Order placement cascades `product.reserve(qty)` per line (`docs/design/case-study-orders.md:16`) guarded on `on_hand - reserved >= inputs.qty` (`:20`). Two lines on one product both read the same snapshot, both pass, both apply. One order oversells itself.
3. `reserved := reserved + qty` applied twice from one snapshot is either 12 or a lost update to 6. No rule states which.

**Resolution required:** a decision on sequential versus simultaneous cascade application, and on repeated writes to one attribute.

**Resolved by ADR-0038.** Sequential application: each cascade's guards see the writes of those before it; failure aborts before commit; iteration in ascending id order; writes are read-modify-write.

### D02
**Reads outside the lock set are unisolated.**
`docs/adr/0023-transitions-execute-under-locks-and-may-carry-an-expected-version.md:13` locks only what is written; `:14` states "Objects that are only read are not locked" and grants serialisable isolation to *invariants* alone. No document states the isolation level of the transition transaction.

Defeats ADR-0024 by construction. Its delete guard is `none(<referencing type> where <reference> == this and state not terminal)` (`docs/adr/0024-deletion-is-a-terminal-transition-gated-on-live-references.md:13`). The reference lives on the referencing row, so `Customer.delete` and `Delivery.create` lock disjoint rows, share no conflict, and both commit. The result is a deleted customer with a live delivery, which is the failure ADR-0024 exists to prevent.

Applies to every cross-object guard, including `none(Service where unit == this and state != CANCELLED)` (`docs/DESIGN.md:140`).

**Resolution required:** the isolation level, and what the store does about reads the lock set does not cover.

**Resolved by ADR-0039.** The transition transaction runs at serialisable isolation, so guard reads outside the lock set are protected; serialisation failures retry then refuse with `stale`.

### D03
**The guarantee is false as written, and the override path is undeclared.**
`docs/DESIGN.md:229` states the guarantee absolutely: "no state change bypassed the guards." Against that:
- `docs/DESIGN.md:212` — imported state is "asserted through the override path".
- `docs/adr/0015-first-consumer-and-fresh-build-with-ported-data.md:56` — "none of that state passed through a guard."
- `docs/adr/0027-declarations-are-versioned-and-removals-require-a-mapping.md:14` — invariant violations may be "admitted with a recorded flag, by a person."

So the store can hold objects that failed their guards and objects that violate their invariants. Separately, the override is named in `DESIGN.md:198`, `:212`, `:231` and `docs/adr/0024:16` but declared nowhere: it appears in no model block, has no guards, no stated authority and no limit on which states it may assert. `docs/adr/0024:16` calls it "itself a transition with guards", but it must assert states the type's guards forbid, so its guards are not the type's.

It also collides with `docs/adr/0016-actions-are-self-transitions.md:18` ("Transitions are addressed by name, never by target state"), since the override and ADR-0027's migration mapping both address a target state.

**Resolution required:** declare the override as a first-class element, and qualify the guarantee.

**Resolved by ADR-0040.** The override is declared as an asserting transition: named, capability-gated, reason required, invariants admitted explicitly, and the guarantee in §13 is restated truthfully.

### D04
**The lock set cannot be computed when the spec says.**
`docs/DESIGN.md:166` locks "every object the outcome will write" before guards run; `docs/adr/0023:17` requires locks in id order. The cascade target set is a filtered iteration (`docs/adr/0019:22`), so it is discovered by reading, and `0023:14` does not lock what is read. Three rules cannot all hold.

Two further problems: a created object has no id to sort by, and `docs/adr/0018-every-object-carries-a-store-assigned-globally-unique-identifier.md:57` leaves time-ordering undecided, so deadlock freedom rests on an open storage choice. Sequence values are taken atomically inside the transaction (`docs/adr/0029-named-sequences-mint-business-identifiers.md:12`) but sequences are not objects and sit outside the id-ordered discipline.

**Resolved by ADR-0039.** The lock set is no longer computed in advance. Locks are taken as objects are reached; ADR-0023's id-ordering rule is withdrawn and deadlock is handled by retry.

### D05
**Availability both does and does not list only-via transitions.**
`docs/adr/0020-a-transition-may-be-reachable-only-via-named-parents.md:14` — an only-via transition "does not appear in any caller's availability list". `docs/adr/0037-the-read-surface.md:19` and `docs/DESIGN.md:208` — availability returns "every transition of the object's type". `docs/DESIGN.md:116` makes "not requestable" a verdict, implying such transitions do appear.

This decides whether an agent is shown `unit.sell`, which is the hazard ADR-0020 names at `0020:25`: "an agent will call whatever is listed."

**Resolved by ADR-0041.** ADR-0020 wins: only-via transitions are not listed; `not requestable` is returned when one is named explicitly.

### D06
**Idempotent replay is specified as both refuse and replay.**
`docs/adr/0014-delivery-is-at-least-once-with-idempotency-keys.md:27` — "ObjectFlow refuses a second attempt carrying a key it has already applied." `docs/DESIGN.md:165` — "If the idempotency key has been applied before, return the original result."

Different observable behaviour. `docs/adr/0022-time-is-a-guard-value-and-availability-is-queryable.md:15` depends on the replay reading ("so a repeated sweep is harmless"). ADR-0014 itself warns at `:54` against conflating request replay with transition deduplication.

**Resolved by ADR-0041.** Replay wins: an applied key returns the original result, marked as a replay. ADR-0014's wording corrected in place.

### D07
**The built-in Subscription cannot be operated under its own rules.**
Three defects in one place.
1. `docs/adr/0034-event-ordering-and-subscriptions-as-a-built-in-type.md:20` makes the cursor a controlled attribute and declares only one action, `acknowledge`. Under `docs/DESIGN.md:56` a controlled attribute is written only via transitions, so the cursor has no writer. Yet `docs/adr/0037:24` makes `pull` a read-surface operation, so a read would advance a controlled attribute.
2. `docs/adr/0034:20` advances the `lagging` and `dead-lettered` states "by the delivery worker", which is part of an ObjectFlow deployment (`docs/DESIGN.md:30`). `docs/adr/0012-objectflow-does-not-initiate-transitions.md:17` forbids any path by which an object moves without an external actor. Same problem for `Proposal.expired` (`docs/adr/0036-proposals-are-a-built-in-type-and-delegation-is-supplied.md:17`).
3. Every acknowledgement is an action, so it records an event, and the log is never pruned (`docs/adr/0033-current-state-is-stored-and-the-log-is-permanent-history.md:15`). Subscription acknowledgements become permanent history at delivery rate.

**Resolved by ADR-0043.** Progress is runtime state outside the object model; lag and death are derived, so nothing initiates and acknowledgements never enter the log.

### D08
**Proposals across declaration versions are undefined.**
`docs/adr/0036:16` re-evaluates guards at execution but never says under which declaration version. Consequences unhandled: a version that adds a required input makes the stored request unexecutable, and `0036:14` offers no terminal state for it, so it pends forever; `docs/adr/0027:15` says removing a transition affects no object, but it strands a proposal naming it; a migration can move the target out of the proposal's from-state.

**Resolved by ADR-0044.** Execution uses the current declaration; a new terminal state `invalidated` catches requests the declaration can no longer express.

### D09
**Free attributes have no write path.**
`docs/DESIGN.md:61`, `:96` and `docs/adr/0006-controlled-and-free-attributes.md:15` assert free attributes are written by any permitted actor and recorded. Nothing defines how.
- No operation exists. `docs/adr/0037:15-25` enumerates the whole API and contains no write; `docs/DESIGN.md:161-169` defines execution for transitions only.
- "Permitted" is undefined. `docs/adr/0025-the-actor-is-a-value-supplied-by-the-consumer.md:44` reduces permissions to guards over `actor.*`, and guards attach to transitions.
- No provenance class fits. `docs/adr/0033:14` fixes a closed set whose `observed` means "a transition produced it".
- The event shape assumes a transition: `changes_state` is undefined and the subscription filter keys on transition names (`docs/adr/0034:21`).

ADR-0006 is still Proposed and says at `:38` "Revisit before it becomes load-bearing." It is now load-bearing in ADR-0016, 0017, 0021, 0031, 0033, 0034 and 0035.

**Resolved by ADR-0042.** The free class is removed. Every attribute is controlled, and editing is a declared action, which costs one line and buys a guard, an actor and an event.

### D10
**Two different invariant-enforcement specifications.**
`docs/adr/0009-invariants-declared-at-type-level.md:12` is static: "The runtime determines which transitions could violate them and enforces there." `docs/DESIGN.md:168` is dynamic: "Check every invariant the written objects could violate." Different algorithms, different cost, different coverage. Neither is marked normative, and `0009:27` concedes the static analysis is "a real piece of machinery" without specifying it.
**Resolved by ADR-0045.** Dynamic enforcement is normative; the static analysis becomes a publish-time report; invariants may traverse only declared inverses.

---

## Severity 2: cannot be expressed, or has no algorithm


### D11
**Cascaded transitions cannot take inputs.** Used in every case study (`walkthrough:135`, `:191`, `:198`; `crm:46-48`; `orders:16`). Neither `docs/DESIGN.md:108` nor `docs/adr/0019:14` permits it, and ADR-0019's only example passes none.

**Resolved by ADR-0046.** Resolved by the outcome grammar.

### D12
**An outcome cannot name an object it creates.** `docs/adr/0019:15` shows `create WarrantyContract(...)` with no binding. This makes `docs/adr/0028-supersession-an-object-may-end-by-naming-a-successor.md` self-contradictory: `:1` takes the successor as an input object id, `:2` permits the transition to cascade its creation. Both cannot hold for move and convert, which is supersession's headline use. It also blocks split (see D29).

**Resolved by ADR-0046.** Creations may be bound to a name, which also resolves ADR-0028's internal contradiction.

### D13
**`this_event` is undefined and chronologically impossible.** Used once, at `docs/design/case-study-approvals-and-bookings.md:40`, and defined nowhere. Every guard in ADR-0035 keys on the approval carrying it. Events are written at `docs/DESIGN.md:169` step 7, after the outcome that would read it.

**Resolved by ADR-0046.** An event's identity is allocated before its outcome runs, so `this_event` is well defined.

### D14
**Repeat-N creation is not expressible.** `docs/design/first-consumer-walkthrough.md:187` raises a procurement order "cascading `create Unit(...)` ×N". `docs/adr/0019:22` permits iterating a relationship only, and `:46` forbids iterating a query over a type. An integer input has nothing to iterate.

**Resolved by ADR-0046.** Resolved by the outcome grammar.

### D15
**Map-typed inputs and dynamic writes are not expressible.** `docs/design/case-study-crm.md:45` writes `<each attribute in values> := inputs.values.<attribute>`. `docs/DESIGN.md:96` gives a closed attribute-type list with no map, and `:108` fixes outcome writes as static `attribute := expression`. The merge is that study's centrepiece.

**Resolved by ADR-0046.** Refused by decision: a transition writes the attributes it names; the merge declares its fields.

### D16
**`sum` over a type is required but not granted.** `docs/adr/0032-expression-language-version-2-adds-arithmetic.md:18` and `docs/DESIGN.md:141` grant `sum`/`min`/`max` over a relationship. `docs/adr/0032:37` states as its own consequence that available-to-promise needs "a type-scan sum over inbound units".

**Resolved by ADR-0047.** Resolved by the expression semantics.

### D17
**Grouped aggregation is used but undefined.** `docs/design/case-study-orders.md:24` declares the invariant `sum(shipments.qty for a line) <= line.qty`. No `for a <group>` construct exists in ADR-0021 or ADR-0032.

**Resolved by ADR-0047.** Refused by decision: grouping belongs to the read surface; declare a relationship aggregate on the other end.

### D18
**There is no event-reference attribute type.** `docs/adr/0035-approval-is-a-guard-over-recorded-approval-parts.md:12` requires an Approval to carry "the event that recorded it", and `docs/DESIGN.md:143` reads `approval.event`. The closed list at `docs/DESIGN.md:96` has no event reference, and `docs/DESIGN.md:204` makes only Subscription and Proposal built in, so Approval must be consumer-declared. It cannot be.

**Resolved by ADR-0046.** Resolved by the outcome grammar.

### D19
**Division by zero yields a verdict, not a value.** `docs/adr/0032:16` — "division by zero is a guard failure, never a value." Expression evaluation is therefore not compositional: the rule is undefined inside `none(...)`, inside an implication's antecedent, and inside a derived attribute the read surface returns.

**Resolved by ADR-0047.** Resolved by the expression semantics.

### D20
**Null semantics are unstated.** `docs/adr/0021-derived-attributes-and-the-expression-language.md:19` has a null test and `docs/DESIGN.md:144` compares against null, but nothing says whether comparison with null is three-valued. `docs/adr/0031-erasure-redacts-declared-personal-attributes-across-history.md:17` makes the redaction marker read as null. Under a two-valued reading, erasing a person makes `actor.id != requested_by.id` and `none(approvals where approver == actor.id)` true (`docs/design/case-study-approvals-and-bookings.md:17`), granting the erased person self-approval and repeat-approval. `docs/design/edge-cases.md:31` claims "Erasure never silently satisfies a guard", which is false for exclusionary guards.

**Resolved by ADR-0047.** Three-valued logic; a guard evaluating to unknown fails, which closes the erasure/separation-of-duties hole.

### D21
**Derived attributes are not required to be acyclic.** `docs/adr/0019:23` and `docs/DESIGN.md:171` require the cascade graph to be acyclic. `docs/adr/0021:12` imposes nothing, so `a := b + 1; b := a + 1` is a legal declaration and non-terminating.

**Resolved by ADR-0047.** Resolved by the expression semantics.

### D22
**Expression scoping and name resolution are unstated.** `docs/adr/0035:14` defines `changed_since` over "the named attributes of `this`", `docs/DESIGN.md:143` qualifies the element (`approval.event`), and `docs/design/case-study-approvals-and-bookings.md:37`,`:42` use a bare `event` inside `none(approvals where ...)` while `relevant` is declared on the parent. Whether `this` rebinds inside a predicate is never stated, and the two readings give opposite results.

**Resolved by ADR-0047.** Resolved by the expression semantics.

### D23
**Parameter-schema derivation has no algorithm.** `docs/adr/0005-guards-evaluate-over-state-plus-inputs.md:23` asserts a transition's parameter list is derived from its guards, and `docs/adr/0037:19` returns it. Deriving input constraints from an arbitrary boolean guard such as `inputs.qty <= on_hand - reserved` is abduction, not extraction. ADR-0010's headline claim that tool schemas and validation cannot drift rests on this. Related inconsistency: `docs/DESIGN.md:76` says a transition declares `inputs` while `:116` says the schema is derived, and under the derived reading an input used only in an outcome write is invisible to callers.

**Resolved by ADR-0047.** Inputs are declared, not derived; ADR-0005's derived-schema claim is withdrawn and anti-drift is preserved by publish-time checks.

### D24
**Remedy-class assignment has no rule.** `docs/DESIGN.md:120-124` defines five classes. `docs/adr/0022:12` implies inference from expression shape, but `end_date <= now` is `temporal` when stored and `self-serviceable` when supplied, and a conjunction of clauses with different classes has no stated rule. Whether the class is declared per guard or inferred is never said.

**Resolved by ADR-0047.** Resolved by the expression semantics.

### D25
**The availability query has unbounded cost.** `docs/adr/0037:20` returns objects for which a transition is available. Guards may contain type scans, aggregates and `changed_since`, so cost is O(candidates × unbounded). Only *deferred* external evaluators are excluded (`0037:20`, `0022:14`), so an eager one (`docs/adr/0008-guard-escape-hatch-is-a-named-external-evaluator.md:14`) means a third-party round trip per object. Visibility is an arbitrary actor predicate and cannot generally be indexed. Cursor pagination over a computed predicate needs a stable total order that is not specified. `docs/adr/0037:51` calls the operation cheap.

**Resolved by ADR-0048.** A transition is sweepable or `available` refuses it; publishing reports which; external evaluators are never called in a sweep.

### D26
**`changed_since` has no index story.** `docs/adr/0035:14` reads the log. Every indexing statement in the record is about the object row (`docs/adr/0033:12`, `docs/adr/0037:27`). Answering "which event last wrote attribute X of object O" requires per-attribute writes to be queryable in the log, which the storage schema does not yet exist to say.
**Resolved by ADR-0048.** A per-attribute last-written index, maintained in the writing transaction, makes `changed_since` a constant-time comparison.

---

## Severity 3: contradictions and scope errors


### D27
**The spec's definition of an action is the option ADR-0016 rejected.** `docs/DESIGN.md:106` and `:242` say an action "writes controlled attributes without changing lifecycle state", which is the shape of ADR-0016's rejected option B (`docs/adr/0016:45`, "an outcome restricted to attribute writes"). ADR-0035 requires actions to create Approvals (`0035:12`) and the CRM merge requires an action to cascade (`crm:47`).

**Resolved by ADR-0041.** ADR-0016 wins: an action's outcome is unrestricted. DESIGN.md §5.4 and the terminology entry corrected.

### D28
**Files are both never touched and deleted.** `docs/DESIGN.md:96` — "ObjectFlow never touches the bytes"; `:200` — erasure "deletes referenced file content"; `docs/adr/0031:14` the same; `docs/adr/0017-file-attachments-are-content-addressed-references.md:20` gives the backend interface as "put, get-URL, exists, delete". Also, an Accepted ADR (0031) depends on a Proposed one (0017), and `docs/DESIGN.md:212` states file porting as settled while `docs/adr/0015:74` leaves it open.

**Resolved by ADR-0041.** Erasure wins: ObjectFlow never reads, streams or serves bytes, and deletes them only during erasure.

### D29
**Splitting is both uncovered and expressible.** Recorded as not covered at `docs/design/edge-cases.md:14`, `:22` and `docs/DESIGN.md:233`; asserted as expressible at `docs/design/first-consumer-walkthrough.md:201`. It appeared in three of five case studies, it is the one-to-many mirror of supersession, and it needs exactly D12 plus a declared write path for a composition part's owner.

**Resolved by ADR-0046.** Part re-parenting makes split expressible; the edge-case entries are updated.

### D30
**Derived attributes cannot be queried.** `docs/adr/0037:17` restricts query filters to indexed attributes, state and category; `docs/adr/0021:12` makes derived attributes never stored; `now`-dependent ones can never be indexed because the value changes with no write. ADR-0022's consequences say the automation layer polls such predicates "through the ordinary read surface". Overdue and low-stock alerts therefore have no path. The same unsupported claim appears at `case-study-tickets.md:40` and `case-study-approvals-and-bookings.md:25`.

**Resolved by ADR-0048.** Time-dependent derived attributes are queried by filtering the stored operand; static ones over indexed attributes are themselves indexable.

### D31
**Constraint compilation is mis-cited and backend-dependent.** `docs/DESIGN.md:130` and `docs/adr/0001-store-owns-persistence.md:34` attribute a three-shape list to ADR-0023, which names only "uniqueness, a partial unique index" (`0023:14`). "Uniqueness per external source" comes from `docs/adr/0037:29`; "interval exclusion per key" appears only in `case-study-approvals-and-bookings.md:70`, which itself mis-cites ADR-0023. SQLite, a stated target (`docs/adr/0001:16`), has no exclusion constraint, so the same declaration gives different guarantees per backend with no caveat. `docs/adr/0002-requiredness-attaches-to-transitions.md:35` still asserts unannotated that "the database is not a safety net".

**Resolved by ADR-0041.** Serialisable isolation (ADR-0039) makes correctness backend-independent; compilation is an optimisation, reported at publish.

### D32
**External evaluators have no slot in the execution sequence.** `docs/DESIGN.md:161-169` never mentions them. A deferred guard is "checked only at execution" (`docs/adr/0008:14`), which places a third-party network call inside the write transaction while holding row locks, the cost ADR-0014 rejected in-process handlers for (`0014:45`).

**Resolved by ADR-0049.** Evaluators are consulted before the transaction opens; the verdict carries an as-of time and an optional freshness bound.

### D33
**Quantity and serial tracking are incompatible.** `docs/design/edge-cases.md:17` defers quantity-tracked consumables to iteration 4; iteration 4 modelled quantity as counters on a Product (`orders:14`, `:20`) and never met a serialised unit. `docs/DESIGN.md:44` names SparePart among the types the model must carry and `walkthrough:9` serialises it. Nothing says how a delivery slot binds to a quantity, or how `reserve` means two things per tracking mode.

**Resolved by ADR-0050.** A type declares serial or quantity tracking, and a slot declares its fill form, so one kit may carry both.

### D34
**Three Proposed ADRs are load-bearing.** ADR-0006, ADR-0008 and ADR-0017 are Proposed. `docs/DESIGN.md` states their content in the model block, the language table and the import path, marked "proposed" only in §5.2 and §5.5 prose. `docs/adr/0037:49` and `TODO.md:48` claim no open model questions remain while `TODO.md:105-108` still lists confirming all three.

**Resolved.** ADR-0006 is superseded by ADR-0042 rather than confirmed, and the author confirmed ADR-0008 and ADR-0017 on 2026-09-08. No ADR is now Proposed while being depended on. ADR-0008 is depended on by ADR-0021, ADR-0032, ADR-0022, ADR-0037, ADR-0048 and ADR-0049; ADR-0017 by ADR-0031, ADR-0051 and the import path. The claim in ADR-0037 and TODO.md that no open model questions remain is now true.

### D35
**Erasure has no taint rule and may collide with uniqueness.** Nothing forbids `display_name := contact.email` where the source is personal and the target is not; erasure then misses the copy, in the row and in the event that wrote it. Separately, `docs/adr/0031:17` defines the redaction marker only at expression level, while `docs/adr/0037:29` makes external-identifier uniqueness an automatic invariant compiled to a constraint. Erasing two records whose personal attribute is also an external identifier writes the marker twice, and a sentinel would make a legally mandated operation impossible.

**Resolved by ADR-0051.** Personal values are tainted and the taint is checked at publish; the redaction marker is absence, so uniqueness constraints do not collide.

### D36
**`self-serviceable` is misused for the fan-out cap.** `docs/design/edge-cases.md:39` refuses an oversized cascade with `self-serviceable`, defined at `docs/DESIGN.md:120` as "Satisfiable by a transition argument". A fan-out cap is satisfiable by no argument, and for order placement "split the request" means creating two orders, a different business fact.
**Resolved by ADR-0041.** A new `over-limit` verdict replaces the misuse of `self-serviceable`.

---

## Cosmetic

- **C01** `docs/adr/0013-events-are-recorded-to-a-durable-log-in-the-transition-transaction.md:34` diagram still reads "consumer holds a cursor", which ADR-0034 explicitly rejected at `0034:35`. **Resolved: diagram corrected.**
- **C02** `docs/DESIGN.md:83` lays out `actions` as a sibling of `transitions`, the visual shape of ADR-0016's rejected option B, though the text is correct. **Resolved: `actions` is now indented under `transitions` in the model block, so the layout says what the text says.**
- **C03** `docs/adr/0011-project-name-objectkeeper.md:42` attributes "gates rather than propels" to ADR-0004; it is ADR-0012's decision. **Resolved: citation corrected to ADR-0012.**
- **C04** `docs/adr/0004-composite-state-is-gated-not-derived.md:26` says a cascade-close "proposes" terminal transitions; since ADR-0036 "propose" is a reserved concept. **Resolved: reworded to "cascades".**
- **C05** The iteration-4 clarifications (outcomes may iterate an input's relationships; declared indexes; the fan-out cap) and the request `context` field live only in DESIGN.md and TODO.md with no ADR, against the convention that decisions live in ADRs. **Resolved: each has a home — iterating an input's relationship is ADR-0046, declared indexes are ADR-0048, the fan-out cap is ADR-0041 and now ADR-0071, and the request `context` field is ADR-0033.**


---

## Found by re-expressing the case studies

These five were found by writing the case studies' declarations in the grammar of ADR-0046 and ADR-0047, rather than by inspection. Each blocked a declaration a study needs.

### D37
**Iteration cannot take a collection-valued expression.** ADR-0046 allowed `for <name> in <relationship>` and `for <name> in 1..<expr>`. Splitting a delivery iterates a set-valued input naming the slots to move, and the CRM merge iterates a relationship of an input. Neither is a relationship of `this`, so neither was expressible.

**Resolved by ADR-0052.** The iteration source is any expression yielding a collection.

### D38
**A creation does not name which creation transition it uses.** `create Unit(...)` is ambiguous for the first consumer's unit type, which is born `REQUESTED` when procured, `INTAKE` when added by hand and `AVAILABLE` as opening stock. Creation is a transition, so the creation form has to name one.

**Resolved by ADR-0052.** `create <Type>.<transition>(...)`, with the bare form legal only where the type has one creation transition.

### D39
**A write from an unsupplied optional input clears the field.** `email := inputs.email` where the input is optional and absent writes absence under three-valued semantics, silently emptying the attribute. Every partial update has this shape, including the merge of the CRM study and the edit actions ADR-0042 requires of every type.

**Resolved by ADR-0052.** Such a write is skipped, which is a rule about optionality rather than a branch.

### D40
**`this` is not stated to be available in a creation outcome.** ADR-0046 allocated an event's identity before its outcome runs, so `this_event` works, but said nothing about the object. Without the same rule, an order cannot create its own lines and no creation can pass itself to a cascade.

**Resolved by ADR-0052.** The new object's id is allocated before its creation outcome runs.

### D41
**Type-scan invariants have no affected-set rule.** ADR-0045 restricted invariants to relationships with declared inverses so the affected set is computable by reverse traversal. The booking overlap invariant scans a type and traverses no relationship, so the restriction does not reach it, and reversing an arbitrary scan predicate is not generally possible.

**Resolved by ADR-0052.** A type-scan invariant must be symmetric, which the recognised shapes are and which makes the reverse the same predicate.

---

## Found by the coherence review

### D42
**Three-valued logic left no way to test for absence.** ADR-0047 made comparison with an absent value yield unknown, which was right and closed a real hole. It also broke every null test: `reason != null` in ADR-0021, and `s.unit != null`, `s.warranty_product != null` and `inputs.fix_version != null` in the re-expressed case studies, are all unknown whether or not the value is present, so any guard containing one fails permanently. ADR-0047's own rejected alternatives name the problem and leave no replacement.

**Resolved by ADR-0053.** `is null` and `is not null` are definite predicates; comparing against a `null` literal is a publish error.

*The first fix was incomplete, and instructively so. It swept fenced declaration blocks and corrected four lines; a coherence review then found nine more in guard tables and prose, plus four in the ADRs themselves. Scoping a fix to one syntactic form is how the same defect survives a repair — see `LESSONS.md`.*

### D43
**ADR-0038 never says when the parent's own outcome applies.** It sequenced the cascades against each other and left the parent's state change and attribute writes unplaced, which decides whether a cascade reads the parent before or after its transition. ADR-0020's rejected alternative also rested on the answer.

**Resolved by ADR-0054.** The parent's outcome applies in full before the first cascade's guards, and ADR-0020's rationale is restated on the argument that survives.

### D44
**`check` both simulates the real verdict and skips evaluators.** ADR-0038 said `check` returns the verdict a real request would receive; ADR-0049 said it calls no external evaluator. For any transition with an external guard both cannot hold.

**Resolved by ADR-0054.** `check` returns an explicitly partial verdict naming the guards it did not evaluate, and ADR-0037's claim that it is cheap is withdrawn.

### D45
**A type without a declared assertion cannot be imported or migrated.** ADR-0040 rule 1 says a type with no asserting transition cannot be overridden at all; rule 7 makes import and migration bulk assertion. Together a type author could make their type unimportable by omission, discovered at cutover.

**Resolved by ADR-0054.** Import and migration use a built-in assertion gated on a deployment capability, distinct from the declared one that governs repair.

### D46
**An admitted invariant violation freezes the object.** ADR-0027 and ADR-0040 both admit violations; neither says what the next ordinary transition does, and ADR-0045 checks every invariant the written objects could violate, so the next transition would refuse. Admission would let data in and then trap it.

**Resolved by ADR-0054.** An admission names an object and an invariant, suppresses that check for that object, and is discharged automatically when the invariant holds again.

### D47
**Superseded rules restated as current across the record.** The repair annotated the ADRs it changed and rewrote the fenced declaration blocks, and left the same superseded rules standing in guard tables, mapping tables, prose, "what held without change" sections and the specification's own model block and glossary. Instances included the all-guards-first rule and the pre-computed lock set presented as current in the walkthrough, the free-attribute class in a mapping table, the three-state subscription lifecycle, and the pre-repair Mediated property in the README.

**Resolved by the coherence pass of 2026-09-08**, which rewrote DESIGN.md from scratch rather than patching it further, revisited every table and prose section in the five case studies, and corrected twenty statements across the ADR set. The lesson is recorded in `LESSONS.md`.

---

## Found by writing the declaration syntax

Both were invisible while the model was described in prose, and became obvious the moment someone tried to write a real type in it.

### D48
**Single-object invariants are rejected by the model.** DESIGN.md §5.6 admitted exactly two forms, traversal and type scan, each with a rule that makes the affected set computable, and said publishing rejects anything else. The commonest invariant of all reads only the object's own attributes — "a unit in `RESERVED` has exactly one binding" — and is neither. It was overlooked precisely because it needs no rule: the affected set is the object just written.

**Resolved by ADR-0055.** A third, local form, which publishing classifies and reports like the others.

### D49
**A set-valued attribute can only be replaced wholly.** The outcome grammar had one write step, `attribute := expression`, and the expression language has no set operators by design. So attaching an intake photo, adding a watcher or adding a typed link cannot be written. Replacing the whole set makes a concurrent second attachment silently discard the first, which is the lost update the design's concurrency work exists to prevent.

**Resolved by ADR-0055.** `add` and `remove` outcome steps, read-modify-write like any other write, with no set algebra added to the expression language.

---

## Found by writing the declaration syntax, rounds 2 to 5

### D50
**Runtime-maintained inverses were a second write path.** Iteration 3 of the syntax had the runtime write both ends of a declared relationship. The far object's event carried no transition name, so no subscription could filter it, `changes_state` was undefined for it, and it stamped the far object's last-written index, so binding a unit invalidated every approval on the delivery. Only one end is now stored; the inverse is a derived view.

**Resolved by ADR-0056.**

### D51
**`supersede` was missing from the outcome grammar.** DESIGN.md §5.4 listed the outcome steps without it, while §8 required supersession and ADR-0028 defined it as an outcome operation.

**Resolved by ADR-0056.**

### D52
**A composition's delete cascade had no declaration site.** "Parts cascade" was asserted in the model and declared nowhere, so the cascade named no transition, carried no bound, and was invisible to the acyclicity check.

**Resolved by ADR-0056.**

### D53
**Versions did not propagate from a machine to its binders.** An object records its type's version, but a type's behaviour depends on the machine, enums, sequences, evaluators and base types it uses. A recorded version that did not move when those moved identified nothing.

**Resolved by ADR-0056.**

### D54
**A machine could not state what it requires of a binding type.** Transitions live in a machine; the attributes, references and invariants they read live on the type. With two types binding one machine, nothing said what the second must provide, and checks over a machine body were undecidable.

**Resolved by ADR-0056.**

### D55
**A deletion guard had to hand-enumerate every referencing type.** In other modules, forever, which is the cascade failure the deletion rule exists to prevent reintroduced as a maintenance burden. `referrers` replaces it and reaches references with no declared inverse, which previously escaped the guard entirely.

**Resolved by ADR-0056.**

### D56
**Erasure could not run on a deleted object.** A deleted object admits no further transitions, and erasure requests arrive precisely for closed accounts and retired units. Erasure is now the one carve-out.

**Resolved by ADR-0056.**

### D57
**The conditional `? :` collided with `?` as optionality.** Two meanings for one symbol in a language whose lexical section exists to prevent them.

**Resolved by ADR-0056.**

### D58
**Implication `→` collided with the to-state arrow in ASCII.** And cannot be typed. `implies` replaces it.

**Resolved by ADR-0056.**

### D59
**Remedy class names contain hyphens, which lex as subtraction.** `because unreachable-from-here` lexed as three identifiers and two subtractions. Renamed to single tokens and swept across seventeen sites.

**Resolved by ADR-0056.**

### D60
**An approval could not be invalidated by an edit to a part.** `changed_since` read attributes of `this` only, and ADR-0056 removed the runtime-maintained inverse that used to stamp a whole when a part changed. So editing a purchase order's line left the order untouched and its approvals standing, and the only workaround was a timestamp attribute, an action to touch it, and a cascade from every line-editing transition — the per-transition duplication ADR-0035 exists to remove, in its own headline guard.

**Resolved by ADR-0057.** `changed_since` accepts a part relationship name, answered from an index over the log rather than a write.

### D61
**A part is orphaned by any terminal transition its cascade does not name.** ADR-0056 gave a composition a cascade trigger, and a whole with two terminal transitions names one. Its parts survive the other, alive under a closed whole, which is what "lifetime bounded by the whole" forbids.

**Resolved by ADR-0058.** Every terminal transition must dispose of the parts or the part must be explicitly marked as surviving.

### D62
**Re-parenting escapes the source whole's invariants.** Writing a part's owner is what makes splitting expressible, and after the write the part points only at the destination, so reverse traversal never re-checks the source. An invariant such as "a shipment has at least one line" could be broken by moving the last line away.

**Resolved by ADR-0058.** A re-parent is treated as writing both wholes for the purposes of invariants and the part-event index, though neither whole's guards run.

## Found by the iteration-10 review of the declaration syntax

Two independent reviews on 2026-09-08, both returning a blocking verdict. One wrote a clinical-trial model in the syntax as a first-time user; the other audited every check in §10 for decidability against the grammar in §1–9. Line citations are `docs/design/declaration-syntax.md` at iteration 10.

The dominant finding is a recurrence of the defect fixed the same day as D48: **a term that exists only in the check list**. Eleven of them, listed under D95. `docs/LESSONS.md` records the pattern; it did not prevent the repeat because the earlier fix was scoped to the one term found rather than to the class.

### D63
**`accepts` is documented in two mutually exclusive positions.** `:426` places it in the transition body, in a stated clause order. All seven examples place it in the head, before the `{`, where `:407` says only markings go. Two of them (`:144`, `:264`) additionally put the head `accepts` before a body `input`, reversing the stated order. An implementer must reject either the rule or every example.

**Resolved by ADR-0060 decision 2.** `accepts` and `only via` are the transition head; inputs, guards and outcomes are the body.

### D64
**The line-continuation rule does not admit a trailing comma.** `:619` continues a line only when it "ends in an operator or an open bracket". Five sites end on a comma and continue: `:34`, `:152`, `:198`, `:268`. Read literally, `do delete ACTIVE -> DELETED only via Delivery.cancel,` is a complete declaration.

**Resolved by ADR-0060 decision 1.** A clause continues when the next line is indented more deeply.

### D65
**Seven continuation lines begin with an operator after a line that ends in an identifier.** `:62`, `:73`, `:239`, `:240`, `:279`, `:334`, `:530`. `derive leasable = state == DEVELOPMENT` / `and none(…)` parses as two clauses under the stated rule, the second beginning with a reserved word, which `:623` forbids and check 21 flags. The examples need a look-ahead rule the document does not state.

**Resolved by ADR-0060 decision 1.** The same rule; indentation is what the examples were already doing.

### D66
**Braces mean three things and the cascade group is written two ways.** `:190` writes the cascade group inside `{ … }` as metasyntactic repetition; the example at `:201` writes the same construct with no braces. `:629` claims a collection literal and a block "never occupy the same position", which is false for `assert <name> -> { S } { … }` and `act <name> at { A } { … }`, where they are adjacent. The meta-notation itself is never introduced.

**Resolved.** §9.3 gives the rule for adjacent groups: the first is the collection, the second the body, and a body is always written. §9.4 introduces the meta-notation. The cascade grammar now matches the example.

### D67
**A bare state literal is indistinguishable from an attribute of the same name.** `:605` gives `<Type>.<STATE>` for another type's states and nothing for the bare case, while no casing convention is mandated. A type with `states ACTIVE` and `attr ACTIVE bool` makes `require g: ACTIVE` ambiguous. The same holds for a bare category name against an attribute named `closed`. The partial checker resolves it with an undocumented upper-case regex, which is the invention the document forces.

**Resolved.** §9.2 gives a resolution order, and check 33 rejects a state name colliding with a member name, so no declaration reaches the ambiguous case.

### D68
**A state may legally be named `any`, which collides with the wildcard.** `:623` permits any reserved word as a state name. `states any category live` plus `act poke at any` has two readings, and checks 15, 19 and 40 give different answers. The same shape applies to a category named `terminal`.

**Resolved.** §9.2 forbids `any`, `terminal` and `superseding` as state, category or transition names — the three genuine collisions, rather than a blanket reservation.

### D69
**Operator associativity is never stated.** `:619` gives precedence only. `closes_at - grace - opened_at` types left-associatively and fails right-associatively, so check 24's verdict on a legal guard rests on a rule the document does not carry.

**Resolved.** §8.3 states left associativity, `implies` right, and comparison non-chaining.

### D70
**Header clause order is contradicted by adjacent examples.** `:551` writes `type Bug version 1 abstract`; `:552` writes `type BugInPlatform extends Bug version 1`. Whether `abstract` precedes the version, whether `extends` follows it, and whether marking order on `ref` and `state` is free are all unstated.

**Resolved.** §2 fixes the header as `type <Name> [extends <Base>] version <n> [abstract]` and makes marking order free elsewhere.

### D71
**The compilation unit is undefined.** `:28` calls a file a module and `:32` imports across modules. Eight checks need types from other modules. Whether publishing takes a module or a whole-model closure, and whether the capability and category vocabularies are module-scoped or global, is stated nowhere.

**Resolved by ADR-0060 decision 12.** Publishing takes a module and the closure of its `use` imports; capabilities and categories are one vocabulary across it.

### D72
**There is no syntax for an enum member literal.** `:605` gives the rule for a state literal and explains why a bare name is ambiguous; it gives no analogous rule for enums, and no example ever reads an enum-typed attribute. `severity == AESeverity.SEVERE` cannot be written from the document. Check 19 nonetheless verifies "enum member" references. This is the second-most-common guard shape after a capability test.

**Resolved by ADR-0060 decision 10.** An enum member is `<Enum>.<MEMBER>`.

### D73
**`.state` and `.category` are read in five guards and granted by no member rule.** `:605` gives a reference "`.id` and its declared members", and `state` is declared on no type. Yet `l.engagement.state` (`:73`), `r.state.category` (`:251`), `inputs.slot.state` (`:339`) and bare `state` (`:72`) all depend on it. `.category` yields a value whose type §8 does not list, so `r.state.category != closed` cannot be typed under `:611`.

**Resolved by ADR-0060 decisions 9 and 10.** §8.1 gives every object `.state`, of type `state`, carrying `.category` of type `category`.

### D74
**Three-valued evaluation is absent from §8.** The section claims the checker types every expression and never mentions absence, unknown, or that an unknown guard fails. A first-time reader wrote `derive serious = severity == SEVERE or ae_outcome == FATAL` where `ae_outcome` is absent early in the lifecycle, making a later `not serious` guard permanently unsatisfiable. No check catches it, and the rule exists only in `docs/DESIGN.md` §5.7 and one incidental clause at `:441`.

**Resolved by ADR-0060 decision 4.** §8.2 states absence, unknown propagation, the three exceptions, and the asymmetry that guards fail and invariants hold. The publish report names guards that can be unknown through an optional they never test.

### D75
**Duration units, currencies and decimal precision are given by example only.** `:619` shows `30 min`, `2 h`, `14 days` with no closed unit set, no singular/plural rule and no seconds or weeks. `money(ccy)` names no currency set. `:609` gives a scale rule for `+`/`-` on decimals and no precision rule.

**Resolved.** §8.3 closes the duration units at `s min h days weeks`, requires ISO 4217 currencies, and gives the decimal precision rule.

### D76
**`this.id` and `identity` arguments to an evaluator are unstated.** `:605` grants `.id` to every reference; `this` is not obviously a reference. `:497` passes a `string` to an evaluator, and whether `identity` is a legal argument type is not said. Passing an object to an external system is the ordinary case.

**Resolved.** §8.1 gives `this.id` and makes `identity` an ordinary scalar an evaluator may take.

### D77
**`referrers` has a heterogeneous element type on which `.state` is read.** `:534` defines it as every object holding a live reference, across types, and the guard at `:529` reads `r.state.category`. The element type is unstated, so check 24 cannot type the document's own deletion guard.

**Resolved.** §8.1 gives a `referrers` element `.id` and `.state` and nothing else, which types the deletion guard and no more. Filtering by type was open question 2, answered by ADR-0072 §1: an element gains a comparable `.type`.

### D78
**`counter` has no marking slot in the grammar and no stated relation to `attr`.** `:163` is bare `counter <name>`; the example at `:579` writes `counter on_hand indexed`. Whether a counter is an "attribute" for the purposes of checks 7, 8, 10, 17, 19 and 33 is never said, and one reading makes check 17 fire on the document's own `set reserved := reserved + inputs.qty` at `:590`. The partial checker special-cases counters, which is evidence the ambiguity is real.

**Resolved by ADR-0060 decision 8.** A counter is an attribute of type `int` and takes markings.

### D79
**`owner` has no marking slot, and nothing says whether the state and stored reference ends are indexed.** A type-scan invariant over a composed type reads its `owner`, and check 7 fails a type-scan invariant reading an unindexed attribute. There is no syntax to index an `owner`, so the invariant cannot be written and cannot be fixed.

**Resolved by ADR-0060 decision 9.** `.state` and stored relationship ends are always available to a filter and are never marked.

### D80
**A part declared in an abstract base cannot declare its cascades.** `:414` blesses an abstract `owner` as the way one part type serves two wholes, and §4.1 points users there. The base has no transitions, so a `cascade on` clause in it can name nothing, and nothing says a subtype may supply the clauses. Check 11 also fires wrongly on this shape, since `only via` then names a subtype rather than "its whole".

**Resolved by ADR-0060 decision 7.** A part in an abstract base carries no cascade clauses; each subtype supplies its own with the top-level `cascade <part> on …` form, and check 11 resolves the whole to each concrete declarer.

### D81
**`survives` is all-or-nothing where the need is per-transition.** A part may have to outlive one terminal transition and be disposed of by another: an adverse event follows a withdrawn trial subject but must be closed before the record is archived. `:189` and `:273` offer only the whole-part choice, so the constraint moves into a guard and the failure changes from an automatic cascade to a blocked transition someone must chase.

**Resolved by ADR-0060 decision 7.** `survives on { … }` names the terminal transitions a part outlives; the rest must still be covered.

### D82
**A cascade clause is repeated once per terminal transition.** Four identical lines per part in the document's own Delivery, and a reviewer's model reached sixteen. The repetition is mechanical and invites the omission check 37 exists to catch.

**Resolved by ADR-0060 decision 7.** `cascade on { a, b } to T.x limit n` takes a set of triggers.

### D83
**`terminal` and `closed` pull in opposite directions with no warning.** Check 40 forbids an `act` at a terminal state, so any object that must still accept recorded activity after it closes cannot mark its closing state terminal. A reviewer discovered this only after writing the lifecycle and had to insert an extra state and transition and re-issue every cascade clause.

**Resolved.** §4.2 states that `terminal` is not `closed`, and that an object still accepting recorded activity belongs in a closed non-terminal state.

### D84
**No personal attribute can be required, and no invariant can assert one is present.** `:181` forbids a required `personal` attribute because erasure writes absence. The consequence is that a consent signature and a subject's initials are both optionally absent in a model where they are legally mandatory, and the natural repair, an invariant asserting presence, would then be violated by erasure. Whether invariants are suspended during erasure is not stated.

**Resolved by ADR-0060 decision 5.** An erasure admits every invariant reading what it erased, and records the admission.

### D85
**`may admit` cannot name the invariant an assertion actually breaches.** Check 27 restricts admission to invariants the binding type declares. The invariant at risk is typically on the related type: asserting a subject back into an enrolled state breaches the site's enrolment cap. There is no admission path, so the assertion is simply blocked.

**Resolved by ADR-0060 decision 6.** `may admit <Type>.<invariant>` reaches invariants on types reachable by a declared inverse.

### D86
**`accepts` plus `default` silently resets a value on a non-creation transition.** `:183` expands a default into a creation only; `:441` says without restriction that an unsupplied accepted attribute takes the default. Under the second, a partial edit writes the default over a value someone set. No check covers it.

**Resolved by ADR-0060 decision 3.** A `default` applies at creation only.

### D87
**`visible when` has no typing, traversal or indexing rules.** `:550` shows one example, `:605` lists `actor.principal` with no type, `:182` says visibility consumes indexes, and check 7 does not cover visibility. Whether a predicate may traverse a relationship is unstated, so scoping a reader to their own site cannot be written with confidence.

**Resolved.** §6.7 types the predicate, allows one step of traversal over stored ends, requires indexed reads, and forbids evaluators, unindexed derivations and set-valued traversal. Check 7 now covers visibility.

### D88
**`sweepable` is reported by the publish report and defined nowhere.** `:681`. The word appears once in the document. The operational question behind it, finding the objects whose time-gated transition is now due, has no answer: `now` is forbidden in an invariant, a derive reading a clock cannot be indexed, and the store never initiates.

**Resolved.** The report line names **time-gated** transitions, meaning every guard that can currently fail is `temporal`, which is the list a consumer polls.

### D89
**The identifier rule contradicts itself on scope.** `:178` mints an identifier "at creation before the outcome runs" and permits a scope naming "only a reference the creation writes". The creation writes that reference in the outcome, which by the first clause has not run. The document's own `Robot.serial scoped by model` has this shape.

**Resolved.** §3.1 states that the mint happens after the creation's writes to the scoping reference and before every other outcome step.

### D90
**Mandatory `limit` produces invented numbers and an unactionable report.** A reviewer's model reached a reported worst-case fan-out around thirty-three thousand from limits they acknowledged inventing. Open question 4 already asks whether mandatory `limit` is worth its friction; this is the first evidence.

**Recorded as evidence for open question 4, and resolved by the ruling.** ADR-0071 kept mandatory bounds and dropped the reported worst-case product, which is the half this defect was about.

### D91
**Confidentiality is per-object, and the common need is per-attribute.** Hiding a treatment allocation from an investigator while the rest of the subject stays visible required splitting one string into its own type with its own lifecycle and four cascade clauses. The document does not name this cost.

**Recorded as open question 6, and refused by the ruling.** ADR-0072 §4 keeps confidentiality per object; the survey found no field-level restriction in the first consumer and no cost or margin column to protect. The cost of the workaround is recorded in `edge-cases.md`.

### D92
**An evaluator cannot return a value, and the common integration assigns one.** `:490` returns only a verdict. A randomisation service assigns the arm; the model must accept the arm from the caller and separately ask whether an allocation exists, so the store cannot check that the supplied value is the one the external system chose.

**Recorded as open question 8, and refused by the ruling.** ADR-0069 keeps evaluators verdict-only; an external system that assigns is a mirror, which is what the first consumer's own Xero design intent proposes.

### D93
**The §10 preamble's decidability claim is wrong in three ways.** `:635`. Check 23's rename clause is undecidable in principle, since a rename with no mapping is textually identical to a drop plus an add. The report list at `:681` does not contain the new-invariant scan the preamble places in it. "Which invariants compile to a database constraint on this backend" needs the backend configuration, a third external input the preamble does not mention.

**Resolved.** The §10 preamble now names the four external inputs correctly and claims decidability only from the closure.

### D94
**Fourteen checks are ambiguous, fire on the document's own examples, or cannot be built.** Checks 2, 7, 8, 10, 11, 12, 13, 15, 16, 17, 18, 19, 21, 22, 26, 33, 34, 35, 36 and 39 each need an invented decision; the audit gives one per check. Three fire on the document's own text: check 19 on `summary serial, model, state` at `:59`, check 13's "a name that never calls it" on `ChecklistItem.add` at `:144`, check 17 on the counter write at `:590`. Check 20 cannot be built at all: the document gives no inference procedure, and the only one in the repository rejects the document's own guard at `:589`.

**Resolved.** §10 was rewritten. Every check names the section defining its terms, the three that fired on the document's own examples no longer do, and check 20 no longer claims an inference that contradicts a declared class.

### D95
**Eleven terms are used by §10 and defined nowhere in §1–9.** traversal invariant, type-scan invariant, symmetric, "the three forms", family, analysable, actor guard, cascade argument, remedy-class inference, scope for duplicate names, and sweepable. Seven of them are defined in `docs/DESIGN.md` or an ADR, so the syntax document is not self-contained while presenting itself as the artefact a declaration author reads. One, `analysable` in check 36, is defined nowhere in the repository, including in the ADR that introduced it.

**Resolved by ADR-0060.** All eleven are now defined in the syntax document: the invariant forms and symmetry in §3.4, family in §2, actor guard in §4.2, remedy classes and their inference in §5.1, cascade edges and taint in §10, scope in check 33, and `analysable` replaced by a decidable statement about an abstract owner in check 36.

### D96
**Seventeen rules stated in §1–9 have no check.** Mandatory `tracking` (`:80`); the presence of a version on every declaration (`:50`); three stated clause orders (`:82`, `:407`, `:426`); the `extends` base being declared, abstract and acyclic; the identifier scope rule (`:178`); `unique in scope` presupposing a `scoped by`; what a `default` expression may read; "any larger expression containing an unsupplied optional input is a publish error" (`:466`), which names itself a publish error; `limit` on a cascade; `eager`/`deferred` appearing only on an evaluator guard; the `supersede` operand form; the rule that an indexed `derive` reads no clock (`:599`); the `visible when` predicate; a body-less `sum`; `<Binder>.<transition>` rather than `<Machine>.<transition>`; the remedy-class vocabulary, where a misspelling is silent; and `use` imports.


**Resolved.** Checks 42 to 50 close sixteen of the seventeen. The seventeenth, type-body clause order, is demoted to a readability convention, since a declaration with shuffled clauses is no less well defined.
## Found by the iteration-11 review

The same two reviewers re-read their own findings against the repair. Both returned blocking again. Nine of the sixteen entries below are defects the **repair itself introduced**, which is the useful result: rewriting three sections wholesale fixed the class of defect that prompted it and created a new crop in the examples the rewrite did not reach.

### D97
**The new indentation rule does not parse the document's own compressed bodies.** `:153` — `act tick at ACTIVE { require may: … because delegable` opens at indent 2 and its continuation `set checked := true }` sits at indent 25, so §9.1 reads the write as continuing the guard. Two sites, both introduced before iteration 11 and both missed by the rule written to replace the one that broke on them.

**Resolved.** A body that does not close on its opening line begins its clauses on the next line, which is the one layout §9.1's examples never showed. The two examples are reformatted.

### D98
**A sentence surviving the cascade rewrite contradicted the example six lines above it.** `:299` still read "which is why the delivery above repeats four" after the delivery was rewritten to a single grouped clause.

**Resolved.** Rewritten to describe the grouped form.

### D99
**A part with an abstract `owner` could be declared, given cascades, and never created.** Check 36 failed any transition writing an `owner` of abstract type; check 18 failed a part creation that never writes its `owner`. Between them no such part was constructible, while check 11, §3.2 and §4.2 were all rewritten in the same iteration to enable exactly that construct. ADR-0058's decision concerned re-parenting, which has a source whole; a creation has none.

**Resolved.** Check 36 applies to a re-parent, not to a creation.

### D100
**The worked example teaching the unknown trap used the enum syntax the same iteration made mandatory.** `:685` wrote `severity == SEVERE`, four times, while `:669` requires `<Enum>.<MEMBER>` and §9.2's resolution order does not reach enum members.

**Resolved.** Qualified in the example.

### D101
**Three stored relationship ends carried `indexed` after the same iteration said stored ends are never marked.** `:71`, `:72`, `:626`.

**Resolved.** Stripped, and check 7 now rejects the redundant marking rather than leaving it undecided.

### D102
**`survives on { … }` was justified by an example its own rules reject, and had no subtype form.** The justification, an adverse event outliving a subject's withdrawal, requires the withdrawal to be terminal, which check 15 then forbids the later archive from leaving. Separately, §3.2 gave a subtype form for `cascade` and none for `survives`, so an inherited part could be cascaded by a subtype and not survived by one.

**Resolved.** Justified instead by a delivery's audit photographs outliving its deletion, which is genuinely terminal, and the subtype `survives <part> …` form is added.

### D103
**Check 50 was filed among the checks needing the previous declaration.** `:766`. Both its clauses are decidable from the current closure.

**Resolved.**

### D104
**DESIGN.md contradicted the syntax document on the rule the unknown fix depends on.** DESIGN.md §5.7 said flatly "unknown propagates" while §8.2 gives the two Kleene exceptions, without which the prescribed presence test does not work. The verdict table also had no way to report a clause as unknown rather than false, which §8.2 promises.

**Resolved.** Both corrected in DESIGN.md.

### D105
**The unknown rule was stated for two of the four contexts.** Guards and invariants had answers; a `visible when` predicate and a derivation did not, and visibility is reachable with an unknown because `actor.principal` is optional on the descriptor.

**Resolved.** All four are now in one table: guards fail, invariants hold, visibility fails closed, a derivation reads as absent.

### D106
**Decimal accumulation could never publish.** `decimal(p1,s) + decimal(p2,s)` yielded `decimal(max+1, s)` and a `set` whose result did not fit the target's precision was a publish error, so `set total := total + inputs.amount` on a `decimal(8,2)` was rejected. Introduced in iteration 11 and hit on the first decimal counter a reviewer wrote. `int` and `money` were unaffected, so it bit exactly the type used for doses, weights and lab values.

**Resolved.** Addition keeps the wider precision, scale is the publish-time rule, and precision overflow refuses the request at runtime.

### D107
**The list of clauses taking bare comma-separated lists omitted four that the examples use.** `:750` named five; `states`, `only via`, `provides capability` and `requires capability` also take them, and `may admit` was undecidable.

**Resolved.**

### D108
**The literal list omitted numbers.** `:669` enumerated durations, money, strings, booleans and collections, and not the bare integers and decimals used throughout.

**Resolved**, with the rule that a bare number without a point is an `int`.

### D109
**Check 33 put transitions in one namespace with attributes.** A machine declaring `requires attr answer` and `do answer` — the natural shape for a review flow — was a duplicate.

**Resolved.** The scopes are separate per kind.

### D110
**Whether a cascade skips a part whose guard fails was answered differently in two documents.** §3.2 said a cascade drives its transition "on each part for which it is available", which reads as a guard test; ADR-0038 and DESIGN.md say any failure aborts the request. Silent skipping is the failure mode the model forbids by name.

**Resolved.** The terminal-state skip is the only skip; a failing guard aborts. The related finding, that a cascade cannot pass arguments and a reviewer declared three transitions solely to work around it, is recorded as open question 7.

### D111
**Nine checks retained gaps after the §10 rewrite.** Check 8 named a write with no syntax; check 19 cited a resolution order that covers only expression positions; check 21 needed a grammar that sixteen forms did not have; check 24 left multiplication of two scalars, integer division and division by zero untyped; check 30 named a mechanism that does not match the one §3.2 describes; check 39 defined reaching over the relationship graph, which inverts it; check 42's version clause did not say which forms are versioned; check 44 said "the creation" for a type that may have several; and check 29 used "capability guard" for what §4.2 defines as an actor guard.

**Resolved.** All nine reworded, and §9.4 gains productions for the sixteen forms that had none.

### D112
**A claimed check clause was not demonstrated by any fixture.** Check 42's version clause was in the table and not in the checker, and the fixture mechanism allowed only one fixture per check, so a multi-clause check could not prove more than one clause.

**Resolved.** A check may now carry several fixtures, the version clause is implemented, and the self-test reports fixtures rather than checks so the difference is visible.

### D113
**The new-invariant scan was named in the §10 preamble and absent from the report list.** Reported against iteration 10 and survived the rewrite of §10 verbatim.

**Resolved.** The report now lists how many live objects a new invariant would violate.

## Found by modelling a payments ledger

The third review, on the first domain that is high-volume, short-lived and money-carrying. Two of the findings are the prose and the checker disagreeing about the same construct, which is a worse state than either being wrong alone.

### D114
**The abstract-base part pattern had no spelling that publishes.** §3.2 and §4.2 both recommend an abstract `owner` for a part serving two wholes, and the checker rejected both spellings: `only via <Subtype>.<transition>` failed check 11 as "not its whole", and `only via <Base>.<transition>` failed check 13 because an abstract base declares no transitions. Eighteen of the reviewer's twenty-two findings were this. Separately, the top-level `cascade <part> on …` form was not counted as a call site although §3.2 says a cascade clause is one, so the part's disposal transition looked unreachable.

**Resolved.** Check 11 resolves an abstract whole to any concrete type in its family; the top-level cascade clause is parsed and counted. A worked example is now in §3.2, so the checker regression-tests the pattern on every run.

### D115
**A wrapped `provides capability` line was read as declaring only its first line.** Four spurious check-16 findings on a legal declaration. The parser accumulated continuation lines for relationships and not for `provides`.

**Resolved.** It follows §9.1 like everything else.

### D116
**`money` had no scale and no rounding rule.** §8.3 stated that `int / int` truncates *because* money is the trap it would create, and then left money's own arithmetic undefined: nothing said that `money(JPY)` has no minor unit, or what `money(USD) * decimal(5,4)` does with a fractional cent.

**Resolved.** The scale is the currency's minor unit; multiplication and division by a scalar round half to even, stated rather than deferred to a backend. Exact allocation of an amount into parts is named as not expressible.

### D117
**`money` fixes its currency at declaration, so a multi-currency ledger cannot be typed.** The alternatives are one attribute per currency, or a `decimal` beside a currency string, which discards every check the type exists to provide.

**Recorded as open question 9, and refused by the ruling.** ADR-0068 keeps the currency in the declaration, so a mismatch is a publish error; a multi-currency model declares an account per currency.

### D118
**Idempotency, an advertised runtime capability, had no declarable form.** `unique` was global, sequence-scoped or partial, with no compound key. Written as a type-scan, nothing said whether the scanned set includes the object being written; read the obvious way it matched itself, so no object could ever be created. Adding `p.id != this.id` fixed that and violated check 6, since an inequality is not one of the symmetric shapes.

**Resolved.** A type-scan ranges over every *other* object of the type, so no exclusion clause is needed or permitted, and `unique with <attr>, …` gives the compound form directly.

### D119
**The negative of an external verdict did not type.** §8.3 prescribes writing a conditional external check as two transitions with opposite guards, and a verdict was usable only as a whole guard clause, so the second transition could not be written. A decline could be gated on nobody having asked the authority, never on the authority having said no.

**Resolved.** A guard clause may be a negated evaluator call. A stale verdict is still refused as `temporal`, since `not stale` is not `satisfied`.

### D120
**A required reference or singular part was unchecked at creation.** Check 8 covered attributes only, so a type could declare a mandatory `ref` and a creation that never wrote it.

**Resolved.** Check 8 covers all three.

### D121
**A `ref` with only one end declared had no stored-end rule.** §3.3's table had rows for one-singular-one-set, two-singular and two-set, and none for the common case of a reference with no `inverse`, which §3.2 explicitly permits.

**Resolved.** That end stores it and must be singular; a set-valued reference with no inverse is rejected.

### D122
**Whether a family member satisfies a base-typed input was never stated.** A machine shared by two types passes `this` to something declared over their common base, which is the ordinary shape and rested on an assumption.

**Resolved.** Stated in §8.1, in one direction only.

### D123
**The cascade skip rule did not say whether it governs a `call`.** "Skips a part already in a terminal state … that is the only skip" left an erasure's `call c.forget(…)` ambiguous, and under one reading an erasure silently left personal data in place while check 39 still passed.

**Resolved.** The skip belongs to a `cascade` clause alone; a `call` never skips.

### D124
**"Terminal transition" was never defined**, though the cascade coverage rule turns on it. A type whose objects are born final has creations into a terminal state and no `do` at all, and its wholes could not tell whether coverage applied.

**Resolved.** A terminal transition is a `do` whose to-state is terminal; a creation is not one.

### D125
**A sequence could be scoped only by a reference.** A tenant identifier mirrored from another system is an indexed attribute, so a per-tenant reference number required inventing a type solely to be scoped by.

**Resolved.** A scope names a reference or an indexed attribute the creation writes.

### D126
**`tracking` was not inherited and an abstract type had to declare it.** So a family stated it twice with nothing checking that the two agreed, on a type that has no objects.

**Resolved.** It is inherited like everything else, and an abstract type needs none.

### D127
**No remedy class distinguished a window that has not opened from one that has closed.** Both are a comparison against `now`, both inferred `temporal`, and the publish report lists a transition as time-gated on that basis. A chargeback window that had expired would sit on a consumer's polling list forever.

**Resolved.** `temporal` is defined as "wait, and it will pass"; a closed window is `unreachable_from_here`; no inference can separate them, so the class must be declared on any deadline guard, and the time-gated report uses the declared class only.

### D128
**A single two-valued branch multiplied into four transitions.** Debit and credit differ by a sign, and with `if` confined to derivations the branch split the writing transition, then the transition that called it, then every `only via` list naming them.

**Resolved.** `if` is allowed in the value expression of an outcome step, and still not in a guard, where a conditional would hide which clause failed.

### D129
**A money balance cannot be a counter.** DESIGN.md offers a counter and a maintaining cascade as the remedy when an invariant's scan is too slow, and a counter is a non-negative `int`, so the remedy is closed to every quantity that is money.

**Recorded as open question 10, and deferred by the ruling.** ADR-0072 §5 found the counter mechanism unexercised by the first consumer, which stores no stock level at all. Non-negativity did move out of `counter` and into an invariant.

### D130
**`only via` on a shared child scales as binders times triggers.** Eight parents for one disposal transition, duplicated in each subtype's cascade clauses, with check 13 making both directions an error so three lists must agree exactly.

**Recorded as open question 11, and agreed but not built.** ADR-0072 §6: no family in the first consumer needs it, and when it is built the family must be named explicitly.

### D131
**`serial` and `quantity` fit neither a payment, a posting nor an account.** Each declares `serial` because the alternative demands a counter, so the declaration states something untrue about the domain.

**Recorded as open question 12, and resolved by the ruling.** ADR-0067 adds a third tracking mode, `record`, amending ADR-0050. Twelve or more of the first consumer's entities are records.

### D132
**Whether an `enum` body may wrap was unclear**, since §9.3's list of comma-taking clauses omitted it and check 51 now makes a wrong guess a publish error.

**Resolved.** Listed, and it wraps by §9.1 like everything else.

### D133
**The prohibition on marking a stored end `indexed` lived only in §8.1 and a check.** §3.1's marking table and §3.2's grammar both still invited it, and the document's own examples carried it until iteration 12.

**Resolved.** Stated in the marking table where a reader meets it, and check 7 rejects it rather than leaving it undecided.

## Found by the iteration-13 review

Three reviewers re-read their own findings against the repair. Two returned non-blocking. Almost every remaining defect is one shape, which the decidability audit named: **a rule changed in §1 to §9 with its check in §10 left alone.** It had happened four times across three iterations, and nothing linked the two halves.

### D134
**Check 21 rejected the construct §8.3 had just been rewritten to permit.** `if` in an outcome value expression was argued for at length in the body and still listed as an error in the check list. Following the document produced a declaration that does not publish.

**Resolved**, and the class of defect is now checked: see D142.

### D135
**The symmetric-shape whitelist excluded the commonest type-scan there is.** "Overlap of two ranges, equality on a shared key, and conjunctions of those" left out "at most one open X per Y", which DESIGN.md names as canonical. Three documents gave three answers, and check 5 reports which form it decided only after a publish.

**Resolved.** Symmetry is decided by a **swap test** — exchange the two objects and require the same predicate back — and the named shapes become examples rather than the whitelist. The consequence worth having is that a status filter must be applied to both objects, and the test names the member that appears on one side only.

### D136
**The booking case study still carried the `id` exclusion the same day's rule made an error.** `docs/design/case-study-approvals-and-bookings.md:94`, the exact example ADR-0052's symmetry rule was derived from, unedited by ADR-0061.

**Resolved.** Rewritten to the swap-symmetric form with the filter on both sides.

### D137
**Check 8's new singular-`part` clause was unsatisfiable.** It required a creation to write a required singular part while check 17 forbids writing a `part` end, which is derived. Separately a machine could not require one at all, since `requires part` was set-valued only, so a binder needing a part from birth had no legal declaration.

**Resolved.** A creation **fills** a part with a `create` step for the child, which is how the model already worked and was nowhere stated, and `requires part` admits a singular type.

### D138
**A type-scan `count` silently changed meaning.** Self-exclusion is right for uniqueness and wrong for cardinality: `count(v in Version where …) <= 10` now counts every other object and permits eleven. The prohibition on the old exclusion idiom had no check behind it.

**Resolved.** The counting rule is stated with a worked example, a traversal is recommended for any cardinality bound over related objects, and check 6 covers the prohibition.

### D139
**`tracking` inheritance was stated twice and implemented nowhere.** The body said a family states it once on the base and check 42 said "inherited or declared"; the checker walked no base chain, so a family written the way the document prescribes failed to publish, naming a clause the author had satisfied.

**Resolved.** The checker walks the chain, and the §3.2 worked example now inherits its tracking, so the document's own text is the regression test.

### D140
**A wrapped `enum` body was legal by §9.3 and rejected by check 51.** §9.3 listed it among the wrapping forms in the same iteration that check 51 began rejecting a brace line carrying a clause.

**Resolved.** An enum body is a braced list rather than a block of clauses, so §9.1's layout rule does not reach it, in the document and in the checker.

### D141
**The terminal-transition gloss reasoned from the wrong type.** It concluded that a born-final part asks nothing of its wholes, when the coverage rule is about the whole's terminal transitions. A journal of posted entries has a terminal transition, no cascade is available because the child has no such transition, so `survives` is forced — and the text called that a modelling error.

**Resolved.** Named as the one shape where `survives` is the only correct answer, with the journal, statement and audit-log cases given.

### D142
**Four defects across three iterations were a rule changed without its check, and nothing linked the two.** Twelve normative statements in §1 to §9 cited no check at all.

**Resolved by check 52**, the first check on the document rather than on a declaration: a statement that something is rejected or is a publish error must cite the check enforcing it. Twelve citations added, and the check was confirmed by removing one and watching it fire.

### D143
**Five smaller gaps from the same audit.** `/` did not say which side takes the scalar, so `int / money` had two answers; a bare decimal literal's scale was ambiguous in a comparison; check 44 did not cover the attribute scope §3.1 had just permitted; whether a type-scan **guard** excludes the object being transitioned was undefined, which changes runtime meaning rather than publish behaviour; and a `call` through an absent optional part had no rule, which an erasure needs.

**Resolved**, each in the section that defines it.

### D144
**A decimal product could never be assigned.** Multiplication widened the scale and a scale mismatch on `set` was a publish error, with no rounding or cast, so no decimal product was writable to a decimal attribute.

**Resolved.** A product or quotient rounds half to even to the target's scale, as money does; addition of mismatched scales stays an error, so rounding is permitted exactly where it is unavoidable.

### D145
**Time-gated was a static report line with a runtime condition.** "Every guard that can currently fail" cannot be evaluated at publish, and read literally no transition carrying an actor guard could ever appear, which is nearly all of them.

**Resolved.** Computed from the declaration: at least one guard declared `temporal` and none declared `unreachable_from_here`.

### D146
**A cascade's target was checked for existence and not for from-state coverage.** Since a failing cascade now aborts the whole request, a mis-specified one is a production abort rather than a publish error, and the coverage is decidable from the text.

**Resolved as a publish report.** Iteration 15 found the condition undecidable as first written — see D154 — so it names the uncovered states without failing.

### D147
**The abstract-base worked example had one concrete whole.** It demonstrated the mechanism the checker verifies rather than the case the paragraph is about, a part serving *two* wholes with different transition names.

**Resolved.** A second member with its own transition names and its own cascade clause.

### D148
**Two wording residues.** Check 11 said the whole "declares" the part where the example inherits it, and open question 8's rationale had been left attached to question 12 when the two were split.

**Resolved.**

## Found by the iteration-14 review

Two of three reviewers non-blocking; the payments declaration that could not be written four rounds ago now publishes clean. The round's result is that **the instrument added in iteration 14 was itself the least-checked thing in the document**, and both reviewers went at it directly.

### D149
**The swap test rejected the two shapes it claimed to accept.** §3.4 defined symmetry as the swapped predicate being "the same up to the order of its conjuncts", and asserted that overlap and shared-key equality pass. Swapping `b.start < end` yields `start < b.end`, which is the same comparison only once direction is discounted, and swapping `b.resource == resource` reverses its operands. Under the stated relation both fail, including §3.4's own worked example. The relation was therefore either too weak, rejecting what it blessed, or it meant semantic equivalence, which is unbounded and gives an implementer nothing.

**Resolved.** Four normalisations are named — conjuncts as a set, `==`/`!=` modulo operand order, the four inequalities modulo direction, and a member of `this` modulo its spelling — and nothing else is normalised, so the test is a decision procedure rather than an equivalence to argue about.

### D150
**Check 52 claimed to catch the defects it was built for, and catches one of four.** A reviewer ran the implemented predicate over the four historical rule-and-check divergences: it fires on one, misses two for want of a trigger phrase, and cannot see the fourth at all, since that was a contradiction between two checks rather than between a rule and a check. The two it misses are the two that produced blocking defects.

**Resolved by retraction in the document**, not by softening. Check 52's row now states what it does — enforce the discipline going forward for the phrasings it recognises — and names its two mechanical bounds: one citation shields every statement within 260 characters, and the phrasing list is fixed.

### D151
**Check 52's detector recognised seven phrasings and missed seventeen normative statements in this document.** Rules stated as "publishing enforces", "is mandatory", "may not be", "must reach", "is not allowed" and "are publish errors" were invisible to it, so the document did not pass the check it had just introduced.

**Resolved.** The detector covers twenty phrasings, runtime refusals are excluded as not being publish-time rules, and all seventeen statements now cite their check.

### D152
**Two normative rules had no check to cite.** A `visible when` predicate may not call an evaluator, read an unindexed derivation or traverse a set-valued end; and a state, category or transition may not be named `any`, `terminal` or `superseding`. Both were stated as rules and enforced by nothing.

**Resolved.** The first is check 7, the second check 33. This is check 52's most useful result: run properly, the first thing it found was rules that were never enforced at all.

### D153
**A scale mismatch on a write cited a check about expressions that type.** The expression types perfectly well; it is the assignment that mismatches, and no check named assignment compatibility. The rule was load-bearing, having repaired D106.

**Resolved.** Check 17 covers a write whose value does not fit its target, and the citation points there.

### D154
**The cascade-coverage check's verdict on a legitimate cascade could not be predicted.** "Every non-terminal state its part can be in when the trigger fires" was carrying the decision and was undefined. The cheap reading rejects a correct model; the expensive one requires propagating a guard on a different transition two states earlier, which is not decidable from the text.

**Resolved.** The strict form, reported without failing, naming the uncovered states. It moves out of the check table into the report, since a report is what an undecidable-in-general risk deserves.

### D155
**The design document's outcome grammar had gone stale in three of six lines**, still showing forms the syntax document had replaced, and its straight-line rule contradicted the syntax document's conditional outcome value.

**Resolved.** The syntax document owns the grammar and the design document says so; the straight-line rule now distinguishes a conditional *step*, which is forbidden, from a conditional *value*, which is not.

### D156
**Check 8's two clauses used different quantifiers, and the weaker one was silent.** A required attribute was checked per creation and a required singular part per type, so a binder whose machine-supplied creation did not fill its part published clean and failed soft at runtime.

**Resolved.** Both are per creation, and §2.1 now names references and parts alongside attributes as things a machine-supplied creation cannot provide.

### D157
**Two paragraphs each claimed to state the only skip rule and contradicted each other on `call`.** Both cited a check, so check 52 passed them: the defect was disagreement between two statements, which no citation rule detects.

**Resolved.** One is a skip on account of state and belongs to a cascade; the other is a skip because a path does not resolve. Each now names the other.

### D158
**A clause left behind by the swap-test rewrite gave a false reason.** It said the `id` exclusion "is not one of the symmetric shapes below" when there are no longer shapes below and the clause passes the swap test.

**Resolved.** The ground is redundancy, which is what check 6 rejects it on.

## Found by the iteration-15 and iteration-17 reviews

All three reviewers non-blocking, and one wrote "the document is ready for the author". These are their residuals.

### D159
**A binder's own `create` did not replace the machine's, so the document's own remedy could not be spelled.** §2.1 offered three ways for a binder to hold a required attribute, reference or part that a machine-supplied creation cannot provide: make it optional, give it a `default`, or declare its own `create`. The third does not work, because a binder's transitions are additional, so the machine's generic creation remains available and still produces an object without the required thing. The document's named example, a card payment obliged to hold its card details from birth, had no legal spelling.

**Resolved.** A `create` is the exception to the additive rule: a binder's creations replace the machine's. Birth is where a type's obligations are established, and a type that says how it is born says so completely.

### D160
**Check 52's proximity window gave a live false pass.** A citation 219 characters before an uncited rule satisfied the check, and the citation named a different check than the one enforcing it, so a reader following it was sent to the wrong place.

**Resolved.** The citation must be in the same sentence as the statement. Scoping it that way immediately found four more uncited statements, including the one the window had been shielding.

### D161
**A check widened to satisfy a citation came out forbidding more than its rule did.** §9.2 says a state or category may not be named `any`, `terminal` or `superseding`, and a transition may not be named `any` — only `any`, for a stated reason. Check 33 flattened the three bullets into one clause and so rejected `do terminal S -> D`, which §9.2 permits.

**Resolved.** This is the rule-and-check divergence class arriving inside the repair built for it, and it is invisible to check 52 in both directions: the check cites its rule and would pass any presence test. It was caught the way all four earlier instances were, by reading the two texts side by side.

### D162
**The overlap illustration defending the normalisation table was wrong on its own terms.** It said swapping `b.start < end` gives the same comparison once direction is discounted. It does not: the swapped conjunct matches the *other* original conjunct, not the one it came from.

**Resolved.** The corrected illustration shows both normalisations doing work, which is what the sentence was there to argue.

### D163
**Check 8's two clauses still stated their quantifier with different precision**, the attribute clause saying "a creation never writes" where the part clause had been tightened to "every creation".

**Resolved**, and the part clause is now implemented: a creation that does not fill a required singular part is reported, per creation, which was the silent gap D156 named and did not close in the tool.

### D164
**Two smaller items.** `.state` is described as sitting "alongside" an object's declared members while the swap test and the resolution order both need it to count as one; and a dangling reference to the cascade-coverage check survived its demotion to a report, in a file check 52 does not read.

**Resolved.**

### D165
**The creation-replacement rule broke its own motivating example.** Replacing a machine's creation orphans the state that creation reached, which is the ordinary shape of an initial state, so check 15 rejected the card payment ADR-0064 was written to make expressible. Reachability is checked per binder, and before the rule every binder inherited the creation, so the case could not previously arise.

**Resolved.** A state only a replaced creation reached is reported, not failed. For that binder it is a state the type carries and can never occupy, which is worth knowing and is not an error; failing would make a machine unshareable by anyone needing to be born in a different state.

### D166
**Two checks were not updated alongside the two that were.** Check 33's transition scope still counted machine transitions the binder no longer has, so reusing the replaced creation's name — the natural way to write a replacement — tripped the duplicate rule. Check 44 said "the type's creations" without saying which set, where check 8 had been made explicit.

**Resolved.** Both carry the clause check 8 got, and check 13 now reports a replaced parent in those words rather than as one that does not exist.

### D167
**Inserting an open question renumbered four others and invalidated six references** across the ADRs and the defect register, which is the lesson about scoping a fix already recorded in `docs/LESSONS.md` arriving in the fix for something else.

**Resolved.** The numbering is restored, the new question is appended, and §11 says the questions are addressed by number so a new one goes at the end.

### D168
**A rename invented a new word for an established concept and redefined it.** D88 reported that the publish report named `sweepable` and defined it nowhere in the syntax document. The repair renamed it to *time-gated* and defined that instead. But `sweepable` is ADR-0048's term, it appears in thirteen files, and it names a different property: guards decomposing into an indexable prefilter, which is what makes `available` able to find objects at all. *Time-gated* named only the temporal-guard subset. So the syntax document reported a different thing under a different name than the rest of the record, and the correct repair for "defined nowhere here" was to define it, not to replace it.

**Resolved.** The report names `sweepable` with ADR-0048's definition, and the temporal-guard refinement is stated as which of the sweepable transitions are worth polling, which is the part that keeps a closed window off a scheduler.

## Found by pointing the checker at the other documents

### D169
**Twenty-five findings across the five older case studies and the walkthrough, none of which had ever been checked.** The payments study was born in the syntax and was checked from its first commit. The checker was hardcoded to the specification, so every other document's declarations were verified by reading alone. Pointed at them it reported 2 to 8 findings each.

The cause is worse than drift. Those blocks were never written in the declaration syntax at all: they use a pre-syntax pseudo-notation with `guards:` and `outcome:` labels, a unicode arrow, bracketed remedy classes, `for x in y:` with no bound, and a bare `<path>.<transition>(…)` where `call` is now required. The "re-express the case studies in the new grammar" pass of September rewrote the tables and the prose and left the code blocks in the old notation, which is the same scoping failure `docs/LESSONS.md` records — and it survived because nothing could see them.

**Resolved.** The five that needed it are rewritten in the current syntax, and all six documents are clean. The checker takes a path, and `scripts/check-corpus.py` runs it over every design document.

### D170
**`DESIGN.md` promised a construct the language did not have.** §5.4 said "clearing a value deliberately is a separate input or a separate action". An unsupplied optional input skips its write rather than clearing, there is no assignable `null`, and iteration 15 had removed a check-8 clause for naming exactly this unwritable write. Six iterations passed without notice because no example needed it.

`Bug.reopen` in the ticket study needs it: a bug moved back to in-progress that still reads `resolution = FIXED` is wrong in the way the model exists to prevent. It had been written as `resolution := null` in the unchecked notation, which is how the gap survived.

**Resolved by ADR-0073.** A `clear` step writes absence to an optional attribute, and is a write like any other so that it invalidates an approval that read the attribute.

## Found by the corpus coherence review

Four parallel audits on 2026-09-08 after the author's rulings: the decision set against itself, the model against the language, the case studies against the model, and the status documents against the filesystem. Sixty-one findings.

### D171
**A scripted edit put four answer paragraphs in the wrong lists.** The script that recorded a recommendation under each open question matched a numbered item anywhere in the document. One landed inside design goal 1, which lost its explanation; three split the five-step name-resolution order that check 19 depends on. Every line stayed valid, both checkers reported clean, and it survived four commits.

**Resolved.** Removed, and the corpus checker verifies where an answer paragraph may be. It deliberately does not attempt the general case: an inserted indented paragraph between two list items is structurally identical to a legitimate continuation. The real correction is in `docs/LESSONS.md` — a scripted edit must assert where it matched.

### D172
**Fifty refinement links were one-way, over twenty-six records.** The corpus checker verified `Amends` and not `Refines` or `Supersedes`, so a reader of ADR-0052 learned nothing of the five later decisions that refine it, including the one that superseded its symmetric-shape whitelist. The decision index had also stopped recording refinements after ADR-0059.

**Resolved.** Every back-link is generated from the refining record's own title; thirty-seven index rows say what refined them; the checker covers all three relations.

### D173
**Five decisions were reversed on one side only.** A ruling moved a counter's non-negativity into an invariant while the pending decision still said counters are never negative. ADR-0052's whitelist was superseded in substance by two later decisions and carried nothing. ADR-0034 rejected consumer-managed cursors and ADR-0043 substantially adopted them. ADR-0023's verdict taxonomy predates two additions. ADR-0028 said in one paragraph that a duplicate is not superseded and in the next that merge is the same mechanism.

**Resolved.** Each annotated where the reader will meet it.

### D174
**Six of thirty-two rules stated in both the model document and the specification had drifted to the superseded version.** Whether a bound machine is whole, what a composition's cascade covers, how symmetry is decided, where a conditional may appear, whether a reference is an attribute type, and whether a bound is optional. Two further claims were false about the repository itself: that the declaration syntax does not exist, and that a payments case study is still needed.

**Resolved**, and the division of ownership is now stated at the top of the model document, since assuming it has failed twice.

### D175
**The defect index listed 62 of 170 entries.** The register's most-skimmed artefact was 64 per cent incomplete, which is exactly what `docs/LESSONS.md` predicts of a summary maintained beside its body.

**Resolved.** Generated from the entries, with a corpus check that fails when one is missing.

### D176
**Most counts in the status documents were wrong.** The register held 47 entries in one place and 170 in another, the readiness review was 42 defects and found 41, the syntax was eleven iterations and is eighteen, five case studies were re-expressed and it was four and the walkthrough, and the thirteen rulings tallied as 5/3/1/4 and are 5/4/1/1/1/1. Three completed tasks were still open, including the licence, which is Apache-2.0 in the tree and undecided in two records.

**Resolved.** Each verified by counting rather than reading.

### D177
**Seven register entries read "Not resolved" after the author had ruled on the question each was carried to**, and the README's claim that all 170 findings were resolved rested on them.

**Resolved.** Each says what the ruling was.

### D178
**The mediated guarantee named one exception and there are two.** The README and the model document both said the only way to set state without satisfying a guard is a declared assertion; import and migration use a built-in one, gated on a deployment capability. This is the absolute-claim lesson recurring in the sentence that lesson was written about.

**Resolved.** Both carve-outs are named in the same sentence as the guarantee.

### D179
**Nine case-study statements described the model as it no longer is**, of which one was factually false about the production system and two would have produced a declaration that does not publish. The catalogue of edge cases had gone stale in both directions and was missing eight publish refusals added since it was last touched.

**Resolved.** Listed in the commit; the audit's citations are the record.

### D180
**Two pairs of documents contradicted each other on substance.** Whether a contended row queues or retries, which ADR-0039 itself answered both ways; and whether an input may be a set of objects, which the specification's own assert example uses and its grammar line omitted.

**Resolved.** The decision rule wins over its own consequence in the first; the grammar gains the form in the second, and the real limit is restated as a set of anonymous structures, which no input can be.

## Found by surveying the record for storage requirements

A sweep of DESIGN.md and all 73 decision records for what they oblige storage to do, run while the schema was being written and reported after it was committed.

### D181
**The sequence table would have made sequences gapless, which a decision rejected.** `of_sequence` was a row updated inside the request's transaction. A rolled-back creation would then roll the counter back too, so no gap would appear — and ADR-0029 requires the gap, because a gapless sequence serialises every creation in its scope, which is the reason it was rejected as the default.

**Resolved.** The allocation is its own transaction on its own connection, committed before the request continues, so it survives a rollback. On PostgreSQL a native `SEQUENCE` already behaves this way; on SQLite it is a second connection *(to a separate database file — a second connection to the store's own file blocks behind the request's write lock; D187, ADR-0076)*. It is now the one thing in the schema written outside the request's transaction, and the document says so.

### D182
**Four tables were missing a column a decision requires.** No `superseded_by`, so `get(id, follow)` had nothing to walk; no discharge on an admission, though ADR-0054 discharges one automatically the first time the invariant holds again and records it; a proposal kept neither the verdict that left it pending nor the version it was submitted under; and the subscription states were invented rather than taken from ADR-0043's `active → revoked`.

**Resolved.**

### D183
**A compiled constraint cannot yield to an admission, and nothing said so.** An admission suppresses one invariant for one object. A database constraint has no per-row exemption, so an invariant an assertion may admit must not be compiled, or the database refuses what the runtime allowed. The design record is silent on this; the schema now states it as a constraint on which invariants publishing compiles.

**Resolved** in the schema, and worth an ADR if the author agrees with the reasoning.

### D184
**Three rules about absence and identity were unstated.** That absence is SQL `NULL` and never a sentinel, which is why uniqueness over a personal or external attribute is partial. That an event's position is its identity as well as its order, so nothing else needs an event id. And that erasure does not touch the per-attribute write index, since redacting a value does not change which event last wrote it — which follows from what the index means and is nowhere written.

**Resolved.**

### D185
**The blob store's lifecycle expiry must be disabled and the schema did not say so.** The log is permanent and a file reference outlives any expiry policy, so a bucket rule deleting after ninety days silently breaks history (ADR-0017).

**Resolved.**

### D186
**Four routes to a writable mirror.** ADR-0075 added the `mirror` marking and check 53 to keep such a type read-only, and the first version of the check guarded only outcomes and compositions. Probing found four more: a mirror binding a machine, which hands it every transition that machine supplies and defeats the marking completely; a mirror declaring transitions of its own; a mirror extending a type; and an ordinary type extending a mirror, which lets a type this store owns inherit the shape of one it does not.

**Resolved.** All four are refused by check 53, each confirmed by probe, and the specification carries a worked mirror example so the checker verifies the pattern on every run rather than the prose merely describing it.

## Found by the whole-record review of 2026-09-09

A single-pass read of the whole record by one reviewer — the model, all 75 decisions, the seven design documents, the five case studies, the walkthrough, the edge cases and the status files — after the six documents of 2026-09-09 were written, with three claims probed by running something rather than reading. The findings cluster where `docs/LESSONS.md` predicts: at the seams between the newest documents and the model. Entries are ordered by consequence. D187 and D188 were repaired the same day by ADR-0076 and nine more by ADR-0077; D190, D193 and D194 were ruled on the same day at the author's direction, as ADR-0078 to ADR-0080, pending the author's review; D201, found by the repair, was closed the same day.

### D187
**On SQLite the sequence mint deadlocks against the request that needs it.** `storage-schema.md` §6 and §11 allocate a sequence value "in its OWN transaction on its own connection" and say "on SQLite it is a second connection". SQLite permits one writer per database file. The mint happens inside the request — `declaration-syntax.md` §3.1: "after those writes and before every other outcome step" — and the event's position is allocated when its transition begins applying (ADR-0046 §5), which on this schema is an insert into `of_event`; so, by those two statements, the request's connection has written before the mint and holds the write lock when the second connection tries to update `of_sequence`. **Observed**, SQLite 3.37.2 in WAL mode: an update on a second connection succeeds while the first connection has only read, fails with `database is locked` after the busy timeout once the first has written one row, and succeeds against a separate database file. The document's "what is verified" paragraph names the DDL, a cascade round trip and a refused state value; this claim was reasoned, not run.

**Resolved by ADR-0076.** On SQLite `of_sequence` lives in a separate database file beside the store, opened on its own connection; on PostgreSQL the second connection opens the same database, since it locks rows. `storage-schema.md` §6 and §11 say so, its verified paragraph names the probe, and `scripts/check-schema-doc.py` runs it on every corpus run in both journal modes: the same-file connection fails with `database is locked`, the separate-file one succeeds, and its allocation survives the request's rollback. ADR-0029 rule 1, which still read "inside the creating transaction", is annotated. Related: D181, whose fix this corrects.

### D188
**A retry that carries both its idempotency key and its `expected_version` is refused as `stale` instead of being replayed.** `DESIGN.md` §6 orders the request: step 2 "If an `expected_version` is given and differs, refuse with `stale`", step 3 "If the idempotency key has been applied before, return the original result, marked as a replay". A caller that read version 7, requested with `expected_version = 7` and a key, timed out after the commit raised the version to 8, and retries the identical request meets step 2 first and gets `stale`. That is the case ADR-0041 §2 was written to make harmless, and the case the harness's retrier (`adversarial-harness.md` §2) is scripted to test. ADR-0023 rule 5 requires only that `stale` precede the guards, which a replay check before it still satisfies.

**Resolved by ADR-0076.** `DESIGN.md` §6 now runs visibility, replay, version, guards; a replay returns the recorded verdict whatever `expected_version` the retry carries, and `stale` is possible only for a request that has not been applied. A creation skips steps 1 and 3. `library-api.md` §3 says the key wins, and ADR-0023 and ADR-0041 carry the back-link.

### D189
**The idempotency key is scoped to `principal`, which is optional; and two documents disagree on whether that scope was decided.** `storage-schema.md` §6 declares `of_idempotency` with `principal TEXT NOT NULL` and `PRIMARY KEY (principal, key)`, and §11 lists "An idempotency key is scoped to the principal" under Decided. `library-api.md` §3 has `principal: str | None`, and ADR-0025 makes it "optional: the party on whose behalf an agent or service acts"; a human acting for themselves has none, so a human's keyed request has no row it can write. `adversarial-harness.md` §2, written the same day, says the retrier tests "the boundary of the key's scope, which the record leaves undecided — so the harness is where that decision gets its evidence".

**Resolved by ADR-0077.** The key is scoped to the actor's `id`; `of_idempotency` keys on `(actor_id, key)`, a key reused with a different digest is refused as `KeyReused`, and the harness paragraph names the scope it tests.

### D190
**Erasure does not reach three places a personal value can rest.** `storage-schema.md` §9 lists what erasure does: the object row, past event payloads, the file content, and an `erased` event. It does not touch `of_legacy_entry.payload`, though ADR-0015 says the legacy audit log "carries before/after values, principal, source and IP address" and `DESIGN.md` §11 attaches those entries to the object; for the first consumer's customers that history is where the personal data is. It does not touch `t_proposal.inputs`, so a pending proposal to edit an email keeps the email after the person is erased. And an input carries no `personal` marking: check 10 follows a value from an input into a personal attribute, but an input passed only to an evaluator or a `call` argument is recorded in the event payload (§4: "the writes and the inputs of one transition") with nothing to say it was personal. ADR-0031 §3 promises redaction of "inputs, outcome writes, before-and-after values"; only the attribute-tainted inputs have a mechanism.

**Resolved by ADR-0078,** decided at the author's direction. Erasure redacts the legacy entries attached to the object except the fields the import mapping lists as kept, an allowlist because the field nobody thought about should be the one redacted; redacts the inputs of every proposal targeting the object or carrying a personal value and invalidates the pending ones; and redacts personal inputs from every payload, an input being personal by marking or by flowing into a personal attribute. The first consumer's audit rows carry before-and-after values for customers and the employee's IP address besides. Personal data inside another object's free text stays a recorded limit.

### D191
**Two-pass import cannot insert a row whose required reference is `NOT NULL`.** `publish-and-import.md` §4 says "every object is created before any reference is written" and §8 decides "Import is two passes, not deferred constraints". `storage-schema.md` §3 gives a declared-required attribute `NOT NULL` and shows `model_id TEXT NOT NULL REFERENCES t_robotmodel(id)` on `t_robot`. A robot cannot be created before its model is written into it. `first-consumer-cutover.md` §2 already reasons correctly for the cycle it found — nullable edges break, and "a cycle forces one stage only when it contains a required reference" — but the import document's general rule contradicts it, and a cycle of required references within one stage has no insertion order that satisfies `NOT NULL` plus a foreign key on either backend without deferring.

**Resolved by ADR-0077,** and the recommendation above was wrong in one respect: SQLite does honour `DEFERRABLE INITIALLY DEFERRED`, which `scripts/check-schema-doc.py` now demonstrates. Import is one pass with every id assigned first, a stored end's foreign key is deferred to commit on both backends, and a cycle of required references commits in one transaction. ADR-0075's two-pass sentence and the cutover document are annotated, and the question the annotation leaves is D201.

### D192
**The disposition file offers `ADMIT` for a class of violation nothing can admit.** `publish-and-import.md` §6: a class's `rule` is "an invariant name, or a guard's clause name", and `ADMIT` means "import it violating, and record that", becoming "an admission on the object". ADR-0054 §4 and `of_admission` define an admission as one object and one **invariant**. A structural guard violation — a required attribute absent, a required reference missing — has no admission shape, and `storage-schema.md` §3's `NOT NULL` refuses the row regardless. ADR-0002 and ADR-0015 say the importer *reports* failed structural guards; the disposition file lets a person choose an outcome the importer cannot deliver, and they would discover that mid-import.

**Resolved by ADR-0077.** A class carries its kind; a guard class may be cleaned upstream, supplied by the mapping or excluded, and the dry run refuses `ADMIT` on it. `publish-and-import.md` §6, fifth rule.

### D193
**The actor's optional `attributes` are unreadable, readable and absent, in three documents.** ADR-0025 and `DESIGN.md` §5.8 give the descriptor optional attributes and say a guard reads four members and "the optional attributes are deliberately not readable"; `declaration-syntax.md` §8.1 agrees. ADR-0036 §5 rests attenuation on them — "attenuation is a descriptor attribute a guard reads (`amount <= actor.attributes.approval_limit`)" — and `case-study-approvals-and-bookings.md` §3 repeats the expression; ADR-0030 §1's example reads `actor.teams`. `library-api.md` §3's `Actor` has no attributes field at all. So the delegation answer of ADR-0036 has no spelling, which is the class ADR-0073 records for `clear`: a decision that promised a construct the language never had.

**Resolved by ADR-0079,** decided at the author's direction. The descriptor has no free-form attributes: a small finite fact is a capability, a fact with a value is an object the guard reads, which is what ADR-0036 §6 already gave for governed delegation. The first consumer's API keys carry a permission allowlist and no limit of any kind. ADR-0025's row is struck, ADR-0036 §5 and ADR-0030's example are annotated, and the approvals study's attenuation guard is rewritten over a `Delegation` object.

### D194
**"Mirror" now names two mechanisms with different write paths, and the model document carries neither.** ADR-0069 makes an external system that assigns a value "a mirror: an object here with an external identifier, written by the consumer on observing the event" — an ordinary type, written through transitions by a sync actor. ADR-0075 makes `mirror` a type marking whose objects are "written only by the import path" and may declare no transitions (check 53). `DESIGN.md` uses the word only in the first sense (§5.5); its model block, §5.9 and §11 do not mention the marking or staged cutover. The first consumer's customer is both: legacy-owned until its stage, and Xero-owned by design intent for ever after (ADR-0069; the walkthrough §3.2; `first-consumer-cutover.md` §3, "customers … migrate last"). If a Xero-owned type is a `mirror` in the ADR-0075 sense, it never cuts over and "import" becomes the Xero sync mechanism, which ADR-0069 did not say; if it is a type in the ADR-0069 sense, the customer changes kind at stage 7 from one mirror to the other, which nothing describes.

**Resolved by ADR-0080,** decided at the author's direction. `mirror` is the cutover marking and nothing else; ADR-0069's concept is an externally owned type, an ordinary type with an external identifier whose sync-driven transitions the sync requests. The first consumer's own Xero design decides it: `is_active` stays local, an archive in Xero must never cascade, and a Xero merge is followed by re-pointing and retiring, which is supersession, none of which a type with no transitions can do. The customer is a mirror while legacy owns it and cuts over to the Xero-synced type.

### D195
**Two version numbers share the name "declaration version".** Every type, machine, enum, sequence and evaluator carries its own version in the text (`declaration-syntax.md` §1; check 22). `of_declaration` has one row per publish with a single `version` and a `module`. `of_event.declaration_version` and `t_proposal.submitted_under REFERENCES of_declaration(version)` are publish versions; `t_<type>.type_version` is the type's; `DESIGN.md` §5.9 says "every object and event records the version of its **type**", ADR-0027 §2 says "the declaration version in force", and `library-api.md`'s `Object.declaration_version` and `declaration(type, version?)` do not say which integer they mean. The two are different numbers after the second publish.

**Resolved by ADR-0077.** "Declaration version" is the publish's number and "type version" the number in the text; objects and events record the former, the row column is renamed `declaration_version`, and `DESIGN.md` §5.9 and §14, the syntax document §1 and ADR-0056 §4 say so.

### D196
**Six API and schema shapes do not carry what the model says they carry.** `library-api.md` §6: `check` returns a `Verdict`, and `DESIGN.md` §10 says its verdict "is partial: it names the external guards it did not evaluate", which no `Verdict` member can hold, though `TransitionOffer.unevaluated` exists for the listing. `pull` returns a `Page`, and `storage-schema.md` §7 says `pull` returns the position-window bound a consumer must not acknowledge past. `history` returns `Iterator[Event]`, and §10 says it returns "events with provenance, legacy entries"; an `Event` requires `transition` and `to_state`, which a legacy entry lacks. `Event` has no `declaration_version`, `context` or `taint_version`, all of which `of_event` stores and §7 calls provenance, nor the as-of time of an external verdict that ADR-0049 records on the event; and `Event.actor: Actor` carries `capabilities`, which the event row does not store. `Request.context` is `Mapping[str, Any] | None` where §6 and ADR-0033 say a free-form string and `of_event.context` is `TEXT`. And `t_subscription` has no actor column, though delivery applies visibility "as that actor" (§7, ADR-0034 §6). `scripts/check-api-doc.py` holds the operation set against §10 and cannot see any of these, which is why they survived.

**Resolved by ADR-0077.** `check` returns `Checked`, `pull` returns `EventPage` with the settled position, `history` yields `Event | LegacyEntry`, `Event` carries the provenance the log stores and the as-of times, `Request.context` is a string, and `t_subscription` gains `deliver_as`.

### D197
**An action would clear an object's `asserted` marking.** `storage-schema.md` §5: `state_source` is "the `source` of the event that last set `state`", and "an ordinary transition afterwards sets `state_source` back to `observed`, which is right: an object whose state was asserted and has since moved through the machine normally is no longer an exception". An action is an ordinary transition that does not move through the machine. Read literally, editing a note on an asserted unit drops it out of `exceptions(type)`, which is the control ADR-0040 §6 rests on.

**Resolved by ADR-0077.** `state_source` resets only on an event that changes state; `storage-schema.md` §3 and §5.

### D198
**The id format was deferred to the storage design, the storage design did not decide it, and two guarantees now rest on it.** ADR-0018 leaves random against time-ordered open, "to be confirmed when storage is designed". `storage-schema.md` declares `id TEXT` and its §11 decides only that the directory stays. Meanwhile ADR-0038 §3 and `DESIGN.md` §6 order every cascade over a collection "in ascending object-id order" so that "a request is therefore reproducible", and `adversarial-harness.md` §4 says a run "is reproducible from those three" — seed, declaration, transcript. With random ids, which part a cascade reaches first, and so which object a failing verdict names, differs between two runs of one transcript, and the shortest-failing-prefix reduction is unsound.

**Resolved by ADR-0077.** UUIDv7, in `storage-schema.md` §2; the store takes its id source and clock as injected dependencies, and the harness says its reproducibility rests on that. ADR-0018's open item is annotated as decided.

### D199
**Check 7's stored-end clause is unimplemented, and the specification's own mirror example violates it.** `declaration-syntax.md` §3.1 says marking a stored relationship end `indexed` "is rejected rather than merely redundant (§8.1, check 7)", and check 7 lists "an `indexed` marking on a stored relationship end, which already is one". The Delivery in §2's mirror example declares `ref customer : Customer indexed`. `scripts/check-syntax-doc.py` reports the document clean and lists check 7 among the twenty-eight it does not enforce. This is the class the lesson "a specification's examples must be run against its own rules" is about, arriving in the newest example, because the check that would have caught it is one of the specified-but-unbuilt ones.

**Resolved.** The marking is dropped, and the clause is implemented in `scripts/check-syntax-doc.py` with a fixture; on its first run over the specification it reported exactly that line, which is the evidence a new check is supposed to give before it is believed.

### D200
**Eight summaries are stale again, one day after D176 corrected the last set.** "Fifty-two checks" in `DESIGN.md` line 5, `publish-and-import.md` §1, `declaration-syntax.md` §10 and `TODO.md`'s status table, where the corpus checker reports 53 and the syntax checker "25 of 53"; §10 and TODO say twenty-four implemented. `TODO.md`'s defect-repair section says the register "holds 170 entries" while its own status table says 186. README, `DESIGN.md` and `TODO.md` say "ADR-0019 to ADR-0064 … await review", omitting ADR-0074 (pending review) and the derived half of ADR-0075, and the author review queue does not list the six documents written 2026-09-09. `DESIGN.md` §3's property table still says "the one way to set state without satisfying a guard is a declared, recorded assertion", the sentence D178 corrected in §13 and the README but not here. The model block in §5 does not mention the `mirror` marking or `survives`. `case-study-payments.md` §4 opens "A counter is a non-negative integer", which ADR-0072 §5 reversed, in a paragraph that goes on to say so.

**Resolved.** Each line is corrected, and `scripts/check-corpus.py` now holds the register size, the open count and the check counts in README, `DESIGN.md`, `TODO.md`, `publish-and-import.md`, the syntax document and the register's own header against their sources, so the third recurrence fails the build.

### D201
**ADR-0075 breaks a cycle by the optionality of its edges, which answers the import question and not the stage question.** Found while repairing D191. ADR-0075 says a cycle in the reference graph forces its members into one stage "unless the cycle can be broken", and that "a cycle every one of whose edges is optional can be" by importing with those references absent and writing them in a second pass; `first-consumer-cutover.md` §2 applies this to the one cycle it found and concludes "it is not one atomic stage". But the stage rule rests on **ownership**, not on insertability: a legacy referrer cannot point at rows a migrated referent now owns whether its column is nullable or not, since the business still needs the reference filled. ADR-0077 has since removed the second pass altogether, so the mechanism the argument leaned on no longer exists. The practical plan is unaffected — the cutover document already places the whole cycle in stage 4 — so this is the reasoning, not the order.

**Resolved.** The exception is struck through in ADR-0075 with the reason beside it, in the manner the record uses for a derived statement later withdrawn; the cutover document's §2 is rewritten under the heading "one cycle, and it is one stage", and its §5, TODO.md's stage-order item and ADR-0075's consequences say the same. The stage table was already right; the reasoning now matches it. The author accepted staged cutover and will see the struck paragraph when reviewing ADR-0075.

## Found by the design review of 2026-09-23

One reviewer, reading the spine (`README.md`, `DESIGN.md`, `TODO.md`, `LESSONS.md`), the declaration syntax, the six implementation documents of 2026-09-09, ADR-0017, ADR-0038, ADR-0039, ADR-0054, ADR-0057 and ADR-0074 to ADR-0080 in full, and the case studies, the walkthrough and the remaining decisions only where a finding led. The five checkers were run and all exit clean. Two claims about database behaviour were probed rather than read, and both failed: row locking at serialisable isolation, on PostgreSQL 16.8 in a throwaway container, and how a transaction begins on SQLite 3.37.2. That makes four reasoned claims about the databases in this record, after D187 and D191, that failed the first probe pointed at them. Entries are ordered by consequence. None is repaired here; five need a ruling.

### D202
**`changed_since` over a part relationship is answered from one position per whole, so a whole with two part relationships cannot tell them apart, and the specification's own approval is invalidated by its own creation.** `declaration-syntax.md` §8.3 lets `changed_since` name "a part relationship, which means 'any change to any of those parts'". ADR-0057 answers it from an index "extended to carry, on each whole, the position of the last event on any of its parts" — one position per whole, which `storage-schema.md` §3 stores as the single column `last_part_event` and §5 lists among the indexes a guarantee rests on. An approval is itself a part of the approved object (ADR-0035). So the `Delivery` of `declaration-syntax.md` §3.2 has two part relationships, `checklist_items` and `approvals`, and its `approve` action creates an `Approval` with `at_event := this_event`. That creation is the `approve` event's child, recorded after it (`DESIGN.md` §6 steps 6 and 8), and it stamps the delivery's `last_part_event` with a position later than `a.at_event`. The guard `signed: any(a in approvals where not changed_since([approved_total, checklist_items], a.at_event))` then sees a part change after every approval that exists, including the one just recorded, and `complete_sale` can never be taken. Stamping the parent's position instead only moves the failure: each later approval still invalidates every earlier one, so an N-of-M count on a whole that names any part in its freshness test never reaches N. ADR-0057's own motivating case, a purchase order whose approvals are invalidated by an edit to its `lines`, is this shape, and the `Delivery` is the harness's fixture (`adversarial-harness.md` §3). No runtime exists, so this is derived from the three texts, not observed.

**Resolved by ADR-0082**, accepted 2026-09-23: part positions are kept per relationship in `of_attribute_write`, and `last_part_event` is retired. `DESIGN.md` §5.3 and §7 say so; `storage-schema.md` carries a notice until its tables are amended.

*As recorded when open:* The language names a relationship and the index records the whole, so one of them has to change. The smaller repair keeps the language: record the part position per relationship. `of_attribute_write (object_id, attribute)` already has that shape if a part relationship's name is written as the key, which would retire `last_part_event`. A harness case of "approve, then complete" should fail before the repair and pass after it.

### D203
**At serialisable isolation on PostgreSQL, a row lock does not make a contended row queue: the second request waits for the first to commit and is then aborted.** ADR-0039 decision 3 keeps row locks because "they make hot-row conflicts block instead of aborting and retrying, which is cheaper for the flash-sale case", and its consequences say "a popular product now queues on the row lock rather than aborting and retrying … so the failure mode is latency rather than a retry storm". `storage-schema.md` §7 says "a contended row queues rather than aborting and retrying"; `edge-cases.md` "Hot rows" says the lock "exists so that contention blocks rather than aborts"; `case-study-orders.md` §4 repeats it; and D180 resolved ADR-0039's two answers toward "queues". Observed 2026-09-23 on PostgreSQL 16.8: request A takes `SELECT … FOR UPDATE` on a row, updates it and holds its transaction three seconds; request B, a second later, issues the same `SELECT … FOR UPDATE` as its first statement. At `READ COMMITTED`, B waited and committed, and the row ended at 2. At `SERIALIZABLE`, B waited the full three seconds and then failed with `could not serialize access due to concurrent update`, and the row ended at 1. The PostgreSQL 16 manual says the same of repeatable read, which serializable builds on: a transaction that updates or locks a row modified by another transaction after it started gets a serialisation error (`transaction-iso.html`). So a hot row pays the lock wait **and** the retry, and a flash sale exhausts the retry bound into `stale`, which is the retry storm the documents say the lock prevents. Correctness is unaffected, and nothing oversells.

**Resolved by ADR-0090**, 2026-09-23: the design now says a contended row waits and then retries on PostgreSQL, row locks end the loser sooner, and retries are recorded per event to measure the cost.

*As recorded when open:*  The claim is false in five places, and D180's resolution rests on it. What the lock is for at this isolation level needs deciding: drop it, since it adds a wait and saves no retry, or keep it for a reason that holds. A real queue needs the lock taken before the snapshot exists — for instance a session-level advisory lock on objects known before the transaction opens, which in the orders case includes the stock, an input to `Order.place` — and whether that earns its complexity is a measurement. The probe belongs beside `scripts/check-schema-doc.py` wherever a PostgreSQL is available.

### D204
**Nothing says how the store begins a transaction on SQLite, and under SQLite's default deferred begin a request that reads and then writes fails with a storage fault when another request commits in between.** ADR-0039 says "SQLite serialises writers already, so this costs nothing there"; `storage-schema.md` §7 says "On SQLite, which serialises writers, the window is empty"; `adversarial-harness.md` §5 says "SQLite serialises writers already, so the racer finds almost nothing there". SQLite serialises writes. Whether a request's guard reads are serialised with them depends on how its transaction begins, and no document says. Observed 2026-09-23 with SQLite 3.37.2 through Python's `sqlite3`: A begins and reads a row, which stands for its guards; B begins, updates the row and commits; A updates the row. With `BEGIN DEFERRED`, the driver's default, in WAL mode, B committed and A's write failed with `database is locked`, which no busy timeout resolves because A's snapshot is already stale. In rollback-journal mode the deferred pair also ended with one side refused. With `BEGIN IMMEDIATE`, in both modes, B waited behind A and A committed. `library-api.md` §7 raises `StorageUnavailable` for "a transaction failed for a reason that is not a serialisation conflict", so a runtime that begins deferred turns an ordinary race into an exception rather than a retry and a verdict.

**Resolved by ADR-0090**, 2026-09-23: every SQLite transition transaction begins `IMMEDIATE`, and a busy result past the timeout is a serialisation failure, retried and then `stale`.

*As recorded when open:*  State that every transition transaction on SQLite begins `IMMEDIATE`, which is what makes "serialises writers" true of guards as well as commits, and say how a busy result that still occurs is classified. Keep the four-way probe beside the sequence probe in `scripts/check-schema-doc.py`.

### D205
**Every imported object is listed by `exceptions(type)` until it next changes state, and one imported in a terminal state is listed for ever.** Import writes every object's state through the built-in assertion with provenance `asserted` (`DESIGN.md` §11; `publish-and-import.md` §4). `state_source` holds the source of the event that last changed state and returns to `observed` only on an ordinary state-changing transition (`storage-schema.md` §3 and §5; ADR-0077 §6), and `exceptions(type)` returns every object whose `state_source` is `asserted`. So on the day of cutover the list holds the whole legacy population, and every delivered delivery, expired warranty and retired unit stays on it permanently, since nothing moves a terminal object again. A mirror's objects go back on the list with every refresh, since a mirror "is kept current by repeated import" (`publish-and-import.md` §7). ADR-0080 rejects an alternative on exactly this ground — "every customer would sit in `exceptions(type)` for ever" — without noticing that the adopted import path does it to every type. The list is the control that keeps the escape hatch reviewable (`DESIGN.md` §8 and §13; ADR-0040 §6), and drowned in the legacy population it cannot show the one repair someone made last week. A smaller edge in the same column: a mapping that moves an asserted object out of a removed state sets `state_source` to `migrated`, and the object leaves the list without having moved through the machine.

**Resolved by ADR-0083**, accepted 2026-09-23: `state_source` gains `imported`, and `exceptions(type)` reads `asserted` alone. `DESIGN.md` §8 and §10 say so.

*As recorded when open:* Import and repair are both assertions, but they are reviewed differently. An import is reviewed once, through the committed disposition file (`publish-and-import.md` §6); a repair is reviewed through this list. Recording the import's state change distinctly in `state_source`, while its event keeps the provenance `asserted` that ADR-0015 requires, would keep the list to repairs and admissions. Whether imported objects belong on the list at all is the author's call.

### D206
**The stage order counts reference edges only; the legacy system's own cross-type writes add edges the other way and put most of the operational core in one stage.** ADR-0075's rule is "nothing writes a type it does not own", and it derives the order from references alone: "a type may migrate only after every type that references it has migrated". A legacy transition that writes a second type also constrains the order, because while the first type is legacy-owned the second must be too. In the first consumer, completing a delivery marks its units sold and creates their warranty contracts, and cancelling reverts the units and voids the warranties — the evidence `TODO.md` already cites for ADR-0019. `first-consumer-cutover.md` §3 puts `warranty_contracts` in stage 3 and `deliveries` in stage 6, so for three stages the legacy completion path would create rows in a type this store owns. The write edge says a warranty contract migrates no earlier than a delivery, and its reference `warranty_contracts.delivery_id` says no later, so they are one stage. The same holds for the unit cycle of §2, which the completion writes, and so for `delivery_configurations`, which lies on the reference path between that cycle and `deliveries`. At least seven tables move together: `deliveries`, `delivery_items`, `delivery_configurations`, `robots`, `accessories`, `spare_parts` and `warranty_contracts`. The store's side has the matching constraint: check 53 forbids an owned type's outcome from reaching a mirror, so a migrated type's cascade targets must migrate no later than it. Read from the legacy registry and models at commit `4109939`; the whole graph was not recomputed.

**Resolved by ADR-0093**, 2026-09-23: the stage order counts the legacy system's writes as well as its references; the recomputation over types is the queued mapping work, and the choice of staging stays the author's.

*As recorded when open:*  Recompute the order over references plus writes. The legacy writes can be enumerated from the registry's `side_effects=` lists, and the store's from each declaration's `call` and `create` steps; the recomputation comes after the table-to-type mapping `TODO.md` already queues. The result bears on ADR-0075 itself, which kept big-bang as "the simpler path": if the core is one stage, staging buys less than §3's "only nine of the 42 components are pinned" suggests, and the author should see that before a plan is built on it.

### D207
**Erasing one object's file deletes every other object's identical file.** Files are content-addressed so that "duplicates collapse" (ADR-0017), `of_file` is keyed by the hash alone (`storage-schema.md` §6), and erasure "sets `of_file.erased_at` and deletes the content behind the hash" (`storage-schema.md` §9 step 3). Two objects that hold the same bytes — a label template attached twice, one photo attached to a delivery and to its service, a legacy photo row that was duplicated — share one row and one blob. Erasing a person's copy deletes the other object's evidence and marks it erased, even where the other attribute is not personal at all. Nothing in the record counts references to a hash, and finding them means scanning every `file` column, every set-valued side table and every event payload. Found by reading; a search of the record for deduplication, reference counts or shared files finds nothing.

**Resolved by ADR-0087**, 2026-09-23: a file's content is deleted when its last unerased reference goes, through a reference index per hash, with a pending set a sweep retries.

*As recorded when open:*  One option: erasure deletes bytes only when no unerased reference remains, which ADR-0017's sweep for unreferenced keys nearly is already, provided erasure marks the reference and not the hash. The other: references stop sharing blobs, which gives up the deduplication ADR-0017 wanted. The first keeps the design, and needs the sweep to run soon enough to meet an erasure deadline, a deployment obligation to write down.

### D208
**Erasure stops at the object's own boundary, and a person's data crosses it in two common ways ADR-0078 says erasure follows.** First, supersession. The CRM merge (`case-study-crm.md` §3) closes the losing contact as `merged_into` the survivor, and the loser keeps its own personal values and history. Erasing the survivor, the id a request for erasure will name, reaches its parts (check 39) and not its predecessors, and none of ADR-0031, ADR-0051 or ADR-0078 mentions supersession. Second, arguments. A personal input passed to a `call` or `create` on another object is recorded in the caller's event payload as well as the callee's. ADR-0078 decision 3 says a personal input "is redacted wherever it was recorded", but `storage-schema.md` §9 step 7 applies it "in step 2", to the erased object's own events. So, for instance, a conversion that creates a contact from an input email leaves that email in the converting object's history after the contact is erased. Relatedly, ADR-0078 §2 redacts proposals "whose inputs carry a personal value" without saying whose: read literally, erasing one person invalidates every pending proposal that carries anyone's personal value. ADR-0078 is one of the three decisions taken by delegation, first in the author's review queue.

**Resolved by ADR-0087**, 2026-09-23: erasure follows the supersession chain, reaches the caller's event through the cause chain and the taint analysis, and the proposal clause names whose values.

*As recorded when open:*  Decide whether erasure follows the supersession chain, which the store can walk since `superseded_by` is stored. Decide whether a callee's erasure reaches the caller's event, which it can find through `cause_position` and the flow check 10 already traces. Narrow the proposal clause to the erased person's values, and bring ADR-0078's "wherever" into line with what is decided.

### D209
**The harness's deterministic racer cannot interleave a synchronous `request()`, and the library's open question on async cites the harness the wrong way round.** `adversarial-harness.md` §4 has the racer hold several connections in one process, "no thread races anything", and "make connection B do the same before letting A write", from which "the harness needs the store's API to be synchronous". But those statements are issued inside `Store.request`, which runs to completion on its caller's thread (`library-api.md` §6), and a synchronous call cannot be stopped between two of its statements within one thread. Stopping it needs one of two things. One is a thread per request, with an injected connection whose statements wait on a barrier the harness releases, which is a hook, the thing §4 rejected as invasive, though a small one. The other is a core written as coroutines, where every database call is a suspension point that a deterministic scheduler orders in one thread. `library-api.md` §8 keeps async open and counts the harness for a synchronous core; the second option counts the other way. Either way the store must take its connection source as an injected dependency, and ADR-0077 §7 lists only the id source and the clock. Found by reading.

**Resolved by ADR-0091**, 2026-09-23: the core is synchronous and takes its connection source as an injected dependency; the harness runs each request on its own thread behind a statement barrier and releases one statement at a time.

*As recorded when open:*  Settle the async question with this in view, and add the connection source to the injected dependencies.

### D210
**The settled position has no mechanism.** `DESIGN.md` §7 and `library-api.md`'s `EventPage.settled` promise "the highest position below which no transaction is still in flight". `storage-schema.md` §7 says that what the schema owes for it is "the oldest in-flight transaction's age", and that a consumer "must not advance its acknowledged position past `head - window`", which subtracts a duration from a position. Positions are allocated when a transition begins applying (ADR-0046 §5) and committed later, and on PostgreSQL a reader computing the bound cannot see another transaction's uncommitted rows. `of_event` carries nothing, such as the writing transaction's id, from which the bound could be computed. On SQLite, with writers serialised (D204), the window is empty and the question does not arise.

**Resolved by ADR-0089**, 2026-09-23: the log is read by a settled cursor, (transaction, position) bounded by the reader's snapshot, which a probe on PostgreSQL 16 showed cannot skip a late commit.

*As recorded when open:*  Say how the bound is computed, and add what the schema needs for it. Recording the writing transaction's id on each event and reading below the oldest one still active is a common technique on PostgreSQL, and it bounds by transaction rather than by age.

### D211
**An event row is completed at commit, and the schema says no event row is ever updated.** ADR-0046 §5 says "An event's identity is allocated when its transition begins applying, and its content is completed at commit", and D187's diagnosis rests on that allocation being a write on SQLite. `storage-schema.md` §2 declares `position INTEGER PRIMARY KEY AUTOINCREMENT`, which SQLite assigns only on insert, with `to_state` and `payload` `NOT NULL`, and says "Nothing else ever updates a row of `of_event`, and nothing ever deletes one", erasure excepted. Either the event is inserted with placeholder content and updated at commit, or its position comes from somewhere other than the insert. Neither is written down, and the first makes the append-only sentence false.

**Resolved by ADR-0089**, 2026-09-23: the position is allocated first and the event row inserted once, complete; nothing but erasure updates it.

*As recorded when open:*  Say which, and correct §2 or ADR-0046 to match. It matters beyond wording if a deployment ever enforces append-only on the table.

### D212
**The publish event has no object to belong to.** `publish-and-import.md` §1 records "a publish event that is the cause of every one of those" migration events, and §3 gives each migration event "the publish event as its cause". `of_event.object_id` is `NOT NULL REFERENCES of_object(id)` (`storage-schema.md` §2), but a publish is not an object, `of_declaration` is not in the directory, and the only built-in types are `Subscription` and `Proposal` (`DESIGN.md` §9).

**Resolved by ADR-0085**, accepted 2026-09-23: the built-in `DeclarationChange` is the object a publish event belongs to (`DESIGN.md` §9).

*As recorded when open:* Either a built-in object records publishes, or a migration event's cause is the declaration version it already carries and the publish event is dropped.

### D213
**On PostgreSQL the mint's second connection can exhaust the pool it is drawn from.** `storage-schema.md` §6 and ADR-0076 allocate a sequence value on a second connection while the request's own connection holds its transaction open. If both come from one pool, a burst of concurrent creations can hold every connection, each waiting for a second that none will release, until the pool's timeout fails them all. Inferred, not probed.

**Resolved by ADR-0090**, 2026-09-23: the mint draws from a pool of its own.

*As recorded when open:*  Say that the mint uses a dedicated connection or its own pool, sized independently of the request pool.

### D214
**Three shapes still cannot carry what the model says they carry.** `Stale` is `expected: int, actual: int` (`library-api.md` §4), but `DESIGN.md` §5.5 also returns `stale` when "the transaction exhausted its serialisation retries", where no `expected_version` need have been given. `Unsatisfied` carries one `object_id`, but a `dependent` verdict names "the parts" (`DESIGN.md` §5.3) and a `delegable` one "may name a capability and, if proposable, offer a Proposal" (§5.5), and it has a field for neither. And a tool schema renders a transition's inputs as properties beside `object_id`, `expected_version` and `idempotency_key` (`renderers.md` §3), and nothing in the syntax keeps an input from taking one of those names (§9.2 reserves only `any`, `terminal` and `superseding`, and only for states, categories and transitions), so an input called `object_id` collides with the request's own field.

**Resolved by ADR-0092**, 2026-09-23: `Unsatisfied` names its objects, capability and whether a proposal is accepted; `Stale` carries its cause; a tool schema nests inputs under `inputs`.

*As recorded when open:*  Make `Stale`'s fields optional or give it a cause; give `Unsatisfied` its objects and capability; either reserve the three request field names against inputs or nest inputs under a property of their own.

## Found by the design evaluation of 2026-09-23

Found while evaluating designs against the use cases of `PRD.md`, in writing the rule for metric guards (`data-driven-engine.md` §3.5). Recorded rather than repaired: the evaluation's decisions are all proposed, and this finding is about an accepted decision outside them.

### D215
**ADR-0049 consults an external evaluator before the write transaction and never says what happens when the evaluator's argument depends on state the transaction reads or changes.** Its decision 1: "A request that names external guards consults them first, outside the transaction, then opens the transaction and evaluates everything else." An evaluator's argument is an expression over the object (`xero.invoice_valid(order_id)`), and for a cascaded transition over an object the parent's outcome reaches (`for u in units { call u.sell() }`), the argument is a value read from committed state before the transaction and possibly different inside it — a concurrent request may have changed it, or the request's own parent outcome may have written it. The verdict is then about a different object or value than the guard it is recorded against. ADR-0084 (proposed) closes the same gap for metric guards by resolving arguments before the transaction and again inside it, consulting again within the serialisation retry bound on a mismatch. Found by reading, while writing that rule.

**Resolved by ADR-0092**, 2026-09-23: an evaluator's arguments are resolved before the transaction and again inside it, and one the outcome writes is refused at publish.

*As recorded when open:*  Apply the same rule to external evaluators, and say what an argument that the request's own outcome writes means: most likely that it is refused at publish, since no consultation before the transaction can see a value the transaction has not yet written.

## Found by mapping the design against the PRD, 2026-09-23

### D216
**A read set discloses the ids of objects its reader cannot see.** ADR-0088's read set lists "every object a guard or invariant read, with the version it read", a type-scan's matches included, and `history`, `pull` and `export` return an event under the visibility of the event's own object. A reader permitted to see a delivery therefore learns the ids of the objects its guards read, whether or not they may see those objects. ADR-0030 refuses exactly that: "existence is information". PRD T5: "Visibility rules apply to every read, including datapoints and metrics." Found while mapping T5 in `traceability.md`, by reading `DESIGN.md` §6's read-set paragraph beside §5.8.

**Resolved by ADR-0095**, 2026-09-23: a read filters the read set to what the reader can see and says that something was withheld; an auditor reads as an actor that can see everything.

### D217
**A metric guard's value is not recorded on the event, only its as-of time.** ADR-0084 §6: "The value and its as-of time go on the event beside the guard's name." `storage-schema.md` §4 said the payload "holds that value's as-of time", and `library-api.md`'s `Event` had `as_of` and no field for the value. A decision over a metric could therefore not be re-evaluated from the record (PRD L2). Found while writing ADR-0095's first decision.

**Resolved by ADR-0095**, 2026-09-23: the payload holds each consulted verdict or value beside its as-of time, and `Event.consulted` returns it.

## Found by reviewing the coverage claims against the PRD, 2026-09-23

One reviewer read every passage `traceability.md` cites against every clause of the PRD requirement it claims to cover, and tried to write the use cases in the grammar. Each finding was confirmed by reading the cited text before it was repaired.

### D218
**An observation kind's personal fields cannot be erased.** `declaration-syntax.md` §6.8 allowed "A field may be `personal`", and the expansion gave a kind no `erase`, with no way to declare one. Check 39 requires "a `call` to that type's own `erase`", so a subject with an `erase` and a personal observation field could not publish, and one without could not be erased. `DESIGN.md` §8's "It reaches observations through the subject's `erase`, since they are parts" had no mechanism behind it. PRD D8. Found by the coverage review of 2026-09-23.

**Resolved by ADR-0096**, 2026-09-23: each kind expands with a generated `forget`, which the subject's `erase` runs without a step and which may be requested on one observation.

### D219
**A correction is not validated, cannot be made on a terminal subject, and cannot be made by an agent.** §6.8 defined `corrects` as "an observation of the same kind and subject" and named only the guards `recorded_by` and `subject_open`, so nothing enforced the subject. A recorder allowed on one job could name another job's FAIL and, since a corrected observation is hidden from every read, open that job's gate. `subject_open` refused every correction once the subject was terminal, and the specification's own `ServiceJob` ended in a terminal `DONE`. The observation tool in `renderers.md` §3 had no `corrects` input and `additionalProperties: false`. PRD D4, D12, UC-19.

**Resolved by ADR-0096**, 2026-09-23: a third guard, `corrects_current`; `corrects` in the tool; a correction is exempt from `subject_open` (D231).

### D220
**A metric path, an attempt's read set and a refusal's value can reveal what their reader cannot see.** Metrics applied only "the source type's visibility predicate" (`DESIGN.md` §5.12), while a dimension reaches two hops, so `by x = i.object.engineer.login` read Users the reader may not see. `library-api.md` §6 filtered "an event's `reads`" and not an attempt's. A refusal's metric value, once added, would have gone to a requester who may not see the rows it aggregates. PRD T5. The same review asked how C2's "every consumer … gets the same value" reads beside T5, which no document said.

**Resolved by ADR-0096**, 2026-09-23: a path through a hidden object yields absence, and every result says whether it is complete for its reader; ADR-0095's filter covers attempts and refusals (D230, D235).

### D221
**A refusal does not carry the value it was decided on, and the attempt log does not record it.** UC-10: "the refusal names the value and the threshold". `Unsatisfied` had no value field, and neither `Attempt` nor `of_attempt` recorded a consulted metric value or evaluator verdict, so a refused data-driven decision could not be re-evaluated from the record (PRD L2).

**Resolved by ADR-0096**, 2026-09-23: `consulted` on `Unsatisfied`, `Attempt` and `of_attempt`.

### D222
**Overrides cannot be counted per reason, or with the import's excluded.** UC-3 asks for "override counts per target state and per reason, excluding the objects placed there by the data import". ADR-0084 promised "overrides by target state and reason". `DESIGN.md` §5.12 dropped the reason, and the `.transitions` rows carried neither a reason nor a way to tell the import's events, which keep provenance `asserted`.

**Resolved by ADR-0096**, 2026-09-23: `.reason` for a declared-enum reason, `.imported`, and the standard metric per target state and reason with the import's excluded.

### D223
**Cycle time cannot be attributed to the assignee who held the work, or split by who created it.** UC-18 asks "whether cycle time differs by engineer" as a standard metric, and none was listed. The specification's own example grouped state intervals by `i.object.engineer`, the current assignee, which moves a reassigned job's whole history to its latest engineer. `created_at` was not readable, and UC-16's "created by agents" had no member holding the creator's kind, although `data-driven-engine.md` claimed one.

**Resolved by ADR-0096**, 2026-09-23: `.held(<member>)`, `.created_at` and `.created_by_kind`, and the cycle-time standard metrics.

### D224
**An occurred time has no upper bound.** Backdating was bounded only "no further back" and `occurred within` only "how far back", so a forward-dated occurred time was accepted, which falsified "so no interval is negative" and could shorten a measured lead time. PRD D5, UC-19.

**Resolved by ADR-0096**, 2026-09-23: never later than the time it is recorded.

### D225
**Permanent refusal counts are monthly and nothing reads them.** `of_attempt_rollup` was monthly, while UC-2 counts per week, and no metric source, operation or diagnostic read it: the `.attempts` source was individual rows, which are pruned. Beyond the retention period, UC-2 could not be answered. PRD T3.

**Resolved by ADR-0096**, 2026-09-23: a daily rollup per object with the verdict, written in the prune's transaction, and the `<Type>.attempt_counts` source (D230).

### D226
**Legacy intervals contradict "the log can rebuild it".** `DESIGN.md` §7, ADR-0083 and ADR-0086 said the log rebuilds the interval index and the store keeps "no projection the log cannot rebuild", while `storage-schema.md` §6 said a `legacy = 1` row is "the one kind of row the log cannot rebuild", and the harness failed any "interval the log does not reproduce". The ported reassignments N5 depends on were in conflict with the harness.

**Resolved by ADR-0096**, 2026-09-23: legacy intervals are imported history, not a projection, and the harness checks them for shape (D234).

### D227
**A failed file deletion waits on a sweep that no operation owns.** ADR-0087: "A deletion that fails leaves the hash marked pending. A sweep retries it, and the pending set is readable." Neither exists among the seventeen operations, so the sweep was either a background process that erasure's completeness depends on (PRD N2) or work nobody owned.

**Resolved by ADR-0096**, 2026-09-23: the next erasure request retries pending deletions, and `diagnostics` lists them.

### D228
**An approval publishes on the dry run's impact report, however stale.** `publish-and-import.md` §1: approval "runs step 5", and step 3, which reads the live objects, runs only in the dry run. Objects that began violating a new invariant after the report was attached were never reported to the approver. PRD F7.

**Resolved by ADR-0096**, 2026-09-23: the publish recomputes the report in its transaction and is refused if it changed.

### D229
**Four statements stale after ADR-0095, three underspecified points, and five rows citing no implementation.** Stale: `DESIGN.md` §5.11 and ADR-0082 said corrected observations are hidden "by default"; `data-driven-engine.md` §3.3 kept the superseded backdating bound; `DESIGN.md` §5.7 bound an undeclared `model :=` dimension; `library-api.md` §5 said an `Event` carries only the as-of time. Underspecified: a metric guard leaving a declared dimension unbound; check 54 not reserving `recorded_by_kind`. And the traceability rows for D7, D9, M3, M4 and V5 cited no implementing document, against the map's own definition of covered.

**Resolved by ADR-0096**, 2026-09-23: each corrected; the unbound dimension is aggregated over; the checker now requires a covered row to cite an implementing document.

## Found by the second pass of the coverage review, 2026-09-23

The same reviewer read the repairs of D218 to D229 against the findings they claimed to close, and against the rest of the PRD.

### D230
**Two repairs of D220 and D225 still let a metric reveal what its reader cannot see.** The daily rollup had no object column (`storage-schema.md` §6), so after a prune `<Type>.attempt_counts` could apply no subject's visibility, and the same definition gave a partial reader different values before and after a prune. And a guard's recorded metric value was shown to anyone who could see every current object of the metric's *source* type, while its paths could reach related types the reader cannot see. Found by the second pass of the coverage review; the first leak was introduced by ADR-0096's own first draft.

**Resolved by ADR-0096**, 2026-09-23: the rollup keeps the object; a recorded or consulted value is tested against every type the metric reads. The first remedy here for live metrics, withholding, broke M2 and was replaced (D235).

### D231
**A result on a finished subject can never be corrected.** ADR-0096's first draft kept `subject_open` for corrections, so a wrong result on a terminal subject stayed wrong for good. PRD D4 ("a mistake is corrected by a newer datapoint linked to it") has no such exception, and no revision of it was proposed.

**Resolved by ADR-0096**, 2026-09-23: a correction is exempt from `subject_open`, since it adds no new fact to a settled whole.

### D232
**An erased personal enum survives in the interval index.** `DESIGN.md` §5.2: "Every **enum** attribute … is **tracked**", and nothing forbade marking an enum `personal`. `storage-schema.md` §9 skipped `of_interval` because "an interval over a personal attribute is never kept, since only enums and references are tracked", which does not follow. The erased value stayed readable through `intervals(<member>)` and `.held`. PRD D8, UC-17. Present since ADR-0083; both passes of the first review missed it until the second.

**Resolved by ADR-0096**, 2026-09-23: erasure redacts a personal enum's values in the interval index, as in the events it is rebuilt from. A first remedy, never tracking a personal attribute, narrowed D11 and was replaced (D235).

### D233
**The standard metrics' "open" and "completion" are undefined.** Work in progress, the oldest open work, open work per assignee and cycle time at completion (`DESIGN.md` §5.12, §5.13) all need to know when work is finished. Categories are a consumer's vocabulary, and the only built-in distinction was `terminal`, which means something else: nothing further will be recorded. Yet ADR-0070's report and the observation kind's `RECORDED` state already relied on `closed` having a meaning of its own. PRD M1, M6.

**Resolved by ADR-0096**, 2026-09-23: `closed` is built into every vocabulary: work is open until it enters a `closed` or a terminal state, and completes when it first does (D235).

### D234
**Six gaps left by the first repairs.**
- The no-future bound was in `DESIGN.md` and not in the specification's §4.2, which wins where the two disagree.
- The approval re-check compared counts, so a different set of violating objects of the same size would pass.
- `.created_at` and `.created_by_kind` of a ported object reflected the import, not the legacy creation.
- An ordinary type could still declare a `created_at` of its own, shadowing the built-in.
- The harness checked legacy intervals against "the import's record", which nothing stores.
- `diagnostics(type)` was said to list pending file deletions, which carry no type and which its row did not mention.

Also, UC-3's per-reason split existed only for enum reasons, and every assertion in the specification took a free-text reason.

**Resolved by ADR-0096**, 2026-09-23: each corrected: §4.2's bound; ids compared at approval; legacy creation supplied by the mapping; the built-in names reserved by check 33; legacy intervals checked for shape; pending deletions listed through `of_file_ref`; the machine example's assertion takes an `OverrideReason`.

## Found by the third pass of the coverage review, 2026-09-23

### D235
**Withholding a metric group broke M2, leaked dimension values, and three smaller gaps.** ADR-0096's second draft answered D220 by showing a metric group only to a reader who could see every row it aggregated, and returning any other group `withheld`.
- The standard metrics group by state and week, not by whatever a reader's visibility selects, so a person or agent who could see 99 of 100 objects got nothing from any of them. PRD M2 promises metrics "under the same visibility rules as the objects they are computed from", and UC-11 held only for an agent seeing every purchase order.
- A withheld group kept its dimension values, so a group made wholly of hidden rows disclosed an assignee, a customer or a week of activity (PRD T5).
- `diagnostics` aggregated over the whole type under no visibility rule at all.
- A terminal state outside `closed` left work open forever in the standard metrics, with nothing to flag it.
- Never tracking a personal attribute, the remedy for D232, narrowed PRD D11's "every choice-from-a-list attribute" with no revision proposed.

Found by the third pass, which checked only the second round's repairs.

**Resolved by ADR-0096**, 2026-09-23: a metric is computed over the rows its reader can see, with a path through a hidden object yielding absence, and says whether it is complete; `diagnostics` follows the same rule; a terminal state counts as finished; a personal enum is tracked and redacted at erasure.

## Found by the five-slice review against the PRD, 2026-09-23

Five reviewers read the record independently: the functional and datapoint requirements, the computation and convergence requirements, trust and the first consumer, the decision record, and the documents' agreement with each other. Each finding was confirmed against the files before it was repaired.

### D236
**The flow change had states and no lifecycle, and its authority was named nowhere.** `storage-schema.md` listed `DeclarationChange` states in a `CHECK` constraint, one of them (`submitted`) mentioned by no document, and no transition, guard or capability declared them. "The drafting capability" and "the publish capability" (`DESIGN.md` §9, `publish-and-import.md` §1) were never named, so PRD F7's "who may draft and who may approve are declared" failed. Nothing enforced "a person, when an agent drafted it" beyond a column. `DESIGN.md` said approval publishes while `library-api.md` had `publish()` install an approved change; a refused publish returned the change to no defined state. A reviewer writing UC-15 had to invent four transition names and two capabilities.

**Resolved by ADR-0097**, 2026-09-23: a built-in type with `draft`, `revise`, `submit`, `refresh`, `publish`, `reject`, `withdraw` and `supersede`, `publish` being the approval, and six built-in capabilities.

### D237
**A stale flow change could reinstall text that drops a newer guard.** A change "is superseded when the installed version moves under it" (`DESIGN.md` §9), but nothing wrote `superseded`, and the publish refused only when the live-object findings changed. A change drafted against version 7 and approved after version 8 republished version 7's module and dropped version 8's guards, and the report the approver saw never showed it. PRD T1, F7.

**Resolved by ADR-0097**, 2026-09-23: `publish` requires a change drafted against the installed version, and supersedes every older open change in its transaction.

### D238
**The impact report said nothing about changed guards, and the evidence was not recorded.** Step 3 read invariant violations, removed states and invalidated proposals only (`publish-and-import.md` §1), so a new guard, or removing an `observe` marking (UC-14 to UC-15), changed which live objects could move with nothing reported. The evidence was "links, as JSON" to metrics that are computed on read, so what the approver saw was not in the record. And the drafter/approver separation compared actor ids only, so an agent drafting for Alice could be approved by Alice. PRD F7, V4.

**Resolved by ADR-0097**, 2026-09-23: the report names objects gaining or losing an available transition and those a newly enforced clause refuses; an evidence snapshot; the principal rule.

### D239
**A proposal's actor guards were re-evaluated in the model and not in the decision.** `DESIGN.md` §9: "every guard is re-evaluated at execution … actor guards included"; ADR-0036 decision 3: "Every non-actor guard is re-evaluated at execution", repeated by ADR-0044. No decision recorded the change. The ADR's reading would let an approver execute a transition they could not request themselves. PRD T1. Found by the decision-record review.

**Resolved by ADR-0097**, 2026-09-23: the model's rule is recorded, and ADR-0036 annotated.

### D240
**The standard metrics were phrases, not definitions, and some could not be written.** `DESIGN.md` §5.12 and §5.13 listed them; no document gave a name `metric()` accepts, a source, dimensions or a value, and the renderers could not list them. A refusal rate needs two datasets and a metric had one `from`; "someone other than the assignee acts" needs the actor's id, which no row carried; handoffs per object needs two levels of aggregation. PRD M1, M6.

**Resolved by ADR-0098**, 2026-09-23: the standard metrics are declarations in `declaration-syntax.md` §6.11, with combined metrics, per-object flow collections and `.actor_id`.

### D241
**A reader could not read the value a rule reads.** A guard could bind a metric's dimensions, window it and aggregate over an unbound dimension; `metric(actor, name, filter, cursor)` could do none of these, and its filter's grammar was unstated. A screen could not show the 30-day value a guard refused on. PRD C2, C3, UC-10, UC-11.

**Resolved by ADR-0098**, 2026-09-23: `metric()` takes the same arguments as a guard's reference, and its filter is an expression over the declaration's binder.

### D242
**Most sources could not be split by version, and attempts had no actor.** Rows from a type, an observation kind, labels and `attempt_counts` had no `.declaration_version`, nor did the rollup, so M3's "any metric" failed. `<Type>.attempts` exposed neither actor nor object, so UC-2's example — one agent repeating a refused request — and UC-14's "who would have been refused" could only be answered by export.

**Resolved by ADR-0098**, 2026-09-23: `.declaration_version` on every source and the rollup; `.actor_id` and `.object` on attempt rows.

### D243
**Set-valued dimensions, distinct counts and derived attributes in rows were undefined.** UC-1's "by product configuration" is a path through a set and three hops long; UC-13's "how many jobs carry the label" needs a distinct count; a derived attribute read by a metric row had no visibility rule, so UC-12's low-stock figure either leaked hidden units or varied by reader unmarked.

**Resolved by ADR-0098**, 2026-09-23: a set-valued dimension counts a row once per member, hops count from the row's object, `count(distinct …)`, and derived attributes are read under the reader's visibility and count toward `complete`.

### D244
**C2, UC-8 and UC-10 were read in a way that departs from their wording, with no revision proposed.** `DESIGN.md` §5.12 narrowed C2 to "every reader who gets a complete value" and ruled that T5 prevails over UC-10's "the refusal names the value", while `traceability.md` marked both covered. The PRD's status line says a design that finds the PRD wrong proposes a revision rather than working around it.

**Resolved by ADR-0098**, 2026-09-23: PRD §12 proposes revision 4 for C2, UC-8 and UC-10, and `traceability.md` marks the three rows `revision proposed`, a status its checker allows only for rows PRD §12 names.

### D245
**Adding a datapoint kind took two edits.** Check 54 required the subject to declare the kind's part, so adding a kind edited the subject's text and advanced its version (check 22). PRD D3: "adding a kind of datapoint is one declaration and no code".

**Resolved by ADR-0099**, 2026-09-23: `observation … on <Type> as <collection>`, and the subject is not edited.

### D246
**An observation's occurred time had two channels, no column and no verdict.** The syntax and the tool made `occurred_at` an input of the generated `record`; `library-api.md` made it a request field "only on a backdatable transition"; the observation table had no column for it, while `<Kind>.occurred_at` was a metric member. No clause named the bound, so the refusal UC-19's second route relies on could name no rule or remedy and could not be counted. PRD D5, D2, F4.

**Resolved by ADR-0099**, 2026-09-23: a request field for both, a generated guard `occurred_within`, and an `occurred_at` column on every observation table.

### D247
**Recording could not be discovered.** `availability(id)` listed only an object's own transitions and `check` needed an object id, so nothing said whether a creation — an observation, a label — was permitted. The observation tool nonetheless told agents to call `availability(subject_id)`, and put `subject_id` where `Request` has no field. PRD F3.

**Resolved by ADR-0099**, 2026-09-23: `availability(subject)` offers recording and labelling, `check` accepts a type for a creation, and the tool carries `subject` as an input.

### D248
**What recording writes to the subject was unsaid.** "Recording does not write the subject" (`DESIGN.md` §5.11), yet a later result must invalidate `changed_since([inspections])`, which reads a position stamped per part relationship, and §6 step 7 counts a destination whole as written.

**Resolved by ADR-0099**, 2026-09-23: recording stamps the collection's position and nothing else, and conflicts only with a transition that read the collection.

### D249
**An optional reference could never be cleared.** Check 17 rejected `clear` on a relationship end, and ADR-0073 said an end is cleared "by writing the reference itself" — but there is no `null` to write, and an unsupplied optional input skips its write. An assignee could never be removed, nor a binding released, and D10 and D11 could never record absence after creation.

**Resolved by ADR-0099**, 2026-09-23: `clear` reaches an optional, singular, stored `ref` end.

### D250
**A publish met live objects without recording what it did to them.** A new attribute was added "nullable, or with the declared `default`" by DDL: with a default, every live row changed with no event and replay no longer reproduced it (T3); without one, live objects lacked a required attribute (T1). The mapping forms could not supply values, map a removed enum member, or say what removing a type means, and a field added to an observation kind could never be filled. PRD F5, T1, T3.

**Resolved by ADR-0099**, 2026-09-23: DDL never writes a live row; `backfill` and `removed member` mappings applied as recorded migrations; new observation fields optional; removed types retired.

### D251
**The import had no operation and nothing limited it.** None of the seventeen operations imported, and `Request` could not carry legacy entries, intervals or creation times, so the importer either wrote tables directly — the path `DESIGN.md` §13 says voids the guarantee — or used the built-in assertion through `request`, which any holder of the deployment capability, such as a mirror's recurring refresh, could then use to set state on owned types, recorded as `imported` and hidden from `exceptions()` and the override metrics. `.imported` had no column. PRD N5, T1, T4.

**Resolved by ADR-0100**, 2026-09-23: `import_batch`, limited to mirrors and types no ordinary request has written, and `of_event.imported`.

### D252
**Pruning and archiving had no operation.** Pruning the attempt log with its rollup, and moving events to the archive, were "deployment actions" with no operation, although `DESIGN.md` §13 says anything else reaching the database voids the guarantee. PRD N2.

**Resolved by ADR-0100**, 2026-09-23: `maintain`, which changes nothing any read returns and is never needed for correctness.

### D253
**Erasure missed six copies of a person.** `of_external_id` values of a personal external identifier (ADR-0051) survived, so `lookup` still resolved an erased email; a proposal's own creation event kept its inputs; values the erased object passed down by `call` or `create` into other objects' personal attributes were not reached; corrected observations were outside every read and so outside the part's erasure; legacy payloads carried other objects' fields; and legacy creation fields were not named. PRD D8, T5, UC-17.

**Resolved by ADR-0100**, 2026-09-23: each is reached, and legacy entries keep only their own object's fields.

### D254
**Verdicts named objects their requester could not see.** `Unsatisfied.objects` and `InvariantViolated.objects` come from type-scans, which ignore visibility (ADR-0030), and only read sets were filtered, so a uniqueness conflict returned the id of an object `get` reports as not found. PRD T5.

**Resolved by ADR-0100**, 2026-09-23: a verdict names only visible objects and sets `withheld`.

### D255
**Three execution steps were missing, and one was wrong.** No step of `DESIGN.md` §6 wrote the idempotency record or discharged an admitted violation; nothing stopped a part being re-parented into a whole in a terminal state (a harness failure condition); and step 6's "any failure aborts" made an observing clause on a cascaded transition refuse, which check 57 allows on an `only via` transition. PRD T1, V3.

**Resolved by ADR-0100**, 2026-09-23: each written: the record with the event, discharge in step 7, a generated `whole_open` guard, and observing clauses refuse nothing at any depth.

### D256
**The export and subscriptions still assumed positions.** Attempt rows had no writing transaction, so they could not be paged by the settled cursor; an interval updated when it closed was never re-emitted to a consumer that had paged past it; subscription lag was `log_head - acknowledged`, which a cursor cannot compute, against an INTEGER threshold (ADR-0043). PRD M5, T3.

**Resolved by ADR-0100**, 2026-09-23: `of_attempt.txn`, intervals paged by their last-changing event, and lag as the age of the oldest unacknowledged event with duration thresholds.

### D257
**Mirror reads had no as-of time, and evaluators were not injected.** A guard reading a mirror read whatever the last refresh left, with no as-of time or bound, unlike an evaluator's verdict (`DESIGN.md` §13 listed only evaluators and metrics). The evaluators were not among the store's injected dependencies, so a harness run with an external guard could not be reproduced. PRD N2, N4.

**Resolved by ADR-0100**, 2026-09-23: `.imported_at` on every mirror object, boundable by a guard; an `EvaluatorSource` injected.

### D258
**The port and the cutover assumed more than the first consumer has.** Legacy intervals could not have gaps, though transition audit rows were not written from 2026-02-03 to 2026-07-13 (legacy commit `e675165`) and side-effect status changes were never audited; a ported reassignment lost who made it; the cutover's write edges came only from the registry's side-effect lists and missed the service layer's writes; and time-driven transitions need a scheduler the legacy system does not have. PRD N5, N2, UC-18.

**Resolved by ADR-0100**, 2026-09-23: gaps allowed and reported, `of_interval.entered_by`, write edges from every write, and a scheduler as a cutover prerequisite.

### D259
**Fourteen older decisions were contradicted by the current model with nothing marking it, and thirty back-links were missing.** Among them: ADR-0039 still said a hot row queues; ADR-0037 said the store keeps no undeclared projection; ADR-0031 deleted a file on any erasure; ADR-0032 and ADR-0021 put scoring and sums outside the store; ADR-0056 left `erase` optional; ADR-0026 said categories have no fixed member; ADR-0048 and ADR-0057 kept one part position per whole; ADR-0047 cited the wrong ADR; and `scripts/check-corpus.py` accepted any "Refined by" line as a back-link, whichever ADR it named. Found by the decision-record review.

**Resolved**, 2026-09-23: each annotated in place with the decision that changed it, the back-links added, the ADR index's status column regenerated from the headers, and the back-link check made to require the specific ADR.

### D260
**Smaller drift between the documents.** Check 11's observation exemption sat on the iterations table's row 11, not the check table's; §9.4's type production lacked `mirror` and §5.1's head lacked `backdatable within`; `mirror`, `combine`, `as` and others were not reserved; the rendered Delivery said `tracking record` against the syntax's `tracking serial`; `of_attempt.type` could not record a request naming an unknown id; a proposed creation had no target to store; `diagnostics` took no window; `Attempt` lacked the applied event and `Interval` its transition; `ReadSet` could not hold an empty type-scan; `DESIGN.md` counted five versioned kinds and three metric sources; the rendered rule set could not list standard metrics; and `check-api-doc.py` claimed to compare what it did not. Found by the cross-document review.

**Resolved**, 2026-09-23: each corrected in place, and the API checker's message says it compares operation names only.

## Found by verifying the five-slice repairs, 2026-09-23

Four of the five reviewers checked their own findings against the repairs, and wrote the use cases again.

### D261
**The import could still write an owned type nobody had created an object of.** ADR-0100 limited `import_batch` to a mirror "or while no ordinary request has created an object of it", so a cut-over type whose objects were ported and transitioned daily stayed importable until someone created one, and every newly published type until its first use; a refresh's writes were marked `imported` and so excluded from `exceptions()` and the override metrics. `ImportBatch.admitted` carried no reason, which `of_admission.reason` requires. PRD T1, T4. Found by the verification of ADR-0100.

**Resolved by ADR-0101**, 2026-09-23: the import writes only mirrors; every type is ported as one; admissions carry reasons; an erased value is never restored.

### D262
**An approval could install a report its approver never read.** `refresh` replaced the attached report and was open to the drafter, `impact_unchanged` compared against whatever report was attached at commit, and `publish` took no version, so an approver who read one report could install the impact of the next. PRD F7, T1. Found by two verification reviewers independently.

**Resolved by ADR-0101**, 2026-09-23: `publish` names the version of the change the approver read, and `refresh` advances it.

### D263
**The flow change showed what verdicts hide.** `DeclarationChange` declared no visibility, so any actor could read it, and its report's `affected` ids and its evidence's metric values disclosed what ADR-0100 withholds from a verdict. PRD T5.

**Resolved by ADR-0101**, 2026-09-23: visible to drafters and approvers only, with its ids and values filtered like a verdict's.

### D264
**Pruning had no floor.** `MaintenanceTask(name, before)` had no minimum age, so a mistaken cut-off deleted refusal records inside the retention period T3 requires, and `DESIGN.md` claimed `maintain` "changes nothing any read returns" although pruned rows leave the attempt sources. PRD T3.

**Resolved by ADR-0101**, 2026-09-23: the store is built with its attempt retention, and `maintain` refuses a prune inside it; the claim is corrected.

### D265
**Migrations could not fill a reference, and their reach was unsaid.** `backfill` covered attributes only, so a new required reference or part had no form; nothing said whether a migration reaches a terminal object, which admits no further transitions, or an observation, which D4 says is never edited — and the specification's own `removed member` example could only match terminal robots; and a `backfill` copying a personal value escaped check 10. PRD F5, D4, T1, D8.

**Resolved by ADR-0101**, 2026-09-23: migrations reach terminal objects and never observations; `backfill` fills references; a new required part on live objects is refused; check 10 covers `backfill`.

### D266
**A mirror could not be erased.** A mirror declares no transitions, `erase` included, while erasure happens only where a type declares one, so the first consumer's customer — a mirror until its cutover — could not be erased here, although the specification promised erasure "redacts this store's copy". PRD D8, UC-17. Present since ADR-0075; found by the verification of the first consumer's use cases.

**Resolved by ADR-0101**, 2026-09-23: a mirror may declare `erase`, and the import never rewrites what it erased.

### D267
**Four standard metrics counted the wrong thing.** Most counted the import's own events, so every ported closed job completed in cutover week and the importer counted as a non-assignee; a span still open on a finished object — an engineer named on a closed job — grew with `now` for ever, and so did time in a final state; no standard metric named the jobs that changed hands more than once (UC-18); and most declared neither version nor actor kind as a dimension, while a combined metric had no binder to filter by (M3, M4). Also `.returns` counted an `act` as rework, `avg`'s type was unstated, and whether an unwritten reference has an interval from creation was unsaid. PRD M1, M6, M3, M4, UC-16, UC-18.

**Resolved by ADR-0101**, 2026-09-23: the import's events are excluded, finished spans clipped, every standard metric carries `version` and `actor_kind`, two per-object metrics name the objects, and the definitions are tightened.

### D268
**Residues of the repairs.** `whole_open` on every transition writing an owner would have refused an observation's correction on a finished subject; `of_migration` could hold neither new mapping; the state was a tracked member in §6.9 and not in §8.3, on which `oldest_open` depended; `.open` and `.imported_at` had no spelling or reservation; §6.11 said its definitions were checked when no checker read them; `TransitionOffer` could not tell two kinds' `record` offers apart; `check` could not test an occurred time; `draft` had no inputs for its evidence; `Event` lacked `imported` and `Attempt.type` could not be absent; legacy intervals reused a shape needing fields a port cannot know; a label's note survived in its own event; and several statements and headers had drifted. Found by the verification reviewers.

**Resolved by ADR-0101**, 2026-09-23: each corrected; the standard metrics are instantiated as a checked block.

## Found by verifying ADR-0101's first draft, 2026-09-23

### D269
**Porting every type as a mirror contradicted check 53, so wholes, parts, families and datapoints could not be ported.** ADR-0101's first draft limited the import to mirrors and said every type is ported as one, while check 53 refused a mirror that takes part in `extends` or composes with a `part`/`owner`, and an observation kind cannot be a mirror. So no delivery with its checklist items and approvals, no family member, and no legacy datapoint could be ported by any path. PRD N5, D6. Found independently by three verification reviewers.

**Resolved by ADR-0101**, 2026-09-23: mirrors may compose with and extend each other, check 53 refuses only a mix, and the import writes the observations and labels on a mirror's objects.

### D270
**An approval's version was optional, and a publish had no verdict.** `publish(…, expected_version: int | None = None, …)` let an approver omit the version and meet the race it was added to prevent, and `publish` returned only a `PublishReport`, which could carry neither the `stale` refusal nor the named refusal clauses nor a `withheld` flag. PRD F7.

**Resolved by ADR-0101**, 2026-09-23: the version is required for any publish but a dry run, and `publish` returns a `PublishResult` with the verdict beside a report that carries `withheld`.

### D271
**A value written after an object first closed had a negative duration.** A current span on a finished object ran to the object's first completion, so on an object kept in a `closed`, non-terminal state for later records — as the specification advises — or reopened and closed again, a span beginning after that point ended before it began. PRD D11.

**Resolved by ADR-0101**, 2026-09-23: a current span on an object now in a `closed` or terminal state runs to its entry into that state only if it began before it.

### D272
**A reader's metric collapsed its groups, and the per-object metrics were not aggregates.** `metric()` aggregated over every dimension the reader did not bind, so `handoffs_by_object` returned one value unless the reader already knew each job's id, and UC-1's "which states hold work longest" took a call per state. The two per-object metrics' values were row expressions, not aggregates over the group. PRD UC-18, UC-1.

**Resolved by ADR-0101**, 2026-09-23: a reader keeps every declared dimension by default and may name fewer with `keep`; only a guard aggregates over what it leaves unbound; the values are aggregates.

### D273
**A publish's migrations were counted as flow.** Migration events carry provenance `migrated` with the publisher as actor, and ADR-0101 lets them reach terminal objects, but no row member marked them and the standard metrics excluded only the import, so a state mapping or a `backfill` inflated throughput, rework and cycle time and counted the publisher as a non-assignee. Also: stale "single carve-out" and "no transitions" statements about erasure and mirrors, "tracked from its first write", an interval row opened only on a write, a `LegacyInterval` with no actor kind, an evidence reference with no shape, the live-offer example without `creates`, and a misplaced clause about `avg`. PRD M1, M6.

**Resolved by ADR-0101**, 2026-09-23: `.migrated` is a row member and every standard metric over transitions excludes it; the statements and shapes are corrected.

### D274
**Observations on a mirror contradicted check 53, and four residues.** ADR-0101 let the import write the observations and labels on a mirror's objects, but an observation kind expands into an owned type whose `owner subject` pairs with the mirror, which check 53 as worded refuses; and nothing said whether an ordinary request may record or label on a mirror's object, which would give the mirror's collection two writers. Also: a span beginning after an object closed still accrued time; §2 still said a mirror "neither extends nor is extended"; the standard metrics' `version` and `actor_kind` were said to be left unbound by a reader, which now keeps every dimension; ADR-0098 §3 still described a read as aggregating unbound dimensions; a ported observation had no occurred time; and the `publish` bullet omitted the `may` clause. Found by the fourth verification pass, three reviewers naming the first independently.

**Resolved by ADR-0101**, 2026-09-23: an observation kind's collection on a mirror is exempt from check 53, and a generated `subject_owned` guard refuses a `record` or `label` request on a mirror's object; no span accrues on a finished object; the wording, annotation and shapes are corrected.

## Found by auditing production against the design, 2026-09-24

Four read-only audits of the first consumer's production code, one per slice, compared every rule they found with the design (`first-consumer-audit.md`); writing the unit's full lifecycle as a module ([`unit-journey.md`](unit-journey.md)) found the rest. Each entry below was re-verified against both repositories before it was recorded.

### D275
**A duration cannot be divided by a duration, so a utilisation cannot be declared.** The first consumer's leasing decision asks first how much the pool was used. Both halves are declarable as metrics — the time units spent on loan and the time they spent in the pool (`unit-journey.md` §2) — but not their ratio: `declaration-syntax.md` §8.3 allows `/` only with a scalar on the right and names no conversion from a duration to a number, and a combined metric's value is arithmetic over its parts. Every share of time — utilisation, the fraction of a job's life spent waiting, on-time share by duration — meets the same wall.

**Resolved by ADR-0103**, 2026-09-24: a quotient of two durations, or of two amounts of one currency, is a `decimal(19,6)`; `unit-journey.md` declares `pool_utilisation` per model over the whole history. Per month it is not declarable, since a metric buckets a span by when it began (D287, `edge-cases.md`).

### D276
**What an unknown filter does inside an aggregate or a loop is unsaid.** `declaration-syntax.md` §8.2 defines `unknown` for operators and for the four places a whole expression is evaluated — a guard, an invariant, a visibility predicate, a derivation — but not for the `where` of an aggregate or of a `for`, which is evaluated once per element. So `none(s in slots where s.role == Role.PRIMARY and not s.filled)` with an absent `role` either counts the slot or does not, and nothing says which. Production decides it one way: a slot with no role never blocks completion.

**Resolved by ADR-0103**, 2026-09-24: in a metric's filter or an outcome's `for`, an element whose filter is unknown is not selected, as SQL's `WHERE` leaves out a row; inside a guard, an invariant, a visibility predicate or a derivation it leaves the aggregate unknown, so a guard fails closed (D284). Production's slot rule is written with a presence test, and the publish report lists every guard and filter that can be unknown through an optional it does not test.

### D277
**Idempotency records have no operation that removes them.** ADR-0100 §2 holds that nothing writes the database but the nineteen operations, and `maintain` offers two tasks, pruning attempt rows and archiving events. The idempotency record written with every keyed request (DESIGN.md §6 step 2) has neither a task nor a retention the store is constructed with; `storage-schema.md` ("Still open") leaves its retention a number to measure, which nothing could then apply. Production has the same hole and a script for it: its keys "accumulate forever unless pruned", and a maintenance script prunes them when someone runs it.

**Resolved by ADR-0103**, 2026-09-24: `maintain` gains `prune_idempotency(before)`, refused inside the idempotency retention the store is built with; a retry with a pruned key is a new request.

### D278
**Check 15 makes a closed state need an exit that §4.2 calls optional.** `declaration-syntax.md` §4.2 advises an object that is finished but must still accept records to sit in "a `closed` state that is **not** terminal, with a genuinely final state after it if one is needed". Check 15 refuses any non-terminal state with no outgoing `do`, so the final state is never optional. Production lets a retired unit be edited and relabelled with no way out of `RETIRED`; here that needs an invented exit, or `RETIRED` stays terminal and loses the edits, as `unit-journey.md` chose.

**Resolved by ADR-0103**, 2026-09-24: check 15 exempts a `closed` state, which is finished work and may end a lifecycle; `unit-journey.md`'s `RETIRED` is closed and takes relabels, as in production.

### D279
**The record says the first consumer keeps no stock level, and it does.** `edge-cases.md` ("A consumer that maintains a counter") says the first consumer "stores no stock level at all", and `declaration-syntax.md` §11 question 10 defers the counter as "unexercised by the consumer the design was drawn from". Production decrements `Accessory.quantity` when a service consumes accessories and clamps it at zero, on a serial-tracked row, which check 31 refuses a `counter` on.

**Resolved by ADR-0103**, 2026-09-24: `edge-cases.md`, question 10 and every other statement that the first consumer stores no stock level are corrected; the design would model a bulk lot as a `tracking quantity` type with a counter and `nonneg`, declared by the table-to-type mapping, and production's clamp at zero would become a refusal.

### D280
**The walkthrough has drifted from the grammar and from production.** `first-consumer-walkthrough.md` §2.3 guards `retire` on `actor.role == ADMIN`, which ADR-0079 replaced by a capability; its §5 has `flag_missing` leave a unit in `PROCUREMENT` and a commit loop that fills pegs, where production cancels a missing unit and has retired the commit-time fill.

**Resolved in place**, 2026-09-24: the guard reads `actor.has(ADMIN)`, and §2.1 and §5 point to `unit-journey.md`, which is read against production as it now is.

### D281
**The syntax checker refused two legal forms.** A machine's `clear` of a reference it `requires` was reported as an undeclared name (check 19), since the check looked for the name among the machine's own members, which a machine has none of; and a dataset row's `.object` was counted as a dimension hop (check 56), where §6.9 says it is not one. Neither form appears in the specification's examples, so its clean runs never exercised them. `unit-journey.md` uses both.

**Resolved in place**, 2026-09-24: a machine's `clear` is held to its requirement being an optional, singular reference or attribute (a new fixture for check 17), each binder's end still being checked when the machine's transitions are analysed as the binder's; `.object` on a dataset row is not counted. Both were probed in each direction.

## Found by reviewing the design against the PRD with the unit's journey, 2026-09-24

### D282
**The unit's journey broke UC-6: its receipt could not be backdated.** The specification's unit had `receive … backdatable within 2 days`. `unit-journey.md` made `receive` `only via Shipment.receive_unit`, as production reaches it only through the shipment, and check 58 rightly forbids the marking on an `only via` transition. The parent `receive_unit` was not backdatable either, so a receipt recorded the morning after ended the unit's time in `PROCUREMENT` when it was recorded, which UC-6's acceptance refuses.

**Resolved by ADR-0103**, 2026-09-24: `Shipment.receive_unit` is `backdatable within 2 days`, and the unit's `receive` records its parent's occurred time (ADR-0095).

### D283
**The checker counted an action as a way out of a state.** Check 15 says "an `act` is a self-transition and does not count as outgoing, and being an `assert` target does not count as reached". `scripts/check-syntax-doc.py` added every `act`'s state to both the outgoing and the reached sets, treated `at any` as a from-state list, and counted an assertion's targets as reached, so a live state with only an action, or reached only by an override, passed. Every document stayed clean once it was corrected, so no example had relied on it; a live state with only an action, and a state reached only by an assertion, are now check 15 fixtures.

**Resolved in place**, 2026-09-24.

## Found by verifying ADR-0103's first draft, 2026-09-24

An independent reader checked the first draft against the PRD, the rest of the record and production's code; each finding below was re-read at its cited lines before it was recorded.

### D284
**An unknown filter satisfied an exclusion in a guard.** The first draft made every element whose filter is unknown unselected, in guards as elsewhere. D20 was resolved by making a guard over an erased value fail (ADR-0047): `none(a in approvals where a.approver == actor.id)` over an erased approver is unknown and refuses. Under the draft, that element would be skipped and the guard would pass, restoring self-approval by an erased person. The production rule it was written for — a slot with no role never blocks completion — did not need it, since a presence test makes the filter definite.

**Resolved by ADR-0103**, 2026-09-24: an unknown filter selects nothing only in a metric's filter and an outcome's `for`; inside a guard, an invariant, a visibility predicate or a derivation it leaves the aggregate unknown.

### D285
**The draft withheld who acted more strictly than production, and left the assignment metrics incomplete.** It declared `actors visible when actor.has(AUDIT_VIEW)`, on the audit's reading that production shows its audit trail only to administrators. Production shows each record's activity, with usernames, to anyone who may view the record, under a permission every human role holds, and `created_by` on every record; `AUDIT_VIEW` gates only the cross-record trail. The rule would also have made `acted_by_non_assignee` and every metric comparing identities incomplete for ordinary readers, against M2 and M6, and still left identities readable through intervals, legacy payloads, subscriptions and attributes copying an actor's id.

**Resolved by ADR-0103**, 2026-09-24: withdrawn. Who acted is shown to every reader of the object, as production shows it, and the cross-record trail is the export and `pull`, served from routes the consumer authorises.

### D286
**The draft's serial had no port path and no rule for an absent maker.** Nothing advanced the store's sequence past production's, so the first serial minted after cutover would collide with a ported one and be refused by `unique`. Production drops the maker's segment where a model has no manufacturer, which is nullable, and the draft said nothing about an absent placeholder or where `maker_code` comes from.

**Resolved by ADR-0103**, 2026-09-24: an import batch carries each sequence's high-water mark, which the store raises the sequence to; `[ … ]` omits a segment whose placeholder is absent, and an optional attribute may be named only inside one (check 44); `RobotModel.maker_code` is optional and filled by the port with production's derivation.

### D287
**The draft's monthly utilisation divided the wrong numbers.** Both of its metrics bucketed a span by `month(i.entered_at)`, so a unit that joined the pool in January put all its pool time in January, and a loan in March was divided by March's pool time, which could be zero or smaller than the loan.

**Resolved by ADR-0103**, 2026-09-24: `pool_utilisation` is per model over the whole history, and apportioning a span across buckets is recorded as a known limit.

### D288
**Residues of the draft.** It did not say how `requests by` treats a proposal's approval, the request an approval executes, `publish`, the agent's tool schemas, or `check` and `availability`; it claimed the rule matched production, which asks for the key only on an agent's POSTs; it asserted a bulk-lot type the record does not declare; it called a shipment past its eta production's "procurement overdue", which is an order past its expected arrival; the new vocabulary had no check; the promised report of unknown filters, §8.3's division bullet, the maintenance prose, the key's terminology, three ADR back-links, three statements that the first consumer keeps no stock, ADR-0102's context and several counts were not brought into line; `length` in an indexed derivation needed an indexed attribute, and NUL would have counted differently on the two backends.

**Resolved by ADR-0103**, 2026-09-24, and in the documents it names.

## Found by an operations review of the worked example, 2026-09-24

### D289
**A unit bought out of a lease could not be serviced for its buyer.** `ServiceJob.open` in `unit-journey.md` accepted a sold unit only if `robot.binding.customer` was the job's customer. A lease-to-own conversion leaves the unit bound to the internal delivery that put it in the pool, so the buyer of a converted unit would have been refused, `theirs`, when asking for a repair on their own robot. Found by a reader with no context, briefed as an operations manager, who asked whether a lease buyer could get a warranty repair (`flow-review.md`).

**Resolved in place**, 2026-09-24: the unit records its buyer in `sold_to` on every route into `SOLD` and clears it on every route out, and `theirs` compares against it.

## Found by reviewing the whole record against PRD revision 5, 2026-09-24

Five readers, one slice each — flows and trust; data, formulas and metrics; logic, convergence and the non-functional requirements; every use case end to end; and the record's coherence as one text — read the whole record against PRD revision 5 after it was made to agree with itself. They reported ninety-one findings; after deduplication, and after each was re-read at its cited lines, these sixty-four stand. The two that depend on production's behaviour, D345 and D346, were confirmed in its code at `4109939`.

### D290
**The core kept a push delivery worker, against N6 and UC-20.** `DESIGN.md` §2 said "a deployment becomes a service when it adds a delivery worker for push subscriptions", and §7 drew the worker posting to a subscription's endpoint; ADR-0043 called it "part of an ObjectFlow deployment". ADR-0104, accepted by the author, says the engine contains "no notifier … no reaction to its own events", and UC-20's acceptance says it "sends nothing". The worker also wrote `last_error` and `last_error_at` (`storage-schema.md` §6) through none of the six operations `DESIGN.md` §13 calls the only writes. Found by slice 1 (flows and trust).

**Resolved by ADR-0105**, 2026-09-24: the core delivers by `pull` alone; posting to an endpoint is an upper-layer relay; the subscription loses its endpoint and `deliver_as`, and its position the error columns.

### D291
**Subscription and Proposal had no declared authority, and a proposal no visibility.** The built-in capabilities (`DESIGN.md` §9) gated no subscription creation, `acknowledge` or proposal rejection; `deliver_as` let a subscription be delivered as any descriptor; and `t_proposal` showed its target's id and inputs to readers who cannot see the target, the defect D263 repaired for `DeclarationChange` alone. Anyone could therefore acknowledge another's cursor past events it had not handled, against L6. Found by slice 1.

**Resolved by ADR-0105**, 2026-09-24: `OF_SUBSCRIBE` gates creating a subscription, which names the one reader who may pull and acknowledge it; a proposal is visible to its proposer and to whoever can see its target, its proposer may withdraw it, and whoever passes the proposed transition's actor guards may reject it.

### D292
**An empty store could not install its first declaration, and the built-ins were unversioned.** A publish is a request on a `DeclarationChange` "drafted against the installed version" (`DESIGN.md` §9), and `base_version` references `of_declaration` (`storage-schema.md` §6), which a new store had no row in; `DeclarationError` meant "none installed" (`library-api.md` §7). Separately, the standard metrics, the `label` kind and the built-in capabilities belonged to no declaration version, so an engine release could change what a recorded event's metrics meant with no publish, against PRD §5's flow, "versioned together". Searched for "version zero", "bootstrap" and "first publish": nothing defined it. Found by slices 1 and 3.

**Resolved by ADR-0105**, 2026-09-24: a store is created at declaration version 0 holding the built-ins; the first change is drafted against it; each version records the built-in module it was published with.

### D293
**A migration was called an assertion, was never checked against the invariants, and "or admitted" had no form.** `DESIGN.md` §3, §8 and §13 and the harness called migration a use of the built-in assertion, while the schema recorded it `migrated`, without a reason, and `override_counts` excluded it (`declaration-syntax.md` §6.11). PRD F2 names a flow change's mapping as a route of its own. Nothing said whether a mapping's writes are checked against the invariants, so a `backfill` onto a `unique` attribute would either fail at publish, unlike its dry run, or break T1. `DESIGN.md` §5.9 said a new invariant is "resolved by a mapping or admitted", and no mapping form admitted anything. And `state_source` listed `migrated`, which the rule that a migration leaves it alone meant was never written. Found by slice 1.

**Resolved by ADR-0105**, 2026-09-24: a migration is F2's third route, authorised by the publish's approval; the dry run and the publish check every invariant over what mappings write; `admit <Type>.<invariant> because "…"` is the admission form, an override; `.overrides` marks every override; `migrated` leaves `state_source`.

### D294
**Erasure changed other objects with no event, and a sync could write an erased value back.** `DESIGN.md` §8 and `storage-schema.md` §9 step 12 said erasure "erases what flowed from it into other objects' personal attributes, in those events and on those objects", with no event on those objects and no version advance, so a subscriber never saw the change and a stale `expected_version` passed; and `DESIGN.md` said an erasure's admission "exists only where a type declares `erase`", which those objects' types need not. Separately, only the import was barred from writing an erased value (ADR-0101); the first consumer's Xero sync, an externally owned type's transition (ADR-0080), could restore one. Found by slices 1 and 4.

**Resolved by ADR-0105**, 2026-09-24: every object an erasure redacts gets an `erased` event and a version advance; the generated guard `not_erased` refuses any request writing a personal attribute of an object whose erasure is recorded.

### D295
**Only an unsatisfied verdict carried a remedy class.** `library-api.md` §4 gave `Stale`, `NotFound`, `NotRequestable`, `OverLimit` and `InvariantViolated` no remedy, and `DESIGN.md` §5.5 said "an unsatisfied verdict's remedy class"; PRD F4, a Must, asks every refusal to say what to do next, and attempt rows for those verdicts carried none. Found by slice 1.

**Resolved by ADR-0105**, 2026-09-24: every verdict carries a remedy class, fixed per kind of verdict, and `of_attempt.remedy` is always set.

### D296
**A refusal decided on a request value could not be re-evaluated from its record.** An attempt row held the failing clause's read set "and never the inputs" (`DESIGN.md` §6). The read set records identities and versions, so a refusal whose clause read a scalar input or the request's `occurred_at` could not be re-evaluated, which PRD L2 requires of every decision "for as long as that record is kept", and which ADR-0088's own rejected alternative names: "the inputs are what is not recorded". Found by slice 3 (logic and non-functional).

**Resolved by ADR-0105**, 2026-09-24: an attempt records the non-personal inputs and the occurred time its failing clause read, and names personal ones as withheld; the harness fails a refusal that does not re-evaluate.

### D297
**An upper-layer application's reason had no field.** UC-20 and ADR-0104 record an application's actions "with its reason"; a request carried only `context`, "naming the route it came by" (`DESIGN.md` §6), and ordinary transitions take no reason input. Found by slices 1 and 4.

**Resolved by ADR-0105**, 2026-09-24: `context` is the caller's statement of why and by which route, recorded on the event and the attempt row.

### D298
**A late or stopped scheduler misdated time-driven transitions for good.** A time-driven transition such as a warranty's `expire` is requested by a scheduler above the store (`DESIGN.md` §7), and no such transition was backdatable, so while the scheduler was late or stopped its occurred time was when it finally ran, and time in the earlier state was overstated permanently. `first-consumer-cutover.md` §4 said so for warranties; UC-20 says stopping the application "loses nothing from the record". Found by slices 3 and 4.

**Resolved by ADR-0105**, 2026-09-24: a time-driven transition may be `backdatable within` the tolerated delay, and the scheduler supplies the deadline it read as the occurred time.

### D299
**A tracked member added by a publish had no intervals.** `storage-schema.md` §10 said a new tracked member needs "no DDL; its intervals are rebuilt from the log", while `DESIGN.md` §5.2 said every tracked member has an interval from its object's creation; the publish wrote no interval rows and no operation rebuilt them, so `entered_at(member)` was unknown for every live object and ageing queries never found them. Found by slice 3.

**Resolved by ADR-0106**, 2026-09-24: a publish that makes a member tracked opens its current interval for every live object at the publish event, which the fold reproduces; time before it is reported as a gap.

### D300
**Gaps in legacy history were promised as "incomplete" with no mechanism, and `.created_at` was undefined for a backdated or ported creation.** `DESIGN.md` §11, `publish-and-import.md` §4, `first-consumer-cutover.md` §4 and ADR-0100 promised that a metric covering a gap "counts it as unknown time and reports as incomplete"; `complete` was defined by visibility alone (`DESIGN.md` §5.12, `library-api.md` `MetricPage`), and a gap is an absent row, so a reader who sees everything was told `complete` over the first consumer's five-month audit hole. `.created_at` was "taken from its creation event", which carries two times, while standard metrics subtract it from occurred times. Found independently by slices 2, 3 and 4.

**Resolved by ADR-0106**, 2026-09-24: each object records `recorded_from`; the mapping declares silent spans; every metric row reports `gaps`, and the page `history_complete`; `.created_at` is the creation's occurred time.

### D301
**The port split every current stay in two, and a mirror's refresh lost who and when.** The import wrote the last legacy interval ending at the import and the recorded one beginning there (`DESIGN.md` §7, §11; `library-api.md` `ImportedObject` had no current entry time), so `entered_at(state)` returned the import time for every ported object, `oldest_open` restarted at cutover, and `handoffs_by_object` and `returns_by_object`, which count intervals, gave every ported job an extra handoff. A refresh of a mirror had no rule, so a reassignment made in the legacy system while the type was a mirror was dated at the refresh and attributed to the importer. Found by slice 4 (use cases).

**Resolved by ADR-0106**, 2026-09-24: an imported object carries `entered` per dimension, and the import's event opens the current interval then; a refresh carries the same and the intermediate values; a write that leaves a tracked value unchanged opens no interval.

### D302
**A derived attribute reading other objects had no visibility rule under `get` and `query`.** `DESIGN.md` §5.12 and `declaration-syntax.md` §6.9 said a derivation a metric row reads is evaluated under the reader's visibility; nothing covered `get` or `query`, and `Object` carried no completeness mark, so a per-model stock count either counted hidden units (T5) or varied by reader unmarked (C2). Found by slice 2 (data and metrics).

**Resolved by ADR-0106**, 2026-09-24: a reader reads such a derivation over what it can see, and `Object.partial` names it where that is not everything; a guard reads it over everything.

### D303
**Override counts per reason existed only for enum reasons, and admissions were not counted.** `declaration-syntax.md` §6.9: "`.reason` is an assertion's `reason` input where it is a declared enum"; check 29 required only that a reason exist. PRD M1, revision 5, asks for override counts per reason without declaring any. And `DESIGN.md` §8 called erasure's admissions overrides while `override_counts` counted `t.asserted` only. Found by slices 1 and 2.

**Resolved by ADR-0106**, 2026-09-24: check 29 requires an enum reason, with a fixture; `.overrides` counts every admission as well (ADR-0105).

### D304
**A metric could read a personal value, so erasure changed counts.** A personal value "may be counted" (`declaration-syntax.md` §6.9, `DESIGN.md` §5.12), and nothing forbade one in a filter or `count(where …)`: `count(where l.note is not null)` falls when `forget` redacts a note. UC-17 says metrics built from erased datapoints "keep their counts". Found by slice 4.

**Resolved by ADR-0106**, 2026-09-24: a metric reads no personal value anywhere; check 56 enforces it, with a fixture.

### D305
**A declared combined metric could not be split by version or actor kind, and silent legacy rows took the importer's kind.** Only the standard metrics had `version` and `actor_kind` (`declaration-syntax.md` §6.11), and ADR-0101 noted "a combined metric has no binder to filter by", so `delivery_refusal_rate` could not be split as UC-16 asks of every metric. A legacy row whose record named no actor took the importer's kind, filing legacy work under `service`. Found by slice 4.

**Resolved by ADR-0106**, 2026-09-24: every metric has both dimensions from its rows, passed through by `combine`; a silent legacy row has the kind `unknown`.

### D306
**Cancellations counted as completions, and reopened work was undefined.** `.completes` marked "the transition that first" enters a closed or terminal state, so `throughput` and `cycle_time_by_assignee` counted `ServiceJob.cancel` into the closed `CANCELLED`; `.open` was "true until" such an entry, undefined after `reopen` or `Robot.accept_return` left a closed state, and a second completion was never counted. Found by slice 4.

**Resolved by ADR-0106**, 2026-09-24: `.open` is read from the current state; every entry from an open state into a closed or terminal one completes; throughput and cycle time carry the state entered.

### D307
**Percentiles and buckets differed by backend.** `data-driven-engine.md` §3.4: nearest rank on SQLite, "and PostgreSQL has `percentile_cont`", which interpolates; a metric guard near its threshold could pass on one backend and refuse on the other, and SQLite is the harness's reference for four behaviours. The start of a week and a bucket's time zone were left to the database. Found by slice 3.

**Resolved by ADR-0106**, 2026-09-24: nearest-rank on both, `percentile_disc` on PostgreSQL; median is the fiftieth percentile; ISO weeks from Monday; every bucket in UTC; a probe of both backends is recorded as owed.

### D308
**`.held` on a transition was ambiguous, and "acting" undefined for recordings.** `.held(<member>)` was "the value … when … the transition happened" (`declaration-syntax.md` §6.9), which does not say before or after the transition's own write, so a reassignment could be attributed to either engineer; and whether recording an observation counts as acting on the object was unstated. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: `.held` is the value before the transition's writes; acting means requesting a transition; a recording is counted by its kind's recorder.

### D309
**`avg` of a duration lost its unit.** `declaration-syntax.md` §6.9: "`avg` yields a `decimal`", so an average duration compared against `10 days` would not type. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: `avg` keeps its body's type.

### D310
**The unknown-filter rule missed a reader's filter and a row's own collections.** ADR-0103's rule, that an unknown filter selects nothing, covered a metric's `from` and `count(where …)` (`declaration-syntax.md` §8.2) and not a reader's `filter` to `metric()` or an aggregate over a row's own collections inside a value. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: both are added to §8.2's table.

### D311
**The export could not read the permanent refusal counts or labels.** `export`'s sources were the log, a type's intervals, transitions and attempts, and observation kinds (`DESIGN.md` §10, `library-api.md` §6), so after a prune the refusal history could not leave the store (PRD M5), and labels were not named. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: `<Type>.attempt_counts` and `<Type>.labels` are export sources.

### D312
**A formula over one object's own flow data could be written only as a metric grouped by object.** A derivation could read only `entered_at` and `time_in` of its own intervals (`DESIGN.md` §5.7, check 58), so handoffs on one job existed only as `handoffs_by_object`, a metric grouped by object. PRD C1 calls a formula over one object a derived datapoint. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: a derivation may aggregate over `this.intervals(…)` and `this.transitions`, is never indexed, and no invariant may read one that reads the clock.

### D313
**Three limits were unstated: label names, labels' occurred time, multi-choice attributes.** A label's `name` is user-typed free text that erasure does not reach (`declaration-syntax.md` §6.8, `storage-schema.md` `t_label`), not among `DESIGN.md` §8's known limits; "a label's occurred time is its recorded time" was stated bare, though D5 asks every datapoint to distinguish the two; and a set of enum values is not tracked (`storage-schema.md` `of_interval` holds one value) while `DESIGN.md` §13 named only sets of references. Found by slice 2.

**Resolved by ADR-0106**, 2026-09-24: each is stated with its reason in `DESIGN.md` §5.11 and §13, and PRD §12 proposes D11's wording for the third.

### D314
**Pruning lost who a rule on trial would have refused.** The rollup keeps the actor's kind and not its id (`storage-schema.md` §6), and `maintain(prune_attempts)` ignored whether an observing clause was still on trial, so UC-14's "who would have been refused" was lost at the first prune during a trial. Found by slice 3.

**Resolved by ADR-0106**, 2026-09-24: the prune keeps a would-be refusal while its clause is still observing.

### D315
**The writing transaction was typed TEXT, so a cursor ordered it as text.** `of_event.txn` and `of_attempt.txn` were `TEXT` (`storage-schema.md` §2, §6), and the settled cursor orders by `(txn, position)`; as text `'10'` sorts before `'9'`, so a cursor would skip or reorder events once the counter crossed a power of ten, breaking L6 and M5's export. Found by slice 3.

**Resolved in place**, 2026-09-24: `INTEGER` on SQLite, `xid8` on PostgreSQL, and the reason stated beside the column.

### D316
**The refusal rollup could not hold an attempt with no type.** D260 made `of_attempt.type` nullable for a request naming an unknown id, but `of_attempt_rollup.type` stayed `NOT NULL` with no default and in the primary key (`storage-schema.md` §6), so pruning a day that held one would fail or drop its count, against "a count is never lost". Found by slice 2.

**Resolved in place**, 2026-09-24: `type` defaults to `''`, and such a count is visible only to a reader who sees every object.

### D317
**The release map contradicted PRD §10 revision 5.** `data-driven-engine.md` §9 put L2, C3, C6, M3 and M4 in release 2 and `DeclarationChange` and all of `diagnostics` in release 3, while PRD §10 revision 5 schedules L2 for recorded datapoints, L6, and C3, C6, M3 and M4 as the standard metrics use them in release 1; the standard metrics are written in the metric form, so the form cannot wait; release 1 had no publish path, though `DESIGN.md` §5.9 makes every flow change a `DeclarationChange`; and first-release erasure relied on `diagnostics`. Its header said revisions 4 and 5 changed none of its evaluations. Found by slices 2, 3 and 5.

**Resolved in place**, 2026-09-24: §9 is rewritten against revision 5, and the header says what changed.

### D318
**data-driven-engine.md stated superseded design beyond its release map.** The subject declaring `part inspections …` and a kind with no `as` (pre-ADR-0099, which check 54 refuses); the kind declared on `ConfiguredRobot`; dimensions without the creator's kind; the M6 list without cycle time per assignee; "every one can be split by the kind of actor who made the assignment", which §6.11 contradicts for five metrics; D204, D208 and D215 listed as untouched though resolved; out-of-date operation signatures; the use-case table without UC-20 or UC-19's fourth route; "fifty-two requirements". Found by slices 2, 3, 4 and 5.

**Resolved in place**, 2026-09-24: each marked inline with the document's amendment convention.

### D319
**The harness missed UC-19's fourth route, three failure rows and the erasure exemption.** `adversarial-harness.md` still said "UC-19's three routes", and its route-tester had no route retiring a catalogue entry, which PRD revision 5 added; its failure table had no row for a refusal missing from the attempt log, one whose record does not re-evaluate, or a pull that skips or misorders an event, though the text claims all three are tested; and it failed any event whose rules re-evaluate differently, though ADR-0088 says a re-evaluation after an erasure sees absence, so a correct store failed its own test. Found by slices 1, 2, 3, 4 and 5.

**Resolved in place**, 2026-09-24: the fourth route, the three rows, the erasure exemption, and a fixture gate to try the route against.

### D320
**A metric was still defined "across many objects or over time".** `DESIGN.md` §5, §5.12 and §14 and `declaration-syntax.md` §6.9; PRD revision 5 removed "or over time" because it overlapped derived datapoints. Found by slices 2 and 5.

**Resolved in place**, 2026-09-24: "across many objects", with a formula over one object a derived attribute, in all four places.

### D321
**DESIGN's dimensions omitted the creator's kind.** `DESIGN.md` §5.12 listed "the kind of actor that requested a transition or recorded a datapoint"; PRD M4 revision 5 adds the kind that created an object, which `.created_by_kind` already provides. Found by slice 2.

**Resolved in place**, 2026-09-24: the dimension list names all three.

### D322
**DESIGN left who rewrites a time-dependent query, so a caller would restate the threshold.** `DESIGN.md` §10 let `query` filter on "derived attributes that are themselves indexable" and said time-dependent ones "are queried by filtering the stored operand"; `declaration-syntax.md` §8.3 showed the caller writing the whole condition, threshold included. ADR-0048 says the store rewrites the derivation, and PRD M7 needs the condition declared once. Found by slice 2.

**Resolved in place**, 2026-09-24: `query` accepts a queryable derivation by name and the store rewrites it, stated in `DESIGN.md` §5.12, §10 and the syntax §8.3.

### D323
**Two cosmetic slips: the renderers omitted the p80, and DESIGN dropped "stored".** `renderers.md` §2 listed nine standard metrics where §6.11 declares ten; `DESIGN.md` §5.13 said "every singular reference is tracked" where the rule is every singular stored reference. Found by slice 2.

**Resolved in place**, 2026-09-24: both corrected.

### D324
**edge-cases.md stated a database clock, no replay, uncovered grouping and different notes options.** It said `now` is "the database's transaction time … evaluated at commit", which the injected clock replaced; "no tool will replay a historical request", which ADR-0088's read set made possible; grouped aggregation "not covered", which ADR-0084's metric form covers; and it listed the notes' options differently from the cutover plan. Found by slices 3 and 5.

**Resolved in place**, 2026-09-24: each entry corrected visibly, and the notes' options stated once, in `first-consumer-cutover.md` §1.

### D325
**N3's measurement before cutover had no owner.** PRD N3 requires event and datapoint rates "measured before cutover"; only `data-driven-engine.md` §7 listed it, the cutover steps did not, `DESIGN.md` never stated N3, and its traceability row cited sections that do not cover it. Found by slice 3.

**Resolved in place**, 2026-09-24: a cutover step, a paragraph in `DESIGN.md` §2, and a corrected row.

### D326
**DESIGN did not state D7's rule that catalogues are governed.** PRD D7 revision 5: a catalogue's entries change "only by their own recorded transitions … so a rule that reads a catalogue is loosened only through a recorded, attributed change"; `DESIGN.md` §5.11 said only that catalogues are data. Found by slices 2 and 5.

**Resolved in place**, 2026-09-24: §5.11 states it.

### D327
**README said the engine does not compete "on flows".** `README.md`: "does not compete with full metadata-driven platforms on flows, screens or automation"; PRD §1 and ADR-0104's correction say flows are the product and the line is automation, scheduling and screens. Found by slice 5 (coherence).

**Resolved in place**, 2026-09-24: reworded as ADR-0104 §5 is.

### D328
**ADR acceptance status disagreed between documents.** The ADR files and index read "Accepted" for ADR-0097 to ADR-0101 and ADR-0103, meaning decided at the author's direction, while `DESIGN.md`, `TODO.md` and `README.md` said they "await acceptance" without saying the two meant different things; ADR-0104, accepted by the author, and PRD revisions 4 and 5 were missing from the status lines; `DESIGN.md` said it was amended for ADR-0081 to ADR-0101 only. Found by slice 5.

**Resolved in place**, 2026-09-24: the status lines name the two kinds of acceptance and list each decision under one.

### D329
**"Consumer" meant three things, and the glossary lacked the PRD's terms.** `DESIGN.md`, `README.md` and several design documents used "consumer" for a deployment, an upper-layer application and a reader, which PRD revision 5 separated; `DESIGN.md` §14 had no entry for engine, deployment, upper-layer application, reader, governed state or override; §1 listed "who holds what" for N6's "what waits and on whom"; §2's diagram put workflow orchestration beside the store. Found by slices 1 and 5.

**Resolved in place**, 2026-09-24: each use replaced, §14 points to PRD §5 and adds the design's own terms, and the diagram puts orchestration above.

### D330
**DESIGN defined a flow more narrowly than the PRD.** `DESIGN.md` §1: "a set of object types with their lifecycles, transitions and rules"; PRD §5 includes datapoint kinds, formulas and conditions, versioned together. Found by slice 5.

**Resolved in place**, 2026-09-24: §1 and §14 state PRD §5's definition.

### D331
**DESIGN's glossary said a business identifier is consumer-minted.** `DESIGN.md` §14: "a consumer-minted meaningful value such as a serial", beside a row saying a sequence mints business identifiers; ADR-0029 withdrew consumer minting. Found by slice 5.

**Resolved in place**, 2026-09-24: "supplied as input or minted from a sequence".

### D332
**Six examples declared `tracking serial` for records.** The `Delivery` examples in `declaration-syntax.md` §3.2 and `renderers.md` §2 declared `tracking serial`, as did `ExpenseClaim`, `ChecklistItem`, `Approval`, `Note` and `Order`; ADR-0067 and `DESIGN.md` §5.10 say a delivery or an audit entry is a `record`. D260 had aligned the renderer to the syntax document's wrong side. Found by slice 5, which named the delivery; the other five were found fixing it.

**Resolved in place**, 2026-09-24: all six are `tracking record`.

### D333
**flow-review gave the store worklists and notifications.** `flow-review.md` §2.1 listed "the worklists" among the store's questions, and §2.2 said a missing unit "should notify the order's owner" without saying which layer; PRD N6 says the core presents no worklist, "though it answers by query what such a worklist would list". Found by slice 5.

**Resolved in place**, 2026-09-24: the application builds its worklists from the queries, and it notifies.

### D334
**G4's proposed revision was tracked nowhere.** PRD §12 proposes G4 and says traceability marks each affected row; goals are not rows, and `README.md` and `TODO.md` named only C2, UC-8 and UC-10. Found by slice 5.

**Resolved in place**, 2026-09-24: traceability says G4 is met through C2's row; README and TODO name it.

### D335
**DESIGN §4 and the harness fixture pointed at the superseded walkthrough.** `DESIGN.md` §4 named only the walkthrough, and `adversarial-harness.md` §3 took "a unit with a nine-state lifecycle" from it, though `unit-journey.md` superseded that unit (ADR-0102) with eleven states. Found by slice 5.

**Resolved in place**, 2026-09-24: both point to the unit's journey.

### D336
**The syntax document's §12 and Q12 still said the counter is unexercised.** `declaration-syntax.md` §12: "nothing in the record exercises the counter at all" and "no quantity-tracked type in the first consumer"; the Q12 row said none is quantity-tracked. D279 corrected Q10 for the bulk-accessory lot and left these. Found by slices 1 and 5.

**Resolved in place**, 2026-09-24: both bullets rewritten and the row annotated.

### D337
**README and TODO carried stale revisions and counts.** `README.md` gave the PRD as revision 3 and omitted `unit-journey.md`, `flow-review.md` and `first-consumer-audit.md` from its documents table; `TODO.md` said nineteen use cases, left "PRD revision 4 proposed" unannotated beside the positioning's revision 4, and had no revision-5 row. Found by slice 5.

**Resolved in place**, 2026-09-24: updated.

### D338
**TODO said no questions were open.** `TODO.md`'s status table said "Open questions | none" while PRD §10's two questions and flow-review §7's decisions await the author. Found by slice 5.

**Resolved in place**, 2026-09-24: the row names what is open, and where.

### D339
**Amendment bullets sat under the wrong headings, and a paragraph split a table.** In `storage-schema.md` and `adversarial-harness.md` the bullets of the 2026-09-23 amendment for ADR-0082 onwards sat under a later amendment's line, misattributing them; `storage-schema.md` §10 had a paragraph inside its table, so two rows fell outside it. Found by slices 3 and 5.

**Resolved in place**, 2026-09-24: the bullets are back under their headings and the table is whole.

### D340
**A refused requester was said to read the value a metric guard used.** `declaration-syntax.md` §6.9: "the person a guard refused can read the value it was decided on", against the same section's rule that the value goes to a requester whose view is complete "and otherwise withheld", and against T5; `DESIGN.md` §5.12 dropped "over the same data". Found by slice 5.

**Resolved in place**, 2026-09-24: a refused requester reads the value where their view is complete, and otherwise the value over their own rows, marked partial.

### D341
**DESIGN did not state L6's per-object order.** `DESIGN.md` §7 stated the log's per-object order and at-least-once delivery; the argument that per-object order survives the settled cursor was only in `storage-schema.md` §7 and ADR-0089. Found by slice 1.

**Resolved in place**, 2026-09-24: §7 states it, citing L6.

### D342
**The impact report omitted what mappings rewrite and the changes a publish supersedes.** PRD F7 asks what a change "affects among live objects and pending work"; `DESIGN.md` §9 and `publish-and-import.md` §1 named neither the objects each mapping rewrites nor the open changes a publish supersedes, and the two lists differed. Found by slice 1.

**Resolved in place**, 2026-09-24: both lists name both, and agree.

### D343
**A list filter on a derived status was recorded as a decision, not a gap in the core.** `DESIGN.md` §13 and `edge-cases.md` said filtering a list on a status derived from other objects stays with the first consumer "by decision", met by the reader filtering the page. ADR-0104 §4, accepted by the author: "a need an upper layer meets by scanning … is a gap in the core, and is recorded as one". None of N6's or UC-20's questions needs it, so N6 stays covered. Found by slice 1.

**Resolved in place**, 2026-09-24: recorded as a gap in `TODO.md`, and `available` named as the answer where the status gates a transition.

### D344
**UC-4's subject was stated three ways, and its gate was never written.** ADR-0082 and `data-driven-engine.md` put the inspection kind on `ConfiguredRobot`, `declaration-syntax.md` §6.8 advised the delivery, and its checked example was on `ServiceJob`; no document wrote UC-4's gate, a result for every check of the configuration's checklist, and the catalogue had no configuration. Found by slice 4.

**Resolved in place**, 2026-09-24: a checked example in §6.8 — `Configuration`, `PdiCheck`, `PdiResult` on `Handover`, and the gate `all_checked` — and ADR-0082 and data-driven-engine annotated.

### D345
**The opening-stock creation skipped production's serial rule without counting as an override.** `unit-journey.md`'s `add_opening_stock` creates a unit in `AVAILABLE` checking only the label, while production refuses opening stock with no manufacturer serial where the model requires one; an `ASSERT` holder could therefore bypass `inventorize`'s serial rule through a creation that no override count sees. The flow review's appendix had the same gap. Found by slice 4.

**Resolved in place**, 2026-09-24: `mfr_serial` on the creation, in the journey and the appendix.

**The general question it raised**, whether the engine should say when a creation lands past a lifecycle's first state with rules of the path it skips, was decided on 2026-09-24 by ADR-0109. The label and the serial are invariants of every unit on offer, which bind the creation as they bind every route, so the copied guard is gone; the photo, which production checks only at intake, stays intake's; and publishing reports what each such creation skips.

### D346
**The first consumer's module omitted the engineer-of-record rule.** Production requires an engineer to be an active user whose role is ADMIN or ENGINEERING, on create and on update, which is the rule PRD UC-18 cites, that an agent may not be engineer-of-record; `ServiceJob.open` validated no engineer, `reassign` checked only `ACTIVE`, and `User` had no role. Found by slice 4.

**Resolved in place**, 2026-09-24: `User` gains `role`, and `open` and `reassign` require an active ADMIN or ENGINEERING user, in the syntax example, the journey and the appendix.

### D347
**UC-20's coverage rested on undecided declarations, and the appendix reused version numbers.** Two of UC-20's five questions need `procured_for` and `mark_ready`, which only the flow review's appendix declares and the author has not decided; the traceability row cited no declaration. The appendix reused the journey's version numbers for six declarations whose content differs, which check 22 would refuse if it were published after the journey. Found by slice 4.

**Resolved in place**, 2026-09-24: the row cites the review and says what is conditional; the six declarations advance.

### D348
**The walkthrough found low stock by filtering a counter a unit cannot have.** `first-consumer-walkthrough.md`: "low stock by filtering the counter"; a robot is `tracking serial`, and a counter on a serial type is refused (check 31). Found by slice 4.

**Resolved in place**, 2026-09-24: corrected visibly.

### D349
**Traceability rows were not re-traced after revision 5.** UC-13 cited nothing holding revision 5's mapping clause, UC-7 nothing saying a summary is recorded as an observation, and the history recorded only L6 for revision 5. Found by slice 4.

**Resolved in place**, 2026-09-24: every row re-traced and the citations added.

### D350
**Two case studies described the read surface as it no longer is.** `case-study-approvals-and-bookings.md`: `check` "takes an object id … this question has no answer", which ADR-0099 answered; `case-study-orders.md`: "analytics exports from the log, it does not query the store", which ADR-0081 and ADR-0084 changed. Found by slice 4.

**Resolved in place**, 2026-09-24: both annotated.

### D351
**Legacy history was said to be preserved while fields were dropped and carrying it left open.** `DESIGN.md` §11 said legacy entries "carry their original payload" while §8 and `publish-and-import.md` §4 keep only the entry's own object's fields and leave behind the employee's IP address and user agent; `publish-and-import.md` §8 left open whether every entry is carried. PRD N5 is a Must: legacy history "ported and preserved". Found by slice 3.

**Resolved in place**, 2026-09-24: every entry is carried, fields about another ported object move to its history, and PRD §12 proposes that N5 say what is not ported.

### D352
**L1 was narrowed to exclude labels without a PRD revision.** PRD §5 counts a label as a recorded datapoint and L1 lets rules read recorded datapoints; `DESIGN.md` §5.11 and check 55 forbid a rule to read a label, for a sound reason, and the traceability row said covered. The PRD's own rule is to propose a revision rather than work around it. Found by slice 3.

**Resolved in place**, 2026-09-24: PRD §12 proposes L1's wording, and the row says revision proposed.

### D353
**The PRD's proposed C2 said "consumer".** PRD §12's C2 wording said "every consumer … a consumer that may see only part", which §5, since revision 5, calls a reader. Found by slice 5.

**Resolved in place**, 2026-09-24: reworded.

## Found by verifying ADR-0105 and ADR-0106, 2026-09-24

An independent reader checked both decisions against the PRD, ADR-0104 and the whole working tree, confirmed D290 to D353 at their sites, and searched the record for superseded wording; each finding below was re-read at its cited lines before it was recorded. D371 was found preparing the worked example's update.

### D354
**A refusal by an invariant or a cascade could not be re-evaluated from its record.** ADR-0105's first draft recorded on an attempt row only "the values its failing clause read from the request", and the harness failed a refusal that did not re-evaluate over them. An invariant (DESIGN.md §6 step 7) and a cascaded guard ("against the state produced so far") refuse over versions the request itself produced and rolled back, which are never in the log, and read no input directly, so nothing was recorded and a correct store would have failed its own harness row, against L2. Found by the verification of ADR-0105 and ADR-0106, inferred and confirmed against DESIGN.md §6.

**Resolved by ADR-0105**, 2026-09-24: an attempt records every non-personal input and the occurred time of the request, and the read set of everything the request had read; a refusal is re-evaluated by replaying the request, and the harness row says so.

### D355
**Overrides were counted per free-text reason again, by an `admit` and by an erasure.** The first draft's `admit … because "<reason>"` took a string literal, and an erasure's reason is `input reason : string`, while `override_counts` groups by `.reason` and ADR-0106 rejects counting per free-text reason, which may name a person (UC-17). Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: an `admit` names a member of a declared enum (`OverrideReason.LEGACY_DATA` in the examples), and an erasure's events carry the fixed reason `erasure`.

### D356
**A gap in coverage could go unreported: an undated creation, and a current stay across a silent span.** The first draft's gap test was "`recorded_from` later than `.created_at`", which fails for a port with no legacy creation, where both are the port, so short cycles went unflagged; and where an object's current value was entered before the 2026 audit hole, its current interval ran across the silent span and no gap condition fired, so `oldest_open` vouched for a stay the record cannot vouch for. An entry time earlier than an unknown creation could also make `time_to_first_assignment` negative. Found by the verification, inferred and confirmed against ADR-0106 §1 and §2.

**Resolved by ADR-0106**, 2026-09-24: one gap rule with four cases — a window before `recorded_from`, an interval that began before it, an undated `.created_at`, a member read before its tracking began; an undated creation is the earliest time the port knows of, and an entry time or legacy interval earlier than a supplied creation is refused.

### D357
**An `admit` could not yield for an invariant compiled to a constraint.** `storage-schema.md` §10 gave an `admit` "no DDL", and §8 leaves uncompiled only invariants an assertion may admit and new ones an `admit` covers; a `backfill` or `removed state` mapping violating an existing `UNIQUE` or partial index would be refused by the database after the runtime allowed it, the failure ADR-0074 exists to prevent. Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: an `admit` of a compiled invariant drops its constraint in the publish's transaction, before the migration writes, and it stays uncompiled while any admission of it stands.

### D358
**The release map deferred rules the first release needs.** `data-driven-engine.md` §9 scheduled "derivations over other objects, read under visibility" for release 2 while release 1 carries T5 and already has derivations that count other objects (the low-stock count, the journey's `on_loan`); and ADR-0106 §12, derivations over their own object's flow data, was in no release. Found by the verification.

**Resolved in place**, 2026-09-24: both are in release 1, the first as T5 needs it and the second as the derived datapoints for one object.

### D359
**`not_erased` had no stated scope.** It refused writes to "an object whose erasure is recorded", beside a rule that every object the taint analysis reaches receives an `erased` event, so a delivery whose contact was copied from an erased customer could never be given a new contact. Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: `not_erased` applies to an object whose own erasure ran — through its type's `erase`, or as a member of an erased supersession chain — and an object reached by taint may be given a new value.

### D360
**"Every count is the same after an erasure" was false, and the erasure's events had no place in the metrics.** DESIGN.md §5.12, `declaration-syntax.md` §6.9 and ADR-0106 said every count is the same before and after an erasure; the `erase` request is itself a transition row, and ADR-0105's new events on redacted objects were rows no one had placed. Found by the verification.

**Resolved by ADR-0106**, 2026-09-24: restated as "no row a metric reads is removed and no value it reads changed"; the events on redacted objects are `.redacted`, left out of every standard metric but the override counts.

### D361
**Superseded statements survived the repair.** Six sites still said the attempt log holds no inputs (`DESIGN.md` §7, §8, §14; `storage-schema.md` §6; `declaration-syntax.md` §6.9; `data-driven-engine.md` §4); two still let a metric count a personal value (`declaration-syntax.md` §6.9, `data-driven-engine.md` §3.4); and `storage-schema.md` §6 still opened an interval on a write that changes nothing. Found by the verification.

**Resolved in place**, 2026-09-24: each corrected.

### D362
**D5 was marked covered while labels and overrides do not meet it.** `traceability.md` marked D5 covered, while ADR-0106 §14 says it is not met for labels, and an assertion is dated when the engine was told; the map's own rule forbids a covered row with a remainder. Found by the verification.

**Resolved by ADR-0106**, 2026-09-24: PRD §12 proposes D5's revision, and the row says `revision proposed`.

### D363
**Creating a store was a write with no operation and no attribution.** Version 0 "is written when the store is created" against `DESIGN.md`'s "nothing else writes the database" and its list of six operations, with `published_by` "the store's construction" and no defined `report`. Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: creating the store is named as the one write that precedes every operation, attributed to the engine release, with the built-in module's check report as its report.

### D364
**Pinning the built-ins was said to pin the language's meaning.** ADR-0105 §3 said a declaration version "fixes the standard metrics as it fixes everything else"; what `.completes` marks and how a percentile is computed are the engine's, and ADR-0106 had just changed both. Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: narrowed: the version fixes the metrics' definitions, and a change to the language's meaning is a decision that says so.

### D365
**ADR-0105 said UC-20 was met only within the backdating bound.** Its §9 said stopping the application loses nothing "within the bound", which confused the record with a measure over it; beyond the bound the record still holds the late change and the deadline, and only time in state is overstated. Found by the verification.

**Resolved by ADR-0105**, 2026-09-24: reworded: the record loses nothing either way, and the measure's limit is in `DESIGN.md` §13.

### D366
**An assertion's explanation was said to be personal and marked so nowhere.** ADR-0106 said `detail` "is free text, and treated as personal", while an input is personal only by marking or by flowing into a personal attribute, and every example declared `input detail : string?` unmarked. Found by the verification.

**Resolved by ADR-0106**, 2026-09-24: `detail : string? personal` in the syntax example, the journey and the flow review's appendix.

### D367
**ADRs still presented push delivery, migration as an assertion, and the first-entry completion rule as current.** ADR-0007, ADR-0030, ADR-0034 and ADR-0077 described push delivery and `deliver_as`; ADR-0040 described migration as a use of the built-in assertion, as did `TODO.md`; ADR-0026 stated that work completes when it first enters a closed state. None pointed to the decision that changed it. Found by the verification.

**Resolved in place**, 2026-09-24: each carries a back-link to ADR-0105 or ADR-0106 in its header and index row, and ADR-0105 and ADR-0106 list them.

### D368
**"Consumer" survived in its three old senses across the implementation documents.** `library-api.md`, `declaration-syntax.md`, `storage-schema.md`, `adversarial-harness.md`, `edge-cases.md`, `data-driven-engine.md` and `TODO.md` still said consumer for a deployment, an upper-layer application or a reader, which D329 was to have removed. Found by the verification.

**Resolved in place**, 2026-09-24: each replaced; the dated case studies and the walkthrough carry a note on their vocabulary instead, since they are records of their day; a quoted older passage in `data-driven-engine.md` keeps its words.

### D369
**Three slips of the first repair: unmarked text, a serial record, a creation without the engineer rule.** `data-driven-engine.md` still stated three datasets per type, counted personal values and said attempts hold no inputs without marking them, and named only D208's resolution beside D204's; `Whole`, the base of a ticket family, declared `tracking serial`; and the syntax example's `ServiceJob.open` lacked the engineer-of-record rule D346 claimed for it. Found by the verification.

**Resolved in place**, 2026-09-24: each corrected.

### D370
**Counting and structural slips in the repair.** `TODO.md` said the decisions resolved eighteen defects where they resolved twenty-five; `DESIGN.md` §5.2 had the file-attribute paragraph inside a bullet, §5.12 the guard paragraph inside another and the standard-metric list without its lead-in, and its impact list omitted objects holding a removed enum member; PRD §12's L1 row cited a decision that decides nothing about L1. Found by the verification, the second §5.12 slip while fixing the first.

**Resolved in place**, 2026-09-24: each corrected.

### D371
**The worked example claimed a guard `User.leave` did not declare.** The page's case "An engineer leaves with open jobs" said `User.leave` refuses while service jobs are assigned to the user, naming them as dependent; the declaration in `declaration-syntax.md` §6.10 required only `SERVICE_ASSIGN`. Slice 4 had suggested the guard. Found preparing the page's update.

**Resolved in place**, 2026-09-24: `User.leave` declares `no_open_jobs`, a type-scan over open service jobs, remedy `dependent`, so the case is what the record says.

## Found writing the worked example's cases into a checked module, 2026-09-24

The author asked for the declarations behind the page's newer cases to be checked like the journey. Writing them, and probing the result with planted mistakes, found these.

### D372
**Five of the worked example's cases rested on declarations no checked module held.** The page's cases on a flow with no rules, a label promoted to a state, a governed reorder point, a count a partial reader sees and a rule reading a metric described a `Return` type, `RobotModel.reorder_point`, `available_units` and a metric guard that no document declared, so the checker had verified none of them. Found by the author's request to hold them to the journey's standard.

**Resolved in place**, 2026-09-24: `returns-module.md` holds two checked publishes of a `Return` flow — the first with no rules, the second with a promoted state, a visibility rule, `prior_returns` and the metric guard `second_eye` — and the journey declares `RobotModel` with its reorder point; the page's cases now describe exactly those declarations.

### D373
**`RobotModel`, which the journey's rules read, was declared nowhere.** The journey imported `RobotModel` from `inventory`, and its serial format and guards read `model.maker_code`, `model.manufacturer_serial_required` and `model.label_photo_required`, but no document declared the type. Found writing the reorder point onto it.

**Resolved in place**, 2026-09-24: the journey declares it from production's `robot_models` columns, with the reorder point and its two derivations marked as additions made to test L4 and M7; the flow review's appendix carries the same declaration.

### D374
**The syntax checker ignored `use`, so a module was never checked against the closure it imports.** `scripts/check-syntax-doc.py` checked each document's declarations as a closed world, although syntax §1 says publishing takes a module with the closure of its `use` imports; a module referencing another document's types in a metric source or a type-scan was checked against nothing. Found writing the returns module, which imports the journey's `Robot`.

**Resolved in place**, 2026-09-24: the checker resolves each `use` against the document that declares the module, bringing an imported type's machine and base with it, with an explicit home for a module declared in two documents (the journey, over the flow review's variant).

### D375
**Check 19 never resolved a state literal.** Check 19's row names a state among the names that must resolve, but the checker did not test `<Type>.<STATE>`: a planted `Robot.AVAILABEL` in a derivation passed. Found by probing the new `RobotModel` with planted mistakes.

**Resolved in place**, 2026-09-24: every `<Type>.<STATE>` is resolved against the type's states or its machine's, with a fixture; no document in the record tripped it.

### D376
**Check 56 read only the first line of a wrapped guard.** The checker took each `require` clause's first line, so a metric reference on a continuation line — which §9.1 makes part of the clause — escaped check 56: a planted binding of an undeclared dimension in `second_eye` passed. Found by probing the returns module with planted mistakes.

**Resolved in place**, 2026-09-24: clauses are read whole under §9.1's continuation rule, with a fixture that references a metric on a continuation line.

### D377
**The journey's purpose paragraph split its status paragraph.** The purpose statement added on 2026-09-24 was inserted mid-paragraph, leaving the status paragraph's closing sentences — what the module supersedes and which decisions record it — under the purpose heading. Found reading the journey to add `RobotModel`.

**Resolved in place**, 2026-09-24: the sentences are back in the status paragraph.

## Found checking the author's principle on cascades, 2026-09-24

The author said that transition cascading should be supported, as long as the rule is declared clearly enough that the transition does not appear as a surprise. The design was read against that condition, from each reader's side: the requester, the history, and the reviewer of each type.

### D378
**A type's printed rules did not show a cascade declared on another type.** `renderers.md` §2 printed a cascade only under the `then` of the transition that causes it. An `only via` transition names its parents in its own declaration, but a requestable transition names nothing, and any transition may `call` it (`declaration-syntax.md` §5.2). In the unit's journey, `Shipment.commit` inventorises every unit in `INTAKE` (`unit-journey.md` §2), while the unit's rules show `inventorize` only as a transition holders of `EDIT` request, so a reviewer of the unit could not learn from them that a shipment's commit puts units on offer.

**Resolved by ADR-0108**, 2026-09-24: the rule set prints every cause of a transition on its own type — `caused by` for an `only via` transition's parents, `also caused by` for other transitions that cascade to a requestable one — derived from the call graph publishing already builds; PRD revision 6 states the condition as F8, tested by UC-21.

## Found deciding D345's question, 2026-09-24

The author accepted the recommendation to state a condition of a state as an invariant and to report what a creation skips (ADR-0109). Writing the journey's invariants, and probing the checker with a planted mistake, found these.

### D379
**Nothing recorded a unit's manufacturer serial or photos after its creation.** In `unit-journey.md` only `add_to_intake` and `add_opening_stock` accepted `manufacturer_serial`, and nothing wrote `photos` at all. So a unit ordered through `request`, whose model requires a serial or a photo, could never pass `inventorize`'s guards: a unit stranded in `INTAKE`. Production edits both on the intake item before commit, carries the photos onto the unit at commit, and lets an existing robot's serial be edited. Found writing the invariant `mfr_serial`, which asked how a unit on offer without a required serial could be given one.

**Resolved by ADR-0109**, 2026-09-24: `record_manufacturer_serial`, an act at any non-terminal state, and `add_photo`, an act at `INTAKE`, in the journey and the appendix.

### D380
**Check 19 ignored a bare state compared with the object's own state.** It resolved `<Type>.<STATE>` literals only, so `state != AVAILABL` in an invariant passed as clean. Found by planting that misspelling in the journey's new invariant `labelled`.

**Resolved by ADR-0109**, 2026-09-24: check 19 also resolves a bare state compared with `state` inside a type or machine, against that type's states or its machine's, proven by a fixture; the planted misspelling is now reported.

## Found comparing an embedded library with a service, 2026-09-25

Asked whether to implement the engine in C++ or Rust with bindings, the author compared deploying it as a library embedded in each host with deploying it as a service. Asking what each shape needs of an engine upgrade found these, which hold for either shape.

### D381
**Nothing stopped two engine releases from serving one store.** DESIGN §5.9 makes the meaning of the language the engine's — what `.completes` marks, how a percentile is computed — and computes a metric on read under it, so two copies of different releases, two embedded hosts or two replicas mid-deploy, could give two readers different values from one definition, which PRD C2 forbids. The record pinned the built-in module per declaration version and attributed version 0 to the release that created the store, and said nothing of which release may serve it afterwards. Found by searching the record for how releases are handled.

**Resolved by ADR-0110**, 2026-09-25: the store records the release it is at in `of_engine_release`, every request reads it in its transaction, and a core of any other release raises `EngineMismatch`.

### D382
**Nothing said how a new engine release is installed over an existing store.** Creating a store installs version 0 and its built-in tables, and nothing described what a later release does to them or who runs it. Found with D381.

**Resolved by ADR-0110**, 2026-09-25: installing a release is an explicit, recorded step, attributed to the release like the store's creation, and only a core of the release the store records may serve it; what each release migrates is its own work, and the step's specification is in `TODO.md`.

## Found extending the walkthrough's inventory item, 2026-09-25

The author judged the walkthrough's inventory item over-simplified and asked for a reserved state with moves back into it. Writing its rule set for the walkthrough's scene 4 found this.

### D383
**The rule set prints no invariant.** `renderers.md` §2 prints a type's attributes, parts, references, states, transitions with their guards and outcomes, and its metrics, and the document nowhere mentions an invariant. ADR-0109 made an invariant over the object's own `state` the way to hold every route into a state to a condition, so a reviewer reading the rule set cannot see the one rule that holds whichever transition entered the state. Found writing the rule set of `yaml-trial/inventory.yaml`, whose `RESERVED` is entered by `reserve` from two states and by `reopen`, and is held to its reservation fields by the invariant `reservation_named`; confirmed by `grep -n -i invariant docs/design/renderers.md`, which finds nothing.

**Resolved in place**, 2026-09-25, at the author's direction ("yes", to the proposal that invariants print as the walkthrough's scene 4 shows them): `renderers.md` §2 prints an `Invariants` section after the states, in declaration order, each invariant with its name and a description rendered from its expression, and its `Robot` example shows the section.

## Found rewriting the unit's journey and the returns module in YAML, 2026-09-26

ADR-0116 moves the design's examples to the flow description format, `unit-journey.md` first. Rewriting it and `returns-module.md`, the module that imports it, and building the check that holds the documents' YAML (ADR-0121), found these.

### D384
**The flow format refused the members every object has, and reserved none of their names.** Every object has `id`, `open`, `created_at`, `created_by_kind`, `recorded_from` and `declaration_version`, and a mirror `imported_at`, readable wherever `state` is, and a member named `id`, `open`, `created_at`, `created_by_kind` or `imported_at` is a publish error because it would shadow one (`declaration-syntax.md` §8, check 33). `flow-format.md` §5 let an expression read only declared members, `state` and `now`, and §3 reserved none of these names. Found writing `returns-module.md`'s `prior_returns`, `count(r in Return where r.unit == unit and r.created_at < created_at)`, which step 3 refused as reading `created_at`, "which Return does not declare"; the examples had avoided it by writing `this.intervals`.

**Resolved in place**, 2026-09-26: §5 names the members every object and every mirror has, §3 reserves the five the model reserves, and `scripts/check-flows.py` admits and reserves them, a plant proving the reservation.

### D385
**The flow format refused a boolean or numeric default written as YAML's own.** `RobotModel`'s `label_photo_required: { type: bool, default: false }` was refused at step 2, "False is not of type 'string'", since the schema takes every expression as a string and YAML reads `false` as a boolean before the format sees it. No example had a boolean or numeric default. Found rewriting `unit-journey.md`.

**Resolved in place**, 2026-09-26: `flow-format.md` §4.17 lets a default, and a migration's backfill, be written as YAML's own boolean or number, standing for that literal; the schema accepts it and the checker gives it its literal before any step reads it, which its self-test proves. *(Widened the same day by D391, when the same refusal came back in a creation's inputs: the rule now holds for every expression.)*

### D386
**The flow format said no expression may read the actor, which its own example does.** `flow-format.md` §5 said "an expression MUST NOT read `actor`", while the model's check 64 refuses `actor` everywhere but an outcome value, and `delivery.yaml`'s `approve` writes `actor.id`. Found writing `returns-module.md`'s `receive`, which records who handled the return as `actor.id`.

**Resolved in place**, 2026-09-26: §5 says that only an effect's value may read `actor`, with a correction note.

### D387
**Two sentences of the unit's journey survived the withdrawals of ADR-0114.** `unit-journey.md` §2 said "The module line states production's request rule once", although the commit that carried ADR-0114 (`0477059`) removed that line, `requests by agent require version, key`; and §3 said `add_opening_stock` is "gated on `ASSERT`", a capability the same commit removed with the guard that tested it. Found rewriting the module, and confirmed by `git show 0477059 -- docs/design/unit-journey.md`.

**Resolved in place**, 2026-09-26: both sentences are corrected, each with a note saying what it said.

### D388
**The flow checker resolved no import.** `scripts/check-flows.py` took a module's `imports` on trust: a copy of `service.yaml` importing `peple: [Usr]`, neither a module nor a type anywhere, passed all four steps. Found by that probe, building the check of the documents' YAML.

**Resolved by ADR-0121**, 2026-09-26: an import whose module is among the files checked must name what that module declares, and one whose module is not is reported by the `imports` notice. The same probe found that a qualified name of a type nothing declares or imports, `Usr.ACTIVE`, still passes; `TODO.md` holds it.

### D389
**The flow review's appendix read an observation kind from a shared machine.** Its `UnitLifecycle` gave `restock` the guard `inspected: any(r in return_checks where …)`, and `return_checks` is an observation kind of the binder `Robot`. A machine requires attributes, references, parts and invariants of its binders, never an observation kind, and names nothing it does not require (`declaration-syntax.md` §4.1, check 35), so the declaration broke the model's own rule; `scripts/check-syntax-doc.py` passed it, its check 35 not looking at what a machine's guards read from observations. Found rewriting `flow-review.md`'s appendix in YAML, whose step 3 refused it: "inspected reads 'return_checks', which UnitLifecycle does not require".

**Resolved in place**, 2026-09-26: `restock` and its guard are `Robot`'s own, as a binder may declare transitions of its own, and `flow-review.md` §8 says why. `TODO.md` holds the text checker's gap.

### D390
**The flow checker read a money literal's currency as a state.** The model writes an amount of money as a currency and a number, `USD 19.99` (`declaration-syntax.md` §8), and step 3 took `USD` for a bare upper-case name, which must be a state of the type: `Account.balance`'s `default: USD 0.00` was refused as naming "USD, which is not a state of Account", and so were four expressions of the payments ledger. No example had a money literal. Found rewriting `case-study-payments.md` in YAML.

**Resolved in place**, 2026-09-26: step 3 reads three capital letters followed by a number as a money literal's currency, and `flow-format.md` §5 names the form.

### D391
**D385's resolution covered defaults and backfills and no other expression.** The payments ledger's `post` creates its entries with `inputs: { …, is_debit: true }`, and step 2 refused it, "True is not of type 'string'", the trap D385 had removed only from a default and a backfill. Found rewriting `case-study-payments.md`, the next document after the one that found D385.

**Resolved in place**, 2026-09-26: every expression may be a YAML boolean or number, standing for that literal (`flow-format.md` §5). The checker finds where an expression goes from the schema itself, and converts a value only where no key takes it as YAML's own, which its self-test proves for a default, a creation's inputs and a `foreach` range, beside `final: true`, `indexed: true` and `limit`, which stay as they are.

### D392
**The tickets study's fix-version validator read the resolution its own transition writes.** `case-study-tickets.md` §2a's `resolve` accepts `resolution`, and its guard `versioned` read `resolution == Resolution.FIXED implies inputs.fix_version is not null`. A guard is evaluated before its transition's writes (`DESIGN.md` §6, steps 4 and 5), so on a work item not yet resolved the guard read an absent resolution, the comparison was unknown, and a guard that is unknown refuses (`declaration-syntax.md` §8.2): every resolution needed a fix version, not only FIXED. It is the class the Jira study found in two example guards (`case-study-tickets.md` §7.8). Found by reading, rewriting §2a in YAML; `scripts/check-flows.py` passes the original form, as nothing yet notices a guard reading its own transition's writes.

**Resolved in place**, 2026-09-26: the guard reads `inputs.resolution`, with a correction note in §2a; `TODO.md`'s proposed notice lists this case.

### D393
**The approvals study's edit claimed to skip writes of required attributes.** `case-study-approvals-and-bookings.md` §2.2 declared `act edit at SUBMITTED accepts amount, vendor` with the comment "each write skipped when not supplied". An input on an attribute takes the attribute's optionality (`declaration-syntax.md` §5), `amount` and `vendor` are required, and only an optional attribute's input skips its write when not supplied (ADR-0052), so both were required and the comment described a behaviour the declaration did not have. Found rewriting §2.2 in YAML; a copy listing both as optional inputs is refused by `scripts/check-flows.py` at step 3.

**Resolved in place**, 2026-09-26: `edit` requires both, with a correction note in §2.2.

### D394
**A value cut at a comma was reported as an unexpected key.** Inside an inline mapping YAML ends a value at a comma, so `{ category: todo, description: Applied, waiting to be screened. }` becomes a description and a key `waiting to be screened.`, and step 2 said only "Additional properties are not allowed ('waiting to be screened.' was unexpected)". `flow-format.md` §2 rule 4 requires the quoting, and says such a value "parses into the wrong structure (step 2, `schema`)", but the finding did not say that this was what happened. Found writing the Jira catalogue's modules, the second time in two days its author made the mistake (`docs/LESSONS.md`).

**Resolved in place**, 2026-09-27: step 2 names a key that could not be a name, having a space or punctuation in it, as the rest of a value cut at a comma, and cites the rule; the checker's self-test plants one.

## Found reviewing whether a builder can recover the flows, 2026-09-27

The author asked whether a flow builder, given the specification and the YAML, could recover the robot inventory and the Jira flows without ambiguity. Two readers with no context reconstructed them from the specification alone, and every finding was checked against the text it cites; [`flow-recoverability-review.md`](flow-recoverability-review.md) records the method, the readings and a recommendation for each. The author accepted every recommendation the same day, and ADR-0122 records the decisions.

### D395
**A loop's limit does not say what it counts.** `flow-format.md` §4.8 and §4.3 say a `limit` "bounds that loop" and "the parts reached in one request", and neither says whether it counts the whole collection or the elements `where` selects, nor whether a part passed over counts; the schema says "at most limit times" where the prose refuses. Under one reading the inventory's `retire` and `swap_unit` are refused on any unit that has ever been on two engagements. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a `foreach`'s limit counts the elements its `where` selects, a cascade's the parts it drives, and exceeding either refuses; the schema's wording is corrected.

### D396
**A loop's collection has no stated moment of evaluation.** Nothing says whether a `foreach`'s collection and `where` are read once when the loop starts or as it advances, and the inventory's `Delivery.cancel` and `ServiceJob.void` remove each element from the collection they loop over. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a loop's collection and `where` are read once, when it starts.

### D397
**A transition from any status taken in its own target is not said to re-enter it.** `from: any` includes the target state (`flow-format.md` §4.8), an external transition is UML's, which exits and re-enters, and `DESIGN.md` §6 updates intervals only for a changed state; whether `entered_at` and the intervals restart decides every time-in-status figure of the free-moving Jira workflows. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): `from: any` is every other state that is not final, so no transition leaves a state for itself; the format's "target state included" is corrected with a note.

### D398
**The format contradicts the model on a defaulted attribute a creation takes.** `flow-format.md` §4.17 says a creation takes a defaulted attribute "as the attribute's optionality says", so it must be supplied; `declaration-syntax.md` §5.1, the meaning of the form it converts to, says "An accepted attribute not supplied to a `create` takes its default". The format's sentence is this record's own. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a defaulted attribute may be an optional input, taking its default when a creation leaves it out, as the model says; the format's §4.17 is corrected with a note, and the examples' defaulted inputs are optional.

### D399
**A pair of single ends is not said to be one-to-one.** Nothing says whether two objects may store the same value in a single end whose opposite is single, as two leases on one engagement would. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a pair of single ends is one-to-one.

### D400
**A combined metric does not say what becomes of the input dimensions it does not group by.** `flow-format.md` §4.9 joins inputs "by their dimensions" and lets `group_by` name some of them, and says nothing of the rest, nor of `version` and `actor_kind`; `pool_utilisation`'s value depends on it. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a combined metric aggregates each input to the dimensions it names.

### D401
**A dimension's absent value has no stated group.** `declaration-syntax.md` §6.9 leaves out a row whose aggregated body is absent and says nothing of an absent dimension, which decides whether a unit an assertion retired is counted in `Robot.retirements`. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): an absent dimension value is a group of its own.

### D402
**A sequence's start, step and gaps are not stated.** `flow-format.md` §4.12 names SQL's `CREATE SEQUENCE` and fixes neither the first number nor the step; the glossary's "not gapless" is not in the format. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a sequence starts at 1 and rises by 1, not gapless.

### D403
**Several refusals have no verdict.** `DESIGN.md` §5.5 names no verdict for a request or call from a state its transition does not leave, a reference input naming no object or one of another type, or a set input with a repeated element. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): `unavailable` and `invalid input` are verdicts, and a refused call or creation refuses its request with its verdict.

### D404
**An explicit null for an optional input has no stated meaning.** "each is written if supplied" (`flow-format.md` §4.8) does not say whether a null is supplied. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §1)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): a null input is not supplied.

### D405
**The checker lets a loop's where make a step conditional.** A `foreach` whose `where` tests an input chooses between behaviours, which `DESIGN.md` §5.4 forbids and the model's check 48 refuses for an unsupplied optional input inside a step's expression; the Jira catalogue's sprints and versions pass all four steps with it. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §2)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): step 3 refuses an optional input read inside a larger expression of a step, proven by a plant.

### D406
**The checker lets a set reference with no opposite through.** `flow-format.md` §4.3 says an end with no `opposite` "MUST be single", and the model's check 41 rejects a set-valued `ref` with no `inverse`; a probe on copies of `delivery.yaml` and `service.yaml` passes all four steps. A machine's required set end, whose opposite is on the binder, is an exception the text does not state. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §2)

**Resolved by ADR-0122**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): step 3 refuses a set of references with no opposite, a machine's requirements excepted, proven by a plant.

### D407
**The diagram notation promises guards it does not draw.** `jira-flows.md` says an edge shows "the guards that refuse it", and `scripts/flow-diagram.py` draws neither the generated `<attribute>_provided` guards nor an erasure, and the notation does not say which of a module's types are drawn. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §2)

**Resolved in place**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): the notation says the diagram draws the guards a transition declares, and names what it does not draw: generated guards, erasures and supporting types.

### D408
**The robot inventory example leaves objects stuck.** Six defects, each determined by the specification: a unit discarded while pegged freezes its delivery; a returned part cannot be voided or bound; revoking an internal delivery undoes a lease's sale, and a unit on loan can be recalled to stock; an engagement whose unit was retired while scheduled cannot be dispatched; a deleted unit blocks `revert_commit`; `swap_unit` with a unit not out adds one. The flow review's appendix carries the same module. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §3)

**Resolved in place**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): every defect is corrected in `unit-journey.md` and in the flow review's appendix, with a note in the journey.

### D409
**The Jira catalogue's flows have defects.** Eight: the sprints' and versions' choice by a loop's `where` (D405), whose note cites the payments study for an idiom that study forbids; a version's delete and release refused for ever by an archived work item; `approvers` as a set reference with no opposite (D406); an archive cascade bounded at 100 subtasks with nothing bounding how many are added; a `self_serviceable` guard on a transition with no input; a Done resolution kept after leaving Done; no guard on a sprint or version target; and a description promising a rule nothing enforces. ([`flow-recoverability-review.md`](flow-recoverability-review.md) §3)

**Resolved in place**, 2026-09-27, at the author's direction ("go ahead with your recommendations"): every defect is corrected in the catalogue's modules, the sprint's wrong citation retracted with a note.

### D410
**The robot inventory imported from a module that declares its own types.** The journey imported `User`, `Customer`, `RetirementReason` and `OverrideReason` from the specification's `inventory` module, which also declares `Robot`, `UnitLifecycle` and `unit_serial`, so the two could not be published in one closure (the model's check 33); step 3 could not see it, and the no-re-export rule made the `Customer` import invalid besides. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved in place**, 2026-09-27: the journey imports them from `operations_shared`, a module of its own in `unit-journey.md` §2, as do the returns module and the review's appendix; `flow-format.md` §3 says a name is declared once across the closure, and step 3 refuses a clash where the imported module is checked, proven by a plant.

### D411
**A required input of a defaulted attribute converted to an input that could be left out.** The generated `<attribute>_provided` guard covered only an optional attribute, and the model's `accepts` lets a defaulted attribute be left out of a `do`, so `RobotModel.set_reorder_point` without its input was refused by the format and applied by the model. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved by ADR-0122**, 2026-09-27: the guard is generated for a defaulted attribute too (decision 15).

### D412
**Refusals had no order, and two had no verdict.** Nothing said which verdict refuses a request that fails several checks, what refuses an input the transition does not take, or whether a required input of an optional attribute left out is `invalid input` or its generated guard's `unsatisfied`. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved by ADR-0122**, 2026-09-27: decision 16 orders the verdicts as a request is executed, and `DESIGN.md` §6 steps 3 and 4 say where each is decided.

### D413
**unreachable_from_here was defined two ways.** `flow-format.md` and `DESIGN.md` said another transition must come first, and `declaration-syntax.md` said there is no path from the state at all; a reached cap fitted neither. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved by ADR-0122**, 2026-09-27: decision 17 gives the three documents one meaning, covering both.

### D414
**An aggregate over no elements and a combined metric's join were unstated.** `pool_utilisation` for a model never lent had a pool time and no loan time, and nothing said whether its value was absent, unknown or zero, so the idlest models went unflagged under two readings. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved by ADR-0122**, 2026-09-27: decision 18 states the value of every aggregate over no elements and joins a combined metric over every group.

### D415
**The second review found defects of both examples.** An engagement with more than 20 open lines could never end; `expected_return` and a shipment's tracking could not be set after creation; `ServiceJob.reopen` skipped the guards of `open`; a delivery holding a unit an assertion had moved could not be cancelled; three metric descriptions did not say what they measure; and a Jira work item's own transitions planned it into a completed sprint or fixed it in a deleted version, which the sprint's and version's own paths refuse. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved in place**, 2026-09-27: each is corrected in `unit-journey.md`, the review's appendix and `jira-flows.md`.

### D416
**The schema and the declaration order lagged the prose.** The schema described `from: any`, a cascade's limit and optional inputs as the prose did before ADR-0122, required imports to be type names, and `flow-format.md` §3 gave no order for a combined metric's keys. Found by the second review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §5).

**Resolved in place**, 2026-09-27: each is corrected (decision 19).

### D417
**Some requests had no verdict, and the generated guards no order.** A request naming a transition its type does not declare, a creation naming a non-initial one, and an unknown actor had no verdict in the format's list; `DESIGN.md` §6 said a creation skips step 1, which now resolves the actor; and nothing ordered `occurred_within` and the `_provided` guards, which decides the clause a refusal names. Found by the third review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §6).

**Resolved by ADR-0122**, 2026-09-27: decision 20.

### D418
**actor.id was two things.** `approved_by := actor.id` could record the acting User object's `id` or the identity its actor attribute holds, and a join to the user differs by which. Found by the third review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §6).

**Resolved by ADR-0122**, 2026-09-27: decision 21, which is the model's reading (`declaration-syntax.md` §3.1).

### D419
**Assertions, set writes, uniqueness names and a forward reference were unstated.** An assertion naming the object's current state had no verdict; adding a value a set already holds could be a no-op or a refusal; the invariant a uniqueness generates had no name a refusal could carry; and §3's rule that every name is defined before it is used forbade a cascade's `on`, which names the whole's transitions declared below it. Found by the third review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §6).

**Resolved by ADR-0122**, 2026-09-27: decisions 22 to 24; step 3 reserves `<attribute>_unique`, proven by a plant.

### D420
**An assertion left a unit's claims behind.** `correct_state` changed only the state, so a unit asserted out of `RESERVED` kept its `used_in` or `binding`, and a service job holding it as a part could then never finish or cancel, its call to the part refused; with the part deleted, the job stayed open for good. The engagement lines' descriptions also still misstated when a line is open. Found by the third review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §6).

**Resolved in place**, 2026-09-27: `correct_state` clears the unit's peg, binding and part claim in the journey and the review's appendix, and the descriptions say when a line is open and how its time is bucketed.

### D421
**An assertion's guards and admissions, and the order of a refusal's causes, were unstated.** `DESIGN.md` §6 said an assertion evaluates "only its own guards", which left out or kept `occurred_within`; an `admits` naming an invariant outside `may_admit`, or one the request does not break, had no rule; and nothing said whether a loop's limit is checked before its first run, whether `occurred_within` refuses a time before the current interval, or which invariant a refusal names when several fail. Found by the fourth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §7).

**Resolved by ADR-0122**, 2026-09-27: decisions 25 and 26, in `flow-format.md` §4.8 and §4.13, `DESIGN.md` §5.5 and §6 and `declaration-syntax.md` §4.2.

### D422
**Wording that misled a builder.** An external identifier "may be absent" read as always optional; §6 put the `_provided` guards before the generated ones; the model called an actor "the live object", which reads as its category; the catalogue's notation said every automated transition is guarded; and three of the journey's descriptions, `correct_state`, `reconciled` and the engagement line, misstated what they do. Found by the fourth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §7).

**Resolved in place**, 2026-09-27: each is reworded to what the text and the modules determine.

### D423
**A set attribute's value before anything writes it was unstated.** The journey's `photos: file[]` is required, and `add_photo` adds to it, but no creation takes it: nothing said whether a new unit's set is empty, absent, or a refusal of the creation. The format's rule that "a set is never optional, since an empty set is supplied instead" was about a declared input. Found by the fifth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §8).

**Resolved by ADR-0122**, 2026-09-27: decision 27, in `flow-format.md` §4.3 and `declaration-syntax.md` §3.1.

### D424
**Whether a backdated request's calls check the occurred time against their own objects was unstated.** `Shipment.receive_unit` is backdatable within two days and calls `Robot.receive`, which is `only_via` and so cannot be backdatable itself. Whether the parent's `occurred_within` covered the unit's interval, or the call evaluated its own, which would refuse every backdated `receive_unit`, was open. Found by the fifth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §8).

**Resolved by ADR-0122**, 2026-09-27: decision 28, in `flow-format.md` §4.8, `declaration-syntax.md` §4.2 and `DESIGN.md` §5.4.

### D425
**The order of an invariant refusal that fails on several objects was unstated.** Decision 26 named every failing invariant "in the order declared", which does not order one invariant failing on two objects, or invariants of types from different modules. Found by the fifth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §8).

**Resolved by ADR-0122**, 2026-09-27: decision 29, in `flow-format.md` §4.8 and `DESIGN.md` §5.5.

### D426
**`self_serviceable` declared where no input of the request can satisfy the guard.** The journey's `last`, `empty`, `reconciled` and `nonempty` said "supply it" on transitions whose inputs, where they have any, cannot change the outcome; the format's `remedy` row said "supply an input" without saying whose. A notice added to find the pairing found three more in the format's own examples, `invoiced`, `estimated` and `outside_freeze`. Found by the fifth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §8), and by the notice.

**Resolved by ADR-0122**, 2026-09-27: decision 30, in `flow-format.md` §4.7 and §7, `declaration-syntax.md` §5.1 and `DESIGN.md` §5.5. `empty`, `reconciled` and `outside_freeze` are `dependent`, and `last`, `nonempty`, `invoiced` and `estimated` are `unreachable_from_here`, in the journey, the review's appendix and the examples; step 3's notice `self_serviceable` finds a `self_serviceable` guard on a transition that takes no input, proven by a plant, and `TODO.md`'s item for it is done.

### D427
**Two descriptions that misled a builder.** D422's rewording of the engagement line kept a clause, "a unit an assertion moves stays on its line until the engagement ends", that contradicts the swap and retirement exits it lists; and the Jira IT support workflow said "an agent" for a support person, where `agent` is a reserved actor kind. Found by the fifth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §8).

**Resolved in place**, 2026-09-27: the line's description says an assertion moving the unit does not end its line, in the journey and the review's appendix, and the catalogue says "the service desk".

### D428
**ADR-0122's decision 28 checked an internal transition's own interval, against the model.** Resolving D424, the format's `backdating_limit` row said the requested transition checks "that the time does not precede its object's current interval", where the model and `DESIGN.md` §5.4 check only the intervals the request changes. A backdated `Shipment.receive_unit`, which changes no interval of the shipment, was refused before the shipment's recorded arrival under the first and applied under the second. The defect was this record's own wording, introduced the same day. Found by the sixth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §9).

**Resolved by ADR-0122**, 2026-09-27: decision 31, which corrects decision 28, marked in place, in `flow-format.md` §4.8 and `declaration-syntax.md` §4.2.

### D429
**A cycle of derived attributes across types passed every step.** `flow-format.md` §4.11 said a derived attribute reads only those "declared above it, so derived attributes never form a cycle", and the journey's `Robot.fit` reads `ServiceJob.blocking`, declared below it; read as the file's order, the module was invalid, and read as the type's, nothing refused a cycle across types. A probe of two types whose derived attributes read each other passed all four steps, although the model's check 3 refuses a cycle. Found by the sixth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §9), and by the probe.

**Resolved by ADR-0122**, 2026-09-27: decision 32, in `flow-format.md` §4.11 and §7; step 3's `order` refuses the cycle, proven by a plant.

### D430
**An invariant refusal's remedy had two readings.** `DESIGN.md` §5.5 gave it "`dependent` where it names other objects; `self_serviceable` where only this object's values conflict": whether an invariant on the unit that reads its model "names other objects" was open, and `self_serviceable`, since D426 "an argument of the transition requested", was wrong where no argument helps, as for `correct_state` or `accept_return`. Found by the sixth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §9).

**Resolved by ADR-0122**, 2026-09-27: decision 33, in `DESIGN.md` §5.5, `flow-format.md` §4.8 and `library-api.md`.

### D431
**`dependent` had two definitions, and two of the journey's remedies were false.** `DESIGN.md` §5.5 said "another object must change state", the model and the format "another object must change". The journey's `mfr_serial` and `photo` were `unreachable_from_here`, "nothing … asked of another object will satisfy it", which editing the unit's model always does. The review also found `filled` and `Lease.out` true in the usual case and not at every edge. Found by the sixth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §9).

**Resolved by ADR-0122**, 2026-09-27: decision 34. `DESIGN.md` §5.5 says "change, its state or a value"; `mfr_serial` and `photo` are `dependent`, in the journey and the review's appendix; and `flow-format.md` §4.7 says a declared class is carried as written, so `filled` and `out` are left as declared.

### D432
**Wording that misled a builder, and a reserved category §10 did not list.** `Shipment.last` spoke of "the unit" the expression does not read; the Jira version's unarchive conditions said "was released", where the expression reads the release date `unrelease` clears; three Jira descriptions said "closed" for Jira's Closed status, where `closed` is the format's category, which §1 reserves and §10 did not list; and content management's Draft spoke of a review its flow does not have. Found by the sixth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §9).

**Resolved in place**, 2026-09-27: each description says what its expression reads or its flow does; §10 lists `closed`, and `scripts/check-flow-format-doc.py` takes it from the checker's built-in categories.

### D433
**The library API's verdicts lagged ADR-0122.** `library-api.md` had no `Unavailable`, `UnknownTransition` or `InvalidInput`, no way to carry a refused call's step and verdict, and an `InvariantViolated` naming one invariant, although decisions 9, 16, 20 and 26 had made each a verdict; no review read it, since none was given it, and the record's consequences did not list it. Found by this record's author checking where the old invariant remedy was still written.

**Resolved by ADR-0122**, 2026-09-27: decision 35; the API carries each verdict, `CallRefused` and `InvariantFailure`, and its code still executes (`scripts/check-api-doc.py`).

### D434
**ADR-0122's decision 33 told a duplicate another object must change, and read an input left out two ways.** The invariant remedy that resolved D430 took the guard inference's order, `dependent` first, so `User.add` given a login another user holds was told another object must change, where the caller's move is another login; and "writes, from one of its inputs" left open whether `add_opening_stock`, which takes `label_printed_at` and was not given it, is `self_serviceable` or `unreachable_from_here`. The defect was this record's own rule, written the day before. Found by the seventh review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §10).

**Resolved by ADR-0122**, 2026-09-27: decision 36, which corrects decision 33, marked in place, in `DESIGN.md` §5.5 and `library-api.md`.

### D435
**Two Jira names and descriptions that misled a builder.** The version's conditions `was_released` and `never_released` test the state the version was archived from, so a version released, unreleased and archived is refused by `was_released`; and the sprint's completions said "each unfinished parent work item" where the loop selects work items that are not subtasks. Found by the seventh review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §10).

**Resolved in place**, 2026-09-27: the conditions are `archived_released` and `archived_unreleased`, and the completions say "each unfinished work item that is not a subtask".

### D436
**Whether a `unique` attribute needs `indexed` was unstated.** The model's check 7 refuses a type-scan invariant reading an attribute that is not `indexed`, and `unique` is "sugar for a uniqueness invariant", a type scan; `operations_shared`'s `User.login` is `unique` and not `indexed`, so under one reading the module, and every module importing it, could not be published. `storage-schema.md` §8 enforces every `unique` with a unique index, which settles it, and no text said so. A probe also found that no checker implements check 7's rule on type scans. Found by the eighth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §11).

**Resolved by ADR-0122**, 2026-09-27: decision 37, in `flow-format.md` §4.12 and `declaration-syntax.md` §3.1; the unimplemented rule is in `TODO.md`.

### D437
**Which objects a refusal names was unstated.** `DESIGN.md` §5.5 said an unsatisfied refusal carries "the objects to work on" and a `dependent` remedy "names it", and nothing chose them: for `mfr_serial`, the model the clause read or the unit a caller records the serial on; for `filled` with no unit bound, nothing or the delivery. Found by the eighth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §11).

**Resolved by ADR-0122**, 2026-09-27: decision 38, in `DESIGN.md` §5.5 and `library-api.md`.

### D438
**Three descriptions and an admission that misled a builder.** `correct_state` listed `one_open_engagement` in `may_admit`, which an assertion that writes no engagement line cannot break; `Lease.returned` said the units "have come back", where an engagement cancelled before dispatch or settled by the lease's conversion is closed too; and `pool_utilisation`, described as a share, exceeds 1 where an assertion moves a unit out of the pool with its line open. Found by the eighth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §11).

**Resolved in place**, 2026-09-27: in the journey and the review's appendix, the admission is removed and the descriptions say what the expressions determine.

### D439
**ADR-0122's decision 38 left four cases of a refusal's objects open.** The rule that resolved D437 named "the objects the failing clause read other than the object requested", and both readers found a case it did not decide. Whether an operand the value did not need is read, as for `filled` with no unit bound and a unit pegged. Which object is "requested" when a called transition's guard fails, as in `Shipment.commit` calling `inventorize` on one of up to 200 units. Whether a duplicate `account_id` also breaks the holder's uniqueness, since a type scan excluded "the object being written". And what the generated `actor_known` names. The defect was this record's own rule, written the same day. Found by the ninth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §12).

**Resolved by ADR-0122**, 2026-09-27: decision 39, which corrects decision 38, marked in place, in `DESIGN.md` §5.5, `flow-format.md` §4.8, `declaration-syntax.md` §3.4 and `library-api.md`.

### D440
**Three of the journey's descriptions that misled a builder.** `pool_utilisation` called time on a scheduled or returning engagement time "out"; `RobotModel` said its flags decide what every unit on offer carries, where the photo flag holds only a unit inventorized from intake; and `Lease` said it ends when the units come back, where an engagement cancelled before dispatch ends it too. Found by the ninth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §12).

**Resolved in place**, 2026-09-27, in the journey and the review's appendix.

### D441
**ADR-0122's decision 39 contradicted itself on an empty collection and left a compared reference undefined.** `DESIGN.md` §5.5 kept decision 38's "a clause that failed on an empty collection names none" beside decision 39's evaluation in full, so `photo`, which fails on an empty `photos` and reads the unit's model, named the model under one and nothing under the other; and whether a clause that only compares a reference, as `inputs.robot.shipment == this` does, reads the object it names was not said. The defect was this record's own wording, written the same day. The Jira reader also noted that "written object" was nowhere defined, which it judged settled by §4.8. Found by the tenth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §13).

**Resolved by ADR-0122**, 2026-09-27: decision 40, which corrects decision 39, marked in place, in `DESIGN.md` §5.5 and §6.

### D442
**The journey's `Lease` read as ending by itself.** Its description said it "ends once the engagement closes", where `Lease.end` is a request of its own, guarded by the engagement being closed, and the lease stays active until someone makes it. Found by the tenth review ([`flow-recoverability-review.md`](flow-recoverability-review.md) §13).

**Resolved in place**, 2026-09-27, in the journey and the review's appendix.

## Found writing the metric scenarios, 2026-09-27

### D443
**Whether a set-valued dimension counts a row per member or per value was unstated.** ADR-0098 and `declaration-syntax.md` §6.9 said a set-valued dimension "counts a row once under each member", which is exact only where the path ends at the set. UC-1's configuration, `i.object.units.model`, reaches past the set `units`, so delivery D02, with two units of one model, entered that model's group once or twice, and the group's median was 1d 1h or 3d 12h. Found writing UC-1's values by hand ([`metric-scenarios.md`](metric-scenarios.md) §3.5).

**Resolved by ADR-0123**, 2026-09-27: decision 1, in `declaration-syntax.md` §6.9 and `flow-format.md` §4.9.

### D444
**Whether a group whose rows all lack a body is reported was unstated.** A delivered delivery's current span has no duration, and a group of such spans, such as delivered deliveries of one customer and model, has rows and no body. ADR-0122 decision 18 gives the value of an aggregate over no elements, and nothing said whether the group appears. Found writing UC-1's values by hand ([`metric-scenarios.md`](metric-scenarios.md) §3.2).

**Resolved by ADR-0123**, 2026-09-27: decision 2, in `declaration-syntax.md` §6.9 and `flow-format.md` §4.9.

### D445
**No agent could act on the journey's store.** `operations_shared` declared `User`, whose identity marks a human, and no type whose identity marks an agent. Every request names an actor the store holds and takes its kind from that actor's type (PRD T6, `DESIGN.md` §6 step 1), so an agent's request, such as UC-2's agent requesting completion, would be refused `actor_known` before any rule ran. Ten rounds of cold readers did not find it, since they read the flows and no use case. Found writing the metric scenarios ([`metric-scenarios.md`](metric-scenarios.md) §1).

**Resolved in place**, 2026-09-27, at the author's direction ("add the Agent type to operations_shared"): `operations_shared` declares `Agent` as `declaration-syntax.md` §6.10 does, and the scenarios' own module for it is withdrawn, with a note.

### D446
**The model's inspection gate declared a remedy decision 30 rules out.** `declaration-syntax.md` §6.8's `Handover.hand_over` requires `all_checked ... because self_serviceable`, on a transition that takes no input. Since ADR-0122 decision 30, `self_serviceable` means correcting an input of the transition requested; a missing result is written by a recording, another request, which is `unreachable_from_here`. The text checker has no counterpart of the format's `self_serviceable` notice, so nothing flagged it. Found writing UC-4's scenario ([`metric-scenarios.md`](metric-scenarios.md) §8, §12).

**Resolved in place**, 2026-09-27: the example declares `unreachable_from_here`, with a note.

### D447
**The format's metric source named an observation's kind where it takes its collection.** `flow-format.md` §4.9 said a source may be "the name of one of the type's observation kinds". The schema takes the name the `observations` section keys it by, `availability_checks`, and refuses the kind's, `AvailabilityCheck`, as a probe showed; the model's text language names the kind, so a reader converting one to the other had it backwards. Found writing UC-5's scenario ([`metric-scenarios.md`](metric-scenarios.md) §10).

**Resolved in place**, 2026-09-27: §4.9 names the collection and says the model names the kind.

### D448
**No service could act on the journey's store.** `operations_shared` declared `User` and, since D445, `Agent`, and no type whose identity marks a service, the third kind of actor PRD F3 and T6 name. ADR-0081 §4 has a service record the summary of machine telemetry, UC-7's daily battery reading, so the telemetry service's requests would have been refused `actor_known`. Found writing UC-7's scenario ([`metric-scenarios.md`](metric-scenarios.md) §13, §17).

**Resolved in place**, 2026-09-27: `operations_shared` declares `Service` as the format's `people.yaml` does, with a note in the journey, following the author's direction for `Agent` (D445).

### D449
**How a combined metric is read by fewer dimensions than it groups by was unstated.** A reader keeps dimensions and aggregates over the rest, and a combined metric has no rows to aggregate. Summing or averaging its values and aggregating its inputs before combining give different refusal rates for UC-16's lead, who binds the transition and keeps the actor kind of the standard `refusal_rate`. Found writing UC-16's scenario ([`metric-scenarios.md`](metric-scenarios.md) §30, §33).

**Resolved by ADR-0124**, 2026-09-27, in `declaration-syntax.md` §6.9 and `flow-format.md` §4.9.

### D450
**What the attempt log records for a request naming an unknown actor was unstated.** A request whose actor or principal names no object of a type that marks an actor identity is refused as `actor_known` (`DESIGN.md` §5.8). The attempt log holds every request that did not apply, each row with an actor and a kind of actor that may not be absent (`storage-schema.md` §6, `of_attempt`), and PRD T3 counts refusals by kind of actor. Such a request has no kind. Found writing UC-22's scenario, whose gateway sends a request from an agent nobody issued in the store ([`metric-scenarios.md`](metric-scenarios.md) §41, §44).

**Resolved by ADR-0125**, 2026-09-28, in `DESIGN.md` §5.8 and §5.12 and `storage-schema.md` §6.

### D451
**The door for per-person reads covered a read that keeps a person's dimension, not one that binds it.** `DESIGN.md` §5.12 and `library-api.md` §6 said the marking lets an application put reads that *keep* a dimension naming an actor behind its own door. A read bound to one value of that dimension keeps nothing the marking names and returns that person's figure, and so does a filter on the value the dimension reads. An application following the text would pass it. Found writing UC-24's scenario, where the team-wide read bound to Ben gives Ben's cycle time ([`metric-scenarios.md`](metric-scenarios.md) §43, §44).

**Resolved in place**, 2026-09-28: `DESIGN.md` §5.12, `library-api.md` §6 and `declaration-syntax.md` §6.9 name keeping, binding and filtering.

### D452
**No new store could take a request: nothing held its first actor.** Every request names an actor that must resolve to an object of a type marking an actor identity (`DESIGN.md` §6 step 1). A new store holds version 0, whose built-in types mark none, so the first `DeclarationChange` could not be requested; and once the first version declared an actor type, no object of it existed to name in the request creating the first. `import_batch` names an actor as well, so the port did not escape it. The fourth recoverability review found the second half, which `TODO.md` held as a question from 2026-09-27; putting it to the author on 2026-09-28 found the first.

**Resolved by ADR-0126**, 2026-09-28: a store is created with its operator, a built-in `Operator`, in `DESIGN.md` §5.9, §9 and §10, `storage-schema.md` §6, `declaration-syntax.md` §2, `renderers.md` §2, `publish-and-import.md` §1 and `library-api.md` §6.

### D453
**The journey let a user with open service jobs leave.** Production refuses to remove a user with active services until they are reassigned (PRD UC-18), and the journey's `User.leave` had no guard, since a guard reading the journey's service jobs would make `operations_shared` import the journey back (`unit-journey.md` §2). Found writing UC-18's scenario (`metric-scenarios.md` §33).

**Resolved in place**, 2026-09-28: `ServiceJob` declares the invariant `engineer_active`, `not open or engineer.state == User.ACTIVE`. A request moving a user to `LEFT` writes the user, and step 7 checks every invariant that write could violate (`DESIGN.md` §6), so leaving with an open job is refused naming each job, and nothing imports back.

### D454
**The operations review's `filled` did not wait for a unit bought for the delivery.** `flow-review.md`'s appendix guards `mark_ready` with `filled`, a unit bound and none still on order, and has `inventorize` turn a unit's earmark into `procured_for`. A unit bought for a delivery was then neither bound nor on order once it arrived, so the delivery could be marked ready without it, against §2.4's "once every unit is bound and nothing is still on order". Found writing UC-20's scenario, where D20 is listed as ready while R51, bought for it, waits to be assigned (`metric-scenarios.md` §37, §39).

**Resolved in place**, 2026-09-28: the appendix's `filled` adds `none(u in procured)`. Adopting the proposals is still the author's decision (`flow-review.md` §7, questions 3 and 4).

### D455
**An evaluator guard marked `eager` behaved as `deferred`.** ADR-0049, `declaration-syntax.md` §5.1 and `flow-format.md` §4.18 said an `eager` guard is consulted whenever the transition's availability is computed, and `DESIGN.md` §10 said no read calls an external evaluator, so the marking chose nothing. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved by ADR-0133**, 2026-09-28: the markings are withdrawn, with the format's `evaluation` key and check 45.

### D456
**The flow format could not write a part on an abstract base, and let a subtype leave it uncovered.** ADR-0060 §7 has each concrete subtype give the cascade clauses of a part its abstract base declares, and the internal form writes them as a top-level `cascade <part>`; the format had no key for it, and `scripts/check-flows.py` passed a subtype whose final transition left the part neither cascaded nor survived, as three probes showed. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved by ADR-0133**, 2026-09-28: `inherited_parts`, with the subtype held to check 37 and a planted mistake in the checker's self-test.

### D457
**An invariant reading a personal attribute was compiled to a constraint an erasure would break.** `storage-schema.md` §8 compiles a local invariant to a `CHECK`, and an erasure admits every invariant reading an attribute it erased (`DESIGN.md` §5.6), so the database would refuse an erasure the engine allows, the failure ADR-0074 exists to prevent for assertions. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved in place**, 2026-09-28: `storage-schema.md` §8 compiles no invariant that reads a personal attribute.

### D458
**A base was narrowed to abstract types with no decision recording it.** ADR-0026 allows a concrete base; check 43 and `flow-format.md` §4.14 require an abstract one, and no ADR says when or why. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved in place**, 2026-09-28: ADR-0026 marks the narrowing where it allows a concrete base.

### D459
**Leaving deleted and superseded objects out of default reads was dropped without a record.** ADR-0024 said a deleted object is excluded from default reads, and ADR-0037 that deleted and superseded objects are returned by id and never by query; no current document says either. ADR-0114 §4 made every read apply no filter of its own, which supersedes both. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved in place**, 2026-09-28: ADR-0024 and ADR-0037 mark the passages superseded by ADR-0114 §4; a caller leaves them out by their state.

### D460
**DESIGN.md still inferred an omitted remedy class and had types carry written versions.** §5.5 said an omitted remedy class is always inferred, where the format requires every condition to declare one (`flow-format.md` §4.7); §5.9 and the terminology of §14 had every type carry its version in its text, which ADR-0131 ended. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved in place**, 2026-09-28: §5.5 says the inference serves the internal form alone, and §5.9 and §14 that publishing computes type versions.

### D461
**A type with a personal attribute could declare no erasure, against PRD D8.** Check 60 required an erasure only of a type taking part in supersession, so a type with a personal attribute and no `erase`, such as the CRM case study's `Activity`, held values nothing could erase. Found by the triage of the decisions awaiting review, 2026-09-28, which checked ADR-0019 to ADR-0064 and ADR-0074 to ADR-0077 against `DESIGN.md` and the later decisions.

**Resolved by ADR-0133**, 2026-09-28: check 60 requires an erasure of every concrete type holding a personal attribute, in both checkers, and `Activity` gains `forget`.

## Found reviewing the whole record for coherence, 2026-09-28

Six readers, one slice each, read the requirements and the design whole, after the day's decisions, for whether they still agree; every finding was verified against the file before it was recorded (`TODO.md`, the coherence review).

### D462
**ADR-0133's erasure rule reached the check tables and not the prose.** ADR-0133 made check 60 require an erasure of every type holding a personal attribute, and the check tables said so, but `declaration-syntax.md` §6.4 still called an erasure optional and scoped check 60 to supersession, and so did `flow-format.md` §4.19 and `DESIGN.md` §8. Found by two of the six readers independently.

**Resolved in place**, 2026-09-28: the three passages state the rule of ADR-0133, as ADR-0134 widens it.

### D463
**A personal input could be declared where nothing erases it.** Erasure reaches a personal input only through the erasure of the event's object, and check 60 counted only attributes, so the format's `ServiceJob`, the journey's `UnitLifecycle` and the syntax document's `Robot` held values no request could erase, against PRD D8. The flow format makes an assertion's explanation personal, so every type with such an assertion was exposed. Found by the authoring-surface reader, with a probe of `service.yaml`.

**Resolved by ADR-0134**, 2026-09-28: check 60 counts personal inputs in both checkers, a machine's binders are held rather than the machine, the three types gain `forget`, and each checker plants the mistake.

### D464
**The operator's creation could not be stored as ADR-0126 wrote it.** ADR-0126 attributed the operator's object to the engine release, and an event's actor, its kind and its object's `created_by_kind` are required and name an actor; `storage-schema.md` §6 gave `Operator` no table. Found by the implementation-documents reader.

**Resolved by ADR-0134**, 2026-09-28: the creation is recorded as the operator's own act, and `t_operator` is written out.

### D465
**The documents did not give a reused key the remedy ADR-0105 decided.** `KeyReused` is written to the attempt log, whose `remedy` is required, and neither `DESIGN.md`, `library-api.md` nor `storage-schema.md` said which class it takes, though ADR-0105 §6 says "a reused key, `self_serviceable`". Found by the implementation-documents reader; the decision was found by the decision-records reader.

**Resolved in place**, 2026-09-28: `DESIGN.md` §6, `library-api.md` §7 and `storage-schema.md` §6 cite ADR-0105. *(Corrected the same day: this entry first said no class was given and resolved it by a new decision in ADR-0134, which was asserted without searching the decision records; ADR-0134 records the retraction.)*

### D466
**`library-api.md` §4 and §7 disagreed with the verdicts `DESIGN.md` states.** §7 listed `UnknownTransition` as an exception after ADR-0122 made it a verdict, gave a malformed input as `Unsatisfied` where it is `InvalidInput`, and counted six exceptions and then five; §4 said one of seven verdicts where the union has eleven; `Event.txn` was text where the schema makes it a number; `Diagnostic` could not say its subject names an actor; `query`'s order was typed as one string and its absent values and default metric order were unstated. Found by the implementation-documents reader; `scripts/check-api-doc.py` passed all of it, since it compares operation names only.

**Resolved in place**, 2026-09-28.

### D467
**Two checker gaps and a latent crash.** The flow checker reserved neither `recorded_from` nor `declaration_version`, which every object has, and accepted `survives` on an abstract base's part, then ignored it; the corpus checker's `check_declarations` assigned `findings +=` and so raised `UnboundLocalError` on the first finding it had to report. Found by the authoring-surface reader's probes and by running the checks after D463.

**Resolved in place**, 2026-09-28: both names reserved and the base's `survives` refused, each proven by a plant, and the assignment made an `extend`.

### D468
**The PRD disagreed with itself.** §4 and F3 said the kind of actor matters "where a rule says so", against T6 and N7 since revision 10; F6 became a Must resting on F7, a Should, against §6's rule; the status paragraph, the definition of Said and the telemetry row's source had not caught up with revisions 12 to 14; and T6's "No rule reads the kind" did not say whose, while `DESIGN.md` §5.1 lets a rule read `created_by_kind`. Found by the requirements and DESIGN readers.

**Resolved by PRD revision 15**, 2026-09-28, with two revisions §12 proposed to the author, F7 a Must and T6 saying the kind no rule reads is the requester's, which the author accepted as revision 16 the same day.

### D469
**The traceability map had not followed the decisions since revision 10.** `flow-format.md`, ADR-0116 and ADR-0131 were cited by no row; D8 and UC-17 did not cite ADR-0133, T6 omitted ADR-0125 and ADR-0126, N7 omitted ADR-0132, and the history stopped at revision 10. Found by the requirements reader.

**Resolved in place**, 2026-09-28.

### D470
**The evaluation and the first-consumer check stated what later decisions changed.** `data-driven-engine.md` §9's release map predated PRD revision 9, its diagram filtered metrics by reader, it said inputs are never recorded and that a guard keeps an agent from being engineer-of-record, and it gave L6 to revision 4; `first-consumer-prd-check.md` mapped R8 to a rule on the kind of actor, called L2 a candidate to relax and relied on N5's archive. Found by the requirements reader.

**Resolved in place**, 2026-09-28, each passage marked where it stands.

### D471
**Capabilities, the text language and the pre-Rust plan survived in the implementation documents.** The schema said a read set holds capability answers and the published source is `.of` text; the edge-case catalogue gated an assertion on a capability and offered an archive option the schema rejects; the API had the first consumer's service wrap the core and an actor refused as `actor_live`; publish-and-import cited `use` imports, counted checks and read the import as version zero; the harness still failed a read outside a metric's audience. Found by the implementation-documents reader.

**Resolved in place**, 2026-09-28.

### D472
**Counts and rules the implementation documents had wrong.** The schema's admissions row covered a publish's `admit` and not an import's `ADMIT`, and called the personal-attribute row "the last"; a cutover stage was "three publishes"; `DESIGN.md` wrote an `admit`'s reason as free text; and the cutover plan's first stage listed six association tables and counted 21, where the source declares seven, as a listing of `__tablename__` and `Table(` in the first consumer's repository shows. Found by the implementation-documents reader.

**Resolved in place**, 2026-09-28.

### D473
**The worked examples still waited on decisions the author had closed.** `flow-review.md` said its proposals await the author after its own §7 recorded the closure; `metric-scenarios.md` §39 held the proposals and `check`'s result open; the recoverability review held the first actor and archiving open; and "a condition cannot read a metric" read, in the format's terms, as denying what a guard's condition does. Found by the worked-examples reader.

**Resolved in place**, 2026-09-28, with the question of an eleventh recoverability round recorded in `TODO.md`.

### D474
**The authoring documents lagged ADR-0116 and ADR-0131.** `declaration-syntax.md` still called itself the written form, its version rule and check 22 ignored computed versions, and check 26's cycle was stated as checked; `flow-format.md` kept the author's pending decision on the text language, an `evaluation` finding and the old erasure finding, and no conversion for `inherited_parts`; `renderers.md` had the store check who may record, and did not say which text it prints for a condition that carries a written description; `authoring-flows.md` §1 and §3 described the design as it stood before the answers. Found by the authoring-surface reader.

**Resolved in place**, 2026-09-28; the rule set prints the author's description beside the rendered sentence, marked as unchecked.

### D475
**The case studies, the walkthrough and `TODO.md` misstated the record.** Four case studies said their decisions await review; the orders study gave a guest checkout an actor id the store would refuse; the Jira catalogue said `actor.id` is the one value a flow reads of the actor; the walkthrough kept `deferred` and claimed to be current; and `TODO.md` held the authoring questions open, called the declaration syntax the written form, counted fourteen operations, called the core library-shaped without the service, and kept the seven PRD rows as questions. Found by the case-studies reader.

**Resolved in place**, 2026-09-28.

### D476
**DESIGN.md read whole was out of step in places.** Its status block listed acceptances out of order under a stale heading; observations were described in the internal form's words; a combined metric's reading omitted ADR-0124; §6 checked `not found` twice and left `actor_known`'s place in the refusal order unstated; the attempt log was said to hold no personal value, which ADR-0125's kept identity qualifies; ADR-0129, ADR-0131 and ADR-0132 appeared only in the status block; and the ADR index's refined-by notes lagged the headers in 48 rows. Found by the DESIGN reader.

**Resolved in place**, 2026-09-28, the index regenerated from the headers.

### D477
**The decision records from ADR-0081 on still stated what ADR-0114 withdrew.** Fifteen of them, among them ADR-0084, ADR-0085, ADR-0088, ADR-0098, ADR-0105 and ADR-0106, still filtered reads by their reader, gated routes on capabilities or read the actor in a guard, unmarked, and eleven did not name ADR-0114 in their headers; ADR-0091 still had the first consumer wrap the core. The triage of 2026-09-28 had covered ADR-0019 to ADR-0080, and the six slices of this review left the records from ADR-0081 on to no reader, which a sweep after the fixes showed. Found by a seventh reader given those records alone.

**Resolved in place**, 2026-09-28: thirty-six passages marked where they stand, ADR-0114 named in eleven headers, and the index's refined-by notes regenerated from the headers.

## Found building the authoring checks, 2026-09-28

### D478
**An example wrote a membership in brackets, which the grammar does not have, and both checkers passed it.** `flow-format/examples/issues.yaml`'s condition `resolution_allowed` read `inputs.resolution in [Resolution.DONE, Resolution.WONT_DO]`, where the collection literal of `declaration-syntax.md` §8.1 is `{A, B}` and brackets belong only to `changed_since`. The flow checker and the syntax checker both matched expressions with regular expressions, so neither noticed. Found by the expression parser of ADR-0137 on its first run over the design's descriptions.

**Resolved in place**, 2026-09-28: the set is written in braces, and step 2 of the flow checker now parses every expression and refuses one the grammar does not accept, as `syntax`, which the self-test proves by planting a malformed expression.

### D479
**`DESIGN.md` §5.5 listed no verdict for a refused call.** ADR-0122 decision 35 has a refused `call` or `create` name the step that made it and its own verdict, and `library-api.md` carries it as `CallRefused`, but the verdict table and the glossary of `DESIGN.md` named no such verdict, and `flow-format.md` §11.4 cited §5.5 for `call_refused`. Found writing the reference runner's second slice, which must say what a request gets when an effect's call is refused.

**Resolved in place**, 2026-09-29: §5.5 has the row `call refused`, a part a cascade drives refusing with its own verdict instead, as ADR-0038 has it; the glossary lists it; and an example's `call_refused` may name the refused call's clause, qualified, and its remedy (`flow-format.md` §11.4), which step 3 checks.

## Found writing examples for the design's modules, 2026-09-29

### D480
**`flow-format.md` §11 refused every left-out required input as invalid input, where §4.8 refuses one of an optional attribute by its generated guard.** §11.4 said "A request that leaves out a required input is refused as `invalid_input`, so an example expecting any other verdict for one is refused." §4.8 and §6 refuse a required input of an optional or defaulted attribute that is left out with its generated guard `<attribute>_provided`, `unsatisfied` and `self_serviceable`, after `invalid_input` and the generated guards before it; the reference runner does so. The flow checker's step 3 followed §11, so an example stating what the runner gives was refused. Found writing the inventory's examples, where `reserve` requires `recipient`, an optional attribute.

**Resolved in place**, 2026-09-29: §11.4 says which left-out inputs are invalid input and which are refused by their generated guard, and step 3 tells them apart, refusing an example that expects a request leaving out the second kind to apply, which the flow checker's self-test proves by a plant.

### D481
**The issues example could not estimate a work item created without an estimate, so it could never be reviewed or done.** `flow-format/examples/issues.yaml`'s `re_estimate` guards on `points_changed`, `inputs.story_points != story_points`, and `story_points` is optional. For an item never estimated the guard is `unknown`, so it refuses (`declaration-syntax.md` §8.2), and `edit` takes no estimate. `review` requires one (`estimated`) and `done` requires a review (`been_in_review`), so an item created without points could not leave work. It is the trap §8.2 describes. Found writing the issues example's examples, where the reference runner refused a first estimate.

**Resolved in place**, 2026-09-29: `points_changed` is `story_points is null or inputs.story_points != story_points`, as Jira's "field has been modified" validator counts a first value as a change; `case-study-tickets.md` §6's quotation is corrected, and an example proves a first estimate applies.

### D482
**The issues example's `schedule` compared with a start date no transition wrote, so it never applied.** `due_within_window`, `inputs.due_date <= start_date + 3 days`, read the optional attribute `start_date`, which no transition takes or assigns, so it was always `unknown` and `schedule` was refused whatever it was given. Found beside D481, by a sweep of every module in the design for a guard reading an optional attribute nothing writes; it found no other.

**Resolved in place**, 2026-09-29: `schedule` takes both dates and `due_within_window` compares them, `inputs.due_date <= inputs.start_date + 3 days`, which is still Jira's date window, "adding a time span in days to one of them"; `case-study-tickets.md` §6's quotation is corrected, and two examples prove a date inside the window applies and one outside it is refused.

### D483
**No checker reports a guard or filter that can be unknown through an optional it never tests, which ADR-0103 has the publish report list.** ADR-0103 §6 says "The publish report lists every guard, and now every filter, that can be `unknown` through an optional it never tests", and `declaration-syntax.md` §8.2 repeats it. `flow-format.md` §7 lists no such notice, and neither `scripts/check-flows.py` nor `scripts/check-syntax-doc.py` reports one, so D481 and D482 passed every check. Found with them.

**Resolved in place**, 2026-09-29: the flow checker's step 3 reports the notice `unknown` for each guard, and each filter of a loop or a metric, that reads an optional attribute without a default, an optional input, or a derived attribute that can be unknown, directly or through a path, and never tests it with `is null` or `is not null`; an attribute every state the transition may be taken in requires is present, and not reported. `flow-format.md` §7 lists it. The self-test proves it by planting D481's and D482's guards back, and a read in a state that requires the attribute stays quiet. On the design's modules it reported `Change.outside_freeze` in the service desk example, and nine guards and one filter of the unit's journey, each an equality with an optional reference that answered "unknown" where the answer is "no". At the author's direction the same day ("accept both"), the journey's guards and its `overdue`, in `unit-journey.md` and the review appendix's copy, test each reference before comparing it, and the service desk's `AWAITING_CAB_APPROVAL` requires the planned dates it reads; the notice now reports nothing on the design's modules.

## Found checking the core's dependencies, 2026-09-30

### D484
**A declared decimal's precision has no bound, while SQLite stores it as a 64-bit integer.** `declaration-syntax.md` §3.1 and §8.3 name `decimal(p,s)` with no largest `p`. `storage-schema.md` §3.1 stores a decimal on SQLite as an `INTEGER` scaled by 10^s, and SQLite's integer is "stored in 0, 1, 2, 3, 4, 6, or 8 bytes", at most 64 bits, so a decimal of more than 18 digits cannot be stored there. ADR-0132's "up to 38 digits" for `int × decimal(p,s)` assumes a `p` of at most 19, which nothing states. Found 2026-09-30 making ADR-0132 decision 3's check of a decimal type for the core.

**Resolved by ADR-0143**, 2026-09-30, accepted by the author: a declared decimal holds 1 to 18 digits, its scale within them (`declaration-syntax.md` §3.1, check 17; `flow-format.md` §4.3), which both checkers refuse, and the core computes decimals in 128-bit fixed point.

## Found saying what check 26's cycle is, 2026-09-30

### D485
**A superseding transition could name no successor, or several, and both checkers passed it.** Check 26 refuses "a `superseding` state entered without one", and the checkers read that as the transition having a `supersede` step. But a step whose operand is exactly an unsupplied optional input is skipped (`declaration-syntax.md` §5.2), a step inside a loop runs once per element, and nothing refused a second step, while an object records one `superseded_by` (ADR-0028, `storage-schema.md`). Planted into the customers module, an optional `successor`, a `supersede` inside a `foreach`, and the step written twice each passed the flow checker with no finding. Found 2026-09-30 reading check 26 for TODO 186.

**Resolved in place**, 2026-09-30: the successor is a required input or a name a `create` at the top level of the effect binds, and the `supersede` step is written once, at the top level (`flow-format.md` §4.19; `declaration-syntax.md` §6.1, checks 26 and 49). The flow checker's step 3 and the text checker's check 26 refuse each form, proven by three plants and three fixtures, each of which fails with its clause disabled.

### D486
**Nothing refuses a successor that is the object itself or already superseded, so a supersession chain can close on itself.** Check 26 refuses `supersede this` as written and names "a cycle among the declared supersession targets", which no checker implements and which a declaration cannot show: the one cycle among types is a type superseded by its own, as every merge is. A successor given as an input is not checked at all, yet `get(id, follow)` follows the chain "to the live successor" (`DESIGN.md` §10) and erasure walks it (§8). Run by the reference runner on 2026-09-30: in `flow-format/examples/customers.yaml`, `dana.merge_in(duplicate: dana)` applies, and `merge_in`'s call `inputs.duplicate.merged_into(successor: this)` leaves Dana in `MERGED`, superseded by herself; with `only_via` removed from `merged_into`, `lee.merged_into(successor: dana)` then `dana.merged_into(successor: lee)` both apply. Found 2026-09-30 saying what check 26's cycle is (`TODO.md`).

**Resolved by ADR-0144**, 2026-09-30, accepted by the author: a successor given as an input is neither the object itself nor already superseded, which the generated guard `successor_not_superseded` refuses with the remedy `self_serviceable`, and check 26 no longer names a cycle among types. The reference runner evaluates it; the customers examples refuse `dana.merge_in(duplicate: dana)` as a refused call naming `Customer.successor_not_superseded`, and the flow checker's self-test refuses merging Dana into Lee once Lee was merged into her. Each fails with its half of the guard disabled.

## Found by the reimbursement worked example's cold draft, 2026-09-30

An agent drafted the first consumer's reimbursement workflow from `flow-format.md` alone, as `authoring-flows.md` §6 prescribes, and logged where the reference failed it; [`reimbursement-cold-draft.md`](reimbursement-cold-draft.md) records the test and classifies each entry. These are the entries that were defects.

### D487
**The flow format left out what the design says about a guard that refuses nothing.** `flow-format.md` §4.8 said an `audit` guard's failures "are recorded" and a `warn` guard's are "reported to the caller", and §4.9 defined `attempts` as "each request that did not apply", so a first-time author read `warn` as never recorded and found no way to count flags. `DESIGN.md` §5.5 says a raised flag "is written to the attempt log, marked `flagged`" and counted per clause; the standard metric `flags_raised` counts it (`declaration-syntax.md` §6.11), which the format never named; `.enforced` and `.flagged` were listed in §6.9 and defined nowhere; nothing said a flag's remedy is the one that would clear it, or whose log holds a flag raised by a transition another's effect reaches; and the marking of a dimension that names an actor (ADR-0114 decision 4) was only in the model. Found by the cold draft, entries 9, 10, 11 and 13.

**Resolved in place**, 2026-09-30: `flow-format.md` §4.8 says each failure is written to the attempt log, a `warn` one marked flagged and counted, that a guard's remedy is the one that would clear it, and that a row belongs to the type whose guard failed; §4.9 defines `attempts` as including both, and names the standard metrics and the marking; `declaration-syntax.md` §6.9 defines `.enforced` and `.flagged`. *Corrected the same day, after the cold reading of metrics (`metric-scenarios.md` §12's determined rule): a flag or a would-be refusal is a row of the type whose clause failed, and a refusal is one row of the requested transition; the first resolution had given every row to the failing clause's type, without reading the scenarios.*

### D488
**An unknown `audit` or `warn` guard was said to refuse.** `flow-format.md` §5 said "a guard that is unknown refuses", and the flow checker's notice `unknown` said the same of a `warn` guard, while `DESIGN.md` §5.5 fails an unknown guard as a false one, so a `warn` guard is raised and refuses nothing, which is what the reference runner does. The business rule "never refuses" sat exactly on the contradiction. Found by the cold draft, entry 18, whose probe was rerun.

**Resolved in place**, 2026-09-30: §4.8 and §5 say an unknown guard fails as a false one does, whatever its enforcement, and the notice says what an unknown guard does in its own enforcement.

### D489
**The model's own text showed a guard reading `actor`.** `declaration-syntax.md` §8.2 illustrated a fail-closed aggregate with `none(a in approvals where a.approver == actor.id)` in a guard, which §8.1 and check 64 refuse since ADR-0114. Found by the cold draft, entry 21.

**Resolved in place**, 2026-09-30: the example compares with an input, and says what it corrected.

### D490
**A transition named in a metric's filter was never checked.** A metric over `transitions`, `attempts` or `attempt_counts` selects by comparing `.transition` with a transition's name, and nothing said how the name is written: the flow checker accepted `t.transition == "confirm_natur"`, a misspelling that counts nothing, and refused the bare name that `metric-scenarios.md` wrote. Found by the cold draft, entry 19, and by a probe.

**Resolved in place**, 2026-09-30: `flow-format.md` §5 and `declaration-syntax.md` §6.9 say a transition is named by a string that must name a transition of the type, and an actor's kind is written bare; the flow checker's step 3 refuses a string naming no transition, in a comparison or a set, proven by a plant that fails with the check disabled; the scenario's read writes the name as a string.

### D491
**The flow checker let an enumeration's member be written to a string.** Check 17 refuses "a write whose value does not fit the target", and the flow checker enforced only a decimal's scale and precision: `assign: { location: note_kind, expr: OverrideReason.MIS_KEYED }`, with `note_kind` a `string`, passed. Found by the cold draft, entry 20, and by probes.

**Resolved in place**, 2026-09-30: step 3 types each `assign` whose value is a literal, `now`, an enumeration's member, an input, an attribute, `this` or `actor.id`, and refuses one whose value does not fit its target, proven by a plant that fails with the check disabled; no module in the design has one. `actor.kind` is left untyped, since no attribute can yet be declared to hold it, which is the author's question (`reimbursement-cold-draft.md` §5).

### D492
**Four small gaps in the flow format and its checker.** The quoting rule of §2.4, read literally, forbade a cascade's inline list; §4.1 gave no meaning to a category other than `closed`; §11.3 did not say how an `identity` is written in an example; and the checker neither said whether any example had run nor answered `--help`, which ran its self-tests instead. Found by the cold draft, entries 2, 14, 15, 17 and 23.

**Resolved in place**, 2026-09-30: §2.4 quotes only a scalar; §4.1 says another category is the author's name, which an expression may read and the engine gives no meaning; §11.3 writes an identity as itself; the checker prints how many examples ran, passed, failed or were not run, and a usage text.

## Found adding ADR-0145's types, 2026-09-30

### D493
**A type name no module declares passed the flow checker.** `flow-format.md` §4.3 allows an attribute, a field or an input to be of a built-in type or an enumeration, and the flow checker checked neither: `merchant: { type: frobnicate }` passed with no finding, taken as a type nothing then checked. Found 2026-09-30 by a probe, while adding the two types of ADR-0145.

**Resolved in place**, 2026-09-30: step 3 refuses a type, of an attribute, a field, an input, a machine's requirement or an evaluator's argument, that is neither built in, nor an enumeration the module declares, nor a name it imports, proven by a plant; no module in the design has one. §4.3 says so.

### D494
**The flow checker read two things differently from its own parser and from the core.** The strict loader dropped YAML 1.1's booleans but kept its timestamps, so `2026-03-01`, and a timestamp written with seconds, were read as Python dates, while ADR-0143 has the core read YAML 1.2's core schema, which has no timestamp, and requires the two loaders to agree; an example writing a timestamp with seconds was refused as not a timestamp. And the names check listed `days` and `weeks` as a duration's units, not `day` and `week`, which the parser and the schema accept, so `date(now) + 1 day` was refused as reading a name `day`; `declaration-syntax.md` §8.3 listed the plurals only. Found 2026-09-30 adding the `date` type of ADR-0145.

**Resolved in place**, 2026-09-30: the strict loader keeps a date or a timestamp as the text it is written as, which a self-test proves; the names check takes its units from the parser; §8.3 lists both forms.

## Found by the cold reading of what the engine does beyond a request, 2026-09-30

Three readers with no context read what earlier rounds had not ([`cold-reading-review.md`](cold-reading-review.md)). Their 97 findings are grouped here by area, each decided by ADR-0146 and resolved as its documents and tools change.

### D495
**Recording and correcting a datapoint or an attribute left their occurred time, what an invariant may read and what a correction replaces unsettled.** `cold-reading-review.md` §1 findings 1 to 4, §3 findings 1 to 5. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `DESIGN.md` §5.11, `declaration-syntax.md` §6.4, §6.8 and §6.9 and `flow-format.md` §4.4, §4.13 and §6 say `max_recording_delay` is `occurred within` with both bounds; a correction takes the corrected observation's subject, refusing another as `invalid input`, and its occurred time, exempt from the bound; no invariant reads an observation collection, which the flow checker refuses, proven by a plant; `subject_open` reads the subject as the request found it; reads of a kind return both observations and guards and metrics the uncorrected; and an attribute correction relabels the span it corrects, explicitly, `.corrected_by` on every row it relabels, which the runner does and its self-test proves. The runner refuses a correction of another subject's observation as `invalid input` and keeps the corrected fact's occurred time. An example's `occurred_at` waits for the runner to date a request, which it does not yet (`TODO.md`).

### D496
**Publishing with a migration left what refuses it, the order of its writes, its report's severities, proposals across it and what "live" means unsettled.** `cold-reading-review.md` §1 findings 5 to 11, §2 findings 19 and 20, §3 findings 6 to 16. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `publish-and-import.md` §1 to §3, `flow-format.md` §4.16, `declaration-syntax.md` §6.6 and check 23, `DESIGN.md` §5.9, §6, §7, §14 and the standard metrics, `storage-schema.md`'s `state_source` and `of_interval`, and `adversarial-harness.md` §1 say a publish leaves no violation nobody admitted, a decision resolved by fixing, a backfill or an admission, the preferred placeholder, with a notice for an admission over final-state objects; "live" in publishing means every object, defined in §14; a migration is one transition per object, in id order, carrying every mapping in a stated order, constraints added after it; a new invariant is evaluated over the objects as the mappings leave them; the approval compares reports per impact category at the dry run's fixed `now`, consulting no evaluator or metric; each impact has a severity; a publish invalidates the proposals it can no longer express; tracked members open and close at stated events; `state_source` is left by a migration; a kind's new invariant applies forward; `declaration_version` is the latest event's; and interval rows gain `.migrated`, the standard metrics counting such spans. The flow checker refuses a rename that changes its attribute's type or optionality and a mapping into a superseding state, each proven by a plant, and notices an admission no transition can discharge, which `service-v2.yaml`'s admission of `photo_when_done` draws.

### D497
**The import left its transaction, a refresh, the disposition file, a mirror's declaration, an erased object's values and a port-opened interval's actor unsettled.** `cold-reading-review.md` §2 finding 17, §3 findings 17 to 27. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `publish-and-import.md` §4, §6 and §8 and `DESIGN.md` §10 and §11 say `import_batch` is one transaction per batch and takes the decided disposition file, applied by class; a refresh that changes nothing writes nothing, and one whose legacy times precede the latest interval is refused; the dry run evaluates the mirror's own declaration, a mirror declaring invariants as `flow-format.md` §4.15 now allows; the built-in assertion keeps none of a declared one's rules; an erased object's personal attributes are skipped; admissions at import are listed by `exceptions`; `.recorded_from` is per object, from intervals; a field about an object not yet held is not ported, the dry run reporting it; and a port-opened interval records the legacy changer or `unknown`, never the importing actor, which the scenario checker now does, `metric-scenarios.md` §31's import line naming its changers. `library-api.md`'s `import_batch` takes the file.

### D498
**An evaluator's freshness, reuse, absent arguments and declared arguments were unsettled.** `cold-reading-review.md` §1 findings 12 to 15. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `DESIGN.md` §5.5 and §6 and `flow-format.md` §4.18 say the engine asks on every request and keeps no answer for another, `fresh` bounding the reported age and zero where undeclared, that an absent argument makes no call and leaves its guard unknown with the condition's remedy, and that the guards of every reachable transition are consulted; the schema takes `fresh` as a general duration and an argument as a type or reference and a description only; the customers condition's description follows. The runner asks nothing for an absent argument, proven by a self-test where a stubbed `satisfied` no longer applies.

### D499
**Erasure's reach over a merged group, across versions and to callers, its admissions, a group's inputs and a repeated erasure were unsettled.** `cold-reading-review.md` §1 findings 18 and 19, §3 findings 31 to 34. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `DESIGN.md` §8, `declaration-syntax.md` §6.4 and `flow-format.md` §4.13 and §4.19 say erasure reaches the whole group supersession joins, each member's erasure receiving the request's inputs by name, every value personal under any version, a publish newly marking one personal redacting it on objects already erased; that every object whose record it redacts gets an `erased` event; that it admits only an invariant it leaves violated; that `not_erased` refuses only a value that is not absent and never an erasure; and that erasing again records what it retried and writes nothing else, as `storage-schema.md` §9 says. The flow checker refuses a supersession joining types whose erasures require different inputs, proven by a plant; the runner passes a group's erasures the request's inputs and counts an erasure as an override only where it leaves an invariant violated; the customers metric says what it counts.

### D500
**Filing a proposal, a refused approval, a proposal's expiry and the flow change's lifecycle were unsettled.** `cold-reading-review.md` §1 finding 20, §3 findings 35 to 37. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `DESIGN.md` §9 says filing checks the transition, the object and the input types and leaves state and guards to approval, that a refused approval is one attempt row and no event, what a publish invalidates and that its mappings never rewrite a proposal, that an approval after a proposal's expiry is refused as `unavailable`, and prints `DeclarationChange`'s lifecycle whole, `SUPERSEDED` a plain final state; `flow-format.md` §11.3 says what filing checks, and the runner refuses an input a filing names wrongly.

### D501
**Delivery left events that are no transition, a pull's cursor and lag's clock unsettled.** `cold-reading-review.md` §3 findings 28 to 30. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `DESIGN.md` §7 names every event's transition, `migrate`, `import` and `redact` among them, says a filter naming none selects every event, measures lag by recorded time, makes `pull` read from the acknowledged cursor when given none, lets `acknowledge` move back, which revives, and refuses a revoked subscription's pull; §10 and `library-api.md` follow.

### D502
**Four of the adversarial harness's failure conditions could pass and fail the same engine differently.** `cold-reading-review.md` §3 findings 38 to 41. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `adversarial-harness.md` §1 counts declared transitions and assertions under the object's current declaration, exempting mirrors and retired types; exempts a surviving part and an admitted required attribute; reports a gap before the first recorded interval and fails any overlap with a silent span, ordering by occurred time; fails any value written to a personal attribute of an erased object; and holds requests' refusals, not operational calls', pruned rows excepted. `DESIGN.md` §7's legacy intervals end no later than the first recorded one.

### D503
**Metrics could compute different values over the same history: a combined metric's broadcast, `.held` on a span, gaps, closed stretches, flags, split pieces, percentiles, fixed measures and rounding.** `cold-reading-review.md` §1 finding 16, §2 findings 1 to 16 and 18 to 26. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `declaration-syntax.md` §6.9, §8.2 and check 56, `flow-format.md` §4.9 and §6, `DESIGN.md` §5.12 and `library-api.md`'s `MetricPage` say a combined metric's input lacking a dimension broadcasts its value, a group only a broadcast input has giving no row; `.held` on a span is the value after its transition's writes, read by position; a gap is a window over an object that existed before its record; a current span accrues nothing over the unbroken closed stretch the object is in, `time_in` following; each aggregate reads its own present bodies; a flag is evaluated on the declared groups, a read returning each with its group, and one whose condition is unknown is reported unknown; pieces are half-open and the window clips them before a filter reads them; a percentile's rank is exact and its `p` in `(0, 1]`; `transition_count` counts its transition by name with the standard exclusions, so the rule against two transitions between the same states goes, and with it the refusal of an assertion's count, whose reason was the same; `median_time_in_state` is the spans' median; a member reaching no value counts under absence, and set-valued dimensions through one set are taken per member; a reader's `filter` on a combined metric is refused; `.returns` reads every interval; a value is computed exactly and rounded once; and buckets have stated forms. The runner counts by name, stops a current span at the closed stretch and rounds a metric once, each proven by a self-test that fails with the rule reverted; the flow checker refuses a percentile outside `(0, 1]`, proven by a plant.

### D504
**Coverage, uniqueness, `range`, bound names, an abstract `summary`, `cascaded`, and the objects and order a refusal names were unsettled in the model's details.** `cold-reading-review.md` §1 findings 17 and 21 to 30. Found 2026-09-30.

**Resolved by ADR-0146**, 2026-10-01: `flow-format.md` §4.3, §4.8, §4.12, §4.14 and §11.4, `DESIGN.md` §5.5 and the model's check 37 say coverage reaches an assertion into a final state; uniqueness is partial over absence, a type scan over the other objects whose refusal names the existing holders, and spans a family when declared on a base; a range is an `int`, an absent or non-positive one running no step; a `result` is visible after it within its loop, and no bound name shares one with a member; an abstract base declares no `summary`; `cascaded` is the exact sequence the runner already compares; which objects each generated guard's refusal names, and that a nested aggregate adds none; and the order of a type's invariants. The flow checker refuses an uncovered assertion, a non-`int` range and a bound name shadowing a member, and the schema an abstract `summary`, each proven by a plant; the runner runs no step for an absent range. *(Corrected 2026-10-01, with D503: the range's plant was claimed here and in two commit messages before it existed. Once written, it showed that the check passed a set and a fraction, since the kind it read leaves a set untold and types every number literal alike; `range_kind` now tells both, and the plant refuses a set and `2.5` and accepts `3`. See `docs/LESSONS.md`.)*

### D505
**Recording, correcting and dating a request left a correction's subject and times, a caused transition's interval failure, what "changes" means, `now` in an effect, and what an expectation can state unsettled.** `cold-reading-2-review.md` §1 findings 1 to 13, 24 and 25. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `flow-format.md` §4.4, §4.8, §5, §11.3 and §11.4, `declaration-syntax.md` §4.2 and §6.8, and `DESIGN.md` §5.11 and §6 say a correction of another subject is `invalid input` and names its subject; `subject_open` reads the subject as the request found it, a stated exception to step 6; a correction's `.occurred_at` is the corrected observation's and its event the request's; every transition the request takes, a creation's included, records its occurred time, only the requested one checking a bound; a caused transition's interval failure refuses as a caused refusal does; "changes" means ends different, and where the check falls; `now` is the recorded time; the occurred time belongs to what an idempotency key identifies; an attempt is dated by its recorded time; an expectation may state the occurred time and a built-in member; a step may name `record` or `forget`; and a timestamp's grammar. The examples schema and the flow checker take `occurred_at` on an expectation, and the runner compares it, so the late start now shows its date: all seven dating examples fail against a runner that ignores the date. The runner generates each personal kind's `forget`, which an erasure takes as a caused transition, proven by a self-test. Item 12, a proposal's dating, is written with D509's proposals.

### D506
**When an evaluator is consulted, how `fresh` measures an answer's age, what a verdict too old gives, and check 61's scope were unsettled.** `cold-reading-2-review.md` §1 findings 20 to 23. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `flow-format.md` §4.18, `DESIGN.md` §5.5 and §6, and `declaration-syntax.md` §6.2 and check 61's row say consultation is judged from committed state, per element, a passed-over part and an excluded call consulting nothing; a function without `fresh` uses only an answer obtained for the request, an answer with no as-of time is taken as of its consultation, and a stub is live; a verdict too old leaves the guard unknown, refused as `temporal`; and check 61 is stated once, in the model, a transition's own writes excluded. The reference runner already consults an evaluator only when it evaluates the guard, and treats a stub as live.

### D507
**An attribute correction left where its span begins, whether it opens or merges intervals, which rows carry `.corrected_by`, its own row's `.held`, `changed_since` and its provenance unsettled.** `cold-reading-2-review.md` §1 findings 14 to 19 and §4 findings 6 and 7. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `flow-format.md` §4.13, `declaration-syntax.md` §6.4 and §6.9, and `DESIGN.md` §7's provenance row say a correction relabels the current interval from its start and opens none, a relabelled interval equal to the one before it merging with it; every row whose value or `.held` it changes, a state span included, carries the latest correction as `.corrected_by`; its own row credits the corrected value; its occurred time dates its event only; it is a write for `changed_since`; and its event's provenance is `corrected`, an observation correction's too. The runner merges, marks the rows whose `.held` changed and credits the correction's own row, each proven by a self-test that fails with the rule reverted.

### D508
**Erasure left its admissions, `not_erased` on `clear`, a group's order and inputs, erasing again, the reach per version, and supersession's edges unsettled.** `cold-reading-2-review.md` §2 findings 1 to 15. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `DESIGN.md` §5.5, §5.6, §8 and §10, `declaration-syntax.md` §6.4 and checks 26 and 60, `flow-format.md` §4.13, §4.16 and §4.19, `publish-and-import.md` §3 and `library-api.md`'s `history` say an erasure admits only what it leaves violated, on the object the invariant fails on; `not_erased` is decided with the generated guards, an `add` refused and a `clear` passing; a group's other members are erased after the requested erasure, in id order, once each, a member's refusal refusing as a caused one with the step `group erasure`, and a member holding nothing personal passed over; erasures in a group take the same inputs by name, type and optionality, and a type declares at most one; erasing again runs the whole erasure again; the reach is per written value, and a type keeps its erasure once it needed one; a publish's redaction, a backfill and a caller's redacted event are stated; pending proposals are invalidated with only their personal inputs redacted; a generated guard names its objects even where one is the object evaluated on; an assertion enters no superseding state; and `history(follow)` returns the group. The runner admits an erasure's violation on the object it fails on, following one hop of reference; refuses an `add` and passes a `clear` on an erased object; invalidates a pending proposal targeting it; passes over a member with no erasure; and reports a member's refusal as `call refused`. A self-test proves the first three, each failing with its rule reverted. The flow checker refuses erasures differing by type, a second erasure, an assertion into a superseding state and, against the version before, a dropped erasure once needed, each proven by a plant. Not run by the runner: an invariant broken two hops from what an erasure erased, and a proposal whose inputs flow into the erased object without targeting it.

### D509
**Proposals and subscriptions had no shape to file, decide or manage them, a refused `pull` could not be expressed, and filing, expiry, the `DeclarationChange` lifecycle and cursors were unsettled.** `cold-reading-2-review.md` §2 findings 16 to 26 and 35, and §3 finding 31. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `DESIGN.md` §5.9, §7 and §9, `library-api.md`'s `Request`, `EventPage`, `acknowledge` and `publish`, `publish-and-import.md` §1, `storage-schema.md` §12 and `flow-format.md` §11.3 say `Proposal` and `Subscription` are built-in types declared as `DeclarationChange` is, filed, decided and managed by requests on the write path, a `Request` marked `propose` with an optional expiry; filing checks what a request checks short of state and guards, a required input left out included, and a creation may be proposed; a proposal keeps the request's occurred time and context, its bound measured at filing; a refused approval is the proposed transition's attempt row and an applied one's `Satisfied` names the target; losing `proposable` invalidates; expiry refuses approval naming `expired`; a publish supersedes every other open change; the `DeclarationChange` lifecycle is printed as a table of transitions, kinds, states and guards with remedies; a new subscription starts at its creation's settled cursor, a cursor is exclusive, lag has named thresholds `get` returns, and a refused pull or acknowledgement is a value; and an engine upgrade that changes the built-ins has a dry run and an impact report, is the operator's recorded act, installs its own version and supersedes open changes. An example's `propose` takes `occurred_at`, and `invalidated` is an expectable proposal state. The runner keeps a proposal's occurred time, bounds it at filing and applies it at approval, and refuses filing that leaves out a required input, each proven by a self-test that fails with its rule reverted; a setup's refused approval already fails its setup.

### D510
**Uniqueness over an absent `with`, the order of inherited and machine invariants, the objects a refusal names, `cascaded`, the effect's order, bound names and a loop over values were unsettled.** `cold-reading-2-review.md` §2 findings 27 to 34. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `flow-format.md` §4.8, §4.12, §4.14 and §11.4 and `DESIGN.md` §5.5, §6, §8 and §10 say uniqueness is partial where any attribute it ranges over, or its scope, is absent; the order of a type's invariants is stated whole, its own declared, then inherited, then a machine's, then each state's requirement and each attribute's uniqueness; an argument to `changed_since` contributes no object; `cascaded` lists the transitions the request took in the order each began, an erasure's observation `forget`s included, and no `redact` or invalidation; the parent's effect runs in step order, writes, calls and creations interleaved; a bound name is no member and no reserved word, and a nested loop reuses none; a loop over values runs in ascending value order; and a type with no `summary` returns its id and state, a family each object's own type's, an abstract base extending another. The runner names a type's invariants in that order and loops over values in value order, each proven by a self-test that fails with the rule reverted; it already treats any absent part of a uniqueness as no collision. The flow checker refuses a bound name that is a reserved word or reused by a nested loop, proven by a plant.

### D511
**Publishing left renames, unchanged backfills, mirrors, standing admissions, cross-object invariants, `CHECK` order, the impact categories and a dozen mappings' edges unsettled.** `cold-reading-2-review.md` §3 findings 1 to 15, 26 to 36, 38, 39 and 41 to 43, and §4 findings 8 and 9. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `publish-and-import.md` §1 to §3 and §6, steps 3 and 5 rewritten whole, `DESIGN.md` §5.9, §5.12 and §6, `flow-format.md` §4.15, §4.16 and §7, `declaration-syntax.md` §2, §6.6, §6.9 and check 23, `storage-schema.md` §6, §8 and §10 and `adversarial-harness.md` §1 say a rename writes no event and a backfill that changes nothing writes none; a migration writes a mirror's objects and a family's through its base, never a retired type's; a standing admission is no decision; invariants are checked once, after all the mappings, over the objects written and those whose invariants read them; `CHECK`s are widened before the mappings and replaced after, `NOT NULL` applied after them; a span a publish opens is `.migrated`; the publish's events occur at the approval, the dry run's `now` recorded on the report; newly enforced clauses, gains and losses, the keys of `affected` and the approval's refusals `fatal`, `impact_unchanged` and `decision_unresolved` are defined; observations are read for a removed member and a kind's invariants; a dropped-and-added pair and a type changed in place are notices, an attribute made required counts as new, and a backfill leaving a required value absent is fatal; a stranded part, a mapping on a base, a set, compilation and a mirror's invariants are settled; a span keeps the state it recorded and `.returns` is fixed when recorded; `of_migration` keeps the order written; and the report and disposition shapes carry what the text requires. The flow checker notices a type changed and an attribute made required, and refuses an invariant admitted twice or a kind's invariant admitted, proven by a plant.

### D512
**The import left the built-in assertion's guards, refreshes, re-sent batches, a port's changers and `recorded_from`, silent spans, the new classes and its matching key unsettled, and the harness its declaration and mirrors' parts.** `cold-reading-2-review.md` §3 findings 16 to 25, 37 and 40. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `publish-and-import.md` §4, §6 and §8, `DESIGN.md` §5.12 and §11, `adversarial-harness.md` §1 and `flow-format.md` §4.15 say the built-in assertion evaluates no generated guard, so a legacy observation dated years back, one on a finished subject and a live part under a finished whole port as recorded, harness row 4 exempting mirrors; a refresh compares legacy times per dimension, leaves held intervals and entries as they are, and changes nothing only where nothing differs; the client skips an arrived batch; a port's changers are `unknown` where none is named, by identity where the store holds no actor, and an imported observation's recorder likewise; `recorded_from` is the latest applicable time over every tracked dimension; no legacy interval may overlap a silent span, the import refusing rather than trimming; the two new classes are `REFERENCE` and `FIELD`, decided by `DROP` or `EXCLUDE`, and "already holds" includes the same batch; an excluded object already held is left as last imported; the import matches by its legacy key, which survives erasure; and harness row 1 reads the installed version. The reference runner does not run the import's legacy intervals, so these are stated, not run.

### D513
**Metrics left the closed stretch's reach, `time_in`, `.held` on a port's span, percentile selection, integer division, flags' groups and rows, broadcast binding, `gaps`, row order, hops and abstract bases unsettled.** `cold-reading-2-review.md` §4 findings 1 to 5 and 10 to 30. Found 2026-10-04.

**Resolved by ADR-0147**, 2026-10-04: `declaration-syntax.md` §6.9, §6.11 and §8.3, `flow-format.md` §4.9, `DESIGN.md` §5.5 and §5.12, `library-api.md`'s `MetricRow` and page order, and `storage-schema.md` §3.1 say the closed-stretch rule covers a span still current, by occurred time, a span that ended keeping its duration, with the misleading example replaced; `time_in` is real elapsed time, as the author decided, correcting `cold-reading-review.md` §5 item 55 visibly; a span of zero length is one piece; a percentile is selected by row number with a literal `p`; `int / int` truncates toward zero; a timestamp is held to the second; a flag compares the rounded value on the `by` groups, over the rows a read selects, reading `version` or `actor_kind` only where `by` names it; binding a broadcast input's missing dimension leaves it whole, and one input has every dimension; a combined input is windowable where its own inputs are; `gaps` is a set of ids, a combined row's the union; a reader's window on an unwindowed metric and filter on a combined one are refused; rows sort in a stated order and the standard metrics' table follows their blocks; a hop and an actor-naming dimension are defined; a would-be refusal is recorded only on a request that applies, and a refusal's row carries its first invariant; and an abstract base has no standard metrics. The runner's `time_in` is real elapsed time, proven by a self-test that fails against the old definition; its integer division already truncates toward zero. The flow checker refuses a flag reading an undeclared dimension, a percentile of an expression, and a combined metric whose dimensions no one input has, proven by a plant.

### D514
**The text written for ADR-0147 contradicted other passages and regressed in about thirty places, among them which objects a publish's invariants are evaluated over.** `cold-reading-3-review.md` §5, fixes F1 to F27. Found 2026-10-04.

**Resolved by ADR-0148**, 2026-10-04: F1 to F27 of `cold-reading-3-review.md` §5 are each stated in their rule's home, the other statements citing it. Where the reference runner or the flow checker runs the rule it is proven: the runner empties a personal set on erasure, and the flow checker allows `temporal` only on a clause that asks an evaluator, accepts a personal set, refuses `redact` as a transition name and a family half ported as a mirror, and still refuses on the publish rules it already checked, each by a self-test, an example or a plant that fails with the rule reverted.

### D515
**One rule was stated in full in up to five documents, so each decision had to land in all of them and the copies drifted.** `cold-reading-3-review.md`, the cause of most of §5's fixes. Found 2026-10-04.

**Resolved by ADR-0148**, 2026-10-04, for every topic whose copies had drifted: publishing and the migration (`publish-and-import.md` §1 to §3, the DDL in `storage-schema.md` §10), recording (`declaration-syntax.md` §6.8), attribute corrections (§6.4), dating (§4.2), evaluators (§6.2), erasure's reach and records (`DESIGN.md` §8, the `erase` construct in the model's §6.4), metrics (the model's §6.9 and §6.11), the order of refusals (`DESIGN.md` §6, moved there from the format's §4.8), the import (`publish-and-import.md` §4) and filing a proposal (`DESIGN.md` §9). The other documents name each rule in a clause and cite its home, and the corpus checker resolves every such citation. Short summaries that remain elsewhere, framed as summaries, are converted where a restatement is found to add a condition.

### D516
**The third cold reading's other findings are edges a builder reaches, recorded as open questions.** `cold-reading-3-review.md` §5, its open questions. Found 2026-10-04.

**Open — deferred to the core by ADR-0148 decision 3.** Each is answered when the Rust core's first slice reaches it, the answer written into the rule's home citing that record.

*Answered 2026-10-05 by ADR-0154, the core's import:* C14's third case, C22 to C24, C28, C29 and C31 to C37, each written into `publish-and-import.md` §4 and §6, `library-api.md` §5 or `storage-schema.md` §6.

*Answered 2026-12-10 by ADR-0299*, at the author's direction the same day ("fix D516 for the next release"): the other 92, each read against the homes, the decision records and the core's code, and written into its home, every answer checked against the code first. Twenty were answered already, 61 the core settled with no home saying so, one a later decision removed, and ten are decided there. Fourteen were put to the author as ADR-0299 decision 5, and decided the same day as recommended ("go with your recommendations").

**Resolved** 2026-12-10, every answer written into its home. Deciding decision 5 found D731 to D744, where the core, the reference runner, a checker or the harness does not do what it decided, each to be fixed for the next release. Answering them found D713 to D729, where the core, the reference runner or a checker does not do what an accepted text says.

### D517
**The flow checker read a left-out input as deciding a request a state refuses first.** Its step 4 refused any example whose request leaves out an input the transition requires unless the example expects `invalid_input`. `DESIGN.md` §6 orders `actor_known`, `not_requestable` and `unavailable` before `invalid_input`, and the reference runner refuses such a request as `unavailable`, so the checker refused an example that holds. Found 2026-10-04 by the Flow Studio's slice 3: a session saving `finish` on a job just opened, which the runner refused as `unavailable`, was refused by the checker as `names`.

**Resolved** 2026-10-04: the rule allows a verdict the order of refusals decides before `invalid_input`, the actor's, `not_requestable` and `unavailable`, and still refuses any other. A plant in `scripts/check-flows.py`, `refusal_order_plant`, holds both: an example expecting `unavailable` with an input left out passes, and one expecting a guard's refusal is still refused; with the rule reverted the plant fails.

### D518
**The flow checker accepted an external transition from a state to itself, which the format forbids.** `flow-format.md` §4.8 states it: "No transition leaves a state for itself: an external transition always changes the state, and a change that keeps it is an internal transition" (ADR-0122). No step tested it: `restart: { kind: external, from: [WORK_IN_PROGRESS], to: WORK_IN_PROGRESS }`, added to a copy of `servicedesk.yaml`, gave 0 fatal from `scripts/check-flows.py`. It matters because the reference runner and the Rust core would read `entered_at` differently after one. The runner sets a state's entry time on every external transition (`o.entered[o.state] = ctx.at`). The core reads it from `of_interval`, which opens nothing for a value left as it was (ADR-0106). Found 2026-10-05 building the core's interval slice.

**Resolved** 2026-10-05: step 3, `names`, refuses an external transition whose target is among its sources, which §7's list of what the step refuses now names. A plant in `scripts/check-flows.py` holds it, the service example's `start` given `from: [OPEN, WORKING]`, and the probe above is refused. The core's own unit tests declared one, `archive`, now an internal transition.

### D519
**The reference runner held a base's uniqueness along one line of its family.** `flow-format.md` §4.14: "a `unique` declared on the base spanning the whole family, since the type scan it expands to ranges over every subtype" (ADR-0146). The runner compared an object only with objects of a type it is, or that is it (`scripts/flowrun.py`, the uniqueness in `failing_invariants`), so two siblings could share a base's unique value. A probe on 2026-10-05, a `Laptop` and a `Server` both extending an abstract `Asset` whose `key` is unique: the server took the laptop's key, `applied`, and only a second laptop was refused. Found writing the Rust core's family slice, whose test expected the server refused. No example has two siblings collide, so the replay could not show it.

**Resolved** 2026-10-05: a uniqueness spans the family of the type that declares the attribute, read from where the checker's `inherit` records it was declared, in the runner's check and in its remedy alike, and a self-test holds the sibling case. The core does the same.

### D520
**The storage design gave a reference into a family no table to name.** `storage-schema.md` puts each type's objects in its own table and declares a stored end's foreign key on its target, but the objects of a type with subtypes are in the subtypes' tables, so a key to the base's table refuses every one of them. Found 2026-10-05 by the Rust core's family slice: a reference to an abstract `Asset` naming a laptop failed with `FOREIGN KEY constraint failed`.

**Resolved** 2026-10-05: a reference whose target has subtypes takes its foreign key to the directory, `of_object`, which holds every object; the runtime checks the type, as it checks every reference, and the constraint stays the backstop that the object exists. `storage-schema.md` §3 states it, and the core does it.

### D521
**The built-in Proposal's states were spelt two ways.** `DESIGN.md` §9 names them `PENDING`, `EXECUTED`, `REJECTED`, `WITHDRAWN` and `INVALIDATED`, as every type's states and the built-in `DeclarationChange`'s are written, and `storage-schema.md` checks `t_declaration_change`'s in upper case; but `t_proposal` checked `('pending','executed','rejected','withdrawn','invalidated')`, the reference runner held them in lower case, and the Flow Studio's runner backend reported them so. Found 2026-10-05 writing the Rust core's proposal slice, whose read of a proposal reported `EXECUTED` where the replay compared it with an expectation's `executed`.

**Resolved** 2026-10-05: the states are the upper case `DESIGN.md` gives them. `t_proposal`'s constraint is corrected; `flow-format.md` §11.4 keeps an expectation's `proposal` in lower case, now said to be the state's name so written; the runner backend reports the state in upper case, and the studio's two players compare without case.

### D522
**The interval index had no column for a row's `.corrected_by`.** `declaration-syntax.md` §6.9 makes `.corrected_by`, "the event of the latest correction that changed its value or its `.held`", a member of every interval row (ADR-0147), and `storage-schema.md`'s `of_interval` held no such column, so a store could not answer it. Found 2026-10-05 adding corrections to the Rust core: a correction there had run as a plain transition, its provenance `observed`, which the core now records as `corrected`.

**Resolved** 2026-10-05: `of_interval` gains `corrected_by`, referencing the correction's event, and the core's schema has it. The core does not yet relabel a corrected tracked value's span, and leaves such a correction not run, naming the value. `of_interval` has no column for a row's `.held` either; whether it is stored, or derived from the other dimensions' rows at the row's entry, is left to the slice that relabels, and `TODO.md` lists it.

### D523
**An approval's `cascaded` read as listing the target's own transition.** `flow-format.md` §11.4 has `cascaded` list "the transitions the request took on other objects", and an approval is a request on the proposal, so the approved request's own transition, on the target, read as one of them; the delivery example `an_agents_proposal_is_executed_when_approved` lists only what that transition caused, and the reference runner, which records no event for the proposal, agreed with the example. Found 2026-10-05 by the Rust core's proposal slice, which records the proposal's `approve` first, as `DESIGN.md` §9 orders an approval's events (ADR-0148).

**Resolved** 2026-10-05: for an `approve`, `cascaded` is what the approved request caused, neither the proposal's `approve` nor the target's own transition; §11.4 says so, and the studio's two players pass over a proposal's own events.

### D524
**`import_batch` took a disposition file no document defined.** `library-api.md` §6's `import_batch` takes a `DispositionFile`, and neither it nor `publish-and-import.md` §6, which defines the file's classes, `ViolationClass` and `Disposition`, defines the file itself. Found 2026-10-05 reading the interface to build the Rust core's import.

**Resolved** by ADR-0154 decision 2: a disposition file is the list of §6's classes, each matched by its type, kind, rule and shape, its `id` being the dry run's label. Both documents define it.

### D525
**A refused import batch had nowhere to say why.** `publish-and-import.md` §4 refuses a batch whole, "naming the first row it could not place", and `ImportReport` held only `written`, `findings` and `refused_types`. Found 2026-10-05 with D524.

**Resolved** by ADR-0154 decision 3: `ImportReport.refusal` names the first object the import could not place, by type and legacy key, and why, `written` being zero.

### D526
**An example's import admitted whatever it violated.** An example's `import` step (`flow-format.md` §11.3) takes no disposition, and the reference runner admitted every invariant the imported object failed, with no decision and no reason; no example imports a violating object, so nothing showed it. Found 2026-10-05 with D524.

**Resolved** by ADR-0154 decision 4: an example's import is a one-object batch with an empty disposition file, so it admits nothing, and an object that leaves a required attribute out or violates an invariant refuses the step; §11.3 says so, and the runner's `import_object` refuses it, held by a self-test.

### D527
**A publish's redaction could break an invariant after the invariants were checked.** `publish-and-import.md` §1 step 5 checks every invariant once after the mappings, then redacts, on every object already erased, an attribute the version newly marks personal; writing that absence can violate an invariant that reads the attribute, and nothing said what then holds. Found 2026-10-05 building the Rust core's approval.

**Resolved** by ADR-0155 decision 6: the `redact` event admits every invariant the absence leaves violated, as the erasure it completes would have (`declaration-syntax.md` §6.4). §1 step 5 says so, and the core does it.

### D528
**A type-changed attribute's intervals had nowhere to go.** `storage-schema.md` §10 sets a type-changed attribute's column aside as `<name>__v<version>`, keeping its values readable, and said nothing of a tracked attribute's `of_interval` rows, which would otherwise be read under the new type. Found 2026-10-05 with D527.

**Resolved** by ADR-0155 decision 6: they are set aside under the same name, the open one closed at the publish event, and the attribute of the new type opens its own as a newly tracked member does. §10's table says so, and the core does it.

### D529
**Two modules checked together each declare a type `Service`, and a store holding both keeps one.** `people.yaml` declares `Service`, an actor type, "a system that can make requests", and `servicedesk.yaml` declares its own `Service`, "a service in the service registry", importing nothing. The flow checker checks every design module with `people.yaml` first, and the Flow Studio loads them together the same way; the format's rule 1 forbids a name a module shares with one *in its closure*, which `servicedesk.yaml`'s is not, so the checker passes it. But a store's library holds every type of every module it runs by name, "a name declared once across them" (`core/crates/objectflow-core/src/model.rs`, `Library`), and both the core and the reference runner key types by name, so the later module's `Service` silently replaces the earlier: in a store holding both, `people.yaml`'s actor type is gone. Found 2026-10-07 using the Flow Studio, where the page warned of two list entries keyed `Service`; checked by loading the bundle into the runner's sandbox, whose answer lists `Service` twice.

**Resolved** by ADR-0163 decision 5, the author deciding as recommended on 2026-10-07: `servicedesk.yaml`'s `Service` is `RegisteredService`, and the flow checker's check of files together, the core's checker and the core's library load, which a sandbox's load and a publish go through, refuse a type, enumeration or machine name two modules declare, naming both, `flow-format.md` §2 rule 1 saying so; a plant in each checker and a test of the load hold it.

### D530
**A publish's rename did not carry the attribute write index.** `storage-schema.md` §10 said a renamed attribute's column is renamed, "carrying the mapping", and nothing of its intervals or its `of_attribute_write` rows. The core carried the intervals and not the write index, so after a rename `changed_since` read no write of the attribute, and an erasure could not tell which version last wrote it. Found 2026-10-07 building erasure under earlier versions, by a test of an attribute renamed by one version and unmarked by the next, whose value survived the erasure.

**Resolved** in place: §10's row says both are carried under the new name, and the core does it, the test holding the write index after the rename and a mutation leaving it behind failing.

### D531
**A publish left standing an admission its version cures.** `publish-and-import.md` §1 step 5 checks every invariant once after the mappings and records each `admit`, and said nothing of a standing admission whose invariant the version's backfill makes hold, or which the version no longer declares, though §1 calls an admission on a final object one "a later publish's backfill may" discharge and `DESIGN.md` §6 runs steps 5 to 8, discharge among them, for each migration. The core discharged none at the publish; the next request on any object discharged it in its step 7, which checks every object, recording the discharge on an event of an object it had nothing to do with. Found 2026-10-07 while scoping a request's invariant check (ADR-0162), observed with a robot admitted at one publish and graded by the next one's backfill: the admission stood after that publish and was discharged by a request retiring another robot.

**Resolved** in place, as `DESIGN.md` §6 already reads: the dry run reports each standing admission the version cures as a notice, `discharged:<Type>.<invariant>`, and the publish discharges it on the object's migration event, an object no mapping changes receiving a `migrated` event carrying only the discharge, as one carrying only an admission does. §1 step 3 and step 5 say so, and `publish::tests::a_publish_discharges_the_admissions_its_version_cures` holds both routes to a cure, each part mutation-tested. Every admission standing in a store is then a violation that still fails.

### D532
**A kind's new invariant its old observations violate refused every later request.** ADR-0146 lets a publish add an invariant to an observation kind that recordings already made violate, reported as a notice, since it "applies to recordings after the publish" and nothing can change an observation; `DESIGN.md` §5.11 checks a kind's invariants "when it is recorded". The core's request step 7 and the reference runner's checked every object's invariants, so after such a publish every request, whatever it wrote, was refused as an invariant violation naming the old observation. Found 2026-10-07 while scoping a request's invariant check (ADR-0162), observed with a lab whose check kind gained `graded_a` over a check graded `OLD`: a request taking a new sample was refused naming the check. The runner, which runs no publish, cannot reach the state.

**Resolved** in the core, as `DESIGN.md` §5.6 and §6 step 7 already read: a request checks the invariants its writes could violate, those of each object it changed or made and, for a type whose invariants reach other objects, every object of that type, a kind's invariants on the recording alone (`request.rs`, `affected_by_writes`). The two tests `publish::tests::no_migration_reaches_an_observation` and `a_kinds_invariant_is_checked_on_the_recording_alone` hold it, and a mutation restoring the whole-store check fails the first. Every other answer is the whole-store check's wherever every violation in the store is admitted, which every route keeps, D531 completing the publish's part, but a kind's new invariant, whose violating observations stand unadmitted by ADR-0146; the replays and the backend comparison hold the rest to the runner's.

### D533
**`lookup` missed an identifier a publish made one.** A request that writes an external identifier keeps `of_external_id`, which `lookup` reads (`DESIGN.md` §10), and a publish kept nothing: an attribute the version newly marks external, one a backfill or a rename writes, and one it unmarks all left the table as it was. Found 2026-10-07 reading the table's writers while reading uniqueness by key (ADR-0162 step 3), and observed with a fleet whose robots' `serial` a version marked external: `lookup("crm", "R1")` answered nothing for the robot holding R1.

**Resolved** in place: the publish keeps each object's identifiers as its version marks them, every one it holds upserted and each no longer marked or held removed, a personal one of an erased object never indexed, since it is absent or redacted; `publish-and-import.md` §1 step 5 says so. Two tests hold it, a robot found once marked and not once unmarked, and a nick made personal and an identifier at once on an erased customer never found, each part mutation-tested. A store whose table missed rows before this is mended at its next publish, every identifier being upserted.

### D534
**The reference runner took a flow function for an evaluator wherever every evaluator is left unanswered.** An offer, and the studio's metric read over the runner, evaluate with `NEVER_ASKED`, a table answering every evaluator's call as unanswered, so nothing is asked (ADR-0048, ADR-0152). The runner consulted that table for any call on a named base before deciding the call was an evaluator's, so a flow function on a row or an object, `i.held(engineer)` or `this.intervals(engineer)`, was taken as an unanswered evaluator and read as absent: an offer listed a guard reading one as unevaluated where it decides it, and a metric grouped by a value held, or valued by a derived attribute over intervals, read absent. Found 2026-10-07 by comparing every declared metric's page through both backends after each example, where `service.yaml`'s `time_working` grouped a working job under no engineer in the runner and under its engineer in the core, and `handoffs_per_job` read absent in the runner and 0 in the core.

**Resolved** in place: only a call on a base that is no binder, no `this` and no attribute is an evaluator's and answered by the table (`scripts/flowrun.py`, `call`). The runner's self-test holds an offer deciding a guard on `this.time_in(OPEN)` and a page read asking no evaluator equal to the ordinary read, each failing with the defect restored; the studio's comparison now reads every declared metric, whole and grouped, through both backends after each example, and finds no difference.

### D535
**A pending proposal offered none of its decisions.** `DESIGN.md` §9 makes `approve`, `reject` and `withdraw` a proposal's transitions out of `PENDING`, "requested on the proposal like any transition", and §10's `availability` lists each requestable transition of an object. Both backends hold the built-in `Proposal` with no executable transitions, a request for a decision taking its own path, so `availability` on a pending proposal listed only labelling, in the core and in the reference runner alike, and a caller reading the offer could not see that a proposal can be decided. Found 2026-10-07 checking, before adding proposals to the Flow Studio's free play, what each backend offers on the proposal `delivery.yaml`'s example files.

**Resolved** in place, in both backends: a proposal offers its three decisions, each guarded by nothing of its own, the proposed request's guards being decided when an approval executes it, as §9 says; refused `actor_known` for an unknown actor, and `unavailable` in the proposal's state once it is no longer pending, as a request for one is; `invalidate`, only via a publish or an erasure, is not offered. The core's proposal test and the runner's self-test hold the offer pending, to an unknown actor and once decided; each of six mutations, three a backend, fails its side.

### D536
**A metric's page had no place for a state or member the installed version no longer declares.** `library-api.md` orders a page's states and enumeration members in declaration order (ADR-0127), and after a publish that removes a state, the intervals and transitions from before it still hold the state, which the installed declaration does not list. The core gave such a value no position, which its comparison puts before every declared one, an accident of how an absent position compares; the reference runner refused the read with a fault. Found 2026-10-08 building the runner's approval (ADR-0166), reading `Robot.time_in_state` after a version removing `HOLD`.

**Resolved** in place, in both backends: a state or member the installed version no longer declares follows those it declares, by name, as an absent value follows every present one; `library-api.md` says so. The publishing comparison reads the page after such a publish through both backends and holds its order, `READY`, `RETIRED`, `HOLD`.

### D537
**The core's dry run read the metric a guard reads.** `publish-and-import.md` §1 step 3 says the dry run "consults no evaluator and no metric", a transition whose verdict depends on one being neither gained nor lost and a clause newly enforced judged the same way. The core's dry run left an evaluator unasked and computed the metric, so a version guarding `retire` on `metric(priced) < USD 3.00` was reported as newly enforcing that clause on three robots and taking `retire` from two, by the metric's value at the dry run's `now`; a metric in a currency whose minor unit the core does not know refused the whole dry run as not run. Found 2026-10-08 by the publishing comparison, the reference runner (ADR-0166), written from the design, consulting none.

**Resolved** in the core: an evaluator can be made to read no metric, each read left unanswered as an evaluator's call is (`Evaluator::consulting_no_metric`), and the dry run's offers, before and after, and its judging of newly enforced clauses read none. A core test holds the report of a version guarding on a metric, and the publishing comparison holds it alike through both backends.

### D538
**A dry run counted a refused offer as waiting, by its guards' order.** §1 step 3 classes each offer "as `availability` lists it", a verdict waiting on an input, an evaluator or a metric being neither gained nor lost. Both backends classed an offer as waiting whenever it left any guard unevaluated: an offer refused on a `deny` clause that needed nothing it could not read was not a loss when a guard it could not evaluate was declared before the refusing one, and was when declared after, since `availability` stops at the first refusal; and an unevaluated `audit` or `warn` clause, which refuses nothing, kept an available offer from being gained or lost. The runner, besides, made any transition with a guard reading a metric wait, refused or not. Found 2026-10-08 with D537, the runner reporting no loss of `retire` on a robot refused on `graded`.

**Resolved** in both backends: an offer `availability` lists as unavailable is unavailable whatever it left unevaluated, and one it lists as available waits only on a `deny` clause it could not evaluate; §1 step 3 says so. The core's test swaps the guards' order and audits the metric clause; the publishing comparison holds each alike.

### D539
**The runner held recordings made before a publish to the kind's new invariant.** A kind's invariants hold of a recording as it is written, a recording never changes, and a version adding an invariant the recorded observations violate binds only the recordings after it (ADR-0146, D532). After every request, the reference runner checked every invariant of every object in the store, observations included, so once a version added a kind's invariant that an earlier check violated, every later request was refused on that check, a valid recording among them. Found 2026-10-08 by the publishing comparison, the core recording what the runner refused.

**Resolved** in the runner: an observation is checked only by a request that writes it, a recording or an erasure, as the core checks it. The publishing comparison publishes the lab's kind invariant, then records a refused check and an accepted one through both backends.

### D540
**The runner's erasure left a personal enumeration's intervals holding their values.** `storage-schema.md` §9 step 9 sets `value` to `NULL` in every interval row of an erased object's personal enumeration attributes, so the interval index agrees with the redacted events it is rebuilt from, each row judged by the version it was written under. The reference runner's erasure cleared the attribute's current value and left every interval it had held, so a metric over `intervals(tier)` still counted an erased customer's `GOLD`; the publish's redaction of a value a version newly marks personal on an erased object, written for ADR-0166's R3, did the same. Found 2026-10-08 probing the core and the runner through the studio's comparison, while building the runner's erasure across versions.

**Resolved** in the runner: after a request has written its own intervals, each erased object's intervals of an attribute personal now, or under the version that wrote the interval, its name taken back through later renames, hold no value; the publish's redaction clears the redacted attribute's intervals too. The publishing comparison reads the intervals by value through both backends after an erasure with no publish, after a version unmarking the attribute, and before and after a version newly marking it.

### D541
**The runner's import required an end of a relationship the other end stores.** Of a single end and a set end, the single one stores the relationship, and the set end is read from it (`flow-format.md` §4.3), so no write gives it a value. The reference runner's import counted such an end, `RobotModel.units`, the set end of `Robot.model`, among the attributes a placed object must provide, and refused every model the metric scenarios' port imports as failing `units_provided`, which the core imports. Found 2026-10-08 replaying the scenarios through the runner (ADR-0166 R4).

**Resolved** in the runner: an end the other end stores, a set end or a single end whose single opposite is the one marked `stored`, is required of no import. `tests/test_importing.py` imports a model without its units through both backends, alike, and fails without the fix.

### D542
**The runner's dry run stopped on a guard naming no condition.** A dry run goes on past the fatal findings of its checks, reporting everything, and where the rules they refuse cannot be run over the objects it reports the impact as `not_computed` (`publish-and-import.md` §1 step 4); the core does so. The reference runner's offers read each guard's condition by name, and a version whose guard named no condition, which its step 1 had refused, raised a fault out of the dry run instead, so a submission of such a version failed with a server fault rather than being refused as `dry_run_clean`. Found 2026-10-08 by the flow checker's plant of a `publish` step whose version the dry run refuses (ADR-0166 R5).

**Resolved** in the runner: an offer of a guard on no declared condition is not run, which the dry run's step past refused checks reports as `not_computed`, as the core's does. The plant, a `publish` of `service-v2.yaml` with a guard misspelled, is held by both checkers through the core's oracle.

### D543
**The runner's sandbox declared each type as the loaded version wrote it after a publish.** `declaration` returns a type as the version the store holds declares it (`library-api.md` §6). The studio's runner sandbox answers it from each type as its modules write it, which it built at `load` and did not rebuild when a publish installed another version (ADR-0166 R3), so after `service-v2.yaml` was published a job's declaration still named `photo`, where the core's named `completion_photo` and `site`; every request the runner decided was under the version installed, and only what it declared lagged. Found 2026-10-08, the comparison of every example given the reader its `publish` steps need, which it had lacked.

**Resolved** in the runner's sandbox: an approval rebuilds the declarations from the installed version's source, its modules in import order, and a reset returns them to the loaded version's. The publishing comparison reads each changed type's declaration after a publish, and the comparison of every example plays the examples' publishes through both backends; each fails without the fix.

### D544
**Check 44 refused a mirror's minted identifier, counting no creation as writing nothing.** Check 44 refuses a scope naming "a reference or attribute that any one of the type's creations does not write", and a format placeholder reaching through one that "any creation does not write" (`declaration-syntax.md` §10). Both checkers compute what every creation writes as the intersection over the type's creations, which over none is empty, so a type with no creation, a mirror, failed every scope and every placeholder, though no creation of it fails to write anything; an abstract type, which has none either, was exempted by name. Found 2026-10-08 building ADR-0168, whose port declares every type of the journey a mirror.

**Resolved** by ADR-0169, in the flow checker and the core's checker: the two clauses are decided only for a type with a creation, and a mirror may declare a minted identifier. A case of the flow checker's self-test, a mirror whose identifier is scoped and formatted by what it holds, is accepted by both through the core's oracle, and the plant of a type with creations that does not write its scope is still caught; each half of the change reverted fails them.

### D545
**The core's checker oracle compared findings as sets, so a finding made twice agreed with one made once.** The oracle (`core/crates/objectflow-core/tests/checker_oracle.rs`) holds the core's checker to the flow checker by each finding's file, line, severity, code and message (ADR-0156 decision 4), and collected both sides into sets, so the core making a finding twice on a line where the flow checker made it once was no difference. Found 2026-10-08 mutation-testing check 12: a core reporting every closing of one cycle, where both checkers report it once, passed the oracle.

**Resolved** in the oracle: it counts each finding on both sides and reports a finding missed or extra by how many. Every one of the 303 recorded checks agrees counted, so no duplicate had been hiding, and the mutation it let pass now fails.

### D546
**The core read a derived amount or decimal summed over nothing as the integer 0, where the runner read its zero.** A sum over no elements is 0 of its element type (`declaration-syntax.md` §8.3). The reference runner's service encodes a derived attribute by its expression's kind, so a claim with no lines totals `USD 0.00` and a batch with no lots weighs `0.00`; the core typed the empty sum only where the expression yields a duration (`metric.rs`, `typed_derived`), on the reading that an amount's zero needs a scale nothing there gave, and answered `0` for both. The currency's minor unit was there all along (`value.rs`, `minor_unit`), and a decimal's kind carries its scale. Found 2026-10-06 fixing the duration's zero, recorded in `TODO.md` as reached by no example; confirmed 2026-10-08 by the two tests below, each failing with the core's answer.

**Resolved** in the core: an empty sum whose expression yields money is the currency's zero at its minor unit, and one that yields a decimal is zero at its scale. The publishing comparison reads both, a claim with no lines and a batch with no lots, alike through both backends; each fails with its half of the fix taken out.

### D547
**The core answers an invariant that fails on an object the request creates with no remedy.** `library-api.md` §4 types each `InvariantFailure.remedy`, and the verdict's, as a `Remedy` inferred by a stated rule (`self_serviceable` where the transition takes an input it writes to a value the invariant reads, else `dependent` where it reads another object, else `unreachable_from_here`), and `DESIGN.md` §5.5 says every refusal names a remedy class. The procurement draft's `Approval.not_own_requisition`, on an approval its requisition's `manager_approves` creates, reads the approval's `approver_id` and the requisition's requester; the core answers its failure `{"kind": "invariant_violated", "remedy": null, "failures": [{"object_id": "approval-9", "type": "Approval", "invariant": "not_own_requisition", "remedy": null}]}`. The reference runner does not compute the remedy of an invariant failing on an object other than the one requested (its notice `notrun`), so no example reaches it. Found 2026-10-10 by the procurement review (`procurement-cold-draft.md` §3, P1), by the drafter's probe, rerun.

**Resolved** 2026-10-10 in the core and the reference runner alike, with ADR-0173 decision 1: the remedy is inferred on any object an invariant fails on, what the request writes to an object it creates or calls, one hop away, being that step's inputs and the effect of the transition it takes; an invariant reading `this` reads others, `dependent`; and a value written from the actor and read by the invariant makes the remedy `delegable`, ahead of the other three. The procurement draft's self-approval now answers `delegable` where it answered `null`, and the integrating agent's refusal for confirming a line's nature `delegable` where it was told `self_serviceable`. Each backend has the case of a part created with the actor's id under an invariant against its requester, which disabling the `delegable` inference fails in each; `reimbursement.examples.yaml`'s `agent_cannot_confirm_nature` expects the remedy; `DESIGN.md` §5.5 and `library-api.md` §4 say so. The runner no longer reports such an example as not run.

### D548
**The two backends compare an example's expected value with a derived attribute by different rules.** An example writes a value "as the attribute or input it fills declares" (`flow-format.md` §11.3). For a derived amount, the runner holds a number without its currency and the core the amount, so `values: { total_sgd: SGD 1250.00 }` fails the runner ("expected total_sgd to hold SGD 1250.00, and it holds 1250") and passes the core, and `1250.00` the reverse; the drafter measured five such examples. For a derived decimal, `price * price - price` at a price of `1.50`, written `0.75` or `0.7500` passes both, `"0.7500"` passes the core only (the runner: "it holds 3/4"), and `"0.75"` neither (the core: "it holds 0.7500"), by a probe run through the flow checker and through the Flow Studio's replay against the core. No example of the corpus expects a derived amount or a quoted derived decimal, so the replays' comparisons cannot see it; the two backends' wire forms of a derived product were not compared. Found 2026-10-10 by the procurement review (P2).

**Resolved** 2026-10-10 in the reference runner, the core's examples runner and the Flow Studio's replay alike: a derived attribute's expected value is judged as a stored value of its kind, the runner typing it by its expression and the core and the replay by the wire's notation of it, so an amount compares by its number and a decimal by value at any scale; and an amount's currency, where it is written, must be the attribute's, for a stored value as for a derived one, which no comparison had checked. `reimbursement.examples.yaml`'s `a_claim_totals_its_lines` expects a claim's derived total, `USD 140.00`, through both backends. Probed: a derived decimal written `0.75`, `0.7500`, `"0.7500"` and `"0.75"` passes both, a derived amount written with its currency or bare passes both, and one in another currency, or a stored amount in another, fails both, the runner now naming the value it holds as the format writes it. `flow-format.md` §11.3 says so.

### D549
**Check 24 does not type a product of decimals, so a scale mismatch after `*` passes.** `declaration-syntax.md` §8.3 makes `decimal(p1,s1) * decimal(p2,s2)` a `decimal(p1+p2, s1+s2)` and lets `+` and `-` take decimals of one scale, and check 24's row says aggregates over typed collections are typed. With `price` a `decimal(10,2)`, `price + rate` over a `decimal(18,4)` is refused ("adds decimals of two scales, 2 and 4"), but `price * price - price`, `sum(l in lines: l.share) * 1.00 - price` and `sum(l in lines: l.share * l.share) - price` each pass both checkers, the flow checker with `0 fatal` and the core's dry run with no check 24 finding. The procurement draft's `received_value - invoiced_value`, scales 4 and 2, passed the same way. Found 2026-10-10 by the procurement review (P22), narrowed by those probes.

**Resolved** 2026-10-10 in both checkers: a number literal carries its written scale, a product of decimals is of the sum of their scales, an int's scale being 0, and a quotient is of its left operand's type, as §8.3 states; a literal still takes the other operand's type in a sum or a comparison. Five planted cases, a product, a literal in a product, a quotient, a sum of products and what still types, are each judged alike by the core through its oracle; the corpus makes no new finding. Making the core's product scale unknown again misses three of them, its quotient taking the right operand's type one, and the flow checker's product scale unknown three, each by the full run.

### D550
**The checkers refuse `i.held(<member>)` in a formula metric, which the reference documents.** `declaration-syntax.md` §6.9 writes `by engineer = i.held(engineer)` and lists `.held(<member>)` among an interval's members, and a fixed measure's `group_by` converts to it (`flow-format.md` §6). Written in a formula metric's `dimensions` (`owner: i.held(owner)` over `source: intervals`, `item: i`), both checkers refuse it: `metric owner_wait reads 'owner'; a metric reads its rows through 'i'`, the free-name scan reading the argument, a member of the row's object, as a name of the metric's own. Found 2026-10-10 by the procurement review (P8), by a probe through the flow checker and the core's dry run.

**Resolved** 2026-10-10 in both checkers: the argument of `<item>.held(…)` is read as a member of the type whose spans or transitions the rows are, and refused where the type declares no such member, `metric … reads i.held(<m>), and <T> has no member '<m>'`. Two plants in the service example, a formula metric by `i.held(engineer)` checked clean and one misspelt refused, are judged alike by the core through its oracle; taking out the exemption fails the clean plant in each checker, and the core's member check the misspelt one. Found alongside it: a publish report keeps one finding per code with the first's message, on both backends, so a dry run of a module with two `check:names` findings shows one; that is the report's grouping (`publish-and-import.md` §2), and the checker lists them all.

### D551
**Check 13 refuses a creation that names its result when the created transition is only via its creator.** `create: { type: T, transition: t, inputs: { … }, result: r }` converts to `create r = T.t(…)` (`flow-format.md` §4.8), and check 13's search for a parent that reaches an only-via transition misses that form. A probe: `Order.add_line` creating a `Line` by `Line.add`, `only_via: [Order.add_line]`, passes without `result:` and fails with only `result: made` added, `Line.add names parent Order.add_line, which never reaches it`, in the flow checker and in the core's dry run, which is not accepted. Found 2026-10-10 by the procurement review (P9).

**Resolved** 2026-10-10 in both checkers: a creation reaches the transition it creates by whether or not it names its result, the flow checker reading `create r = T.t(` as it reads `create T.t(`, and the core, which had copied the pattern's blind spot as a rule on `result`, counting every creation. A plant, the parts module whose `add_line` names its created line, checks clean and is judged alike by the core through its oracle; restoring either checker's old reading refuses it.

### D552
**`get` answers `null` for a set reference, which is never absent.** "A set, of values or of references, is never optional and never absent" (`flow-format.md` §4.3). A probe against the core: `get` of a claim holding one line answers `"lines": null`, beside a derived `total` that sums it; the drafter reports the runner's wire alike, and `Department.members` the same. Found 2026-10-10 by the procurement review (P14, I12).

**Resolved** 2026-10-10 in the core's service and the studio's server alike: `get` reads each attribute as an expression reads it, so an end the other side stores answers its members' ids, and an empty list where there are none. A test through both backends at once reads a claim's `lines` as `[]`, then as its one line, alike; the core reading the stored value alone again fails it.

### D553
**No verdict is named for proposing a transition that is not proposable, and the backends differ.** A request's `propose` files it as a proposal (`library-api.md` §3), `DESIGN.md` §5.4 marks a transition proposable and §9 defines the proposal; none says what a proposal of another transition answers. The core answers `{"kind": "not_requestable", "remedy": "unreachable_from_here", "parents": []}`, the verdict of an only-via transition; the runner raises a fault (`scripts/flowrun.py:2985`, `ExampleError`; through the studio's server a `400`, by the integrator's run). The Flow Studio's sentence for an empty `parents` (e548739), "Only another transition may take it", is wrong for it. Found 2026-10-10 by the procurement review (I20), by a probe against the core.

**Resolved** 2026-10-10 by ADR-0173 decision 3: a verdict of its own, `not_proposable`, remedy `self_serviceable`, send it as a request instead, after an unknown transition is refused `unknown_transition` as before, in the core, the reference runner and the wire; `DESIGN.md` §5.5, `library-api.md` §4, the Flow Studio's wire types and its sentence ("It cannot be filed as a proposal; it may be requested directly.") say so. A test through both backends at once files a proposal of a job's `start` and of a transition the type lacks; the core answering `not_requestable` again fails it.

### D554
**An amount past the store's range is a fault, not a refusal.** A probe against the core: `ExpenseCategory.define` with `policy_amount: "USD 99999999999999999999.00"` answers `500 {"fault": "the store: a decimal past 64 bits"}`, and the integrator found a line's amount alike. A value the caller sent that its type cannot hold is an input of the wrong type, refused at `DESIGN.md` §6 step 4 as `invalid_input`; a `500` reads as the store failing, and a client retrying faults retries a typo. Found 2026-10-10 by the procurement review (I8).

**Resolved** 2026-10-10 with ADR-0173 decision 9: an amount or a decimal of more than 18 digits at its scale, and an int past 64 bits, is refused at step 4 as `invalid_input`, its reason `out_of_range`, in the core's decoder and the reference runner alike. The core's decoder tests the boundary, `USD 9999999999999999.99` taken and `USD 10000000000000000.00` refused, and a test through both backends at once refuses `USD 99999999999999999999.00` as a line's amount and as a category's policy alike.

### D555
**The wire's faults and reads break ADR-0150's shapes, and unknown keys are ignored.** ADR-0150 decision 1: "A fault is a `4xx` or `5xx` with a `fault` message: a body that is not the operation's, an operation that does not exist". Probes against the core: a body that is not JSON answers `400` with the plain text `Failed to parse the request body as JSON: …`; an operation that does not exist, `404` with an empty body. Not found differs by read: `get` `200 null`, `history` `200 {"events": []}`, `availability` `404` with a fault, a request the verdict `not_found`. A key the operation does not take is ignored, so `"fitler"` for `filter` widens a query to every object and `"limit": 0` returns them all; and `availability` names its object `id` where `request` and `check` name it `object_id`. Found 2026-10-10 by the procurement review (I13, I18, P15).

**Resolved** 2026-10-10 by ADR-0173 decision 12, in the core's service and the studio's server alike: a body that is not a JSON object, an operation that does not exist and a GET each answer a JSON `fault` (`400`, `404`, `405`), and a key an operation does not take is a `400` fault naming it, each operation's keys the arguments `library-api.md` names it and a request's the fields of `Request`; `get`, `history` and `availability` of an object that does not exist each answer `null`, `library-api.md` §5 typing the two as optional. Probed against the core, and tested through both backends at once: a misspelt `follow` on `get` and `inputz` on a request refused alike, `/v1/nope` a `404` alike, and the three reads of an absent claim `null` alike. `availability` still names its object `id` where `request` names it `object_id`, as `library-api.md` §5 and §3 have them.

### D556
**A filter compares a reference with a string silently, and reads an unquoted id as a subtraction.** Probes against the core, over claim lines: `filter: claim == "claim-3"` answers `200` with no items; `claim == claim-3` answers `501 {"fault": "not run: Object(\"claim-3\") - Int(3)"}`; `claim.id == "claim-3"` finds the line. A reference compared with a string does not type (check 24's reading of `==`), and a filter, read at request time, is not checked at publish, so the mistake costs an empty answer rather than a refusal. Found 2026-10-10 by the procurement review (I12), whose claim that lines cannot be queried by their parent's id the third probe corrects.

**Resolved** 2026-10-10 in the core, whose service alone answers a query: a filter comparing a reference with a string, either way round, or computing with one, is refused `malformed_filter` before it is evaluated, so `claim == "claim-3"` and `claim == claim-3` are refusals where one held for nothing and the other faulted; `claim.id == "claim-3"`, a member through the reference and a reference compared with one are not. A test of the core's query covers the six; disabling the check fails it. `library-api.md` §5 says a reference is compared by its `.id`; the refusal carries its code and no hint, as every refusal of a page does.

### D557
**`approvals.yaml`'s `PurchaseRequest` declares `item`, which nothing writes.** `PurchaseRequest` binds `ApprovalFlow`, whose `start` takes no input, and nothing in the module or its examples writes `item`, so it is null on every request; the integrator's `start` with `item` was refused `invalid_input ["item"]`, and chose another sample. `ExpenseClaim` beside it replaces the machine's start with `file_claim`, which takes its amount. No check notices an attribute of an owned type that no transition, creation or migration writes. Found 2026-10-10 by the procurement review (I25).

**Resolved** 2026-10-10 in the samples. `PurchaseRequest` keeps beginning by the machine's `start`, which `a_purchase_is_started_in_draft` exists to show, and gains `describe`, which names its item while it is a draft; the setup said to be for a monitor now describes one. A scan of the corpus for an optional attribute of an owned type that no input, assignment, creation or call writes found three more, each repaired the same way, with an example: `Subtask.assignee` in `issues.yaml` (an `assign` transition) and `Incident.asset` in `servicedesk.yaml` (`link_asset`); its fourth hit, `Asset.service`, is written by the asset machine's `deploy`, which the scan did not follow. A notice for such an attribute, which has to follow inheritance, machines, a relationship written from its far end and migrations to be quiet where it should, is in `TODO.md`.

### D558
**The README and the engine's entry points mislead a newcomer.** `README.md` line 7 says "There is no runnable code yet", while the core's service, the reference runner and the Flow Studio run, and a page later that the core "is being built in Rust behind an HTTP service". Its "Built for AI agents" says "Agent tool definitions are generated from the declaration" in the present tense, where `renderers.md` says of its rendering "nothing generates it yet". The Flow Studio's `core.py:51` sends a reader to `core/README.md`, which does not exist, and no document gives the command that starts the service. `objectflow-service --help`, and any unknown flag, starts the service on port 8712. Both agents spent their first hour on whether anything runs. Found 2026-10-10 by the procurement review (P6, P13, I1, I19), each reproduced.

**Resolved** 2026-10-10 with ADR-0173 decision 7: the README says what runs, a design under review with a running core and no deployment's service yet; shows its example in the YAML authors write, the refusal as the wire gives it; speaks of agent tools as decided, not built; and opens a getting-started section on three guides, `docs/guides/write-a-flow.md`, `integrate.md` and `wire.md`, and on `core/README.md`, which the Flow Studio's message now finds. `objectflow-service --help` prints its usage and an argument it does not take is an error, status 2. The author may want the status line in their own words.

### D559
**A `file` attribute's wire form is unspecified, and the core takes any string.** `DESIGN.md` §5.2: a file attribute "holds a content-addressed reference to a blob in external storage with its hash, size, media type and provenance" (ADR-0017). ADR-0150 decision 2, the wire's notation, names no form for a file, and the core accepts `"receipt": "quote-4471.pdf"`, a name that addresses nothing, and the integrator found a JSON object with a hash refused. Found 2026-10-10 by the procurement review (I26), by a probe against the core.

**Resolved** 2026-10-10 by ADR-0173 decision 11. A file is a value of its own in the core, `Value::File`, and the runner's `("file", hash, size, media type)`; the wire reads and writes it as `{"hash": "sha256:<64 hex>", "size": <bytes>, "media_type": "<type>/<subtype>"}`, refusing a name `wrong_type` and an object with a missing or extra key, another hash, a negative size or a media type with no subtype `malformed`, on both backends alike (`test_publishing.py`'s `test_a_file_is_its_reference_alike`, each backend's refusal mutated away failing it). An example still names a file, as the file whose content is the name (`flow-format.md` §11.3), or writes the object; the agent tools render a file input as the object.

### D560
**The reference runner's wire refuses an actor named by its identity, and faults on a login given as a reference.** "A request's actor is the object whose actor identity the request names" (`DESIGN.md` §5.8). Through the Flow Studio's server with the runner, over `reimbursement.yaml`: an actor `{"id": "alice@corp"}`, an employee's `user_id`, its actor identity, is refused `unsatisfied actor_known`, which the core accepts, as it also accepts the object's id; and `inputs: {"claimant": "alice@corp"}` answers `500 {"fault": "KeyError: 'alice@corp'"}`, where the core refuses `invalid_input ["claimant"]`. Found 2026-10-10 by the procurement review (P15, I9), by a probe.

**Resolved** 2026-10-10 by ADR-0173 decisions 9 and 13. A reference input naming no object is refused on the runner as on the core, `invalid_input`, its reason `no_such_object`; and the runner's wire resolves an actor as the core does, by the object's id, else by the actor identity it names, so a request by `alice@corp` is the employee's on both. `DESIGN.md` §5.8 names both forms; a test through both backends at once requests by identity and by id alike.

## Found by the second procurement review, 2026-10-10

Two agents new to ObjectFlow built the procurement brief again at commit `c494d5c`, after D547 to D560 and ADR-0173 were built ([`procurement-second-review.md`](procurement-second-review.md)); each finding below was reproduced, or its claim corrected, before it was entered.

### D561
**The README says a deployment's service is not yet built.** README.md's status line said so after ADR-0174 built it, while `core/README.md`, the guides and `--help` described `--store`. Found 2026-10-10 by the second procurement review (integrator), by reading.

**Resolved** 2026-10-10: the status line says the core runs as a sandbox's and as a deployment's service, ready to pilot on one machine and not yet for production, and why.

### D562
**An event's consulted verdicts sit inside its payload, not at the top level the library's `Event` gives them.** `library-api.md` §5 types `Event.consulted` and `Event.as_of`, each by guard; the core wrote them as `payload.consulted` with `as_of` and `values` inside, and the wire reference said nothing of either, so the integrator, reading `reads`, reported the verdict missing from the record. A probe on a sandbox settling a transfer the bank evaluator cleared found `payload.consulted.cleared.values` holding `bank.cleared(T-1): satisfied`. Found 2026-10-10 by the second procurement review (integrator), its claim that the record omits the verdict wrong as stated.

**Resolved** 2026-10-10: the wire's event carries `consulted` and `as_of` by guard at its top level, the payload its inputs alone; the scenarios' replay reads them there, and `deployment.rs` asserts the endpoint's verdict on the settle event. `wire.md` shows an event whole.

### D563
**A slow evaluator endpoint holds every request.** ADR-0175's service asked the endpoint between attempts but under the service's one lock, so a plain `get` sent while a submit's endpoint timed out waited for it: 1.75 s of the integrator's 2 s timeout. Found 2026-10-10 by the second procurement review (integrator), by measurement, and confirmed by reading `consulting`.

**Resolved** 2026-10-10: the service lets go of its lock while an endpoint answers, each attempt taking it again, in `block_in_place` so the runtime serves others; `deployment.rs` holds a read under half a second during a slow call, and holding the lock across the call fails it at 0.76 s.

### D564
**The generated tools cannot read, though each tells the agent to call availability first.** `tools` rendered a tool for every transition, observation kind and metric, and no read, while 28 of the integrator's 34 tool descriptions said "Call availability(object_id) first". Found 2026-10-10 by the second procurement review (integrator), by reading `/v1/tools`.

**Resolved** 2026-10-10: both renderers add `get_object`, `object_availability` and `query_objects`, the last's `type` an enumeration of the declared types, and each transition's description names `object_availability`; the tee compares them and `test_tools.py` asserts them. `renderers.md` §3 says so.

### D565
**A metric by a recorded identity is not marked as naming a person.** The guide records who acted as `assign … actor.id` into an `identity` attribute; a metric whose dimension reads it, a per-approver turnaround, was not in `person_dimensions`, which marked only objects of actor types and a row's `.actor_id`. Reproduced on both backends with a request approved by `ana`: `person_dimensions: []`. Found 2026-10-10 by the second procurement review (both agents).

**Resolved** 2026-10-10: on both backends, a dimension reading an `identity` attribute of the row's object, or of one its single references reach, is marked (`flow-format.md` §4.9); a tee test asserts `Request.approvals_by_approver.approver` alike.

### D566
**Who acts does not count as provably present for what a state requires.** `actor.id` and `actor.kind` are on every request, yet a state requiring an attribute assigned from either was refused `required`: `Request.approve enters APPROVED without setting 'approved_by'`. Reproduced with the flow checker. Found 2026-10-10 by the second procurement review (both agents).

**Resolved** 2026-10-10: both checkers count `actor.id` and `actor.kind` as provably present (`flow-format.md` §4.5); a planted module requiring who approved is clean, and the identity plants hold it.

### D567
**The coverage notice asks for examples of transitions no request may name.** Its second part, the transitions no example requests as the request under test, listed 13 `only_via` transitions of the drafter's module, which no example can request. Reproduced over `reimbursement.yaml`. Found 2026-10-10 by the second procurement review (drafter).

**Resolved** 2026-10-10: both checkers leave a transition only via others out of that part, taken; it stays in the first where nothing takes it (`flow-format.md` §11.5).

### D568
**A metric expectation reads a value that is also an alias as the alias's object.** An example expecting a metric's identity dimension `approver: mark`, where `mark` was also the user's alias, failed on all four players, the alias resolving to the object's id; and the failure printed the runner's raw row, a duration as `7200`, beside the expected `2 h`. Reproduced with a one-example module. Found 2026-10-10 by the second procurement review (drafter).

**Resolved** 2026-10-10: the runner, the core's run, the replay and the web player accept the text as written or the alias's object, and the runner prints a metric's duration as an example writes it; the identity plants, the replay tests on both backends and a web test hold it.

### D569
**A metric read's filter naming what its rows do not bind answers nothing.** `Request.time_in_state` filtered `state == Request.OPEN`, the member without the item `i.`, answered no rows and no refusal on both backends, and `nonsense == 3` answered 501 on the core and no rows on the runner. Reproduced on both. Found 2026-10-10 by the second procurement review (integrator).

**Resolved** 2026-10-10: a filter that does not parse, or starts from a name other than the metric's item, an aggregation's own, `now`, a type, an enumeration or a kind of actor, is refused `malformed_filter` on both, alike by a tee test (`library-api.md` §5, `wire.md`).

### D570
**A `get` or `history` naming no object answers null.** `wire.md` §1 makes an argument left out a `400`; `/v1/get {}` answered `200 null`, as for an object that does not exist. Reproduced on the core. Found 2026-10-10 by the second procurement review (integrator).

**Resolved** 2026-10-10: both backends answer `400`, `get names an object's id`, and the same of `history`; the faults test holds it alike.

### D571
**A tool's money pattern accepts more places than its currency has.** `^SGD -?[0-9]+(\\.[0-9]+)?$` let a model send `SGD 95.005`, which the engine refused `malformed`. Found 2026-10-10 by the second procurement review (integrator).

**Resolved** 2026-10-10: both renderers bound the places by the currency's minor unit, none for a currency with none; `test_tools.py` refuses `USD 120.005` by the schema.

### D572
**The import batch's JSON is documented only in a test and the core's source.** `wire.md` listed `import_batch`'s keys and not a batch's shape; both agents copied it from `test_golive.py`, and the drafter read `imported_object()` for `created_at` and `entered`. Found 2026-10-10 by the second procurement review (both agents).

**Resolved** 2026-10-10: `wire.md` shows a batch object with every key the service reads, the sequences and the legacy kinds, and the disposition file's form.

### D573
**The evaluator endpoint's call is shown only in an ADR.** The integrator's bridge read the arguments by name, crashed on the positional array ADR-0175 shows, and every request was refused `temporal`, the reason only on the engine's stderr. Found 2026-10-10 by the second procurement review (integrator).

**Resolved** 2026-10-10 in the guides: `wire.md` gives the call and the answer, the arguments in the order the function declares them, and where a failing integration shows. The verdict's not computing which evaluator went unanswered stays in `TODO.md` (`unknown`).

### D574
**The guide's pattern for who acted, written through references, vetoes later changes to what it reads.** "Approved by the requester's manager", an invariant `approver == requisition.requester.manager.user_id`, refused HR changing the requester's manager after the approval, `invariant_violated … dependent`, since an invariant holds at all times. Found 2026-10-10 by the second procurement review (drafter), its module kept as `procurement.v0-invariant-through-references.yaml`; by design (`flow-format.md` §4.6), and the guide did not warn.

**Resolved** 2026-10-10 in the guide: `write-a-flow.md` §5 says to copy the fact onto the record when the decision is made and constrain the record's own attributes. A checker notice for it is a question for the author (the second review's §5).

### D575
**The go-live's constraints on the model are found only by trying.** A reference from a family brought in to a type the store owns makes that type a mirror too, so an order naming its requisition makes 15 of 16 types mirrors; and the import checks invariants, never guards, so a legacy over-receipt went in unseen. Both by design (`flow-format.md` §4.15, `publish-and-import.md` §4), unsaid where an author plans a go-live. Found 2026-10-10 by the second procurement review (both agents).

**Resolved** 2026-10-10 in the guides: `publish-and-import.md` §7 and `write-a-flow.md` §5 say to keep such a link on the new side and that a rule legacy data may break is checked at go-live only as an invariant.

### D576
**The built-in label offer on every object is unmentioned in the guides.** Every offer list ends with `record`, `creates: "label"`, which the integrator's renderer showed as a form until it recognised it from `flow-format.md`. Found 2026-10-10 by the second procurement review (integrator).

**Resolved** 2026-10-10: `wire.md` names it beside offers.

### D577
**A required input left out arrives in two shapes, unsaid to an application.** `invalid_input` with the reason `missing`, or, where the attribute is optional elsewhere in the type, `unsatisfied <attribute>_provided` (`flow-format.md` §6); documented for authors, not for a client. Found 2026-10-10 by the second procurement review (drafter).

**Resolved** 2026-10-10: `integrate.md` §4 says so.

### D578
**An attribute named `<reference>_id` beside a single reference passes the checker and cannot be stored.** The store keeps a reference in the column `<name>_id` (`store.rs` `column`), so the drafter's `interviewer_id` beside `interviewer` loaded as `500 duplicate column name`, and the examples-on-core script printed a traceback. Found 2026-10-11 by the third cold review (drafter); reproduced on both checkers and the core's sandbox.

**Resolved** 2026-10-11 (ADR-0181 decision 5): both checkers refuse it (`names`, `column_errors`) and the core's load refuses it as a finding, `loaded: false`; `flow-format.md` §3 reserves the name; the oracle holds the core to the plant.

### D579
**`taken_by` could not mark an erasure or an assertion, so an agent was handed both.** ADR-0176 limited it to initial, external and internal transitions; the agent's tools included `candidate_forget`, and an assertion could also admit the invariant `taken_by` generates. Found 2026-10-11 by the third cold review (drafter; the integrator's E30 beside it); reproduced on both checkers.

**Resolved** 2026-10-11 (ADR-0181 decision 1): `taken_by` marks an erasure and an assertion, an agent's refused `delegable` and a person's applied on both backends, the agent's tools leaving both out; no `may_admit` admits a generated invariant. Plants in `check-flows.py`'s `taken_by_plants`, exported and held by the oracle.

### D580
**A query's filter was not typed.** A member compared with a literal its type cannot hold answered `200` and nothing, `name == 3` and `state == "OPEN"`, or `501 not run: comparing Timestamp with Text` where an ordering was evaluated; the drafter's claim that `rejected_at <= "2026-01-01T00:00:00Z"` answered nothing was wrong as stated, its client having read an empty field of the `501`'s fault. Found 2026-10-11 by the third cold review (drafter's entry 8, the integrator's E13); reproduced on the core.

**Resolved** 2026-10-11 (ADR-0181 decision 3): such a filter is refused `malformed_filter`, statically from the library's declared types and when a comparison fails; `wire.md` and `integrate.md` say how a time is compared, against `now`. Deployment test `a_filter_that_does_not_type_is_refused`, mutation-checked.

### D581
**A refusal named the would-be id of an object its own request was creating**, which the next object created then took: a duplicate's refusal named `staff-21`, a creation never made, and a later refusal's `interview-31` was another interview by then. Found 2026-10-11 by the third cold review (integrator, E5 and E8); reproduced on both backends.

**Resolved** 2026-10-11 (ADR-0181 decision 2): such a failure's `object_id` is `null` and a refusal's `objects` holds only objects the store holds, on both backends alike (`test_a_refusal_tells_what_it_names_alike`); each backend's fix mutation-checked. Its residue, a refused call's own `object_id` naming the object its request created a step before, resolved 2026-10-15 alike (`test_a_refused_call_names_no_object_its_request_was_creating_alike`). Its residue in the attempt row, found 2026-10-25 by 0.6.0's security review and reproduced on both backends, resolved the same day: the row's read set named a refused creation's would-be object, and a refused batch's row the objects its earlier requests made, in `reads` and a refused call's `call`, where the next object then took the id. Every id the store does not hold after the rollback is left out of the row (`store.rs`, `held_named`), held by `a_refused_creations_row_reads_no_object_it_left_unmade`, `a_refused_batchs_row_reads_no_object_its_rollback_left_unmade` and `a_refused_batchs_call_names_no_target_its_rollback_left_unmade` on both backends; five planted defects, each caught.

### D582
**A `taken_by` refusal did not tell `proposable`**, which ADR-0179 told only on an unsatisfied verdict, while `integrate.md` told an agent to propose where a refusal says so. Found 2026-10-11 by the third cold review (integrator, E9).

**Resolved** 2026-10-11 (ADR-0181 decision 2): an invariant refusal tells `proposable` on both backends, `approve` true and `reject` false in `test_an_offer_is_decided_for_who_asks_alike`.

### D583
**The agent's `query_objects` tool could not page**: its schema took no `cursor` or `limit`, so an agent read only the first 100 objects of anything. Found 2026-10-11 by the third cold review (integrator, E29); read in both renderers.

**Resolved** 2026-10-11: the tool takes both, in the core's renderer and the reference's alike, and `renderers.md` §3 says so.

### D584
**An erasure left what it erased in the store's files**: the name and the email of an erased candidate stayed in the write-ahead log, and in the free space of the store's file after a checkpoint. Found 2026-10-11 by the third cold review (integrator, E35); reproduced on a deployment's store.

**Resolved** 2026-10-11 (ADR-0181 decision 4): the deployment's connection runs with `secure_delete`, and the log is truncated after an erasure commits; deployment test `an_erasure_leaves_no_erased_bytes_in_the_stores_files`, each half mutation-checked; `integrate.md` §9 says what a backup taken before still holds.

### D585
**An import batch sent again unchanged was refused** where it carried `legacy_intervals`, `an intermediate value of state entered before the latest interval the store holds`, though `publish-and-import.md` §4 says a resumed run sends the batch again: a refresh held only intervals a refresh made, never those a first import gave. Found 2026-10-11 by the third cold review (integrator, E23); reproduced on a deployment's store with the integrator's own batch.

**Resolved** 2026-10-11: a legacy interval the store holds is held; core test `a_batch_sent_again_unchanged_writes_nothing`, mutation-checked.

### D586
**`mirror-version.py` wrote a go-live version the checker refused**: it kept a mirror's metrics counting transitions it dropped. Found 2026-10-11 by the third cold review (both agents); reproduced on both agents' modules.

**Resolved** 2026-10-11: such a metric, and a combined metric reading it, is left out and said on stderr; both agents' modules give go-live versions that check clean; `test_a_go_live_version_leaves_out_metrics_over_dropped_transitions`, failing on the script as it was.

### D587
**The format card wrote `unique`'s `with` and `where` as one form**, which the checker refuses. Found 2026-10-11 by the third cold review (integrator, E1).

**Resolved** 2026-10-11: the card lists the four forms, and "one live per" as an invariant.

### D588
**The README said the core does not page reads, and drew the service over PostgreSQL.** ADR-0179's documentation missed the status line. Found 2026-10-11 by the third cold review (both agents).

**Resolved** 2026-10-11: the README says reads page, that the core authenticates nobody, that a release's promise binds from 1.0.0, and draws one SQLite file; `LESSONS.md` records the search a feature's documentation needs.

### D589
**That the store never reads an actor's state was unsaid to an application.** A person who left and an agent retired in the store still act, by design (`DESIGN.md` §5.8), which only the design says. Found 2026-10-11 by the third cold review (integrator, E6 and E31).

**Resolved** 2026-10-11 in `integrate.md` §3; whether to refuse such an actor is put to the author (`before-1.0.md` §4).

### D590
**Running a deployment was unsaid**: online backup, restore, health, what grows, `maintain`'s task shape, and what an erasure leaves in a backup. Found 2026-10-11 by the third cold review (integrator, E34 and E36).

**Resolved** 2026-10-11: `integrate.md` §9, its backup methods each verified on a store written to while copied, and `wire.md`'s `maintain` row.

### D591
**A deadline written in a flow was copied into the application's scheduler**, so a version changing the period made the copy wrong. Found 2026-10-11 by the third cold review (integrator, E19; the drafter's timers).

**Resolved** 2026-10-11 in the guides: `write-a-flow.md` §5 and `integrate.md` §8 keep a deadline as an attribute the flow writes, which the scheduler queries; engine-owned timers are put to the author.

### D592
**The wire left unsaid what an application relies on**: idempotency keys are the actor's, the `order` grammar, a label's `corrects`, a pending evaluator, a subscription's start, the per-assignee standard metrics' names, two built-in attributes holding JSON as text, a change's examples, an effect's created objects, and that reads check no actor. Found 2026-10-11 by the third cold review (integrator, E4, E7, E14, E16, E17, E18, E20, E25, E26, E28, E32).

**Resolved** 2026-10-11 in `wire.md` and `integrate.md` §3 to §7; the JSON held as text is put to the author.

### D593
**The core made no index for an attribute marked `indexed`**: `flow-format.md` §4.3 says `indexed: true` lets a query filter on it, and `storage-schema.md` §10 gives a new indexed attribute `ADD COLUMN` then `CREATE INDEX`, but the core's model never read the key on a stored attribute, so its tables had indexes on state, references and uniqueness keys alone. Every read by such an attribute read its whole table: an import's check of each legacy key, a uniqueness or identifier lookup, a query's filter. Found 2026-10-11 measuring IMPORT-GROWTH, the go-live import of two years of claims, whose batches of 3,000 objects took 1.6 s rising to 23.5 s as the store grew, the lookups of each object's `legacy_key` and the writes after them growing with it; a release build timed by phase, not inferred.

**Resolved** 2026-10-11: the model reads `indexed`, a table's DDL indexes each stored indexed attribute that no reference's or single-attribute key's index already serves, a publish marking one indexed rebuilds its table with it, and opening a store makes any such index it lacks, which an index changes no answer by (`an_indexed_attribute_is_read_by_its_index`, `an_indexed_attribute_s_index_is_made_where_the_store_lacks_it`, three mutations each failing them). The same import took 36 s, its batches 1.6 s rising to 4.3 s on a machine at load 6 to 7; the publish of one attribute on the 36.7k-object store, 5.3 s of dry run and 6.5 s of approval.

### D594
**An actor named by its identity was found by reading every object of every actor type**: `resolve_actor` took an id directly and an identity, as a person or an agent is named, by `of_type` over each type marking one, then a scan of what the operation held. A dry run resolves its submitter for each object in both versions, so a person's submit on the review's 37k-object store got no answer in 1,200 s where the operator's, named by its id, took 9 s. Found 2026-10-11 by the second production review's operator (DRYRUN-ACTOR) and traced in the code.

**Resolved** 2026-10-11: the identity is read through its column and index, as a uniqueness is (`an_actor_named_by_identity_is_found_by_its_column`, holding one object of 201 where the scan held all, mutation-checked); the person's submit took 6.1 s and the operator's 5.5 s, at load 10.9.

### D595
**The in-memory column index was rebuilt whenever an object was held**: PERF-SCAN's index of held objects by a column's value was thrown away when a slot was added, so a sweep reading each object's parts, a filter on a derived attribute or a per-person metric, rebuilt it over everything held for each object read. At 12k claims a metric took 77 s and a filter on `total` 83 s. Found 2026-10-11 by the second production review (READ-COST); an incremental index had been tried for the import, measured no different there and set aside, which was a measurement of the wrong path.

**Resolved** 2026-10-11: each column keys the slots held since it last looked and those changed since, from a log of changed slots (`a_sweep_keys_what_it_holds_a_bounded_number_of_times`, 50,375 keyings for 525 objects when rebuilt, mutation-checked); on the 37k-object store the metric took 1.5 s and the filter 1.0 s.

### D596
**`available` computed every object's every offer**: it read every object of the type, whatever its state, and each one's whole availability, to find the one transition asked; a worklist with nothing to find took 41 s at 12k claims. Found 2026-10-11 by the second production review's operator (READ-COST).

**Resolved** 2026-10-11: it reads the objects in a state the transition is taken from, by the state's index, a type with subtypes read whole, and computes that transition's offer alone (`available_reads_only_the_objects_its_transition_is_taken_from`, mutation-checked).

### D597
**An erasure's truncation of the `-wal` waited on every reader under the writer's lock**: after an erasure each request ran `PRAGMA wal_checkpoint(TRUNCATE)` with the connection's busy timeout, so while any read older than the erasure was open every write took 5 s; a routine metric read held the company's writes to one each 5 s for 74 s. Found 2026-10-11 by the second production review's adversary (ERASE-CHECKPOINT).

**Resolved** 2026-10-11: the truncation is tried with no busy wait and stays due until a later request completes it once the read ends (`an_erasure_beside_an_open_read_holds_no_write`, a write taking 5.0 s with the wait restored). The erased values stay in the `-wal` while a read older than the erasure is open, which no truncation can take from under it; `integrate.md` §9 says so.

### D598
**A module's YAML nesting was unbounded**: F1 bounded expressions, but `yaml.rs` built a tree of any depth, which a walk or its drop then overflowed: a module of block sequences 300,000 deep, 600 KB, drafted by an agent as `integrate.md` §6 allows, aborted the service. The reference checker's composer recursed too. Found 2026-10-11 by the second production review's adversary (YAML-DEPTH).

**Resolved** 2026-10-11: both checkers refuse a description nesting its collections deeper than 64 levels, at the line of the 65th, as a `yaml` finding, the reference checker from the parser's events before anything composes it (`a_description_nested_past_its_bound_is_refused`, 300,000 levels refused at once; a plant the oracle holds alike; each mutation-checked).

### D599
**The core's check copied the library for each type**: step 3's relationship check built the library and the module's types afresh inside its loop over the types, so a module of n types was copied n times; a submit's dry run of 1,000 trivial types took 8.9 s, 7 s of it there, and of 3,000 types 83 s. Found 2026-10-11 measuring DRYRUN-LOCK by phase, after the second production review's adversary.

**Resolved** 2026-10-11: built once before the loop. A submit of 1,000 types 1.65 s, of 2,000 4.35 s, of 3,000 8.7 s, at load 6; what remains grows a little faster than the module, and runs beside the writes (D600).

### D600
**A submit's dry run ran under the writer's lock**: `submit` and `refresh` computed the change's dry run in the request's transaction, so every write waited for it: 4 s for one attribute on the 37k-object store, 83 s for a module of 3,000 types an agent may draft and submit. Found 2026-10-11 by the second production review's adversary (DRYRUN-LOCK).

**Resolved** 2026-10-11: a deployment's service computes it on a read beside the writes (`publish::prepare`) and the request records it where the change and the store's version are what the read saw, computing it again otherwise (`a_submit_takes_a_prepared_dry_run_only_where_nothing_moved`, `a_submits_dry_run_holds_no_write`, each mutation-checked); 766 writes ran beside a 3,000-type submit of 8.6 s, the slowest 0.04 s. An approval still computes the dry run again under the lock, as it must to install what it checked: about 5 s for one attribute on 37k objects.

### D601
**The least integer's magnitude overflowed in the core's encoders**: the wire's `encode` and the duration's text took an `i64`'s magnitude by `abs()`, which has no value for the least integer, -2⁶³. A debug build panicked; a release build, which does not check overflow, wrapped it to a negative, so the least integer left the wire as a bare JSON number where `wire.md` says an integer past 2⁵³ leaves as a string, and a duration of -2⁶³ seconds was written with the plural unit. Found 2026-10-12 writing F5's test, whose object was opened with the least integer.

**Resolved** 2026-10-12: both take the magnitude unsigned (`an_int_leaves_json_past_the_safe_range`, the duration's text among it, mutation-checked).

### D602
**The reference runner refused the least integer as an input**: its bound, `abs(v) <= 2**63 - 1`, excluded -2⁶³, which the core admits as a 64-bit integer, so the same request was refused `invalid input` by one backend and taken by the other. Found 2026-10-12 writing F5's comparison test.

**Resolved** 2026-10-12: the runner admits `-2**63 <= v <= 2**63 - 1`, as the core does (`test_an_effects_arithmetic_past_its_bound_is_refused_alike`, mutation-checked).

### D603
**The reference runner held a string-carried integer input as a string**: an `int` or `counter` input past 2⁵³, which the wire carries as a string, was converted to check its bound and then stored as the string it arrived as, so an expression over it raised a type error and the runner answered `500` where the core answered. Found 2026-10-12 writing F5's comparison test.

**Resolved** 2026-10-12: the runner holds it as the integer (`test_an_effects_arithmetic_past_its_bound_is_refused_alike`, mutation-checked).

### D604
**A dry run's simulation ran past the read's deadline**: the dry run evaluates the version under publish in a world it builds for it, which took no deadline, so a new rule whose cost over the objects was large ran to its end, 10 s past a 1 s deadline, before the read that held the deadline noticed. Found 2026-10-12 writing the test of the third production review's N1.

**Resolved** 2026-10-12: the simulation takes the read's deadline (`a_submits_dry_run_past_the_deadline_is_answered_not_locked`, mutation-checked).

### D605
**An exact lookup gathered every object holding no value**: the in-memory column index gives a narrowing the objects whose column is absent as well as those holding the value, which a narrowing needs; an exact lookup by value, a uniqueness's or an external identifier's, took them too and filtered them out, so on a store held whole each check of an optional identifier swept every object without one. A dry run's per-object pass grew with the square of the store: a publish adding one attribute held writes 6 s on 37k objects and 44 s on 110k, 36 s of it Claim's `xero_bill_id` checked. Found 2026-10-12 timing the third production review's PUBLISH-SCALE by phase.

**Resolved** 2026-10-12: an exact lookup takes only the objects holding its value (`an_identifiers_check_gathers_only_its_matches`, mutation-checked). The submit 41.5 s to 6.4 s and the approval 44.5 s to 9.1 s on 110k objects, 5.0 s to 2.0 s and 6.1 s to 2.9 s on 37k, linear.

### D606
**An external identifier had no index unless marked**: the store indexed an attribute marked `indexed`, a reference and a single-attribute key, but not an external identifier, which every import batch's uniqueness and invariant checks, every publish's, and `lookup` read by value, so each such check scanned its type's table: a go-live's batch of 3,000 objects took 1.6 s at the start and 4.2 s at 36k objects, 12.1 s at 100k in the third production review (N7). Found 2026-10-12 timing the import by phase, after reading every identifier whole, the first suspect, measured 0.03 s.

**Resolved** 2026-10-12: an external identifier's column is indexed, and a store opened without the index is given it (`an_indexed_attribute_is_read_by_its_index`, mutation-checked). The batch takes 1.5 to 1.7 s throughout a 36k-object go-live, the whole import 33 s to 19.9 s.

### D607
**One import batch could stop every write for good**: a batch's `sequences` raised any sequence it named, declared or not, to `last + 1`, which for `last` = i64::MAX wrapped to i64::MIN in a release build; every write's allocator then read `next_value - 1` in SQL, which overflowed to a REAL, so every write of any kind answered `500`, across restarts, with `/health` 200 and the file to be edited by hand. With the flow's own sequence one object was minted at i64::MAX first. Found 2026-10-12 by the fourth production review's adversary (A-15), from an agent's request.

**Resolved** 2026-10-12: a raise names a sequence a module declares, in a scope its identifiers take, with a `last` from 0 to 2⁶³ − 3, or the batch is refused, in both backends; the store writes the next value checked; the allocator counts in Rust, a row an earlier release wrapped reading as an exhausted sequence; a sequence draws at most 2⁶³ − 2, and a creation minting from an exhausted one is refused `value_in_range`, every other write taken (`a_raise_naming_no_sequence_or_past_its_last_is_refused`, `a_wrapped_sequence_refuses_only_what_mints_from_it`, `test_a_raise_naming_no_sequence_or_past_its_last_is_refused_alike`, four mutations each failing one).

### D608
**A publish report kept one of the checks' findings of each code**: the report gathers its findings by code, which suits a decision's affected objects, and the checks' findings went through it too, so of several findings of one code, in one module or several, only the first one's message was reported: a second module's notice, or a second fatal `names` finding, was never shown to whoever approved the version. Found 2026-10-12 by the scenarios' replay, when ADR-0189's `agent_open`, one notice for each module, reported the first module of version 15 alone where the reference checker named three.

**Resolved** 2026-10-12: each of the checks' findings is reported as itself, an exact repeat once, alike in the reference runner's publish, which merged them the same way (`each_of_the_checks_findings_is_reported`, failing with the findings merged by code again; the replay's versions 15 and 17; the Studio's comparison of the two backends' reports).

### D609
**A refused restore's fix claimed and not made whole**: commit `879fb2c` fixed the fourth production review's A-16, a start refused for a store failing SQLite's quick check writing another state's `-wal` into the restored copy, by running the check on a connection that carries no log into the file as it closes; but the start reads the store's release first, on a plain connection, whose close still carried the log in and emptied it. The changelog, `integrate.md` §9 and the start's message ("nothing was written") claimed the copy untouched. The fix's test exercised the check's function alone, never the start. Found 2026-10-12 by the fifth production review's operator, who measured the copy's digest change and the `-wal` emptied twice.

**Resolved** 2026-10-12: every connection the start opens before serving, the release's and the check's, is one that carries no log into the file as it closes (`store::looking`); the start's own test now leaves a damaged file and a `-wal` holding frames, and requires both byte for byte unchanged after the refusal (`a_deployments_edges_are_said`, failing with the release's plain connection restored); the changelog entry says the first fix was partial.

### D610
**The core's checker took a source's byte-order mark into its first key**: a source saved with a byte-order mark, as some editors on Windows write UTF-8, was read by the reference checker, whose YAML loader drops the mark, and refused by the core's, whose loader kept it as part of `module`, so the key was missing and the file refused `schema`; the two checkers disagreed on a valid file. Found 2026-10-13 by the plant of ADR-0190 decision 9, which checks that a mark at a file's start is not refused as a hidden character.

**Resolved** 2026-10-13: `yaml::load` drops a byte-order mark at the text's start before parsing, as YAML reads it; the plant holds both checkers to it through the oracle.

### D611
**A proposal's proposer named two ways, and one way in neither backend**: the core recorded a proposal's `proposer` as the request named its actor, an identity or an object's id, while every event names its actor by identity; the reference runner recorded the actor's object id. The two backends answered a proposal differently, and the core's own record named one person two ways. Found 2026-10-13 by `test_a_proposal_is_decided_by_those_who_may_take_it_alike`, reading a proposal whole for the first time.

**Resolved** 2026-10-13: both record the proposer by identity, as the core's events name an actor; a proposal filed before keeps what it recorded, which a withdrawal's check resolves either way.

### D612
**The reference's self-test reported a plant by another's result**: patches of ADR-0190 inserted plants between the `taken_by_dropped` plant's check and its printed line, so the line printed the last inserted plant's result. The gate stayed right, since each plant's result joined the self-test's verdict where it was computed, but the line could say a plant was noticed when it was not. Found 2026-10-13 adding the `rule_changed` plant beside it.

**Resolved** 2026-10-13: the line moved back beside its check.

### D613
**The reference runner named a proposal's actor by its object**: the runner recorded a proposal's own events, its filing, decision and invalidation, with the actor as the runner names actors internally, by object id, and sometimes by an identity it then could not find, its kind `unknown`; every other event, and every event of the core, names the actor by identity. No comparison read a proposal's history, so the backends' difference went unseen. Found 2026-10-13 writing ADR-0192 decision 4's test.

**Resolved** 2026-10-13: `proposal_event` names the actor by identity and its kind, whichever way it was given; `test_an_erased_actor_is_named_by_its_object_alike` reads a proposal's history before its proposer's erasure, alike.

### D614
**An identity's check swept every actor for each actor checked**: comparing identities without case (ADR-0192 decision 6) replaced the indexed lookup of an actor's identity, in the identity check and the affected set's recheck, with a sweep of every actor of every actor type, for each actor an operation checked; a publish checks every object, so it grew with the square of the actors: 9.4 s of approval on six years became 48 to 55 s, 70 s with 3,600 actors, every write held meanwhile. Every gate passed. Found 2026-10-13 by the seventh production review's operator, bisected to `a2148f4` (PUBLISH-SLOW).

**Resolved** 2026-10-13: each actor type's identity has an index on SQLite's `lower` of it, and the check, the affected set's recheck and an actor's resolution read candidates by it, the operation's column index keeping a folded column of what it holds; identities compare without the case of their ASCII letters (ADR-0194 decision 1). `an_identitys_check_sweeps_no_actors` holds a check of every actor to a constant times the actors; a publish on six years measured back at `092f644`'s, and 3.2 s of approval with 3,600 actors.

### D615
**`referrers` read the store whole for each object**: the core evaluated `referrers` by reading every object of the store and testing each one's references, where `storage-schema.md` §5 names each relationship's stored-end index as the reverse index `referrers` needs; a filter over a type ran to its deadline at about 1 GB, a guard held the writer 2.9 s a write on six years, and `availability`, which waits in no pool, took 2.5 s a call. Found 2026-10-13 by the seventh production review's adversary (REFERRERS).

**Resolved** 2026-10-13: `referrers` reads each stored end that may name the object by its column's index (ADR-0194 decision 3); a set of references with no opposite, which the checker refuses and only an unchecked load holds, is read by its type. `referrers_are_read_by_index_never_a_type_whole` holds a guarded write to no type's whole read, the store's whole read now counted as each type's; on six years a filter over every claim line took 1.4 s at 179 MB, the guard's publish 6.7 s and 9.1 s, a guarded write 0.03 s.

### D616
**`query`'s order took any attribute where its decision said an indexed one**: ADR-0127 decision 2 and `wire.md` said an order key is an indexed attribute, `created_at` or `entered_at(<tracked member>)`; the core ordered by any attribute holding one value, refusing only one it did not have. Found 2026-10-13 writing the guides, by a `query` ordered by an `int` not `indexed`, answered.

**Resolved** 2026-10-13: ADR-0194 decision 7 amends ADR-0127 to what the service does, an unindexed key bounded by the read's pool and deadline as every scan is; the guides say so.

### D617
**The guide's `time-sync.target` waited for nothing**: `integrate.md` told an operator to order the unit `After=` and `Wants=time-sync.target`, which reaches the target at once unless a service such as `systemd-time-wait-sync` delays it, disabled by default, and `systemd.special(7)` says a unit should not pull the target in. Found 2026-10-13 by the seventh production review's operator (TIME-SYNC).

**Resolved** 2026-10-13: `operate.md` orders the unit `After=time-sync.target` alone and says to enable `systemd-time-wait-sync.service` or `chrony-wait.service`.

### D618
**A dry run held an erased value in the store's files**: a change's dry run ran its checks inside its read of the store, which no cut of the write-ahead log can stop, and its simulation's world did not carry the stop an urgent cut sends (ADR-0194 decision 4 missed it), so an erasure's values stayed in the file and the `-wal` for as long as a dry run ran: 38.7 s for a `check` of a large change, `objectflow_wal_cuts_missed_total` climbing to 7. Found 2026-10-13 by the eighth production review's adversary (ERASE-WAL-DRYRUN).

**Resolved** 2026-10-13: a dry run's checks run between two reads of the store, holding none, and its simulation's world carries the read's stop and deadline (ADR-0195 decision 1). Measured on release builds, an erasure a second into a `check` of a change declaring 4,500 types: the erased value was in neither file at the first look, a second after the erasure, through an 18.7 s check, where the eighth review's build kept it in the `-wal` for the whole of its 20.3 s check. `an_erasure_beside_a_long_dry_run_leaves_the_files` fails with the checks held under a read, and `a_dry_runs_impact_is_stopped_by_an_urgent_cut` with the simulation's world not carrying the stop.

### D619
**Identities equal but for case, from an earlier release, could not be decided**: ADR-0192 decision 6 made an identity name one actor without its letters' case, and a store made by 0.2.0 holding two such identities could neither let the actors leave nor erase them, `identity_taken` refusing each, nor publish, its report asking for an admission neither checker took, since neither counted a generated invariant among a type's. Found 2026-10-13 by the eighth production review's operator (CASE-PAIR).

**Resolved** 2026-10-13: both checkers count `identity_taken` among the invariants of a type whose identity declares an actor kind, so a migration may admit it; the start names such a pair by its objects' ids, with the remedy; a third case of the identity resolves to the actor made first (ADR-0195 decision 2). `identities_equal_but_for_case_are_found_and_decided_by_an_admission` publishes past a pair written as 0.2.0 took it, then the two leave and are erased; `actors_equal_but_for_case_are_said_at_the_start` and `test_a_migration_may_admit_identity_taken_alike` hold the notice and both checkers.

### D620
**The evaluator's transport followed redirects**: its agent kept ureq's default of ten redirects, so a `3xx` from the configured endpoint sent the call to another host, whose answer decided a guard; the seventh review's adversary had reported redirects not followed, which the code never said. Found 2026-10-13 by the eighth production review's adversary (EV-REDIRECT).

**Resolved** 2026-10-13: the agent follows no redirect, so a `3xx` is the evaluator's unknown and its guard is refused `temporal` (ADR-0195 decision 3). The bank's `T-7`, a `302` to a path that clears anything, fails `a_deployment_asks_its_evaluators_at_their_endpoints` where redirects are followed; a `307` did not, ureq following no `307` of a `POST`.

### D621
**A change's source parsed in time growing with the square of a mapping's keys**: the YAML parser compared each key of a mapping with every earlier one, and a draft parses its source holding the writer, so one draft of a mapping of 100,000 keys, 1.48 MB, held every write 37.8 s, and a `check` of it held a read past every deadline, a parse touching no store, an erased value staying in the store's files 38 s and the `-wal` reaching 1,895 MB (the open part of D618's ERASE-WAL-DRYRUN). Found 2026-10-13 by the ninth production review's adversary (N-4, N-10).

**Resolved** 2026-10-13: a mapping's keys are found repeated by a set (ADR-0196 decision 1). 100,000 keys parse in 0.1 s on a release build, 290,000 in 0.3 s; `a_changes_checks_and_its_parse_grow_with_what_it_holds` fails in minutes with each key compared with every earlier one.

### D622
**A page of `query`, `pull` or `export` had no bound in bytes**: 1,000 objects of three 64 KiB strings answered 197 MB a page, and four pulls and four exports at once peaked at 4.78 GB, past the guide's `MemoryMax`; only `history` and `events` stopped at 8 MiB. Found 2026-10-13 by the ninth production review's adversary (N-9).

**Resolved** 2026-10-13: each ends at 8 MiB as at its limit, one item at least, a cursor going on, an export page never among one cursor's rows, and `pull` and `export` say `more` (ADR-0196 decision 2). `a_page_of_a_query_a_pull_or_an_export_ends_at_its_bytes` fails with any of the three bounds removed.

### D623
**A change's checks grew with the square of the types it declares**: each type's checks read every type's states and every type's supersessions again, and a text's compared states were found by collecting the rest of it again for each, so a change of 8,000 types ran past eleven minutes in the dry run's one slot, and a literal comparing `state` 128,000 times held it 229 s, past `--dry-run-timeout`, the deadline checked only after the checks. Found 2026-10-13 by the ninth production review's adversary (N-8) and in measuring its fix.

**Resolved** 2026-10-13: the module's enumerations, states and supersessions read once, and the text walked once (ADR-0196 decision 1). On a release build a change of 8,000 types checks in 3.3 s and dry-runs in 3.6 s, 1,000 in 0.37 s; found by comparing call-count profiles at 800 and 1,600 types, `supersession_errors` the one function growing fourfold. The growth test fails with the supersession scan per type restored, and `compared_states_walks_its_text_once` with the old walk.

### D624
**A stalled write's log line waited for the writer it was about**: ADR-0195 decision 6's line was said on the log's cut's tick, which then took the writer, so a tick that fell within a write's first wait found no stall and waited for the whole of it; the line came only once the write gave up, and never in a stall of 30 s; its test asserted the line eventually, not while the write waited. Found 2026-10-13 by both of the ninth production review's reviewers.

**Resolved** 2026-10-13: the stall is looked for on a tick of its own, every second, reading only what the store tells (ADR-0196 decision 3). `a_stall_is_said_in_the_log_as_it_waits`, with a busy timeout as long as the cut's look, fails twice in two runs with the line moved back.

### D625
**A derived attribute reading itself through a reference aborted the service**: `depth: parent.depth + 1` on a `Node` whose `parent` is a `Node` passed both checkers, which counted cycles among derived attributes of different types only, and its evaluation recursed once per node: a chain of about 4,000 overflowed the stack and aborted the service on a `get`, and two nodes in a cycle, which persists, aborted every restart at the next read. Found 2026-10-13 by the tenth production review's adversary (D-RECURSE).

**Resolved** 2026-10-13: both checkers refuse such a cycle, finding reads by an expression's names after a dot and searching iteratively, each attribute once; an evaluation inside 64 derived attributes reached through references gives the next no value (ADR-0197 decision 1). `a_recursive_derived_value_and_a_wide_identifier_stop_without_a_crash` overflows the stack with the bound removed; a plant in the reference checker, held over the core by the oracle, fails with the same-type reads skipped.

### D626
**A subscription's reads held whole events they did not answer**: its lag read 256 events whole on every `get` and `availability`, in no pool, and `pull` and `export` read their limit of events before cutting a page at 8 MiB: eight `get`s of a lagging subscription peaked at 3.3 GB on events of 2 MB, four exports at once at 4.4 GB. Found 2026-10-13 by the tenth production review's adversary (MEM-EVENTS), the rest of D622.

**Resolved** 2026-10-13: the selection reads events' heads, the lag never an event, a page of `pull` its events one at a time and of `export` the log 16 at a time, each to its bytes (ADR-0197 decision 2). `a_subscriptions_reads_hold_only_the_events_they_answer`, by a count of events read whole, fails with heads read whole and with an export reading its limit first.

### D627
**An approval ran on what its approver never saw**: a proposal executes on its object as approval finds it, so an agent proposed sending USD 5.00, grew the payment by a transition open to it, and a person's approval sent USD 5,000,000, with no way for the approval to name what it read. Found 2026-10-13 by the tenth production review's adversary (PROPOSAL-RACE).

**Resolved** 2026-10-13: an approval may name `target_version`, refused `stale` where the object moved since, in both backends; a pin at filing was built first and withdrawn, as it refused a proposal filed before its object reached its transition's state, which the design allows (ADR-0197 decision 3). `test_an_approval_naming_what_its_approver_read_is_held_to_it_alike` fails in either backend with the check removed.

### D628
**A request's panic kept its connection's place for good**: a connection's place was let go by the last line of its task, which a panic unwound past, and an identifier's width of a million, which both checkers accepted, panicked each creation in the formatter: twelve panics under `--max-connections 8` answered every request `503 busy` until a restart. Found 2026-10-13 by the tenth production review's adversary (PANIC-SLOT).

**Resolved** 2026-10-13: every handler's panic is answered `500`, a guard lets the place go however its task ends, and a width is at most 20 digits, refused by both checkers and as not run at run time (ADR-0197 decision 4). `a_panic_is_answered_and_its_connection_lets_go_of_its_place` fails with either half removed; the recursion test panics with the run-time bound removed.

### D629
**A change's checks and a dry run's impact grew faster than what they read**: the checkers cloned a type whole for each transition, attribute and finding and copied every name for each expression's scope, so 8,000 transitions on one type checked in 70 s and their approval held every write 71 s, and a chain of 1,000 derived attributes typed in 171 s; and each object's lookup by key walked every type of the library, so a change adding 1,000 types dry-ran in 14.5 s on the 37k-object store. Found 2026-10-13 by the tenth production review's adversary (the rest of N-8) and the operator, and in measuring the fix.

**Resolved** 2026-10-13: types read in place, scopes described, derived typing bounded at 64, and a world finding each type's family once (ADR-0197 decision 5). On release builds 8,000 transitions check in 0.57 s, a 3,000-attribute chain in 0.81 s, and 1,000 added types dry-run in 2.2 s on the store; six other shapes measured linear. `a_dry_runs_impact_does_not_walk_every_type_for_each_object` fails with the family cache removed.

### D630
**A log reader that stopped reading froze every request**: each line was written by its caller holding standard error's lock, so with the pipe full two requests stopped both of the runtime's threads and every request with them, `/health` on `--metrics-bind` included, where the guide said no request waits on the log. Found 2026-10-13 by the tenth production review's operator (LOG-FREEZE).

**Resolved** 2026-10-13: a thread of its own writes the log from a queue of 4,096 lines, a line past it dropped and counted; `/health` reads the thread's write as `log_blocked`, and the service drains the queue as it ends (ADR-0197 decision 6). `a_log_no_one_reads_is_said_and_stops_no_request`, four clients at once, fails with the line written by its caller.

### D631
**A chain of derived attributes each reading the one before twice held the dry run's slot**: `d1: d0 + d0` on to `d40` passed every bound ADR-0197 set, since it is 40 deep, and each check that reads a derived attribute through those it reads walked each again, 2^n times. The core's typing held the store's one dry-run slot past six minutes on a core, and any later change's submit waited the whole `--dry-run-timeout` and was refused. The reference checker hung the same way. An invariant or a condition reading the chain's top was walked exponentially by the optional reads, the inliner and the logic solver, and an invariant reading one derived attribute a thousand times was inlined a thousand times. The dry run's deadline was not read during its checks. Found 2026-10-13 by the eleventh production review's adversary (F1), and in measuring its fix.

**Resolved** 2026-10-13: no expression may unfold to more than 10,000 reads of derived attributes, refused in both checkers before any later step reads its module; a module's derived attributes are typed once; a dry run's checks are held to its deadline (ADR-0198 decisions 1 and 2). `a_changes_checks_and_its_parse_grow_with_what_it_holds` checks a chain of 40 read by an invariant in milliseconds, naming its 14th link alone, refuses an invariant reading a link twice by its path, and ends checks past a deadline of 50 ms as late within 5 s. With the gate removed it hangs; with the expressions' bound removed, or the deadline unread, it fails; without the typing cache a chain of 22 checked in 167 s. Plants in the reference checker, held over the core by the oracle, fail with its gate or its expressions' bound removed.

### D632
**A page of a type's intervals read the whole log for each of its objects**: `export` of `<Type>.intervals` read every event into memory and walked the log once for each object of the type to find its import, whatever the page's cursor or limit. A page cost 15 to 19 s and about a gigabyte on the six-year store, past `--read-timeout`, and an erased name stayed in the `-wal` for 43 s, past the erasure's urgent cut. A page of `<Type>.attempts` likewise read the whole attempt log, which one actor's refusals in a loop grow by millions a day. Found 2026-10-13 by the eleventh production review's operator (N1), and its minor on attempts.

**Resolved** 2026-10-13: intervals are read by an index on the event that last wrote each, legacy spans by their object's first import, and attempts by their transaction, a window at a time under the read's deadline and stop, never a transaction split; the indexes are made when a store opens (ADR-0198 decision 4). The intervals and attempts of the export test, of a legacy import with a refresh, and of a transaction of twenty attempts, paged at four limits, match the old reads row for row. Mutants dropping the legacy spans, the window's end, the first import, the resume within a transaction or either deadline each fail a test.

### D633
**A derived attribute reading itself through a set still aborted the service**: `size: count(c in children) + sum(c in children: c.size)`, which ADR-0197's checkers refuse and an earlier version may have installed, aborted the process on a read of any node whose set is empty. Giving the empty sum's zero its type recursed through the derived attribute's own expression with no bound. Found 2026-10-13 by the eleventh production review's operator (the D-RECURSE residual).

**Resolved** 2026-10-13: the type of a derived value is found once per member, never through itself or past 64 derived members (ADR-0198 decision 3). `a_derived_value_reading_itself_through_a_set_answers_a_leaf` aborts on a stack overflow with the cycle mark removed.

### D634
**A published chain of derived attributes cost a second of a core on each read**: an evaluation computed a derived value again at each read of it, so a chain of 20 attributes each reading the one before twice computed the first a million times, 1.11 s for one `get`, and typing a zero result walked the chain again. Found 2026-10-13 by the eleventh production review's adversary (F2).

**Resolved** 2026-10-13: an evaluation computes each derived value once, shared with the evaluations inside it, and types each once (ADR-0198 decision 3). `a_derived_chain_is_computed_once_per_read` reads a chain of 22 at 1 and at 0 within 2 s; without either cache it took 16 s and 43 s.

### D635
**A decimal written past its digits answered `501`**: an effect squaring a `decimal(18,2)` past 18 digits answered `501 not_run`, where an integer and money past their bounds refuse `value_in_range`, as `errors.md` says. Found 2026-10-13 by the eleventh production review's adversary (F3).

**Resolved** 2026-10-13: it refuses its request `value_in_range`, naming the object, as the reference runner already did (ADR-0198 decision 5). `test_a_decimal_written_past_its_digits_is_refused_alike` holds both backends to it.

### D636
**A page of the log's export held each event's object whole**: a page of `export log` read each event's object to learn its type, holding it for the page, so 310 events of changes with 1.9 MB sources used about 550 MB for an answer of 178 KB. The tenth review's entry said such a page read its events "as it goes", which held for the events and not their objects. Found 2026-10-13 by the eleventh production review's operator (the MEM-EVENTS residual).

**Resolved** 2026-10-13: a row reads its object's type from the store's directory and holds nothing (ADR-0198 decision 4). The export test holds a page of the log to no object held, failing with the object read whole.

### D637
**A doubling chain split across modules passed each module's bound**: ADR-0198's bound on what an expression unfolds to was counted within each module. Module `ca` declared `a0` to `a12`, 8,191 reads, and `cb`, importing it, began `b0: r.a12 + r.a12`. Both checkers accepted each module, and an invariant on `b12` made a dry run's checks burn a core for the whole `--dry-run-timeout`, holding the one slot. The reference checker ran without end, about four times longer a link. Found 2026-10-13 by the twelfth production review's adversary.

**Resolved** 2026-10-13: a name after a dot also reads the derived attributes of that name the modules checked before declare, at the most each unfolds to, in both checkers (ADR-0199 decision 1). The core's test refuses `cb` by `TB.b0` in milliseconds and runs to its deadline with either half of the composition removed; a plant in the reference checker, held over the core by the oracle, hangs with it removed.

### D638
**A query aggregating for each object waited among the worklists**: a filter such as `state == PAID and count(l in lines where …) > 1000` was narrowed by the state's index, so it waited in the worklists pool, though it cost 8 s a read on six years. Eight at once made a plain worklist wait 13 to 16 s, and four of them timed out. Found 2026-10-13 by the twelfth production review's adversary.

**Resolved** 2026-10-13: a query whose filter aggregates over a collection, itself or through a derived attribute it reads, waits among the analytics (ADR-0199 decision 2). `a_query_aggregating_for_each_object_waits_among_the_analytics` fails with the routing, or its reading through derived attributes, removed.

### D639
**A page of `available` read every object in its states**: each page read every object in the states its transition is taken from, 0.27 s on two years and 0.75 s on six whatever its limit, in the worklists pool. Forty at once made an 11 ms worklist wait 9 s. Found 2026-10-13 by the twelfth production review's operator.

**Resolved** 2026-10-13: a page reads from its cursor a chunk at a time to its limit and one more (ADR-0199 decision 2). `a_page_of_available_reads_to_its_page` holds a page of two to fewer than its 600 open objects, and paged by 50 to what it gives whole; reading every candidate fails it.

### D640
**A chain of calls had no depth bound at run time**: a transition calling itself down a reference chain is refused by both checkers, but loaded unchecked into a sandbox, a chain of 3,000 overflowed the stack and aborted the process. Request execution recursed once a link with no bound of its own. Found 2026-10-13 by the twelfth production review's adversary.

**Resolved** 2026-10-13: a request takes at most 64 transitions each caused by the one before, past which it is not run (ADR-0199 decision 3). `a_chain_of_calls_stops_without_a_crash`, on a stack as large as a request thread's, overflows with the bound removed.

### D641
**Both checkers read a string literal's upper-case text as a state**: a default of `"EU"` or `"HQ"` was refused as "names EU, which is not a state", the scan for bare state names reading inside quotes, where `"eu"` passed. Found 2026-10-13 by the twelfth production review's operator.

**Resolved** 2026-10-13: a string literal's text is blanked before the scan, in both checkers (ADR-0199 decision 4). A plant holds a quoted `"HQ"` clean and a bare `HQ` refused; the oracle fails with the core's blanking removed.

### D642
**Reading the records of more than eight objects of a type read every object's**: once an operation had read eight records of a type one by one, the world read the records of every object of the type, `SELECT id FROM` its table. A worklist ordered by `entered_at(state)`, the guides' example, cost 0.8 s a page on six years at any limit, sixteen at once making unrelated worklists wait 10 to 18 s. A page of `available` past eight items paid the same, and so did a cascade under the writer: a write waited 1.37 s behind a withdrawal of a claim with 60 lines. Found 2026-10-14 by the thirteenth production review's operator (N3).

**Resolved** 2026-10-14: the records of the objects the operation holds are read by id, a few hundred to a read (ADR-0200 decision 1). `a_page_reads_the_records_of_its_objects_alone` reads a page of five of 1,000 objects, and a page of `available`, in about ten records each, failing with the type read whole.

### D643
**An erasure missed an evaluator's argument and a decided proposal's inputs**: a guard `crm.known(email)` wrote the address into its consulted key, which outlived the erasure in history, the log, the attempts, the export, which left the personal input out beside it, and the store's file. A proposal approved or rejected kept its personal inputs in `get`, its history and the log. The reference runner kept even a pending one's. Found 2026-10-14 by the thirteenth production review's adversary (A).

**Resolved** 2026-10-14: a consulted key writes `(personal)` for an argument or a binding reading anything personal, and an erasure redacts the personal inputs of every proposal decided on its object, emptying those pending in both backends (ADR-0200 decision 2). `a_personal_argument_is_consulted_as_personal` holds the event, the attempt and the export; `test_an_erasure_redacts_every_proposal_on_its_object_alike` holds both backends, failing with either side's redaction removed.

### D644
**An agent's tool was not bound to its type**: a tool took a free `object_id`, and a request could not name a type beside it, so the store ran whatever object the id named. An agent handed `customer_revoke` revoked a person's subscription and forgot another's label. Found 2026-10-14 by the thirteenth production review's adversary (B).

**Resolved** 2026-10-14: a request may name `type` beside `object_id`, refused `not_found` where the object is of another family, and each write tool names its `request` (ADR-0200 decision 3). `an_object_named_beside_another_type_is_not_found` and its two-backend counterpart fail with the check removed from either side.

### D645
**Object reads whose rules grow with the store ran in no pool**: a `get`, `availability` or `check` of a type guarded by a monthly limit's metric, or deriving a count of its referrers, waited for nothing. 64 `availability`s at once peaked at 4.49 GB on six years, and 32 `get`s of the referrers' count took 30 s each. Found 2026-10-14 by the thirteenth production review's adversary (C).

**Resolved** 2026-10-14: such reads wait among the analytics (ADR-0200 decision 4). `a_read_of_an_object_whose_rules_grow_waits_among_the_analytics` holds the analytics' one slot and finds the three reads of a scanning type waiting and a plain type's answered; `a_types_reads_grow_where_its_rules_read_the_store` holds the four kinds of rule.

### D646
**A change's checks grew with the square of the types they refused**: each finding was compared with every one before it, and each finding's line was found by searching every key of its mapping, so a draft of 60,000 bare types checked in 374 s. ADR-0198 decision 2's deadline, read only while derived attributes unfold, did not stop it, and another change's submit waited and was refused. Found 2026-10-14 by the thirteenth production review's adversary (D).

**Resolved** 2026-10-14: findings kept once by a set, and a large mapping's keys found by an index (ADR-0200 decision 5). 60,000 types check in 5.9 s on a release build. The growth test fails with the comparison restored, and `a_keys_line_in_a_large_mapping_is_found_by_its_index` with the search restored.

### D647
**Requests holding every runtime thread kept `/health` waiting**: every handler runs on a thread of the runtime's blocking pool, tokio's default 512. With `--max-connections 2000`, 700 requests waiting on a slow evaluator held `/health` on `--metrics-bind` 17.9 s. Found 2026-10-14 by the thirteenth production review's adversary (N4).

**Resolved** 2026-10-14: the runtime keeps a thread for every request the cap lets run and room beside, the cap at most 4,096 (ADR-0200 decision 6). The start's refusal of a larger cap is held by a test; the pool's size, which no test exercises under 4,000 requests, is read.

### D648
**An import's dry run answered clean a batch the run refused**: the dry run returned before the write path, whose checks refuse a legacy interval of an untracked dimension and a refresh's intermediate values, so it said clean what the run would refuse. Found 2026-10-14 by the thirteenth production review's adversary.

**Resolved** 2026-10-14: a dry run decides every check of the writes and writes nothing (ADR-0200 decision 6). `a_dry_run_refuses_what_the_run_refuses` fails with the early return restored.

### D649
**A read of one object waited among the analytics where any rule of its type grew with the store**: ADR-0200 decision 4 classified a `get`, `availability` or `check` by its type's derived attributes, conditions and invariants together. A `get`, which evaluates no condition, of a type with one guard reading a metric waited behind reports: a person's `get` of a claim 12.7 s behind four per-person metrics and 25.5 s behind eight, sixteen making gets fail `503`. Found 2026-10-14 by the fourteenth production review, its operator's major 1 and its adversary's N3.

**Resolved** 2026-10-14: a read waits only where what that operation computes grows, a `get` its derived attributes, an `availability` its conditions too, a `check` its invariants as well, among the objects' reads (ADR-0201 decision 1). `a_read_of_an_object_whose_rules_grow_waits_among_the_objects_reads` holds the objects' slot: a guarded type's `get` is answered, its `availability` waits; it fails with the analytics pool restored, with a `get` classified as a `check`, and with an `availability` as a `get`. `a_types_reads_grow_where_its_rules_read_the_store` fails with each operation's filter removed.

### D650
**A metric bound to one claimant read every object of its type**: a metric over objects read its owner type whole and selected its group in memory, so a per-claimant guard cost what the store does, 0.32 s with a 30-day window and 0.36 s without on six years, and twenty guarded submits held other writes 7.16 s. Found 2026-10-14 by the fourteenth production review's operator, beside its major 1.

**Resolved** 2026-10-14: a metric over objects bound to an attribute its item stores reads the objects holding the value, through its column (ADR-0201 decision 2). `an_objects_metric_bound_to_a_column_reads_by_it` reads one claimant's sum with no whole read of the type, and fails with the narrowing removed. Its guard against an absent value is equivalent, the binding then matching nothing either way, and was removed.

### D651
**Heavy reads at once each cost what all of them did**: a filter costing 2.05 CPU-s alone cost 5.60 each with two at once and 11.07 each with four; twelve across three pools all timed out. The bundled SQLite is built with `SQLITE_ENABLE_MEMORY_MANAGEMENT`, which puts every connection's page cache behind one mutex for the process. Found 2026-10-14 by the fourteenth production review's operator, major 2; recorded unmeasured by the thirteenth (ADR-0200 decision 7).

**Resolved** 2026-10-14: `core/.cargo/config.toml` builds SQLite without it, and the start's log says where a build has it (ADR-0201 decision 3). On a probe four filters at once take 2.17 s each, where 11.2 s; memory statistics off and glibc's tunables, each measured, changed nothing. `each_connection_keeps_its_own_page_cache` fails a build without the configuration. The start's note is read, not tested, a build with the option being needed to show it.

### D652
**An agent's query could filter and order by members marked personal**: `agents.md` has a gateway strip personal fields from what an agent's reads hand the model, but a query's `filter` and `order` read them, so ranges over `name` recovered every hidden name. A metric's filter reading one was refused. Found 2026-10-14 by the fourteenth production review's adversary, N4.

**Resolved** 2026-10-14: an agent's query whose filter or order reads a member marked personal is refused `personal` (ADR-0201 decision 4). `an_agents_query_by_a_personal_member_is_refused` fails with the filter's or the order's check removed, and with a person's query refused.

### D653
**Derived attributes chained past 64 deep answered null**: both checkers bounded what an expression unfolds to, not how deep its reads go, so `d1: d0 + 1` on to `d9500` was accepted, and an evaluation past `DERIVED_HOPS` answered every value beyond the 65th as null, a filter on them an empty page. Found 2026-10-14 by the fourteenth production review's adversary, N1.

**Resolved** 2026-10-14: both checkers refuse a derived attribute whose reads go more than 64 deep, carried across modules, and a read past the depth is `not_run` (ADR-0201 decision 5). The reference checker's plants of a chain of 1,500, one at the bound and one split across an import hold both checkers through the oracle; a forward read of a later type's chain holds the depth carried up a pushed child. `a_recursive_derived_value_and_a_wide_identifier_stop_without_a_crash` fails with the null restored.

### D654
**After an erasure, a reused key replayed a verdict for another request**: an erasure set its request's idempotency digest to `erased`, so a key confirmed no guess of the erased value, but a different request under the key then answered the first's verdict, `satisfied`, for a request that never ran. Found 2026-10-14 by the fourteenth production review's adversary, N2.

**Resolved** 2026-10-14: the digest counts personal inputs by name alone, from the first request, and an erasure leaves such a digest as it is (ADR-0201 decision 6). `an_erased_requests_key_confirms_no_guess` sends guesses and a different request before the erasure and after; it fails with the mask removed and with the erasure's guard removed.

### D655
**An assignment of no value answered `501 not_run`**: `count := count + inputs.by` where `count` is unset answered a fault `errors.md` describes as a construct not run yet, in both backends. Found 2026-10-14 by the fourteenth production review's adversary, N5.

**Resolved** 2026-10-14: the request is refused `value_in_range`, in both backends (ADR-0201 decision 7). `an_assignment_of_arithmetic_on_an_absent_value_is_refused` and the Studio's `test_an_assignment_of_an_absent_sum_is_refused_alike` each fail with their backend's refusal removed.

### D656
**Work for a client that has gone runs to its end in its pool**: a read runs on its connection's own task, so nothing notices its client leave until it returns; sixteen metric reads abandoned after half a second ran on, and a seventeenth waited 30.3 s and was answered `503`. Found 2026-10-14 by the fourteenth production review's adversary, N6.

**Resolved** 2026-10-14 (ADR-0205 decision 16): every read runs its work off its connection's task, so the connection sees its client go and drops the answer it waited for, which moves the read's stop, and the read ends at its next step and gives back its slot; a write still runs to its end (`main.rs`, `answered_off`; test `a_read_whose_client_goes_is_stopped`).

### D657
**A query computing a field that scans its type waited among the worklists**: a query's pool was chosen by its filter and order, so one asking for a derived attribute counting the owner's open tasks, 17 ms a row, ran in the worklists pool, four making a worklist wait 5.6 s. Found 2026-10-14 by the fourteenth production review's adversary, N7.

**Resolved** 2026-10-14: a query computing a field that grows with the store, asked for or in its type's summary, waits among the analytics (ADR-0201 decision 8). `a_types_reads_grow_where_its_rules_read_the_store` fails with either source of fields ignored.

### D658
**A limit over an unbounded set left objects past it stuck, unnoticed**: a cascade or a loop declares a limit, and an object holding more can never take its transition, a claim of 201 lines never withdrawn, paid or erased; the checkers' `unbounded_reach` noticed only an erasure's. Found 2026-10-14 by the fourteenth production review's adversary, N8.

**Resolved** 2026-10-14: the notice covers every transition's cascades and loops, in both checkers, but a loop with `where` on a transition other than an erasure, whose limit bounds what it keeps (ADR-0201 decision 9). The reference checker's planted claim, with a filtered loop not noticed, fails its self-test without the cascades' notice, and the oracle fails the core without either.

### D659
**An import dropped an entry time of an untracked dimension**: `entered` naming a dimension its type does not track was taken, the batch written, the time dropped, where a legacy interval of one was refused. Found 2026-10-14 by the fourteenth production review's operator.

**Resolved** 2026-10-14: refused on a new object and on a refresh (ADR-0201 decision 10). `a_dry_run_refuses_what_the_run_refuses` fails with either refusal removed.

### D660
**A long `--socket` path was refused after `--create` made the store**: the path's length was checked where the socket is bound, after the store was made. Found 2026-10-14 by the fourteenth production review's operator.

**Resolved** 2026-10-14: refused with the arguments, exit 2, nothing made (ADR-0201 decision 10). `a_deployments_edges_are_said` fails with the check removed.

### D661
**The guide's backup timer kept every copy**: the unit took a copy every 15 minutes and expired none, about 12 GB a day on two years and 38 GB on six. Found 2026-10-14 by the fourteenth production review's operator.

**Resolved** 2026-10-14: the unit deletes local copies older than a day, after a command of the operator's own copies them off the machine (ADR-0201 decision 10). Verified with `systemd-analyze verify` and the expiry run on a directory of old and new copies.

### D662
**A process id's file was committed**: `t40k.pid`, written at the repository's root by a reviewer's run, was staged with `git add -A` in `24e7ff6`. Found 2026-10-14 by the fourteenth production review's operator.

**Resolved** 2026-10-14: removed; a lesson to read untracked paths before staging (`LESSONS.md`).

### D663
**An erased actor's identity survived where an effect wrote it**: an erasure of an actor whose identity is personal replaced it where the engine records actors, but not in a flow's attribute set to `actor.id`, the README's `approved_by` pattern: a memo's `author` kept the erased person's address, a `get` answered it, a query found the memo by it, and the store's file held it after the `-wal` was cut. Found 2026-10-14 by the fifteenth production review's adversary, M1.

**Resolved** 2026-10-14: the erasure also replaces it in every attribute an effect sets to `actor.id` or `actor.principal`, and in every input a `create` or `call` passes either, column and event payload, in both backends (ADR-0202 decision 1). `an_erased_actors_identity_leaves_the_store` reads neither in the columns nor in the payloads, nor the address in the store's bytes, and fails with either name set, or either rewrite, removed; the Studio's `test_an_erased_actors_identity_leaves_what_an_effect_wrote_alike` fails without the reference runner's.

### D664
**The concurrency fix lived in the build's environment**: `core/.cargo/config.toml` was read only by a build run from `core/`, so a build from the repository's root with `--manifest-path` brought the collapse back, four filters 11.3 s each, said by one start line alone. Found 2026-10-14 by the fifteenth production review's operator.

**Resolved** 2026-10-14: the configuration is at the repository's root, read by a build anywhere inside it, and the core's build script stops a build without the flag (ADR-0202 decision 2). A build from the root passes; one with the flag emptied stops with its reason. `each_connection_keeps_its_own_page_cache` still holds the library.

### D665
**An unknown actor's query passed the personal guard**: the guard read only an agent's kind, so an agent the store did not know yet got a person's id from a filter on names. Found 2026-10-14 by the fifteenth production review's operator.

**Resolved** 2026-10-14: the guard applies to every reader but actors the store knows as people or services (ADR-0202 decision 3). `an_agents_query_by_a_personal_member_is_refused` fails with an unknown actor answered. An exemption written for the operator was found equivalent by its mutant, the operator being a person, and removed.

### D666
**A metric read bound on the wire read its type whole**: ADR-0201 decision 2 narrowed a guard's metric, whose binding is a value, not a read's, whose binding is the wire's: 0.35 s on six years for one claimant. Found 2026-10-14 by the fifteenth production review's operator.

**Resolved** 2026-10-14: a wire binding is decoded as its attribute holds it and narrows the read (ADR-0202 decision 4). `an_objects_metric_bound_to_a_column_reads_by_it` reads one claimant's total on the wire without the type, and fails with the decoding removed.

### D667
**A date moved by part of a day answered `501 not_run`**, in both backends, for a flow both checkers accept. Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14: it has no value, so an effect writing it is refused `value_in_range` (ADR-0202 decision 5). `a_date_moved_by_part_of_a_day_has_no_value` and the Studio's `test_a_date_moved_by_part_of_a_day_is_refused_alike` each fail with their backend's not-run restored.

### D668
**An identity shaped as an object's id in another case was taken**: `Staff-2` was an identity while `staff-2` named the object, so two spellings named two actors. Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14: the shape is refused in any case, in both backends (ADR-0202 decision 6). The Studio's `test_an_identity_shows_what_it_is_alike` fails with either backend's case kept.

### D669
**A type added later may make an identity name an object**: an identity `widget-66`, taken before a version added a type `Widget`, is read as that object's id once one exists, and the publish says nothing. Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14 (ADR-0205 decision 4): a publish adding a type whose ids would name an identity an actor holds, in any case, is refused `identity_shadowed:<Type>`, naming the actors by their objects; and an actor string naming both an object and another actor's identity names no actor, which a store an earlier release wrote can hold (`publish.rs`, `request.rs`; tests `a_type_whose_ids_would_name_a_held_identity_is_refused`, `an_actor_named_ambiguously_is_no_actor`).

### D670
**An agent's `check` revealed personal values and left no trace**: `check` records nothing, so an agent named a unique email's holder, and halving a guess against an invariant recovered a personal salary in 30 calls. Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14: `agents.md` lists `check` among what the gateway refuses an agent, beside `occurred_at` the gateway sets (ADR-0202 decision 7). The generated tools offer no `check`.

### D671
**A per-person metric's value travels in events' `consulted`**: each guarded event records what its guard was told, a person's monthly total among it, which `history`, `events`, `pull` and `export` answer. Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14: `agents.md` says to filter `consulted` as the metric is (ADR-0202 decision 7).

### D672
**The start's `-wal` message read as advice to delete it after a crash**: it ended "after a restore, stop and remove it". Found 2026-10-14 by the fifteenth production review's adversary.

**Resolved** 2026-10-14: it says a crash's `-wal` keeps every acknowledged write, and only a restore's is removed (ADR-0202 decision 7). Read, not tested.

### D673
**A restore brings back what was erased, unsaid**. Found 2026-10-14 by the fifteenth production review's adversary, inferred from reading.

**Resolved** 2026-10-14: `operate.md` says to keep a record of erasure requests outside the store and ask again after a restore (ADR-0202 decision 7).

### D674
**`operate.md` lacked a prune unit, the socket's order and other steps**: the first publish used a socket only the next section's unit makes, the daily prune had no unit, nothing said the store is on a local filesystem, and `/health` stays `200` while the listener is full. *Retracted 2026-10-14:* this entry also said the alert list leaned on metric names no release promises; ADR-0183 holds `/metrics`' names under ADR-0180's promise, so that part was no defect, and the guide's text written for it was wrong and is corrected. Found 2026-10-14 by the fifteenth production review's operator.

**Resolved** 2026-10-14: each said; the prune script, which fails on a refused prune answered `200`, run against a service on a socket, and its units checked with `systemd-analyze verify` (ADR-0202 decision 7).

### D675
**`agents.md` named the wrong refusal code**: `malformed_filter`, where the service answers `personal`. Found 2026-10-14 by the fifteenth production review's operator.

**Resolved** 2026-10-14: corrected (ADR-0202 decision 7; `LESSONS.md`).

### D676
**A busy `--metrics-bind` port was refused without the flag's name**. Found 2026-10-14 by the fifteenth production review's operator, beside a quick-check refusal printed twice, which was not reproduced.

**Resolved** 2026-10-14: the refusal names the flag (ADR-0202 decision 7). Read, not tested.

### D677
**An erased identity survived where the flow copied it**: ADR-0202 decision 1 replaced an erased actor's identity where an effect wrote it from `actor.id`, not where the flow then copied it: an order's `requester`, created from a request's `requested_by`, kept the address in its column and its creation event's inputs, and so did a memo's `copied_by`, answered by `get`, queries and the export, and held in the store's file. Found 2026-10-14 by the sixteenth production review's adversary, N1.

**Resolved** 2026-10-14: the erasure replaces it by value in every attribute and recorded input of type `identity`, in both backends (ADR-0203 decision 1). `an_erased_actors_identity_leaves_the_store` holds an author, a copy another actor made, a receipt's input passed from it and a client's input of type `identity`, and fails with each of the three sets, or either rewrite, removed; the Studio's `test_an_erased_actors_identity_leaves_what_an_effect_wrote_alike` fails without the reference runner's.

### D678
**A metric read a personal value through a reference or a derived attribute**: check 56 read only a metric item's own members, so `d.owner.name`, `max(d.owner.salary)` and `d.owner_name` were accepted by both checkers, and an agent's metric read answered each person's name and salary; a read's filter on `d.owner_rich` or `d.owner_name >= "B"` was answered. Found 2026-10-14 by the sixteenth production review's adversary, N6.

**Resolved** 2026-10-14: both checkers refuse a metric over objects reaching a personal value past its first hop, a derived attribute judged as check 10 judges what carries one; a read's filter on a derived attribute reading one is refused `personal` (ADR-0203 decision 2). The reference checker's plant fails its self-test without either route, the oracle fails the core without either, and `a_filter_reaching_a_personal_value_through_a_derived_one_is_refused` fails with the derived route removed.

### D679
**A `pull` past the log answered an empty page**: a subscriber's cursor from before a restore was answered with no events and a settled cursor behind it, so the events written since never came, where `export` and `acknowledge` refuse it and errors.md said `pull` did. Found 2026-10-14 by the sixteenth production review's operator.

**Resolved** 2026-10-14: refused `invalid_cursor` (ADR-0203 decision 3). `a_cursor_the_store_never_handed_out_is_refused` fails with the check removed.

### D680
**The guide's socket calls needed the service's user, unsaid**: `/run/objectflow` is `0750` and the socket `0660`, so an administrator's shell following `operate.md` was denied. Found 2026-10-14 by the sixteenth production review's operator.

**Resolved** 2026-10-14: said (ADR-0203 decision 4).

### D681
**A build from the root took rustup's default toolchain, unsaid**: `rust-toolchain.toml` is in `core/`. Read 2026-10-14 by the sixteenth production review's operator.

**Resolved** 2026-10-14: the guide builds from `core/` and says why (ADR-0203 decision 4); moving the pin would change workflows that have not yet run on GitHub.

### D682
**An erased value stayed in an index page's free space**: after 4,000 rows holding an erased address were rewritten, 14 copies stayed in one index page's free gap despite `secure_delete`; nothing reads them through the service. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14: `operate.md` says a `VACUUM` with the service stopped leaves none, measured on a copy where 929 such copies became none (ADR-0203 decision 4). Since 2026-10-15 `maintain`'s `rebuild_indexes`, which `operate.md`'s daily housekeeping runs, rebuilds every index after an erasure with the service running, one a writer's turn (ADR-0204 decision 9.5).

### D683
**A page's memory followed what it read, unsaid**: a 9.8 MB page of text-heavy objects took 145 MB, twelve at once 1.1 GB. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14: the memory guide says so (ADR-0203 decision 4).

### D684
**`export` names a personal identity as `actor_id`, unsaid**. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14: `operate.md` says to filter `actor_id` where identities are personal, or give actors opaque ones (ADR-0203 decision 4).

### D685
**`errors.md` gave the wrong code for a decimal's places**: `out_of_range`, where more places than the scale is `malformed`. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14: corrected from the code (ADR-0203 decision 4).

### D686
**Any actor may run `import_batch`, unsaid**: an import may admit invariant violations and records the `decided_by` it is given. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14: `operate.md` keeps `maintain`, `upgrade` and `import_batch` to the operators' tools (ADR-0203 decision 4).

### D687
**Both checkers accept three constructs the core refuses at run time**: `"by " + actor.id` and `count(d)` in a metric answer `501 not_run`, and `actor.principal` assigned where a request sends none refuses it. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-15: both checkers type `actor`'s members, refusing `"by " + actor.id` under check 24, and refuse a metric's `count` of an expression; and a step that is exactly `actor.principal` skips its write where the request names none, in both backends, which no checker could decide (`TODO.md`).

### D688
**Writes answered while `/health` found the store unreadable**: after the store's file was overwritten in place, `/health` said `store_unreadable` while writes were answered `200`. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14 (ADR-0205 decision 8): once the service finds its store lost, by `/health`, by a read or a write meeting SQLite's words for a corrupt file, by a file that no longer begins as a SQLite database, or by the store's file or its `-wal` replaced or removed, it latches: every later read and write answers `503`, and the stop skips its checkpoint, until a restart (`main.rs`; tests `a_store_found_lost_is_served_no_more_until_a_restart`, `a_store_found_unreadable_latches_the_service`).

### D689
**A subscription to nothing is taken and delivers nothing**: a subscription to a type that does not exist, to unknown transitions, or with a negative `dead_after` is taken, silently. Found 2026-10-14 by the sixteenth production review's adversary.

**Resolved** 2026-10-14 (ADR-0205 decision 10): `subscribe` is refused `invalid_input` where `target_type` names no type of the installed version by its exact name, `transitions` names one no selected type declares, a duration is not positive, or `dead_after` is before `lagging_after`; in the engine's input check, so the built-ins' fingerprint stays (`request.rs`; test `a_subscription_selecting_nothing_is_refused`).

### D690
**A dropped type's objects unreadable after a restart**: a version dropping a type retired it in the library it installed, but a store opened again loaded the latest version's source alone, so every object of the dropped type named a type the library lacked, and every read of one answered `500`. Found 2026-10-14 while building the audit's personal data S14, by a deployment test restarting the service after the drop; neither the audit nor a review had restarted after one.

**Resolved** 2026-10-14: a store opened rebuilds the types an earlier version declared and a later one dropped, retired as the publish retired them, with their erasure kept (`store.rs`, `publish::retired`; test `a_dropped_types_objects_stay_readable_and_erasable`).

### D691
**An object an erasure redacted counted as erased itself**: an object's own erasure was read from any of its events of source `erased`, which the `redact` event an erasure records on another object whose value it redacts also is, and a proposal's `invalidate`. Such an object then refused every write of its personal attributes `not_erased`, for good. Found 2026-10-14 while building the audit's write path A-01, when a label redacted with its subject read as erased.

**Resolved** 2026-10-14: an object's erasure is an event of source `erased` other than `redact` and `invalidate` (`store.rs`; test `an_erasure_redacts_its_history_reaches_its_observations_and_stays`).

### D692
**The log does not reproduce a row: an event records its request's inputs, never what its effects wrote.** ADR-0033 decision 2: "A fold of an object's events must reproduce its row; a repair tool may verify and rebuild rows from the log, never the reverse"; `storage-schema.md` §4: "`payload` is the writes and the inputs of one transition". The core's payload is the request's inputs (`request.rs`, `written`, taken from `inputs`), with what its guards consulted and an override's or a correction's reason; an effect's assignments, clears and set changes and a default are in no event. Observed 2026-10-16 through the core's wire: `bump`, assigning `count := count + inputs.by` and `stamp := now`, taken twice on a `count` defaulting to 0, leaves a row of `count: 10` and a `stamp`, and three events whose payloads are `{"inputs": {}}` and twice `{"inputs": {"by": 5}}`. By the code, not probed, a minted identifier is in none either: `mint` writes the row after `written` is taken. Re-executing the log is no repair by the design either: `storage-schema.md` §6 allocates a sequence's value outside the request's transaction, so that a refused creation leaves a gap (ADR-0029), which a replay of the satisfied requests would not leave. Found 2026-10-16 building the adversarial harness's condition "an event whose replay does not reproduce the row" (`adversarial-harness.md` §1); the interval index's tracked members, left there for the same reason, are the same defect.

Brought to the author the day it was found, with a recommendation (`TODO.md`, under ADR-0204's area 1, beside the harness's §1 conditions), and decided the same day as recommended, ADR-0209 decisions 1 to 4.

**Resolved** 2026-10-16 by ADR-0209: each event's payload holds `wrote`, what it changed on its object, at every site that records an event, and the store's creation; an erasure redacts it as it redacts inputs, an erased identity is replaced in it, and `export` omits a personal attribute's writes. The harness's replay condition folds each object's log after each step (`adversarial-harness.md` §1), and the core's tests fold the log after an import, a migration, an erasure and an invalidation (`store::assert_log_folds`); seventeen mutants killed.

### D693
**An actor's identity another actor holds is refused with nothing in its record of what it read.** A user added with the identity an agent holds is refused `invariant_violated`, `Agent.identity_taken` (ADR-0190 decision 4), and the verdict names the agent; its attempt row's read set held the new user and `login_unique`'s empty scan of `User`, and neither the agent nor the scan of the actor types that found it. `identity_holders` reads each actor type's folded identity column directly, past the reading an invariant's other checks record into, where an external identifier's check records a scan of every type holding one and each holder (ADR-0088, ADR-0158). So the refusal could not be explained from its record: replayed over its read set, the request was satisfied. Found 2026-10-16 by the adversarial harness's refusal condition at forty seeds of 300, the service fixture's twenty-sixth seed, reduced to two requests: an agent issued with `key_id` `x`, then a user added with `login` `x`.

**Resolved** 2026-10-16: the check records a scan of every actor type under `identity_taken`, empty where none holds the identity, and each other actor holding it at its version, as an external identifier's check does (`request.rs`, `failing_invariants_reading`); held by `tests/redecided.rs`'s `an_identity_another_actor_holds_is_refused_over_what_it_read`, which fails with the holders left unrecorded.

### D694
**A second correction of an observation is refused with nothing in its record of the correction that refused it.** An observation already corrected is refused a second correction `corrects_current`, the built-in rule of `declaration-syntax.md` §6.8, and the verdict names the correction recorded first; its attempt row's read set held the subject and the observation named, and not the correction, which the rule found by reading each kind that can correct by its `corrects` column, past the reading the guards record into. Replayed over its read set, the request was satisfied. A satisfied correction likewise recorded nothing of its having found none. Found 2026-10-16 by the adversarial harness's refusal condition at forty seeds of 300, the service desk fixture's eighteenth seed, a `RequestApproval` corrected twice.

**Resolved** 2026-10-16: the rule records a scan of each kind that can correct under `corrects_current`, its match the correction found, empty where none, into the request's read set and the event's, as a uniqueness check records its own (`request.rs`); held by `tests/redecided.rs`'s `a_second_correction_is_refused_over_what_it_read`, which fails with the match left unrecorded.

### D695
**A member read through a reference that its type does not declare was accepted, and refused every request at run time.** Both checkers type a path through a reference by the target type's member and gave a name the type does not declare no type and no finding, so `customer.nonexistent + 1 h >= now` passed check 2 and step 3, where a bare `nonexistent` is refused `names`. A guard reading it is unknown at run time and refuses every request it guards. Found 2026-10-16 withdrawing a mirror's `imported_at` (ADR-0210 decision 3), which a path read as `customer.imported_at` and nothing refused.

**Resolved** 2026-10-16: both checkers refuse such a member, "it reads {m} of {T}, which {T} does not declare", a type's members being its attributes, derived attributes and observation kinds, what every object has, its flow data, its state and its referrers, and the withdrawn `imported_at` named as withdrawn (`check-flows.py` `Typing.undeclared`, `check/names.rs` `undeclared`); held by a plant and the oracle, two mutants of each checker killed. The corpus's only use of a member outside the first list, `intervals` read through a reference, set the flow data's place in it.

### D696
**An invariant's scan of a type included the object written, so every booking under a no-overlap rule was refused, the first included.** ADR-0061 decision 1 has a type-scan invariant range over every other object, the object written never in the scanned set; both backends scanned the whole type, so `none(b in Booking where b.room == room and b.start < end and b.end > start …)`, the overlap rule `declaration-syntax.md` §3.4 gives, was false for every booking, which overlaps itself, and any uniqueness written as a scan was false for every object. A creation and an update alike: confirming the only booking of a room was refused. The two backends agreed, so their tee never found it, and no flow of the corpus holds an invariant that scans a whole type, only ones over a relationship. Found 2026-10-17 checking, for the operations platform's agent, whether the core refuses an overlapping booking on SQLite: a booking flow published to the release service refused its first booking `no_overlap`.

**Resolved** 2026-10-17: where an invariant is decided, its scan of a type leaves out the object written, in the core (`Evaluator::over_others`, set in `failing_invariants_reading`) and the reference runner (`Evaluator(..., others=True)` in `failing_invariants`), every invariant judged there, a request's, a publish's simulation and an import's alike. Held by `an_invariant_scans_every_other_object` (a first booking, an overlap and an enclosure refused naming the booking overlapped, touching ends, a move within its own span and into another's, a cancelled booking), the runner's self-test and the tee test `test_scans.py`; a mutant of each backend killed. Probed on the release service: sixteen requests at once for one slot applied once. Where a refusal names the objects in conflict the object was already left out (`Named::on`), so the naming needed no change.

### D697
**A scan narrowed by an index named what its narrowing read.** An aggregate's `where` names nothing and the aggregate names what it selects (`DESIGN.md` §5.5); the core narrows a type scan by the columns its `where` compares (ADR-0162 step 3), and evaluated the compared values before naming was suppressed, so an overlap refusal named the room its `where` read beside the booking it overlapped, where the reference runner named the booking alone. Found 2026-10-17 by the tee test written for D696, the first in the corpus to scan with a narrowable `where`.

**Resolved** 2026-10-17: the narrowing's evaluation names nothing, as the `where`'s does (`eval.rs` `aggregate_choosing`); held by `an_invariant_scans_every_other_object` and `test_scans.py`, a mutant killed.

### D698
**The harness's oracle scanned the object written, so a booking overlapped itself there too.** D696's fix left the object written out of an invariant's scan of a type where the core and the reference runner decide an invariant; the adversarial harness's own check that no run reaches an impossible state evaluated each invariant with a plain evaluator, the object scanned among the others, so the first fixture holding such a scan, the bookings sample, failed it at its first booking: `bookings seed 1: invariant at step 16: booking-3's invariant no_overlap is false`, reduced to two rigs added and one booking. The engine was right and the oracle wrong; no fixture held a whole-type scan until 2026-10-18 (`TODO.md`, a corpus flow whose invariant scans a whole type), so the harness never ran one.

**Resolved** 2026-10-18: the harness evaluates each invariant over the other objects, as the engine decides it (`objectflow-harness` `lib.rs`, `.over_others()`); held by the bookings fixture, the check failing without it on the trace above. The core's one other evaluation of an invariant, `invariant_objects`, only names the objects in conflict, and its naming already leaves the object out (`Named::on`).


### D699
**A chain of `implies` counted as no level of nesting, so a long one exhausted the stack.** `flow-format.md` §5 counts each `implies` as a level of the 64 an expression may nest. Both parsers' `implies` recursed into itself for its right side without counting one (`expr.rs` `Parser::implies`, `flowexpr.py` `Parser.implies`). A chain of 65 to 127 parsed against the format. A longer one recursed once per `implies` before the tree's bound refused it. On a sandbox, the debug build of `517424f9` aborted on a query filter of 20,000 (`thread 'tokio-rt-worker' has overflowed its stack`, exit 134). The reference parser raised `RecursionError` at 1,000. Found by the cleanup audit of 2026-11-22 and reproduced the same day.

**Resolved** 2026-11-23: each `implies` nests its right side a level in both parsers, as `not` does, and is refused at the 64th with "the expression nests deeper than 64 levels". Held by `each_implies_nests_a_level`, and by the flow checker's plant "a chain of implies nested past its bound", which the core's oracle compares. Each fails with the count removed.

### D700
**A tree past the depth bound was built whole, and its drop exhausted the stack.** The core's parser built a chain of `or`, `and`, `+`, `-`, `*`, `/` or member reads to its end, then refused it as deeper than 128 levels. Dropping the refused tree recursed once per level. On a sandbox, the debug build of `3f56ad38` aborted on a query filter of 200,000 `or`s, a 1 MB body, and refused one of 20,000. The reference parser was not affected, since it counts depth without recursion and Python frees a deep tuple without recursing. Found while reproducing D699.

**Resolved** 2026-11-23: the parse counts each node's depth as it builds it. Where a node would pass 128, it builds a stand-in of one level, so no deeper tree is made (`expr.rs` `Parser::made`). The expression is refused at its end as before, and a syntax fault after it is still named first. Held by `a_chain_far_past_the_trees_bound_is_refused_unbuilt`, over seven operators at 129 and at 200,000 terms, which overflows its stack with the stand-in removed. A debug assertion also checks, on every parse the tests make, that the counted depth is the tree's.

### D701
**The Flow Studio's page lacked the input reason `wrong_media_type`, so it named a file of the wrong type "undefined".** ADR-0239 decision 2 added the reason, and both of the Studio's backends answer it (`apps/flow-studio/server/tests/test_media_types.py`). The page's union `InputReason` (`web/src/api/wire.ts`) and its table `REASON` (`web/src/session/explain.ts`) were not given it, so the sentence under such a verdict read "The input receipt is undefined". Found by the cleanup of 2026-11-22, read from the code.

**Resolved** 2026-11-24: the union and the table hold `wrong_media_type`, in the core's order (`verdict.rs` `InputReason`), and the page says the input is "of a media type it does not take". Held by `explain.test.ts`'s case for the reason, which rendered "undefined" and failed the type check without the fix.

### D702
**A key replayed a request to an actor or a principal that no longer acts, before refusing it.** `DESIGN.md` §6 refuses an actor or a principal the store does not know, or one in a state it does not act in, at step 1, and replays a key at step 2; ADR-0182 decision 6 puts `actor_active` before every other verdict. `request_told` found the key's actor by `resolve_actor`, which returns an actor whatever its state, and replayed before `request_who` could refuse it, so an actor gone away, or a request naming a principal gone away, was answered the request's first verdict again. A principal the store did not know made the retry's digest differ, so it was answered as a reused key, not refused `actor_known`. A batch's key did the same (ADR-0228 decision 8). Found by the cleanup of 2026-11-22, read from the code; reproduced by its test on `38fb069a`, where an actor away was answered its note's creation again, marked as a replay.

**Resolved** 2026-11-24: a request and a batch take their key's actor and principal from `acting`, which applies step 1 to both: one that fails it replays nothing, and is refused next, `actor_active` or `actor_known`, writing nothing, as without its key. Back in a state it acts in, the actor's retry replays. Held by `a_key_replays_nothing_to_an_actor_or_a_principal_that_does_not_act`, on both backends, for a request's own key, a key applied for a principal, and a batch's of each, which failed without the fix.

### D703
**An external identifier's uniqueness was named after every declared one, against declaration order.** `DESIGN.md` §5.5 names an object's failing invariants with every `<attribute>_unique` by attribute in declaration order, and the refusal's remedy is the first named invariant's. `failing_invariants_reading` checked each attribute's declared uniqueness first, then each external identifier's `<attribute>_unique` in a second pass, so an identifier declared before a unique attribute was named after it, in `InvariantViolated.failures` on the wire. The reference runner does not model an external identifier's uniqueness, so no comparison could see it. Found by the cleanup of 2026-11-22, read from the code; reproduced by its test on `38fb069a`, where a part breaking both was refused naming `code_unique` before `ref_unique`.

**Resolved** 2026-11-24: both passes collect each failure with its attribute's place, and the failures are named in that order, before `identity_taken`. Held by `uniqueness_failures_come_by_attribute_an_identifier_among_them`, on both backends, which failed without the fix.

### D704
**The Flow Studio's sandbox on the reference runner refused a set of references given as an input.** `values.py` `decode_input` read a set's elements by stripping `[]` from the spec's `type`, but a set of references is spelt on `reference` (`flow-format.md` §4.3, `reference: "Item[]"`), which it left as it was. Each element, an id, was then read as a set again and refused as the wrong kind, so the request was refused `invalid_input` on the runner where the core took it. Found by the cleanup of 2026-11-22, read from the code; reproduced 2026-11-24 on `2d4e9a96`, a request giving an `Item[]` input of one id refused `no_such_object` by the runner and taken by the core.

**Resolved** 2026-11-24: a set's elements are read with `[]` taken from its `type` or its `reference`. Held by `test_a_set_of_references_on_the_wire_is_read_as_its_ids`, which reads one id taken and a number refused, and `test_a_set_of_references_is_taken_alike_through_the_sandbox`, which sends the request to both backends; each failed without the fix.

### D705
**A type moved to another module under its own name was noted as gone from the module it left, and compared with nothing in the module it reached.** ADR-0229 decision 7 makes such a type no move: the store keeps one type whichever module declares it, with its objects and their transitions. Both checkers compared each module only with that file's previous text (`check/migration.rs` `migration_pair_errors`, and `check-flows.py`'s). So the module it left noted it, `migration`, "gone from this module", though a publish is given the whole version and so knows whether another module declares it; a consumer reported it (issue #114). The module it reached had no previous text of it, so no rule of the comparison read it. A state it dropped as it moved was not refused, and an attribute's changed type was not noticed; both were probed. The other rules key on the same lookup, read at the site: check 60's erasure, `rule_changed`, `personal_dropped` and `taken_by_dropped`. An enumeration moved alike had its members compared with nothing. The publish refuses a dropped state only where an object is in it (`removed_state:`). Found working #114, and reproduced on 2026-11-25 at `3f560ad6` through the Studio's two backends. A version moving a ticket type and its enumeration to a new module was noted gone. One that also dropped a state no object was in got that notice alone, and nothing refused it.

**Resolved** 2026-11-25: each checker reads, before any module, which module of the version before declared each type and enumeration, and every type the modules checked declare (`previous_homes`, `version_types`). A type or an enumeration a module declares that another module declared is compared with what it was there, by every rule of the comparison. A type gone from a module is noted only where no module checked declares it, so a module checked alone with `--previous` notes it as before (ADR-0229 decision 7). Held by the flow checker's seven cases "a type moved to another module", which the core's oracle compares, and by the Studio's `test_a_type_moved_to_another_module_under_its_name_is_the_same_type` through both backends. Four mutants of each checker were each caught, and the Studio test failed with both checkers as they were.

### D706
**Every request walked the whole library for the names it marks personal, and 0.32.0 made each walk about fifteen times dearer.** A request's digest masks each input that any type marks personal, by name (`request_digest`, ADR-0201). It read those names from `eval::personal_names`, which judges every input of every transition of every type (`input_personal`). 0.32.0 added two hops to that judgment: what a cascade clause and a follows clause pass an input on to (`cb0e5bb5`, #103). The cascade's hop listed a composite end's whole family, every type tested with `is_a`, before reading whether any clause was on the transition (`f39eae24`). On the repository's samples the walk cost about 0.19 M instructions at 0.31.0 and 2.9 M at 0.32.0, and ran 858 times in one dry run, once a request, 15 % of its instructions (callgrind). A consumer reported a dry run taking much longer at 0.32.2 than at 0.30.0 over the same flows (issue #116). Reproduced 2026-11-26 on the published services with `scripts/profile/dry-run.py --parts 15`: the samples and a generated module of 15 types with composite parts, 61 types in all. The dry run took 4.6 s of CPU at 0.30.0 and 0.31.0, and 10.0 s at 0.32.0 and 0.32.2.

**Resolved** 2026-11-26: a library computes the names it marks personal once, on first use, and its clones share them (`model::PersonalMemo`). A type it holds retired after its load starts them again (`Library::hold_retired`), since its personal attributes are the library's to mask. The cascade's hop lists a part's family only for a clause on the transition judged. The same dry run took 3.6 s, and on the samples alone executed 14.28 G instructions, as 0.31.0 did, against 16.75 G at 0.32.0. Held by the core's `a_library_is_walked_for_its_personal_names_once`, which counts the walks over five requests and reads a retired type's personal attribute after the memo was filled. A walk on every call, and a memo kept across a retired type, were each caught.

### D707
**A type moved to another module under a new name was noted as gone from the module it left, though the version moves it.** Such a move is declared in the `moved_types` of the module that declares its target, the one module whose migration may name the target: a move declared in the module the type left is refused, "the migration moves <Type> to <target>, which this module does not declare" (probed in the flow checker). The checkers' `gone` check read this module's moves, its retirements and, since D705, the types other modules declare, but not the moves other modules declare. Both checkers already held those moves, as `every_moved`, a few lines above the check (`check/migration.rs` `migration_pair_errors`, and `check-flows.py`'s). So the module the type left noted it, `migration`, "gone from this module", and the module that could answer the notice was not that one; the publish carried the objects. A consumer reported it (issue #117). D705's fix read one form of a move, a type declared under its own name, and left this one. Reproduced 2026-11-26 at `59ba2607` by the flow checker's case "under a new name, the move declared where it lands", and through both of the Studio's backends.

**Resolved** 2026-11-26: each checker reads every type a module of the version moves where it reads the types other modules declare, so such a type is not noted gone. A module checked alone with `--previous` still notes it, since the module that moves it is not among the files checked. `flow-format.md` §4.16 says so. Held by the flow checker's two cases "under a new name", which the core's oracle compares, and by the Studio's `test_a_type_moved_to_another_module_under_a_new_name_is_not_gone` through both backends. The oracle failed with the core's check as it was, and the Studio test with both checkers as they were.

### D708
**An example could not state the state its requested object reaches through a transition its request reaches.** Both checkers allowed an applied example only the states its transition leaves its object in: the target of an initial or external one, and the states an internal one is taken from (`check/examples.rs`, and `check-flows.py`'s `example_errors`). A request also takes every transition its calls, creations, cascades and follows reach, and a call among them may act back on the requested object, as a follower's own transition calling the object it follows does. The run then moved the object on, so each state an example could state was refused: the one reached by the check, `<Type>.<transition> does not leave an object in <state>`, and the one the transition names by the run, `expected the object in <state>, and it is in <state>`. A consumer reported it with a follower's call (issue #125). The same held for a plain call: an external transition calling another object's transition that calls back. Reproduced 2026-12-03 at `177dd766` on samples naming nothing of the reporter's: a slot's internal `note_ended`, followed by a hold whose `give_back` calls the slot's `done`; a slot's `keep` calling a keeper's `close_out`, which calls the slot's `done`; and the same call made over `referrers`, whose target's type cannot be known.

**Resolved** 2026-12-03: an applied example may state the target of any external transition of its object's type, or of a base, that its request reaches beyond its own at any depth, read from the walk that already qualifies a refusal's clause (`beyond`, issue #83), and any state of the type where the walk reaches a call whose target's type cannot be known. A state no such transition reaches is still refused, and the run decides between the states allowed. It over-reads where a transition of the type is reached on another object, a part or a follower of the same type. `flow-format.md` §11.4 says so. Held by the flow checker's `reached_state_plants`, six cases the core's oracle compares: the three samples clean, a follower's own state refused for the slot, a state nothing reaches refused, and a reachable state the run does not leave failed by it. The oracle failed with the core's check as it was. Three defects planted in each checker, the walk's blind call ignored, another type's transitions read, and calls not read, were each caught.

### D709
**A cascade's or a follow's inputs were not read for the names they read.** `flow-format.md` §5 requires every name an expression reads to be declared, at step 3, and §4.3 says a cascade's inputs are expressions over the whole and a follow's over the follower. Neither checker read a clause's inputs for their names (`read_errors` in `check-flows.py` and `check/names.rs`), so `inputs: { why: nosuch.label }` loaded clean on both, the follow's `where` alone read since ADR-0295. Found 2026-12-03 building ADR-0295, and reproduced 2026-12-04 at `7ed16290` on both checkers with a rack's cascade and a hold's follow of the repository's own.

**Resolved** 2026-12-04: each clause's inputs are read as the type's other expressions are, a cascade's over the whole, an inherited part's included, and a follow's over the follower. A module reading a name its clause's type does not declare is refused where 0.33.1 loaded it. `flow-format.md` §4.3 says so. Held by the flow checker's `clause_input_plants`, eight cases the core's oracle compares: an example lowering a rack, its slot dropped and its hold released, each told the rack's label; a cascade reading an undeclared name and one reading the part's member; a follow reading an undeclared name and one reading the rack's member bare; an inherited part's cascade reading the base's attribute, clean, and an undeclared name, refused; and a wrong order found by the run. Seven defects planted in the two checkers, no clause's inputs read, no inherited part's, no follow's, and the inputs read without the request's names, were each caught.

### D710
**The core's YAML loader accepts a tab where the flow checker's refuses it.** The core's loader reads a module as the flow checker's strict loader does (ADR-0143 decision 3), and that loader is PyYAML's `SafeLoader` (`check-flows.py:109`, `StrictLoader`), whose scanner refuses a tab wherever it looks for the next token: "found character '\t' that cannot start any token". saphyr-parser, through which the core reads (`yaml.rs:256`, `load`), follows YAML 1.2, where a tab may separate tokens, and the core refuses no tab of its own. So `a: \tb`, `a:\t"b"`, `[a,\tb]`, `- \tb`, `a: b\t# c` and `a: b\t` load in the core and are refused by the flow checker, with saphyr-parser 0.3.4 as with 0.4.1. And 0.4.1, taken 2026-12-10 for Dependabot's #118, also loads `a:\tb`, `a:\t-1`, `{a:\tb}` and `{?\tkey: value}`, which 0.3.4 refused. A tab inside a quoted scalar, a block scalar's content or a comment is read alike by both. Found 2026-12-10 comparing the two loaders on the texts 0.4.1's changes name, the core's at saphyr-parser 0.3.4 and at 0.4.1, the flow checker's under PyYAML 6.0.3 and 6.0.4, which read them alike.

**Resolved** 2026-12-10, at the author's direction the same day ("yes, fix D710 for the next release"): the core's loader judges each tab of a text holding one, in the text's order, from the spans of saphyr-parser's events, as PyYAML's scanner takes it: text inside a quoted scalar, a block scalar's content and a comment, and refused anywhere else, at its line and in PyYAML's words (`yaml.rs`, `Tabs`). Where saphyr-parser refuses the text itself, the tab its refusal stands for is reported, but a quoted scalar's continuation line beginning with a tab, which PyYAML reads (D711). A module holding such a tab is refused where 0.34.0 loaded it; `flow-format.md` §2 rule 5 says so, and the changelog lists it. Held by the flow checker's eleven planted tabs, eight refused and three read, which the core's oracle compares, and by `yaml.rs`'s two tests; eleven defects planted in the judgment were each caught, the oracle failing with none judged and with a quoted scalar's judged as between tokens. On 144 texts, 137 of them holding a tab, the two loaders read 132 alike; of the rest, eight are D711's, two are refused at the same line in other words, a tab after a tag and one in a directive, neither of which a module writes, one is an unterminated quoted scalar, worded otherwise before this, and one is a repeated key above a refused tab, which the core reports first where the flow checker, composing the whole text before it constructs, reports the tab.

### D711
**The core's YAML loader refuses three forms the flow checker's reads.** saphyr-parser follows YAML 1.2, and PyYAML, under the flow checker's strict loader (`check-flows.py:109`), reads more widely in three places. A quoted scalar's continuation line beginning with a tab in a block collection, as `a: "b\n\tc"`, is refused by the core, "tab cannot be used as indentation", and read by the flow checker as `b c`. A comment no blank separates from the token before it, as `a: "x"#c`, `[a,#c` or `a: [b]#c`, is refused by the core, "comments must be separated from other tokens by whitespace", and read by the flow checker, which begins a comment at any `#` where it looks for a token. An anchor or an alias, as `a: &x 1` and `b: *x`, is refused by the core's own loader, "a flow description writes each thing once" (`yaml.rs`, `load`), and read by the flow checker, whose whole run finds nothing in a module holding one. `flow-format.md` §2 states none of the three. Found 2026-12-10 fixing D710, each reproduced on both loaders, saphyr-parser 0.4.1 and PyYAML 6.0.4, and the anchor through the flow checker's whole run.

**Resolved** 2026-12-10, at the author's direction the same day ("yes, fix D711 and D712 too"): the flow checker refuses all three, at the core's line and in its words (`check-flows.py`, `StrictLoader` and `shallow`). Fixing it found the first form one case of YAML 1.2's rule for a quoted scalar's continuation lines, which are indented with spaces past the key or `-` of the block collection holding them: saphyr-parser also refuses `a: "b\nc"`, "invalid indentation in quoted scalar", which PyYAML read, and itself lets a sequence's entry's lines reach its `-`, as `- "b\nc"`, and a flow collection's reach less. Both checkers now hold YAML 1.2's rule in saphyr-parser's words, the core where saphyr-parser does not (`yaml.rs`, `continuation`), so a module whose quoted scalar continues no deeper than its sequence's `-`, or in a flow collection no deeper than its key, is refused where 0.34.0 loaded it. A comment after an inline mapping's `:`, as `{"a":#c`, which saphyr-parser reads, is read by both; an alias, whose anchor is refused before it, is refused in the core's words, where the core reported saphyr-parser's unknown anchor. `flow-format.md` §2 rules 5, 8 and 9 say so, and the changelog lists it. Held by the flow checker's planted forms, seven refused and two read, which the core's oracle compares, and by `yaml.rs`'s tests; twelve defects planted in the core and six in the flow checker were each caught, the oracle failing with the core's continuation unchecked. On 301 texts, D710's 144 and 157 more, the two loaders read 286 alike; the other 15 both refuse, eleven at the same line in other words, and four at another line: a repeated key above a refused tab (D710), a quoted key written over two lines, and two texts ending inside a quoted scalar.

### D712
**The core's YAML loader drops a tag the flow checker's reads.** PyYAML's `SafeLoader`, under the flow checker's strict loader (`check-flows.py:109`), constructs a scalar by its tag and refuses a tag it has no constructor for; the core's loader reads no tag (`yaml.rs`, `load`, a scalar event's tag unread). So `a: !!str 1` is the text `1` to the flow checker and the integer 1 to the core, `a: !!int "1"` the reverse, and `a: !foo b` is refused by the flow checker, "could not determine a constructor for the tag '!foo'", and loaded by the core as `b`. No YAML file of the repository writes a tag, and `flow-format.md` §2 does not mention one. Found 2026-12-10 fixing D710, reproduced on both loaders, saphyr-parser 0.4.1 and PyYAML 6.0.4, and the unknown tag through the flow checker's whole run.

**Resolved** 2026-12-10, at the author's direction the same day ("yes, fix D711 and D712 too"): both checkers refuse a tag on a scalar or a collection, `!` included, at its line, "a tag is refused: a value is read as it is written" (`yaml.rs`, `load`; `check-flows.py`, `shallow`). A module holding one is refused where 0.34.0 loaded it; `flow-format.md` §2 rule 9 says so, and the changelog lists it. Held by the flow checker's planted tags, on a scalar and on a mapping, which the core's oracle compares, and by `yaml.rs`'s `a_tag_is_refused`; a scalar's tag read and a collection's, each planted in both checkers, were caught, the oracle failing with a scalar's read.

### D713
**A combined metric's dimension naming a person is bound without the opt-in.** A read binding a dimension that names a person is refused `personal` without `reads_personal` (ADR-0206 decision 2), and a combined metric's dimensions are its inputs', marked there (`library-api.md` §6). The core's check looked only at the read metric's own marks (`metric.rs`, `page_as`), and `person_dimensions` lists no combined metric, so binding `engineer` on `passes_per_job`, which combines `Job.passes`, read Ana's figure where binding it on `Job.passes` was refused. A probe on the core's metric tests showed both answers. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): a bound dimension of a combined metric names a person where any of its inputs' does, at any depth (`metric.rs`, `Reader::names_a_person`), so the read is refused `personal` without the opt-in, as binding the input is. The gate is the core's alone, as ADR-0220 decision 4 keeps it, so the reference runner changes nothing. A test binds `engineer` on `passes_per_job` with the opt-in and without (`a_reader_reads_a_row_per_group`), and fails with the combined metric's inputs left unread. An automated review of that fix found the gate keyed by the metric's name as the request spelt it, a gap older than the fix: `passes` or `Job . passes` named `Job.passes` and matched none of its marks. The gate now names the metric as it resolved, a bare name under its type, and the same test binds through both spellings, failing with a bare name keyed as written.

### D714
**A refresh of an erased object writes its personal values back.** An erased object's personal values are not written again (`DESIGN.md` §8), and the import skips them in the object's row (`import.rs`, `import_batch`). Its event kept the batch's attributes as sent, so a refresh of an erased employee recorded `"name": "Dana"` in the import event's inputs, which a probe on the core's import test showed; and a refresh's intermediate values of a personal tracked member were written as sent (`intermediate_spans`), where the erasure had redacted its intervals. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): a refresh of an erased object records its personal attributes as null in its event's inputs, as the erasure left its earlier events, and writes a personal member's intermediate values redacted, holding one already where an interval has its entry and its redacted value, so the same batch sent again writes nothing (`import.rs`, `import_batch`, `intermediate_spans`). The erased employee's refresh event now names no `Dana`, and a worker's refresh writes no shift (`a_refresh_writes_an_erased_objects_personal_intervals_redacted`); with either half reverted a test fails.

### D715
**An erasure misses a proposal on another object that holds the erased person's values.** A proposal on another object loses the inputs flowing into the erased object's personal attributes, and is invalidated if pending (`DESIGN.md` §8, ADR-0078, ADR-0087). The core reads proposals by their target alone (`request.rs`, `invalidate_proposals`), as the reference runner does, so a pending proposal on a customer whose call writes an input into the erased contact's email keeps it. Read from the code; no test held the case. Found 2026-12-10 answering D516 (ADR-0299).

**Open**, decided by the author 2026-12-10 as recommended ("go with your recommendations"; ADR-0299 decision 5), reaching such a proposal otherwise costing a read the audit's cost B10 removed. *Decided:* find, from the declarations alone, the transitions whose effect passes an input into a personal attribute of the erased object's type, read only the proposals of those transitions, and for each evaluate its call's target over the proposal's object and inputs, redacting the inputs that reach the erased object and invalidating the proposal if pending. It reaches exactly reading (b) of ADR-0299's B17, and reads no proposal where no declaration can flow so, as in every module today. *The alternatives:* redacting such inputs from every proposal of those transitions whatever its call names, which strips another person's values; or recording the case among `DESIGN.md` §8's known limits, leaving the value held.

**Resolved** 2026-12-11, as the author decided on 2026-12-10 (ADR-0299 decision 5): an erasure finds, from the declarations alone, the proposable transitions whose effect calls a transition of the erased object's type with an argument it holds personal, or that names a personal attribute, and reads only their proposals, by their type and transition; for each, it evaluates each such call's target over the proposal's object and inputs, each loop around it over its array, one not run taken as naming the erased object, and where a target names it the proposal loses the inputs those arguments read, invalidated if pending, one event each, its earlier events' copies redacted too (`request.rs`, `invalidate_proposals`, `reaching_calls`, `targets`), and the reference runner alike (`flowrun.py`). A test files proposals on two customers whose update sets their contact's email, one rejected, erases one contact, and finds that customer's pending proposal invalidated and its rejected one redacted, each keeping its memo and no copy of the address in its history, and the other customer's untouched (`an_erasure_reaches_a_proposal_on_another_object_its_call_names`), the runner's self-test the same; with every target taken as naming the erased object, the other customer's proposal loses its address in both. An automated review then found four places the mechanism reached less than it should, fixed the same day: a proposed creation, which names no object, evaluated with its members read from its inputs, as its guards read them; an input no longer read as its version wrote it taken as naming the erased object (fail closed); an argument reading a loop's item carrying what the loops' arrays read; and the transitions of every version the store holds read, so a proposal filed under an earlier one is reached after a version drops the call (`an_erasure_reaches_a_proposal_its_filing_version_would_have_called`). The tests file a creation about each contact and a loop's list, the runner's self-test alike, and each fails with its fix left out, but the runner's reading of earlier versions, which no runner test holds. A further review found two more, fixed the same day: each earlier version read with the type the erased object was under it, a move's included, and an argument taken as personal where the installed version marks it so, though the filing version did not; the version test adds a contact moved into another type and an email marked personal only by the version dropping the call, each failing with its fix left out, the runner alike untested; and a last review found an attribute renamed since read by its installed name alone, so it is read by the name each version gave it, the version test adding a mail renamed into the email. Two limits of the mechanism decided remain, put to the author (`TODO.md`, *Open questions*): a decided proposal's target is evaluated over its object as it stands, not as it stood when filed or executed; and a call reaching the erased object through another object's call is not followed.

### D716
**A backfill may read no member every object has but `state`, and the core reads `declaration_version` in one as the version under publish.** A backfill reads the object's own attributes, the members of §5 and literals, its `declaration_version` being the object's own before the publish, the version of its latest event (`flow-format.md` §4.16, ADR-0147); a clear's condition reads what a backfill reads. Both checkers allowed only attributes, derived attributes, `state` and `this` (`check/migration.rs`, `check-flows.py`, `BACKFILL_READS`), refusing `id`, `open`, `created_at`, `created_by_kind`, `recorded_from` and `declaration_version`. Past them, the core evaluates a backfill in the publish's simulation (`publish.rs`, `simulating`), a world with no store and no log, whose `version_of` falls back to the library's version, the new one (`world.rs`); the reference runner reads the object's latest event. Found 2026-12-10 answering D516 (ADR-0299), the checkers' half while writing the core's test.

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): both checkers let a backfill and a clear's condition read the members every object has, and a simulation whose backfill or clear reads `declaration_version` is given each object's version as the store held it (`publish.rs`, `held_versions`; `world.rs`, `versions`). A self-test plants a backfill reading each member, and one reading `now`, still refused (`backfill_member_plants`, two checks the oracle compares); a test publishes a backfill and a clear reading the version, and a clear alone (`a_backfill_reads_the_version_an_object_held`). With the core's checker narrowed back the oracle fails, and with either loop's versions left unread the test reads 2 where the object held 1.

### D717
**An expired proposal is read as pending, and its approval offered.** A proposal past its expiry is reported `expired` by the read surface (ADR-0044 decision 5, `DESIGN.md` §9). The core's `get` returns its stored `PENDING` (`reads.rs`, `get`), and `availability` offers `approve` on it as available (`reads.rs`, the proposal's offers), which the approval then refuses as `unavailable` in the state `expired`. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): `get` reports a proposal still pending past its expiry in the state `expired`, and `availability` offers its `approve` as `unavailable` in that state, its `reject` and `withdraw` staying available (`reads.rs`, `expired`). The proposal test now reads both (`a_proposal_is_filed_decided_and_invalidated_by_an_erasure`), and fails with the expiry left unread.

### D718
**The printed `Proposal` declaration lacks `propose`, and prints `invalidate` requestable.** The built-in `Proposal` is printed in the rule set like any type (`DESIGN.md` §9): its creation transition is `propose`, and `invalidate` is taken only by a publish or an erasure. The core's declaration (`model.rs`, the built-in's source) has no `propose` and prints `invalidate` as a plain external transition, though a request of it is refused. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the printed `Proposal` declares `propose`, its creation transition, and its `invalidate`, like `DeclarationChange`'s `supersede`, says in its description that only the engine takes it and that a request of it is refused (`model.rs`). The format has no marking for a transition the engine takes, `only_via` naming declared parents, so a description says it. The printed source drives nothing and is no part of the release's fingerprint. A test reads the three (`a_built_ins_printed_transitions_are_those_its_events_name`).

### D719
**Four standard metrics have no `version` dimension.** `declaration-syntax.md` §6.11's table gives `transition_counts`, `refusals`, `flags_raised` and `refusal_rate` a `version` dimension (ADR-0124). The core's formulas leave it out (`metric.rs`, `standard`), as the reference runner's do, so a default read drops it and `refusal_rate`, a combined metric, cannot be read by version at all. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the four declare `version` in the core and the reference runner, each dimension in the table's order (`metric.rs`, `standard`; `flowrun.py`), the attempt log and its rollup having recorded each row's version all along. A test reads `refusal_rate` by version and the other three's default reads keeping it (`the_attempt_log_holds_each_refusal_flag_and_audit`), and fails with `refusal_rate`'s `version` left out.

### D720
**Both checkers count a dimension's final member as a hop.** A hop is a reference followed, the final attribute read being none, and a dataset row's `.object` or an observation's or label's `.subject` being none either (`declaration-syntax.md` §6.9, ADR-0147). Check 56 counts every member after the binder, less a dataset row's leading `.object` (`check/data.rs`; `check-syntax-doc.py`), so `i.object.units.model.maker`, two hops, is refused as three, and `r.subject.engineer.login`, one, as three. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): both checkers count the references a dimension follows, leaving out the final member, a dataset row's leading `.object` and an observation's or a label's leading `.subject` (`check/data.rs`, `check-syntax-doc.py`). A self-test refuses `r.subject.engineer.name.a.b`, three hops, and passes `r.subject.engineer.name`, one (`hop_plants`, which the oracle compares), and fails with the core's `.subject` counted. Three plants that counted the final member, in the flow checker, the syntax checker and the scenarios' checker, gained a member to stay three hops.

### D721
**An actor's id, and an identity read from a dataset row's object or a label's subject, are left unmarked.** A dimension names an actor where its value is an object of an actor type or that object's `.id`, or an `identity` attribute reached from the row's object, a dataset row's `.object` or an observation's or label's `.subject` (`declaration-syntax.md` §6.9, PRD T7). The core marks an identity only where the row is an object or an observation (`metric.rs`, `person_dimensions`), and never `.id`, as the reference runner does. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the core and the reference runner mark `.id` of an object whose type marks an actor identity, and an identity read past a span's, a transition's or an attempt's `.object` or a label's `.subject` (`metric.rs`, `person_dimensions`, `rebased`; `flowrun.py`). A test marks `o.engineer.id`, `t.object.engineer.login` and `l.subject.engineer.login` and leaves `o.title` (`an_actors_id_and_an_identity_past_a_rows_object_are_marked`), and fails with either new case left out; the runner's change, which marks its printed declaration alone since it gates no read, has no test of its own. A further automated review of that fix found three more ways to name an actor unmarked, all spelt past the cases it read by syntax: through a span's `.value`, through what a member held, as `t.held(engineer).login`, and through a many-valued reference's `.id`. Both now resolve which type a dimension's base reaches, by what it is, and mark it where it reaches an actor type, that type's `.id`, or an `identity` the type declares (`reached_type`); the test marks those four paths too, and fails with the resolver answering nothing. A last review found that change had dropped the first fix's reading of `.id` by the base's kind, which resolves a derived member, so `o.lead.id`, `lead` derived as the engineer, went unmarked; both read `.id` by kind beside the resolver again, one object or many, and the test marks it, failing without. A review of that found the kind read for `.id` alone and a derived set of actors unmarked; both now read the base's type by kind for an `identity` too, and mark a whole value that is a set of actors, and the test marks `o.lead.login` and `o.hands`, failing with either left out.

### D722
**An example calling a function with no stub is not run in the core, where it fails.** A call with no stubbed answer fails the example (`flow-format.md` §11.3, ADR-0136). The core reports it not run (`check/run.rs`, a `NotRun::Unanswered` mapped to `Stop::NotRun`), where the reference runner fails it. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the core's example runner fails such an example, in the reference runner's words, "the evaluator function `<evaluator>.<function>` is called, and the example stubs no answer for it" (`check/run.rs`), so a publish whose example calls one is refused as F11 asks. A self-test removes a stub from the reimbursement examples and expects the example failed in both runners (`unstubbed_plant`, which the oracle compares).

### D723
**A clearable input given null on an erased object's personal attribute is refused.** `not_erased` passes a write of absence, a clear (`DESIGN.md` §8), and an input a transition lists clearable clears its attribute when given null (ADR-0262). The core counts every input present, a clearing null included, as a write (`request.rs`, `not_erased`), so such a clear is refused. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): `not_erased` counts an input as a write only where it is given a value, in the core and the reference runner alike, which counted a clearing null too (`request.rs`, `flowrun.py`). A test clears an erased person's personal nickname with a null and has a value refused (`a_clearing_null_on_an_erased_object_writes_absence_and_passes`), the runner's self-test holds the same, and each fails with the null counted.

### D724
**The reference runner marks an erasure's event an override where no admission was recorded.** An erasure's event is an override where it records an admission (`DESIGN.md` §8), and erasing again records none for an invariant whose admission stands. The core marks the event from the admissions it recorded (`eval.rs`); the reference runner from the erased object's failing invariants (`flowrun.py`), so a second erasure, and an admission on another object, read otherwise. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the reference runner marks a request's first event an override where its erasure records an admission, on whatever object, and only then, as the core reads it (`flowrun.py`). Its self-test reads an erasure admitting on an order as an override and erasing again as none, and fails with the old rule. The full gate then found the runner marking the request's first event in its list, which is not its earliest, since the runner appends a transition's event after those it causes: on the customers example the core counted one override and the runner none. It now marks the event with the lowest position, and the backends agree there again (`test_the_backends_differ_only_where_known`).

### D725
**Check 60 compares erasures only along each `supersede` step.** Any two types of one group that each declare an erasure declare the same inputs, however a chain or a family joins them (check 60, `flow-format.md` §4.19). Both checkers compare a type's erasure with its direct successor's, passing over a pair where either declares none (`check/names.rs`; `check-flows.py`), so a chain through a type with no erasure, or an abstract successor, compares nothing. Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): both checkers join every type a supersession reaches, an abstract successor's family included, into groups, and compare each pair of a group's erasing types that no one step compares already (`check/names.rs`, `check-flows.py`, `supersession_errors`). A self-test refuses a chain A to B to C whose ends' erasures differ, B declaring none, and passes it with them alike (`erasure_chain_plant`, which the oracle compares); the oracle fails with the group pass left out. The family case shares the same joins and has no plant of its own. An automated review of that fix found the pass rebuilt the groups over the whole library once for each erasing type, cubic in the types; both checkers now find the groups once for a check, a base's family indexed and the joins united, and compare each erasing type with its group's first by name (`erasure_groups`), which still finds every group holding two erasures that differ.

### D726
**A `may_admit` of a base's invariant passes the checker and admits nothing.** An admission of `<Type>.<invariant>` covers that type's family, as a migration's `admit` does (`flow-format.md` §4.13). A request's admission matches the failing object's own type alone (`request.rs`; `flowrun.py`), so an assertion declaring `may_admit: [Asset.one_live]` passes the checker and is refused `invariant_violated` on a `Laptop`, which a probe on the flow checker and the reference runner showed. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): a request's admission of `<Type>.<invariant>` covers the invariant on every object whose type is or extends that type, in the core and the reference runner alike (`request.rs`; `flowrun.py`). A self-test runs the probe's example, a ticket reopened beside another admitting its laptop's inherited rule, and expects it to pass in both runners (`family_admission_plant`, which the oracle compares); the oracle fails with the core matching the object's own type alone.

### D727
**Check 44 accepts a scope an effect assigns, which the mint cannot read.** An identifier is minted before its creation's effect, so its scope is a required input of every initial transition or has a default (`flow-format.md` §4.12). Check 44 counts an effect's assignment too (`check/names.rs`), so a module whose effect assigns the scope passes, and its example is not run, "minting … with its scope absent", which a probe on the flow checker and the reference runner showed. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): both checkers judge a scope and a format's placeholders against what every creation writes before the mint, its required inputs and the attributes a default or a counter gives (`check/names.rs`, `check-flows.py`, `mint_writes`). A self-test refuses the probe's module and passes it with the owner a required input (`mint_scope_plants`, which the oracle compares), and the oracle fails with the core counting every attribute written.

### D728
**The reference runner names no `loop` for a loop's or a cascade's over-limit.** `OverLimit.loop` names `the loop over <collection>` or `the cascade on <end>` (`library-api.md` §4); the reference runner sets only its detail for those two (`flowrun.py`). Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the reference runner names `the loop over <collection>` and `the cascade on <end>`, with the bound, as the core does (`flowrun.py`). Its self-test reads both from a loop and a cascade over their limits, and fails with either left out.

### D729
**A metric page orders states of two types, or members of two enumerations, by when it read them.** Such values at one place order by their type's or enumeration's name (`library-api.md` §6). The core's sort ties them and keeps the order their groups were first read (`metric.rs`, `Reader::order`). Read from the code. Found 2026-12-10 answering D516 (ADR-0299).

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): the core and the reference runner rank such a value last by its type's or enumeration's name (`metric.rs`, `Reader::order`, `declared_rank`; `flowrun.py`, `page_order`). A test orders `Job.OPEN` before `User.ACTIVE` whichever comes first (`two_types_states_at_one_place_order_by_the_types_name`); the runner's change has no test of its own, its metric pages being compared as sets.

### D730
**A metric over observations, spans, events, labels or attempts reads a personal value through its row's object unrefused.** A metric reads no personal value, through a reference or a derived attribute either (`flow-format.md` §4.9, ADR-0203 decision 2). Both checkers held a metric to it only where its source is `objects` (`check/names.rs`, `check-flows.py`, `personal_errors`); over any other source, check 56 reads the row's own first member alone. So with a user's name personal, `r.subject.engineer.name` over a job's inspections and `t.object.engineer.name` over its transitions were accepted, and the second read each engineer's name as a dimension. Before D720, the hop count refused the first only because it counted the member read last. Found 2026-12-10 by an automated review of D720's fix.

**Resolved** 2026-12-10, at the author's direction the same day ("Answers + all defects"): both checkers follow every metric's paths from where its row starts, an observation's kind, or the type an observation's or a label's `.subject`, a span's, a transition's or an attempt's `.object`, or a tracked reference's `.value`, reaches, and refuse a personal member past the row's own first member. A self-test refuses both paths and passes `r.subject.engineer` (`personal_reach_plants`, which the oracle compares), and the oracle fails with the core checking objects alone. The full gate found four of the Flow Studio's tests declaring a metric that counts a personal tier's spans by value, which `declaration-syntax.md` §6.9 forbids and the fix now refuses; each reads the spans instead through a later version leaving the tier unmarked, which changes no value. A second automated review found two paths that fix missed: one through what a member held, as `t.held(engineer).name`, which the walk did not follow since its base is a call, and a span's `.value`, whose tracked member was itself left unread for a personal flag. Both checkers now start a path through `<item>.held(<member>)` at that member, and a span's `.value` at its tracked member, so either member's own flag is read too; the self-test refuses both, and the oracle fails with either left out.

### D731
**Check 61 refuses an evaluator's argument the request wrote, and a metric's only where a caller binds it.** Check 61 refuses a metric's argument in a guard that reads a value an outcome applied earlier in the same request writes, in each of its forms, and no evaluator's, which the attempt resolves (ADR-0299 decision 5, `declaration-syntax.md` §6.9). Both checkers count an evaluator's arguments, and find only an input a caller binds from a member its own outcome sets, one `call` or `create` away (`check/data.rs`, `argument_from_written`; `check-syntax-doc.py`, check 61). A member a whole's or a caller's outcome wrote before a cascade reached a metric guard passes them, and only the core's two resolutions of the argument find it, as a request runs, which they report not run. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): both checkers' check 61 reads a metric's arguments alone, an evaluator's being resolved by the attempt (`check-syntax-doc.py`; `check/data.rs`, `argument_from_written`); and the flow checker and the core's checker enforce its other forms (`check-flows.py` and `check/names.rs`, `metric_argument_errors`): an input a call, a creation or a cascade binds from a value an earlier outcome of the request writes, at any depth, and a member of a reference's object that an outcome reaching the guard, at any depth, writes. A member the guard reads otherwise, of its own object, is found as the request runs, which reports it not run. Self-tests plant a metric guard reading an input its creation binds from the caller's member, and an order's close cascading to its lines, whose metric guard reads an input bound from the status the close writes and the order's status itself, each refused, beside the creation's evaluator guard now clean (`syntax_plants`, `metric_argument_plants`, checks the oracle compares); with the core's new check removed the oracle misses both cascade plants, and with an evaluator's argument read again it finds the clean one refused.

### D732
**A correction whose listed attribute an input writes is held to `occurred_within`.** A correction's listed attributes are not values it changes for `occurred_within`, since it relabels their interval and opens none (ADR-0299 decision 5, `declaration-syntax.md` §4.2). The core counts every tracked member an input changes (`request.rs`, the generated guards' `changing`), as the reference runner does (`flowrun.py`), so a backdated correction writing its attribute by an input is refused `occurred_within`, where one writing it by its effect relabels the interval. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-10, at the author's decision the same day (ADR-0299 decision 5): the core and the reference runner leave an attribute the transition lists in `corrects` out of what its inputs change for `occurred_within` (`request.rs`, `flowrun.py`). A test dates a correction before the crew's current interval, by an input and by an effect, and both relabel it where a move so dated is refused (`a_backdated_correction_relabels_whether_an_input_or_its_effect_writes`), and the runner's self-test does the same by an input; with either left out, the correction by an input is refused.

### D733
**A correction back to a legacy interval's value merges with it.** A relabelled interval never merges with a legacy one, which stays as imported (ADR-0299 decision 5, `declaration-syntax.md` §6.4). The core merges a relabelled interval with the one before it wherever their values agree (`request.rs`, `correct_span`), so a correction back to the value a legacy interval holds reopens the legacy interval, still marked legacy, current again. The reference runner keeps no legacy interval. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-10, at the author's decision the same day (ADR-0299 decision 5): a relabelled interval merges with the one before it only where that one is not legacy (`request.rs`, `correct_span`). A test ports a team with its earlier lead, cuts it over and corrects its lead to the earlier one, and the legacy interval stays as imported beside the relabelled current one, both exported as the log walks them (`a_correction_back_to_a_legacy_value_leaves_the_legacy_interval`); with the merge left unguarded it reads one interval.

### D734
**An example's `values` may name `id`.** An example's expected `values` name no `id`, which is opaque, the alias naming the object (ADR-0299 decision 5, ADR-0226, `flow-format.md` §11.4). Both checkers accept it among the members every object has (`check/examples.rs`, `check-flows.py`, `BUILT_IN_MEMBERS`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-10, at the author's decision the same day (ADR-0299 decision 5): both checkers refuse `id` among an example's expected `values`, naming the alias as what names the object. A self-test plants one (`example_rule_plants`, a check the oracle compares); with the core's refusal removed the oracle misses it.

### D735
**A publish newly marking an input personal redacts nothing.** A publish that newly marks an input personal redacts it in already erased objects' past events, as it does an attribute (ADR-0299 decision 5, `publish-and-import.md` §1). The core's install judges attributes alone (`store.rs`, `install`), reaching an input only where it shares a newly personal attribute's name. The reference runner's events record no input's value. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5), with D741 by one change: the core's install redacts, on each object already erased, every input the change newly marks personal, marked so or written into a personal attribute of the object's own, in the object's own events before the publish and in the callers' events that passed it, its `redact` event naming it beside the attributes (`store.rs`, `newly_personal_inputs`). The test of D741 marks a contact's `note` input personal and finds no copy of it left in the contact's event or the account's that passed it; with the newly personal inputs left out, the contact's stays.

### D736
**A mirror may declare a superseding state.** A mirror declares no superseding state, since the import names no successor (ADR-0299 decision 5, `flow-format.md` §4.15). Neither checker refuses one: check 26 judges each transition, and a mirror takes none but its erasure (`check/model.rs`, `check-syntax-doc.py`), and the step 3 mirror rules do not name it (`check/raw.rs`, `check-flows.py`, `family_errors`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-10, at the author's decision the same day (ADR-0299 decision 5): both checkers refuse a mirror's superseding state at step 3, among the mirror rules (`check/raw.rs`, `check-flows.py`, `family_errors`). A self-test plants one on the service desk's `Employee` (a check the oracle compares); with the core's refusal removed the oracle misses it.

### D737
**A cascaded part's refusal gives the part's own verdict, which names no part.** A part a cascade drives that refuses gives `call refused`, naming the cascade as its step, the part as its object and the part's verdict (ADR-0299 decision 5, `DESIGN.md` §5.5). The core returns the part's own verdict, an `unsatisfied` clause qualified by the part's type (`request.rs`, `as_part`), and the reference runner the same, naming the part only in its message (`flowrun.py`, `cascades`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): a part a cascade drives that refuses gives `call refused`, its step `cascade <attribute>.<transition>`, its object the part and its verdict the part's, its clause the part's qualified, in the core and the reference runner alike (`request.rs`, `cascades`; `flowrun.py`, `cascades`); a follower a follow drives still refuses with its own verdict. Both checkers answer an example naming a part's guard with `unsatisfied` as one naming a called guard is answered, `call_refused` (`beyond`). A self-test expects a part's and a guard two cascades down as `call_refused`, run by the runner (`unsatisfied_clause_plants`, checks the oracle compares), and a test reads a slot's cancel refused by its shift's guard as the cascade's (`an_input_a_follow_or_a_cascade_takes_into_a_personal_attribute_is_personal`); with the core's, the checkers' or the runner's change undone, each fails.

### D738
**An effect may bind a name that an earlier binding in scope holds.** A name an effect binds while an earlier binding of it is in scope is refused at step 3 (ADR-0299 decision 5, `flow-format.md` §4.8). Both checkers refuse only a loop's item that a loop around it binds (`check/names.rs`, `check-flows.py`, `binder_errors`). The core and the reference runner take the later binding (`request.rs`, `effects`; `flowrun.py`), so `supersede: n` names the second object, where the checkers' supersession checks read the first. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-10, at the author's decision the same day (ADR-0299 decision 5): both checkers refuse a `create`'s result or a loop's item bound while an earlier binding of the name is in scope, an enclosing loop's item or an earlier step's result, a result binding for the steps after it within the loop that holds it (`binder_errors`). A self-test plants a work item's move creating its successor twice by one name, refused, and two loops one after the other binding one name, not (`binder_more_plants`, checks the oracle compares); with the core's refusal removed the oracle misses the first.

### D739
**An unused `admit` is not reported.** An `admit` no object's violation needs gives the notice `admit_unused:<Type>.<invariant>`, but one the installed version's migration holds unchanged (ADR-0299 decision 5, `declaration-syntax.md` §6.6, `publish-and-import.md` §2). Neither the core's publish nor the reference runner's reports one (`publish.rs`, `flowpublish.py`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): the core's publish and the reference runner's report an `admit` no object's violation needs as the notice `admit_unused:<Type>.<invariant>`, but one the installed version's migration holds unchanged, invariant and reason alike (`publish.rs`, `flowpublish.py`). A test publishes an admit a robot needs, finds the same admit kept unchanged no notice and one with another reason a notice (`an_admit_no_violation_needs_is_a_notice_but_one_kept_unchanged`), and the Flow Studio's publishing tests find both runners alike on a fleet that needs none (`test_an_admit_no_violation_needs_is_a_notice_alike`); with the exception dropped the core's test fails, and with the runner's notice dropped the two differ.

### D740
**A standing admission covers a changed invariant.** A standing admission covers its invariant only while the expression is unchanged, compared parsed, a changed one being a decision again (ADR-0299 decision 5, `publish-and-import.md` §1). The core's publish matches a standing admission by its invariant's name alone (`publish.rs`, the invariant check), as the reference runner does (`flowpublish.py`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): the core's publish and the reference runner's let a standing admission cover its invariant only while the version leaves it unchanged, a declared one compared by its parsed expression and a state's requirement by the attributes it requires; a changed one is discharged, `discharged:<Type>.<invariant>`, and its violation is a decision again, which an admit records anew (`publish.rs` and `flowpublish.py`, `invariant_unchanged`). A test publishes a robot's admitted violation, finds the expression written otherwise still covered and a tighter one a decision again, then admits it anew (`a_standing_admission_covers_only_the_invariant_it_admitted`), and the Flow Studio's publishing tests find both runners alike (`test_a_standing_admission_covers_only_the_invariant_it_admitted_alike`); with the comparison dropped from either, its test fails.

### D741
**A publish's redaction leaves the attribute's values in callers' and caused events.** A publish that newly marks an attribute personal redacts its values that callers' and caused events carry, as an erasure under the new marking would (ADR-0299 decision 5, `publish-and-import.md` §1). The core's install clears it in the erased object's own events alone (`store.rs`, `install`). The reference runner's events record no input's value. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5), with D735 by one change: on each object already erased, the core's install walks the object's own events before the publish as an erasure under the new marking would, redacting the values a caller passed into them and those they passed on to another object's event (`store.rs`, `install`, through the erasure's `caller_taint` and `walk_down`, which now take the world they read and return what they found, `Taint`). A test erases a contact while its email was not personal, then publishes a version marking it personal, and finds no copy left in the account's event that passed it or the channel's event that took it, each object's log folding to its row (`a_publish_redacts_a_newly_personal_value_in_its_callers_events`); with either walk left out, a copy stays. An automated review of the change then found four places it reached less than an erasure would, each fixed the same day: every event of the object walked with every newly personal attribute it might hold, whichever event wrote it; a copy another object's attribute personal there holds cleared, and each other object the walks reach recording a `redact` event naming what it redacted (`DESIGN.md` §8); a list an each took judged by its entries' newly personal fields, the list kept; and a moved object's inputs judged against the type it left. The test reads a second address from the attribute by an event that wrote none, the channel's personal copy cleared, the account's and the channel's `redact` events, and the tag list's field redacted with the list kept; with each of the four left out, it fails. A second review found two more, fixed the same day: an input the transition passes into another object's attribute the change newly marks personal redacted on the object's own event and followed no further, as an erasure redacts one (ADR-0210 decision 4); and a cleared copy that is an external identifier dropped from the lookup index, by the publish and by an erasure alike, where both left it. The test passes such an input on a third call, and finds no lookup of the channel by the address after the publish, nor after an erasure under the new marking; with each left out, it fails. A third review found the second judged by the transition as the new version declares it alone, missing one a version removes or rewires; it is judged as the erasure judges it, the step as the event's own version declared it too, and the test removes the transition that passed the words on, failing with that judgement left out. The reference runner's events record no input's value.

### D742
**The harness checks no part alive under a whole in a terminal state.** The adversarial harness fails a part in no final state under a whole in a terminal state, but a part its type lets survive and one the import wrote so while its type was a mirror, until a request writes the whole or the part (`adversarial-harness.md` §1 row 4, ADR-0147, ADR-0299 decision 5), and its text says it checks every failure condition of §1. Its run checks no such pair (`objectflow-harness/src/lib.rs`, `Run::check`). Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): the harness's run checks row 4 on every object it reads, a whole in a final state holding a part in none, but a part of an end surviving every final state or the transition that ended the whole, which no cascade of the end names, and one the import wrote so while no request has written the whole or the part since, the end read as the engine reads it (`objectflow-harness/src/lib.rs`, `stranded`). A test ports an order the legacy system closed with a line open, cuts both over, and finds row 4 passing until a request writes the line and failing after, and an order closed by a request passing, its cascade having shut its line (`tests/row4.rs`); with the import's exemption dropped the first fails, and with a request's write unread the second. The harness's own runs pass with it.

### D743
**The reference runner fixes `.completes` when an event is recorded.** `.completes` reads each state's category under the installed version, a state it no longer declares counting as open (ADR-0299 decision 5, `declaration-syntax.md` §6.9). The core reads it so on every read (`eval.rs`, `transition_row`). The reference runner stores it on the event as the version recording it had it (`flowrun.py`, `record`), so a publish recategorising a state changes the core's throughput and not the runner's. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5.

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5): the reference runner reads a transition row's `.completes` on each read, from a state open under the installed version into one that is not, a state the version no longer declares counting as open, as the core does (`flowrun.py`, `transition_row`). Its self-test finishes a job into a closed state and reads the move as completing, then, with the state made live, as not; with the stored value read instead it still completes.

### D744
**The reference runner's refresh records no value its event's `.held` reads.** On a transition row, `.held(<member>)` is the value before the transition's own writes (`declaration-syntax.md` §6.9, ADR-0146), so a refresh's row reads what the object held before the refresh, as the core reads it (`eval.rs`, `transition_row`). The reference runner records an import's event with an empty `held` (`flowrun.py`, `refresh_object`), so its refresh rows read every member absent. Read from the code. Found 2026-12-10 deciding ADR-0299 decision 5 (D14).

**Resolved** 2026-12-11, at the author's decision of 2026-12-10 (ADR-0299 decision 5, D14): the reference runner records on a refresh's event the tracked values its object held before it (`flowrun.py`, `refresh_object`), a port's event, of an object that did not exist, holding none. Its self-test ports an employee and refreshes it out of its state, and reads the refresh's event holding the state it left; with the empty record restored it reads none.

### D745
**An erasure reading an earlier version's call misses a name a move and a rename changed, and one its callee writes into an attribute renamed since.** D715's reach reads each earlier version's calls with the type the erased object was under it, and the installed version's personal attributes by the names that version gave them (ADR-0299 decision 5, `DESIGN.md` §8). It takes each name back through the renames of the type the object was under that version alone, so a type moved in one version and its attribute renamed in another maps the name wrong; and it judges a call's argument by the name the callee takes it under, not by the attribute the callee's effect writes it into, so an argument written into an attribute renamed since is missed (`request.rs`, `invalidate_proposals`, `reaching_calls`; `flowrun.py`, `reaching_calls`). Found 2026-12-11 by an automated review of D715's fix; read from the code, no test holding it yet.

**Resolved** 2026-12-11, at the author's direction the same day, with D746: the erased object's personal attributes are named as each version named them through its renames and the moves the object took, each read by the type it was then, and an argument the callee's effect writes into one of them is read as personal (`request.rs`, `name_then`, `written_into`; `flowrun.py`). Tests rename an attribute before its type moves and after, in the move itself, and one the callee assigns an input into (`an_erasure_reaches_a_proposal_its_filing_version_would_have_called`); each fails with its part left out.

### D746
**Erasing one person empties another person's proposals, and invalidates the pending ones.** ADR-0299 decision 5 has a proposal's call target decide whether an erasure reaches it, and rejected stripping another person's values. The build on `main` from `c60bf13a` to `d39c5a00`, which no release holds, read every version's calls for every proposal and took a target it could not read as naming the erased object, and an input any version no longer declared made every target unreadable. So once a version renamed the reference a call goes through, erasing any contact emptied every customer's proposals of that transition of what the call reads and invalidated the pending ones, and dropping an unrelated input did so to those decided before; the values cannot be brought back. Reproduced 2026-12-11 by a test of two customers, asked whether to cut 0.35.0.

**Resolved** 2026-12-11, at the author's direction the same day (ADR-0300): a proposal is read by the versions from the one it was filed under to the one that decided it, each call's target a step at a time by the names its version gave, one dropped or retyped since as the log last held it, and one that cannot be read naming the erased object only where the proposal's object or inputs do (`request.rs`, `reached_inputs`, `Then`; `flowrun.py`, `reached_inputs`). Tests hold two customers' alike proposals, each referred by the other's contact, over a reference renamed, reused, dropped, retyped, derived through, reached through another object or moved, a call retargeted, looped or computed, filed or decided before and after, and find one's emptied and the other's as it was (`an_erasure_leaves_another_persons_proposals_as_they_are`); the Flow Studio's tests find both engines alike over thirteen of them. Each rule left out fails a case.

### D747
**A publish redacting what it newly marks personal misses a value an earlier version, or the move it makes, renamed.** `publish-and-import.md` §1 has a publish clear, in the events of every object already erased, an attribute it newly marks personal. The core (`store.rs`, `install`) looked for a value under an older name only where the publish itself renamed it, so one an earlier version renamed stayed in the log under its first name; a move that gave the attribute by another name left it in the row too; and a moved object's events were read by the type it moved to, which missed a caller's copy. The runner missed the second. 0.34.0 holds all three. Found 2026-12-11 reading D741's path for what it takes of another person, of which it takes nothing (`a_redaction_leaves_another_persons_values_on_a_shared_object`), and reproduced by tests.

**Resolved** 2026-12-11: each newly personal attribute is judged by the one the publish's rename or move gives it from, and looked for in each event by the name that event's version gave it, the object read as the type it was (`store.rs`; `flowpublish.py`). What a move copies, keeping its source by its own name, is cleared alone. Held by `a_moved_erased_object_has_what_its_target_newly_marks_personal_redacted`, `a_publish_redacts_a_value_an_earlier_version_renamed`, `a_publish_redacts_a_moved_objects_value_in_its_callers_events` and `a_redaction_leaves_what_a_move_copied_a_value_from`, and through both engines by the Flow Studio's `test_a_publish_moving_an_erased_object_redacts_what_its_target_marks_alike`.

### D748
**An erasure misses a proposal whose call looped over a set a later version dropped, and follows a reference cleared before one dropped it.** ADR-0300 decision 2 reads a dropped attribute as the log last held it. A set of references computed from its opposite end is in no event of its own, so it read as empty, and the erased person's value stayed in the proposal. A reference an event cleared before a version dropped it read as what it held before, so the value of a person it no longer names was taken. Both were in D746's fix, which no release holds. The first was found by the automated review of that commit, 2026-12-11, and the second looking into it; both reproduced by tests.

**Resolved** 2026-12-11: such a set is read from the erased object's own end, which stores it, and a path read on through it counts as one that cannot be read; an end the proposal's object computes counts among what it names; and a cleared value is none (`request.rs`, `Then::end`, `held_last`; `flowrun.py`, `member_then`). Held by the loops dropped, read through and cleared among the cases of `an_erasure_leaves_another_persons_proposals_as_they_are`, seven of them through both engines.

### D749
**An erasure and an export read a moved object's old events by names it never had.** ADR-0146 decision 2 finds a value an older event holds by the name that event's version gave its attribute. `World::named_under` took the name back through each version's renames for one type throughout, the one the object was of when the event was written. So for an object since moved it missed a rename of the type it moved to, and what a move gives an attribute from. Where the attribute was marked personal only after, the event's own version not marking it, erasing the person left the value in the log, and an export gave it. The runner's `named_under` was alike. 0.34.0 holds it. D745 was the same fault in the one reach then read, and its fix left the other callers. Found 2026-12-11 by a test of D747's, and reproduced over a nick moved then renamed, renamed by its move, and both: seven of twelve cases kept the erased person's value.

**Resolved** 2026-12-11: one reading names an object's attribute as any version named it, from its type now and its moves, and the erasure, its walks, the publish and the export each use it (`world.rs`, `named_between`; `model.rs`, `renamed_by_move`; `flowrun.py`, `name_then`). Held by `an_erasure_reaches_a_value_renamed_and_moved_since`, which erases before the publishes and after, exports the log, and finds another person's value kept.

### D750
**An erasure leaves a copy another object holds where a migration since carried it to another name.** `storage-schema.md` §9 step 12 erases what flowed from an erased object into other objects' personal attributes. The core's `walk_down` (`request.rs`) redacted the event that wrote the copy, and cleared the attribute where the write index named that event. A version that renames the attribute and migrates the object otherwise too writes the copy again, in the migration's event, which kept it. A move that gives the attribute by another name does so, and leaves the write index under the old name, so the row kept it too; and a publish that marked the value and moved the object at once cleared the copy by the name it had before. 0.34.0 holds all three. Found 2026-12-11 by D749's test of a moved channel, and reproduced.

**Resolved** 2026-12-11: the walk redacts the same value in each later migration's event that named the attribute otherwise, and clears the row where no request has written the attribute since and it holds that value; the publish clears a copy by the name it gives it, and leaves it out of the event it records (`request.rs`, `walk_down`; `store.rs`, `install`; `flowrun.py`, `carried`). Held by `an_erasures_walk_reads_a_moved_objects_events_by_their_names`, over a person and a holder moved, renamed and unmarked, erased before and after, each with another person's copy and an attribute of the same text kept; `an_erasure_leaves_a_value_a_migration_gave_since`; and through both engines by the Flow Studio's `test_an_erasure_takes_a_copy_a_moved_object_holds_alike`.

### D751
**The reference runner's publish leaves the copies other objects hold of what it newly marks personal.** D741 has a publish redact, on objects already erased, what an erasure under the new marking would reach. The runner's publish (`flowpublish.py`) cleared the erased object's own attributes alone, so a copy another object held stayed, and that object recorded no `redact` event, where the core clears it and records one; nor did an input newly personal make the erased object record one. Its erasure followed only what the installed version marks personal, where the core follows what any version the object's events were written under did (`flowrun.py`, `walk_down_from`). Found 2026-12-11 by the Flow Studio's both-engines test of D750, and reproduced.

**Resolved** 2026-12-11: the runner's publish walks each erased object's events as its erasure does, from what it newly marks (`flowrun.py`, `flowed_from`; `flowpublish.py`), and its erasure follows each value personal under a version of its events. Held by the same Flow Studio test, each case erased before the publish and after.

### D752
**An example cannot name a follower no clause selects where a call takes the transition followed.** A live follower no clause of a follow selects refuses with `<Type>.<reference>_followed` (ADR-0295 decision 2), and where a call takes the transition followed, the request is refused `call_refused` with that clause. Both checkers refused an example naming it so, as "not a condition, invariant or generated guard of a type" (`check-flows.py`; `check/examples.rs`). 0.34.0 holds it. Found 2026-12-11 by a plant written for ADR-0301, and reproduced.

**Resolved** 2026-12-11: both checkers take the clause as the generated one it is. Held by a plant the reference runner runs and the core's oracle compares (`follow_where_plants`).

### D753
**An erasure leaves a person's value in the index of who held what.** `storage-schema.md` §9 step 9 clears the interval rows of an erased object's personal tracked attributes, and step 12 clears a copy on another object. Of a copy, the core cleared only the row the object's current value stood in (`request.rs`, `walk_down`). So a copy written over since, or whose attribute a version renamed, moved, dropped or retyped, kept the value in its row. Of the erased object's own, a row a move left under an earlier name kept it too. A metric over the rows gave the value once a version no longer marked the attribute personal. The runner was alike. 0.34.0 holds it. Found 2026-12-11 reviewing D750's fix, and reproduced in both engines.

**Resolved** 2026-12-11: each event that wrote the value clears the rows it opened, under every name they have stood under, and a copy's only where the row still holds the value, since a correction may have replaced it (`request.rs`, `Kept`; `world.rs`, `names_since`; `flowrun.py`, `blank_intervals`). Held by `an_erasure_reaches_the_intervals_of_a_copy_another_object_holds`, `an_erasure_clears_intervals_personal_under_the_version_they_were_written_under`, and through both engines by the Flow Studio's `test_an_erasure_takes_a_tier_a_desk_once_held_alike`.

### D754
**An erasure misses a copy whose attribute a version dropped or retyped, and judges one a move renamed by a stale index.** A version that drops an attribute, or changes its type, keeps its column or side table (`storage-schema.md` §10). An erasure cleared those of the erased object, and none of a copy another object held. Where the erased object's own type dropped the attribute, the erasure no longer followed its value, so the copy, the event that wrote it and its external identifier stayed. A dropped value type's field columns stayed too. And where a move gave an attribute a name another had, the walk read the write-index entry the name had before the move. 0.34.0 holds all of it. Found 2026-12-11 with D753, and reproduced.

**Resolved** 2026-12-11: the walk follows what was personal under each version of the erased object's events, dropped since or not (`world.rs`, `personal_of`), and clears a copy's kept column or table where no other write filled it (`ends_of`; `store.rs`, `redact_kept`). An index entry from before a move that renamed the attribute is not read. Held by `an_erasure_leaves_no_copy_a_version_kept`, `an_erasure_leaves_a_kept_column_another_write_filled`, `an_erasure_leaves_a_column_set_aside_before_the_copy` and `an_erasure_clears_a_dropped_values_fields_and_a_dropped_references_intervals`.

### D755
**An erasure empties a set another object holds, or leaves the person's element in it.** An event that adds a person's value to a personal set on another object was read as writing the whole set. Where no event had written the set since, erasing the person emptied it, and removed every other person's element from the row and from that event. Where another had, the person's element stayed. The runner was alike. 0.34.0 holds both, and the first loses data. Found 2026-12-11 with D753, and reproduced in both engines.

**Resolved** 2026-12-11: an erasure takes out of the set the elements the person's event gave it, until a later event leaves one out or gives the set whole, and leaves every other (`request.rs`, `elements_down`; `flowrun.py`, `elements_left`). It takes them out of each event that recorded the set and out of a kept table alike. Held by `an_erasure_takes_its_own_elements_out_of_another_objects_set`, `an_erasure_takes_elements_of_any_type_out_of_a_kept_set`, and through both engines by the Flow Studio's `test_an_erasure_takes_its_own_elements_out_of_a_set_alike`.

### D756
**A list a loop writes from is not read as personal.** An input written to a personal attribute is personal without the marking (`declaration-syntax.md` check 10, ADR-0078). Both engines and both checkers read only the inputs the written expression names. A loop's step names its item, so a list input a loop adds to a personal set, one element at a time, was not personal. An erasure left it in the person's events, an export gave it, and a copy a call made from it was not followed. Check 10 accepted a loop that writes a personal set's elements to an attribute that is not personal. 0.34.0 holds it. Found 2026-12-11 by a probe of D755's fix, and reproduced.

**Resolved** 2026-12-11: an expression that reads a loop's item reads the loop's array, at any depth (`request.rs`, `writes_from`; `check/names.rs` and `check-flows.py`, `sources_of`; `flowrun.py`, `writes_from`). Held by six plants of check 10, `an_erasure_reaches_a_list_a_loop_writes_from`, and through both engines by the Flow Studio's `test_an_erasure_takes_what_a_loop_gave_a_set_alike`.

### D757
**An erasure leaves the copy a correction on another object replaced.** A correction's event records the value it replaced (`declaration-syntax.md` §6.4). Where that value was a copy of an erased person's, the erasure redacted the event that wrote the copy and left the correction's record of it. 0.34.0 holds it. Found 2026-12-11 by a test of D753's, and reproduced.

**Resolved** 2026-12-11: the erasure redacts the value a later correction records as replaced, or its own elements of a set's, and leaves what the correction wrote (`request.rs`, `walk_down`, `elements_down`). Held by the corrected cases of D753's test and D755's.

### D758
**A publish moving a type whose set an earlier version dropped or retyped fails.** A version that drops a set, or changes its type, keeps its side table, whose rows name the object's row. A move deletes the object's row from its old type's table and its rows from the set tables that type has (`storage-schema.md` §10), and left the kept tables' rows naming none. The publish then failed its check that every row's reference names one, and nothing was written. 0.34.0 holds it. Found 2026-12-11 by a probe of D754's fix, and reproduced.

**Resolved** 2026-12-11: a move deletes the kept tables' rows too, as it deletes the row's own kept columns (`store.rs`). Held by `a_move_takes_the_rows_of_a_set_a_version_dropped`.

### D759
**An erasure is refused for a rule that reads what it erased other than by name.** An erasure admits each invariant it leaves violated, since refusing it is not available (`DESIGN.md` §8). The core admitted only a rule naming an erased attribute of the object itself, or of an object one reference away. A rule reading the value through a derived attribute, `this`, a set's members, a query of the type, two references, or a copy on another object or that copy's interval was not admitted, so the erasure was refused `invariant_violated`. The runner was alike. 0.34.0 holds it. Found 2026-12-11 by a probe of D753's fix, and reproduced in both engines.

**Resolved** 2026-12-11: a rule is admitted where it holds with what the erasure took put back, whatever it reads (D765). Held by `an_erasure_admits_each_rule_it_breaks_however_it_reads_what_was_erased`, and through both engines by the Flow Studio's `test_an_erasure_admits_each_rule_it_breaks_alike`.

### D760
**A publish completing an erasure leaves a rule its redaction breaks unadmitted.** A publish newly marking an attribute personal redacts it on objects already erased, as the erasure would have, admitting what it breaks (`publish-and-import.md` §1 step 5). The core admitted only rules of the erased object that named the attribute. A rule reading it otherwise, as D759 lists, or a rule of another object whose copy the publish cleared, stayed broken and unadmitted, so that object's next write was refused for a violation it did not cause. The runner was alike. 0.34.0 holds it of the object's own rules; the copies on other objects are this release's (D741). Found 2026-12-11 with D759, and reproduced in both engines.

**Resolved** 2026-12-11: once every redaction is done, the publish admits each rule that fails on any object and is not admitted already, at that object's `redact` event, or at the first one where it has none (`store.rs`, `install`; `flowpublish.py`). Held by `a_publish_admits_each_rule_its_redaction_breaks`, and through both engines by the Flow Studio's `test_an_erasure_admits_each_rule_it_breaks_alike`.

### D761
**An attribute added under a name an earlier version dropped takes the old values back.** A dropped attribute hides, its column kept for history (`storage-schema.md` §10). A version adding an attribute of that name is a new attribute, every object's value starting absent (ADR-0147). The core gave each object the old column's value instead, unjudged by the publish's checks, so a rule it broke went unreported. An old text read as an integer where the new attribute's type differed, PostgreSQL refused the publish, a rename into the name was refused, and the old intervals and write index were read as the new attribute's. The runner was alike. 0.34.0 holds it. Found 2026-12-11 by publishing a rule over what a version adds and comparing the dry run with the installed store.

**Resolved** 2026-12-11: before the mappings, the publish sets the old attribute aside as a type change does: its column, its set's table and its intervals renamed to `<name>__v<n>` of the last version that declared it, and its write index cleared (`publish.rs`, `added_again`; `store.rs`, `set_aside_dropped`; `world.rs`, `ends_of`; `flowpublish.py`). An erasure still finds what was set aside. A store an earlier release published so keeps the old values in the new attribute, as that publish left them. Held by `an_attribute_of_a_dropped_ones_name_starts_absent`, the added-again cases of `an_erasure_leaves_no_copy_a_version_kept`, `an_erasure_takes_its_element_out_of_a_set_added_again`, and through both engines by the Flow Studio's `test_what_a_version_adds_again_starts_absent_alike`.

### D762
**A publish judges a set or a counter it adds as absent.** A set is never absent, and a counter is never absent and zero (`flow-format.md` §4.3). Every row holds a set or a counter a version adds, or gives another type, empty or zero. The publish judged it absent, so a rule it broke went unreported. An approval writing such an object, by a backfill or a move, failed with an internal error, as did importing a type with a counter, and the runner read them as absent. Both checkers took a new counter for a required attribute needing a backfill. 0.34.0 holds it. Found 2026-12-11 with D761, and reproduced in both engines.

**Resolved** 2026-12-11: a set or counter no value fills is empty or zero, in the publish's simulation, at a creation and at an import (`world.rs`, `never_absent`; `publish.rs`; `import.rs`; `flowrun.py`, `never_absent`). A backfill filling one rewrites nothing, and both checkers ask no backfill for a counter. Held by `a_set_or_a_counter_a_version_adds_is_empty_or_zero`, and through both engines by the Flow Studio's `test_a_set_or_a_counter_a_version_adds_is_empty_or_zero_alike` and `test_an_imported_set_or_counter_is_empty_or_zero_alike`.

### D763
**A member tracked again opens no interval.** A member a publish makes tracked opens its current interval for every object (`DESIGN.md` §7). Where an earlier version stopped tracking it, both engines opened one only for an object with no interval of the member at all. The runner opened none for an object moved out of a type tracking the attribute and into one a later version gave it. The core opened none where the attribute's other end was made single and then a set again. Either way a metric over the intervals missed the object's current value. 0.34.0 holds it. Found 2026-12-11 deciding a finding of D761's, and reproduced.

**Resolved** 2026-12-11: a tracked member with no open interval opens one at the publish (`store.rs`, `install`; `flowpublish.py`). Held by `a_member_tracked_again_opens_its_interval`, and through both engines by the Flow Studio's `test_a_member_tracked_again_opens_its_interval_alike`.

### D764
**The core does not time the stored end of a one-to-one relationship.** Each singular reference an object stores is tracked (`DESIGN.md` §7), and of two single ends the one marked `stored` stores the value (`flow-format.md` §4.3). The core's model keeps no `stored` marking, so it tracks neither end (`model.rs`, `Library::tracked`). The runner tracks the stored end (`flowrun.py`, `tracked_members`). Both checkers accept a metric over its intervals, which the core answers `not run`. 0.34.0 holds it. Found 2026-12-11 by a probe of D763, and reproduced in both engines.

**Open**, waiting on the author. Tracking the end is a small change to the model. A store already holding such objects has no interval of the end, and the next publish would open one for each. Until then a metric over the end would count those objects as never holding it, where it now answers `not run`. *The choice:* fix it in a later release, with or without an upgrade step that opens the intervals; or fix it in 0.35.0, its intervals opened by the next publish.

### D765
**An erasure admits a rule its own effect breaks.** An erasure admits each invariant it leaves violated (`DESIGN.md` §8), and refuses one the request's other writes break (F2). The core admitted a failing rule that named an erased attribute or a reference to the erased object, whatever broke it, and the runner's code did alike. An erasure whose effect gives its group the label "gone" was taken against the group's rule `label != "gone" and (owner is null or owner.name is null or owner.name is not null)`, and the rule admitted. 0.34.0 holds it: its published binary took that erasure. D759's fix widened it to a rule reading what was erased through any path. Found 2026-12-11 by an automated security review of D759's fix. Reproduced on the published 0.34.0, and in both engines at D759's fix.

**Resolved** 2026-12-11: each engine records what its erasures take, a value, a set's elements or an interval's value. It judges each failing rule again with that put back where nothing has written it since, every other write of the request standing. A rule failing there is refused (`request.rs`, `failing_unredacted`; `flowrun.py`, `failing_unredacted`). Held by `an_erasure_puts_back_only_what_it_took` and `an_erasure_admits_each_rule_it_breaks_however_it_reads_what_was_erased`, and through both engines by the Flow Studio's `test_an_erasure_puts_back_only_what_it_took_alike` and `test_an_erasure_admits_no_rule_its_own_effect_breaks_alike`.

### D766
**A metric's filter refuses every function call.** A metric's filter reads its rows through the metric's item, and one naming anything else is refused `malformed_filter` (`wire.md`, *Filters and order*, D569). Both engines read a call's function as a name the filter names, so `date(t.occurred_at)`, `month(t.occurred_at)` and `date(now)` are each refused "a metric's filter reads its rows through the metric's item, t, and this one names something else" (`metric.rs`, `reads_only_its_rows`; `flowrun.py`, `reads_only_its_rows`). A query's filter takes the same calls: `date(created_at) >= date(now) - 30 days` answers. 0.35.1 holds it. Found 2026-12-14 reproducing issue #141, on the published service and in the runner's code.

**Resolved** 2026-12-14: each engine reads a call's arguments and not its function's name, and the reference runner refuses a filter a row cannot answer `malformed_filter`, as the core does (ADR-0196 decision 7), where it answered `501`. Held by `metric.rs`'s `a_metric_filter_calls_a_function`, which fails without the fix, and by the Flow Studio's `test_a_standard_metric_is_read_over_a_window_alike` through both backends.

### D767
**The checkers check no guard's reference to a standard metric.** Check 19 refuses a guard reading a metric no module declares, and check 56 one binding a dimension the metric lacks or reading it `over last` where it declares no `window on`. Both checkers find a guard's metric by a name of one word, so `<Type>.<metric>` and `<Type>.<metric>.<reference>` are never checked (`data.rs`, `METRIC_REF`; `check-syntax-doc.py`). `metric(Ticket.nosuch)`, `metric(Ticket.refusals, nosuch := 1)` and `metric(Ticket.work_in_progress, over last 30 days)` each pass both checkers and a sandbox's load, and every request of the transition is then answered `not run`, a 501. So is `metric(Ticket.refusals, over last 30 days)`, since no standard metric declared `window on`. 0.35.1 holds it. Found 2026-12-14 reproducing issue #141, on the published service and both checkers.

**Resolved** 2026-12-14: both checkers resolve `<Type>.<name>` and `<Type>.<name>.<reference>` as the engines do, a standard metric of a concrete type or an assignment one over an assignee reference, and check its dimensions and its window (ADR-0303 decision 4). Held by four plants of the flow checker's self-test, which the core's checker is held to.

### D768
**0.35.0's upgrade step says its built-ins are unchanged, though four standard metrics changed.** D719 gave `transition_counts`, `refusals`, `flags_raised` and `refusal_rate` a `version` dimension in 0.35.0. That release's step in the registry reads "nothing in the store's own tables or its built-ins" (`release.rs`, `RELEASES`), and its `CHANGELOG.md` entry says no built-in changed. The test holding the registry's last fingerprint to the core's did not fail, since the fingerprint digested each standard metric's name and not its definition (`store.rs`, `release_fingerprint`). So a release could change a standard metric with no step saying so, as 0.36.0's windows (ADR-0303 decision 4) would have. Found 2026-12-15 preparing 0.36.0's step, reading `storage-schema.md` §12 step 3 beside the registry.

**Resolved** 2026-12-15 by ADR-0305, at the author's direction the same day ("go with your recommendation"): the fingerprint digests each standard and assignment metric's definition beside its name, and 0.35.0's step names D719's change. The registry test fails with one assignment metric's filter changed, the fingerprint moving from the registry's. `CHANGELOG.md`'s 0.35.0 entry carries a one-line correction.
