# Cobweb contact for loose item stacks

Use the operator's original 1.2.5 Java server and a fresh temporary directory.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked loose_stacks_enter_webs
python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/30"
```

The course contains eight stacks. A late viewer joins several times to see the original server's absolute spawn positions. These are the packed Y values from one Java run. Two stacks travel horizontally toward the web. Two begin inside a web. Two graze the same face at X=15 on separate webs. The builder removes only the web that caught the center diamond after the second reading.

| Item | Initial condition | Tick 41 | Tick 129 | Tick 171 |
| --- | --- | ---: | ---: | ---: |
| Diamond | Falling from Y=7 | 155 | 149 | 132 |
| Iron and gold ingots | Entering along X and Z | 148 | 142 | 140 |
| Coal | Falling outside the web | 132 | 132 | 132 |
| Flint | X=14.8755 | 132 | 132 | 132 |
| Redstone | X=14.8765 | 155 | 149 | 146 |
| Apple | Loaded inside with horizontal speed 0.125 | 149 | 144 | 141 |
| String | Loaded inside with vertical speed -0.15 | 144 | 139 | 136 |

The ingots stopped at packed X=161 and Z=129. The apple reached packed X=84 from X=2.5. The first movement is free even for a stack loaded inside a web. After contact, quarter horizontal displacement and one-twentieth vertical displacement with no retained momentum reproduce these positions. A longer Java trial measured Y=4.84375 at tick 41 and 4.125 on the floor at tick 403.

Two Kousaka players check the moving drops and restart while the stacks are still suspended. They remove one web, see the diamond settle and confirm the redstone continues to drift down. The repeated Java snapshots use a continuous session. No equivalent movement comparisons for living entities, vehicles, projectiles or experience orbs were performed here.

## Player falls

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked web_contact_softens
python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/webfall"
```

Two Survival players send the same series of foot heights. One center passes 0.2985 blocks from a web face and the other 0.2995 blocks away. The first pair descend from Y=10, slowing their final approach. The player brushing the web kept all 20 health. The other player dropped to 17. They then switch lanes relative to the web edge and fall from Y=13.6, entering the web only on the final grounded packet. The first player dropped from 20 to 14. The second took no further damage. Both clients received the other player's movement on both servers.

The clients supply the vertical speed. This comparison checks the fall-distance reset, including at the bounding-box edge and on landing. It does not establish a server-enforced speed limit.

## Boats and unrailed minecarts

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_WEB_VEHICLES="$OUT" cargo test --locked webbed_vehicles
for kind in boat cart
do
    python3 tests/reference_gameplay.py "$JAR" --vehicle-web "$OUT/$kind"
done
```

The original 1.2.5 server ran 16 native boats and a second grid of 16 passenger, chest and empty-fuel furnace carts. Two clients watched for 4.2 seconds. A fresh viewer then recorded the following packed positions in units of 1/32 block. Vertical readings during a fall vary by tick.

| Initial condition | Boat | Cart |
| --- | ---: | ---: |
| Fall from Y=16 into a four-block web | Y=289 | Y=289 |
| Loaded within that web at Y=8.5 | Y=264 | Y=264 |
| Same height, side overlap 0.0015 | Y=264 | Y=264 |
| Same height, side overlap 0.0005 | Y=137 | Y=139 |
| Eastbound at 0.24 inside a floor web, X=10.5 | X=344 | X=344 |
| Same launch on grass | X=351 | X=351 |

In separate native saves the webbed boats reached X=10.7697 and carts reached X=10.77. Both move freely on the first tick. The next grounded step is quartered horizontally and divided by twenty vertically, with momentum cleared. A suspended cart saved at Y=8.2541 reached Y=8.0202 after approximately 97 more ticks across reload. The initial free step recurs on load.

On both servers, breaking the web at (2,5,6) released its vehicle. Both players saw the descent. A fresh Java viewer saw the adjacent lane still suspended at packed Y=193. The Rust pair also restart the server and rejoin before breaking the web. These are automated wire observations of empty vehicles. Riding and rail transitions need separate comparisons.

## Experience orbs

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_ORB_WEB="$OUT/orbs" cargo test --locked orb_webs
python3 tests/reference_gameplay.py "$JAR" --orb-web "$OUT/orbs"
```

Two observers stand outside the eight-block attraction radius of 16 native orbs. The third viewer joins after 4.8 seconds. On Java the two orbs overlapping a web by 0.0015 blocks hung at packed Y=277 and 179. Their paired 0.0005-block controls had reached the grass at Y=132. Two centered falls into floor webs gave Y=158 and 148. The horizontal launch at Y=4.126 and speed 0.24 reached packed X=344 inside the web and X=354 on grass.

Existing Java viewers reported X=361 and X=363 for that grass slide through relative movement packets. The exact horizontal checks use fresh spawn coordinates. Kousaka checks settled endpoints for both existing players, a late viewer and both returning players after restart. The comparison does not establish identical movement packet cadence, attraction inside a web or genuine-client rendering.

## Minecarts leaving level rails

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_WEB_RAILS="$OUT" cargo test --locked leading_edge_of_cart
for kind in web steps
do
    python3 tests/reference_gameplay.py "$JAR" --rail-web "$OUT/$kind"
done
```

An eastbound cart launched from X=2.5 at 0.20 reached X=4.588403 with the web at X=5. The center remained above the final rail at Y=4.5. Quartering the final horizontal movement after bounding-box contact, then clearing speed, matched both directions. Raising the web by one block let the cart cross the endpoint and settle at X=5.201900, Y=4.35, the same travel as the mirrored unobstructed lane. The 16 cases cover launches between 0.20 and 0.40, including passenger carts, storage carts and unlit engines.

The dry control exposed two extra airborne steps on Kousaka. At the end of level track the original cart leaves the rail with its base at support height. To check this separately, another 16 carts rolled from X=4.95 and X=11.05 at speed 0.20 onto landings zero through seven blocks lower. Java eastbound endpoints ranged from X=5.534000 to X=5.676439. All 32 packed XYZ results matched in fresh snapshots. The existing Java viewers checked elevation because relative packets sometimes displaced their horizontal estimates. Two Rust players checked the same coordinates before and after restart, with a third late viewer before shutdown. Powered engines, occupied carts, slopes and curves were outside these grids.

## Inclined exits and landing on rails

Reuse the export from `leading_edge_of_cart` to run the additional grids.

```sh
for kind in incline landing
do
    python3 tests/reference_gameplay.py "$JAR" --rail-web "$OUT/$kind"
done
```

Two opposing lines on Java compared eight empty carts ascending an east-rising rail to eight descending it at launch speeds from 0.24 to 0.44. The ascent from X=3.5 at 0.24 stopped at X=5.194473 on the upper support. The descending cart from X=12.5 stopped at X=10.328544. On departure, using the support height and applying the last grade's acceleration without an additional change for extrapolated elevation reproduced all 16 packed positions. The existing energy adjustment remains active between connected segments.

A second group of 16 started from both sides of level tracks at 0.22. Starting at Y=4.5 or 5.999 gave an eastbound endpoint of X=6.176392. At Y=6 it took one extra airborne step, finishing at X=6.212572. The launch from Y=16 caught the last rail. From Y=32 it overshot the track, landing on grass and finally settling at X=6.625006. Waiting only three seconds in the initial Rust test caught that cart at packed X=211. It crosses into 212 on tick 65. The regression now waits for that packet. The landing comparison needed no additional production change.

These fixtures cover empty passenger carts. They do not establish the equivalent result for occupied or coupled carts.
