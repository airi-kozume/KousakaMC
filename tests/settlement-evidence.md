# Village residents

Run `python3 tests/reference_gameplay.py "$JAR" --resident-census`. The
original 1.2.5 server generated a flat village on seed 12529 near
(-280, 5, 286). Its saved region contained 19 adult villagers. There
were 11 with profession 0, and two each of 1, 2, 3 and 4. Both residents
with profession 3 stood on cobblestone within four blocks of paired
furnaces and a chest. Profession 0 occurred at simple cottages. The
survey observes moving villagers after generation, so those coordinates
are samples of occupancy, not exact initial spawn cells.

Two independent protocol 29 peers observed the integer profession field
at index 16 and age 0 at index 12. The Survival player right-clicked a
nearby villager with an empty hand. No window or hurt packet followed.
A bare-hand punch produced status 2 for both observers.

Rust places one adult of profession 0 per ordinary cottage at generation
time. `KousakaResidents` version 1 applies to untouched generation cells.
Old cells without a marker and village footprints touching them stay
unpopulated. Loading a saved column reads its entities without adding or
restoring residents. One regression verifies a pre-upgrade cottage and
a player edit remain byte-identical when generating neighboring rooms.
Another verifies that a deliberately vacated cottage remains empty.

The Rust Survival pair at seed 12613 used and punched a villager in the
nearest cottage, checked shared metadata, restarted, and inspected the
saved region after each run. Exactly three residents remained with
health 19, 20 and 20. The original server also loaded the stopped Rust
fixture. Two peers saw the three profession 0 villagers, with matching
right-click and punch behavior. To repeat the transfer, set
`KOUSAKA_QA_RESIDENT_FIXTURE` to a new directory path during
`cargo test --locked -- three_cottage`. Pass that path to
`tests/reference_gameplay.py "$JAR" --resident-import`. These checks use
synthetic peers. Population density and the arrangement of houses differ
from the original village. Specialist buildings and village-wide AI
remain separate work.

## Blacksmith

On thirteen original flat saves with seeds 12529 and 1 through 12,
a scan of generated chest records found ten supply chests with three
to eight occupied slots. Observed items included bread, apples, oak
saplings, obsidian, iron and gold ingots, diamonds, iron swords,
pickaxes and all four iron armor pieces. This small sample does not
establish exact weights, quantity ranges or building frequency.

Run `python3 tests/reference_gameplay.py "$JAR" --smithy` for a fresh
seed 1 trial. Two peers saw the profession 3 specialist and observed two
stationary lava blocks and two iron bars. Both saw seven occupied slots at
(69, 5, 44). The Survival player took two diamonds by shift-click and
the second viewer observed the emptied slot. Both opened the stacked
furnaces at (67, 6, 45) and (67, 7, 45). Both were empty.

`KousakaResidents` version 2 adds an independently designed side-street
smithy to approximately a third of eligible settlements. It keeps all
previous cottage rules. A revision 1 border test on seed 49 alternates
which side is pre-existing, verifies an edit to the saved half and
excludes the entire smithy from the other side. The threshold and
contents are estimates, not seeded parity with the original.

The Rust trial `two_smiths_share_supplies_and_smelt_iron_in_a_fresh_village`
uses seed 18. Both Survival peers observed three ordinary adults plus
one smith, a lit lava basin, the upper furnace and a stocked chest. They
took an apple and smelted one iron ore in the lower furnace. The hotbar,
remaining stock and output survived restart. Set
`KOUSAKA_QA_SMITHY_FIXTURE` to a fresh path during the Rust test, then
pass that path to the Java harness with `--smithy-import`. Both Java
observers saw the smith, six remaining stacks and the iron ingot. They
also transferred a stack of bread and checked the empty upper furnace.

## Specialist plots

Run `python3 tests/reference_gameplay.py "$JAR" --library` for the
seed 1 flat village. Both visitors saw all five professions among 23
villagers, seven shelves, a wooden plate table, nine rungs on a stone
tower, a fence pen and a double slab counter. Both opened a crafting
grid at (81, 5, 49). The Survival player mined the shelf at (78, 7, 45)
by hand and both observed three separate book entities.

Revision 3 of `KousakaResidents` adds a library with an adult librarian,
a chapel with a priest and a butcher's hall with a side door into a pen
in about a third of fresh settlements. The layouts, plot selection and
frequency are independent estimates. Earlier cells and the entire
footprint of villages touching them retain their earlier building rules.
The seed 131 regression loads an edited revision 2 chunk on either side
of the library across z=128, generates the other side and repeats after
a restart. Neither half gains the building and the previously saved
chunk remains unchanged.

