# Continuous boat steering and immersion

These probes use a disposable copy of the same still pond in Kousaka and the operator's original Minecraft 1.2.5 server. Each trial uses two protocol-29 players. All Java observations came from the network.

## Reproduction

Set JAR to the original server and OUT to a new temporary directory.

```sh
KOUSAKA_QA_BOAT_HARBOR="$OUT/pond" cargo test --locked two_survivors_launch_a_boat_on_water_and_recover_it_after_restart
KOUSAKA_QA_BOAT_IMMERSION="$OUT/immersion" cargo test --locked observers_compare_seven_immersion_depths
cargo test --locked interop_tests::boats::
for n in 1 32 -1 -3; do
    python3 tests/reference_gameplay.py "$JAR" --boats turn --boat-world "$OUT/pond" --at 12 4 9 --boat-input .01568 --turn-ticks "$n"
done
python3 tests/reference_gameplay.py "$JAR" --boats immersion --boat-world "$OUT/immersion" --at -1 4 9
```

## Rider and observer

After boarding, the sailor sent 40 eastward inputs, then switched to southward input (negative counts select north) and stopped applying thrust. The boat continued moving east as its Z position changed. Both Java clients saw the same packed angles. A 32-input turn produced 128, 133, 140, 144, 151, 157, 162 from due east on one run. Samples varied with input timing. A single final north or south input left the last reported angle at 128 while position updates continued via 0x1f. Three north inputs produced 124, confirming a change of four units can be sent.

Kousaka previously sent even a one-unit angle change along with movement. Its boat tracker now accumulates heading changes against the last transmitted angle and sends rotation at four packed units. The simulation still computes heading every tick. The sender change applies only to boats. The Rust players check a sustained turn and a single final correction, including their matching angle sequences and retained forward momentum.

## Eight parallel lanes

Unridden hulls started at X=8 with eastward speed 0.1 in still water with its surface at Y=4. Initial vertical speeds were zero except for the last lane. Horizontal drag gives a clock independent of when the client starts tracking each boat. Example packed vertical velocity samples at horizontal velocity 776 (third tick) follow.

| Initial Y | Initial vertical speed | Java and corrected Rust |
| --- | --- | --- |
| 3.65 | 0 | 151 |
| 3.90 | 0 | 151 |
| 4.00 | 0 | 398 |
| 4.10 | 0 | 173 |
| 4.20 | 0 | -51 |
| 4.30 | 0 | -173 |
| 4.50 | 0 | -745 |
| 3.65 | -0.1 | 4 |

Additional height trials bracketed lift transitions within 0.0001 blocks of 3.945, 4.065, 4.185, 4.305 and 4.425. Kousaka's continuous spring gave 867 at Y=3.65 and -328 at Y=4.30 on tick three. Discrete lift and damping downward motion when fully submerged fit the original observations. Rust checks both viewers against early velocity samples for each lane.

All three new Rust scenarios failed before correction and passed six consecutive reruns after correction. The shared tracker regression selection passed 43 tests. These trials leave moving currents, shoreline transitions, exact packet timing and genuine-client feel unverified.
