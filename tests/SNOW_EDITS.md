# Player edits on snow

In disposable flat worlds both original 1.2.5 players saw a single layer on stone, leaves, wool, TNT and snow blocks. Both fences, glass, ice, panes, a bottom slab and ordinary stairs rejected it. Additional trials rejected upper slabs and all five inverted stair materials. Removal of the support took the layer with it without a snowball or snow item drop. A push and a sticky pull of a wool support also left no layer or item.

A staged stack of five snow items with damage 7 was used in Survival on the original. One placement spent one and produced block 78 with metadata zero. Repeated clicks on the layer and its support left four items with damage 7 and no thicker layer. This trial supplies the test items directly and makes no claim about obtaining them in ordinary Survival.

In the replacement trial a side click on the layer placed stone in its cell. Clicking underneath a layer with a slab item made a bottom slab. A torch placed by clicking the layer stood upright. Clicking a neighboring wall put the torch on that wall in the same cell. Dust replaced the layer only on a direct click. Signs and doors failed when the layer itself was the clicked support. A sign replaced the snow when placed on the adjacent wall or the solid floor beneath it.

```sh
for mode in inventory materials replace; do
    python3 tests/reference_gameplay.py "$JAR" --snow-edits "$mode"
done
for mode in mounted pull-mounted; do
    python3 tests/reference_gameplay.py "$JAR" --at 15 4 8 --piston "$mode" --piston-load 78
done
cargo test --locked -- interop_tests::snow_edits:: interop_tests::piston_mounts::
```

The two Rust Survival scenarios compare changes at a chunk boundary, metadata and inventory after restart, the detached layer on a mined support and the neighboring layer remaining on leaves. The existing piston pair also pushes a snow-covered support with a wall button. Only the button drops.

As a separate control, the [mixed surface course](hinge-collision-evidence.md) was exported and replayed on the original. Its 25 marker heights and all 40 movement checks passed. The snow marker heights in protocol units were 132 for metadata 0 through 2, then 148 for 3 through 7. No changes were made to collision, snow generation or melting. Arbitrary combinations of special items, custom layers and genuine client rendering are unverified.
