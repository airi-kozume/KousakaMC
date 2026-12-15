# Village size and repeated buildings

Run `python3 tests/reference_village_layouts.py "$JAR"` for seeds 1 through 16,
or append specific seeds. The original server creates one temporary flat
world per seed. A loopback visitor near (192,192) loads additional terrain.
The script stops the server and reads the saved Anvil regions, including
the spawn area. It reports one JSON record per retained well.

A well needs four fence posts and a stone roof. Its 161 by 161 survey
square must be populated and clear of other survey squares. Y 4 building
and field blocks, excluding steps, fences and gravel, must stay at least
six blocks inside the square. The script also checks for complete sets of
shelves, lava and floor markers. This selects reasonably complete sites
but can exclude large or unusual settlements. The survey does not measure
default world frequency, spacing or exact initial population.

| Seed | Well X, Z | Approx. X × Z | Villagers | Doors | Field units | Libraries | Towers | Forges | Butchers |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 83, 67 | 66 × 77 | 23 | 15 | 12 | 3 | 1 | 2 | 1 |
| 3 | 163, 195 | 78 × 65 | 28 | 18 | 8 | 2 | 2 | 1 | 2 |
| 4 | -845, 1091 | 70 × 107 | 27 | 18 | 11 | 3 | 2 | 0 | 1 |
| 4 | 147, 323 | 72 × 86 | 25 | 19 | 11 | 1 | 2 | 1 | 3 |
| 6 | 227, 67 | 90 × 102 | 35 | 21 | 14 | 3 | 1 | 2 | 3 |
| 9 | 147, 67 | 87 × 61 | 24 | 15 | 7 | 1 | 2 | 0 | 1 |
| 11 | 227, 195 | 80 × 68 | 22 | 13 | 11 | 1 | 2 | 2 | 2 |
| 12 | 227, 323 | 96 × 98 | 29 | 16 | 14 | 3 | 2 | 2 | 1 |
| 14 | 307, 67 | 51 × 82 | 21 | 13 | 7 | 2 | 2 | 1 | 1 |
| 15 | 67, 195 | 75 × 94 | 29 | 20 | 8 | 3 | 2 | 0 | 3 |
| 16 | -1773, 771 | 75 × 65 | 18 | 10 | 10 | 1 | 1 | 1 | 1 |

The median was 25 villagers and 16 wooden doors. Doors count lower
halves at Y 5. A double field counts as two units of 28 farmland blocks.
Seven of the eleven sites had multiple libraries. Eight had multiple
towers, four had two smithies, and five had more than one butcher.
The survey infers these from benches with seven shelves, tall ladders,
chests with paired lava, and sets of counter slabs. The corresponding
profession counts agreed in these saves.

Ordinary house estimates use low corner logs, square stone floors with
corner posts, and larger plank floors, after subtracting measured forge
and butcher contributions. The three groups ranged from 3–7, 3–6 and
1–5 per settlement. The building markers are estimates. Adjacent lots
may share edges, and a moving villager does not identify its birthplace.
