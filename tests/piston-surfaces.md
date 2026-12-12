# Stationary piston contact

Use the operator's original 1.2.5 Java server and a new temporary directory.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked piston_head_surfaces
for grid in 34 vertical; do
    python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/$grid"
done
```

Both courses start with powered, already extended normal and sticky pistons. The horizontal grid contains 84 drops and the vertical grid contains 32. A second run of the original-server probe independently confirmed all 116 landings and 25 player movement checks.

* The head plate is 1/4 block thick. The adjacent extended base leaves its front quarter clear. Over the upward base, a falling stack tucked under the head rested at packed Y=188 above a base at Y=5. Under the downward base it rested on the head plate at packed Y=204 above a head at Y=6.
* Both vertical shafts stopped sideways items with their centers 1/4 block from the near edge. With the item radius of 1/8, that leaves a central shaft 1/4 wide on X and Z.
* Faces 2, 3 and 5 supported drops on the horizontal shaft at packed Y=152 above a base at Y=4. The shaft runs from 3/8 to 5/8 high and spans the middle half across the horizontal axis. The original corrected players just underneath the suspended shaft at Y=4.6376 and admitted them at 4.6374.
* Face 4 behaved differently on both original runs. Drops landed at packed Y=156. Under the suspended shaft, Y=4.5124 passed and 4.5126 drew a correction. The contact runs from 1/4 to 3/4 high. Additional normal and sticky probes bracketed its high X boundary at 5/8 and high Z boundary at 1. Its low X edge is modeled at 3/8 by symmetry. The adjacent plate obscures that edge for the tested item width.

Both Rust players observe the drops and check the moving player's position. A further Rust restart restores feet on the horizontal shaft or below the downward head. The tests use stationary geometry. Existing movement, push intervals, power and block transitions have separate regressions. Dynamic moving head geometry, unusual malformed saves and graphical play have no equivalent comparison here.

The original wool press regression attempted to move the builder back into the retracted base at (15.5, 4, 8.5) before making the sticky piston. The Java server corrected that move to (15.5, 4, 5.5) and accepted (14.5, 4, 8.5). The builder now uses the clear path one block west and retains all crafting, mechanism and restart assertions.

```sh
python3 tests/reference_gameplay.py "$JAR" --piston push --cage 15 4 8
```
