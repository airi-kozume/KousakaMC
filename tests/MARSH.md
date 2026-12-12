# Swamp oaks and shallow beds

## Original server

Run `python3 tests/reference_gameplay.py "$JAR" --swamp-survey 512 160` on the original 1.2.5 server. Repeat at 512 256. The paired observers use shared biome arrays, compare wood, vines and clay at their sampled bases and count vertical logs. Crown measurements omit trees with another log at the same height within five horizontal blocks. Stream timing changes the sample size.

The 99-column run at (512,160) had 22,618 swamp sites, including 19,426 water surfaces at Y62. All 44 trunks were oak. Twenty-eight started at Y62 with water on three or four horizontal sides, fifteen at Y63 and one at Y64. Forty-one had dirt underneath and three sand. Heights ranged from five through eight logs. All 37 isolated crowns had a 21-leaf top, a five-by-five square with corners missing. The last trunk layer had 20–24 leaves. The two lower crown layers extended three blocks out from the trunk. Vines commonly hung one to five blocks. Six-block runs were uncommon.

| Underwater profile | Count |
| --- | ---: |
| Two sand over dirt | 8,347 |
| Four dirt over stone | 4,276 |
| Three dirt over stone | 1,899 |
| One clay over dirt | 486 |
| One clay over sand | 140 |

## Rust checks

Version 8 of the regional terrain policy adds water-rooted and low-bank oaks without changing the existing upland tree placement. The three lower crown layers vary their corners independently. New swamp soils include grass above water and sand over dirt alongside dirt and clay beds. The existing seeded vine trial detected a new tree too far inland interfering with an established strand. Restricting high roots to positions near water retained that strand.

Run `cargo test --locked -- marsh swamp_foragers potters_mine`. Seed 12613 has an eight-log oak rooted at (-1152, 62, -1359) across a generation boundary. Two Survival players compare crown layers and support, shear a vine and cut a log. One returns after restart. A separate pair compares four distinct clay drops at (513, 60, 229) and revisits the flooded pit. A save test explores both halves of the oak in either order and checks that a pre-upgrade cell prevents a partial tree. The original saved column must stay byte-identical.

Site frequencies, clearance and clay patch sizes remain estimates. New swamp trees start on dirt. The Java sample also contained a few trunks on sand. Vine attachment at chunk boundaries remains conservative. Synthetic clients only.
