# Wall paintings

Use a local 1.2.5 server with `python3 tests/reference_gameplay.py /path/to/server.jar --paintings faces`.
Two observers agreed on the anchor and name in packet 0x19 for each side of
a single block. Faces 2, 3, 4 and 5 gave directions 0, 2, 1 and 3. Each hit
removed the entity and dropped one item 321 on the exposed side.

* `--paintings wall` replaces the single block with a five-by-five wall.
  The same anchor gave 25 distinct protocol names in 150 placements. Both
  small and large paintings were chosen. On the north face the observed drop
  centers were at X or X + 0.5 and Z − 0.0625, with Y + 0.5 or Y + 1.
* `--paintings support` removes the backing block in Creative. Both peers
  observed removal and a painting drop after a delay.
* `--paintings save --export-weather NEW_DIRECTORY` tries a duplicate and
  exports the original save with one painting. Its entity used a byte Dir,
  a Motive string and integer TileX, TileY and TileZ fields.

The Rust scenarios use a crafting table, eight sticks and colored wool.
Two Survival peers try an invalid top face, hang a painting on the east
face across a chunk seam, try to overlap it, restart and compare the
painting and inventory before breaking it. A second scenario removes the
support in Creative. Only historical wire identifiers are stored here.

Set `KOUSAKA_EXPORT_PAINTING` to a new path for
`cargo test --locked -- paintings::`, then use
`python3 tests/reference_gameplay.py /path/to/server.jar --painting-import PATH`.
The original server opened the exported Rust save. Both clients saw Plant
at (15, 4, 10), direction 3, and recovered a single painting on a hit.

Large motif footprints, support on partial blocks, contact with moving
objects, the exact delay before falling and projectile hits still need
comparison. No genuine-client result has been recorded.
