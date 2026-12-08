# ADR-0298: The gates' bounds are held on their machine, and each release is read beside the one before

- **Status:** **Decided** 2026-12-08 under the author's direction ("go with your recommendations"), on the four recommendations put the same day with 0.33.1's two baselines on the gates' machine. Decisions 1 and 2 are the fourth recommendation, and decision 3 the third. The first, Gate P reporting how often the service gave memory back, is built (`scripts/profile/load.py`). The second, 0.34.0 not held for the memory fix, is recorded in `TODO.md`, *F. The release gate*. Decision 2's margins are set from the runs as the recommendation put them, twice the largest difference between runs, with a floor of 10% that the recommendation did not name (*Decision*, 2).
- **Date:** 2026-12-08
- **Supersedes in part:** ADR-0204 §1's hardware line, the i7-8700 as the reference machine, which now names the gates' machine
- **Refines:** ADR-0297 — decision 3's question, what the two kinds of core do to the figures, closed; and the question its consequences put on the reference machine, decided here
- **Relates to:** ADR-0187 decision 2 (memory given back after a request of 0.5 s, the finding in `TODO.md`, *F*); ADR-0235 and ADR-0236 (a run that other work shared is not decided); ADR-0258 (the three changes it left undecided); ADR-0287 (the wait for a quiet machine); `PRD.md` C5; `design/audit/cost.md` §3; `TODO.md`, *F. The release gate*

## Context

ADR-0297 moved Gates P and I to an MS-02 Ultra after the i7-8700 stopped working, and measured the published 0.33.1 there first. It left two questions to the author once that baseline showed how far runs vary. ADR-0204 §1 names the i7-8700 as the reference machine of the profile each release is held to: C5's bounds at the 95th percentile, 100 ms for a request or a read of one object and 1 s for a metric read, and Gate P's bound on the service's resident memory, 8192 MiB. And ADR-0297 decision 3 left open what the machine's two kinds of core do to the figures.

0.33.1 was measured on the new machine three times on 2026-12-08: both gates on both backends at 09:36 and again at 14:39, and Gate P at scale 2 on SQLite once more at 23:04. Every run passed, each decided at its first attempt. Its latencies are 0.12 to 0.83 times 0.33.1's on the i7-8700, and its slowest metric's p95 at most 550 ms, where the i7-8700 reached 802 ms. Between runs of the same gate, the larger figure over the smaller differed by at most:

| Figure | Largest difference | Where |
|---|---|---|
| Gate I's slowest median | 0.7% | PostgreSQL |
| Gate P's slowest metric, p95 | 10.0% | scale 2, SQLite, the third run |
| Gate P's writes, p95 | 16.9% | scale 2, SQLite, the third run |
| Gate P's reads of one object, p95 | 17.5% | scale 1, PostgreSQL, 4.7 against 4.0 ms |
| Gate P's worklist, p95 | 5.5% | scale 2, SQLite |
| Gate P's peak resident memory | 12.9% | scale 2, PostgreSQL |

The third run widened two of these, from 3.1% and 6.4% between the first two: two runs are too few to set a margin from alone.

ADR-0258 named the cost of a faster machine: Gate P's bounds are absolute, so a regression can grow further under them before one is reached.

## Decision

1. **The reference machine of ADR-0204 §1 is the gates' machine ADR-0297 names, and the bounds stay as they are.** A release passes or fails Gates P and I on the bounds alone, as before. They state C5's promise to a deployment, which does not depend on the machine that measures it. From 0.34.0, a bound passed on the gates' machine is passed on the reference.
2. **Each release's figures are read beside the release before's on the same machine.** The release record in `TODO.md`, *F*, gives each figure it records beside the release before's on the gates' machine, the higher where that release has more than one run. It flags any figure that is higher by more than its margin. A margin is twice the largest difference between 0.33.1's runs on this machine for figures of its kind, and at least 10%:
   - Gate I's slowest median, on each backend: 10%;
   - Gate P's slowest metric, p95: 20%;
   - Gate P's writes, p95: 34%;
   - Gate P's reads of one object, p95: 35%;
   - Gate P's worklist, p95: 11%;
   - Gate P's peak resident memory: 26%.

   A flag does not fail the gate. The record says what was looked into and what raised the figure, and the flag is put to the author with the cut. A figure lower than the release before's is not flagged. The floor stands because two runs of Gate I differed by 0.7%, and a third run of Gate P showed that two runs understate how far runs vary.
3. **ADR-0297 decision 3 stands, and its question closes.** The service is not pinned to either kind of core, and the governor stays as installed. Two runs of every gate agreed within 3.1% on the figures nearest their bounds, the slowest metric and Gate I's slowest median, before the third run put one of them at 10%. Decision 2's margins absorb that spread. The question reopens if a flag is found that the release's changes do not explain.

## Alternatives rejected

- **The bounds scaled to the machine's speed.** A bound is C5's promise to a deployment, and the deployment's machine is not the gate's. The ratios to the i7-8700, 0.12 to 0.83, are not one factor that could scale them.
- **The i7-8700 kept as the reference, a bound passed here recorded as passed on this machine only.** The i7-8700 no longer runs, so no release could ever be held to it again.
- **A flag failing the gate.** Margins set from three runs at most would stop releases on the noise between runs. The bounds remain what fails.
- **The release before run again beside each release, in the same session.** It is one of the three changes ADR-0258 left undecided, and it stays so. It would add about an hour to every gate. Two baselines five hours apart agreed within decision 2's margins, so the recorded figures serve.

## Consequences

- ADR-0204's header names this record on its partial-supersession line, and ADR-0297's on its refinement line. ADR-0297's interim reading, a bound passed here recorded as passed on this machine only, ends with 0.34.0's gate.
- 0.34.0's gate is read beside 0.33.1's three runs on this machine, the higher of them for each figure. Its record in `TODO.md` gives each comparison and names any flag.
- The comparison is made by whoever records the release, from the gates' logs. A script that makes it is not decided here.
- The peak resident memory moves with how often the service gives back what it freed, which waits on a request of 0.5 s (ADR-0187 decision 2, the finding in `TODO.md`, *F*). Its margin is set from runs that gave back almost nothing. A fix that gives back more lowers the figure, which is not flagged.
- 1.0.0's soak at ADR-0204 §1's profile runs on the gates' machine.
- Should the gates' machine change again, its successor's baseline comes first, as ADR-0297 says, and its own runs set the margins anew.
