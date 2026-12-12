# Planted spruce in Minecraft 1.2.5

The original dedicated server grew 64 spruce saplings on disposable flat worlds, 32 per row at 18-block intervals. Both players moved along the row and compared every log and leaf within eight blocks of each site after bone meal. All 64 pairs agreed. The top layer appeared at height 6–9 relative to the sapling. The lowest branch was one block above the sapling 38 times and two blocks above it 26 times. Trunks stopped zero, one or two levels short of the top leaf in 25, 13 and 26 observations respectively, giving four to nine logs.

Cross sections including the center log contained 1, 5, 21 or 45 blocks. Each nonzero radius formed a square with all four corners missing. From the top down, a single leaf or a five-leaf cross alternated on the first two tiers. Broader layers below repeated a narrow tier followed by a wider one, occasionally reaching radius three. Leaves immediately adjacent to the logs including diagonals carried metadata 9. The layer counts include bare logs when a narrow section falls below the top of the trunk.

Eight rows of six stone controls gave the following results on the original. Heights are relative to the sapling. Each obstacle was a cobblestone pillar from ground level.

| Horizontal distance | Pillar height above sapling | Attempts that grew |
|---|---:|---:|
| 1 | 2 | 0/8 |
| 2 | 2 | 0/8 |
| 3 | 2 | 3/8 |
| 4 | 2 | 8/8 |
| 2 | 1 | 5/8 |
| 3 | 1 | 4/8 |

Reproduce one row and an unobstructed control with `python3 tests/reference_gameplay.py /path/to/server.jar --spruce`. One early run saw different root states at the first comparison for the three-block pillar. The probe now allows a second packet drain when the clients disagree and reports both readings if the disagreement persists.

Run `cargo test --locked interop_tests::orchard` for two Survival players, blocked and successful cross-chunk placement, inventory spending, foliage profiles, leaf flags, and the mixed orchard restart. In the new blocked case a three-block stone pillar two blocks away leaves the sapling intact. With four blocks of separation the tree grows without disturbing the pillar.

These are planted tree measurements. Exact random probabilities and clearance at irregular obstructions, other materials and build-height boundaries remain unverified. No genuine client test was performed.
