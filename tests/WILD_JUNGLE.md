# Jungle and Jungle Hills

## Protocol-29 natural terrain survey

The original dedicated server was sampled on seed 12529 with `python3 tests/reference_gameplay.py /path/to/server.jar --forest 1280 -256` and `--forest 0 1152`. Two observers compared shared biome data, wood, fern and leaf states. The recorded transient flag differences were all leaf check bit 8. The probe reports vine coverage separately from the paired comparisons because vines continue growing.

| Location | Jungle cells | Hills cells | Single-log jungle shrubs | Complete 2×2 giants |
|---|---:|---:|---:|---:|
| 1280, −256 | 15,780 | 3,115 | 1,136 | 39 |
| 0, 1152 | 11,569 | 0 | 686 | 28 |

The shrub count corresponds to about 15 per full jungle chunk. Leaf samples in their three lower levels were predominantly oak, despite the jungle log. Ordinary oak and single jungle trees also occurred. Every complete giant square had three outer columns exactly one block shorter than its northwest column. The combined northwest heights included 11 through 31 as endpoints. The first survey found 540 ferns and 1,601 grass tufts in biome 21 plus 30 ferns and 237 tufts in 22. Common vine masks were 1, 2, 4 and 8.

## Rust measurements

Run `cargo test --locked -- jungle_foragers jungle_density old_taiga_cells --nocapture`. A 144-column seed 12613 sample yielded 8,990 jungle cells including 6,355 hills, 515 one-log shrubs, 182 other jungle trunk columns, 229 ferns and 8,345 vine blocks. The generation plan includes both one-block and square trunks, oak trees, low bushes, hanging foliage and grass. Shrubs have one jungle log covered by oak leaves. No cocoa pods were added.

The Survival clients see a four-column giant across Z 111–112 and check all 57 logs. They shear a fern and a shrub leaf, cut the shrub log, compare all three item entities, and check that the edits and adjacent giant survive a clean restart. They also check the masks of an attached vine and the nearby change from biome 21 to 22. The upgrade test preserves a revision 2 save including its spawn column. Old cells retain the previous forest layout, with eight blocks of unchanged origins across the new side of a cell boundary. New cells receive canopy revision 3.

Terrain noise, tree selection, overlap, vine length and undergrowth density are independent approximations. Giant candidates require four sound sites differing by at most one block in height. No genuine client observation was made.