The Rust test `visitors_share_a_library_chapel_and_butcher_pen_across_restart`
uses seed 12. Two Survival peers compared all seven adult residents by
entity ID and profession. One used the library workbench and the other
opened the butcher's pen. Both checked the fixtures after restart,
closed the pen and watched one shelf yield three single books. Set
`KOUSAKA_QA_LIBRARY_FIXTURE` to a fresh path during the test to export a
copy before mining. Passing this to the Java harness with
`--library-import` reproduced the seven residents, fixtures, workbench
and three book drops. These are synthetic protocol checks. Neither a
genuine client nor exact building layouts were tested.

## Natural village defenders

Use `python3 tests/reference_gameplay.py "$JAR" --guardian-watch 600`
with `--guardian-sample controls`, `disabled` or `threshold`. Each trial
creates nine occupied clusters of wooden or iron doors on pre-generated
flat ground, 76 blocks apart. Both observers count occupants at arrival
and record new type 99 entities with metadata 16 equal to zero. Birth
times vary. A run with no birth is inconclusive.

With both general animal and monster spawning disabled, the original
produced wild iron golems at (1228, 4, 1231) after about 120 seconds
and (1227, 4, 1152) after 225 seconds, each near 24 sheltered doors and
20 villagers. The threshold trial recorded a shared birth at
(1154, 4, 1220) after 46 seconds with 21 sheltered doors and 16 villagers.
No birth was observed at the 10 or 12 resident plots in the disabled
sample. Closer spacing of 66 blocks in exploratory trials produced
births between plots, as far as 29 blocks away from the nearest plot
center. Those plots were excluded from threshold observations.

Rust estimates one defender per 16 villagers at a minimum of 21 homes.
The census uses both halves of a wooden door, counts shaded positions
within five blocks on each side along its axis, and requires unequal
totals. Open doors retain that axis. Unloaded sky samples are excluded.
Only a bounded loaded neighborhood near live villagers is examined.
No village records are inserted into a save. Already present golems
count toward the local limit. The opportunity rate of roughly once per
7000 ticks, 10 spawn attempts, spawn volume, density, census distances
and limits are estimates. Close village merging, large settlements,
vertical stacks, unloading edges and overlapping roofs need further
reference comparisons.

In `village_guardians`, two synthetic Rust clients started among 16 adults.
One built the final shelter and both observed its block change and the
same wild defender. The server retained exactly one after a repeated
seeded opportunity and restart. Controls cover a missing roof, iron door,
balanced shade, cover beyond five blocks and 15 adults. These tests
supply the random seed for an opportunity while retaining actual
census and spawn checks. They do not measure natural spawn frequency
or client rendering.

## Windows village restart control

On Windows the walk to the village, edit, departure, late arrival and
restart test failed on three of four isolated runs at 104094b. The
offline region inspection after shutdown kept its file open while
the next server instance tried to replace that region. The isolated
build with only the reader lifetime fixed passed eight consecutive
Windows repeats. No file replacement or permission behavior changed.

## Villager courtship

Use `python3 tests/reference_gameplay.py "$JAR" --villager-watch 105 --villager-sample ages`.
In a Java run with nine pairs of adult farmers at 21-door plots, two
peers saw six newborns from 13.22 to 94.83 seconds after beginning
observation. Both saw the same child professions 0, 2, 1, 1, 4 and 4.
The first parent ages could still read zero as the spawn packet arrived.
One pair read 6000 and 5999 while the infant read -23999. The stopped
native save had six negative and twelve positive age fields. A separate
save made immediately after a birth contained 5998, 5998 and -23998.

A further 70-second `ages` trial recorded five shared births, five
negative age fields and ten positive cooldowns on disk. Neither peer
received entity status packets during the trial. No extra status packet
for heart particles has been added based on that sample.

In a 270-second `capacity` run, births occurred at plots with two
villagers and nine houses, and at plots with three villagers and twelve
houses. None were seen at eight houses. In a 420-second `doors` run,
two sheltered plots with 21 doors and five villagers reached seven,
including one whose only roof blocks were five steps from each door.
The iron, symmetric and six-step controls produced no child. These are
samples, and ticking at the edge of a player's view may be incomplete.

Rust estimates capacity at 35 percent of recognized houses rounded
down. It uses a 300-tick courtship after a probabilistic search.
Timing, mate selection, line of sight, threat cancellation and the
uniform distribution over professions are estimates. Both adult ages
and the infant are saved together. The pair itself is transient.
In `village_families` two Creative visitors spawned adults across a
chunk seam, added a ninth roof and triggered a seeded search.
One run removed the roof during courtship and saw no child.
The other observed the newborn and both cooldowns, added three more
roofs to isolate the cooldown from capacity, and verified ages,
profession and continued refusal to pair after a clean restart.
These trials use simulated protocol clients.

## Shelter at dusk and in rain

