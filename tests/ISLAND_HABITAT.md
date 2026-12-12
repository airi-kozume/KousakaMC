# Mushroom island spawning checks

Run `python3 tests/reference_gameplay.py "$JAR" --island-habitat mix-tank`
with the original 1.2.5 server. Repeat for each biome (1, 14, 15, mix)
and scene (tank, cave, night). Profiles count entities seen by both
protocol players in shared chunks over at least 205 world ticks. These
are first sightings, which can include motion before tracking.
Mixed plots use repeating four-block bands of 1, 14, 15 and 1.

| Scene | Plains | Island | Shore | Mixed, by biome 1 / 14 / 15 |
| --- | ---: | ---: | ---: | ---: |
| Water Y48–62 | 36 | 0 | 0 | 15 / 0 / 5 |
| Roofed stone floor, daytime | 56 | 0 | 0 | 25 / 9 / 6 |
| Open stone floor, night | 44 | 0 | 0 | 46 / 6 / 7 |

Counts vary between runs. A previous mixed tank also showed squid in
14. This supports checking the aquatic school origin while allowing its
members to spread into neighboring biomes. Exact offsets and rates remain
estimates. Hostiles still check the individual site in KousakaMC. Mixed
edge groups remain uncertain, though moving entities can cross freely.

`cargo test --locked overworld::habitat` checks the homogeneous exclusions,
a repeatable school straddling both edges, a daylight roof with a plains
spider control and activation of an underground zombie cage. To replay
the cage on Java, set `KOUSAKA_QA_ISLAND_CAGE` to a fresh directory
for this test, then run `python3 tests/reference_gameplay.py "$JAR"
--dungeon "$KOUSAKA_QA_ISLAND_CAGE/14" --cage -11 29 -281` and repeat
with 15. Both players saw zombies and effect 2004 in each biome on both
servers. No genuine-client check was performed for these changes.
