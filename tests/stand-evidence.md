# Brewing stand follow-up

The original server compared eight further rows in
[brewing-observations.tsv](brewing-observations.tsv). Replay any row with
`python3 tests/reference_gameplay.py "$JAR" --brew-matrix reagent first second third`,
using the first four numbers. One Survival player put three potions and
a reagent in the stand and a second connection watched the final stack
metadata.

A fermented spider eye in a stand with splash bases 16384, 16416 and 16448
produced 24584, 24616 and 24648. Gunpowder did nothing to the three already
corrupted splash potions 24588, 24584 and 24586. In a mixed batch, damage
8197 changed to 16389 while 24588 and 24586 stayed unchanged.

The Rust replay `cargo test --locked -- three_bottle_batches two_alchemists`
checks the 37-row table and reopens seven working stands from two clients.
It includes gunpowder remaining untouched beside the three corrupted
bottles. The original probes used injected damage values and do not
establish that every input can be obtained in normal Survival.

## Shift clicks

In `python3 tests/reference_gameplay.py "$JAR" --brew-shift`, a Survival
player moved six stacks from the hotbar to the backpack and back. The
player reopened the window after each round. A second player saw no
bottles appear on the stand. This covered stacked empty bottles, two
potions, two reagents and one unrelated stone. Loading one potion and
one reagent normally and then shift-clicking them out put them in the
last and next-to-last hotbar slots.

The Rust Survival test `stand_shift_clicks_move_supplies_between_hotbar_and_backpack`
initially put an empty bottle into the first stand slot. The corrected
replay keeps the stand empty during player inventory shifts, shows a
bottle on ordinary insertion, removes it on extraction and verifies the
inventory ordering and empty stand after restart. No graphical client
check was performed for these new cases.

## Native countdown discrepancy

Export two fresh fixtures by setting `KOUSAKA_EXPORT_BREW_TIMERS` to a new
directory for `cargo test --locked -- native_brewing_countdown_fixtures`.
Pass the resulting `1` and `80` subdirectories independently to
`python3 tests/reference_gameplay.py "$JAR" --brew-import DIRECTORY`.

Each fixture contains three water bottles, two wart and a native
`Cauldron` tile. Two observers agreed on the three resulting awkward
potions with one wart remaining. At one tick remaining the original had
already finished when the clients opened the stand. At 80 ticks the first
observed countdown reached 393 and completion took about 21 seconds.
An independent run using a copy of the multiplayer fixture gave the same
outcome and a maximum of 392.

Kousaka retains the saved time in both cases. Previous Kousaka saves and
original stands use the same native fields. There is no reliable marker
on a stand to distinguish their origin. Preserving existing worlds takes
precedence over changing all mid-brew restarts.

## Repeated potion doses

`python3 tests/reference_gameplay.py "$JAR" --repeat-doses` compares six
successive doses. In the original replay a regular Speed potion after an
extended one reported the retained effect with 9,557 ticks left. Speed II
replaced that effect with 1,800 ticks. Drinking ordinary Speed again
reported Speed II with 1,747 ticks left. The second player received the
same particle color and no private effect packets. Adding extended Slowness
changed the mixed color to 7379119. Ordinary Slowness then reported the
existing 4,752 ticks. Remaining durations depend on elapsed time.

The Rust test `weaker_or_shorter_doses_resend_the_retained_effect` initially
received no status for the second bottle. It checks each new status packet,
the other player's particle colors and the retained effects after restart.