`python3 tests/reference_gameplay.py "$JAR" --shelter dusk` puts seven
villagers outdoors in separate lanes. Two observers tracked every
villager through a wooden door into a room on the original server.
In a sunset trial some wandered inside earlier, but most turned toward
the entrances around 12550 and all seven were indoors by 12639.
The `night` and `rain` samples also showed all seven entering. The
`desert` trial confirmed the same response during global rain despite
the dry biome. Exploratory `clear` and `open` (unroofed) controls showed
occasional crossings from wandering. The `iron` control stayed outside.

An independent dusk run saw three early crossings by tick 12339,
all seven inside by 12679 and all still inside at 13039. For a
daytime comparison run `--shelter desert-mixed` and `--shelter rain-mixed`.
Each tracks five roofed wooden lanes, a roofless wooden lane (11) and
a roofed iron lane (13) during 55 seconds of continuous global rain.
Both observers must see an entry (relative Z below 6) before an exit
(relative Z above 7) counts. In the original desert and plains runs,
both observers saw the roofless resident enter and the resident of
roofed lane 7 return outside by tick 6319. Six villagers re-emerged
in the desert and five on the plains. The iron door held in both.
On the plains, lane 3 was occupied at tick 6099, outside at 6199 and
occupied again at 6219. In the desert the same sequence for lane 5
appeared at 6119, 6239 and 6299. These are one-second samples from
the observers' latest time packets. The precise crossing times and
reasons for choosing a particular door remain uncertain.

Rust uses estimated hours 12540 through 23459 and the global Overworld
rain flag. Searches for one-sided shelter use the same wooden door
assessment as the village census. The search spans up to 16 blocks
across loaded columns and one block above or below the villager.
Searches are staggered and successful choices last at most 240 ticks.
Villagers use the existing crossing and closing behavior.
Wandering, obstructions, long journeys over uneven terrain and precise
dawn timing remain approximate.

`village_shelter` includes eight simulated players watching a change
to dusk. They see five villagers enter, paired sounds and closed doors,
with iron and roofless controls. A returning observer checks the
villagers' positions and closed doors after restart and again 1.5
seconds later. The roofless control checks the Rust shelter decision
in these fixed lanes. Exact wandering around roofless doors and visual
timing in a genuine client remain unverified.

The two daytime TCP tests trigger rain at 6000 on the plains and in
the desert. Two keepers track all five roofed wooden lanes and check
that the same villager enters, leaves and returns while rain continues.
They also check door sounds and the iron control. Both cases completed
the first round trip within seven seconds of the rain command in the
focused run. The earlier desert test with the new round-trip assertion
timed out at 30 seconds before the fix. Rust releases the
shelter route after the crossing and allows ordinary wandering, then
searches for shelter again when outside. The rate of excursions and
the length of time spent outside remain approximate.

Three optimized Linux runs of `cargo test --release -- --ignored
--nocapture profile_dusk` with 64 villagers, 32 entrances and eight
player views placed 61 villagers under shelter by step 240. Over 240
mob updates per run, median time was 0.35–0.42 ms, p95 was 2.22–2.58
ms, p99 was 3.91–4.85 ms and the slowest step was 6.57 ms. This times
`step_mobs` alone on a shared host. The separate optimized TCP test
observed all five entrances close at 5.15 seconds on eight connections.

## Returning through obstructed courtyards

`python3 tests/reference_gameplay.py "$JAR" --village-return` starts
nine separate courtyards at time 15000. In a 75-second original server
sample both observers recorded the same seven villagers indoors.
Those included the resident already under the roof, two unobstructed
starts, walls five and eleven blocks wide, two staggered barriers and
a low wall. The low-wall resident reached Y=5. The iron door and
completely blocked courtyard kept their residents outside.

No observer recorded a resident back in the courtyard after entering
during the night. After the operator set the time to 6000, the low-wall
resident returned outside about 24 seconds later. The other six stayed
inside for the remaining daylight observation (55 seconds total).
Observers can join after movement begins. These samples establish
reachable rooms and continued occupancy, without identifying the
precise route, departure probability or dawn threshold.

Rust tries up to three nearby doors using the same bounded search
as following pets. Each search expands at most 128 nodes. A waypoint
is reconsidered on arrival or after 32 ticks. Idle residents avoid
opening a sheltered doorway outward at night. A threat can still take priority.

`two_neighbors_watch_courtyard_detours_at_night` checks two TCP
clients' movement packets at the gaps in both walls and the staggered
barriers. Each sees three crossings into another chunk, the doors
closing and continued occupancy after route expiry. The fourth
courtyard has no gap. `idle_villager_can_open_exit_again_at_dawn`
compares an identical outward wander just before and at tick 23460.

## One-block steps on the way to shelter

