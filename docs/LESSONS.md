# Lessons

Operational lessons from working on this project. See [`adr/`](adr/) for design decisions and [`../TODO.md`](../TODO.md) for open work.

### Design detail outran the stated goal
- **Now a rule:** `CLAUDE.md`, *Design*: `docs/PRD.md` is the baseline, and each design choice names the requirement or use case it serves, marked Said, Carried or Inferred.

### A boundary frozen on an atypical first consumer costs one deferral per later case

- **Pattern:** The expression language was fixed at "no arithmetic" (ADR-0021) because the first consumer serialises every unit and needed none. The next three case studies each needed arithmetic for a different reason, and each was deferred to the next before ADR-0032 admitted it.
- **Correction:** When the first consumer is known to be atypical along a dimension — here, unit-tracked rather than quantity-tracked — mark any boundary that rests on that dimension provisional, and decide it at the first structurally different case rather than after the third.
- **Context:** Design iteration against case studies; applies to any language or scope boundary set from one consumer's evidence.

### A consequence derived from the author's decision is not the author's decision

- **Pattern:** ADR-0018 records the author's decision that the store assigns object identity. Its consequences, written in the same session, added "ObjectFlow offers no sequence primitive" — an inference, not something the author said — and the ticket case study withdrew it a few hours later (ADR-0029).
- **Correction:** In an ADR, keep the author's decision and the reviewer's derived consequences visibly separate, and mark derived consequences as provisional so a later withdrawal reads as a correction of the inference rather than a reversal of the author.
- **Context:** ADR writing when the decision is the author's and the consequences are drafted by an assistant.
- **Recurrence, 2026-09-23:** in a requirements document built to prevent exactly this. The first PRD labelled each requirement Said, Carried or Inferred, and four Said rows still carried an inference: a one-interface rule read out of "regardless of human or AI agents", a metric list read out of "metrics to evaluate the flows", a measure of "easily", and a porting clause nobody said. A fifth took the author's word "exceptions" in one sense when the author's own domain uses the other. The label was right at the level of the row and wrong inside it. Split a row until each part has one source, and check a word the author used against how the author's own documents use it before choosing its meaning.

### Scoping a fix to one syntactic form leaves the same defect everywhere else

- **Pattern:** Twice in one repair, a fix was applied to fenced declaration blocks and declared complete. The first time, five case studies were "re-expressed in the new grammar" and their mapping tables, guard tables, prose and "what held without change" sections kept the superseded notation and the superseded rules. The second time, a null-test fix corrected four lines in fenced blocks and left nine in tables and prose plus four in the ADRs, while its own ADR claimed a mechanical sweep had found no other violation.
- **Correction:** When a change invalidates a form of words, grep for the words across every file and every context, not for the construct in the shape you happen to be editing. A claim that a sweep was exhaustive must state what it swept; "every declaration block" is not "every occurrence".
- **Context:** Repairing a design record; applies to any rename or semantic change across prose and code alike.
- **Recurred 2026-11-26**, in a checker. D705 stopped the `gone` notice for a type another module declares under its own name, and left the same notice for a type another module moves under a new name, though the check already held every module's moves a few lines above (D707, issue #117). When a fix exempts one form of a construct from a check, list every form that makes the same case true, here every way a type can stay in the version, and test each.

### The sections most likely to go stale are the ones that summarise

- **Pattern:** After fifteen ADRs changed the model, the parts that still asserted the old model were the specification's structured summaries — its model block and glossary — and the case studies' "what held without change" and "still open" sections. The prose bodies had absorbed the repair. Two studies asserted that nothing changed while their own text three lines above described what had.
- **Correction:** After a substantial change, revisit the summarising artefacts first: glossaries, model blocks, status lines, "what held", "still open", and index tables. They are what a reader skims, they are written to be stable, and nothing in a diff points at them.
- **Context:** This project; applies to any document with a summary that is maintained separately from its body.

### An absolute claim in a design document is a defect waiting to be found

- **Pattern:** Three absolutes were written and two were false. "No state change bypassed the guards" was contradicted by the import path in the same document. "ObjectFlow never touches the bytes" was contradicted by erasure. "The log is never pruned" survived only because erasure was carefully described as a rewrite rather than a prune.
- **Correction:** When a property has an exception, state the exception in the same sentence as the property. A guarantee with its exception named is weaker and true; without it the document is wrong and the exception is undesigned, which is how the assertion path came to exist for months with no declaration, no gate and no audit.
- **Context:** Design records making guarantees; the stronger the claim, the more it needs its carve-out written next to it.


### A specification's examples must be run against its own rules, mechanically
- **Now a check:** `scripts/check-syntax-doc.py` validates `declaration-syntax.md` against its own rules, in `scripts/check-all`'s checks lane, which `CLAUDE.md` *Gates* requires before a design commit.

### A term the checks depend on but the grammar never defines

- **Pattern:** Check 17 of the declaration syntax rejected "a write whose target is not an attribute or **stored relationship end** of `this`". Nothing in sections 1 through 9 said which end of a relationship was the stored one. Every example declared both ends symmetrically, so the term the check rested on had no definition anywhere in the document, and nine iterations of review — including two that read the check list closely — did not notice, because each half reads correctly on its own.
- **Correction:** Extract the nouns a rules section uses and grep for each one's definition in the body. A term that appears only in the rules is either undefined or defined by the rule, and the second is almost always wrong: a check should test a property the language defines, not introduce it.
- **Recurrence, same day:** the fix above was applied to `stored`, the one term that had been found, and not to the class. The next review found eleven more of exactly the same shape, including one term used by a check and defined nowhere in the repository at all. Fixing the instance and not the class cost a full review round and thirty-four defects.
- **Context:** Any document with a normative body and a separate list of validations — a language spec, a lint ruleset, an API contract with a conformance suite. It generalises: when a defect is found by a mechanism, ask what else that mechanism would find, and run it, before declaring the defect closed.

### A rule and its check are two halves that drift apart
- **Now a check:** check 52 (`scripts/check-syntax-doc.py`, ADR-0062) fails a normative sentence in `declaration-syntax.md` that cites no check. It checks that a citation is there, not that it is right (ADR-0063).

### The newest mechanism is the least-checked thing in the document

- **Pattern:** Two instruments were added to stop a recurring defect — a rule that every normative statement cite the check enforcing it, and a swap test replacing a whitelist of invariant shapes. Both were right and both were wrong in their first version. The swap test, read literally, rejected the two shapes it claimed to accept. The citation rule used a proximity window that gave a live false pass, its detector recognised seven phrasings and missed seventeen statements in the very document that introduced it, and its stated claim to have caught the four defects motivating it turned out, when a reviewer ran it against them, to be one of four. Every one of those was found by a reviewer going straight at the newest thing.
- **Correction:** When a mechanism is added to prevent a class of error, test it against the instances it was built for and report the count, before claiming anything about it. Run it over the document that introduces it: if that document does not satisfy its own new rule, the rule is not yet real. Expect the repair for a defect class to contain a fresh instance of that class, because the repair is written under the same conditions that produced the original.
- **Context:** Any self-checking artefact — a spec with a conformance suite, a lint rule added after a bug, a test that asserts a policy. Related to "a rule and its check are two halves that drift apart".

### A renamed fragment needs a sweep with a saved command, not a grep at the time
- **Now a check:** a renamed name or notation gets its retired spelling added to `RETIRED` in `scripts/check-corpus.py`, which sweeps the record on every gate; a grep run once clears only the file edited.

### A scripted edit keyed on a common pattern must assert where it matched

- **Pattern:** A script inserted a recommendation under each of thirteen numbered questions by matching `^<n>\. ` with a multiline regex. Four numbers matched an earlier list first: two design goals at the top of the document and, worse, the five-step name-resolution order that a publish check depends on. The document still parsed, every line was still valid, both checkers reported clean, and the corruption survived four commits until a reviewer reading the file noticed it. The `edit()` helper used everywhere else in this repository asserts the match count is exactly one; the script that did the damage did not.
- **Correction:** Assert where a scripted edit matched, or scope the search to the section first. A helper that refuses an ambiguous match is the cheap version and it already existed. Do not expect a post-hoc check to save you here: an inserted indented paragraph between two list items is structurally identical to a legitimate continuation, so nothing mechanical can tell them apart. What is checkable is *where a distinctive block is allowed to be*, which is what `scripts/check-corpus.py` now verifies for these.
- **Context:** Any scripted edit to prose. Related to "a renamed fragment needs a sweep with a saved command not a grep at the time"; both are about a change whose blast radius was wider than the place it was aimed at.
- **Also, after `cargo fmt` (2026-10-05, 2026-10-06, 2026-10-14):** a target the formatter reflowed matches nothing, so a bare `str.replace` leaves a mutation unapplied, an expectation unchanged or a test asserting nothing. Assert each target's count (`assert s.count(old) == 1`), inside helper loops too, and re-read the region after formatting. Trust a new test once a mutant of what it holds has made it fail.
- **Also, in list documents (2026-10-06, 2026-10-18):** replace whole lines, from an entry's start to its line end. An insertion anchored on a phrase mid-line split an author's decision in `TODO.md`, and the gate passed, since no check reads a TODO line's sense. After a scripted edit to prose, read every changed line of `git diff` whole.

### Two documents describing one design need an owner per rule, written down
- **Now a rule:** ADR-0148 decision 1: every rule has one normative home, other documents cite it and add no condition, and `scripts/check-corpus.py` resolves the citations. A behaviour promised outside its home cites the field or rule there; where none exists, decide it or withdraw the sentence (D300).

### A verified list that names the DDL and not the behaviour

- **Pattern:** The storage schema stated what it verified — every SQLite DDL statement, a cascade round trip, a refused state value — and its one claim about runtime behaviour, that a sequence could be allocated on a second connection while the request's transaction was open, was reasoned from a mental model of SQLite and was false: SQLite has one writer per file, so the second connection blocks on the first as soon as the first has written. A ten-line two-connection probe found it (D187). The DDL executed cleanly because the DDL was never the claim.
- **Correction:** When a document lists what it verified, list what it did not, in the same paragraph. Any claim about locking, isolation, ordering under concurrency, or what a second connection can do gets a probe with two connections before it is written down as a decision, and the probe is kept beside the schema checker so the claim stays tested.
- **Recurrence, same day:** the same document decided against deferred constraints because "SQLite cannot defer to commit". It can — `DEFERRABLE INITIALLY DEFERRED` is honoured, and the same checker now runs it — and the decision built on the false premise could not have written a required reference at all (D191). Two claims about one database in one document, both reasoned, both wrong the same way.
- **Recurrence, 2026-09-23:** two more, this time in the concurrency story rather than the schema, and each in several documents at once. ADR-0039 and four documents after it said a row lock makes a contended row queue at serialisable isolation; on PostgreSQL 16.8 the waiter queues and is then aborted (D203). Three documents said SQLite "serialises writers already"; it serialises writes, and a deferred transaction that reads and then writes fails when another commits in between (D204). The correction above said to probe claims about locking and isolation before writing them down, and was applied to new claims only; the claims already in the record were never swept for it. When a lesson like this one is written, list the existing claims it covers and probe those too.
- **Context:** Storage and concurrency design; applies to any document whose "verified" paragraph could be read as covering claims it did not test.

### A new field on a record is checked against every path that reads the record

- **Pattern:** ADR-0088 added a read set to every event so that each decision could be re-evaluated (PRD L2), and checked it against erasure: it holds identities, not values, so erasure needs nothing from it. It was never checked against visibility. `history`, `pull` and `export` return an event under the visibility of the event's own object, so a reader who may see a delivery learned the ids of every object its guards read, including ones they may not see, which is what ADR-0030 refuses. The same day, a metric guard's value was specified to go "on the event" in the ADR and was carried into neither the schema nor the API. Both were found only when the traceability map asked, requirement by requirement, whether T5 and L2 were actually met (D216, D217).
- **Correction:** When a field is added to something the store records and returns, list every read path that returns it — each operation, each subscription, the export — and check the field against each cross-cutting rule in turn: visibility, erasure, personal-data taint. Then follow the field through to the schema column and the API shape in the same change, not in a later one. A requirement-by-requirement map against the PRD is what caught it, and it caught it because it forces the question for every requirement, including the ones nobody was working on.
- **Context:** Any design that records provenance or evidence alongside data: audit fields, read sets, cached values, as-of times.

### A fixture proves a check can fire, not that it catches the mistake

- **Pattern:** Checks 54 to 61 were each proven by a fixture, which is this repository's rule. A fixture is written by the same hand as the check, in the shape the check expects, so it shows that the check can fire and nothing more. A check whose pattern matched the fixture's spelling and missed the document's own would still have passed.
- **Correction:** After the fixture, mutate the specification's own examples one way per check — remove a mandatory clause, make a part singular, use an unlisted unit — and confirm that each mutation is caught by the check that claims it, and by nothing else. Keep the mutations in the checker so they run on every pass: `scripts/check-syntax-doc.py` applies fourteen of them to the specification since iteration 19, and a copy with check 59 disabled reports the one mutation it stopped catching.
- **Context:** Any checker validated by self-test fixtures, and any test suite whose tests were written alongside the code they test.
- **Recurrence, 2026-09-24:** writing the worked example's cases into a checked module, a new declaration checked clean; probing it with planted mistakes then showed that the checker ignored `use`, never resolved a state literal, and read only the first line of a wrapped guard, so a misspelt state and a wrong metric binding both passed (D374 to D376). A clean result on new declarations is evidence only after a planted mistake in them is caught.
- **Recurrence, 2026-09-29:** the reference runner's metric self-test passed "a dimension bound to an absent value is unknown", and mutating the rule to read the absent group instead still passed it: the job with no engineer had no inspections, and later none inside the window, so both readings gave unknown. Each rule of `flowrun.py`'s metrics is now mutated once (half-up rounding, an exclusive window, the absent group, the upper middle, attributes read as they are now, the filter ignored, two places for an average, the working store read) and each mutation fails the self-test. A check of a value is evidence only when its fixture gives a different value under the rival reading.

### Evidence cited in the record must be reproducible from the record

- **Pattern:** A latency probe for PRD C5 was run early in the session from a scratch file, and its numbers were carried forward in conversation as "evidence gathered". By the time the traceability map needed to cite it, the numbers existed in no committed document and the script in no committed path, so the claim could not be checked by anyone else.
- **Correction:** A measurement becomes evidence when the command that produced it is committed and the document citing it names the command, the conditions and the limits. Until then it is a note, and should be called one.
- **Context:** Any measurement taken during design: latency, rates, volumes, probes of database behaviour.

### A checker that verifies citations is not a verification of coverage

- **Pattern:** The traceability map reached "every requirement covered" with its checker passing: every requirement present, every cited section and decision existing. An independent reviewer then read each cited passage against each clause of the requirement it claimed, and tried to write the PRD's use cases in the grammar, and found twelve defects (D218 to D229): an observation's personal fields that could not be erased, a correction that could hide another job's results, a metric reading objects its reader could not see, a refusal that did not record what it was decided on, and more. Every one was in a row marked covered, and several were in constructs spelled the same hour.
- **Correction:** Treat a mechanical coverage check as a structure check. Before claiming coverage, have someone who did not write the design read the cited text against the full wording of each requirement — every clause, not the gist — and try to write each use case in the grammar, since a use case written out fails where a requirement read in summary passes. Then tighten the checker with whatever part of the reviewer's reasoning is mechanical: here, that a covered row must cite a document that owns an implementation.
- **Context:** Any requirements traceability, coverage matrix or compliance checklist whose checker can only see that a reference exists.
- **Recurrence, the same session:** a repair was itself checked against only the finding it answered. The second draft of ADR-0096 met C2 by withholding any metric group a reader could not wholly see, and the third review pass found it broke M2 — a reader seeing 99 of 100 objects got no standard metric at all — and leaked the dimension values of the groups it withheld. The correction is the same one, applied one level down: a repair to one requirement is checked against every requirement that touches the same mechanism (here C2, M2, T5 and UC-11), before it is written, not after.
- **Recurrence, the same day, and what finally found the rest:** after the single reviewer's three passes converged, five fresh reviewers, each given one slice — two groups of requirements, trust and the first consumer, the decision record, and the documents' agreement with each other — found twenty-five more defects (D236 to D260), most of them in things the earlier passes had marked sound. The most productive instruction was the same as before: *write the use case in the grammar and the API*; standard metrics that were only phrases, a rate that needed two datasets, an assignee that could never be removed, and a publish that wrote live rows without events all surfaced that way. One reviewer's repeated passes converge on its own blind spots; independent readers with distinct slices do not share them.

### Moving a transition behind `only via` strips the markings a request supplies

- **Pattern:** Writing the unit's journey from production, `receive` became `only via Shipment.receive_unit`, because production reaches it only through the shipment. Check 58 correctly forbids `backdatable` on an `only via` transition, so the marking the specification's unit carried was dropped, and nothing moved it to the parent. The module passed every check and broke UC-6: a receipt recorded the morning after would end the unit's time in `PROCUREMENT` when it was recorded (D282). The review against the PRD found it, not the checker.
- **Correction:** When a transition moves behind `only via`, move every request-level marking it carried — `backdatable`, `proposable` — to the transitions that are now requested, and re-read each use case that cites the transition before calling the restructure done. A checker validates the declaration's form; only the use cases say what the declaration was for.
- **Context:** Declaration modelling in this repository, and any refactor that routes a public operation through a new entry point: the entry point inherits the callers' obligations, not only their calls.

