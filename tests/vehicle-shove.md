# Walking up to a seated player

Two independent protocol 29 clients ran three boat and three rail trials against the original Java server. The driver boarded before the walker approached and supplied zero steering. Neither vehicle moved horizontally from its rider alone.

* At Y=4 on calm water, a step to 0.9874 from a boat's center was corrected and 0.9876 passed. This matches a 0.75 half-width, 0.3 player radius and the same 1/16 horizontal tolerance measured at stationary blocks.
* A walker 1.2501 away from the hull on either horizontal axis left it at rest. At 1.2499, the hull and its rider moved away. Pushing diagonally at (1.249, −0.98) produced packed X and Z velocities (399, −313). This matches the offset ratio measured in boat pairs.
* On a straight east-west track, 0.9901 on either axis left the cart at rest. At 0.9899 the cart rolled away. At (0.989, −0.98) the original reported packed velocity (204, −202), consistent with scaling the offset by 0.05 divided by distance squared beyond a block. A shove from the south, exactly perpendicular at (0, −0.8), gave (0, −400) followed by eastward movement. The old track projection discarded the entire lateral push.

A pair of platforms isolated vertical contact. The original accepted a shove from a bottom slab at Y=4.5. A player on soul sand at Y=4.875 left the cart at rest. A normal block at Y=5 also cleared the nearby hull and cart.

The Rust network tests check the walker corrections, outside controls, both views of each moving vehicle, rider tracking and the rail crossing at X=16. They do not require particular packet timing. Tests of the movement directions use carts on level track and boats in still water. Derailed carts, player recoil, pushes from a moving vehicle, graphical client behavior and exact vertical reach remain unverified. Exploratory Java trials sending grounded moves in midair sometimes produced pushes despite visible separation. They do not establish a reliable vertical cutoff. Both vehicle types now use overlapping body heights for walker contact.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_BOAT_NUDGE="$OUT/nudge" cargo test --locked -- a_rider_nudges walkers_shove walking_into_a_mounted
for trial in shove shove-edge shove-corner; do
    python3 tests/reference_gameplay.py "$JAR" --boats "$trial" --boat-world "$OUT/nudge" --at 8 4 9
done
for trial in shove shove-side shove-corner; do
    python3 tests/reference_gameplay.py "$JAR" --rails "$trial" --at 15 4 8
done
```
