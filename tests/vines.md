# Vine attachments and harvesting

Run `python3 tests/reference_gameplay.py "$JAR" --vines` and `cargo test --locked -- vines_`.

The original server returned metadata 1, 4, 8 and 2 for clicks on faces 2 through 5. Another wall click replaced 4 with 8. Stone and leaves supported vines. Glass, bottom slabs and direct placement on floor or ceiling did not. Removing the lower backing left a face hanging from the matching face above. Cutting that upper vine released the hanging one. In Survival, shears yielded one vine and a bare hand yielded none. Both removals took about 0.30 seconds after immediate dig start and finish.

Rust protocol players exercise all four wall faces, a second click, support loss, harvesting, inventory and tool wear across restart. An imported two-face fixture at X=16 verifies a matching face overhead can carry a strand through reload, then one face falls away while the other remains attached. Both original-server clients independently saw the same transition after a clean Java restart. Metadata 6 at (16, 4, 6) survived removal of the west support while the matching upper face was present. Breaking that upper vine changed the lower metadata to 4, and removing the remaining wall released the strand. Random growth and full support material coverage remain open.

The two-face comparison uses a fresh temporary directory and the operator's original server.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_VINES="$OUT/start" cargo test --locked hanging_vines
python3 tests/reference_gameplay.py "$JAR" --vine-world "$OUT/start" --export-vines "$OUT/saved"
python3 tests/reference_gameplay.py "$JAR" --vine-world "$OUT/saved"
```

## Wild vines

The two-player Java survey `--wild-stalks 512 256` found 365 swamp strands one to five blocks long and four six-block strands. Common reported supports were leaves, or a matching vine overhead beside air. A second survey at (1600,0) included jungle vines. On new Kousaka swamp banks, oak leaves support hanging strands sampled up to five blocks at a time, clipped by intervening blocks. Only confirmed leaves in the local column are used. Density, long strands, spreading and jungle coverage remain incomplete.

Two Rust players on seed 12613 found a wild pad and a strand by the same inlet. They sheared the bottom at (508,65,245) and checked the remaining strand, drop and shears wear across restart.

## Giant jungle saplings

Two protocol viewers on the original server checked each of four single
saplings and then a two-by-two jungle planting with bone meal. Single trunks
were bare. A 30-block giant carried 127 vines beside the trunk and a
16-block giant carried 55. All observed vines started above the base.
The west, east, north and south sides had masks 8, 2, 1 and 4 respectively.
Rust adds a vine on approximately two of three free trunk faces below
the canopy. Exact density and branching canopy geometry remain open.

Run `python3 tests/reference_gameplay.py "$JAR" --orchard` to compare both
Java viewers. Run `cargo test --locked -- plant_four_species` for the
four-chunk Rust planting. The latter checks single-tree controls, wall masks,
supporting logs, both players' views and the saved coordinates on restart.

## Hanging growth

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_HANG="$OUT/start" cargo test --locked -- walls_grow_hanging
python3 tests/reference_gameplay.py "$JAR" --vine-growth "$OUT/start"
```

In three original-server trials two viewers counted 2, 6 and 4 new strands
after 18 seconds in a dense single-wall array. All inherited mask 4. Adding
four more tiers with walls north and south produced 13 and 5 more strands.
These inherited mask 1, 4 or 5 from the two-wall source. Stone stops remained
intact. The probe checks the matching coordinates seen by both viewers, since
the server can keep growing vines between observations.

Rust players watch the same field across a chunk boundary with eight batches
of 200 random ticks starting at seed 121219. They compare the occupied cells,
attachment bits and stone controls. A new viewer checks them after restart.
The frequency is approximate. Growth into
existing vines, and sources with three or four faces remain open.

## Sideways, upward and corner growth

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_PANEL="$OUT/walls" cargo test --locked -- isolated_vines
python3 tests/reference_gameplay.py "$JAR" --vine-panel "$OUT/walls"
```

Each station starts with mask 4 on the south side of stone. Two original
observers watched for 44 seconds. A flat backing kept mask 4 when the
vine grew left, right or upward. On a bare post the destination moved one
cell north, wrapping to mask 8 on the west or 2 on the east. The original
did not extend sideways into unsupported space.

The final fixture separates stations by eight blocks horizontally. In two
runs the viewers agreed on 14 and 13 new faces. The tiers have zero, three
or four additional vines nearby. Both viewers saw upward and lateral
growth in the first two tiers and none in the last. Rust models crowding
at five vines including the source within four blocks horizontally and
one vertically. The precise distance, distribution and scheduling are
estimates. Existing faces, multi-face lateral growth, and three- or
four-face downward spread still need comparisons.

Rust replays 16 batches of 200 ticks from seed 121380, verifies the five
target orientations with both gardeners and checks the results after
restart. The blocked controls stay in place.
