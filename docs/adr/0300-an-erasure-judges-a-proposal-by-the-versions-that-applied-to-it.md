# ADR-0300: An erasure judges a proposal by the versions that applied to it

- **Status:** **Decided** 2026-12-11 under the author's direction that a confident recommendation be accepted (ADR-0127's status), the author having asked the same day for the fault it answers fixed before 0.35.0 ("go ahead and start the session, /loop until you complete the above fixes").
- **Date:** 2026-12-11
- **Refines:** ADR-0299 decision 5 (its fifteenth question, D715: which versions' calls a proposal is read by, and what a target that cannot be read gives)
- **Relates to:** `DESIGN.md` §8; D715; D745; D746; ADR-0146 decision 2; ADR-0229; ADR-0246

## Context

ADR-0299 decision 5 has an erasure evaluate, for each proposal of a transition whose effect can pass an input into the erased object's personal attributes, the call's target over the proposal's object and inputs, and redact the inputs that reach the erased object. It rejected redacting them whatever the call names, "which strips another person's values".

The first build read every version's calls for every proposal, and took a target it could not read as naming the erased object. A version renaming the reference a call goes through made the earlier version's target unreadable, so from then on each erasure of any contact emptied every customer's proposals of that transition and invalidated the pending ones, and nothing could bring the values back. It was found on 2026-12-11, before any release held it (D746). The reviews of that build asked only what it missed, and each of its tests held one person.

## Decision

1. **A proposal is read by the versions from the one it was filed under to the one that decided it**, or to the installed one while it is pending. An earlier version never held it, and a later one never ran it.
2. **A version's call is read by that version's names.** Its target and its loops' arrays are read a step at a time over the store as it stands: each attribute under the name the installed version gives it, through the renames since and the moves its object took; one a later version dropped or retyped as the log last held it; and a derived attribute as that version derived it.
3. **A target that cannot be read so names the erased object only where the proposal's object or one of its inputs does.** Every other proposal is left as it is.

## Alternatives rejected

- **A target that cannot be read taken as naming the erased object**, the first build's. It deletes a value of a person nobody asked to erase, which cannot be undone, over every object the transition acts on.
- **One taken as naming no one.** It keeps the erased person's value wherever a version made a path unreadable, though the object still names them.
- **The installed version's calls alone.** A proposal decided under an earlier version holds what that version's call passed, and a version dropping the call would put it out of any erasure's reach.

## Consequences

- A proposal whose target cannot be read, and whose object and inputs no longer name the erased object, keeps the value. No form the checkers accept for a target reaches this: a loop over an expression that is no path does, under a version since replaced.
- The two limits ADR-0299's D715 leaves to the author stand: a target is read over its object as it stands, and a call reaching the erased object through another object's is not followed (`TODO.md`).
- A change that deletes is tested for what it leaves as well as what it takes (`LESSONS.md`).
