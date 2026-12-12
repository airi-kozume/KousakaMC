# Planted oak, birch and single jungle trees

## Original server observations

Run `python3 tests/reference_gameplay.py /path/to/server.jar --broadleaf 0` for oak, or use species 2 or 3. The clients travel along a row of 32 sites in a disposable flat world. They plant one sapling every 18 blocks, apply bone meal and compare an 18 × 18 × 22 volume around each site. The probe prints branch offsets, per-level leaf totals, metadata frequencies and the larger crown count. The original server picks the growth shape, so the number of larger trees varies.

An initial nine rows of oak, one of birch and three of jungle gave 416 matching two-player snapshots. A subsequent run of the retained probe for each species added 96 matches. Heights are relative to the planted sapling and include the top foliage coordinate.

| Species and form | Samples | Top heights | Shape |
|---|---:|---:|---|
| Ordinary oak | 288 | 4–6 | Four foliage levels |
| Larger oak | 32 | 5–15 | Overlapping crowns and, on taller forms, rising limbs |
| Birch | 64 | 5–7 | Four foliage levels |
| Single jungle | 128 | 4–12 | Four foliage levels |

All had a five-leaf top cross. In every initial ordinary sample, the count of leaves with flag 8 matched the number within one block of a log, including diagonals. Larger oaks sometimes had very short trunks and no visible side logs. On taller forms the central trunk ended two levels below the top when measured by log count. One tree with top height 14 had 12 central and 40 side logs plus 584 leaves. Repeated identical shapes occurred in the original survey. The counts are descriptive, with no claim of statistical independence.

## Rust verification

Run `cargo test --locked -- world::trees interop_tests::orchard --nocapture`. The paired Survival replay plants an oak at (15,4,15), then triggers two production random-tick passes with seed 13841. Both clients see metadata 8 on the maturing sapling before a large tree forms over four chunks. Both players and the reconnecting observer see the same 12 central logs, 28 branch logs and 586 leaves, with the same top height of 14. The transient leaf check bit is compared separately. The mixed orchard checks live leaf flags for all species. A further 512 seeds per broadleaf species check apex geometry and protect obstructed branch sites.

The implementation fits observed height ranges and common crown shapes. Exact frequencies, branch position choices, clipping against other trees and irregular building clearance are unresolved. Trees refuse to grow into occupied building blocks. These measurements cover planted trees and synthetic clients. Natural terrain decoration and genuine client rendering require separate evidence.
