# Fence gate and trapdoor collision

Run the two Kousaka wire scenarios with OUT set to a new empty temporary directory. Set JAR to the operator's original 1.2.5 server.

```sh
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked interop_tests::collision
for id in 107 96; do
    python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/$id"
done
```

An early player watches twenty diamonds fall on each grid. A second player joins after they settle. The Java probe checks the late player's spawn packets, which give absolute coordinates independent of earlier movement packet rounding. Both Kousaka players verify the same heights. Metadata 0 through 7 exercises each facing and its open state. Additional drops bracket each edge and check metadata 8 through 11.

| Observed surface | Top above block base | Horizontal coverage |
| --- | --- | --- |
| Closed gate | 1.5 | Middle quarter across Z for facings 0 and 2, across X for 1 and 3 |
| Open gate | No collision | None |
| Flat trapdoor | 3/16 | Full cell |
| Upright trapdoor | 1 | Outer 3/16 on its attachment side |

For a gate at (2, 4, 2), Java accepted the player's center at Z=2.1374 and corrected Z=2.1376 to the previous position. The server accepted feet 0.0624 below the top of both surfaces and rejected a 0.0626 overlap. An observer verified the player's height on each top. Kousaka checks these vertical tolerances, the previous position after rejection, walking into an open hinge, and safe feet on rejoin after a clean restart.

The player correction concerns entry into these shapes. Exact swept movement through large gaps, hinge movement against pistons and graphical client play remain unverified. Other player movement validation and respawn packet ordering are unchanged.

## Cauldron

The same export produces an additional course for `python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/118"`. Both servers now show the player standing in the center at Y=4.3125 or on the edge at Y=5. At ground level 4 the original accepted feet at 4.2501 and returned the previous position at 4.2499. On the inner floor the horizontal player threshold fell between X=2.3624 and 2.3626.

The twenty diamonds settled with centers at Y=4.4375 on the inner floor or Y=5.125 on the lip. Drops at 0.2499 and 0.2501 from the edge bracketed the wall thickness at 1/8 block after subtracting the item radius. Empty and filled cauldrons shared the same stationary collision shape. Kousaka also checks both players' heights after restarting with one player on the inner floor and the other on the lip. Moving cauldrons under piston pressure have no equivalent grid comparison.
