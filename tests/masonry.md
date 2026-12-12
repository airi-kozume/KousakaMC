# Mining bricks, sponges, netherrack and iron doors

Run `python3 tests/reference_gameplay.py "$JAR" --masonry TOOL` with
0 for an empty hand, 270 for a wooden pickaxe or 278 for diamond. The
Creative builder places three single blocks and two iron doors and
changes to Survival. Each trial sends start and finish together. This
measures how long the server waits for completion. Both network players
check the cleared cells and loose stacks.

| Target | Hand | Wood | Diamond |
| --- | ---: | ---: | ---: |
| Netherrack | 2.0 s | 0.3 s | 0.1 s |
| Brick block | 10 s | 1.5 s | 0.4 s |
| Sponge | 0.9 s | 0.9 s | 0.9 s |
| Lower iron door | 25 s | 3.75 s | 1.0 s |
| Upper iron door | 25 s | 3.75 s | 1.0 s |

These are rounded Java observations. Each pick returned the block or
one door item. An empty hand recovered the sponge and the upper-panel
case only. In the latter case the item appeared in the **lower** cell.
Both door halves vanished, even without a drop.

The Rust workbench tests repeat all three tool choices across a chunk
boundary and verify the cleared course after a restart. The cases also
check the mining budget in ticks. Network timing can vary by one tick.

## Infested stone

Use the same command with `--infested hand --difficulty 1`, then repeat with
`pick` and `creative` in place of `hand`. Repeat the hand run on difficulty 0.
Two original-server clients watched three placements per run. Item 97 with
damage 0, 1 and 2 always placed block 97 with data 0. Each dig produced
one shared silverfish at the center of the block, feet at block Y, and no
stone, brick or monster egg. Survival took about 1.15 seconds with either
an empty hand or a diamond pick when finish followed start immediately.
Creative released the mob on the initial dig. On Peaceful both clients
received spawn followed by removal.

The Rust regression also uses previously saved block metadata 1 and 2
and checks the surviving mob after reopening the world. The reference
placement trials only exercise data 0 after placement. Silk Touch, blasts,
silverfish burrowing and calls for help need separate comparisons.
