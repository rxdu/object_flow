# ADR-0303: Diagnostics name their parts, a wait is measured as time in state is, and the standard metrics are windowed

- **Status:** **Decided** 2026-12-14, accepted in advance under the author's direction of 2026-09-28 as a confident recommendation, addressing issue #141 at the author's word ("address the two open issues").
- **Date:** 2026-12-14
- **Refines:** ADR-0160 decision 1 (what each kind of diagnostic lists, and how it groups the attempt rows); `declaration-syntax.md` §6.11 (the standard metrics, which declared no `window on`)
- **Relates to:** issue #141; ADR-0085 (diagnostics), ADR-0098 and ADR-0101 (the standard metrics), ADR-0139 and ADR-0147 (a window, and `over` refused on a metric that declares none), ADR-0214 (a release before 1.0.0 may change `/v1`); D766 and D767, found with it

## Context

Issue #141, filed 2026-12-12 at 0.33.1, reported three gaps met building a reading on `diagnostics(type, window)`. Each was reproduced on 0.35.1 on a sample of our own: a ticket type with a deny guard, a warn guard and a final state.

- **A `top_refusal` row's `subject` joins its parts in one string no document describes**, `"small, self_serviceable, human"`: the clause, the remedy and the kind of actor. A refusal naming no clause puts its verdict in the clause's place, `"unknown_transition, self_serviceable, human"`. The row names no transition, so one clause refusing two transitions is one row. `top_flag` and `would_be_refusal` name the clause alone. `label_by_state` joins a label and a state the same way. `library-api.md` §5 says only that the subject is "the transition, state, clause, label or assignee it concerns".
- **`longest_wait` lists a final state**, `DONE` at 10 days, its median growing with the clock, where the standard metric `time_in_state` answers `null` for it. `diagnostics.rs` measured each interval as its exit less its entry, a current one running to now. `time_in_state` reads `.duration`, which gives no duration to the span of the closed or terminal state an object is in now (`declaration-syntax.md` §6.9, ADR-0147).
- **No standard metric can be read over a window ending now.** `metric` of `Ticket.refusals` with `over` is refused `no_window`, since no standard metric declares `window on` (ADR-0147 refuses `over` on a metric that declares none). A filter is the other way, and `a.day >= date(now) - 30 days` is refused `malformed_filter`: a metric's filter refuses every function call, a defect of its own (D766). A guard's `over last` on a standard metric passes both checkers and then fails each request with `not run` (D767).

ADR-0160 decided what each kind lists and in what order, and said nothing of how a subject is written. ADR-0147 decided that `over` on a metric declaring no `window on` is refused, and nothing of which metrics declare one. `declaration-syntax.md` §6.11's standard metrics declare none, though most have a time their rows carry and their week or month dimension reads.

How proven systems do it: a metric's row carries its dimensions as named labels, never as one joined string (Prometheus's labels, OpenTelemetry's attributes, the semantic layers ADR-0118 follows). Our own metric rows do the same with `dimensions` (`library-api.md` §6).

## Decision

