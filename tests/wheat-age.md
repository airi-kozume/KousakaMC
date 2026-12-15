# Daylight wheat growth in an untouched village

Run `python3 tests/reference_gameplay.py "$JAR" --resident-census --wheat-age 2000`
with a local original 1.2.5 server. This variant leaves the villagers and
blocks alone. Two protocol peers observe the same 420 planted cells in a
new flat village on seed 12529. All had plains biome ID 1, skylight 15 and
a diagonal wheat neighbor. The first sample was at day tick 119, so the
observed ages 2 through 7 already include some random ticks.

Each row below covers 2,000 additional ticks. The peers agreed on every
age and moisture reading at 100-tick intervals. Each increment counts one
growth stage, including transitions that stop short of mature wheat.

| Run | Dry at start | Dry at end | Projected dry | Increments | Projected increments | Mature at start → end |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 380 | 89 | 87.8 | 52 | 50.3 | 72 → 86 |
| B | 385 | 103 | 89.0 | 45 | 50.1 | 72 → 79 |

Run A continued for another 600 ticks. By tick 2719 it had 62 dry
cells and 71 increments in total. The first run used recorded cell
snapshots for the calculation and the second calculated it live.
Run B left more dry cells than projected. These two trials give
insufficient evidence to change the random tick or growth rates.

The projections use the existing Rust model in `src/world/plants.rs`.
At normal load, the server groups ten ticks and selects 30 positions
per active section. A given cell is visited at most once in that
batch, with probability `1 - (4095/4096)^30`. A selected dry plot near
water becomes fully hydrated. A selected immature plant gets a growth
roll based on the moisture of the soil beneath it and the surrounding
farmland. The diagonal wheat halves fertility throughout this sample.

For the growth estimate, the probe uses the mean of the two endpoint
rates in each sampling interval. It conditions on the observed crop
ages and soil states. The Rust figures are analytical estimates.
Only the original server ran during this experiment. Neither the exact sequence of draws nor
the behavior of uncrowded, dark or unirrigated plots follows from these
observations. The two peers share the same world, so each pair counts
as one observation.