`python3 tests/reference_gameplay.py "$JAR" --village-return steps`
starts nine villagers eleven blocks from wooden doors at night. In
two 35-second samples on the original, both observers saw arrivals across
a one-block ridge, a four-block-long terrace and a raised gap offset
two blocks to one side. The residents whose doorways were one block
higher and lower than their starting floor also entered. A two-block
wall, fence, low ceiling above the ridge and low overhang immediately
before it kept the other four out.

`two_observers_track_one_block_steps_to_shelter` uses narrower lanes
with the same elevations and a five-block-wide offset court. Both TCP
observers check crossing height, lateral movement through the offset
gap, arrival height, door sounds and closed doors. Villagers can
straddle adjacent floor heights while stepping. The planner checks
headroom over the lower side and limits each search to one block
above and below the current level. Pets retain level paths and full
footprint support. Rust steps change height discretely. Jump arcs,
partial blocks and long flights of stairs remain unverified.

## Injury to a villager

Run `tests/reference_gameplay.py <jar> --village-defense SAMPLE` with
`wild`, `lethal`, `snow`, `built`, `iron`, `empty` and `creative`.
Two peers watch a single villager and iron golem on a disposable plain.
Both see golem metadata 16 equal zero on the imported wild guardian
or one after a player assembles the iron T and adds a pumpkin. After
eight seconds the operator injures the resident, with the bystander
initially nearer the guardian. Both peers watch for ten more seconds.

With one wooden doorway shaded on one side, an unbuilt guardian attacked
the Survival assailant after a punch, after a fatal punch and after a
snowball. Both peers saw villager status 2, also 3 for the fatal hit,
then golem 4 and attacker 2. Only the assailant lost health. Neither saw
a swing with an iron door, no door, a player-built golem or the Creative
attacker. This Creative control differs from striking the golem itself,
which produced a swing in the prior direct retaliation trial.

Rust checks the injured villager's own homes using its position before
the saved hit, then reuses live targeting of the named player. The
current hit must be attributed to a player. Delayed experience credit
alone cannot raise an alarm. Village extent is a bounded local estimate,
targeting uses the existing 16-block limit, and long chases, competing
assailants, alert lifetime and other indirect damage remain unmeasured.
`village_defense` runs eight TCP scenarios with non-operators, adding an
unroofed control. It uses a walled pen with a feeding slit because the
four isolated posts of the original comparison allowed diagonal escape
in a Rust trial. No genuine-client check was made.

## Walking through pens

`tests/reference_gameplay.py <jar> --fence-pens` watches 196 subjects
in disposable plots, with seven per design for each of villagers, pigs,
chickens and sheep. Two observers sampled for at least 120 seconds. An
exit requires both clients to see a displacement beyond the pen's edge.
A rise above 145/32 blocks at one client counts as a jump sample, which
can include later movement after escape. Some animals moved during login.
These are sampled outcomes, not rates.

No exits were observed with four isolated wooden posts, continuous
wooden or Nether brick fencing, or a closed gate. Every species left by
an open gate and also over one-block stone walls. Nether brick fencing
produced conspicuous unsuccessful jumps. Two chickens even escaped the
isolated Nether posts in the first run. No jumps were sampled in either
wooden pen or behind the closed gate in that run.

Rust reproduced the villager walking from (7,4,4) to (5,4,7) across the
diagonal gap between four wooden posts. A pig also stayed beside an open
gatepost while approaching wheat. Ground routes now avoid wood post and
closed gate cells and line up at open gates. Physical collision boxes,
knockback, projectile paths and Nether post gaps are unchanged. Two peers
verify the villager stays inside and a chicken, pig and sheep follow wheat
through a gate after a player opens it. This does not add Nether fence
jump attempts, general pathfinding or a full-block jumping animation.

## Iron golem flower displays

The original server probe `--golem-roses day` surrounds 196 individual
golems with glass, alternating both values of PlayerCreated. Fifty-six
pens also contain an adult, 56 contain a child and 84 are empty apart
from the golem. The plot has no doors. `--golem-roses night` starts with
the same population at time 15700. Only status 11 is counted here.

Over 160 daytime seconds both observers recorded the same sequence of
139 status events in the first grouped trial. All 22 complete displays
in adult pens sent status 11 twice, at the beginning and about 20 seconds
later. The 28 complete displays in child pens had the same pair. Of those,
24 also sent an intermediate 11 after 5.7–18.8 seconds, with children
observed approaching to about two blocks. Six more displays took place
in pens next to the adults across glass. No display was seen in the
center of the empty area or during the 80-second night control. A repeat
included two consecutive status 11 packets at a 20-second boundary and
a further 11 twenty seconds later on the same golem.

