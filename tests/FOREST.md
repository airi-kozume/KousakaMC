# Naturally generated forest trees

## Observed 1.2.5 terrain

Run `python3 tests/reference_gameplay.py /path/to/server.jar --forest 512 512` on disposable seed 12529. Two clients compare biome data and log positions including metadata over their common streamed columns. The survey counts contiguous vertical logs starting on grass or dirt. Wood from buildings can contaminate the count in mixed biomes, so the calibration uses pure forest views.

| Shared forest chunks | Oak trunks | Birch trunks | Trunks per chunk |
|---:|---:|---:|---:|
| 91 | 467 | 101 | 6.24 |
| 85 | 437 | 94 | 6.25 |
| 83 | 424 | 94 | 6.24 |

The three views overlap. Birch had 5–7 central logs. Almost all rooted oak trunks had 4–6 logs, with occasional shorter forms. The most common top layer directly above the logs in both species contained five leaves. The 85-column view also included 42 oak crowns with nine leaves at that level and five one level higher. A separate view at (0,0) recorded an eight-log oak in biome 3 and ten detached-from-ground wood runs. Around (768,768) the hilly edge included a twelve-log oak.

## Rust terrain

Run `cargo test --locked -- canopy_tests forest_oak_spans`. A seed 12613 sample of 64 columns contained 9,464 eligible forest floor blocks. These supported 186 oaks and 44 birches, equivalent to 6.22 trunks per full forest chunk. Two Survival players load a large oak in either exploration order, compare every log and leaf in its neighborhood, inspect a seven-log birch, and cut and recover a shared log. The oak starts at (639,77,998). A limb crosses a 128-block generation cell boundary at (640,82,998). After a restart the cut site stays empty and both the limb and birch remain.

New forest cells use the existing world-space site grid and add trees to two fifths of the remaining candidates. Forest and extreme hills use the measured broadleaf shapes. Every column evaluates nearby whole crowns before clipping to its own bounds. Village exclusion accounts for a seven-block reach. The `KousakaCanopies` marker uses the existing 128-block generation area policy. A missing marker retains old trees across the cell, with a seven-block buffer of old-style origins on the new side. The upgrade test seeds an old save with a plank edit and verifies byte-for-byte preservation through two reopens.

Exact Java seed correspondence, frequencies of large forms, overlap with neighboring trees and the distribution of clearings remain unverified. The larger crowns use planted tree measurements. The sampled pure forest on the original did not contain tall examples. These checks use synthetic clients only.