1. **A `Diagnostic` carries `dimensions`, its subject's parts by name**, as a metric row's `dimensions` are. Each name is the one the standard metrics give the same part. `unused_transition`, `acted_by_non_assignee` and `backdating_rate` have `transition`. `unused_state`, `state_entries`, `mostly_override`, `longest_wait` and `rework` have `state`. `label_frequency` has `label`, and `label_by_state` has `label` and `state`. `reassigned_back` has `assignee`. `top_refusal` has `transition`, `verdict`, `clause`, `remedy` and `actor_kind`. `would_be_refusal` and `top_flag` have `transition`, `clause`, `remedy` and `actor_kind`. A part with no value is `null`, as a refusal naming no clause has no `clause`. `subject` stays: its dimensions' values in that order, joined by `, `, a `null` one left out, for display only.
2. **`top_refusal`, `would_be_refusal` and `top_flag` group their attempt rows by every part decision 1 names**: the `refusals` and `flags_raised` metrics' dimensions without `week` and `version`, and the verdict for a refusal. So one clause refusing two transitions is two rows, one for each transition. The order stays ADR-0160's: descending measure, then by subject.
3. **`longest_wait` measures each interval as the intervals source's `.duration` does** (`declaration-syntax.md` §6.9), so it agrees with `time_in_state` over the same intervals. The span of the closed or terminal state an object is in now has no duration and is left out of the median. A state none of whose intervals entered in the window has a duration is still listed, with no measure, `null`, after every measured one, as `time_in_state` reports it.
4. **Every standard metric whose rows carry a time declares `window on` it**, so a reader's `over` and a guard's `over last` read it over a window ending now. A metric with a time dimension windows on the time that dimension buckets. One without windows on its row's own time: an interval's entry, a transition's occurrence. The metrics over current objects without a time dimension declare none, since they count what is open now: `work_in_progress`, `oldest_open`, `open_work`, `handoffs_by_object` and `returns_by_object`.

   | Window on | Standard metrics |
   |---|---|
   | `i.entered_at` | `time_in_state`, `time_in_state_p80`, `time_unassigned`, `time_with_assignee`, `time_in_state_by_holder` |
   | `t.occurred_at` | `throughput`, `transition_counts`, `override_counts`, `rework`, `cycle_time_by_assignee`, `acted_by_non_assignee` |
   | `a.day` | `refusals`, `flags_raised` |
   | `o.created_at` | `time_to_first_assignment`, `handoffs`, `reassigned_back` |
   | its inputs' | `refusal_rate`, combined, as ADR-0147 windows a combined metric |

## Alternatives rejected

- **For decision 1, stating the subject's format and leaving it the only carrier of its parts.** A reader would still split a string. A label's name is any string, so one holding `, ` would make the split ambiguous.
- **Replacing `subject` with `dimensions`.** Each row's display text would move to the caller, and every reader of the field today would break for no gain.
- **For decision 2, leaving `top_refusal` grouped by clause, remedy and kind of actor.** The row could not say which transition refused. A guard is a condition a transition uses (`flow-format.md` §4.7, §4.8), and the same condition on two transitions is two guards. `refusals`, which ADR-0160 says diagnostics rest on, keeps the transition.
- **Regrouping `top_refusal` and `top_flag` only, as the issue asks.** `would_be_refusal` reads the same attempt rows, and grouping it apart would keep the inconsistency the issue reported between `top_refusal` and `top_flag`.
- **For decision 3, leaving out final states only.** A current span of a state of category `closed` that is not final grows with the clock too, and `time_in_state` gives it no duration. The same rule for both reads is the one a reader can predict.
- **Dropping a state with no measured interval from `longest_wait`.** ADR-0160 lists every state entered in the window, and `time_in_state` reports such a state with no value, so a state objects sit in without waiting is told apart from one none entered.
- **For decision 4, fixing only the metric filter, so a reader writes `a.day >= date(now) - 30 days`.** D766 is fixed either way. But a guard cannot filter a metric, so `over last` is a guard's only window, and every reader would restate the window's arithmetic that `window on` declares once.
- **A window on every standard metric, the current-object ones on `o.created_at`.** `work_in_progress` over 30 days would count the open objects created in the last 30 days, which is not work in progress. A metric that counts what holds now has no window to declare.

## Consequences

- `diagnostics.rs` gives each row `dimensions`, groups the attempt kinds by them, and measures waits by `span_duration`. `library-api.md` §5's `Diagnostic` and `wire.md`'s `diagnostics` row describe the fields. A draft's evidence keeps each read as it answered, so a draft submitted before the change keeps rows without `dimensions`.
- The standard metrics of both engines, `metric.rs` and `flowrun.py`, declare `time_dimension`. `declaration-syntax.md` §6.11 gives each its `window on`, in its table and in the block instantiated for `ServiceJob`. A reader's `over` on one of the five current-object metrics is still refused `no_window`.
- D767's fix has both checkers refuse a guard's `over last` on those five at publish, check 56, as they refuse it on a declared metric with no `window on`.
- `CHANGELOG.md` lists, under what may break a reader: a diagnostics answer whose `top_refusal`, `would_be_refusal` and `top_flag` rows split by transition, with a changed `subject`, and a `longest_wait` row of a closed state with a `null` measure. ADR-0214 lets a release before 1.0.0 change `/v1` so.
