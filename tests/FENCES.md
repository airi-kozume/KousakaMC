# Fence collisions and gate connections

Run the two-client Rust scenarios on a fresh export, then use the original Java server and its two protocol clients.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked interop_tests::collision
for id in 85 113; do
    python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/$id"
done
```

Both servers gave the same 25 landing heights on each course. A falling diamond at offset 0.2499 missed the post, while 0.2501 hit. An isolated post occupies the middle quarter of the block and extends 1.5 blocks high. At (2,4,2) the original accepted a player at Z=2.1374 and corrected Z=2.1376. It accepted Y=5.4376 over the center and corrected Y=5.4374. The Rust players check the same thresholds.

Wood and Nether brick each join their own type. They remain separate next to one another. Each joined wooden gates in all four tested states (metadata 0, 1, 4 and 5), stone and double slabs. Neither joined glass, glass panes, single slabs, stairs, leaves, glowstone, pumpkins, jack o'lanterns or melon blocks.

An east/south corner caught a diamond at offset (0.8,0.8). A supplementary original-server survey dropped diamonds over all four quadrants at offsets 0.2 and 0.8. The southeast corner caught only the southeast quadrant. Adding a western connection caught both southern quadrants. Adding all four connections caught every quadrant. The stationary collision volume is therefore a rectangle. Supplementary material checks found connections to wool, logs, planks, snow blocks and stone bricks. TNT, chests, farmland and ice remained separate. Unmeasured blocks and moving pistons still need comparison.

In Rust, one Survival player builds a gate between posts at X=15 and X=17. The watcher checks the new arm blocks the previous walking path even after opening the gate. The watcher walks through the middle of the gate and both see the builder reclaim one post, then a restart preserves the other post, the open gate and feet at Y=5.5. Placement normalizes metadata to zero, matching original probes with Creative item damage 7.

## Material controls

Original `--enchanted-tool TOOL 0 0 BLOCK` trials timed the removal with a second client. A diamond axe took 0.399 s for wood. A diamond pick took 0.398 s for Nether brick and a wood pick 1.475 s. Each recovered one fence. With cobblestone in hand the original took 2.995 s for wood and 9.963 s for Nether brick. Only wood dropped.

A separate two-player furnace survey with sand input found that a wood fence fueled 300 ticks. A Nether brick fence, iron bars, glass pane and lit redstone torch each stayed in the unlit slot. Existing fuel handling already matched. Graphical client movement remains unverified.

During regression testing the unrelated pressure plate scenario `items::a_thrown_diamond_holds_a_wooden_plate_and_pigs_operate_stone` once timed out after the Farmhand selected wheat. The last confirmed state was a pressed stone plate at (8,4,12) and open iron door (9,4,12). No fences or gates were present. An isolated repeat passed in 6.67 s and the repeated 36-test group passed. The timeout remains unexplained.
