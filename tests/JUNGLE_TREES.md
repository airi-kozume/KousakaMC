# Giant jungle saplings

## Black-box reference

Run `python3 tests/reference_gameplay.py /path/to/server.jar --orchard` against a locally held 1.2.5 dedicated server. The two protocol-29 clients now compare a whole giant tree, including its rising side branches. Each can see a subsequent set of four saplings remain underneath a low roof after a Survival bone meal attempt consumed the dose. Three fresh runs passed, with northwest trunk heights 27, 13 and 27.

An exploratory survey grew eight separated trees per disposable flat world, ten times. The first site was two cells east of the starting player and each later site another 18 east. Both players moved along the row and the planter applied bone meal to the southeast sapling at each site. Sampling the 18 × 18 columns around each tree after updates gave these results from the planter.

* All 80 trees had three trunks exactly one block shorter than the northwest trunk, which was 12–31 blocks high.
* Between two and eighteen jungle logs extended outside the four trunk columns. The highest branch tip lay three, four, five or six levels below the top foliage in 18, 23, 19 and 20 trees respectively. The smaller tiered crowns overlap the main canopy on some trees.
* Leaf totals ranged from 229 to 484. Leaves near wood frequently carried metadata 11, combining jungle species 3 and the temporary decay check bit.
* Across the entire volume including vines, 78 of 80 snapshot pairs matched exactly. The other two had one and two differing set entries. Their cause is unresolved. The retained reference test compares wood and leaf states across both players, and checks trunk vines separately.

| Layer below top | Reference leaf range | Reference mean | Rust mean |
|---|---:|---:|---:|
| 0 | 26–41 | 35.94 | 35.41 |
| 1 | 51–66 | 60.08 | 60.73 |
| 2 | 78–94 | 86.84 | 86.68 |

## Rust coverage

Run `cargo test --locked -- interop_tests::orchard world::trees --nocapture`. The fixture plans 80 trees using draw seeds 0 through 79. Each is retried with a building block at a branch and separately at an outer leaf. The complete growth must be refused in both cases. This protection also applies to unloaded columns.

Two Survival clients plant across four chunks, restart after a blocked growth attempt, check the saplings and spent bone meal, mine the obstruction, and grow the tree. Both compare every log and leaf by position and species against each other and a fresh login after another restart. Only the temporary leaf decay bit is masked for this comparison. The existing orchard also verifies the live leaf next to the tall trunk has the check bit, and tests trunk vines before and after restart.

The geometry fits measured samples. Exact Java random draws, branch angles and clearance around irregular structures remain unverified. This applies to planted giant jungle trees only. No genuine client observation was made in these tests.
