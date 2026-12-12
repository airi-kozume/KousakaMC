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
