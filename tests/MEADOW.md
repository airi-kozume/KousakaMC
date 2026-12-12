# Grass, ferns and flowers

## Dedicated server observations

Use two wired clients with fresh flat land via `python3 tests/reference_gameplay.py "$JAR" --meadow grow` or `--meadow flowers`. The helper equips test items and prepares soils using Creative before Survival cuts. Both observers compare the plots. All trials ran locally against an unmodified 1.2.5 server.

* On flat grass five trials yielded 23, 22, 22, 19 and 27 new plants on the first bone meal application. After three applications the plots held 39, 44, 40, 34 and 42 plants. The hotbar decremented once per dose, including when a plant already stood at the center. The 199 cells across all five finished plots included tall grass (31:1), 14 yellow flowers and 5 roses. Shearing the four nearest grass cells yielded four grass items with metadata 1 and took four durability.
* Fern, yellow flower and rose placement on dirt, grass and farmland succeeded. Placement on sand, stone and mycelium failed. Shearing one fern and one yellow flower yielded a fern (31:2) and the flower (37:0), costing one durability in total. Breaking the dirt below a rose yielded dirt and a loose rose.
* The bench accepted a single yellow flower for two dandelion yellow dyes and one rose for two rose red dyes.

## Rust regressions

Run `cargo test --locked interop_tests::meadow::`. One pair of Survival players fertilizes a field at (15,3,15), compares each resulting plot, keeps stone and dirt controls clear, shears the nearest grass, and checks durability and plant persistence after restart. Another pair plants across the six soil types, shears a fern and a flower, crafts each dye and checks retained equipment and inventory after restart.

Plant distribution is a statistical approximation. Uneven terrain, low light, additional dyes and exact flower selection probabilities remain outside the comparison. Graphical client confirmation is outstanding.

## Soil under cover

Run `python3 tests/reference_gameplay.py "$JAR" --soil-spread`. On the original dedicated server two observers visited 25 fresh native plots for 45 seconds. The clients agreed on 137 grass and 126 mycelium blocks reverting to dirt under stone. Dirt under glass gained 35 grass and 33 mycelium blocks. Uncovered dirt gained 76 grass and 77 mycelium blocks. These are sample counts, not guaranteed rates.

Run `cargo test --locked -- gardeners_watch_both`. Two Survival peers watch exposed and glass-covered dirt across X=16. Random tick seeds 12529 through 12568 drive the shared field. The peers check both kinds of soil spreading and dying under stone, protected dirt staying bare and the saved field on return. Generation now counts tickable blocks before structure edits in both the Overworld and Nether. This ensures raw terrain writes and native column reloads use the same eligibility test.

The soil model samples four candidates, up one to down three with one block of lateral reach. Source light nine and destination light four are working thresholds. Exact light cutoffs, vertical reach and rates still need dedicated comparisons. A genuine client has not checked these transitions.

## Dead bushes and replacement clicks

Run `--meadow brush` on the original. Two protocol players tested eight replacement clicks each for tall grass and a dead bush. A click on a plant kept the face when placing a bottom-facing slab or a wall torch, unlike a click on snow. Stone replaced the plant. Dust refused to occupy its cell. A sign mounted on the neighboring wall could replace the plant, though clicking the plant as the sign support failed. A direct door click failed too.

Six dead bushes were placed on sand. The Survival player sheared three and mined the remaining three holding cobblestone. Both observers saw the same three item 32 entities. Reconnecting revealed the shears were still at damage zero. Other probes rejected placement on grass, dirt, stone, sandstone, leaves, glowstone and soul sand. A dead bush item with damage 1 gave a block with metadata zero. Repeated placement over a bush left the Survival count unchanged.

Two new paired Rust scenarios under `interop_tests::meadow::` exercise placement, loss of sand support, shearing, empty-hand mining, failed replacement with dust, orientations and restart state. These cases do not cover all items, full light-driven plant behavior or genuine client rendering.

## Wild desert bushes

The paired survey `python3 tests/reference_gameplay.py "$JAR" --wild-stalks 2340 -600` reported 36 bushes in 91 shared chunks. Repeating at 2500 -600 found 18 in 90 chunks. All had metadata zero on sand in desert or desert hills. Nearby examples included (2440,71,-571) and (2439,71,-570). Totals vary with the shared chunk window. A third trial at 2660 -600 failed a vegetation count comparison between observers. Repeating there produced an agreed 80-chunk sample containing just 17 desert cells and zero bushes. The failed sample was excluded. The runner now reports the affected section, species and counts on any repeat mismatch.

Rust decorates newly generated desert sand after cactus and cane, away from village sites. Grouping and frequency approximate the observations. The implementation does not claim identical biome placement, patches or random draws. The Survival pair in `cargo test --locked two_foragers_shear` uses generated terrain only on seed 12613. They shear the bush at (-216,69,-282), collect and plant it again, clear a neighbor without shears, and return after restart. Both read the newly planted bush, cleared spot and untouched third plant. The shears still have zero damage.
