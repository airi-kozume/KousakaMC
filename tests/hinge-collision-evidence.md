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

## Stair treads and slabs

The same export includes three additional courses for `--shape-world "$OUT/53"`, `--shape-world "$OUT/44"` and `--shape-world "$OUT/stairs"`.

The original grid gave packed Y=148 for a diamond on a lower tread or slab and 164 on a high tread, upper slab or double slab. Offsets of 0.3749 and 0.3751 bracketed the middle step after accounting for the item radius. Tests span five historical stair IDs, four facings, inverted and high-bit metadata, and six slab variants. Kousaka previously stopped every drop at the top of a full cube on the stair grid.

The original accepted walking from lower slab to lower tread, up onto an upper slab across X=16 and down the opposite stair. At feet height 4.5 the original accepted X=15.2624 and rejected X=15.2626. A path on a lower slab floor under an inverted stair had headroom at X=4.2 and produced a correction at X=4.5. Two boats dropped alongside a stair, with their initial centers 0.0002 apart in X, came to rest half a block apart vertically. Late peers saw the same fixed-point heights on Kousaka and Java. The Rust players also rejoined on the low tread and below the inverted stair after restarting.

These checks concern stationary stair and slab shapes. Placement and metadata rules are unchanged. Moving-piston combinations, mob path selection and graphical feel on the steps have no equivalent comparison here.

## Wooden and iron doors

Run the same export with the additional courses `--shape-world "$OUT/64"` and `--shape-world "$OUT/71"`. Each course contains 16 combinations of facing, hinge and open state. Four different items fall 0.3124 blocks from each door's four edges. The late observer saw a single item rest atop the door at packed Y=196 and the other three on the ground at Y=132. Closed faces in metadata order lie against the negative X, negative Z, positive X and positive Z edges. Opening advances one edge in this order for upper metadata 8 and retreats one for 9. Kousaka previously caught all four items above every door.

The original rejected walking into the closed wooden pair across X=16. After opening one via its upper half and the other via its lower half, a player walked between the two doors. The original accepted X=15.4251 but corrected X=15.4249 at Z=14.5. This agrees with a 3/16 door thickness and the same player overlap allowance as for trapdoors. The two Kousaka players additionally checked the open pair after a restart with the first player standing in that gap. No equivalent moving-piston, malformed half-door or graphical client checks were performed.

## Ladders and vines

The collision export also includes a Survival course. Use `python3 tests/reference_gameplay.py "$JAR" --ladder-world "$OUT/65"` for the original. The two players switch out of Creative before moving.

All four ladder facings caught a diamond at 0.2499 blocks from the wall and let the ones at 0.2501, 0.3124 and 0.3126 through. The item radius is 1/8, leaving 1/8 for the ladder. With the supporting block at Z=4, the original accepted Z=3.6374 and corrected Z=3.6376. Climbing uses the feet cell even when the player stands clear of the rungs.

Both players climbed six blocks on separate ladders. One descended at 0.15 per tick while the other stepped off the side and fell onto grass after join protection expired. The first retained all 20 health, the second dropped to 17. Both observed the other player's top and landing positions. The first then climbed and descended a supported vine column with no health loss. The synthetic clients supply the movement samples. These trials establish collision, accepted movement and fall damage for these paths. They do not measure graphical control speed, mob climbing or continuous high-speed trajectories.

## Enchanting table and brewing stand

Repeat the collision export above with `--shape-world "$OUT/116"` and `--shape-world "$OUT/117"`. All twenty diamonds on the table ended at packed Y=156. A player stood at 4.75, with the original accepting 4.6876 and correcting 4.6874.

On the empty stand, item centers at 0.3124 and 0.3126 from the edge bracketed the central post after subtracting the 1/8 item radius. Both axes gave the same result. The player stood at Y=4.875 on that post and 4.125 on the base. The observer saw packed item heights of 160 and 136, respectively. Feet on the base reached X=2.1999 but the original corrected X=2.2001. The two Rust clients returned to both surfaces after restart.

The measured cases concern an unoccupied stand. Occupied stands use the same shape. Existing brewing and enchanting tests exercise UI and recipe handling separately.

## Mixed surfaces

Run the collision export followed by `python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/88"`. The mixed grid compares 25 diamond landings and includes full stone, grass, single and paired wooden chest controls. The original and Kousaka gave the following heights above the block base.

| Block | Collision height |
| --- | --- |
| Single and paired chests, hydrated farmland | 1 |
| Soul sand | 7/8 |
| End portal frame | 13/16 |
| Frame with eye | 1 at center, 13/16 on the rim |
| Bed | 9/16 |
| Repeater | 1/8 |
| Lily pad | 1/64 |
| Snow layer metadata 0 through 2 | 0 |
| Snow layer metadata 3 through 7 | 1/2 |

The eye rose above the rim only under the central 6/16 square. Both players observed the moving player's position on the rim. Item offsets of 0.1874 and 0.1876 from the edge bracketed the rise on X. At rim height the original corrected player centers at 0.0751 but allowed 0.0749 on both X and Z.

The Java movement probe additionally tested positions 0.0624 and 0.0626 below the measured surface. Rust players repeat those correction checks except where the only obstacle was the grass under thin snow. A diamond's fixed-point Y alone cannot distinguish lily height from zero, so the pad comparison uses the player's correction threshold. The scope is stationary surfaces, including drops and standing height. Soul sand walking speed, general full-cube movement validation, web motion, cactus damage to items and piston heads need separate checks.

An independent repeat of the mixed grid also matched all 25 packed heights and 40 original movement checks, including the rim of the End portal eye.

## Irrigated surface control

The Windows assorted surfaces test observed farmland (60, 6) instead of
(60, 7) in cell 6. Replaying plant seed 4917 on Linux reproduced the
same change between Builder and Watcher. The water was below soil level.
The fixture places the off-course basin at soil height and forces that
tick before Watcher joins. Production crop and collision logic is unchanged.