Rust uses a 400-tick window. The daylight boundary, six-block search,
one chance in 8000 per eligible tick, child response delay and choice
of recipient are estimates. Both types of iron golem participate. A
combat target takes precedence, and unfinished displays are transient.
No inventory transfer or metadata byte is inferred from the signal.
A genuine-client check of flower rendering and animation duration is
still needed.

The repeat recorded 120 matching daytime status 11 events and another
night without a display. Rust's two TCP trials start at night, seed the
next chance with 34799, then an operator sets daylight. Both sockets
verify the adult's pair, the child's approach, the third status in the
child case and the final signal about 20 seconds after the first.

## Midnight siege comparisons

Two reference players in a disposable flat village alternated daytime
with time 17996, then observed the six seconds following a wave. The
original server ran with normal monster spawning disabled. Using
`tests/reference_gameplay.py <jar> --siege-waves 10 20` stages ten
sheltered wooden doors, twenty adults and a brightly lit survey floor.
`--midnights` limits the number of trials. The clients read the support,
feet block and block-light nibble at each original zombie spawn packet.

* With 26 doors and 20 residents on a plain grass floor, both observers
  saw the same 16 zombies on the eighth midnight, including births close
  to the players. A ten-door trial on a mixed floor produced 17 on its
  eighth midnight. Median separation was about 150 ms with occasional
  intervals near 300 ms. Coordinates were whole blocks.
* In that 17-zombie trial all recorded feet cells had block light 15.
  The fixture explicitly supplies a full BlockLight array and a pattern
  of grass, glass, slabs and glowstone. Grass or dirt supported all the
  zombies. Feet sometimes intersected glass, slabs, doors or glowstone.
* A Peaceful repeat (`--difficulty 0`) produced 15 transient zombies
  on the fourth midnight. Both peers then observed all 15 removals.
* A nine-door, twenty-resident trial and a ten-door, ten-resident
  trial on grass produced no visible wave in 40 opportunities each.
  These are observations of a random event, not proof of a threshold.

### Replaying village scenarios

Run `python3 tests/gameplay_soak.py --villages --rounds 1` to execute
the fixed village scenarios followed by one seed of the construction
and survival scenarios. Each case must report one executed, passing
test. The runner records independent packet traces in a new directory.

A restart trial once timed out waiting for a zombie at packed position
(−1054, 128, −229). Its chunk (−3, −1) was cached for lighting outside
the observer's view of chunks −2 through 2. The restart comparison now
uses the streamed view and still checks the saved location of every
observed siege birth. A separate two-client control places a zombie at
X −32.5, only visible to the western observer.

### Siege observer positions

Run `python3 tests/reference_gameplay.py "$JAR" --siege-waves 26 20 --midnights 42 --siege-view roof`
and substitute each view below. Two peers on the same side of the boundary
confirmed all 20 villagers before the first trial. Positions are offsets
from the middle of the two rows of 13 doors, before player offsets of
+0.5 and −1.5 on X and +0.5 on Z. Raised observers stood on glass.

| View | East, up, south | Trial of first visible wave | Zombies per observer |
| --- | --- | --- | --- |
| roof | 0, 10, 0 | 17 | 11 |
| east | 30, 0, 0 | 4 | 16 |
| south | 0, 0, 31 | 16 | 14 |
| loft | 0, 10, 31 | 16 | 15 |
| rim | 0, 0, 32 | 2 | 11 |
| outer | 0, 0, 33 | None in 42 | 0 |
| beyond | 0, 0, 34 | None in 42 | 0 |
| corner | 26, 0, 26 | None in 42 | 0 |
| far | 38, 0, 0 | None in 42 | 0 |

These samples support a three-dimensional distance below 33 blocks for
this small village. The exact boundary and larger settlements remain
uncertain. The Rust rooftop regression originally saw no siege. With a
resident anchoring the census, both TCP observers now agree on births
at roof, south, loft and rim, and absence at corner and outer. The
seeded Rust plot uses ten doors and keeps the existing light controls.

Rust keeps sieges **off by default**, including on old configurations,
and requires `village_sieges = true`, `spawn_monsters = true` and a
non-Peaceful difficulty. It requires clear feet and head cells, a
supporting floor and a collision-free body. These are deliberate
differences from the reference. Only siege spawns skip ordinary darkness
and player-distance checks. Hard zombies can break wooden doors using
the existing pursuit behavior. Leave the option disabled around builds
where this damage is unwanted.

Ten doors with 19 residents and the illuminated floor likewise produced
no wave in 40 midnights. Rust estimates a ten-door, twenty-resident
minimum and one chance in ten per midnight after an occupied daytime
tick. A bounded local census tries at most eight players. The selected
village gets up to 20 placement attempts spaced three ticks apart,
around an estimated peripheral point. Unfinished scheduling is
transient and stops if all nearby players leave. Existing zombies use
ordinary saves. Exact chance, historic village boundaries, candidate
selection, placement retries and a recently added door's effect remain
uncertain.

