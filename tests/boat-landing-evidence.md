# Boat landings and lily pads

Run the Rust network players and export disposable courses for the original 1.2.5 server. Set JAR to the original server and OUT to a new empty temporary directory.

```sh
KOUSAKA_QA_BOAT_COURSES="$OUT" cargo test --locked -- lily_pad_ sailor_stays_aboard
for t in launch pond-launch; do
    python3 tests/reference_gameplay.py "$JAR" --boats "$t" --boat-world "$OUT/$t" --at 4 14 9
done
for t in pads pad-ride; do
    python3 tests/reference_gameplay.py "$JAR" --boats "$t" --boat-world "$OUT/$t" --at 4 4 9
done
```

Two clients observed each original-server trial. The courses start from native boats and blocks. Steering uses a deliberately large input to reach the obstacles quickly.

* On both servers, an occupied boat driven off a ten-block-high platform landed intact on level ground and in two-block-deep water. The rider stayed aboard until manually dismounting. Neither observer saw planks or sticks. There is no new fall-break rule.
* At water level Y=4, an incoming unoccupied hull at Y=4.31562 with horizontal speed 0.3 broke against a pad's side. At Y=4.31563 it cleared the face. The initial upward speed of 0.024 cancels the first tick's downward acceleration. At speed 0.15 the lower boat stopped intact at X=6.25. This brackets the pad's height at 1/64 block for a hull with a vertical half-size of 0.3. Kousaka previously used a full block and broke both fast boats.
* On both servers the ridden hull hit a pad at X=14. The two players saw the boat vanish, three planks and two sticks appear at X=13.25 and the pad stay intact. Java sent entity removal with no explicit passenger detach seen during the sampling interval. Kousaka retains its explicit detach on wreck, as in the shore-impact test.

These checks do not establish a fall rule for every height and landing shape. They cover collision with existing pads. Harvesting, manual placement and genuine-client play were outside these trials.
