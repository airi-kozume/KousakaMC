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

The [building survey](village-rooms.md) also checks raised floors and adds one door on seed 6.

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

## South road lot

Rust revision 6 of `KousakaResidents` gives newly generated villages
a south road lot within the existing level building area. A site draw
leaves half of eligible lots empty. A quarter get another farmer cottage
and a quarter get a small library. These are independent design choices.
The same draw applies in every chunk, independent of the draw for
the northern halls and the draws for fields and forge contents. A
revision 5 or earlier cell touching the 21-block building area keeps the
lot empty on both sides of the boundary.

Seed 13 checks a fourth cottage across a chunk boundary. On seed 31 two
Survival clients see two adult librarians and five other residents.
One client enters the south library from the road. Both open separate
crafting tables and check the room fixtures again after restart. On
seed 2012 the planned library spans X 384. The regression starts with
either chunk saved under revision 5, preserving an edit in that chunk,
the earlier road layout, and the empty lot after another load.

## Longer road on suitable ground

Revision 7 can extend the south road by 19 blocks. A cottage and reading
room face each other on the new stretch. A two-block-wide lane connects
another single or double field to this road. The last seven gravel rows
still meet the slope using the outer endpoint. Other roads retain their
previous lengths. The original village centers and their mirrors stay
fixed.

Fifteen terrain samples must all be at least two blocks above sea level
and within four blocks of the central elevation. This estimates the grade
of the plots before leveling. Small dips can occur between samples.
The extended level ground reaches 40 blocks south. The slope and tree
margins add 11 and 8 respectively. Any earlier cell within 59 blocks
prevents the extension. A second village candidate within 118 blocks or a
possible mushroom island touching the reserved area also prevents it.
These conservative checks can leave suitable sites unused.

Seed 1188 has two nearby candidate villages on opposite sides of X zero.
Both keep their original footprints. The seed 7261 regression begins
with either side of Z 128 saved at revision 6 and checks the other side
against revision 6 geometry. It also compares terrain through a restart
after generating all six new columns in forward and reverse orders. Two
Survival peers check the extra irrigation channels and walk the new road
across Z 128, open the two doors and revisit the same seven residents by
profession after restart.

The Rust settlements still have only three to ten initial residents,
one to four field units and at most one forge, chapel and butcher. The
north halls still appear as a group. The layout does not model original
building frequencies, networks of branching roads or different house
elevations.

## South road exit survey

`cargo test --locked south_lane_sample` inspects four sites. For a broader
survey run the command below. Including ignored tests alone does not select
the wider sample.

```sh
KOUSAKA_QA_VILLAGE_SWEEP=1 cargo test --locked south_lane_sample -- --nocapture
```

The wider run uses seeds 1 through 32 and both village grid coordinates
from −8 through 7. Of 8,192 candidates, 3,384 were village sites. The
centers, elevations and mirrors agreed with the earlier site selection.
In the initial revision 7 trial 415 sites qualified for extensions. At 25
sites at least one strip of road ended in a drop of two or more blocks.
At four of those the step off the last gravel block was six or seven
blocks into a cave. Seed 20 at (−1200,392) was one such site.

During qualification the planner gained a check for all three strips
from the last gravel row through six more rows, including three beyond
the taper. A river cut, a surface opening, submerged ground or a grade
steeper than one block per step rules out the whole extension. The
shorter original road stays in place. The planner samples a full river
profile so the village decision does not depend on which chunk sees the
edge of an older river cell.

The repeat run retained 361 extended sites and inspected 2,253 columns.
The sample covered 252 plains and 109 desert centers at elevations 64
through 101, with 188 mirrored layouts. Across both end houses the test
checks roof height, clear space above the roof, floor support, door
halves and the route through each entrance. It also checks the second
field, its side lane and gravel support and headroom. The measured
ground steps were at most one block in both directions through all six
rows after the gravel. Trees and cacti can still stand on natural ground
beyond the paving. The survey prints those observations separately.
It does not guarantee a clear walk through the surrounding wilderness.

### Occupied entrances and overhangs

Run `cargo test --locked occupied_entrances` to inspect revision 7 blocks
at 14 entrances on seeds 12, 13, 18, 31, 12613 and 7261. The test checks
both door halves, two blocks of headroom on each side and the overhead
cover along each door's axis. All five cells sampled inward have cover.
Ordinary cottage approaches have one covered cell outside. The two
opposing houses on seed 7261 have two because each roof projects one
block over the road.

At the north halls, four of the five outward samples are under the
opposite cottage roof. The one exposed cell is on the gravel lane.
On seed 13 the grass at (198, 82, 37) and (199, 82, 37), given as feet
positions, lies below a plank at height 88 and a stair at 87 respectively.
On mirrored seed 31 the grass at (220, 76, 208) lies below a stair at 79.
From each position one step north reaches open gravel, with level access
to the butcher's door at (198, 82, 35) or (224, 76, 206).

On seed 12 the gravel at (95, 93, 174) connects both to the chapel at
(95, 93, 170) and to the cottage at (90, 93, 178). The chapel has no
cover on the five exterior samples. Both paths have clear headroom.
These checks establish the available routes independently of which
entrance a moving visitor chooses.
