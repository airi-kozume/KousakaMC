# Iron bars and glass panes in protocol 29

## Original server and Rust observations

Use an empty temporary directory for OUT and the original 1.2.5 dedicated Java server for JAR.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked interop_tests::collision
for block in 101 102; do
    python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/$block"
    python3 tests/reference_gameplay.py "$JAR" --enchanted-tool 278 0 0 "$block" --tool-rounds 2
    python3 tests/reference_gameplay.py "$JAR" --enchanted-tool 278 33 1 "$block" --tool-rounds 2
done
python3 tests/reference_gameplay.py "$JAR" --enchanted-tool 270 0 0 101 --tool-rounds 2
python3 tests/reference_gameplay.py "$JAR" --enchanted-tool 4 0 0 101 --tool-rounds 2
python3 tests/reference_gameplay.py "$JAR" --enchanted-tool 278 33 1 20 --tool-rounds 2
```

Each course drops 25 diamonds. The Java observer joined after settling and recorded packed Y 132 or 164. Two Rust observers saw those same final heights on both courses. An isolated block has two crossing strips 1/8 block wide. Connecting to one neighbor leaves a single strip from the shared face to the cell center. Item positions 0.3124 and 0.3126 bracketed a strip edge, and 0.3749 and 0.3751 bracketed the inside end after accounting for item radius. At X=2.15 the original server accepted feet at Z=2.1999 and corrected Z=2.2001 for an isolated block at (2,4,2).

The middle twelve samples hold a like neighbor to the east and check the west arm. Stone, solid glass, the same pane material, double slab, leaves and glowstone connected. Air, the other pane material, single slab, wood fence, wooden stairs and ice did not. The remaining samples exercise turns and rotated arms.

| Block | Java tool | Elapsed seconds | Drop |
| --- | --- | --- | --- |
| Iron bars | Diamond pick | 0.923–0.950 | One bar |
| Iron bars | Wood pick | 3.728–3.767 | One bar |
| Iron bars | Cobblestone in hand | 24.998–25.036 | None |
| Iron bars | Silk Touch diamond pick | 0.957–0.961 | One bar |
| Glass pane | Plain or Silk Touch diamond pick | 0.445–0.450 | None |
| Solid glass | Silk Touch diamond pick | 0.441–0.446 | One glass |

Each mining trial used a Survival miner sending dig start and finish 50 ms apart and a second builder checking the block and drop. An additional run with Creative item damage 7 on both bars and panes produced metadata zero on placement.

The Rust Survival regression places the same nonzero item variants across X=16. A second player moves into the gap as each connection changes. Both check block changes and drops after the diamond pick recovers bars or the Silk Touch pick shatters a pane. A restart verifies the gap, the remaining block and the observer's feet. This does not establish all possible neighbors, collision while moving with pistons, or genuine graphical client behavior.

## Independent comparison of earlier work

Fresh exports on e1cfa6a passed all six Rust collision regressions and all original shape probes for 107, 96, 118, 53, 44 and stairs. Both door grids and paired wood-door walking on e4fceb8 also matched the original server. See [hinge evidence](hinge-collision-evidence.md).

## Keeping the landing course dry

Windows reproduced a transient landing of Y=145 in the leaf cell beside the ice control. The old grid put glowstone three blocks from ice, inside the random thaw range. Exchanging the glowstone and solid glass controls keeps both required connections, moves the light away and preserves the full expected height array. Both peers now check that ice is still present and receives less than nine block light. Fresh Java exports for 101 and 102 passed all 50 heights and the player boundary checks.

The leaf control also had metadata zero with no log. Replaying tick seeds 4518 and 3688 removed the leaf at (7,4,11) even with the glowstone moved. Keeping it as player-placed foliage (metadata 4) preserves the pane connection. Both seeds and assertions on the leaf and ice remain in the network test. The initial Windows height alone cannot tell which random ticks happened on that run.
