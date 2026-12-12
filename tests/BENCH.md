# Crafting table comparisons

Run `python3 tests/reference_gameplay.py "$JAR" --bench` and `cargo test --locked -- builders_check_workbench`. Both read the test expectations in bench.txt. The production recipe matcher is independent of this file. Each row begins with output item, count and damage, followed by up to three rows of three ingredient IDs. Zero represents an empty cell. A vertical bar introduces uniform input damage for lapis lazuli.

Two protocol clients used Creative supplies, placed a workbench, clicked individual ingredients into the grid, took the result and checked the equipped output from a second connection. The original accepted all 43 patterns. This includes one sign, two stick fences, six Nether brick fences, six of each of six slab types and four of each of five stair types. The cauldron recipe produced item 380. Predicting block 118 failed. Before the change Rust rejected the first sign. During validation the Rust client also exceeded the connection rate limit after ten consecutive recipes. The regression now pauses 200 ms between workbench sessions.

These trials check crafting, output stacks and equipment. They do not establish placement, use or collision behavior for each result. Cauldron filling and washing are outside these trials. Genuine-client crafting is still open.

The expanded trial adds five reversible pairs for iron, gold, diamonds, lapis and gold nuggets. It also checks the eight-nugget golden apple and three brewing ingredients. Both contiguous and widely separated inputs worked for fermented spider eyes, glistering melon and magma cream. Their positions can vary in either grid.

## Stairs and slabs

Run `python3 tests/reference_gameplay.py "$JAR" --slabs` and `cargo test --locked -- interop_tests::slabs::`. Both observers read stair metadata 2, 1, 3 and 0 for successive quarter turns, plus four when attached to the underside of a block. Upper slabs carry bit eight. Both servers joined a wooden lower slab by clicking its top, an upper stone-brick slab by clicking underneath, and brick slabs with two successive clicks on the same supporting side. Different variants remained distinct. Mining the three double slabs with a diamond pick produced six individual items retaining material metadata.

Rust players additionally reconnect after server restart and check that all eight Survival halves were spent. Collision inside the stair profile, obstructions during joining, unusual metadata, drop timing and graphical rendering need additional checks.
