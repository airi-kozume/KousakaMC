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

## Speed and wall recheck

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BOAT_HARBOR="$OUT/pond" KOUSAKA_QA_BOAT_IMPACTS="$OUT/walls" KOUSAKA_QA_BOAT_COMPONENTS="$OUT/diagonals" cargo test --locked -- two_survivors_launch_a_boat a_stone_wall_breaks diagonal_launches
cargo test --locked a_sailor_crosses_a_chunk -- --nocapture
python3 tests/reference_gameplay.py "$JAR" --boats speed --boat-world "$OUT/pond" --at 12 4 9 --boat-input .01568
python3 tests/reference_gameplay.py "$JAR" --boats impact-speeds --boat-world "$OUT/walls" --at 4 4 9
python3 tests/reference_gameplay.py "$JAR" --boats components --boat-world "$OUT/diagonals" --at -2 4 9
```

Two new Java runs using the recorded forward input of 0.01568 reached the bank after 8.022 and 7.936 seconds. Kousaka's rider observed the wreck at 7.952 seconds. Rust checks for removal every four packets, so these timings are approximate. The seven-hull Java and Rust courses again yielded nine planks, six sticks and four intact boats. A finer Java wall probe left 0.2 intact and broke 0.200000001. Oblique approaches with components (0.12, 0.16) and (0.12, 0.161) straddled the same threshold.

A new square pond compares four diagonal launches. Java limited horizontal velocity independently to ±0.4 on each axis. The old Rust calculation reduced both components whenever the combined speed exceeded 0.4. At three ticks it reported packed (876, −2978) after a (0.25, −0.85) launch. The independent cap gives (1940, −3104), also seen on Java. Both players check velocities during the approach, destruction of all four boats and twelve separate planks plus eight sticks. The correction leaves ordinary forward acceleration, drag, buoyancy, yaw and the collision threshold unchanged. No ice speedup is involved. These runs used protocol players.

## Rider release on wall impact

Use the pond export above for all three runs.

```sh
cargo test --locked -- glancing_crash a_sailor_crosses_a_chunk lily_pad_side_impact vehicle_exits distant_respawn
for input in .01 .04
do
    python3 tests/reference_gameplay.py "$JAR" --boats glance --boat-world "$OUT/pond" --at 12 4 9 --boat-input "$input"
done
python3 tests/reference_gameplay.py "$JAR" --boats impact-exit --boat-world "$OUT/pond" --at 12 4 9 --boat-input .04
```

A Java rider and observer first confirmed that sending horizontal input with both height fields at −999 while unmounted caused no movement or camera correction. The glancing trial then applied eastward input with half as much southward input. At (0.01, 0.005) the occupied boat slid along Z=15.25, remained intact past X=29 and could be dismounted. At (0.04, 0.02) both players saw a wreck there even though the speed perpendicular to the wall remained below 0.2. The rider's last seat was at packed (849, 108, 480) on a third client's fresh view. The salvage appeared at X=27.25 and Z=15.25. On the straight run, the fresh view showed the player at (1263, 107, 304) and the drops at X=40.25.

On a hard impact the original server cleared the seated flag and destroyed the hull without sending the rider another 0x27 attachment or 0x0D correction. This differs from [attacks and hazards](vehicle-exit-evidence.md), which center the departing player explicitly. Kousaka now preserves the pre-impact seat, drops late steering input and resumes ordinary movement. Both observers verify movement after a crash. The Rust run also reopens the saved world with the former rider standing on the bank. The distant respawn test sends stale steering before acknowledging the new position. These are packet checks. A genuine client still needs to verify camera behavior.
