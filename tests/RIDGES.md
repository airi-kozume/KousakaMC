# Desert Hills, Forest Hills and Extreme Hills Edge

Two protocol clients surveyed the original Java 1.2.5 server, seed 12529. Use `python3 tests/reference_gameplay.py "$JAR" --ridges 12529 X Z`. Each row is a separate visit, so regions can overlap. The clients check complete biome arrays and compare blocks down from open sky. Changed sites are reported separately and skipped in surface counts. For example, at (-128, 512), three positions showed a leaf metadata change from 8 to 0 between arrivals.

| Visit X, Z | Common columns | Biome sampled | Sites | Y range | Observations |
| --- | ---: | --- | ---: | --- | --- |
| 2500, -600 | 110 | 17 | 4,758 | 61–76 | 3,799 sand surfaces, 16 bushes, six cactus bases and three cane bases |
| 2420, -600 | 110 | 17 | 4,474 | 62–78 | 3,466 sand, 1,008 water surfaces, 15 bushes, six cactus bases and one cane base |
| 0, 0 | 124 | 20 | 3,101 | 58–101 | 490 borders with Extreme Hills, also ice plains, desert and both river types |
| -128, 512 | 124 | 20 | 2,534 | 59–95 | 305 borders with Extreme Hills, also forest, taiga and river |
| 768, 768 | 124 | 20 | 3,185 | 62–88 | 430 borders with Extreme Hills, 485 with plains, 19 oak log bases |

At (2420, -600) the most common Desert Hills profile was three sand blocks over sandstone (1,561 sites). Two and four over sandstone were both common (638 and 376). Some sites had stone directly below sand. The hills were sometimes submerged. Elevation alone does not separate the two deserts.

### Forest Hills

Repeat with `--ridges 12613 -80 400` and `--ridges 12613 96 432`. Both windows showed Forest Hills touching only Forest. The first survey had 11,831 hill sites with 214 oak and 78 birch log bases. A repeat with 123 shared columns had 214 and 77. The second window had 15,617 hill sites with 315 oak and 83 birch bases. Counts are approximately 6.3 to 6.5 log bases per full hill chunk. Branches can also start a run of vertical logs. [The wolf census](WILD_WOLVES.md) covered the same seed and coordinates.

## KousakaMC

Revision 5 of the existing regional `KousakaCanopies` policy uses existing relief, retaining established heights and tree origins. Desert Hills use the local ridges and high parts of a desert. Their dunes have two to four layers of sand and zero to three of sandstone. Temperate forest interiors include raised forest and keep the same tree density as their forest surrounds. The mountain margin samples adjacent terrain ten blocks away. The existing weather code already excludes both deserts from rain. Existing village grades and their margins are exempt.

Location, widths, elevations, climate transitions and frequencies are estimates. The Java sample includes lower terrain than the raised KousakaMC mountain ridges. These are protocol tests and synthetic client observations. A genuine client check is outstanding.

Run `cargo test --locked -- ridge desert_hills prior_islands forest_and_taiga_packs resident_tests smithy two_smiths`.

* Two protocol clients dig across the desert boundary at (352, 81, -130) and the mountain boundary at (192, 88, -145). They compare drops and revisit both excavations after restart.
* A 16-column Desert Hills sample has all three tested sand depths over both stone and sandstone, plus eight cacti and sixteen dead bushes.
* A save test samples the unmodified seven-block strip beside an older cell before and after restart. It compares block IDs and metadata with version 4 and verifies the old saved column is byte-identical.
* An independent seed 49 test checks separate `KousakaResidents` policies with an old smithy chest site and a newly explored furnace site. The missing marker, cottage-only marker and smithy marker survive two restarts. Only the last produces the adjoining furnace.
* The seeded animal pass in Forest Hills near (512, 89, -231) is replayed with two Survival observers. They compare the four wild adults, grass support and positions and recover all four after restart.
