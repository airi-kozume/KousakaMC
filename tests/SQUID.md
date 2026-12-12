# Natural water animals in protocol 29

## Original dedicated-server observations

Run each probe with `python3 tests/reference_gameplay.py "$JAR"`. The tank arguments are inclusive water heights in one 16-block section. Each run opens a fresh world with two clients and prints the last clock packet before each observer first saw squid.

| Probe | Observation |
| --- | --- |
| `--forest 1024 1024 --squid-census` | Both visitors saw 32 squid in the seed 12529 ocean. Their last clock packet before seeing them was 399. Groups of four shared a birth height, including at Y62 immediately under air. |
| `--squid-tank 49-63 --difficulty 0` | Both clients saw 32 in a dark tank on Peaceful. Starting at world time 6300 yielded first observations near 6399. |
| `--squid-tank 33-47 --difficulty 0` | A run gave two groups at Y46. Other trials gave none. The 44–47 and 49–63 tanks also produced Y47 and Y49. No observations below 46 or above 62. |
| `--squid-tank 62-62 --squid-periods 4 --difficulty 0` | Several short trials had no sightings. A longer trial produced four shared squid at 7599 in a single water layer between stone and air. |
| `--squid-tank 49-63-flow --difficulty 0` | Both peers saw 38 shared squid near 6399 in flowing water (block 8, metadata 0). An earlier, smaller plot gave 24. |
| `--squid-tank 49-63-disabled --difficulty 0` | With animal spawning disabled both observers saw no squid. |

Natural population sizes vary. Some clients receive a distant creature's first packet after it has started moving. These samples measure packet observations and do not resolve the original random sequence.

## Rust implementation and checks

The Overworld water pass follows 400-tick world-time boundaries, including on Peaceful, with the animal switch respected. Aquatic counts are independent of land animals. Water IDs 8 and 9 at Y46–62 are eligible. Clusters use one Y coordinate for up to four squid outside player and spawn exclusions. The search area, chance per column, exclusion behavior, five-per-player starting threshold and burst limit of 32 per player are estimates. Exact despawn and long-distance tracking remain open.

Run `cargo test --locked -- squid water_pass wide_horizon`. On generated ocean seed 12613 at night, two Survival peers trigger seeded attempt 284 and compare all twelve spawn packets across three four-member groups at Y46, Y51 and Y62. They observe movement within water. A second attempt while above the population threshold leaves twelve native Squid records after shutdown. A third client sees squid in water after restart. The network run injects the draw separately from the schedule. A unit test covers world clock boundaries and the animal switch. No graphical client was used.
