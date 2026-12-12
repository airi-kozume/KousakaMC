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

## Webs, hulls, carts and shallow channels

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_FALL_CONTACT="$OUT/grid" cargo test --locked two_miners_release
python3 tests/reference_gameplay.py "$JAR" --falling-contact "$OUT/grid"
```

The two players watch eight supports disappear at Y=7. Sand and gravel
fall in pairs from Y=8. Both Java players saw each centered object. A
later arrival observed the following outcomes on the same fixture.

* Over two webs, both objects remained in flight at packed Y=159 after
  three seconds. Breaking the webs individually let each block settle.
  A separate 24-second trial with both webs intact yielded one item each.
* Over parked carts, both blocks settled in the carts' cells. The carts
  remained tracked. Two shallow flowing water cells with metadata 2 and 4
  also gave way to the corresponding blocks in the original column.
* Over parked boats, both clients received one item per falling block,
  initially at Y=5.0625. Random tosses can carry these items off a deck.
  Four independent diamond drops verified the resting positions. Two on
  the decks rested at Y=4.71875. One over an empty cart and one on bare
  grass rested at Y=4.125.

Kousaka checks the players' block changes and drops, a third observer,
a restart while both objects are suspended, individual releases and a
second restart. The Java trial runs continuously. No deep or turbulent
currents, moving vehicles or genuine client rendering were compared.

In one Java import, a boat initialized at Y=4.3 exactly sank through
the top grass block to packed Y=105. Starting at Y=4.501 let it settle
normally at packed Y=137, which the comparison above uses. The difference
is consistent with small rounding differences at the hull's lower face.
Exact-boundary native boat imports need additional testing.

## Dragon egg

Repeat the original-server command above with `egg`, `egg-torch`, `egg-use`,
`egg-dig`, `egg-builder` and `egg-creative`. For the first two courses both
observers received type 74, data zero and zero initial velocity about
0.2 seconds after a side placement at Y 8. The egg landed intact on grass.
A torch stayed lit and produced one item 122. Both Survival clicks moved
the supported egg. In Creative, use moved the egg and digging removed it.
Each pair agreed on a single final location or on removal.

Rust clients also inspect the saved region by reconnecting after shutdown.
The offset distribution, search budget, exact delay and vertical limits
are provisional. The trials do not establish the outcome when all nearby
cells are occupied or when the target is outside the build height.
