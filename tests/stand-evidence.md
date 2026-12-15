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

## Native countdown on reload

Create five disposable saves and replay them independently with an
operator-supplied original 1.2.5 server.

```sh
OUT=$(mktemp -d)
KOUSAKA_EXPORT_BREW_TIMERS="$OUT/stands" cargo test --locked native_brewing_countdown_fixtures
for ticks in 1 2 3 80 400
do
    python3 tests/reference_gameplay.py "$JAR" --brew-import "$OUT/stands/$ticks"
done
```

The stand is a native `Cauldron` tile with three water bottles and two
nether wart. Each original run ended with three awkward potions and one
wart. Both players checked the potions. Elapsed time starts after both
windows open. The largest observed property can miss early ticks.

| Saved ticks | Maximum observed by first player | Seconds to observed completion |
| ---: | ---: | ---: |
| 1 | 0 | 0.25 |
| 2 | 393 | 20.76 |
| 3 | 393 | 21.79 |
| 80 | 395 | 21.70 |
| 400 | 391 | 20.70 |

The one-tick batch finished before the first sample. The two-tick batch
behaved like a fresh cycle. Earlier 80-tick and multiplayer-save trials
reached maxima of 393 and 392 respectively.

KousakaMC and original stands share native fields. There is no reliable
per-stand origin marker. To preserve older worlds, omitting
`restart_brewing_on_load` or setting it to `false` resumes saved progress.
With `true`, each loaded stand at 2 through 400 ticks is reset for recipe
validation on the next station update. A final tick can still complete.
The option applies to every loaded stand, including the spawn column. Only
the countdown changes on load. No ingredients are spent until completion.

Rust's two-player regression exercises both sides of the boundary, reads
window progress, checks all four slots, then restarts with a third reader.
The original failure showed a progress value of 2. A separate test covers
a distant column loaded later and confirms a second lookup keeps the
running timer. Station updates are batched, so exact packet timing and
all intermediate countdown values remain unverified. No genuine client
has checked the new option.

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
