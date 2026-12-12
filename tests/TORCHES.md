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

## Button and lever controls

Run `--torch-support switches` on the original server. The builder clicks the east face of a test post. Three other walls and a floor surround the target air cell. Neither item moved to an alternate mount after clicking glowstone, TNT, glass or either fence. A pumpkin or stone accepted both, with metadata 1. Additional original trials rejected ceiling clicks and all inverted stairs and upper slabs. Stone buttons needed a side, while levers also accepted a floor with metadata 5 or 6.

The paired Rust Survival trial checks glowstone and TNT rejection with a valid wall beyond the target. Both people see wall mounts on stone and pumpkin, the activated switch on stone and its drop when the builder mines that support. A restart checks consumption and the surviving switch. Only the support test changes. Existing pulse timers, activation, wall metadata and floor lever variation are unchanged.
