# ADR-0305: A standard metric's change that only lets a guard answer re-records no flow

- **Status:** **Accepted** by the author, 2026-12-15 ("go with your recommendation"), on the recommendation put the same day while cutting 0.36.0: decisions 1, 2 and 4 as put. Decision 3, D768's fix found writing this record, was accepted in advance under the author's direction of 2026-09-28 as a confident recommendation, and confirmed by the author the same day ("keep the fingerprint fix").
- **Date:** 2026-12-15
- **Refines:** ADR-0177 decision 6 (step 3 of `storage-schema.md` §12, not built)
- **Relates to:** `storage-schema.md` §12; `DESIGN.md` §5.9; ADR-0303 decision 4 (the standard metrics' windows); ADR-0147 and ADR-0105 (the built-ins change only through a reported, recorded act); D719; D768

## Context

`storage-schema.md` §12 step 3 has an upgrade whose release changes the built-ins, its built-in types and standard metrics, check the installed flows against the new ones and record them as the next version. ADR-0177 decision 6 left that step unbuilt: no release yet changed the built-ins, and one that says it does is refused by the upgrade until the step is built with the first such release.

Two releases changed a standard metric's definition without saying so. 0.35.0 gave four of them the `version` dimension §6.11 gives them (D719). 0.36.0 gives sixteen a `window on` (ADR-0303 decision 4). Each step said "nothing in the store's own tables or its built-ins". A test holds the registry's last fingerprint to the core's, and the fingerprint digested each standard metric's name and not its definition, so neither change failed it (D768).

What 0.36.0's change does to an installed flow, measured 2026-12-15 on a sandbox: a guard `metric(Ticket.refusals, transition := "open", over last 30 days) < 1` answers each request it guards `not_run` on the published 0.35.1, "a window on a metric with no time dimension". On the 0.36.0 build it decides, refusing by its condition. A guard reading a standard metric with no `over last` reads the same rows as before, so it decides alike. A read is no part of a flow. What a guard binding D719's `version` did before 0.35.0 was not run; that it answered `not_run`, as a dimension the metric lacked, is inferred.

## Decision

1. **A release whose standard metrics change only so that a guard reading one answers where the release before answered it `not_run`, such as a window or a dimension a standard metric gains, re-records no flow.** Its step names the change in its `changes`, which the upgrade and its dry run report, records the release alone, and is marked `builtins_changed: false`. No installed flow loses a decision it made: each guard that decided before decides alike, and one that answered `not_run` decides by its rule as written.
2. **Any other change of a built-in type or a standard metric's definition is a change of the built-ins**, marked `builtins_changed: true` and refused by the upgrade until §12 step 3 is built, as ADR-0177 decision 6 has it.
3. **The fingerprint digests each standard metric's definition beside its name**, the assignment metrics' included, so a release changing one fails the test holding the registry, and its step says which kind of change it makes (D768).
4. **0.35.0's step names D719's change**, so an upgrade through it reports it, and its `CHANGELOG.md` entry carries a one-line correction pointing to D768.

## Alternatives rejected

- **Build §12 step 3 first, as ADR-0177 decision 6 has it.** It is exact, re-checking and re-recording every installed flow, but days of work that would hold 0.36.0 back. It buys nothing for these changes, since each guard they change answered `not_run` before.
- **Mark 0.36.0 `builtins_changed: true`.** The upgrade then refuses every store, so no deployment could take 0.36.0.
- **Window the standard metrics for reads, and keep a guard's `over last` on one answering `not_run`.** One declaration would then read two ways. Check 56 now accepts `over last` on a standard metric that windows (D767), so it would accept a guard the engine never decides.

## Consequences

- 0.36.0's step records the release alone, its `changes` naming the windows and that it re-records no flow. Its fingerprint is new, since the digest now covers the definitions.
- `storage-schema.md` §12 and `DESIGN.md` §5.9 say which changes of a standard metric re-record no flow.
- §12 step 3 stays unbuilt, to be built with the first release that changes the built-ins otherwise.