`village_waves` uses seed 299 for the siege decision. Two TCP observers
see the same wave under a glowstone roof across a chunk boundary, with
glass and blocked headroom as placement controls. They rewind the same
midnight to check against a second wave. A returning player compares
the loaded zombie population with saved positions using fresh runtime
IDs. Other plots exercise the default, Peaceful, disabled monster
spawning, nineteen residents and nine doors. A configuration without
the key is also checked. No graphical client verification was made.

## A walk from the library to the village wheat plot

A fresh seed 12 settlement contains three farmers and one resident each
from professions 1 through 4. Two unarmored Survival clients start on
opposite sides of a library door. One opens the bottom, walks through,
and the other closes the top. Both check the lower metadata as it moves
from 1 to 5 to 1. The road crosses a chunk boundary on the way to the
irrigated field. They check the well and irrigation channel, reap mature
wheat at (111,94,180), see wheat drop, and the second player replants.
A late visitor sees the new crop and the same seven residents.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_VILLAGE_WALK="$OUT/village" cargo test --locked two_neighbors_leave
python3 tests/reference_gameplay.py "$JAR" --village-walk "$OUT/village"
```

The original reads a copy of the newly generated Rust terrain, before
the walk. The original peers need to wait for the adjacent irrigation
column separately from the wheat column. Both servers completed the walk
through the late arrival. Rust also checks the time change to dusk, matching
wheat entity IDs and a restart with two returning clients. They recheck
crop age, the door halves, time and the shared population by profession.
This exercises one layout. It does not establish population frequency,
natural home-seeking success or the quality of other sites. The time
change is an operator action on the disposable test server.

## Wells and irrigated fields

In the original default world on seed 3, the well at X 163, Z 195
had a cobblestone floor at Y 53. Two peers checked the four inner
columns at X 164–165 and Z 196–197. Each contained water (IDs 8 and 9)
from Y 54 through 64 with air above. A raised
stone lip, two fence levels and a cobblestone roof followed. The Rust
generator uses still water throughout and retains its own village layout.

The original flat seed 12529 supplied the farm measurements.
`--resident-census` checks two plots starting at (-314,4,262) and
(-259,4,320). Both peers saw a 7 by 9 single field and a 13 by 9
double field with a shared log divider. Each irrigation channel runs
seven blocks between two pairs of farmland rows. Both peers counted
15, 16, 16, 10, 13 and 14 wheat blocks at ages 2 through 7 respectively.
These are observations after joining. The counts can change as the
world ticks. Rust draws ages independently in that range and starts
the soil at moisture 0. The larger survey found 388 farmland blocks at
moisture 0 and 32 at moisture 7.

`KousakaResidents` revision 4 enables these plots and deeper wells on
new terrain. A village touching an older cell keeps its earlier well
and field even across the boundary. The seed 86 test starts with
either half of the farm saved under revision 3, then verifies the old
irrigation layout and unchanged edited column after reopening. The
seed 12613 multiplayer hike checks the double field and well. The
seed 12 walk above checks the single field and well in both servers.

## Harvesting after irrigation and reload

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_IRRIGATION="$OUT" cargo test --locked generated_wheat_draws
python3 tests/reference_gameplay.py "$JAR" --village-irrigation "$OUT" --field-seed 12
python3 tests/reference_gameplay.py "$JAR" --village-irrigation "$OUT" --field-seed 12613
```

The Rust run replays 64 batches of 200 ticks of random plant draws
starting at seed 12529. Two Survival peers inspect every row before and
after the draws. All 28 planted cells on seed 12 and all 56 on seed
12613 reached moisture 7. In one run the mature crops increased from
3 to 9 and 6 to 17 respectively. A neighboring soil update can change
a channel block from still water to active water. Both IDs 8 and 9 at
level 0 count as sources. The beds span chunk boundaries at X 112
and X 64, with planted rows receiving water from the next chunk.

After restart both peers checked the soil, water, timber borders and
wheat again. From the border one harvested wheat while the other
replanted it. Both saw the same wheat drop ID and the new age-zero
crop. The original server read separate copies of the post-tick Rust
saves. Its peers saw the hydrated plots, harvested and replanted at
(111,94,180) and (62,73,45). This compares saved fields and interaction
results. The accelerated Rust draws do not establish a matching growth
rate or simulate the full elapsed time of other world systems.

## Gravel approaches on slopes

