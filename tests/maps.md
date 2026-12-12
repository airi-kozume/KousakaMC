# Survey maps in protocol 29

## Original server

Run `python3 tests/reference_gameplay.py /path/to/server.jar --map-craft`.
A surveyor walks 24 blocks from the initial position to a table and
surrounds a compass with paper. Two successful result clicks both predict
358 with damage zero. The actual items are maps 0 and 1. New maps in this
trial had scale 3 and centers at the crafting player's block coordinates.
The Overworld data folder contained uncompressed idcounts.dat and compressed
map_0.dat and map_1.dat. Both map color arrays are 128 by 128.

Only the carrier received 0x83. The first payload was a marker list.
The next columns started at 0, 11, 22, 33 and wrapped modulo 128.
Switching away from the map did not interrupt the initial transfer.
The probe checks 41 material pads of eight by eight cells. A flat grass
pixel gave 5, oak planks 53, sand 9 and stone 45. Clear glass above dirt
gave 41, the same as the dirt control.

## Save interchange and shared markers

Set `KOUSAKA_EXPORT_MAPS` to an unused path and run
`cargo test --locked -- interop_tests::maps::`. Pass the exported path to
`python3 tests/reference_gameplay.py /path/to/server.jar --map-import PATH`.
The original server opened the Rust fixture. Both observers read color 5
at the center. The visitors carry the same map, turn to 90 and 180 degrees
respectively and move apart. The first observer saw the marker bytes
`01 40 01 ff 40 01 00` and the second saw `01 80 01 ff 80 01 00`. The
positions agree. Each recipient sees their own heading on both icons.

## Water and relief

The same `--map-craft` trial loads six chunks in each direction. A shorter
view put the outer pads beyond the Java simulation and returned blank colors.
Two rows of water over stone vary from one to fourteen blocks deep. Pixels
whose coordinate sum is even change from color 50 to 49 at depth four and
to 48 at depth nine. The odd pixels change at two and six.

The stone steps come in adjacent pairs. Adding a layer of 64 blocks
and a second layer of 12 blocks produced no change. At 77 extra blocks the
odd column brightened. At 154 extra blocks its neighbor also brightened.
On descent the positions reverse. The Java harness checks both sides of
each threshold and the Rust network course uses whole-block steps one
through four. The pool is enclosed so water cannot cover the stone steps.

## Mixed materials

Two Java runs and both Rust clients checked eight extra pads. Equal parts
stone and grass, cobblestone and planks, or cobblestone and sand chose the
lower block ID regardless of layout. In a pad containing 16 stone, 16
cobblestone and 32 planks, the wood won. The two stone-colored materials
count separately. A pad with 22 stone, 21 cobblestone and 21 planks
returned the stone color.

## Changed columns

After the initial transfer, Watcher covers most of an eight-by-eight grass
patch with stone while QA holds the map. In two Java runs QA received
`00 40 40 2d`, a single stone pixel at column 64 and row 64. Watcher did
not receive the map. The Rust clients repeat this edit. A new holder then
receives all 128 pixels of the edited column. Each holder keeps separate
progress.

## Scope

Rust updates scale-three Overworld maps from loaded terrain. After the initial
transfer, each update spans the first through last changed row of a column.
Further comparison is needed for the edges of
exploration, mixed coastlines and dimensions.
Separate
saved IDs and shared copies are different cases. No genuine-client map
check has been recorded.

## Terrain alignment

The positive `--map-craft` case moves QA around the table before making
the second map. Watcher verifies the final position. Java saved centers
(1056, 1032) and (1050, 1030) and showed the same stone patch at pixels
(64, 64) and (65, 65). With `--map-craft --map-negative`, a map centered at
(−2, −2) showed the stone patch beginning at (0, 0) at pixel (64, 64).
This matches integer division toward zero on an eight-block grid.
The Rust three-client test repeats a surface edit with centers 0, 6 and
−2 on both axes. The saved center itself remains unchanged.

## Outside the mapped area

Pass `--map-away nether`, `--map-away end` or `--map-away distant` alongside
`--map-import PATH` with the exported Rust map fixture. Only the disposable
copy is changed. Both Java clients received the existing grass pixel and
a one-byte empty marker list for all three cases. Two Rust clients carry
three blank maps created for those locations. They receive the original
blank pixels without local terrain or markers. This does not establish how
maps update while the holder is exploring the Nether or the End.
