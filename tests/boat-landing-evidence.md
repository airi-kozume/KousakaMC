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

## Cactus, fire, lava and extinguishing

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BOAT_HAZARDS="$OUT/world" cargo test --locked burning_boats
python3 tests/reference_gameplay.py "$JAR" --boats hazards --boat-world "$OUT/world" --export-boats "$OUT/saved"
```

Four boats per hazard fall onto lava, netherrack fire and cactus. On Java
and Rust both observers saw each hull release three individual planks and
two sticks. All 60 packed launch coordinates matched, including two narrow
lava controls. Centers at Y 3.8935 and 3.9025 on the same tick yielded packed
release Y 124 and 105 respectively. Fire released parts at 137, cactus at 167.

An additional Java trial from Y 6 gave release heights 3.75, 4.6875 and
5.21875 for lava, fire and cactus. Sustained flame contact showed damage
10 and 29 then broke the hull on the third tick. Cactus damage climbed
through 10, 19, 28 and 37. Repeated lava contact could destroy a hull before
its next fall step. The depth model is inferred from these observations.

The control row contains two burning hulls that enter water, a burning hull
on dry ground and one unlit dry hull. An original save showed Fire -1 for
both wet hulls and the unlit control, and 178 for the dry burning hull.
An existing viewer received a change of fire flag when a hull ignited.
A late viewer received recurring damage updates for the already burning dry
hull without the initial fire flag. Rust additionally checks those control
observations again for both players across a clean restart.

These trials use automated clients and unoccupied boats. Mixed hazards,
precise side contact, weather interactions, fire packet timing and graphical
rendering remain unverified.