Run `python3 tests/reference_gameplay.py "$JAR" --village-roads` to sample
the south lane on default seed 12. Both peers observed an unbroken
three-block-wide gravel strip at X 227 through 229. From Z 340 through
349 the gravel stood at Y 67. From Z 350 through 362 it stood at Y 66.
The 69 blocks rested on sand or dirt. Some outer blocks had cobblestone
stairs above them near buildings. The road crossed Z 352 without a gap.

`KousakaResidents` revision 5 extends the Rust crossroads from 21 to
28 blocks in each direction. Each approach samples the height at the
outer end and limits the change to one block per row. The three gravel
blocks in a row share one height. Shoulders blend into the surrounding
terrain through distance 31. This is an approximation. The house plots
remain level, and a steep hillside can still rise or fall abruptly beyond
the gravel. The two generators place villages at different coordinates.

`two_neighbors_climb` uses Rust seed 12. The pair follow opposite
edges of a lane through X 128, reach the higher end at X 129 and
return after restarting. Both verify the surface, support and headroom.
`revision_four_beside` saves an edited revision 4 chunk on either side
of the same boundary. The adjoining terrain keeps its earlier grade
and short roads through a second load while revision 4 fields remain
enabled. The edited column stays byte-identical.

The seed 12613 regression covers all four approaches in a mirrored
village. Starting at Y 71, the west lane climbs to 78 and the east
lane falls to 64. Both remaining lanes end at 69. Every tested row
has three supported gravel blocks and two clear blocks above.

## Association with an occupied village

`--village-patrol oak` and `iron` compare 44 iron golems around the
same four residents, 26 doors and asymmetric roofs. Two clients record
positions every second. Half the golems have the PlayerCreated flag.
After 60 seconds all 16 starting at horizontal offsets of 38, 45, 52
or 59 along X and ±5 along Z were within 32 blocks of the center with
wooden doors. With iron doors those 16 remained at least 38 blocks out.
In the separate `edge` trial the golems at X offsets of 58 and 62 came
back. The groups at 66, 70 and 74 barely moved after the initial wander.
`single` also showed movement toward an isolated wooden entrance.

Rust checks an idle golem's nearest resident on a staggered 80-tick
schedule. The current door census supplies its destination. Travel
begins at estimated distances 32–64 and stops near 24. This approximates
the observed tendency and does not reproduce individual random turns
or resolve overlapping villages. Combat retains priority. A player-built
golem can walk home without gaining authority to retaliate against a
player. `village_patrol` includes an assembled golem and an unbuilt one,
a second player populating a house, movement across a chunk boundary
and a restart. An iron entrance does not attract the pair.

## Which half of a door can a resident discover?

Run `python3 tests/reference_gameplay.py "$JAR" --village-patrol SAMPLE`
with the samples below. Each plot has four golems starting 44 blocks
away along X. Two clients report positions every five seconds. The
table counts golems whose remaining X distance was below 32 at the
30-second sample on the original. Both clients agreed on the counts.
Offsets are door base minus resident feet in whole blocks.

| Sample | Offsets or controls in order | Golems out of four |
| --- | --- | --- |
| east | X +6, +15, +16, +17 | 3, 2, 0, 0 |
| west | X −6, −15, −16, −17 | 2, 3, 4, 0 |
| south | Z +6, +15, +16, +17 | 4, 4, 0, 0 |
| north | Z −6, −15, −16, −17 | 4, 4, 4, 0 |
| above | Y 0, +3, +4, +5 | 3, 2, 0, 0 |
| below | Y 0, −4, −5, −6 | 3, 3, 4, 0 |
| shade | oak, iron, equal cover, unequal cover | 2, 0, 0, 4 |
| sill | Y 0, −4, −5, −5 with raised sill | 3, 3, 0, 4 |
| halves | Y 0, +3, −5, equal cover | 3, 0, 4, 0 |

The sill is a single block beside the door at its base height.
Raising it one block changes the −5 result. In `halves` the sill
balances overhead cover on the opposite side only at the base.
This allows recognition from the top half even when the base has
equal shade. In an earlier Z trial with plots farther from the
observers, the +15 group did not approach. The north and south
trials above keep residents within 64 blocks along Z. Wandering
and ticking at the edge of the loaded area can affect this signal.

The Rust census now tests each half at X and Z offsets −16 through
+15 and Y offsets −4 through +3. It uses the first qualifying half
in bottom-up order and counts each doorway once. A unit test spans
negative chunk coordinates and a door crossing Y=15 to Y=16.
`village_patrol` also checks a door five blocks below a resident and
one four blocks above, with two TCP observers and a restart.

The `split` trial puts one resident at each of two doors separated
along Z by 16, 32, 48 or 64 blocks. It prints X distance and Z
offset from the midpoint. At separation 64, three golems ended
15–20 blocks toward one side and the fourth about 18 toward the
other. These positions alone do not resolve merged village centers.
Rust retains its bounded local grouping for split sites.

