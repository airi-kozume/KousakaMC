# Floors and occupants in eleven original villages

Ordinary houses account for **151 of 224 buildings**. The median village
has 14 ordinary houses, 20 buildings overall, 16 doors, 25 villagers
and 913 ground-floor blocks. These are the same eleven flat-world sites
selected by the [size survey](village-layouts.md). The sample cannot
establish how often villages occur in default terrain.

## Reproduce the counts

Run `python3 tests/reference_village_rooms.py "$JAR" > rooms.jsonl`.
Append seed numbers for a subset, for example `1 4 6`. Each run creates
new temporary worlds on the local original 1.2.5 server. The probe stops
after the login response to limit villager movement. It reuses the
original wells because lava can still be flowing at the earlier save.
Two full runs produced byte-identical JSON.
Each JSON line describes one well. Each building records its type, first
floor coordinate in X then Z order, floor area, lower door coordinates
and saved profession IDs. The coordinates are triples in X, Y, Z order.

The probe finds buildings by floor dimensions, material counts and
distinctive markers in both orientations. This separates adjacent
buildings even when their foundations touch. Area counts actual floor
blocks including walls and fixtures. It excludes the pen, exterior steps,
well, upper floors, roads and fields. A tower spans 5 × 9 with only 35
floor blocks. The large house spans 9 × 11 with 89.

Every sampled villager was centered on a block with feet one above
a measured floor. The probe rejects overlaps, unassigned villagers,
off-center positions, unaccounted door halves and unmatched floor
material totals. This establishes saved occupancy at the early stop.
A saved position alone cannot establish the villager's birthplace.

| Building | Count | Floor blocks each | Doors each | Saved residents per building |
|---|---:|---:|---:|---|
| Hut | 59 | 20 | 1 | One farmer |
| Square house | 52 | 25 | 0 | One farmer |
| Large house | 40 | 89 | 1 | Two farmers in 39, one in 1 |
| Library | 23 | 54 | 1 | One librarian |
| Tower | 19 | 35 | 1 | One priest |
| Smithy | 12 | 70 | 0 | One smith |
| Butcher shop | 19 | 54 | 2 | One butcher, joined by a farmer in 18 |

The single-occupant exceptions were the seed 1 butcher shop at (64, 4, 51)
and the seed 4 large house at (115, 4, 317). On seed 6 one hut has a
floor at (236, 5, 34) with the lower door at (237, 6, 34). Counting only
lower doors at Y 5 missed it. The totals below include this raised hut.

| Seed | Well X, Z | Huts | Square | Large | Library | Tower | Smithy | Butcher | Buildings | Doors | Residents | Area |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 83, 67 | 5 | 3 | 4 | 3 | 1 | 2 | 1 | 19 | 15 | 23 | 922 |
| 3 | 163, 195 | 7 | 6 | 3 | 2 | 2 | 1 | 2 | 23 | 18 | 28 | 913 |
| 4 | -845, 1091 | 6 | 4 | 5 | 3 | 2 | 0 | 1 | 21 | 18 | 27 | 951 |
| 4 | 147, 323 | 7 | 3 | 3 | 1 | 2 | 1 | 3 | 20 | 19 | 25 | 838 |
| 6 | 227, 67 | 7 | 6 | 5 | 3 | 1 | 2 | 3 | 27 | 22 | 35 | 1234 |
| 9 | 147, 67 | 5 | 4 | 5 | 1 | 2 | 0 | 1 | 18 | 15 | 24 | 823 |
| 11 | 227, 195 | 5 | 6 | 1 | 1 | 2 | 2 | 2 | 19 | 13 | 22 | 711 |
| 12 | 227, 323 | 4 | 6 | 5 | 3 | 2 | 2 | 1 | 23 | 16 | 29 | 1101 |
| 14 | 307, 67 | 3 | 3 | 4 | 2 | 2 | 1 | 1 | 16 | 13 | 21 | 793 |
| 15 | 67, 195 | 6 | 6 | 3 | 3 | 2 | 0 | 3 | 23 | 20 | 29 | 931 |
| 16 | -1773, 771 | 4 | 5 | 2 | 1 | 1 | 1 | 1 | 15 | 10 | 18 | 596 |
| Total | | 59 | 52 | 40 | 23 | 19 | 12 | 19 | 224 | 179 | 281 | 9813 |

## Largest observed gap

Revision 7 builds three ordinary cottages, with at most one more on
each south stretch. Even five 42-block cottages provide only 210 floor
blocks and five farmers. The original sample ranges from 10 to 18
ordinary houses, with a median of 537 floor blocks and 190 farmers
across those 151 houses. The 18 additional farmers in butcher shops
bring the total farmer count to 208.

Prioritize more ordinary housing on suitable new terrain. Small occupied
houses with open entrances and larger homes with room for two farmers
would address both missing types. Count occupancy and usable access
separately from wooden doors. All 52 square houses have a resident
without a door. Extending the population with doorless rooms also
warrants checking night shelter and the door-based village census.
