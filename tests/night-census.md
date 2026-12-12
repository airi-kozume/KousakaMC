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
remains a gap in natural spawning.

Run `cargo test --locked -- night_census wide_horizon daylight_cave_spawns enderman`.
Seed 121248 originally spawned a creeper as the first group member. The new
test uses the same natural spawn pass twice, with a roof at Y 6 or 7 over
the second candidate at X −24, Z −38. Two Rust players observe the same four
endermen and only the three-block opening admits one into the cave. A late
visitor sees four after each clean restart. This headroom control is Rust-only.
The earlier light and distance checks still apply.