## Approaching existing doorways at night

`KOUSAKA_QA_ACCESS=1 cargo test --locked overworld::access -- --nocapture`
prints fixed-point positions from two TCP observers in each fresh Rust
village. The world starts at time 15000. Generated residents already
start under cover, so each Creative player adds a villager to a gravel
road using a spawn egg. No buildings or generated residents are edited.

The observers compare resident IDs and professions. Both follow movement
packets into the first interior cell and agree on the doorway used.
They check both door sounds, closure and occupancy at ten seconds
and recheck closure and cover at sixteen seconds, beyond
the normal route lifetime. The test checks for a roof above the current
feet, allowing for a resident on furniture or in the chapel’s indoor
ladder shaft. The shaft passes through the roof.

| Seed | Generated adults | Approaches |
| --- | ---: | --- |
| 12613 | 3 | Two streets leading to mirrored cottages |
| 12 | 7 | Chapel and north library |
| 18 | 4 | Smithy approach and main road to cottages |
| 31 | 7 | South library and butcher |
| 13 | 7 | South cottage and butcher |

On seed 12613 a villager starting at (87,72,38) sometimes chose the
cottage at (90,72,34) instead of (87,72,42). Both routes count if
the observers agree. Before the separation change below, both observers on the other road saw the
resident at (2117,2304,1069) and arrival at (2128,2304,1072) in wire
units at both samples. This puts their centers only 0.36 blocks apart
in the same cell behind the door. Successful access can still leave a
crowded doorway. These trials do not measure natural return rates,
collision resolution or how the original handles that crowding.

## Two villagers behind one door

`python3 tests/reference_gameplay.py "$JAR" --village-return pairs`
places 24 pairs on the original flat server. Twelve rooms have a
one-block-wide interior and twelve are five blocks wide. In half
of each group one villager starts indoors. In the other half both
start outside. After joining, two clients watch 35 seconds from the
operator's change to night. Both saw both villagers indoors in all
24 rooms on two runs.

The probe combines position changes less than 30 ms apart. It starts
a close interval when both centers are indoors and less than 20 wire
units apart on each horizontal axis (20/32 = 0.625 blocks). It ends
when either axis reaches that gap. No interval ran off the end or
ended in an exit. Packet intervals depend on update timing, network
delivery and rounding. Multiple encounters can involve the same pair.

| Room width | Run | Pairs seen close | Intervals | Median seconds | Longest seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | 1 | 7 | 31 | 0.249 | 0.502 |
| 1 | 2 | 6 | 35 | 0.246 | 1.463 |
| 5 | 1 | 5 | 5 | 0.049 | 0.099 |
| 5 | 2 | 6 | 6 | 0.050 | 0.100 |

Times use the first observer. The second reported the same counts,
with maxima within 0.012 seconds. Of the narrow-room encounters, 19
and 14 respectively reached at most 12 wire units on both axes.
None of the wider-room encounters did. Separation was visible without
player intervention. These trials do not distinguish deliberate motion
from collision responses or establish a physical collision threshold.

### Making room after a crossing

Rust now gives nearby idle adult villagers room just inside a wooden
door at night. On the same floor, each can step up to 0.05 blocks
per tick toward a horizontal separation of 20 wire units on one axis.
A single correction is capped at 0.10 blocks. Only covered, supported
positions with body clearance qualify. Mounted villagers and active
crossings are excluded. The speed and cutoff are estimates. In tight
spaces the pair can remain close, and wandering may bring them back
together.

The two `two_residents_make_room` tests use the same initial cell for
both villagers, a stronger overlap than the original trial. Two TCP
observers on seed 12613 and on the extended southern lane on seed 7261
saw a gap of at least 20 wire units after 0.42–0.87 seconds from the
egg clicks in two runs. They check a gap of at least half a block
another half second later, a closed door and no door sounds. Separate
tests check a fully enclosed cell, ordinary doorway crossings and
villagers riding minecarts.

### Cover on the street

`--village-return eaves` places 24 villagers in separate streets on
the original. A block of exposed gravel separates a wooden doorway
from the neighboring overhang. In two runs both observers saw all six
villagers starting under the overhang, all six on the road and all six
without an overhang inside by 30 seconds. Neither observer saw any of
the six iron-door controls inside. In the first trial five of the six
starting under the overhang were inside at ten seconds.

In generated Rust villages a short wander could take a villager off
the north road under a neighboring roof before its first shelter
search. At night a covered villager beside walkable open sky now
considers a door facing it across the street within an estimated six
blocks. A transparent obstruction in the exposed cell prevents this
retry. On seed 12 the chapel approach can also lead to the cottage at
(90,93,178). The observers check the door actually used, since the
arrival may subsequently wander inside.
