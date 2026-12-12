# Small underground lakes

## Original terrain

Run `python3 tests/reference_gameplay.py "$JAR" --spring-survey 12529 0 0`. Repeat with arguments `12529 512 256` and `4 404 -523`. The two observers compare the source cells of each connected pool. The survey excludes the sea and deep cave lava where possible by discarding anything extending past the shared sample, anything below Y11 and components outside 8–512 cells. At least five upper cells must have air immediately above them. Samples depend on streaming order.

| Center | Columns | Water | Lava | Median surface area | Median width and length |
| --- | ---: | ---: | ---: | ---: | --- |
| (0,0) | 119 | 16 | 3 | 68 | 10 by 10 |
| (512,256) | 117 | 8 | 6 | 48.5 | 9 by 8 |
| (404,-523) | 124 | 10 | 5 | 60 | 10 by 9 |

All three samples contained pools one through three layers deep. Most positions had two or three blocks of headroom. Caverns sometimes opened above the water. Stone predominated in the walls and bed, with dirt, gravel and exposed ores also observed.

One separate 124-column run showed a difference at the water spring (23,12,26). Both original-server clients received water 9:0, but block light read 0 and 6 in their respective snapshots. The survey reports light differences separately from disagreement on sources. The fixed lava spring import still requires the measured lighting on both clients.

## Generation and save tests

Revision 2 of KousakaSprings adds small water and lava lakes, dry shelves and uneven roofs carved into natural terrain. Before committing any changes, generation checks every cell and its shell for structures, unsealed fluid walls and unsupported sand or gravel. It reserves village land and avoids the borders of older cells. Shape, frequency and elevation distributions are estimates. The basin fits a single chunk. Surface lakes and merged pools need further comparison.

Run `cargo test --locked -- pond_ old_spring_cells`. The save test explores a lake at (-136,97,184) and its eastern neighbor in both orders through two restarts. A prior spring cell preserves the stone. A new cell receives lava with light 15. Another test inserts a chest, rails, planks, an opening and other fluids as independent obstructions, then checks the unobstructed lake walls and floor.

## Matched bucket trials

With an empty directory in `KOUSAKA_QA_PONDS`, run `cargo test --locked interop_tests::overworld::pond_`. Then run `python3 tests/reference_gameplay.py "$JAR" --pond-world "$KOUSAKA_QA_PONDS/water"` and repeat with the lava folder. These probes only use disposable saves.

The Rust Survival players counted 59 surface water sources and 82 lava sources on seed 12613. One player aimed an empty bucket from dry stone. Both saw the hole and the replacement current. The player returned after restart with a filled bucket and saw the expected depth. On copies of these same caves, both Java players saw the same block sequences.

| Bucket target | Java observations after a 30 second warm-up |
| --- | --- |
| Water (-220,30,120) | Air, then moving depth 1 at 0.25 s, moving source at 0.50 s, still source at 0.75 s |
| Lava (-140,97,184) | Air, then moving depth 2 at 1.50 s, still depth 2 at 3.00 s |

Starting immediately after login delayed both first refills to roughly 15 seconds. Waiting eight seconds before scooping reduced the first refill delay to about seven seconds. Wall-clock timings on a newly loaded Java save can be misleading. These are network observations, with no graphical client verification.
