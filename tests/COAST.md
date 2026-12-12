# Beaches in 1.2.5

## Original server observations

Run `python3 tests/reference_gameplay.py "$JAR" --coast 12529 2500 -600` and repeat at `-128 512`. Both observers checked biome arrays in common streamed columns. The survey counts matching terrain surfaces and logs changes between the observers' arrival times separately.

| Coordinates | Shared columns | Beach sites | Surface results |
| --- | ---: | ---: | --- |
| 2500, -600 | 110 | 3,918 | 2,254 water, 1,664 sand, six sugar cane bases and one cactus |
| -128, 512 | 124 | 1,929 | 1,617 sand, 245 still water, 63 stone, four flowing water and one sugar cane base |

At the desert shore sand was exposed from Y62 to Y68 and extended below sea level. Of the exposed sites, 708 had three sand blocks above sandstone and 449 had two. Several hundred had stone directly below sand. The second beach beside forest and taiga extended to Y81, with tree crowns reaching across the boundary. The biome includes both submerged and exposed ground.

## KousakaMC

Run `cargo test --locked beach -- --nocapture`. Revision 6 of the existing regional terrain policy locates sand along ocean and land interfaces using the local relief. In 16 sampled columns near (64,134) on seed 12613, 278 sites had exposed sand, 828 had sand or clay beneath the water and one held natural sugar cane. Two Survival peers checked the boundary at X64, planted two cane blocks on sand using water in the neighboring chunk, restarted and harvested the upper block. They saw the same dropped item and the lower plant stayed rooted. At a separate upgrade boundary a seven-block strip kept the version 5 terrain and the original saved column with a plank edit was byte-identical after two reopens.

The width, dune depths and sites are inferred. Heights follow KousakaMC's existing relief and sand placement currently stops at Y72. Cold coastlines, existing swamps, jungle and settlement margins retain their prior treatments. No graphical client check was run.

## River, Frozen River and Frozen Ocean

Each Java trial used `python3 tests/reference_gameplay.py "$JAR" --coast SEED X Z`. Two players recorded the following shared samples.

| Seed | X, Z | Biome | Shared sites | Observations |
| --- | --- | --- | ---: | --- |
| 12529 | 2500, -600 | 7 | 4,713 | 4,653 still water surfaces, most often seven blocks above sand or dirt |
| 12529 | 512, 256 | 7 | 3,945 | 28 lily pads where the river passed through swamp |
| 12529 | 0, 0 | 11 | 749 | 697 ice blocks at Y62, 34 still water surfaces, patches of snow on land |
| 9 | 2064, 1952 | 10 | 4,163 | 3,827 ice, 164 still water, 35 flowing water, 127 grass, nine sand and one surface changed between joins |

The two most common depths under the frozen ocean surface were 16 and 15 blocks. Beds included both dirt and sand. The frozen river had shallower water, frequently seven blocks deep including surface ice.

Run `cargo test --locked -- river frozen_ocean old_ocean beach existing_world_frontier` for the focused Rust checks. Version 7 of the regional terrain policy carves channels in lower terrain, tapers the cuts near villages, oceans and older cells, and freezes channels and deep basins in cold climates. Terrain and trees consult the same river grade. The initial implementation cut through both a tested beach and the edge of a frozen cove. The ocean taper corrected both regressions and their existing tests remain unchanged.

* Two Survival players put a lily pad on an open river at (-128, 62, -312) and walk on an icy river at (-384, 62, 128). The pad and a cobblestone marker survive restarts. Both sites cross generation boundaries.
* A separate pair crossed a frozen basin at (-640, 62, -248), observed 16 water blocks below the ice, broke through without recovering ice, and revisited their marker on restart.
* Older version 6 cells remain byte-identical. Tests compare both directions of exploration at a frozen river crossing and prove that a previously unfrozen boundary stays open beside newly generated terrain.

Widths, paths, ice coverage, frequency and shoreline transitions are approximations. The generator does not attempt Java seed matching or full hydrological connectivity. The observed rare openings in the middle of newly frozen water are not deliberately generated. These checks use synthetic clients.