### A clause that says what does not count never gets a fixture

- **Pattern:** Check 15 says an `act` "does not count as outgoing" and an `assert` target "does not count as reached". The checker counted both, so a live state with only an action passed (D283). Every positive clause of the check had a fixture; the two negative ones had none, because a fixture is written to make a check fire, and these clauses exist to make it fire more often than a naive implementation would. It was found only when an exemption was being added to the same check and its code had to be read line by line against its text.
- **Correction:** For every "does not count", "is not", "except" in a check's text, add a fixture in which that exclusion is the only thing standing between the declaration and a finding. Whenever a check's clause is edited, read the implementation's sets against every sentence of the row, not only the one being changed.
- **Context:** Any checker or linter whose rules carry exclusions. Related to "a fixture proves a check can fire, not that it catches the mistake": the gap there was spelling, and here it is the negative space of the rule.

### Reading a claim's cited lines confirms the citation, not the claim

- **Pattern:** An audit agent reported that production shows its audit trail only to administrators, citing the permission that gates the `/audit-logs` routes. The lines said what the agent said, so the gap was recorded as "verified" and a rule was designed to close it: withhold who acted from every reader without `AUDIT_VIEW`. Production shows each record's activity, with usernames, to anyone who may view the record; the permission gates only the cross-record trail. The rule was stricter than the system it claimed to reproduce, and it broke the assignment metrics for ordinary readers (D285). An independent verification found it by reading the other endpoints.
- **Correction:** To verify a claim about what a system does, look for the counter-example, not the cited line: search for every other path that reads the same data before recording what "only" or "every" means. A cited line proves the citation exists; the claim needs the negative search.
- **Context:** Any audit or review that turns a sub-agent's or a reader's finding into a design decision, and above all a finding phrased with "only", "never" or "every".
- **Also (2026-10-14):** a reviewer's statement about what the project promises is a claim to check against the ADRs before it changes a guide; a review's claim that ADR-0180 promised no `/metrics` names contradicted ADR-0183.

### Before narrowing or widening a semantic rule, find what relied on the old one

- **Pattern:** To match one production rule — a slot with no role never blocks completion — ADR-0103's first draft made an element whose filter is unknown drop out of every aggregate. D20 had been closed on 2026-09-08 by making a guard over an erased value fail closed, and the change reopened it inside guards: `none(a in approvals where a.approver == actor.id)` would pass for an erased approver (D284). The production rule never needed it; a presence test expresses it.
- **Correction:** Before changing what an expression means, search the register and the decisions for every resolution that cites the rule being changed, and restate the change so that each still holds. Prefer expressing the new case in the existing language, and change the semantics only where that cannot be done.
- **Context:** Expression semantics, type rules and any shared definition in this repository, where a resolution is often a property of the semantics rather than a line anyone can point to.

### A shell heredoc that is not quoted executes the backticks in the prose it carries

- **Pattern:** A Python script passed through an unquoted `<<EOF` heredoc inserted a provenance line containing `` `4109939` ``. Bash ran it as a command, printed "command not found", and the line was written with the commit missing. Markdown uses backticks everywhere, so any prose inserted this way is at risk.
- **Correction:** Always quote the heredoc delimiter (`<<'EOF'`) when the script carries document text, and pass values in through the environment or a file rather than by interpolation. After a scripted insert, grep for one distinctive fragment of what was meant to be written.
- **Context:** Scripted edits to the markdown of this repository.

### An example written to illustrate a decision must name something the record declares

- **Pattern:** Writing ADR-0105, an example named "a lease's `overrun`" as a time-driven transition, and a `DESIGN.md` edit gave `maintain` a report of pending deletions to return. Neither exists in the record: the first consumer's lease has a derived `overdue`, and `maintain` returns a count. Both were caught before commit, by re-reading the edit against the module and the API.
- **Correction:** Before an example names a transition, a field or a return value, find its declaration. An example that illustrates with an invented name is an unsourced claim, and a later reader will take it as a design fact.
- **Context:** Decision records and design prose in this repository, where examples are read as statements of what exists.

### A worked example is judged by what it reveals about the design, not by how faithfully it models the domain
- **Now a rule:** `CLAUDE.md`, *Design*: judge a worked example or case study by the mechanism or requirement it stresses, not by its fidelity to a production rule.

### A rename follows the convention the old name followed

- **Pattern:** Renaming the project to ObjectFlow (ADR-0107), the GitHub repository was renamed to `objectflow`. The old repository, `object_keeper`, was the snake_case form of the old name, and the author had to correct the new one to `object_flow`.
- **Correction:** Before renaming anything, read how the old name was formed in each place it appears — repository, directory, package, file names — and form the new one the same way. A second rename of something outward-facing costs a redirect and a correction in the record.
- **Context:** Renames of a project, a module or a package, and any outward-facing identifier.


### A requirement's reading is checked against the language before it says what a mechanism enables

- **Pattern:** The first-consumer check said that conditions against observed norms would give L5, rules that read metrics, "its first real use". The language forbids a metric anywhere but a `require` clause (check 56), so a condition cannot read one; the claim held only until ADR-0113 was written, and was retracted in the document and its answer table.
- **Correction:** Before a finding says which requirement or mechanism a need exercises, find the rule in `declaration-syntax.md` that would carry it, and its check. Where the language forbids the direct route, say what the route is instead (here, a norm held as data, which is L4).
- **Context:** ObjectFlow design documents: findings, checks against a case study, and traceability notes.

### An inferred clause that narrows the author's own words is a question, not a requirement

- **Pattern:** The author asked on 2026-09-25 to "leave the auth & authz for upper layers to decide". PRD revision 8 moved authentication and role mapping upstream but kept "what a capability permits" in the engine, marked Inferred, from other requirements. The same day that clause produced ADR-0112's metric audiences, and a walkthrough then showed the author a role mapping they judged untrackable; ADR-0114 superseded ADR-0112 within hours and reversed the clause.
- **Correction:** Where the design infers a clause that keeps back part of what the author asked for, put it to the author as a question with its consequence, before writing it into a requirement and building on it. Marking it Inferred records the doubt but does not resolve it.
- **Context:** ObjectFlow's PRD and every decision that narrows or widens the author's stated boundary.


### A quote is checked against the page's raw text, not a fetcher's summary
- **Now a rule:** `docs/research/README.md`, *Findings per source*: each figure and quotation is checked against the page's raw text, fetched with `curl` and its markup stripped, never against a summarising tool's output.

### A sentence that cites a check is proven by a probe before it is committed

- **Pattern:** Twice on 2026-09-26 a specification sentence named the step and check that enforce a rule without a probe having shown it. In construct 4, `flow-format.md` §4.10 said a machine's conditions naming an unrequired attribute were refused at step 3, and a probe found no step refused them. In construct 13, §4.19 said step 4 refuses a cycle among supersession targets, and the internal checker's check 26 has no such clause; that one was committed and then corrected in place. On 2026-10-23 an ADR's retraction cited a test as holding the corrected behaviour, and the test sent no such case; its Consequences listed a planted defect as caught that had not been run. Both were run before the commit, the test extended for the first.
- **Correction:** For every "(step N, code)" a new or edited sentence carries, and every test or planted defect a record cites as holding a claim, run a mutation that breaks the rule and see that code fire, or read the implementing code; where neither shows it, say the rule is unchecked instead of citing a check.
- **Context:** `flow-format.md` and any document that says which check, test or planted defect enforces a rule, an ADR's Consequences and retractions among them.
- **Recurrence, the other way (2026-11-06):** a `TODO.md` follow-up recorded that the names check misses a subtype's `<attribute>_unique` for an inherited attribute, read from `check/names.rs`, whose loop compares the suffix with the type's `attributes`. The `doc` it reads already holds each type with its bases merged in (`check/view.rs` `inherit`), and a probe found both checkers refusing it. A claim that a check does not fire is proven by a probe as one that it fires is: load the case and read the findings before recording the gap.
- **Also (2026-10-01, `a405582` and `4398230`):** two commits claimed a check "proven by a plant" that did not exist, and when it was written it failed. Write the plant in the same edit as the check, both ways (refused, and a near miss accepted), and plant each kind a kind function leaves untold.
- **Also (2026-10-15, 2026-10-16):** record "no longer reachable", "settled" or "moot" only with a probe's result on both backends. A run's outcome goes into a record only from its output; a record drafted mid-run leaves a marked gap (D693).

