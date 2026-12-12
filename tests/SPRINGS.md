# Overworld wall springs

## Original server survey

Run `python3 tests/reference_gameplay.py "$JAR" --spring-survey 12529 0 0`, then repeat at 1024 1024. The clients explore independently and intersect the chunks they received. The survey excludes Y below 11, connected sources, sample edges, roofs or floors other than stone and walls with fewer than three stone neighbors. It also groups larger connected pools separately. Sample sizes vary with streaming.

At the origin, 117 shared chunks included 61 water springs and 18 lava springs. The source blocks were stationary 9 or 11 with metadata zero. Fifty-nine water outlets were stationary 9 with metadata 1. The other two still flowed as 8 with metadata 1. Every lava outlet was stationary 11 with metadata 2. Both players agreed on every source and on its received block light. Only nine of those 18 lava sources had light 15. The other nine reported zero. This server computes the full light field for generated lava.

The 120 shared ocean chunks at (1024,1024) included only six qualifying water springs and a lava source with cobblestone in its opening. These are examples, not a target per-chunk count.

## Implementation

A candidate starts inside stone with a single air opening. The same flow calculator used by ordinary liquid ticks fills a temporary map. The candidate is accepted only when a final update changes no cells. This avoids scheduling fresh springs in columns loaded solely for lighting. Incoming player edits can still start normal fluid timers. The KousakaSprings marker keeps the policy of older cells and protects the nearest column of each neighboring cell.

Placement and frequency remain estimates. The generator skips springs that would displace plants, reach inhabited village plots, touch other liquids or require another chunk to settle. Synthetic clients only.

## Rust checks

Run `cargo test --locked -- spring village_foundations bucket_ channel_ lava_ waterfall_`. Two Survival clients inspect the source and first outlet, collect a bucket and watch both cells empty. The observer returns after restart to see the far end of the stream drain. The saved player inventory must hold the filled bucket.

| Seed 12613 | Source | Outlet | Stream end sampled |
| --- | --- | --- | --- |
| Water | (249,20,58) | (249,20,59) | (246,16,59) |
| Lava | (-8,15,98) | (-8,15,99) | (-12,13,101) |

The lava players see block light 7 across the cell boundary at (0,15,100). Separate save checks explore a second lava spring at (180,35,120) from either side of the boundary. A prior region without a spring marker keeps stone and darkness. Two new regions receive lava and light 13 at (180,33,128). Both configurations check the previously saved column byte for byte, the loaded column count and absence of generated liquid timers. Another test sets a pending lava timer at the edge of the cave, saves, restarts and confirms that the timer waits for the neighboring chunk. The village center control compares the entire column's block IDs and metadata against generation without springs.

## Original server reading the exported terrain

Create a new empty folder and set `KOUSAKA_QA_SPRINGS` to its absolute path for `cargo test --locked two_cavers`. Then run `python3 tests/reference_gameplay.py "$JAR" --spring-world "$KOUSAKA_QA_SPRINGS/water"` and repeat with `lava`. The script works in a disposable copy of each fixture.

Both pairs of Java clients saw the same source and outlet metadata. The original served light 15 at the lava outlet and 7 in the neighboring cell, matching the Rust clients. Both bucket types filled correctly. The Java water trial also drained the end of the stream. The Java lava stream receded more slowly. One run removed the mouth but left the far end after 45 seconds. Another still showed lava at the mouth at that point. The script samples both clients for up to three minutes to make this discrepancy visible. Liquid timing after player edits remains a separate parity issue.
