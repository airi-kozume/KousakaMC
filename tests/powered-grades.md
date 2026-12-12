# Minecart runs on slopes and bends

An empty cart starts beside a stone stop at X 12, Z 8. A player uses a lever to power five connected rails. Three ordinary rails follow, then four unpowered brake rails. Both players check the twelve rail states. A new observer measures the settled cart using packet 0x17. Packet positions are in 1/32 blocks. Relative movement may leave the last few units unsent.

| Course | Powered rail metadata | Original late observer X, Y, Z | Original saved travel axis | Previous Rust late position | Corrected Rust after restart |
| --- | --- | --- | --- | --- | --- |
| Level, then south | 9, 9, 9, 9, 9 | 560, 144, 372 | Z 11.630998924 | 560, 144, 376 | 560, 144, 372 |
| Climb two | 9, 9, 10, 10, 9 | 659, 208, 272 | X 20.614973166 | 659, 208, 272 | 659, 208, 272 |
| Descend two | 9, 9, 9, 11, 11 | 665, 144, 272 | X 20.792126891 | 665, 144, 272 | 665, 144, 272 |
| Climb two, then south | 9, 9, 10, 10, 9 | 560, 208, 369 | Z 11.536914286 | 560, 208, 373 | 560, 208, 369 |

Capping each horizontal component at 0.4 per tick lets the cart cover more of a bend in one tick. This changes when the cart starts braking. Two original runs showed the same outgoing packed Z samples 303 and 342 on the flat and rising courses. Sampling in a different tracker phase showed 316 and 355. Both sets fit the component limit. Straight grades retained their original positions. These tests cover unoccupied carts entering a single west-to-south curve. They do not measure the graphical ride, all junction layouts or high-speed chains of bends.

```sh
cargo test --locked a_powered_departure_climbs
for course in boost-turn boost-hill boost-down boost-bend; do
    python3 tests/reference_gameplay.py "$JAR" --rails "$course" --at 12 4 8
done
```

Add `--export-rails "$OUT/$course"` with a fresh output path to inspect the cart's native Pos in chunk (1, 0).

## Approaching pairs

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_CART_MEET="$OUT" cargo test --locked paired_carts_clip
for grade in 0 1 -1
do
    python3 tests/reference_gameplay.py "$JAR" --rails meet --rail-world "$OUT/$grade"