### Prose inside an inline YAML mapping is quoted
- **Now a check:** `flow-format.md` §2 rule 4 requires the quotes, and both checkers report the rest of a value cut at a comma (`scripts/check-flows.py`, the core's `check/schema.rs`).

### A claim that a document says something is found in it before it is written, and its absence is shown by a search that cannot hide it

- **Pattern:** On 2026-09-27 ADR-0124's draft said "every standard combined metric groups by five dimensions", and `refusal_rate` is the only standard combined metric; a search caught it before the commit. The same hour, `metric-scenarios.md` §33 said `User.leave` has no guard "as the journey's own prose says", and `grep … | cut -c1-300` over `unit-journey.md` showed no such prose, so the claim was judged invented and rewritten, committed, and reported to the author as a caught mistake. The prose was there: the sentence sits past character 300 of a paragraph written on one line, as every paragraph here is. The retraction was the error, and was undone on 2026-09-28.
- **Correction:** For every "as X says", "X declares" or "every Y", search X or the list of Y before writing the sentence, and narrow a generalisation to the cases it was checked against. Before concluding that a document does *not* say something, search with a command that cannot hide a match: `grep -o '<phrase>'` or `grep -c`, never output cut to a width, since one-line paragraphs put most text past any cut.
- **Context:** Findings sections, ADRs and register entries, which readers take as sourced, and any search in this repository's Markdown.
- **Recurred** 2026-09-28: ADR-0134's draft decided a reused key's remedy as though none existed, and ADR-0105 §6 had decided it; a reader of the decision records caught it before the commit. A claim that something is undecided is a claim about every decision record, and is searched for across `docs/adr/` first.
- **Recurred** 2026-10-09: a design paragraph's draft said the publish report had carried three fields "since 2026-10-08", from memory; `git log -S` over `publish-and-import.md` dated them 2026-09-25, 2026-10-08 and 2026-10-09, and the clause was dropped before the commit. When something entered the record is read from `git log -S`, never recalled.
- **Recurred twice 2026-10-19, for code.** ADR-0219 said a change was "to both backends", from memory, where the reference runner keeps no such guard; and a `TODO.md` entry said the Flow Studio's server refused a query's `params` and that its core backend "would forward it", read off its key list alone, where the server forwards unchecked and the runner serves no query. Each was written as a finding and caught a step later, before anything was built on it. A claim about how another component behaves is checked against it, its path read end to end or a request sent, before it is written; one that cannot be is written as a hypothesis with what it rests on.
- **Also, section numbers (2026-09-27):** find the heading a cited line sits under with a command, `awk 'NR<=N && /^#+ /{h=$0} NR==N{print h}' file`, before writing the `§`. Hold a rejected alternative's reasons to a decision's standard. A release named in prose is one in `Cargo.toml` or `CHANGELOG.md` (2026-10-14).

### A changed rule is searched for by its old wording across the record, not only edited where the decision names it

- **Pattern:** On 2026-09-28 ADR-0133 widened check 60 from "a type taking part in supersession" to "every type with a personal attribute". Its consequences named the check tables, and those were edited, but `declaration-syntax.md` §6.4 still called an erasure optional, and `flow-format.md` §4.19 and `DESIGN.md` §8 still scoped the rule to supersession. The coherence review found it the same day (D462), two readers independently.
- **Correction:** When a decision changes a rule, search the whole record for the old rule's distinctive words (here "supersession" beside "erase") before committing, and fix or mark every hit. A decision's list of consequences is where the author of the decision thought the rule lived, not where it lives.
- **Context:** Any ADR that changes a rule stated in more than one document, especially `DESIGN.md`, the syntax, the format and their check tables.
- **Recurred** 2026-10-22, for a review's list: the review briefs named the stale lines to correct, and searching their old wording across `docs/` found six more, two of them glossary rows. A list of places to correct is where its reviewer looked, and is searched past like a decision's consequences.
- **Also:** search a check's status by its number too (`grep -n "^| <n> |" docs/design/*.md`), `core-checker.md` §2 first (2026-10-08). A change that ends a stated limitation searches the limitation's wording and its negations (`not yet`, `does not page`), the README and the guides first (ADR-0179, 2026-10-11). A renamed code, flag or message is searched in every guide, not only its reference page (D675, 2026-10-14).

### A whole-record review is split so that every document has a reader, and the split is checked against the file list

- **Pattern:** On 2026-09-28 the coherence review was planned with a slice for the decision records from ADR-0078 on, and the briefs as sent gave that slice's reader the case studies instead. No reader had the records, and a sweep after the fixes found twelve of ADR-0081 to ADR-0113 mentioning capabilities or visibility without ADR-0114.
- **Correction:** Before launching the readers, list every file the review covers and tick each off against the briefs; a document no brief names is a gap in the review, not a document found clean.
- **Context:** Reviews delegated in slices, in this repository and elsewhere.

### An exit status is captured before anything else runs

- **Pattern:** On 2026-09-28 a loop ran every check as `python3 $s > out; echo "$(basename $s) exit=$?"`. The command substitution runs `basename` before `$?` expands, so every script reported `exit=0`, and a corpus check with two findings read as passing. It was caught only because a reader ran the check on its own.
- **Correction:** Capture the status on the next statement, `python3 $s > out; rc=$?`, and read each output's last lines as well as its status.
- **Context:** Shell loops over the check scripts, and any loop that reports a status.
- **Recurrence, 2026-09-29:** the scenarios and corpus checks ran in the background, and the command that printed their statuses also ran `git commit`, so the commit (`c98dfd4`) was made before `scenarios rc=1` and `corpus rc=1` were read. The new notice had changed the notices a quoted publish report lists. A status is read, and a failure handled, before the step that depends on it runs, never chained after it in one command.
- **Recurred 2026-11-04, in 0.13.0's release gate:** the PostgreSQL upgrade check ran as `(python … | grep -v NOTICE) > log; echo exit $?`, so the stage printed `exit 0` for a check that had raised, its log ending in a traceback. A pipe's status is its last command's, here the filter's. Set `set -o pipefail` in a script that pipes a check through a filter, or read `${PIPESTATUS[0]}`, and read the log's last lines whatever the status says.
- **Recurred** 2026-10-05 (`7ba2fcf`), 2026-10-09 and 2026-10-10 in ad-hoc loops (`echo "$(basename $c) rc=$?"`), and on 2026-10-10 in the gates script itself, where every design check read `rc=0` for nine commits (`9aa9eed` to `fb935d2`). Run the design checks as `scripts/check-all --lane checks`, never as a loop written from memory.
- **Also (2026-09-26):** a page's build and its publication, sent as one parallel batch, published the previous build's file when the build failed. Anything that consumes a build's output waits for the build's result.

### A release gate's scripts kept only in a scratch directory are lost with it
- **Now a rule:** the release gate's scripts live in `scripts/release/`, and `CLAUDE.md` *Gates* requires `scripts/release/gate` on the release commit, never a scratch copy.

### A check that claims to read a language parses it

- **Pattern:** Until 2026-09-28 both checkers read expressions with regular expressions: enough to find the names an expression uses, and nothing more. `issues.yaml` wrote a set in brackets, which the grammar does not have, and passed both; the parser written for the contradiction checker refused it on its first run (D478).
- **Correction:** Where a check's claim depends on what an expression means, or on its being well formed, parse it with the grammar the specification states, and prove the parser both ways: on every expression the record holds, and on malformed ones it must refuse.
- **Context:** The flow and syntax checkers, and any tool that reads the expression language.

### A sentinel compared by identity survives copying only if it says so

- **Pattern:** On 2026-09-29 the reference runner marked absence with one object, `ABSENT`, tested with `is`, and worked on a deep copy of the store for each request. While absence was never stored the copy did not matter; once spans and events held it, `copy.deepcopy` made new instances, `x is ABSENT` became false on every copied row, and a subtraction reached the absent value. The self-test found it on its first run.
- **Correction:** A sentinel compared by identity defines `__copy__` and `__deepcopy__` to return itself (and `__reduce__` for pickling), and a test asserts `copy.deepcopy([S])[0] is S`.
- **Context:** Python tools here that copy state holding a sentinel: `scripts/flowrun.py`, and any runner or harness after it.


### A new check's output is read whole, since a notice may say a check did not run

- **Pattern:** Writing the inventory's examples, the flow checker's output was filtered to its fatal findings. The example of a duplicate serial, which named its invariant's remedy, had become `notrun`, a notice, since the runner could not yet infer the remedy of a uniqueness failing on another object. The filter hid it, so the remedy looked verified, and a planted wrong remedy was refused by nothing.
- **Correction:** When a check is new, read its notices as well as its findings: a notice saying something was not run means that nothing was verified. Where a notice would mean a check stopped proving what it proves, make it fatal in that run. The flow checker's corpus run now fails on an example it does not run (ADR-0140).
- **Context:** Any checker that reports "not run", "skipped" or "not checked" as a notice; the flow checker's `notrun` and `coverage` notices.

### Resolving a defect from the reference alone contradicted a worked scenario
- **Pattern:** On 2026-09-30, resolving D487 (whose attempt-log row a flag raised by a called transition is), I generalised the answer to every row, a refusal's included, from `DESIGN.md` and the flow format, without reading `metric-scenarios.md`, whose §12 had already determined the opposite for a refused call. A cold reader found the contradiction hours later.
- **Correction:** Before resolving a defect about what the engine records or counts, grep the worked scenarios (`metric-scenarios.md`, the examples files) for the construct: a scenario marked "determined" is a decision already taken, and a resolution must agree with it or say why it overturns it.
- **Context:** ObjectFlow design documents; any rule about attempts, events, intervals or metric rows.

### A self-test's case can pass or fail through a rule it was not written for
- **Pattern:** On 2026-10-04, writing self-tests for ADR-0147's runner rules, three cases tested something other than their name. A request dated three days back was refused by the interval check, since the order's own state began later, so removing the bound left the test passing. A planted object that collided with the new one came first in id order and named its own `code_unique`, so the invariant-order case failed whatever the order was. A proposal step lacked the operator's alias, so it was refused as `actor_known` before reaching the rule. Each was found only by reverting the rule and seeing which test failed, or failed to.
- **Correction:** Build a self-test's case so that only the rule under test can decide it: keep other objects out of its way (no planted object that itself breaks an invariant step 7 checks across the store), date it so that no other check refuses it, and give every alias a step uses. Then revert the rule on a copy and confirm that this test, and not another, fails.
- **Context:** `scripts/flowrun.py` self-tests and the flow checker's plants; any test of one rule in an engine that checks many in sequence.

### A test of the logic under a page passed while the page did not work
- **Pattern:** The Flow Studio's example player passed every example in its test, which drives it directly, and the page built on it refused the second step of the first example run in a browser. "Run to the end" looped inside one event handler and read React state from the render it started in, so every pass took the first step again; no test exercised the component, only the player beneath it.
- **Correction:** A test of the logic a page calls is not a test of the page. Before calling a page done, use it: open it in a browser, the cached Playwright Chromium driven over the DevTools protocol where no Chrome is installed, and take the steps a user would. Inside an async loop in a handler, keep progress in a ref, never in render state.
- **Context:** React, TypeScript; the Flow Studio's front end, 2026-10-04.

### A differential test covers only what its corpus contains
- **Pattern:** The Rust core's parser was held to Python's over all 280 expressions of the design, and a parser made right-associative for `-` still passed: no expression in the design chains `-`, `/`, `or` or `and`, so associativity was never compared. Only reverting a rule on a copy showed it.
- **Correction:** Beside the real corpus, give a differential test a hand-written set that reaches each construct the grammar defines, the rules a corpus happens not to use among them: chains of each left-associative operator, nesting, every literal, and inputs that must fail. Then break one rule at a time and see the test fail.
- **Context:** Any oracle comparison over a corpus; the core's `tests/parse_like_python.rs`, 2026-10-04.
- **Also (2026-10-17, D696):** the core and the runner agreed by sharing a defect on a shape no corpus flow held. Check that the corpus exercises each construct, decided and refused, before taking the backends' agreement as evidence, and run a design document's canonical example of a construct on both.

### "None fails" cannot see a regression when "not run" is allowed
- **Pattern:** The Rust core's first slice was judged by the replay of every example, none allowed to fail and any allowed to be not run. A core with its state check broken still passed. The one example the check decided carried on past the state and reached an effect the slice does not run, so it turned from passed to not run, which the criterion allowed.
- **Correction:** Where an outcome may honestly be "not run", hold what passes with a ratchet: record each example that passes, and fail when one stops passing. Then break a rule on a copy and see the comparison fail.
- **Context:** Differential testing of a partial implementation against an oracle; the core's replay, `apps/flow-studio/server/tests/core_passing.txt`, 2026-10-04.
- **Also (2026-10-08, D543):** a comparison that counts "not run" on both sides as agreement passed new `publish` examples neither side ran. A new case's pass proves nothing until it is shown to run, here by breaking the feature and seeing the comparison fail.

### A lenient oracle hides its callers' breaches of the wire
- **Pattern:** The Flow Studio's two players sent a decimal from an example's YAML as a JSON number, where ADR-0150's wire carries it as a string. The Python reference runner accepted the number, and every example that sends one passed against it. The Rust core decodes the wire strictly and refused the input as `invalid_input`, which made the replay look like a fault in the core.
- **Correction:** When a second implementation of a contract refuses what the first accepted, check the caller against the contract before either implementation. Decode the wire strictly in the reference too, or test the callers against the contract directly, so a breach shows where it is made.
- **Context:** Any wire with more than one server behind it; the studio's `tests/replay.py` and `web/src/session/player.ts`, found 2026-10-05.

### Search the deferred questions before recording a gap as new
- **Pattern:** Building the core's import, I listed four gaps in the interface as new register entries. Three of them, two channels for an import's admissions, a class's identity and an owned type in a batch, were already the third cold reading's open questions C31 to C33, which ADR-0148 deferred to whoever built the import. Entered again, each question would have had two records and two answers.
- **Pattern (recurred 2026-10-06):** Building read sets, I put three questions to the author as open, the third being how `export` pages a row that changes after it is written. ADR-0100 §6 had decided it on 2026-09-23 and `library-api.md` §6 stated it, one line from where I added ADR-0158's restatement; the author approved the restatement, which also keyed attempts by an event position a refused request never writes, and decision 3 was withdrawn the same day.
- **Correction:** Before recording a gap, search the register's open entries and the questions they defer (D516's list, the cold readings' sections) for it. A gap already recorded is answered where it is, in the rule's home citing the record; only a gap no record holds becomes a new entry. Before putting a question to the author, grep `library-api.md`, `DESIGN.md` and `docs/adr/` for the operation's name and read every hit; a question the record answers is not the author's. Grep case-insensitively and for the concept's other names too (`-i`, and the class a reference would be: `EvidenceRef`, not only `evidence`).
- **Pattern (recurred again 2026-10-06):** ADR-0159 claimed no document gave a cited reference's form; `library-api.md` §5 had defined `EvidenceRef` since 2026-09-23. A case-sensitive `grep evidence` missed the class, and the ADR wrote a diagnostics reference with a field `EvidenceRef` lacks; it was corrected to the earlier record the same day.
- **Pattern (recurred a third time 2026-10-06):** Of three questions put to the author, one was answered by `DESIGN.md` §7 and §8 and another's premise, that no document gave the rows' shape, was false (`declaration-syntax.md` §6.9). I had read `storage-schema.md` §9 for the erasure and not `DESIGN.md` §8's fuller text, and searched library-api for a class where the shape lived in a table of the syntax; the author approved "my recommendations" on questions I had not recommended on.
- **Correction (2026-10-06):** For each question, read the whole section of `DESIGN.md` that owns the feature, not grep hits alone, and grep every design document for the concept's nouns; and never put a question to the author without a recommendation, so an approval approves something stated.
- **Pattern (recurred a fourth time 2026-10-17):** E24's recommendation, that a dry run apply its exclusions to a fixed point and report what they uncover in one round, was written from the review's account and decided by the author as ADR-0211 decision 4; `import.rs` had done exactly that, its loop applying the file's exclusions "until nothing more is", which a probe confirmed. The review's three rounds came from an undecided class, which says nothing of what excluding it would uncover, a different gap.
- **Correction (2026-10-17):** A recommendation on what the engine should do starts from what it does: read the code that does it, or probe it, before writing the recommendation, not the review's account of its symptom. A review reports a cost; which step causes it is to be found.
- **Context:** ObjectFlow's defect register, cold readings and ADRs; ADR-0154, 2026-10-05; ADR-0158, ADR-0159 and ADR-0160, 2026-10-06; ADR-0211, 2026-10-17.

### Validate the names a derived value is computed over
- **Pattern:** The core's `draft` took a source as a map from each module's name to its text and computed the digest over those names, without checking that each name was the one its file declares. A file under the wrong key was accepted, and its digest could never match `check-flows.py --digest` over the same files. A test of the next slice drafted a module under another module's key and passed, which is how it showed.
- **Correction:** Where a value is computed over labels a caller supplies, check each label against the content it labels at the boundary, and refuse a mismatch as invalid input; a label that only names is still part of the value.
- **Context:** Boundary validation in the Rust core's `change_source` (`src/request.rs`), ADR-0135 and ADR-0155; found 2026-10-05.

### A rule harmless at one version can become reachable at two
- **Pattern:** The core's erasure read only the installed version's `personal` marks, which matched ADR-0146's "personal under any version" while a store had one version. Building publishing made a second version possible, and with it an attribute dropped or unmarked before an erasure, which would have left its values behind with nothing reporting it.
- **Correction:** When a slice makes a new state of the store reachable, such as a second version, search the rules that quantify over it ("any version", "every event") for ones an earlier slice met only trivially, and either build them or answer the newly reachable case as not run.
- **Context:** The Rust core's publishing and erasure; ADR-0146 decision 2, ADR-0155 decision 6; found 2026-10-05.

### Check that a decision's clauses can hold together at every step between
- **Pattern:** ADR-0156 decision 5 said both that each slice of the checker joins the dry run as it lands and that a sandbox runs the core's checks only when the last slice lands. Before the last slice the only dry runs are a sandbox's, so the two clauses could not both hold; it was found only when the first slice was wired in.
- **Correction:** When a decision sets a rule for the steps along the way and another for the end, read them together at an intermediate step before recording it; where they conflict, say which governs.
- **Context:** Sequencing clauses in ObjectFlow's ADRs; ADR-0156, 2026-10-05.

### Measure a self-test's reach before trusting it as an oracle
- **Pattern:** The core's port of the examples' checks agreed with the Python checker over every exported plant at the first run, and three of five mutations of the port went unnoticed: 30 of the 50 messages the reference's examples checks give were given by no plant, though its self-test's docstring said each rule was proven. An oracle of plants can only fail where a plant reaches.
- **Correction:** When a port is held to a reference's plants, mutate each rule of the port and run the oracle; for each mutation that passes, add a plant to the reference that breaks the rule, or an example the design lacks where the rule is about what a valid file may say. Count the rules no finding exercises, by their messages, before calling the port held.
- **Context:** The Rust core's checker against `scripts/check-flows.py` (ADR-0156 decision 4), `example_rule_plants`; found 2026-10-05, and again the same day porting the replay's matcher, where eight of thirteen mutations went unnoticed until nine plants were added, porting the metric reads, where six of thirteen did until six cases were added to both self-tests, and writing the reader's read, where three of eight did until three cases joined both.

### A change's source is the whole version, not a delta
- **Pattern:** The scenario replay drafted each published version with only the modules the version changed. The core installs a change's source as the version, so every module left out was retired, and requests on its types answered `unknown_transition` two versions later, which looked like a core bug until the declarations were read version by version.
- **Correction:** Draft a `DeclarationChange` with every module of the new version; when a publish's effect is surprising, read the installed declaration after each version before suspecting the engine.
- **Context:** ObjectFlow's `DeclarationChange` and `scripts/replay-scenarios.py`; ADR-0155, `declaration-syntax.md` §6.6; found 2026-10-06.

### Run the gates in one call, never in parallel calls that share a shell
- **Now a rule:** the gates run as `scripts/check-all` (`core/README.md`, *Checks*), one call that gives each gate its own log and exit status from an absolute root.

### Restore a mutated file from a saved copy, never from git
- **Pattern:** Checking a mutation by hand, I restored the file with `git checkout --`, which put back the last commit and discarded the slice's uncommitted edits to it along with the mutation. Only a later grep showed the edits were gone.
- **Correction:** Before mutating a file, copy it aside and restore from the copy, as the mutation scripts do; and before any command that rewrites a tracked file from git, check `git diff --stat` for that file and treat uncommitted changes as work that command destroys.
- **Context:** Mutation checks during a slice, with uncommitted changes in the mutated file; ObjectFlow, 2026-10-06.

### A process a test or a server starts must stop when its parent does
- **Pattern:** The studio's server, started by the front end's tests and stopped with SIGTERM, started the core's service as its child and closed it in a `finally`; Python's default SIGTERM handling exits without running `finally`, so every test run left the core's services running under init. A Python test of my own then failed before its cleanup and left its server and core running too. Only listing the processes afterwards showed them.
- **Correction:** A server that starts a child turns SIGTERM into an ordinary exit (`signal.signal(SIGTERM, lambda *_: sys.exit(0))`) and closes the child on every path; a test that starts a process stops it in a `finally`; and after a run that starts processes, list them (`ps -eo pid,ppid,comm`) and confirm none is left, before and after a mutation as well.
- **Context:** The Flow Studio's core backend, its pytest and Vitest suites; ObjectFlow, 2026-10-06.
- **Also (2026-10-13):** a Rust helper that spawns the service puts the child in its kill-on-drop guard before anything that can panic. When a test command hangs, list the processes it started first.

### A gate that prints nothing has not been shown to run
- **Pattern:** I listed "the flowrun self-test" among the gates and ran it as `python3 scripts/flowrun.py --self-test`; the script has no entry point, so the command imported the module, did nothing and exited 0, and the gate list reported it as passing for several commits. The runner's self-test does run, inside `check-flows.py`.
- **Correction:** A gate's evidence is its output, not its exit code: confirm each gate prints what it checked (a count, a summary line) the first time it joins the list, and read that line on every run; drop any that prints nothing.
- **Context:** ObjectFlow's gate list, `scripts/flowrun.py`, whose self-test `check-flows.py` calls; found 2026-10-06.

### Run clippy before the gates, not through them
- **Pattern:** Twice in one session a Rust change built and passed its tests, then failed the full gates on a clippy lint (`type_complexity`, `double_ended_iterator_last`), costing a gate run of over ten minutes each time.
- **Correction:** After any Rust change, run `cargo clippy --all-targets --all-features -- -D warnings` before starting the gates; the gates confirm, they are not where a lint is first seen.
- **Context:** ObjectFlow's core, whose `scripts/check` denies warnings; 2026-10-07.

- **Recurred 2026-10-14**, the lesson in hand: a function returning two vectors of pairs failed the gate on `type_complexity`, the change's own test suites having passed without clippy. Run it as part of the suites, not after them.
- **Also (2026-10-14, 2026-10-17, 2026-10-24):** run clippy on its own with `-D warnings`, as CI does, and read its output before the gate starts. Run `cargo fmt` after the last edit, a release commit's one-line fix included, since a scripted edit never produces rustfmt's layout.

### Before narrowing a bulk read, find what it checks over the whole
- **Pattern:** To save a read of a type's ids, the bulk read of objects' records was given only the ids it would fill; the read of the type's intervals refuses any interval whose object is not among the ids it is given, as a sign of a damaged store, so every other object's intervals were refused and the probe failed. The narrowing would have silently weakened that check had the reader skipped unknown ids instead.
- **Correction:** Before narrowing what a bulk read is given, read what the read validates against it; where the full set is the check's reference, keep it, and measure the cost instead of removing it.
- **Context:** ObjectFlow's core, `store::read_type_parts` and `spans`, building ADR-0165 decision 2; 2026-10-07.

### Test a lazy part with the object already held in its lighter form
- **Pattern:** Making an object's record lazy, a bulk read of every object kept the objects already held, so one read earlier by id, as the actor of a request is, came back without its record. It was missed twice in one session, in a publish's simulation and then in its install, because every publish test was approved by the built-in operator, whose type the install skips; the second was found only by the scenarios' replay, whose actor is a declared user.
- **Correction:** When a value becomes lazy, list every bulk read and test each after the same object has been read alone first, by a path a real caller takes (here, an actor of a declared type); keep the refusal of an unread value at the write, which turned both misses into errors rather than lost history.
- **Context:** ObjectFlow's core, `World::in_order` beside `World::get`, ADR-0165 decision 2; 2026-10-07.

### Never match a process by a pattern the command itself contains
- **Pattern:** `pkill -f` or `pgrep -f` with a pattern such as `vite` or `scripts/dev`, run from a shell whose own command line holds the same text, matched that shell and killed it, exit status 144, three times in one session; once it left a scratch file behind that the rest of the command was to delete.
- **Correction:** Stop a process by the pid its starter reported, or select by a pattern the command cannot contain, a character class such as `vit[e]`; and list what remains with the same kind of pattern before trusting that nothing does.
- **Context:** The agent's shell, stopping the Flow Studio's development servers and probes; 2026-10-07.
- **Recurred** 2026-10-10, through the correction itself: the loop used character classes for some alternatives (`[w]atch.sh`, `[p]ytest -q`) and left others literal (`cargo test --all-features`, `replay-scenarios`, `pnpm check`), so the second `ps | grep -E` matched the shell running it and killed it, exit 144, with an orphaned core service left behind. A class guards only the alternative it is in. Stop the gates by the pid the background task reports, never by a list of patterns, and when a list is unavoidable, print the matches and kill in a second command after reading them.
- **Recurred** 2026-10-05 (three times), 2026-10-13, 2026-10-18 (twice) and 2026-10-20, the lesson in hand each time: a kill appended to the command that started the work, a pid looked up with `pgrep -f`, which is a `pkill` in two steps, and wait loops (`until ! pgrep -f …`) that matched themselves and held a shell each for up to 13 hours. A character class, as the correction above allows, is no defence when the command that kills also does the work. Record a process's id where it starts (`$!`, `Popen.pid`) and stop it by that id in a separate command; wait with `kill -0 "$pid"`; find other processes by `readlink /proc/<pid>/cwd`; do not use `pkill -f` at all.

### A probe that starts a service must not end in a pipe it holds
- **Pattern:** A scratch script that started the core's service through the studio's `Core()` was piped into `tail`; when the script failed partway, the service it started outlived it holding the pipe's write end, so `tail` never saw the end of its input and the command hung, twice, while a mutation the command was to restore stayed in the source file.
- **Correction:** Write such a probe's output to a file, close what it starts in a `finally`, and restore a mutated file before anything that can hang, not after it; when a command hangs, look for a child still holding its output before blaming the code.
- **Context:** The agent's shell, probing the Flow Studio's backends; 2026-10-08.

### A rule's precondition read before calling a backend wrong
- **Pattern:** A design sentence (D528, "the attribute of the new type opens its own as a newly tracked member does") was read against the core's test, which asserts no interval for a retyped `size`, and the core was declared wrong in the conversation as a new defect. `size` was retyped from an enumeration to a string, which check 58 does not track at all, so the core was right; the claim was retracted.
- **Correction:** Before naming a defect against either backend, check every precondition the rule rests on in the format (what is tracked, what a check admits), and make the difference show on the wire with a probe before writing it down; a test assertion that contradicts a design sentence is evidence to examine, not a verdict.
- **Context:** ObjectFlow's publishing, the comparison of the core and the reference runner (ADR-0166); 2026-10-08.

### A module loaded by path has no name to look itself up by
- **Pattern:** `check-flows.py` passed itself to the runner as `sys.modules[__name__]`. Run as a script it is `__main__`, and imported it has its name, but the studio loads it by path with `spec_from_file_location("check_flows", …)` and never registers it, so every check that ran an example in the studio raised `KeyError: 'check_flows'`; the checker's own runs could not show it.
- **Correction:** A module that hands itself to another must not assume `sys.modules` holds it; fall back to its own namespace (`SimpleNamespace(**globals())`), and test the change through each way the module is loaded, here the studio's tests as well as the script.
- **Context:** Python, the flow checker loaded by the Flow Studio's server; 2026-10-08.

### A reused browser profile restores the last run's tabs
- **Pattern:** Driving the studio's page over the DevTools protocol, each run launched the cached Chromium on the same `--user-data-dir` and killed it at the end, so the next launch restored the tabs of every run before it. Four copies of the page then shared the one sandbox, each loading the first module and resetting it about once a second, and the run under test saw its objects vanish. It read as a bug of the page, and an idle page reproduced it, until the server's log showed `/studio/backend` asked eight times at startup, four pages under StrictMode.
- **Correction:** Give each driven run a fresh profile, `mkdtemp`, with `--no-restore-session-state`, and delete it after. Before calling behaviour a page's, check from the server's log how many clients are talking to it. Reading App's load effect while chasing this did find a real race, a superseded load still sent, now closed; but it was found by reading, not observed, and is reported so.
- **Context:** The Flow Studio's front end driven by hand through Chromium's DevTools protocol; 2026-10-08.

### Files the running checks import were edited under them
- **Now a rule:** `CLAUDE.md`, *Gates*: edit nothing in the tree while a gate runs on it, a document a checker reads included; rerun any run an edit overlapped.

### A question put to the author without a recommendation, three times
- **Pattern:** Two questions recorded for the author in one session, what the scenarios' port declared and whether check 44 should hold a mirror, listed options and asked "to decide" with no recommendation, against the standing rule that no question goes out without one. Each time the author answered "go with your recommendation", which did not exist, and the recommendation had to be formed after the fact and the ADR's status written to say so. It recurred a third time the same day in another shape: a question raised about check 30 was announced with a recommendation "to be recorded after" the commit in flight, and the author asked for the recommendation before it existed (ADR-0170).
- **Correction:** A question recorded for the author, in TODO, an ADR or a reply, carries the recommendation and its reason in the same entry; where the choice is genuinely open, say which way you lean and what would change it. Before ending a turn that hands decisions back, reread each one for its recommendation. Deferring the recommendation counts as omitting it: a question goes out only with its recommendation in the same message, and if the analysis is not done, say the question is not ready rather than announcing it.
- **Context:** Author decisions recorded in `TODO.md` and summarized in replies, ObjectFlow; 2026-10-08.

### A set comparison cannot see a count
- **Pattern:** The checker oracle held the core to the flow checker by collecting each side's findings into a set, so a finding made twice agreed with one made once; a mutation making the core report a cycle at every closing passed it, while the flow checker's own self-test, which compares lists, caught the same mutation on its side (D545).
- **Correction:** Where two implementations are held equal over outputs that can repeat, compare multisets (counts per key) or sorted lists, never sets; and mutation-test a duplicate as one of the mutations, since only a duplicate shows the difference.
- **Context:** Oracle and comparison tests between the core and the Python reference, ObjectFlow; 2026-10-08.

### A filtered run hid a crash
- **Now a rule:** `CLAUDE.md`, *Gates*: read a gate's exit status, not only its last lines; a filtered view counts only beside the status.

### A walk's expected results are read from a run of that walk
- **Pattern:** Writing the Flow Studio's manual test guide on 2026-10-09, walk 5 said the dry run of `service-v2.yaml` shows "two notices", read from a dry run made over an empty sandbox; the walk opens a job first, which adds a third, the backfill of `ServiceJob.site` reaching it. Three more steps (the clock's *Advance*, the diagram following the type tab, a migrated object's history) were written as expected without having been watched, and *Advance* turned out to show nothing anywhere on the page. A run of each walk exactly as written caught all four before the commit.
- **Correction:** Read each expected result in a walk-through from a run of exactly the steps it gives, in its order and from its starting state; drive any step not yet watched before writing what it shows, and give where the backends differ both readings.
- **Context:** Manual test guides and README walk-throughs, the Flow Studio; 2026-10-09.

### A test that a program refuses to start waits with a deadline
- **Pattern:** The deployment service's tests checked that a store of another release, and a retention given without a store, are refused, by running the service to its exit with `Command::output()`. Mutating either refusal away let the service start and serve, and the test waited on it for twenty minutes instead of failing, until its process was stopped by hand.
- **Correction:** A test that a server refuses to start spawns it and polls `try_wait` against a deadline, stopping the child and failing when the deadline passes; mutate the refusal to see the test fail, not hang, before trusting it.
- **Context:** Rust integration tests that run a service binary, `objectflow-service/tests/deployment.rs`, ObjectFlow; 2026-10-10.
- **Also (2026-10-13):** a mutant that let the service start turned such a test, waiting with `output()`, into one that hung the mutation run; a bounded wait makes the regression a failure.

### The gates run as a tracked background task, never behind a bare `&`
- **Pattern:** Three times on 2026-10-10 the full gates were started as `bash watch.sh > /dev/null 2>&1 &`: nothing announced their end, and the redirect threw away clippy's status line, which the gate script prints first; once it hid clippy's refusal of `expect()` in a new integration test until the core's check failed on it minutes later.
- **Correction:** Start the gates with the tool's background mode, whose end is announced and whose output is kept; where a run was already started bare, watch it by its pid in a background task that prints the result file and clippy's log when the pid ends. Run clippy over a new test file before the gates, not only its tests.
- **Context:** The full gates, `scratchpad/watch.sh`, ObjectFlow; 2026-10-10.
- **Recurrence, 2026-10-10:** a fourth bare `&` minutes after this entry was written, so the habit was not enough: the gate script now runs clippy itself and writes its status into the result file with every other gate's, so a run started any way keeps it.
- **Also (2026-10-07):** wait on the task's own output file, or a fresh file the run names, never a shared file a previous run wrote; check a figure that must change, such as the test count after adding a test.

### A new finding code is unheld until the oracle lists it
- **Pattern:** ADR-0176's `veto` notice was ported to the core's checker and its plants exported, and the oracle passed; a mutation that dropped every `veto` from the core still passed, because `checker_oracle.rs` compares only the codes in its `COVERED` list, and a new code is in none.
- **Correction:** A new code a check reports joins `COVERED` (or `COVERED_IN_EXAMPLES`) in the same change that ports it, and the port is mutated away once to see the oracle fail.
- **Context:** The Rust core's checker held to `scripts/check-flows.py` by exported plants, ObjectFlow; 2026-10-10.

### A test that follows a server's cursor bounds its loop
- **Pattern:** A paging test looped `while cursor is not null`; with the keyset mutated away, every page named a further cursor, and the test ran until the harness killed it, a hang rather than a failure that names the fault.
- **Correction:** A loop over pages, retries or any answer the server controls asserts a bound beyond which the server is wrong, and prints the last answer.
- **Context:** Tests of paged reads and other server-driven loops, ObjectFlow's deployment tests; 2026-10-11.

### Tests that run at once name their scratch files apart
- **Pattern:** Two deployment tests copied the same release fixture to `fresh_store("upgrade-reimbursement")`, a name the process id alone made unique; cargo runs a test binary's tests on threads of one process, so both wrote one file, and one test's upgrade met the other's half-copied or already-upgraded store. It passed in every gate run from the upgrade's commit until one run under load, where it failed as a 503 `engine_mismatch` that looked like an upgrade fault.
- **Correction:** A scratch path is unique per test, not per process: the test's own name or tag in it, never a name derived only from the fixture being copied.
- **Context:** Rust integration tests with temporary files, ObjectFlow's `deployment.rs`; 2026-10-11.
- **Now partly a test:** `every_tests_directory_is_its_own` (`deployment.rs`) fails on a `fresh_store` name that file makes twice. A name made elsewhere, or at run time, is unchecked.
- **Also (2026-10-14, 2026-10-18):** a helper that makes a named resource for another gives it a prefix of its own (`pg-<name>`). When a test meets "replaced" or "missing" for its own files, look for a sibling sharing the name before suspecting the code.

### A process started after `cd` in the background is a subshell's child
- **Pattern:** Probes started a service as `cd $P && service --port 0 & echo $! > svc.pid` and stopped it by that pid; `cd … && cmd &` backgrounds the whole list as a subshell, so `$!` named the subshell, the kill reached it, and five services stayed running until a `ps` before the next probe found them.
- **Correction:** Start a background process with no `cd` in its list (absolute paths, or `(cd "$P" && exec cmd) &`, whose `exec` makes the subshell the process), and after stopping it check `ps` for what the probe started.
- **Context:** Shell probes of the engine's service, ObjectFlow; 2026-10-11.
- **Recurred** 2026-10-13: a first-publish check started `D=… && rm … && service … &`, an `&&` list without `cd`, which backgrounds as a subshell all the same; its `$!` was the subshell's, the service ran on for 98 minutes, and `ps -p <that pid>` confirmed the wrong process stopped. A cold reviewer found it. Any `a && b &` is a subshell: start the process alone on its line, and check `ps` by what it runs (its store's path), never by the pid just killed.

