# Boat contact in Minecraft 1.2.5

Two independent clients observed the same paired boats in disposable Kousaka and original-server worlds. Before the fix, Kousaka kept the first pair stationary, and a rider sailed through the parked boat. Both regressions now pass.

- A gap of 1.700 blocks on level water caused separation. At 1.701 both stayed still. A finer original-server survey separated at 1.700000002 and stopped at 1.700000003, consistent with 0.2 in single precision added to the 1.5-block width.
- A boat starting 1.51 blocks away and moving at 0.200 blocks per tick recoiled. At 0.201 only the incoming hull broke. The other moved, and both players saw three separate planks and two sticks.
- Diagonal velocity components followed the horizontal offset ratio. At equal diagonal offsets of 1.699 both axes received the same impulse as a straight pair. Overlapping boats 0.0099 apart stayed still. At 0.01 they moved apart. Additional original-server trials at 0.1, 0.5 and 0.9 supported the square-root response used for overlap.
- Five eastward mounted inputs of 0.1 pushed a stationary boat from X 15.6 beyond 16. Both peers observed the crossing on both servers. Only Kousaka was restarted in this trial. The returning observer saw one boat in each chunk.

Run these commands with a local reference jar and an existing temporary output directory containing none of the named fixtures.

```sh
KOUSAKA_QA_BOAT_PAIRS="$OUT/pairs" KOUSAKA_QA_BOAT_DIAGONAL="$OUT/diagonal" KOUSAKA_QA_BOAT_NUDGE="$OUT/nudge" cargo test --locked -- neighboring_hulls diagonal_hulls a_rider_nudges
python3 tests/reference_gameplay.py "$JAR" --boats contact --boat-world "$OUT/pairs" --at -1 4 9
python3 tests/reference_gameplay.py "$JAR" --boats diagonal --boat-world "$OUT/diagonal" --at -1 4 9
python3 tests/reference_gameplay.py "$JAR" --boats nudge --boat-world "$OUT/nudge" --at 8 4 9
```

These tests establish horizontal contact and breakage for the measured cases. Vertical collisions, large pileups, contact with non-boat entities, currents and genuine-client playback still require comparison. Timings and velocities can vary with simulation and packet cadence.