done
```

Eight pairs of carts start six blocks apart, facing each other. The first five lanes contain empty passenger carts. Two storage carts follow, then two trials with a passenger cart and an unlit furnace cart. Their starting speeds range from 0.12 to 0.4. The 16 carts run together on level track, then on single east-rising and west-rising grades in separate disposable worlds.

Two Java players tracked the approach. A fresh observer joined at about 4.2 seconds. The table shows example packed X values from the fresh view. Some carts were coasting, so tests allow time-dependent drift and compare the last engine's fixed position exactly.

| Initial speeds by magnitude | Level | Rising east | Mirrored, rising west |
| --- | --- | --- | --- |
| 0.30 and 0.30 | 277, 402 | 94, 169 | 417, 342 |
| 0.40 and 0.40 | 178, 300 | 81, 119 | 430, 392 |
| 0.28 and 0.35, engine at high end | 146, 254 | 146, 266 | 365, 245 |

The high engine in the final east-rising trial stopped at X=8.327833 in the original save, a cart width from the ascending cart at contact. Using the upper support height during movement on a grade reproduced the paired X and Y observations. The visible center continues to follow the slope. Vehicle faces can stop travel before the existing separation impulse is applied. Kousaka also checks both observers, a late viewer and a returning player after shutdown. These launches do not cover approaching pairs on curves or unrailed carts.

### Off-track contact and landings

Set `KOUSAKA_QA_OFFRAIL` to a fresh directory for
`cargo test --locked derailed_carts`. For each of `free`, `stacked`, `offset` and `offset-empty` run
`python3 tests/reference_gameplay.py <jar> --rails <case> --rail-world <directory>/<case>`.
Two players watched the same 16 carts per run and a third read their settled
coordinates on joining. Rust also reopened both saves after stopping cleanly.

* On flat grass the original stopped all eight pairs at the same packed positions
  as Rust, including an empty cargo pair and two orders of an idle engine meeting
  a passenger cart. Closing motion stops at cart faces before separation.
* A falling cart landed on another with a 0.975 horizontal offset but missed at
  0.99. Overlapping pairs stopped at packed Y 139 and 161. A driver removed
  the support under their own centered cart, rode onto a lower one and then
  dismounted normally. The original corrected the dismounted player to Y 5.4.
* The seat of a cart landing a quarter block off center contacts the lower
  cart. Both servers let the rider push it aside, with final packed X 195
  and 243 and dismount Y 4.7 on the original. Removing the same support
  without riding produced a stack at packed X 224 and 232 instead. Rust
  applies the existing player push to carts on grass and in transit as well
  as on tracks. Both controls include observation and restart checks.

These are protocol and native-save observations, pending a human client check.

### Boat and cart contact

Set `KOUSAKA_QA_MIXED` for `cargo test --locked opposing_hulls`. Compare both
`cart-first` and `boat-first` with the same `--rails` and `--rail-world`
command above. Use `deck` from the `KOUSAKA_QA_OFFRAIL` export for the rider
comparison. No live saves are required.

* Two original clients and a late viewer observed eight opposing pairs on
  grass in each order. Where they started clear, a hull and a cart contacted
  at a center spacing of 1.24. An already overlapping pair could continue
  through. They did not share an engine impulse. The boat moving at 0.2
  survived, while faster hulls striking carts broke. Five boats broke in
  one order and six in the other, yielding three individual planks and two
  individual sticks apiece. All carts survived.
* On Java the positions of the five carts still moving near newly scattered
  planks and sticks varied across repeats. The comparison bounds those stops
  by their remaining slide, at most one 0.4-block step. Rust checks the same
  bounds and requires both observers and a late viewer to agree on positions.
  Both independently observed the same contacts, survivors and part counts.
* On Java and Rust a stationary hull supported a falling cart even at a
  0.99-block offset. Removing the support under a mounted passenger left
  them seated, with the hull at packed Y 137 and the cart at 158. A subsequent
  normal dismount corrected the original player to Y 5.3. Both Rust courses
  include clean restart and fresh viewers. Genuine-client visuals are unverified.

### Two carts arriving at a bend

Export `KOUSAKA_QA_BEND_MEET` while running `cargo test --locked two_cart_approaches`.
Run `python3 tests/reference_gameplay.py <jar> --rails meet-bend --rail-world <directory>/<case>`
for `west`, `east` and `resume`. Each fixture has 16 carts, two viewers, and a
third joining after impact. Rust checks the reopened save too. The eight
pairs cover five passenger approaches, two empty storage carts and an idle
engine in each order.

The observed routes match a model where each horizontal component can meet
another face independently. A cart enters the bend before projecting onto its
center line on the next step. On leaving it, the motion follows the new cell.
Velocity exchange depends on the travel direction of the contacted cart. The
first two pairs reversed on both arms, the next four ended together on the
horizontal arm. The last two split and stayed together respectively. The
tests allow up to nine packed units of coasting on four approaches, two
elsewhere. Camera orientation and cart yaw were not measured.

`resume` saves one approach step before any cart enters a bend. The driver
checks the first streamed coordinates of that save. An initial version left
the first cart at packed X 124 on Java, compared with 63 from a fresh launch.
Changing only the saved damping from decimal 0.96 to its single-precision
representation restored X 63. Changing native orientation alone did not. On
a separate level, unobstructed Java lane a cart launched at X 2.5 with
speed 0.22 saved X 7.917905498827418 and speed 0.0032836637912635434.
Dividing the lost speed by the distance gives the fractional loss per step,
leaving 0.9599999785423279. Rust checks that coefficient in the saved native
motion. No prior transient heading is available on reload, so a cart initially
uses the local track or motion vector. The approach save agreed with the
fresh launch after the damping fix. A save during impact remains unverified.

### Vehicles encountering dropped items and experience

Export `KOUSAKA_QA_LOOSE_CONTACT` for `cargo test --locked vehicles_meet_diamonds`.
For each of `flat`, `rail`, `boat`, `moving` and `drop` run
`python3 tests/reference_gameplay.py <jar> --rails loose-<case> --rail-world <directory>/<case>`.
Both servers ran all five cases with independent observers and a late arrival.
Rust also checked the settled positions and visible stacks on clean restart.

* Diamonds and XP orbs stopped approaching carts on grass and on level
  track, with observed center clearances consistent with a quarter-block item
  width. Already overlapping vehicles could continue. Four of eight fast
  hulls broke, producing twelve planks and eight sticks. The original items
  and orbs remained in the world.
* The moving diamond case adds a 0.09 velocity along the cart path. Java
  stopped one cart at packed X 242 instead of 239 for a stationary diamond.
  Rust can move loose items before the vehicle gets its first viewer, and
  applies grouped vehicle steps before grouped item steps. For those moving
  stacks the test bounds contact between the initial face and the end of
  the grass slide. Exact sub-tick order remains open.
* Carts landing on a diamond at horizontal offsets up through 0.60 rested
  at packed Y 147. At 0.62 and beyond they missed and rested at 139. A
  mounted player dropped onto a centered diamond, collected it and settled
  at 139. An independent player also observed pickup, and a fresh viewer
  counted only seven remaining diamonds. The passenger remained seated
  until manually dismounting. Genuine-client confirmation remains open.
* A separate three-run Java replay of `boat-first` reproduced a late stop
  variation at packed X 252 and 253 for the slower cart in row seven.
  Rust now includes nearby loose objects in vehicle contact and bounds
  this last slide by its 0.2-block speed. Spawned wreckage positions vary.
