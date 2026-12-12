# Sand and gravel

Run `python3 tests/reference_gameplay.py /path/to/server.jar --falling sand`
and repeat for gravel, torch, slab, water and stack. Both Java peers saw a
centered type 70 for sand and type 71 for gravel with data zero and separate
zero velocity. Objects appeared about 0.15–0.20 seconds after removal of
support. A four-block fall finished about 0.7 seconds after object spawn.
The lower sand in the stacked trial appeared about 0.15 seconds before
the upper gravel. Each landed above its new support. A torch and bottom
slab survived, each yielding a sand item. Water gave way to sand.

Rust peers remove a support above the X=16 boundary, compare both flying
objects, restart before landing, then restart again to verify both layers.
Survival players spend three sand blocks and find the original torch and
slab, two dropped sand items and one settled block after restart. The water
fixture has its own banks. In an earlier trial water reached the neighboring
torch and washed it away. The observers now stay outside pickup range while
counting the dropped items.

## Interchange caveat

The Java `--falling save --export-weather NEW_PATH` trial captured a
FallingSand record with a byte Tile field. To replay, run
`--falling-import NEW_PATH --at X 4 Z` using the falling column coordinates
from the object packet. For the Rust export set `KOUSAKA_EXPORT_FALL` to
a new directory when running `cargo test --locked -- falling::` and use
`--at 16 4 8` on import.

The original server lost the falling material when reopening a mid-flight
sample from either server. One peer briefly saw a moving object from
the original save. Neither observed a landing or a drop. Kousaka resumes
the saved flight to preserve material. Avoid exporting while a fall is
in progress. Long falls, void behavior, partial support, moving pistons
and other entities still need comparisons.
