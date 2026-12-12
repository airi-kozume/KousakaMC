# Overworld night census

Run `python3 tests/reference_gameplay.py "$JAR" --night-census --difficulty 2`
with a fresh temporary original world for each sample. Both players stand
together. The operator sets the clock to 15500. The probe counts unique
hostile spawn IDs seen by both players over the following ten seconds.
No spawn eggs are supplied.

| Sample | Creeper | Skeleton | Spider | Zombie | Slime | Enderman |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6 | 9 | 6 | 5 | 0 | 0 |
| 2 | 9 | 13 | 16 | 10 | 0 | 4 |
| 3 | 12 | 10 | 6 | 17 | 1 | 0 |
| 4 | 19 | 16 | 10 | 11 | 0 | 0 |
| 5 | 9 | 11 | 10 | 9 | 0 | 1 |
| 6 | 9 | 10 | 6 | 6 | 0 | 0 |

Five of 251 observed monsters were endermen. Kousaka allows an occasional
enderman group on the Overworld hostile pass. Its six rolls out of 256 are
an estimate. A sample of entity sightings cannot identify exact pack odds,
sizes, despawning rules or relative detection distances. The observed slime
prompted the separate daylight trial below.

Run `cargo test --locked -- night_census wide_horizon daylight_cave_spawns enderman`.
Seed 121248 originally spawned a creeper as the first group member. The new
test uses the same natural spawn pass twice, with a roof at Y 6 or 7 over
the second candidate at X −24, Z −38. Two Rust players observe the same four
endermen and only the three-block opening admits one into the cave. A late
visitor sees four after each clean restart. This headroom control is Rust-only.
The earlier light and distance checks still apply.

## Daylight slimes

`python3 tests/reference_gameplay.py "$JAR" --slime-census --difficulty 2`
places two Creative observers together at noon in an isolated flat world.
The [slime chunk description](https://minecraft.wiki/w/Slime_chunks)
provided a geographic hypothesis. The original server supplied the comparison.
The Rust filter uses wrapping coordinate arithmetic, the saved world seed
and a ten-way draw from the 48-bit Java random generator.

The seed 12529 trial near (−380, 202) recorded 30 shared slimes, including
sizes 1, 2 and 4. Only use initial packet 0x18 positions at Y 4, centered
on X and Z. A player can come into tracking range after the slime has
already jumped. All 21 centered samples were in the 13 predicted chunks
listed in the Rust regression. Wrapping the X quadratic term matters even
at these distances.

Run `cargo test --locked -- daylight_slime night_census daylight_cave_spawns wide_horizon`.
At seed 121211 the hostile pass tests two eligible columns on flat seed 0
in daylight. Two observers and a restart check a slime at Y 39. The Y 40
control is empty. This is a Rust height test. The Java comparison directly
establishes bright, low-altitude births. Frequency and pack grouping are
approximate. No swamp-specific spawning is included.
