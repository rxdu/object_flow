# ADR-0297: Gates P and I move to the machine that replaced theirs, measured first by the release before

- **Status:** **Decided** 2026-12-08 under the author's direction ("go with your recommendations"), on the recommendation put the same day once the author reported that the i7-8700 had stopped working: decisions 1 to 4 as put. ADR-0204 §1's reference machine, found while writing this record, is put to the author with the baseline and not decided here (*Consequences*).
- **Date:** 2026-12-08
- **Supersedes:** ADR-0258 decision 1 (the i7-8700 as the gates' machine), and its decision 2 where it moved development off the gates' machine; that decision's rule, no other work beside a gate, stands
- **Refined by:** ADR-0298 — decision 3's question closed, the service still not pinned; and the question the consequences put on ADR-0204 §1 decided: the gates' machine is the reference, its bounds unchanged, and each release is read beside the one before
- **Relates to:** ADR-0204 §1 (the reference machine); ADR-0214 decision 2 (a release's gates); ADR-0235 and ADR-0236 (a run that other work shared is not decided); ADR-0287 (the wait for a quiet machine); `design/audit/cost.md` §3 (Gates P and I); `core/README.md`, *Releases*; `scripts/release/gate`, `scripts/release/gates`, `scripts/release/published`

## Context

ADR-0258 kept Gates P and I on one machine, an i7-8700 of 6 cores and 12 threads, NVMe and 31 GiB, with PostgreSQL in Docker beside the service, and moved development off it. Every figure from 0.3.0 to 0.33.1 was measured there. On 2026-12-08 the author reported that it had stopped working, with 0.34.0 built on `main` and its gate still to run (`TODO.md`, *F. The release gate*).

The author works on its replacement, a Minisforum MS-02 Ultra: an Intel Core Ultra 5 235HX of 14 cores and 14 threads, no core running two, of two kinds. CPUs 0 to 5 are performance cores, each with an L2 of its own, and CPUs 6 to 13 efficiency cores, sharing an L2 in two modules of four; the kernel reports their highest frequencies as 6.4 and 6.3 GHz. 31 GiB, a Samsung 980 PRO NVMe holding the root filesystem and Docker's, Ubuntu 24.04.5 on Linux 6.8.0-155, the `intel_pstate` governor `powersave` with the energy preference `balance_performance`, as installed, and Docker 29.10.1.

ADR-0258 named what a change of machine asks first: "the published previous release's Gates P and I on the new machine, recorded with its hardware". It rejected the gates on the development computer for two reasons. Gate P's bounds are absolute, so a faster machine hides a regression under them and a slower one fails with no change to the code; and that computer also ran the application, so its runs would often be undecided.

## Decision

1. **Gates P and I move to the MS-02 Ultra above.** A release's gate runs there, with `scripts/release/gate`.
2. **Its baseline comes first.** Before 0.34.0's gate, the published 0.33.1's Gates P and I run on this machine: its archive fetched and checked by `scripts/release/published`, and its binary measured by `scripts/release/gates` on both backends, each run decided as ADR-0235, ADR-0236 and ADR-0287 decide one. The figures go in `TODO.md`, *F. The release gate*, with the hardware above. 0.34.0's figures are compared with them, not with 0.33.1's on the i7-8700.
3. **The service runs as the machine is.** It is not pinned to cores, as ADR-0235 decided, since `operate.md` sets no CPU affinity, and the governor stays as installed. What the two kinds of core do to the figures is not decided here: it is put to the author once the baseline shows how far its runs vary.
4. **Development runs on this machine too, and nothing runs beside a gate.** ADR-0258 decision 2's rule stands: while a gate runs, the machine runs no other work, no other project's tests, builds or containers, and no other agent session doing heavy work. The quiet-machine wait (ADR-0287) and the sampler (ADR-0235, ADR-0236) remain the record that it was quiet.

## Alternatives rejected

- **Holding the gate for the i7-8700.** It stopped working, and no date for its return is known; 0.34.0 and every release after it would wait on hardware.
- **Comparing this machine's figures with the i7-8700's.** A difference between the two would be the machines', not the release's; ADR-0258 refused it in advance, asking for the baseline first.
- **The service pinned to the performance cores.** ADR-0235 rejected pinning: the gate would measure a host `operate.md` does not describe.

## Consequences

- `CLAUDE.md` points here for the gates' machine, and `TODO.md`'s 0.34.0 items name the baseline before the gate.
- ADR-0258's second reason against the gates on a development computer is met by decision 4's rule, kept by the wait and the sampler. Its first is met for the comparison between releases by decision 2, and not for Gate P's absolute bounds: see the next point.
- **Put to the author once the baseline is measured, not decided here:** ADR-0204 §1 names the i7-8700 as the reference machine of the profile Gate P holds each release to. With the baseline beside 0.33.1's figures on the i7-8700, the author decides whether the reference moves to this machine, or how its bounds are read here. Until then, a bound passed here is recorded as passed on this machine, not on the reference.
- The three changes ADR-0258 left undecided stay so: each release measured beside the previous one in the same session, runs longer than 150 s, and a fixed CPU frequency.
- Should this machine change in its turn, its successor's baseline comes first, as here.
