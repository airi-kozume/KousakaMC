# Torch attachment and detachment

The original 1.2.5 server accepted these two-client trials on fresh flat worlds.

```sh
for mode in materials upper priority; do
    python3 tests/reference_gameplay.py "$JAR" --torch-support "$mode"
done
cargo test --locked interop_tests::torches::
```

Both peers checked 16 support materials with each torch, plus upside-down placement for five stair materials and a slab. East of the support there was a hole under the target, west there was a solid floor. The clients compared block IDs, metadata, loss of support and detached drops.

| Support | Upright | On the side |
| --- | --- | --- |
| Stone, melon, pumpkin, snow block, wool, planks | Yes | Yes |
| Wood fence, Nether brick fence, glass block, upside-down stairs | Yes | No |
| Iron bars, glass panes, single slabs in either half, regular stairs, leaves, ice, glowstone | No | No |

A valid click takes priority. When the face cannot support a torch the original checks the other walls in west, east, north, south order, then the floor. The resulting metadata values are 1 through 5. A ceiling click in a shrinking set of walls demonstrated the order. Digging the supporting block returned the torch, including when the builder was in Creative. A torch standing on an adjacent floor survived.

Two Rust Survival players place each torch type, check inventory counts and block light (14 or 7) after a restart, mine out the fence, see the same detached item, and check light reduction on a second restart. The Creative pair also checks all five fallback faces across a chunk edge. A late visitor sees no torch once all supports are gone.

The tests do not cover all exotic materials, piston-driven loss of support, or genuine client graphics. Placement changes are scoped to torch items. The ordinary torch has been added to the existing support-drop path.
