# Confirming Lengths and Anchors: Open Points

*   **Last updated:** 2026-12-14
*   **Status:** Research for a later phase. Nothing here is decided unless it says so.

The [trust rule in FEATURES.md §5](../FEATURES.md#5-core-data-model-sketch) is decided: red until confirmed, a warning sign after 5 user confirmations, and no warning after an admin confirms. This file keeps the problems that a review of the idea found, with proposals. They must be settled before the code is written. [Open question 7](../FEATURES.md#6-open-questions) tracks the decision.

**Why it matters:** these values affect safety. An early prototype returned a value that had been found wrong to "confirmed by users" once its review was closed. Its 6 tests passed and did not notice.

## Questions to answer first

1.  What exactly does a confirmation point to, and is the source part of it?
2.  Can a length whose unit or coverage is unclear ever leave red?
3.  What happens to a value and its confirmations after a review, for both outcomes?
4.  Does a confirmed anchor type also cover the other details of the anchor?
5.  Can users add or confirm lengths and anchors before the MVP ships? Today, corrections come in step 32, after it.

## What a confirmation points to

Cases without an answer today:

*   OSM says 30 m, a user says 35 m, and one of them has 5 confirmations.
*   The text changes from `30` to `30 m`, or a better parser reads the same text differently.
*   A value changes from A to B and back to A.
*   The person who entered a value also confirms it.

**Proposal:** a confirmation points to our route or pitch ID, the field, and the meaning that the user saw: the number, the unit and what it covers. If the value changes, its confirmations no longer count. Otherwise a new wrong length would inherit the trust of the old one.

**Source in or out?** Including the source is stricter. But a value that is published to OSM and imported again would then lose its trust.

## Lengths that nobody can interpret

Five people can confirm "50" while one means metres, another feet, and a third the longest pitch. The warning gets weaker, and the question about the rope stays open.

*   Ask users to confirm a sentence, such as "The longest pitch is 30 m".
*   Keep a length red until its unit and coverage are stated. This would narrow the decided rule that a confirmation counts as soon as it is reported.
*   Never label the route length as the rope length. Lowering off takes about twice the climbed length.
*   If sources disagree, say so even when one value is confirmed. For planning a rope, the longer value is the cautious one.

## Anchors

*   Trust covers the anchor type. An anchor also has a number of bolts and a condition, and each can be unknown.
*   Confirm only the type, or give each part its own state. Say "condition not checked".
*   Never conclude from the type that lowering off is safe.
*   Give each confirmation a date, because anchors wear out and get replaced.

## States and events

Four events, each with a date: confirm, report wrong, admin confirms, review (upheld or dismissed). A starting point to change:

| Situation | Proposed result |
|---|---|
| No value | Unknown |
| Value that cannot be read | Unknown, with the original text shown. It cannot be confirmed. |
| 4 users / 5 users confirm | Red / warning sign |
| The same user confirms twice | Counts once |
| The same user confirms, then reports it wrong | The later action replaces the earlier one |
| Open report, even after an admin confirmation | Red |
| Report upheld | The value is withdrawn, and stays "known wrong" when OSM is imported again |
| Report dismissed | **Not decided:** the earlier confirmations return, or the count starts again |
| New report after a dismissal | Red again |

Two consequences:

*   One user can turn any value red, again and again. This is the safe direction.
*   "Known wrong" cannot be permanent without an exception, because an anchor can be replaced and a rejected value can become true.

## What screens should show

*   **Red has two meanings:** "not checked" and "reported wrong". Return a reason with the state, such as "not checked", "3 of 5", "reported wrong" or "meaning unclear", and show it as text next to the icon.
*   **"No warning" can look like "never checked".** Give a value confirmed by an admin a visible label with a date. This adds to the decided rule.
*   **"No anchor here" and "nobody recorded the anchor" are opposite messages.**

## Phones without a network

*   A phone with an old download can still show "confirmed" after someone reported the value as wrong. No rule can prevent this, so screens need to show the date of the data.
*   Calculate the state in `beta-core` and do not store it. The same input then always gives the same state.
*   Counting each user once on the phone would mean sending user IDs in region packs, which shows who confirmed what. **Proposal:** the server sends a summary instead: the count, admin confirmation, open report, newest date, and the date of the data.
*   Decide where the number 5 is stored. If it is part of the app, an old app and a new server can disagree.
*   Confirmations stay in our own database, because OSM has no place for them.

## Accepted and open risks

*   **Everything is red at launch.** People may learn to ignore the icon.
*   **Most routes may never get 5 confirmations.** There is no data on this.
*   **Five confirmations may not be independent.** People can agree with the number on the screen without checking. The author accepts this, and the warning sign stays.
*   **An admin may not have been at the crag.** The state without a warning then depends on what the admin checked.
