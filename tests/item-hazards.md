# Dropped items on damaging blocks

Reproduce in a new temporary directory. JAR points to the locally supplied original server.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BURNS="$OUT/field" cargo test --locked -- observers_compare_drops
python3 tests/reference_gameplay.py "$JAR" --item-hazards "$OUT/field"
```

Two observers track 20 native diamond entities falling from Y=60. The columns are grass, cactus, permanent fire, contained lava and contained water. The four rows start with health 1, 5, 10 and 60, except the lava column which uses 1, 2, 4 and 5. Five is the usual health of an item.

On Java the first and last cactus removals were 2.95 seconds apart. Fire took about 1.5 seconds between those same rows. Lava removed health 1 on contact, followed by the remaining rows about one tick later. The two players agreed on the disappearance of all 12 exposed stacks. All eight controls remained. On the original, the next movement sample after landing had packed Y=132 on grass and 162 on cactus. The earlier Rust rebound after a high fall repeatedly interrupted contact.

Kousaka applies one point per cactus tick, two for fire, and contact plus sustained damage in lava. The original trial with artificially high lava health showed intermittent contact and a surviving health-60 stack. Lava propulsion, partial-height liquids and stacks crossing multiple hazards remain uncertain. The change covers loose items only. The Rust test checks the individual removal packets and verifies the surviving controls for a late visitor and both players after restart. Native Health is updated with motion.