### A recommendation that reverses a design sentence is checked against the PRD first
- **Now a rule:** `CLAUDE.md`, *Design*: a design choice names the PRD row it serves; before reversing a design sentence, find that row, and propose a PRD revision where they disagree.

### Restricting who may call an operation is checked against the design's capability statements
- **Pattern:** Building the production review's MAINTAIN finding, I made `maintain` the operator's act, as `upgrade` is, the recommendation I had written into `TODO.md` myself; `DESIGN.md` §10 says "who may ... maintain ... is decided by upper-layer applications (ADR-0114)", withdrawing exactly such a capability. I had checked F3's engine-level refusal against the PRD the same hour and found T6 and N7 against it, but searched nothing for `maintain`; the same mistake as "A recommendation that reverses a design sentence is checked against the PRD first", a second time in one session.
- **Correction:** Before any change that narrows who may call an operation or take a transition, grep `DESIGN.md`, the PRD and the ADRs for the operation's name and for "capabilit", "authoriz" and "upper layer"; fix a finding by validating what the store validates (the actor's identity and state), never by adding a role, unless the author decides a PRD or design revision.
- **Context:** ObjectFlow, whose engine authenticates and authorizes nobody by design (PRD N7, ADR-0114); reviewers' recommendations to add an authorization check are the case to watch; 2026-10-11.
- **Recurred 2026-10-13, as a restriction of when, not who.** Fixing the tenth review's PROPOSAL-RACE, I pinned a proposal to its object's version at filing, refusing any approval after the object moved; `DESIGN.md` §9 says an approval re-evaluates every guard "under the current declaration" and filing checks "short of the object's state and the guards", so a proposal may be filed before its object reaches the state its transition leaves, and an older test, a job's handover proposed while it was still `OPEN`, failed. The fix let the approver name what it read (`target_version`) instead. A change that narrows when a decision may be taken is checked against the design's statement of that decision as a change of who may take it is.
- **Recurred 2026-10-14:** ADR-0201 and ADR-0202 refused an agent's read by a personal member, against PRD T5, a Must: "the engine filters no read by who is asking". Before deciding any behaviour about actors, visibility or storage, read the PRD's §6 rows that govern it and cite them; a decision against a Must is a PRD §12 revision for the author.

### A module constant appended to a test file can shadow one of the same name
- **Now a test:** `apps/flow-studio/server/tests/test_test_modules.py` fails on a name bound twice at a test module's top.

### Read the gates' verdict before committing, never in the same command
- **Pattern:** I ran `grep` over the gates' summary and `git commit` in one chained command, so the commit ran whatever the summary said: the gates had reported `FAILED core` (a library test asserting the answer `no_retention` replaced), and `d813e62` was committed failing; the fix followed in its own commit.
- **Correction:** Read the gates' summary in one call; commit in the next, only on "every gate passed". Never chain `git commit` after a command whose output decides whether to commit. *Recurred 2026-11-17*: 0.29.0's record, `b84166b`, was committed after `grep -E '^(FAILED|check-all:)' … && git commit`, the grep matching the `FAILED` line as readily as the passing one; the lane had failed on `check-soundness`, from a defect of its own, and the commit, two documents, was checked on its own tree after, failing the same way. A grep's success says a line was found, not which.
- **Context:** ObjectFlow's `scripts/check-all` before each commit, run in the background; 2026-10-12.
- **Recurred 2026-10-16** (`c28866d`): one chain read the gate's tail and committed a run ending `check-all: 2 failed`. Where a failing commit lands anyway, fix it forward in a commit that says so; never rewrite it unasked.

### A commit's gates are the design checks too, not a chosen few
- **Now a rule:** `CLAUDE.md`, *Gates*: a commit touching the design record, an ADR, `flow-format.md` or a guide runs every design check, `scripts/check-all --lane checks`; a hand-picked few miss the rest.

### A fix tested at its function, not along the finding's path, was claimed whole
- **Pattern:** The fourth review's refused-restore finding was "fixed" by giving the quick check a connection that carries no log in on close, and tested by calling that function; the start, the path the finding took, opened the file once before it on a plain connection, which still wrote the log in. The changelog, the guide and the message claimed it fixed; the fifth review measured it not (D609, 2026-10-12).
- **Correction:** Test a fix along the path the finding was reported on, end to end where the finding was end to end, here a refused start leaving the files byte for byte, and mutate the finding's own cause back in; claim the fix only from that test.
- **Context:** Any finding a reviewer reproduced through the service; ObjectFlow's production reviews.

### A notice's scope fixed from the decision's words, before it ran over the samples
- **Pattern:** ADR-0190's notice `unbounded_reach` was written to take every declared limit, as the decision read; only the scenarios' check, run late, showed it firing fourteen times on one version's ordinary loops, where the refusal past a limit is the author's own rule (2026-10-13).
- **Correction:** Run a new notice over every sample bundle and the scenarios' versions before fixing its scope in the ADR; a notice that fires where nothing is wrong teaches authors to ignore the one that matters.
- **Context:** ObjectFlow's checkers; any lint or warning added to a corpus.

### A form advised in a message written from memory, not from the language
- **Pattern:** The notice told authors to declare `count(<set>) <= n`, which is not the language's form for a set's size (`count(x in <set>)`); the samples bounded that way stopped their examples from running, and the checkers recognised only the wrong form (2026-10-13).
- **Correction:** Before a message advises a fix in the flow's language, write the fix into a sample and run it; check the form in `declaration-syntax.md` rather than recalling it.
- **Context:** Any checker message or doc that prescribes code.

### A remedy recommended without measuring what it costs the engine
- **Pattern:** The fifth review's ERASE-LIMIT fix had a notice recommend a bounding invariant, `count(x in lines) <= n`, and the samples declare it, trusting `DESIGN.md` §5.6 that such a traversal invariant is checked from the related objects; the core checked it on its whole type after every write, and a go-live of the shipped sample went from 13 ms a write to 2.8 s (sixth production review P8, 2026-10-13).
- **Correction:** Before a notice, a guide or a sample recommends a construct, measure a write with it on a store of realistic size; and hold each cost a design document states with a test that fails when the implementation does more, as the whole-type reads now counted do.
- **Context:** Any recommendation an engine makes to its authors; ObjectFlow's checker notices and samples.

