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
