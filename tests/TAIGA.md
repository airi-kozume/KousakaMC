# Taiga and Taiga Hills

## Historical black-box observations

Run `python3 tests/reference_gameplay.py /path/to/server.jar --forest -128 384` on the original server and repeat with `--winter-terrain -128 384`. Both use seed 12529 and two protocol-29 clients. The first surveyed 89 shared chunks, with 13,570 biome 5 sites and 6,302 biome 19 sites. There were 237 and 121 soil-rooted spruce trunks respectively, approximately 4.5 and 4.9 per full chunk. Heights ranged from 4 to 10 logs. Both biomes contained layered spruces like the sapling trials and tall bare trunks beneath compact crowns. Common radii measured from the apex downward included 0,1,2,1 and 0,1,2,3,2. Adjacent foliage can affect measurements.

The observers saw snow on 7,095 grass and 5,093 leaf surfaces in biome 5, and 3,457 grass and 2,469 leaf surfaces in biome 19. Both included ice. The smaller 25-column winter survey found hills reaching down to water, with ground heights from 55 to 74. The sampled terrain carries more than one leaf flag. Of the interior spruce leaves within a one-block cube of wood, 6,646 carried metadata 9 and 310 carried 1. Other leaves were predominantly 1. At (-310,75,440) near a second survey site the first player read 9 and the second read 1. The forest survey records differences confined to the decay check bit, while still rejecting other changes. Repeating at (-256,448) and (-128,384) recorded one such difference each.

## Rust coverage

Run `cargo test --locked -- taiga version_one_forest --nocapture`. New cold forest interiors use biome 5 and biome 19 on high ground or ridge bands including frozen shorelines. The existing weather simulation already classified both as snowy. A 64-column sample on seed 12613 included 9,756 taiga sites, 178 rooted spruces, 473 ice cells, and both crown forms. The survey also checks a separate frozen biome 19 shoreline at (-12,62,-480).

Two Survival players visit a spruce in each biome. They shovel snow from (329,85,-399) and (331,86,-398), observe each other's edits, and see both layers return through weather ticks using seeds starting at 0x5a19. Both check the original snow over spruce leaves. The returning guide checks the replacement ground cover after a restart. A separate upgrade test loads saved revision 1 climate and checks both the seven-block buffer and byte-for-byte preservation of the original column across two reopens. New areas use revision 2 of the existing canopy marker.

Climate fields and species placement are Kousaka-specific. Exact elevation, tree mixing, density and snow coverage differ by seed. No genuine client run was performed.