### A decision written without reading the earlier one it reverses
- **Pattern:** ADR-0192 decision 7 said to refuse a second service on a store, to answer a reviewer's "ambiguous start line"; ADR-0178 decision 2 had decided that a second process may share a store, an upgrade's old copy among them, and two deployment tests held it. The tests caught it; the decision text had not looked (2026-10-13).
- **Correction:** Before deciding a behaviour, grep the ADRs for the area it touches and read the decisions there; where a finding asks only for a word, give the word rather than reverse a decision, and say in the new ADR which one it keeps.
- **Context:** ObjectFlow's ADRs, decided on a standing instruction; any project with a decision record.
- **Also, wording (2026-10-14):** ADR-0205 decision 2 was first written "Unknown is absent data alone", which would have reversed ADR-0047's unknown division by zero. A definition of a term is a claim about every use of it: read each sentence against the decisions that define the same term, and word it at the scope of the evidence.

### A consumer the search listed, and nobody read
- **Pattern:** Before rewriting the guides, a search for what reads them listed `apps/flow-studio/server/tests/test_golive.py`, which takes `write-a-flow.md`'s purchasing module from the page, and `scripts/check-flow-docs.py` checks every document's YAML blocks; neither was read, a first line naming each block's file was added, and three gates failed (2026-10-13).
- **Correction:** Read every file a search lists as reading what is about to change, before changing it; a convention added to shared text, a comment line in a code block among them, is checked against each parser of that text, and taught to it where it is kept.
- **Context:** Documentation that tests and checkers read; any text with more than one reader.

