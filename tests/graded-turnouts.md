# Turnouts with changes of elevation

All coordinates below are protocol 29 positions in units of 1/32 block.
These trials use fresh Rust flat saves and disposable copies opened by
the original server. They do not measure rendered motion.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_TURNOUT="$OUT" cargo test --locked trains::junction -- --nocapture
for arm in 0 -1 1; do
    python3 tests/reference_gameplay.py "$JAR" --rails turnout --rail-world "$OUT/$arm"
done
for route in up down; do
    python3 tests/reference_gameplay.py "$JAR" --rails turnout-$route --rail-world "$OUT/powered"
done
python3 tests/reference_gameplay.py "$JAR" --rails turnout-trace --rail-world "$OUT/0"
```

## Approaches and switched departures

Each rolling start uses speed 0.4. Four junctions mirror the rising
approach and present both choices of branch. Launches from the stem
(0), the high arm (−1) and the low arm (+1) exercise both sides of the
switch. A cart arriving from the unselected branch continued onto
the opposite branch. A selected branch led back down the stem. Two
observers saw all four cart IDs in each run. The original late observer
and Rust agreed on all twelve stops. The Rust tests compare both early
observers, a late observer and a returning player after shutdown.

A second course starts with the cart at rest. Both observers are present
before a lever powers six rails. The line climbs, descends and climbs
again before the junction. The original and Rust observers saw metadata
9, 10, 9, 11, 9, 10. The ordinary rail at (7,5,8) starts at 7 and
switches to 8 when the adjacent lever is activated before launch.
The fresh viewer saw (240,144,344) downhill and (240,208,203) uphill
on both servers. Rust also checks the switch, power and cart on restart.

## Joining a rolling start

The original can give early observers different positions for the same
settled cart. In one trace the first observer saw a spawn at (116,144,112)
and reached (200,208,63) through relative updates. Another joined after
a quarter second, saw (180,180,91) and reached (185,212,54). A fresh
observer saw (176,208,63). All three received an absolute position
packet (0x22) for (176,208,63) when the latest time packet read 399.
A separate 65-second watch found three additional movement updates
after braking, with all three positions agreeing after the first.
The size of the early offset varies with join timing.

Rust uses the last position sent to each viewer for subsequent deltas.
In a staggered run the first two observers started at (80,144,112) and
(116,144,112) and both reached (176,208,63) directly. The transient
difference on the original is a tracking observation. The settled
coordinates give no evidence for changing rail motion.
