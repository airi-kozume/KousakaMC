# Dropped items on damaging blocks

Reproduce in a new temporary directory. JAR points to the locally supplied original server.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BURNS="$OUT/field" cargo test --locked -- observers_compare_drops
python3 tests/reference_gameplay.py "$JAR" --item-hazards "$OUT/field"
```

Two observers track 20 native diamond entities falling from Y=60. The columns are grass, cactus, permanent fire, contained lava and contained water. The four rows start with health 1, 5, 10 and 60, except the lava column which uses 1, 2, 4 and 5. Five is the usual health of an item.

On Java the first and last cactus removals were 2.95 seconds apart. Fire took about 1.5 seconds between those same rows. Lava removed health 1 on contact, followed by the remaining rows about one tick later. The two players agreed on the disappearance of all 12 exposed stacks. All eight controls remained. On the original, the next movement sample after landing had packed Y=132 on grass and 162 on cactus. The earlier Rust rebound after a high fall repeatedly interrupted contact.

Kousaka applies one point per cactus tick, two for fire, and contact plus sustained damage in lava. The original trial with artificially high lava health showed intermittent contact and a surviving health-60 stack. Partial-height liquids and stacks crossing multiple hazards remain uncertain. The change covers loose items only. The Rust test checks the individual removal packets and verifies the surviving controls for a late visitor and both players after restart. Native Health is updated with motion.

## Death scatter

Run `python3 tests/reference_gameplay.py "$JAR" --scatter` in an isolated original world.
Three runs with nine individual diamonds each gave both peers the same stack IDs,
positions and launch bytes. Feet at Y 4 produced packed Y 170, vertical byte 25
and horizontal magnitudes between 2 and 62.65. The Rust model samples an
independent angle and speed below 0.5 for each stack. The exact distribution
and random sequence remain unverified. XP orbs retain their separate origin.

`cargo test --locked -- scatters_nine multiplayer_combat_drops recover_the_death_drop`
includes a seeded kill at X 15.5 with an observer, landing in two chunks,
restart comparison, and a collecting survivor who follows the moving drop.

## Surface drag

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SLIDE="$OUT/field" cargo test --locked -- parallel_slide_lanes
python3 tests/reference_gameplay.py "$JAR" --item-slide "$OUT/field" --export-slide "$OUT/settled"
```

The initial Rust server stopped all three stacks at packed X 111. In the Java
save, stacks started at X 2.5 moving east at 0.4 blocks/tick. The stone sample
stopped at 3.47087 and the ice sample reached 12.59938. Both are consistent
with retaining 98% of velocity multiplied by 0.6 on stone or 0.98 on ice.
The soul sand sample reached 2.94154. Its box overlapped two blocks after
moving. A second run at 0.25 reached 2.82688 while touching one. These two
observations fit an additional factor of 0.4 per contacted soul sand cell.

Existing Java observers reported slightly different final movement packets
on the short lanes. Use a fresh viewer's packed item positions and the save
for distance comparisons. The combined course includes both soul sand cases.
Packet cadence and very small residual velocities remain approximate.
This experiment covers loose items only.

## Overlapping stacks

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_OVERLAP="$OUT/field" cargo test --locked -- observers_revisit_overlapping
python3 tests/reference_gameplay.py "$JAR" --overlap-stacks "$OUT/field"
```

Two stationary stacks containing one and two diamonds started at the same
position. Two others slid together, and a final pair shared a position with a
combined count over 64. On Java two observers and a late visitor still saw six
separate entity IDs and counts after eight seconds. Walking into the first
pair sent two pickup events and produced one stack of three in the inventory.
Rust checks all six counts across a restart, both pickups and the resulting
inventory and remaining entities after another restart. There is no evidence
for adding automatic ground merging in these cases.

## Lava impulse

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BURNS="$OUT/field" cargo test --locked -- durable_stack_is
python3 tests/reference_gameplay.py "$JAR" --item-lava "$OUT/field"
```

Three Java trials used an artificially durable sample with 60 health.
Both viewers saw identical first upward velocities within each run, always
1568 vertical units in packet 0x1C. Horizontal components changed between
launches. A subsequent free-flight sample had 1223 vertical units. Rust uses
a 0.2 upward launch before drag and samples each horizontal component
independently. Exact horizontal probabilities, edge cases around shallow lava
and packet timing remain unverified. Ordinary stacks still use the original
five-health controls above.