### A fix that turned an indexed lookup into a sweep
- **Pattern:** Comparing identities without case (ADR-0192 decision 6) replaced the indexed lookup of an actor's identity with a sweep of every actor for each actor checked; every gate passed, and the seventh review measured a publish five times slower on two years and 70 s of approval with 3,600 actors, bisected to that commit (2026-10-13).
- **Correction:** A change that replaces a read by an index with a sweep, in a path a publish or a whole-store check runs per object, is held by a test counting what it enumerates (the world's `keyed`, `gathered` and `enumerated` counts) and measured on the review's store before it is committed.
- **Context:** ObjectFlow's core; any lookup inside a per-object loop.



### A decision written for one backend of two
- **Pattern:** ADR-0194 decision 6 said a time computed past the calendar would have no value in a filter, as a date's has none; building it found that the reference runner holds a time as an untyped count of seconds, so only the core could tell a time from a number, and the two backends would have answered a guard differently. The decision was moved to "unchanged" with that reason (2026-10-13).
- **Correction:** Before deciding a change to what an expression means, read how the reference runner evaluates the same expression; a semantic only one backend can carry is not a fix but a divergence.
- **Context:** ObjectFlow, where the Python runner is the oracle the core is held to.

### A changed rule's old tests are found by the crate's suite, not the gate
- **Pattern:** Building ADR-0195, an agent's approval refused where no `publishing` is declared and history moved to a pool of its own, each change was tested by its new test and that test's mutants, and the full `check-all` was the first run of the crates' whole suites; twice in one batch it failed on an older test that asserted the rule being changed (`a_version_is_approved_only_by_the_kinds_the_installed_one_declares`, `only_the_reads_that_grow_with_the_store_wait_their_turn`), each costing a twenty-minute gate run. A search for the old rule's wording had missed both, since each test phrased it its own way.
- **Correction:** After changing what a rule decides, run the changed crate's whole suite (`cargo test -p <crate>`, a minute or two) before the gate; read each failure as a test of the old rule to update, or a defect.
- **Context:** Rust core and service, any change of behaviour that older tests may pin; 2026-10-13.

### A stall's signal waited on the thing that stalled, and its test checked only that it came
- **Pattern:** ADR-0195 decision 6's log line for a write waiting on another process's lock was said on the log's cut's tick, which then takes the writer; a tick that fell within the write's first wait found no stall yet and waited out the whole stall, so the line came only once the write gave up. Its test asserted the line appeared eventually, with a 1 s busy timeout shorter than the tick, which never meets that ordering; both of the ninth review's reviewers found it.
- **Correction:** A watcher reads only what it watches and never takes the resource that stalls; test the signal while the stall lasts (the write not yet finished), with timings that put the watcher's tick inside the stall's first wait, and mutation-check by moving the watcher back.
- **Context:** The service's health and log signals, any watchdog; 2026-10-13.

### A superlinear measurement is a finding, not a slow benchmark
- **Pattern:** Measuring the eighth review's fix, a dry run of 3,000 types took 8.4 s, 4,500 took 20.3 s and 8,000 ran past eleven minutes; the run was stopped and the size lowered to fit the benchmark's time, and the growth itself was not looked into. The ninth review then found the dry run's slot held 229 s, and profiling showed the checks quadratic in the types.
- **Correction:** Where a cost grows faster than its input in a measurement, stop and find why before going on: compare call-count profiles at N and 2N (callgrind needs no privileges), and the function whose cost quadruples is the one.
- **Context:** Any benchmark of the engine; 2026-10-13.
- **Recurred 2026-10-14**, in concurrency. ADR-0200 recorded heavy reads at once costing 83 CPU-s against one's 3 with a suspect named, SQLite's memory-statistics mutex, and the cause left to measure later; the next review found it a major. A probe of one filter on one, two and four threads reproduced it in a minute, each thread's user and system time split pointed at a lock, and rebuilding SQLite one flag at a time found it, the suspect cleared. For a cost that grows with concurrency, compare each thread's CPU at one, two and four threads, and test each hypothesis by changing only it, before naming a cause.
- **Recurred 2026-10-21**, in a publish. A backfill's approval took 4.5 times as long for 2.97 times the objects, measured for another question, and was first written into `TODO.md` as an item to look into later. Splitting the CPU into user and kernel time, then callgrind over the approval alone at 6,000 and 12,000 claims, named three linear searches run once per object, each growing four times as the claims doubled, in about half an hour; the item now says where and what the fix is.

### A bound on a walk's depth is no bound on its work
- **Pattern:** ADR-0197 bounded derived typing at 64 attributes deep, for a chain of 3,000 that overflowed the stack, and measured the chain linear. The eleventh review's adversary wrote a chain only 40 deep, each link reading the one before twice: 2^40 typings held the dry run's slot past six minutes. Measuring the fix found the same unbounded fan-out in four more walks over the same structure (the optional reads, the inliner, the logic solver, the run-time typing of a zero) and in evaluation itself.
- **Correction:** When a recursive walk is bounded, bound its total work, by a memo per node or a bound on what it unfolds to, not its depth alone. Find every walk over the same structure by searching for its accessor (`derived_attributes`, `t.derived`), and test each with the widest shape (a diamond), not only the deepest (a chain).
- **Context:** Checkers and evaluators over derived attributes, any recursive walk over a declared graph; 2026-10-13.
- **Recurred** 2026-10-13: the bound that fix added was counted within each module, so a chain split across a module and one importing it passed each and multiplied past it. A bound on a composed structure is computed over the composition: every unit a walk can reach, here every module the checked one imports.

### A command chain written across lines runs on after a failure
- **Pattern:** A backgrounded command joined its first steps with `&&` but put a mutation runner on later lines. When the first script failed an assertion, the later lines still ran, and a second mutation run started over the first. Two scripts mutated the same sources at once, one's "as built" test failed against the other's mutant, and either could have restored the other's mutant as the original.
- **Correction:** Join every step of a script that mutates sources with `&&`, or run it under `set -e`. Never start a mutation run while another may be running. After any interrupted run, search the sources for the mutants' marks before going on.
- **Context:** Mutation testing in this repository; 2026-10-13.

### A timing test passed on an input refused for another reason
- **Pattern:** The first test of the typing memo timed `checks_of` on a 22-link diamond and discarded its result. Its flow declared `derived_attributes` before `states`, an order error, so it timed whatever ran on an invalid module, and passed. Only rewriting it to assert the findings showed it.
- **Correction:** A test that bounds how long something takes also asserts what it produced: the findings expected, and no others. A refused or malformed input is fast for reasons of its own.
- **Context:** Scaling tests of the checkers and the engine; 2026-10-13.

### A decision claimed a bound wider than its code enforces
- **Pattern:** ADR-0198 decision 2 and the changelog said a dry run's checks are held to `--dry-run-timeout`. The deadline was read only where derived attributes unfold, the one place the review had found slow. The next review drafted 60,000 bare types, a shape no derived attribute is in, and the checks ran 374 s, past the deadline the documents promised.
- **Correction:** State a bound exactly where the code enforces it ("read while derived attributes unfold"), and test the claim with a shape outside the mechanism that enforces it, not only the shape that prompted it.
- **Context:** Deadlines and bounds in the checker and the service; ADR text and the changelog; 2026-10-14.

### A growth test over valid inputs misses what refused inputs cost
- **Pattern:** The checks' growth test timed 1,000 and 4,000 valid types, which produce no findings, so two quadratics that grow with the findings went unseen: each finding compared with every one before it, and each finding's line found by searching every key. 60,000 refused types took 374 s.
- **Correction:** A scaling test of a checker times the shapes it refuses too, where each element makes findings, and asserts the findings it made.
- **Context:** The checkers' and the publish path's scaling tests; 2026-10-14.

### A bundled dependency's build flags are part of the program
- **Now a check:** the root `.cargo/config.toml`, which every build reads, sets SQLite's `LIBSQLITE3_FLAGS`, and `objectflow-core`'s `build.rs` stops a build without it (ADR-0202). Read a bundled crate's compile options when concurrency stalls.

### A fix classified at the wrong grain
- **Pattern:** ADR-0200 sent a read of one object to a pool where any rule of its type grew with the store. A `get`, which evaluates no condition, then waited behind reports because a guard on one transition read a metric: 25.5 s, a major in the next review.
- **Correction:** Classify a request's cost by what that operation evaluates, and test each operation against a type where only another operation's rules are heavy.
- **Context:** The service's read pools; 2026-10-14.

### Test inputs in reading order leave a walk's other branch unexercised
- **Pattern:** The depth bound of the checkers' walk was tested on chains declared in reading order, so each link's reads were already computed when it was reached. The branch carrying depth up from a child pushed later never ran, and a mutant dropping its `+ 1` survived.
- **Correction:** For an iterative walk with a memo, give the tests an input whose reads point forward, as a type reading one declared after it, so both the memo's branch and the push-and-pop branch run, and mutate each.
- **Context:** The checkers' fan-out walk; any memoized iterative walk; 2026-10-14.

### Staging everything stages what a run left behind
- **Now a rule:** `CLAUDE.md`, *Commits*: stage files by name, after reading every untracked path in `git status --short`, never with `git add -A` or a directory; read `git show --stat` before a push.

### A special case written on an unchecked belief
- **Pattern:** I exempted the operator from the personal guard, believing it was no stored object and so had no kind; it is a built-in human, so the exemption was dead, which only an equivalent mutant showed.
- **Correction:** Check how an actor or entity resolves before writing a case for it; and treat a surviving mutant as a question about the code, not only the test: an equivalent one marks a branch to remove.
- **Context:** The service's actor checks; 2026-10-14.

### A value found by how it was written, where its type said where it was
- **Pattern:** ADR-0202 replaced an erased identity in the attributes an effect wrote from `actor.id`, the path the review had shown. The next review copied it once more, `requester: requested_by`, and it survived; the checkers already required every runnable copy to be of type `identity`.
- **Correction:** When a value must be found again, find it by what it is, its type, not by the one way it was seen to travel; and test with a copy made another way.
- **Context:** Erasure and any rewrite by value; 2026-10-14.

### A protection applied one level deep
- **Pattern:** Check 56 refused a metric reading a personal member of its item, not one reached through a reference or a derived attribute, so `d.owner.salary` and `d.owner_name` passed, while check 10 already followed both to find a personal value.
- **Correction:** Where a rule protects a class of value, apply it through every way the language reaches that value, reusing the reading that already follows them; and plant a case for each way.
- **Context:** The checkers' personal-data rules; 2026-10-14.

### One value standing for absent data and for a failed computation
- **Pattern:** The evaluator answered an arithmetic past its bound as absent, the same value as data nobody had supplied, and recorded the difference in a flag beside it that only the effect path read. A derivation answered null, a query's filter dropped the object from its matches and from their negation, an invariant held and admitted the write it should refuse, and a guard masked it with `is null`. Each place read the absence as absence.
- **Correction:** A failure is not a value. Make it an error the evaluator returns, distinct from the value domain, so every caller must handle it and none can read it as data; keep "unknown" for what the language defines as unknown. Exempt only where the answer stands without it, such as the side of an `or` that does not decide.
- **Context:** The core's evaluator and the reference runner (ADR-0205 decision 2); 2026-10-14.

### A tee test that cannot reach a runtime refusal
- **Pattern:** The Studio's sandbox runs the checker on what it loads, so a tee test can hold only flows both checkers accept. Once the checkers refuse a construct at publish, the runtime refusal of the same construct, in the runner as in the core, is reachable only through an expression whose type the checkers cannot tell, and a mutant of it survives a tee test written with the plain construct.
- **Correction:** Hold a runtime refusal the checkers also make by a unit test of the runtime itself (the core's `Library::load` does not check; the runner's evaluator can be driven directly), and hold it through a checked flow by an expression the typing cannot tell.
- **Context:** The reference runner and the Studio's tests; 2026-10-14.

### State a publish builds in memory, lost on a restart
- **Pattern:** A publish dropping a type retired it in the library it installed, in memory. A store opened again loaded the latest version's source alone, so the retired type was gone, and every read of its objects answered `500`. No test restarted after a drop; the audit found the type's missing erasure, and only the test written for that fix restarted.
- **Correction:** Whatever an operation derives into the running state, the open path must derive again from what is stored. Test each such derivation across a restart, the way an operator meets it.
- **Context:** The store's library and every in-memory product of a publish; 2026-10-14.

### A flag read from a shared marker
- **Pattern:** An object counted as erased when any of its events had source `erased`. The `redact` events an erasure records on other objects carry that source too, so an object whose value another's erasure redacted could never have its personal attributes written again. It was found only when a new kind of `redact` event, on a label, showed the label as erased.
- **Correction:** Derive a state from the event that means it, by its transition, not from an attribute several kinds of event share; and when adding a new event of an existing source, check what reads that source.
- **Context:** The store's derivation of `erased`; 2026-10-14.

### A fix in both backends tested in one
- **Pattern:** The identity area's fixes were built in the core and in the reference runner, and tested by core tests alone. Mutation testing found seven of the runner's halves held by nothing: its case-folded rename, a dropped type's erasure, the shadowing refusal, a loop's `not_erased`, a label's `redact` event and a metric naming actors by their objects. Writing the missing test then found a real difference, the runner reporting `lost:` transitions for a retired type's objects, which the core does not.
- **Correction:** A fix made in both backends gets a test through both, a `tee` test ending in `alike`, written with the fix. A runner path the checker makes unreachable is removed and its comment says why, never kept as an untested copy of the core.
- **Context:** `scripts/flowrun.py`, `scripts/flowpublish.py` and the Flow Studio's tee tests; 2026-10-14.

### An oracle holding the rule a decision replaced
- **Pattern:** ADR-0205 decision 3 changed what a key answers after an erasure: refused, where it replayed. The core, its tests and the guides changed with it; the adversarial harness's key oracle did not, and failed the first full run, the core being right.
- **Correction:** When a decision changes a promise, search every oracle that states it, the harness's checks and the reference runner included, and change them in the same commit as the code. Before committing a change to what a request answers, run `cargo test -p objectflow-harness`, not only the tests named for the change.
- **Context:** `objectflow-harness`, ADR-0204 §3's promises; 2026-10-14. It recurred on 2026-11-24: D702 refused a keyed retry by an actor that no longer acts, and the key oracle still expected `key_reused`, found four commits later.

### A start reordered, its announcement with it
- **Now a test:** the service says `listening on` only once its store is open (`objectflow-service`'s `main.rs`), and the deployment tests wait for that line; a reordered start keeps it last.

### A scripted edit of several files makes every assertion before its first write
- **Pattern:** Moving two examples out of `service.examples.yaml` into a file of their own, a script wrote the trimmed file, then asserted the slice it would copy into the new one; the assertion failed, so the examples were gone from the first file and never written to the second. Git had the original, so nothing was lost, but only because the file was otherwise unmodified.
- **Correction:** Compute every new text and make every assertion first, then write all the files at the end, in one block with nothing that can fail between the writes. Where a file already has uncommitted changes, copy it to the scratchpad before the script runs.
- **Context:** Scripted edits that move text between files, in any repository; found 2026-10-14.

### Changing which error an evaluation returns means reading every caller that branches on it
- **Pattern:** An int literal past 64 bits (the values audit's L3), then a duration literal past them, were made to answer `NotRun::OutOfRange` where they had answered a value or `NotRun::Unsupported`. `reads::literal_out_of_range` matched only `Unsupported`, so a reader's filter holding such a literal made `query` return an error instead of refusing `malformed_filter`, and a metric read's filter answered `value_in_range`. L3's commit carried it unseen, since no test sent that literal in a filter; the gate caught it only when the duration case met an existing test.
- **Correction:** When a change moves a result from one error variant to another, grep every `match` on that error type (`NotRun::Unsupported`, `NotRun::OutOfRange`, …) and decide each caller before running anything, then add a test for each path the new variant reaches.
- **Context:** `objectflow-core`'s `NotRun` and its callers in `reads.rs`, `metric.rs` and `publish.rs`; found 2026-10-15.

### Closing a checker's blind spot breaks the tests that relied on it
- **Pattern:** A Studio test reached a run-time refusal (W5) through `max(x in {d4}: x)`, chosen because neither checker could type it. Typing a literal's element (the values audit's K-10) made check 17 refuse it at publish, so the test's flow no longer loaded and the gate failed, the mutants and the oracle having passed.
- **Correction:** Before gating a change that makes a checker see more, grep the tests for comments such as "the checkers cannot tell" or "refused at run time", and for flows loaded through the sandbox, and decide each: hold the publish refusal with a checker case, and leave the run-time hold to a test that loads without the checker (the core's own).
- **Context:** `check-flows.py` and the core's `check/names.rs` typers, the Studio's tee tests; found 2026-10-15.

### Changing a shared sample changes every test that reads it
- **Pattern:** Closing `reimbursement.yaml`'s claim types to the agent (`taken_by: [human, service]`) passed the sample's own 26 examples and the oracle, then failed a Studio test that asserted a line's `amend` offer depended on no one: the type's `taken_by` now records the taker's kind for every transition of it. The samples are fixtures for tests across the repository, not only for their examples files.
- **Correction:** Before gating a change to a sample under `docs/design/flow-format/examples/`, grep every test suite for the sample's file name and the types changed, and read what each asserts about them.
- **Context:** The flow format's samples, the Studio's tee tests; found 2026-10-15.

### Tightening what a request body takes means finding every client that sends it
- **Pattern:** Refusing an unknown key in a sandbox load's `files` entries, added beside an import's own fix without being asked for, failed 39 Studio tests: its catalogue sends each file with `source`, which the service had always ignored. The route's own tests passed; its clients' did not.
- **Correction:** Before refusing a key a wire body did not refuse, grep every client that builds that body (the Studio's `flowstudio/`, the scripts, the harness, the guides' examples) for the keys it sends, and widen a fix only where the defect reaches.
- **Context:** `objectflow-service`'s request decoding, the Flow Studio server; found 2026-10-15.

### A mutant whose edit did not apply proves nothing, and looks like one that survived
- **Pattern:** A mutation script's anchor no longer matched after rustfmt reflowed the line; its assertion failed, the file was unchanged, and the test run that followed reported `ok`, which read as a surviving mutant. In the same script an unbalanced parenthesis stopped bash before the last six mutants and before the final restore.
- **Correction:** Chain each mutant's run on its edit (`mut … && run …`), so an edit that does not apply runs nothing; check the script with `bash -n` first; read the current text of the line to mutate after formatting, not the text as written; and confirm every file matches its backup afterwards.
- **Context:** Mutation checks over both checkers, the core and the runner; found 2026-10-15.
- **Also (2026-10-07, 2026-10-12):** write a mutation's pattern from the file as formatted, and match across whitespace (`\s*`) where a formatter may wrap; a pattern that matches nothing is a failed run, never a surviving mutant.

### Know which component answers before claiming two agree
- **Pattern:** A differential battery compared "both checkers" by loading each batch on the Studio's two backends. The core-backed backend checks a load with the Python flow checker before forwarding it, and the core's own sandbox load runs no checker, so the "core checker" side was the Python checker again. Three commits and the TODO claimed the two checkers agreed on 10,314 expressions; only a mutant of the Rust checker surviving the battery showed the core's checker had never been asked.
- **Correction:** Before claiming two implementations agree, trace the request to the code that answers it, and kill a mutant of each side through the comparison itself: a comparison that survives a mutant of one side is not comparing that side. Route each side to its own implementation by the path it really takes (here, a change's publish preview runs the core's checker).
- **Context:** The differential battery, the Flow Studio's core proxy (`flowstudio/http.py` `answer_forwarded`); found 2026-10-15.

### A test filter that passes may not be running the case you added
- **Pattern:** A case added inside an existing deployment test was reported passing after `cargo test … a_deployments_edges_are_said`, a filter naming a different test; the case lived in `what_the_service_was_given_is_said` and had not run. Its mutant then "survived" the same wrong filter. The case also guarded a regression that would hang rather than fail: under the old parser the command served forever.
- **Correction:** After adding a case to an existing test, find the function that holds it (by line) and run that name; see the case fail with its fix undone before calling it held. Shape a regression case so the old behaviour exits too, so the test fails rather than hangs.
- **Context:** `objectflow-service` deployment tests; found 2026-10-16.

### A sentence a checker parses is found by its regex, not its text
- **Pattern:** Adding a notice to `flow-format.md` §7 changed "reports twenty notices" to "twenty-one". A grep of the scripts for the sentence's words found nothing, but `check-flow-format-doc.py` locates the paragraph with `reports \w+ notices`, which a hyphenated count does not match, so the gate read every notice as unstated (2026-10-16).
- **Correction:** Before rewording prose a gate holds, grep the checkers for its anchor words one at a time (`notices`, `reports`), not for the phrase, and run that checker alone before the full gate. Where the prose is correct English, widen the pattern rather than bending the prose to it.
- **Context:** ObjectFlow's doc checkers (`scripts/check-*.py`), which parse counts, tables and code lists out of the design docs.

### A scan of "the corpus" covers every place the gate assembles modules
- **Pattern:** Before adding the `absent` notice, a scan of the examples and of `check-flow-docs.py`'s modules found one hit and was reported as the corpus's only case. `check-scenarios.py` assembles `metric-scenarios.md`'s versions on its own, and its version 15 held a second, live case, which only the full gate's replay found (2026-10-16).
- **Correction:** A scan for a new check's hits runs over the examples, the design documents' modules and the scenarios' assembled versions, or says which it covered; a count of hits is stated as a count over those sources, never as "the corpus's".
- **Context:** ObjectFlow's checkers; the module sources are `docs/design/flow-format/examples/`, `check-flow-docs.py` and `check-scenarios.py`.
- **Also (2026-10-14):** before widening a check, read how the engine applies the construct it judges (a loop's limit applies to what its `where` keeps), run it over the scenarios as well as the examples, and read every new finding.

### A mutant that loops outlives the timeout that ended its cargo
- **Pattern:** A mutant removing the visited set from ADR-0212's walk over references made the test loop for ever on a reference cycle, as it should. The mutation script ran `cargo test` under Python's `subprocess` timeout, which killed `cargo` and reported the mutant killed, but the test binary `cargo` had started kept running, found ten minutes later still looping.
- **Correction:** After a mutant run that timed out, list the test binaries still running (`ps -eo pid,etime,cmd | grep objectflow_core-`) and stop each by pid before the next run; or run the test binary under `timeout` itself, which signals the process that loops rather than its parent.
- **Context:** Mutation testing in ObjectFlow's core, any test that can fail by not ending; 2026-10-17.

### A test's expectation copied from what the code answered encodes its defect
- **Pattern:** Writing D696's test, I asserted that an overlap's refusal names the room and the booking, because the core answered so, and justified it by a loose reading of `DESIGN.md` §5.5 ("every object a reference in the failing clause evaluates to"). The rule that governs a scan is the next sentence's, an aggregate naming what its `where` selects; the tee test, run against the reference runner, found the core naming what its index narrowing read (D697).
- **Correction:** Derive an expectation from the rule, quoting the sentence that decides it, before running the code; where the code's answer differs, find which is wrong rather than adopting the answer. Where an oracle exists, compare with it before asserting a shape either produces. This differs from a walk-through, whose expected results are read from a run ("A walk's expected results are read from a run of that walk"): a walk-through says what the product shows, a test what the rule requires.
- **Context:** ObjectFlow's core tests, any test written beside a fix; 2026-10-17.

### A database moved behind a socket is slow by its statement count, not its settings
- **Pattern:** Gate P failed on PostgreSQL where it passed on SQLite, and I first restarted the server with a larger `shared_buffers` and built a new store, a ten-minute experiment that changed nothing. The cause was the count of statements: a catalog read before every narrowed read of an object (21,884 in a minute, a quarter of the database's time) and a metric loading each of 600 claimants whole to rank its groups. On SQLite each is a call in the process, so no gate taken there could show it.
- **Correction:** When a read slows on a database across a socket, count its statements first (`pg_stat_statements`, reset before the read, read after) and compare the database's time with the read's; where the database's is a small part, the cost is round trips, and the fix is fewer statements, a fact held per connection or rows read by many ids at once, not the server's settings.
- **Context:** ObjectFlow's core on PostgreSQL (ADR-0213), any store written against an embedded database first; 2026-10-17.

### A snapshot made with git diff leaves new files out
- **Pattern:** To gate a change on a worktree while working on, I froze it with `git diff HEAD > patch` and applied that; `git diff` shows no untracked file, so a new ADR was missing from the snapshot, and `check-corpus` reported every reference to it as broken. Committing the same patch with `git apply --cached` would have left the ADR out of the commit too.
- **Correction:** Mark new files first (`git add -N <file>`, or `git add -A` and `git diff --cached`), or list `git status --short | grep '^??'` before freezing a snapshot, and check the worktree holds them.
- **Context:** ObjectFlow's gates on a frozen worktree, any patch-based snapshot; 2026-10-18.

### The release job's tests run as no gate ran them
- **Pattern:** `release.yml` runs `cargo test --release --locked` on its own runner; every gate ran the tests as a debug build. The first tag, v0.3.0, found a test whose precondition was a duration, a submit of 600 types taking over 500 ms, which the optimised build on the runner finished in 465 ms, so the release published nothing and its tag had to be moved.
- **Correction:** Before tagging, run the release job's test command locally, `cargo test --release --locked -p objectflow-core -p objectflow-service`; and a test that needs work to take long enough sizes the work until it does, rather than failing when the machine is fast.
- **Context:** ObjectFlow's releases, any test with a timing precondition; 2026-10-18.
- **Recurred inverted 2026-10-18.** A kill test slept 8 s for an import to commit, about 6 s on PostgreSQL here; CI's runner failed one PostgreSQL test the gate did not name, most likely it. Wait on what says the work ended, its answer, never on a duration; and a gate that counts failures names them too.
- **Recurred 2026-10-25, at v0.6.0's tag,** past the correction: `an_erasure_beside_a_long_dry_run_leaves_the_files`, written before this lesson and never sized, ended its check of 2,000 types in 1.04 s on the runner, before the files were clean, and the release published nothing. The release job's command had passed here, 476 tests, since the suite's parallel load slowed the check; run alone as an optimised build, the test was inconclusive every time. So when one test with a timing precondition is found, sweep the others then (`is_finished`, `took`, a fixed sleep before a look); and before tagging, run each such test alone with `--release`, where nothing slows its work.
- **Recurred 2026-10-19, past the correction.** v0.4.0's release job failed `a_held_writer_is_seen_in_health_and_metrics`, which slept 600 ms and looked once for an approval of 600 types still holding the writer; the runner's optimised build had finished it. The release job's command had passed here, 428 tests, since this machine is slower than the runner: running it locally clears no test whose precondition is a duration, only a faster machine would. The test now watches the approval while it runs and sizes it up, and a sweep of the deployment tests' sleeps found no other waiting on work it does not control. Its cap, copied from 0.3.0's fix, was unreachable, 16,200 types being 5.2 MB past a body's 2 MB; a check that the cap is reached is part of the fix, here a mutant run to it. Correction added: when a timing test fails once, sweep for its pattern rather than fixing the one instance.
- **Recurred 2026-12-09, at 0.34.0's gate,** the first run whole on the machine ADR-0297 moved the gates to: `a_read_past_its_deadline_is_stopped`, written before this lesson and left as it was by both sweeps, needed its filter over 150 notes to outlast `--read-timeout 1 s`, and the optimised build here answered it in 0.95 s, every run alone. Its twin `a_submits_dry_run_past_the_deadline_is_answered_not_locked` passed with 0.4 s to spare. A test that work is stopped at a deadline has a timing precondition too: the work must outlast the deadline, and a faster machine shortens it. Such a test sizes its work until the deadline stops it, awaits each answer for a bounded time so a deadline never read fails it rather than holding it, and is among the tests the release gate runs alone.

### A sample added to a corpus meets the tests that count it
- **Pattern:** Adding `bookings.yaml` to the examples, I ran the tests that read the samples (the checker's oracle, the harness, the publish of every sample, the studio's replays) and the gate still failed at its first step: `load_like_python` asserted "the design's eleven modules", and the studio's `test_every_examples_file_is_replayed` ten examples files; neither reads the new sample, both count the corpus.
- **Correction:** Before gating an addition to a corpus, search for its count as well as its name, the number and the word (`== 11`, `eleven`, `len(FILES)`), and run the whole workspace's tests, not those that name the corpus.
- **Context:** ObjectFlow's examples directory, any test pinned to the size of a fixture set; 2026-10-18.

### A gate's FAILED line is not its end
- **Now a rule:** `CLAUDE.md`, *Gates*: a gate ends at its exit status, not its first FAILED line, since `scripts/check-all` runs every gate to its end; stop a run before starting another, and edit nothing while it runs.

### A snapshot staged by its files' contents loses their modes
- **Pattern:** To commit exactly a gated snapshot, I staged each of its files with `git hash-object` and `git update-index --cacheinfo 100644,...`; `scripts/check-all`, executable, was committed `100644`, which CI, running it by its path, would have refused. Caught before the push by `git status` showing the mode as changed, and the commit amended.
- **Correction:** Stage a snapshot from a binary patch, `git -C <snapshot> diff --binary` applied with `git apply --cached`, which carries modes and new files; where files are staged one by one, take each mode from `git ls-files -s`, and check `git log --summary` for a `mode change` before pushing.
- **Context:** ObjectFlow's gated snapshots in worktrees; 2026-10-18.

### A mutant's restore leaves its binary mutant
- **Pattern:** To mutation-test 0.4.0's upgrade step I changed `release.rs`, ran the deployment test, and restored the file. `cargo test` had rebuilt the service binary with the mutant, and nothing rebuilt it after the restore, so the next tool to start `target/debug/objectflow-service` directly, a PostgreSQL upgrade check, ran the mutant and reported that 0.4.0 does not upgrade from 0.3.0 (2026-10-19). The refusal was loud, and it named a step the source no longer had, so it was caught at once; a mutant that changed an answer quietly would have passed for a finding about the release.
- **Recurrence, 2026-10-20, and the cause:** for issue #28 a service mutant was restored with `cp -p` and the service rebuilt with `cargo build`, as this lesson said; `check-guides.py` then got `"inputs": []` from the binary, the mutant's answer. `cp -p` gives the restored file the saved copy's modification time, older than the mutant's build, and cargo rebuilds only a source newer than its last build, so neither `cargo build` nor `cargo test` rebuilt anything. *Retracted:* the correction below first said `cargo test` "rebuilds on its own" and that `cargo build` after a restore suffices; neither holds after a restore that keeps an old time.
- **Recurrence, 2026-11-17:** a planted defect in the service's reset was restored with `cp` and `touch`, and the soundness check was run on the service binary at once, which the defect's test run had rebuilt: it failed as the defect would, until the service was rebuilt.
- **Recurrence, 2026-11-06:** splitting two changes into two commits, the full tree was restored from saved copies with Python's `shutil.copy2`, which is `cp -p`. The gates then run on it reused the binaries of the first commit's tree, so the second's load rule, its checker and its test went unrun. It was caught because the library's test count did not grow by the test the second change adds.
- **Correction:** Restore a mutated file with plain `cp` or `shutil.copy`, which give it the time of the restore, or `touch` it after; never `cp -p` or `shutil.copy2`. Then rebuild before anything runs a built binary. After a restore, check that the test count holds each test the restored files add. When a result contradicts the source, check the binary's build time against the source's before reading anything into it.
- **Context:** Rust, cargo's binaries reused by scripts and checks outside `cargo test`, and `cargo test` itself; any mutation testing against a build artefact, and any restore that keeps a file's old modification time.
- **Recurred 2026-10-21**, cutting 0.5.2: the upgrade step's mutant was restored with plain `cp` and `touch`, as the correction says, and `target/release/objectflow-service` copied for the PostgreSQL upgrade check without the rebuild the correction also says; the check refused, saying 0.5.2 does not upgrade from 0.5.1. Following half of a correction is how it recurs: a mutation run now ends with the rebuild, in the same command as the restore, so no later step can start between them.

### A fixture kept tidier than what operators hold hides the case they meet
- **Pattern:** The upgrade's test ran a dry run and then the upgrade on one service, `operate.md`'s own steps, over stores each earlier release made, and passed from 0.2.0 on. Each fixture is kept as one file, its write-ahead log folded in and journal mode set to `DELETE`, so no log stood beside it. An operator's store, stopped by the release before, has an empty `-wal` beside it, and on that the dry run's connection removed the log the service had noted, and the upgrade was refused `503 store_replaced` (issue #27, reported 2026-10-19).
- **Correction:** A fixture that stands for what operators hold is kept, or set up in the test, as it is left in the field: a store with the files a stopped service leaves beside it, not a normalised copy. Where a fixture is normalised for keeping, the test restores the field's shape before it runs (here, an empty log beside the store, held by no one).
- **Context:** ObjectFlow's upgrade fixtures (`tests/fixtures/release-*`), and any fixture that stands for a deployment's state on disk.

### A checkpoint's busy answer is a row, not an error
- **Pattern:** A deployment test folded a store's log into its file with `PRAGMA wal_checkpoint(TRUNCATE)` through `execute_batch`, then wrote zeroes over the file and expected `/health` to find it unreadable. The service under test was due a checkpoint of its own at its start, its predecessor killed with frames in its log; when the two met, the test's checkpoint answered busy in its result row, `execute_batch` discarded the row, and the service's checkpoint then wrote the store's pages, page 1 among them, back over the zeroes. `/health` answered 200 on one run of CI (2026-10-20) and passed in 60 runs here, idle and loaded. Probed: a checkpoint a reader blocks returns `(1, 4, 3)` and raises nothing.
- **Correction:** Read `wal_checkpoint`'s row, `(busy, log, checkpointed)`, and repeat until it answers `(0, 0, ...)` with a deadline, asserting, wherever a test depends on the log being folded in. Generally: a precondition a test sets up by a statement whose failure is a value, not an error, is checked, not assumed.
- **Context:** SQLite in WAL mode; any test that writes a store's file behind a running service.

### A measurement's setup made by hand leaves out the conditions that decide it
- **Pattern:** Gates P and I on PostgreSQL for 0.4.0 to 0.5.2 ran against a container started by hand with its data on tmpfs and reached through Docker's userland port proxy, and each record said only "PostgreSQL 16.8 in Docker beside the service". Measuring 0.5.3 on a database set up again by hand, its data on the disk, the writes missed in every run, and so did the published 0.5.2's. It took a day's investigation, and the old commands in a session's transcript, to find that the proxy alone made the miss: reached directly, both releases passed with 40 ms to spare (2026-10-24).
- **Correction:** A measurement records every condition a reader would need to repeat it: where the database's data lives, how the service reaches it, its settings, and the store it ran on. Better, the setup is a script the gate names, so the next run starts from the same conditions. When a measured figure moves between runs of the same binary, take the setup's factors out one at a time before suspecting the code.
- **Context:** ObjectFlow's Gates P and I, any performance gate on infrastructure set up by hand; Docker's published ports on the loopback address.

### A tag starts a second check, and a release is watched through it
- **Pattern:** Releasing 0.5.0, I watched `check.yml` on the commit, tagged it, and watched `release.yml`, which passed. The tag push also started `check.yml` again on the same commit, which failed on a flaky test, and nothing watched it until the author asked why CI fails often (2026-10-21).
- **Correction:** After pushing a tag, list every run on its commit (`gh run list --commit <sha>`, the full SHA: a short one matches no run, and a loop waiting for runs waits forever) and watch each to its end; report the release only when all have passed, naming any that did not.
- **Context:** GitHub Actions, where a workflow with `on: push` runs for a tag as for a branch.

### A run's success is not yet its check run's
- **Pattern:** Releasing 0.16.0 (2026-11-04), I tagged once `gh run watch` and `gh run list` said `main`'s `check` run had succeeded. GitHub still held that run's job, the `check-all` check run `release.yml` reads, as `in_progress` with no conclusion, more than 15 minutes after its last step ended. The release job's first step found no passed `check-all`, failed, and published nothing; its failed job was rerun once the record caught up.
- **Correction:** Before tagging, run the query the release job runs, `gh api repos/<repo>/commits/<full sha>/check-runs --jq '[.check_runs[] | select(.name == "check-all") | .conclusion] | join(" ")'`, and tag only once it holds `success`. A release job that failed on it is rerun with `gh run rerun <id> --failed` once it does.
- **Context:** GitHub Actions, `release.yml`'s step *The tagged commit's check has passed*.

### A rewrite drops what TODO reserves to the author
- **Pattern:** Rewriting the README at the author's request (2026-10-21), I replaced its status paragraph and dropped "not yet for production", which `TODO.md` holds open as the author's decision at the release cut. Nothing failed; the item was found the same day while addressing TODO's open items, and the phrase restored. The search below then found a second: one of ADR-0204 §10's four limits, an approval holding writes, which a closed item requires the README to state, dropped from the new limits table and restored.
- **Correction:** Before rewriting a document, search `TODO.md` and the ADRs for items naming it or a phrase in it (`grep -n "README" TODO.md`), and carry every statement an open item reserves to the author into the new text unchanged, saying so in the commit.
- **Context:** Any document rewrite in a repository whose decisions are tracked in `TODO.md` and ADRs; the README especially, which many items touch.

### A test that keeps its directory when it passes leaks one per run
- **Now a test:** `fresh_store` sweeps dead runs' test directories (`sweep_stale` in `deployment.rs`, tested by `a_stale_tests_directory_is_swept`).

### A filter's cost measured where its matches are dense says nothing of its worst case
- **Pattern:** Measuring whether a filter on a derived attribute needs an index, the first filter tried, `over_policy_lines > 0`, matched a third of the six-year store's claims and read its first page in 26 ms, which would have closed the item. A page stops at its fiftieth match, so a dense filter reads a few hundred objects; the same derivation matching none, `over_policy_lines > 2`, read the type whole for one page, 3.7 s.
- **Correction:** Time a scanning read with a filter that matches nothing as well as with a typical one: the empty answer is its worst case, and the one a worklist that is usually empty hits on every load. Say which one a figure is.
- **Context:** Query and worklist measurements on the engine (`scripts/profile/query-cost.py` times both by default); 2026-10-21.


### A rule stated mid-task is applied to the whole record
- **Pattern:** The author's rule that the repository never names the first consumer's files was stated on 2026-10-21 during issue work, and applied to that work. Nothing searched the older record: 231 citations into its repository stayed in 43 files, with its company's name and its checkout's path, until a review of stale docs met them on 2026-10-22. The rule itself was kept only in a machine-local memory.
- **Correction:** When the author states a rule about the record, search the whole tree for what breaks it, in every form a reference takes: a prefix, a bare path, an abbreviation, a line number. Record the rule where the repository enforces it, and bring back what the search finds that needs a decision.
- **Context:** ObjectFlow's design record; `scripts/check-corpus.py` refuses the citation form since 2026-10-23.

### A planted defect that survives marks a case no test reaches
- **Pattern:** On 2026-10-24, building ADR-0229, a planted defect that carried a moved object's old admissions survived every test, and looked equivalent: the test's target had no invariant of the old one's name, so the faulty rule gave the same answer. Given a target invariant of that name, the test failed with no defect planted: the install admitted the target's violation and then discharged it on the same event, leaving a violation nobody admitted.
- **Correction:** Before judging a surviving planted defect equivalent, write the case in which it would change the outcome, and run that case on the code as it stands.
- **Context:** Planted defects against any rule of the engine; the core's publish tests (`publish.rs`).

### A decision that ends an invariant needs every reader of it re-checked
- **Pattern:** ADR-0229 let an object change its type, and a move reach a type another module declared. Four sites still read as if neither could happen, each found after the feature was built and passed its tests: the move's rules judged against the moving module's own previous text; the erasure's walks reading each step under the object's type now; the install judging what a target newly marks personal against the old version's type of the target's name; and the referent check run only for objects that moved, so a mapping's own references went unchecked. The 0.6.0 review and the walk's probe found them on 2026-10-25, each reproduced before its fix.
- **Correction:** When a decision ends an invariant the code relies on, list every site that reads it before building, here each lookup of an object's type in an earlier version and each check scoped to one module's previous text, and give each a test in which the invariant does not hold.
- **Context:** The core's publish, erasure and checker (`publish.rs`, `request.rs`, `store.rs`, `check/migration.rs`) and the reference runner, for any change to what an object, a type or a module can become.

### A grep for a stale claim finds the note that corrected it
- **Pattern:** Asked what was left after 0.6.0, I grepped `DESIGN.md` for two of a review brief's stale phrases, found both, and reported them as still contradicting the build. Each hit was the correction note quoting it, "*(Corrected 2026-10-22: this said …)*", and all ten of the brief's places had been corrected that day (`15e7658`); the brief and its TODO item had not been updated to say so.
- **Correction:** Read the whole line a stale phrase is found on before reporting it: a hit inside a "Corrected …: this said" or "Retracted …" note is the fix, not the defect. Where a correction lands, update the brief or TODO item that asked for it in the same commit.
- **Context:** This repository's docs, which correct a published claim in place by quoting what it said (`~/.claude/CLAUDE.md` Section 6), so the old wording stays greppable.

### A reply drafted from an issue read once misses the comments after it
- **Pattern:** For issue #41 the issue was read at 11:18 UTC on 2026-10-25, and its filer commented at 11:19 with a second half: a backfill rewriting a held value gives the notice a fill gives. The work, ADR-0230 and the reply were all built from the first read; the reply, approved to post once 0.7.0 was out, would have closed the issue over two unanswered suggestions. It was caught only because the thread was read again before posting, and the rewrite reproduced on the published 0.7.0.
- **Correction:** Read the issue's comments again before deciding its scope, and again before posting a reply or closing it (`gh issue view <n> --json comments,updatedAt`). A comment newer than the draft goes back to the author with the draft, even where the draft was approved.
- **Context:** Work on this repository's GitHub issues, which their filers extend in comments while the work is under way.

### A follow-up read from one function states its consequence only once its input is traced
- **Pattern:** Building #42 on 2026-10-26, TODO.md recorded that the Flow Studio's publish is refused `example_not_run` for a version whose examples start at the version before, since `draftVersion` carries no files. The function was read; what feeds it was not. The page drafts a module's bundle, which holds no examples file, so its dry run runs no example and refuses nothing. The claim reached the author's summary before a test that already disproved it was read. A follow-up beside it, the stepper's, was marked "read at the site, not probed", and the probe confirmed it.
- **Correction:** Before recording what a defect does, trace the input of the code read back to its caller, or run it. Where neither was done, say so in the item ("read at the site, not probed"), and state the consequence as a question.
- **Context:** Findings, defects and follow-ups recorded in TODO.md from reading code, above all a consequence for a caller or a user.

### A lone store's latency on an idle machine measures its cores waking
- **Pattern:** Measuring the writer's ceiling on 2026-10-27, PostgreSQL's p95 at 100 writes a second was 76 to 134 ms for one store alone and 22 to 25 ms for each of eight stores at once. Busy loops at nice 19 on every thread cut the lone store's to 25 ms. The machine's CPUs run the `powersave` governor, with idle states down to C10, and each of a write's round trips to the database can wait on a core waking. A ceiling measured on the quiet machine read as the writer's own until the loops ran beside it. The first sweep had also run while another session's tests and a stuck hook loaded the machine, which the load average at each start did not show.
- **Correction:** Record the CPU other processes take during each run (sampled with `top`, the run's own processes left out), not only the load at its start, and rerun a point taken under load. Where latency falls as load rises, test the machine's idle states before the code: run the same point beside busy loops at nice 19 on every thread, and state the governor with the result.
- **Context:** ObjectFlow's load measurements on the shared i7-8700 (`scripts/profile/load.py`), above all PostgreSQL across a socket; any latency measured at light load on a machine whose cores idle.

### A process run under strace is stopped by its own pid
- **Pattern:** Counting a PostgreSQL write's round trips on 2026-10-27, a one-off script started the service as `strace -o FILE PROG` and ended it with `terminate()` on strace's pid. With `-o FILE PROG`, strace blocks fatal signals (`-I 3`, its man page), so the service ran on and the script waited in `wait()` for two days. Its results printed once the service's own pid was sent SIGTERM. Nothing reported the hang, since a background job notifies only when it exits.
- **Correction:** Stop a traced process by its own pid, strace's child (`/proc/<strace pid>/task/*/children`), then wait on strace. Bound each stage of a long measurement with `timeout`, so a hang ends the stage and says so.
- **Context:** One-off measurements under strace, ObjectFlow's profile scripts among them; any background job whose only signal is its exit.

### Two measurements compared are read with each run's conditions from its own log
- **Pattern:** On 2026-10-30 `write-throughput.md` §6 and `TODO.md` compared writes alone at 100 a second from 32 sessions, failing C5, with "Gate P at 0.9.0, at the same 100 writes a second", passing at 65.6 ms. The rate was assumed from the profile's peak. 0.9.0's Gate P had run scale 1, 50 writes a second from 16 sessions, as its log's first line said. The false gap became a recommendation to trace it. Reading the gate's log also showed that no release since 0.3.0 had run Gate P at scale 2, the month-end peak `audit/cost.md` §3 defines.
- **Correction:** Before comparing two measurements, read each run's conditions from its own output, such as `load.py`'s first two lines (scale, sessions, readers, agents, writes offered), and state them side by side. Complete a record that gives a result without its conditions from its log before citing it.
- **Context:** ObjectFlow's measurements cited across records: Gate P, the writer's ceiling runs, the research docs.

### A run's summary that skips its start hides the start's burst
- **Pattern:** On 2026-10-31 a sampler of Gate P's read pools summarised each run from its 15th second, to leave out the service's start. It showed no read waiting for the analytics pool, and the reports' tail was first put to their own cost. The slowest reports were each run's first: every report reader sends its first read as the load begins, 14 in 1.5 s, and four waited up to 1 s. The service's histogram at the run's end counted those waits; the summary's window had cut them.
- **Correction:** Before trimming a run's start from a summary, read the whole run's count of the same thing, such as the service's own histogram at the end. Keep each answer's start with its duration, so the slowest can be placed in the run.
- **Context:** ObjectFlow's load measurements with `load.py`, whose threads all start together; any summary that discards a run's first seconds.

### A quiet start is not a quiet run
- **Pattern:** On 2026-10-31 each Gate P run began once the load average fell below 1.0, and its result was read as the service's. In two runs of six, reports begun in one 11 s window ran about 1.5 times slower, beside at most two others, with the machine's threads busier over the run (2.8 and 3.0 against about 1.5). In one of them, the system journal showed another workload's image build and container starting mid-run. The same busier runs passed the writes, which the idle runs failed.
- **Correction:** On a shared machine, sample the machine's threads and each process's CPU every second through a measured run, as `load.py` does, and read a slow window or a fast run against it before putting it to the code. Keep each answer's start, so a window can be matched to the samples and the journal (`journalctl --since`).
- **Context:** ObjectFlow's one-off measurement scripts on the development machine, which do not sample. `load.py`, `idle.py` and `throughput.py` sample their runs, and the two gates refuse to decide a shared one (ADR-0235, ADR-0236).

### A push is gated by the full gate, whatever its diff touches
- **Now a rule:** `CLAUDE.md`, *Gates*: every push runs the whole gate on both backends first, a docs-only push included.

### A quotation of Markdown source brings its links into the page
- **Pattern:** A research note quoted a source written in Markdown as written, its links included: a Microsoft Graph page for #55's research, and Jira's OpenAPI descriptions, a link to the anchor `#pagination`, for #57's. Each link became the note's own, and `check-corpus` failed on anchors the note does not have, the second time only in the full gate. A code span did not help: the check reads a link's syntax anywhere on a line.
- **Correction:** Quote a Markdown source as it renders, a link's text without its target, and say so in the note's sources. Run `scripts/check-corpus.py` on a new note before the full gate.
- **Context:** `docs/research/`, and any document that quotes a source given as Markdown.

### A merged page bounded per input is not bounded
- **Pattern:** On 2026-11-02 a page of a group's history read each object's events whole, each to the page's byte limit, and merged them. The page's memory then grew with the group's size, and on PostgreSQL, which fetches a statement's rows whole, with `limit` events an object. `pull_page` already read a page's positions first and its events whole one at a time.
- **Correction:** Before writing a bounded read, read how the store's other bounded reads hold their bound. For a merge of several inputs, read their positions alone, merge them, cut the page, and only then read its items whole.
- **Context:** ObjectFlow's paged reads in `core/crates/objectflow-core/src/store.rs` and `subscription.rs`, on both backends.

### A fix to what an approval carries leaves its dry run's simulation behind
- **Pattern:** On 2026-11-03, #59's fix made a publish's approval carry a renamed derived end's write index, and the core's tests passed on both backends. A test through the Studio's two backends then showed the core's dry run reporting `close` gained by an order whose approval kept it refused. The simulation carries no rename's write index, so the dry run and the approval disagreed, and the same gap let a publish install an invariant violation nobody admitted.
- **Correction:** A publish holds each mapping twice, in its simulation (`publish.rs`) and in its table changes (`store.rs`). When a fix changes what one of them carries, read how the other carries the same value, and test the change through the Studio's tee, which compares the dry run's report with the reference publish's.
- **Context:** ObjectFlow's publish, `publish.rs`'s simulation and `store.rs`'s `install`, and any engine whose dry run is a model of its apply.

### A sandbox of many tables left on the check database stops every sandbox after it
- **Pattern:** On 2026-11-04, a probe of #59's empty copy made PostgreSQL sandboxes of 600 types, about 1,200 tables each, on the check database. Each one's drop failed `53200: out of shared memory`, as did `DROP SCHEMA … CASCADE` by hand and `DROP TABLE` in batches of 100, at the server's default `max_locks_per_transaction` of 64. The orphans stayed, and every later sandbox there failed at its start with `53200`, since a sandbox drops the orphaned ones as it opens. They went only once dropped referencing tables first, 20 a transaction, without `CASCADE`.
- **Correction:** After a probe that makes more than a few hundred tables in a sandbox, count the `sandbox_%` schemas left on the check database, and drop each large one that way before running the suite. A store test failing `53200` as its sandbox opens points at such an orphan, not at the test.
- **Context:** ObjectFlow's PostgreSQL sandboxes (`db.rs`, `drop_orphaned_sandboxes`) on `scripts/setup/postgres-check-db`.

### A wider variant on a type a deep recursion returns overflows the test thread first
- **Pattern:** On 2026-11-04 `Ty::Record(String, Obj)` was added to the checker's `Ty`, which `Typing::of` returns through every frame of its recursion over an expression. The enum grew from about 32 bytes to 56, and the checker oracle's test thread, with Rust's default 2 MiB stack, overflowed on a plant the service's threads checked without trouble. With `RUST_MIN_STACK` raised the same run passed, so it was depth, not a loop.
- **Correction:** Box a large payload on a type a deep recursion holds in each frame, `Record(Box<(String, Obj)>)`, so the type stays as small as its other variants. A stack overflow that a larger `RUST_MIN_STACK` cures is a frame grown, to be found in the types the recursion returns and holds, and in the locals of its match's arms. On 2026-11-14, building #96, `add_months`'s typing written inline in `of()`, two typed arguments and two messages, overflowed the oracle again; moved to an `#[inline(never)]` method, `months_moved`, it passed. Type a new function in a method of its own, and run `tests/checker_oracle.rs` after any change to `of()`. On 2026-11-15, building #97, one more arm calling such a method, for `whole` and `is_whole`, overflowed it again, and passed with `RUST_MIN_STACK` at 4 MiB; typing `length`, `trim`, `add_months`, `whole` and `is_whole` in one method, `typed_function`, through a single arm of `of()`, passed on the default stack. Add a function to that method, never an arm of its own. On 2026-11-18, teaching the typer an object's rows, `intervals(m)`'s rows built with `format!` in `of()` and a row's member read there overflowed it again; moved to `spans_of` and `Typing::row_member`, it passed. On 2026-11-21, building #102, two `format!` branches added to `check/names.rs`'s `name_errors`, which recurses no deeper itself, overflowed it again on the default stack and passed with `RUST_MIN_STACK` raised; moved to `#[inline(never)]` helpers, `untaken_read` and `unbounded_limit`, it passed. A large frame above the recursion takes its headroom as surely as one inside it. On 2026-12-03, building ADR-0295, a follow's where typed inline in `expression_type_errors`, a `format!` and a `serde_json::Map` per clause, overflowed it again; moved to the `#[inline(never)]` `follow_where_types`, it passed.
- **Context:** The core's checker (`check/names.rs`), and any recursive Rust code tested on cargo's default test threads.

### A mutant runner that reads "failed" counts "0 failed" as caught
- **Pattern:** On 2026-11-12, planting defects for #85, the runner judged a mutant caught where any output line held " failed". cargo's summary of a passing run reads "1 passed; 0 failed", so a mutant of the core model's `taken_by` generator was reported caught while the test it ran passed. Its test had no actor of the one kind a member hid, so no assertion reached the defect.
- **Correction:** Judge a mutant caught on a failure count above zero (`[1-9]\d* failed`), cargo's "test result: FAILED", or the plant runner's own "NOT", and print the line that decided it. Count a non-zero exit with none of these as caught too, naming its last line: a plant that raises prints no "NOT", and a runner reading text alone reported #89's C6 survived where its plant had raised. Read each caught mutant's deciding line before counting it. A test of a hidden name needs the case the name hides: here, an actor of the hidden kind. Run the clean check first and plant nothing unless it passes: on 2026-11-18 the oracle overflowed its stack on the clean change, the run went on, and five core mutants were counted caught on that same overflow. A stack overflow or a build error is no result, never a catch.
- **Context:** Planted-defect runs over cargo, pytest and `check-flows.py`'s plants in this repository.
- **Also (2026-10-06):** a mutant that does not build tests nothing, though its run reads as caught ("2 failed, 5 errors in 0.52s"). Build the mutant first, and read the assertion line it fails; a run far faster than the passing one is the sign.

### A function inserted by anchoring on another's signature takes that function's doc comment and attributes
- **Pattern:** On 2026-11-12, building #89, a script inserted `history_pair_errors` directly before the text `pub fn migration_pair_errors(`. The doc comment and `#[allow(clippy::too_many_arguments)]` above that signature then sat above the new function, and clippy refused the old one for its eight arguments. A doc comment moved so raises no warning at all.
- **Correction:** Anchor an insertion on the preceding item's closing brace, or on the doc comment's first line, never on a signature. After a scripted insertion, read the lines above each function it touched.
- **Recurred** 2026-12-10, adding D723's test before `fn a_loop_writes_no_erased_value_again`: the new test took that test's doc comment and `#[test]`, and was caught reading the diff before the commit.
- **Context:** Scripted edits to Rust and Python sources in this repository.

### A step 5 test meant to pass the bound shrinks under it when it reads required values
- **Pattern:** On 2026-11-16, building ADR-0280, a self-test meant to show six rules `k<n> > 0 or item.f<n>` past 4,096 cases when joined read six required `int` attributes. A planted defect joining them was not caught: `fixed` drops each case where a required value is absent, so each rule kept three cases, and 3⁶ = 729 stayed within the bound.
- **Correction:** A step 5 test that must expand past the bound reads optional values or opaque parts, whose cases nothing drops. Count its cases after `fixed`, not from the expression, and confirm a planted defect turns the answer.
- **Context:** `scripts/flowlogic.py`'s self-test and its mirror in `check/logic.rs`.

### A plant command written for bash and run by sh tested nothing it was meant to
- **Pattern:** On 2026-11-21, building #103, a plant runner ran each command with Python's `subprocess.run(…, shell=True)`, which is `/bin/sh`. The command read `${PIPESTATUS[0]}`, which `sh` refuses as a bad substitution, so it exited 2 before the Studio's test in it ran. Eight plants read as caught, on the first half of the command alone, and four as surviving, which only that test could catch.
- **Correction:** Run a plant's command with the shell its syntax is written for, `["bash", "-c", "set -o pipefail; " + cmd]`, and read the deciding line of every plant, caught or not, before counting it: a status of 2 from a test command is the shell's, not the test's.
- **Context:** Planted-defect runs over cargo, pytest and the plant runners in this repository.

### A test of a dead branch may assert a live one too
- **Pattern:** The cleanup of 2026-11-22 deleted `a_dry_run_reads_under_a_deadline_of_its_own` with the dead branch it called. An audit had said it tested only that branch. Half of its assertions held a live path, the read timeout a heavy read is given.
- **Correction:** Before deleting a test with dead code, read every assertion. Keep any assertion that holds live code, as its own test.
- **Context:** Dead-code removal, in any language.

### A comment that narrates the defect it fixed is history, not a comment
- **Pattern:** Comments across the core, the service and the scripts carried clauses such as "where it answered 500 …", describing the behaviour before a fix. The cleanup of 2026-11-22 removed several hundred of them.
- **Correction:** A comment states what the code does now, with a pointer to the defect, review or ADR that holds the history. Some reasons are constraints a maintainer could break. State those in the present tense, as what would happen, for example "since reading the type whole holds the writer".
- **Context:** Every comment and doc comment in the repository.

### The release scripts stop the check database when they finish
- **Pattern:** On 2026-11-24, the full gate before 0.32.1's release record was pushed ran right after `scripts/release/verify`. Verify stops `objectflow-check-db` as it ends (`scripts/release/verify:64`), as the release gate does (`scripts/release/gate:138`), and stopping removes the container. The gate's PostgreSQL lane failed 373 tests in 47 s against no database.
- **Correction:** After `scripts/release/gate` or `scripts/release/verify`, run `scripts/setup/postgres-check-db` before the next `scripts/check-all`. Read a PostgreSQL lane that fails hundreds of tests in seconds as a missing database first.
- **Context:** ObjectFlow's release procedure, `core/README.md`'s *Releases*.

### A judgment of the whole library, made again for every request
- **Pattern:** Each request's digest read the names the library marks personal from `personal_names`, which judges every input of every transition. 0.32.0's #103 fixes added a hop to each judgment that tested every type for each composite part, so each request paid about fifteen times what it had. A dry run, which runs every example's requests, took twice as long on a library with composite parts (D706, issue #116). The fixes were tested for what they judged, and nobody counted how often the judgment ran.
- **Correction:** Before making a function of the library dearer, count its callers' calls on a dry run (callgrind's caller tree gives them). Compute what depends on the library alone once a library, as `PersonalMemo` does, and start it again where the library changes after its load.
- **Context:** The core's functions taking `&Library` on the request path; any judgment over a declaration that a hot path calls.

### A decision record drafted from memory drifts from the recommendation the author decided
- **Pattern:** The author decided a set of recommendations put in conversation ("go with your recommendations"), among them "evaluate `where` once per clause when the clause starts" and "an unmatched follower's refusal names the follow". Drafting ADR-0295, the record fixed the selection once per reference and refused with `unavailable`, naming no follow, and its rejected alternatives rejected what had been approved. Only the specialist look caught it, by finding that the per-reference selection changed what two clauses do today.
- **Correction:** Before writing a decided record, copy each recommendation as it was put, word for word, and check each decision against it. A change found worth making after the decision is a question for the author, or a decision settled in advance under the author's direction and said so in the status, never a silent rewrite.
- **Context:** Any ADR recording what the author decided on recommendations put in a session.

### The flow checker run by the system Python gives findings the gate does not
- **Pattern:** `python3 scripts/check-flows.py` on a machine without `scripts/.venv` used jsonschema 4.26, whose schema messages differ ("[] should be non-empty"), so two plants missed and the self-test failed for no change of the tree.
- **Correction:** Run the repository's scripts with `scripts/.venv/bin/python`, built by `scripts/setup/python-env` from the pinned requirements, as `scripts/check-all` does; on a new machine build it before reading any checker's result.
- **Context:** `scripts/check-flows.py` and every script `scripts/check-all` runs with `$PY`.
- **Recurred 2026-12-08, in the venv itself:** on a new machine `scripts/.venv`, built as the correction says, failed `check-flows` "NOT current" with no change to the tree. `python-env` pins the packages, not the interpreter, and the machine's Python 3.12 inlines comprehensions (PEP 709), which changed the labels the checker took from its caller's frame. Its labels now name no frame a Python version decides. Where a checker's output differs on a new machine, run it under CI's Python too (`setup-python`, 3.10) before reading the difference as the tree's.

### saphyr-parser's event spans are not its tokens' extents
- **Pattern:** Fixing D710 on 2026-12-10, the core's loader took a block sequence's column from its `SequenceStart` span to find a block scalar's indentation, and refused `a:\n- |\n \tb`, which PyYAML reads. An indentless sequence's span begins past its first `-`, at the next token, on the next line where the item starts there. A quoted scalar's span runs on past its closing quote over the blanks and comment after it, and a tagged scalar's begins at its tag.
- **Correction:** Before reading a position from saphyr-parser's spans beyond a node's line, probe the shapes that differ: an indentless sequence, a tag, a trailing comment, a null. Prefer what the text itself shows, as `Tabs::quoted` finds the closing quote, and the parser's own decisions, as where it ends a block scalar, to recomputing them from a span.
- **Context:** The core's YAML loader, `yaml.rs`; saphyr-parser 0.4.1.

### A tool's `\u` escape lands in a file as the character itself
- **Pattern:** Fixing D711 on 2026-12-10, a Python string written through an editing or shell tool as `"\r\n\x85\u2028\u2029"` reached `check-flows.py` with U+2028 and U+2029 as the characters, invisible, while `\x85` stayed an escape: the tool parameters read `\uXXXX` as JSON does. Python ran it alike, so no check failed; `grep -P '[\x{2028}\x{2029}]'` on the file found it.
- **Correction:** Build such an escape in a script from `chr(92)`, never typing `\u` into a tool's parameter, and check the diff for non-ASCII after the edit: `git diff | grep -P '[^\x00-\x7F]'`. Rust's `\u{…}` is not read so, and is safe.
- **Context:** Writing any file of the repository through Claude Code's editing or shell tools, `check-flows.py` above all, which names many characters by escape.

### A privacy gate keyed by how a name is spelt, or a limit that backstopped one
- **Pattern:** Fixing D713 to D730 on 2026-12-10, an automated review of each privacy fix found a path past it four times. The person gate built its key from the metric's name as the request wrote it, so `passes` or `Job . passes` matched no mark. Relaxing the hop count to ADR-0147's (D720) let a metric over transitions read a personal name, which the old count had refused only by accident, because the personal check ran for metrics over objects alone (D730). Its fix, and D721's marking, each first followed paths by their spelling, and missed `t.held(engineer).name`, a span's `.value` and a many-valued reference.
- **Correction:** A gate on personal data resolves what an expression reaches, its type and its members, and keys on that, never on the text written. Before relaxing a structural limit, find every check of the same data the limit stood in front of, and run each over the paths the relaxation admits. After a fix to such a gate, plant every form a path can take: the row's object or subject, a call such as `held`, a span's value, a set.
- **Context:** The checkers' and the core's personal-data gates: `page_as`'s bind gate, `person_dimensions`, the metric personal check (`check/names.rs`, `check-flows.py`), check 56.

### A path built to reach what an erasure reaches, re-deriving the erasure's judgements
- **Pattern:** Building D715 and D741 on 2026-12-11, a publish's redaction and an erasure's reach of proposals on other objects were each written to reach "what an erasure would", with judgements of their own: an input personal by the new transition alone, an event walked only with the attributes it wrote, a list judged whole, the installed version's type and names alone. An automated review found a gap after each fix, six rounds in all: a hop-only input, a list's fields, a copy on another object and its lookup key, an earlier version's moved type and renamed attribute, a creation's members and a loop's item.
- **Correction:** Before writing such a path, list every judgement the erasure applies to the same data — its walks (`caller_taint`, `walk_down`), `entry_fields_personal`, `input_personal_then`, `object_type_then`, `named_under`, the external index — and call each of them, with the version each event was written under, rather than a narrower check of one's own. Plant one case per judgement before calling the path done.
- **Context:** The core's erasure (`request.rs`) and anything completing or extending one: a publish's redaction (`store.rs`, `install`), a proposal's reach, an import's refresh.

### A change that deletes was tested only for what it must take
- **Pattern:** D715's erasure of proposals was hardened over four review rounds on 2026-12-11, each asking what it failed to reach, and each answered by reaching more; "what is unclear is redacted (fail closed)" went in with one. Every test held one person. Nobody asked whose else it took, so it reached `main`, the full gate passing, emptying every customer's proposals once a version renamed a reference (D746), which the author had rejected in deciding it. A probe of two people found it in a minute, when asked whether to release.
- **Correction:** Test a deletion with a bystander in every case: a second owner of the same shape, linked to the first where it can be, whose data must be found unchanged. Failing closed for privacy fails open for data loss, so where a rule cannot be read, say which loss it takes and whether it can be undone, and bring back one the author's decision did not cover. Read a run of reviews that all push one way as a question no one is asking.
- **Context:** Erasure, a publish's redaction, retention and pruning: anything whose write cannot be undone.

### A helper found wrong for one caller was written again beside it
- **Pattern:** D745 found `World::named_under` wrong for an object since moved, and its fix gave the one caller in hand a right one of its own, its comment saying the other "reads one type throughout". Its other callers kept the wrong one, the erasure's own walks and the export among them, as 0.34.0 does: a person's value outlived their erasure (D749). Found 2026-12-11 only because a test of another fix moved an object.
- **Correction:** When a shared helper gives a caller a wrong answer, list its other callers and probe one before writing a second helper. Fix it where it is, or say in the register why each other caller is right to keep it. A comment noting how the old one differs is the sign.
- **Context:** Any core helper with more than one caller; `flowrun.py`'s twin of it.

### An erasure tested where its fix wrote, not where a value can be
- **Pattern:** D745 to D752's tests each read the place its fix wrote: the row, the event, the attribute renamed. A search of every column for the erased value, after each thing a version can do, then found D753 to D758 on 2026-12-11: index rows, kept columns, set tables and a correction's record still held it. Probing what a version adds, by comparing a dry run's rules with the installed store, found D761 and D762 the same day. A mutation run of each fix's lines found cases no test held.
- **Correction:** Test an erasure by searching every column of the store for the value (the `stored` helper in `publish.rs`'s tests), after each version change: drop, retype, rename, move, correct, add again. Judge a publish's rules over what the installed store then holds, not over the simulation. Before calling a fix held, break each of its lines in turn and see a test fail.
- **Context:** The core's erasure and a publish's redaction (`request.rs`, `store.rs`), and the reference runner's twins.
- **Also (2026-10-24):** when the record gains a place a value is copied to, such as ADR-0209's `wrote`, test its erasure under a version that unmarked, dropped and retyped the attribute.

### What a part of a request broke, judged by what a rule reads
- **Pattern:** An erasure admitted a failing rule because the rule read what the erasure took. A rule that read the erased person and that the erasure's own effect broke was admitted too, an ungated write (F2). D759 widened what counts as read, and so widened the bypass (D765).
- **Correction:** Decide whether one part of a request broke a rule by judging the rule again with that part undone, every other write kept. Record what the part takes at the moment it takes it: values from before the request would undo the request's later writes too.
- **Context:** Any admission that names a cause: an erasure's, a publish's redaction (`request.rs`, `failing_unredacted`; `flowrun.py`'s twin).
