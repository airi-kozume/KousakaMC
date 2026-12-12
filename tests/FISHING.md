# Fishing rods and tracking

## Original 1.2.5 server observations

Run `python3 tests/reference_gameplay.py "$JAR" --fishing cast` or `--fishing water`. Two independent clients join disposable flat saves. The water trial prepares a two-block-deep pool. After the bench is placed the angler enters Survival. Both mirrored recipes of three sticks and two string returned a rod.

* From (1032.5,4,1032.5) at yaw 0 the object spawn carried type 90, data zero and fixed coordinates (33034,176,33040). Both observers saw the same object, followed by a separate velocity packet. A horizontal example gave velocity (126,180,11953), then (83,−1135,7878) about 250 ms later. The observed drag was consistent with 0.92 per tick and gravity 0.04 before drag.
* Reeling a grounded float added two damage. Reeling a rising one added none. The watcher saw arm swings. Switching to a non-rod item destroyed the float without charging damage. Changing to the other rod preserved it. A third client joining late saw the grounded float and both observers received its destruction on disconnect.
* In the pool, horizontal and 25° casts initially submerged then returned to the surface. At 25° one trace dipped as low as Y93 in fixed units and rose to Y126. A steep 65° cast snagged the floor and cost two damage.

## Rust wire coverage

Run `cargo test --locked interop_tests::fishing::`. Anglers exercise both recipes, air and snagged casts, observer equipment, rod switching, disconnect, late arrival, restart and a Nether transition. Two concurrent casts enter a pond from different angles. Switching items cancels only the corresponding float. The test uncovered a bug where the boundary between two water blocks counted as another surface. Fully submerged floats now rise through it.

Tracked motion uses absolute corrections on the five-tick cadence. The original can also emit relative movement. Scatter, obstruction checks, currents, tracking range and expiry remain approximate. Entity hooking, weather-dependent biting and graphical client behavior remain unverified.

## Raw fish

Use `--fishing catch` to observe up to four casts in the two-deep pool. The protocol angler waits for a dip and reels immediately. Timing is stochastic on the Java server. Three successful trials yielded one raw fish per catch, a single durability point and no XP orbs. In one run the angler stood at (1032.5,4,1032.5). A fish at (1032.28125,3.65625,1046.9375) had pickup-spawn velocity bytes (2,42,72), followed by a velocity packet of (157,2686,−11562). Both clients saw the fish and it flew back to the angler. The last signed byte had wrapped. The Rust server now also sends the full velocity for a fresh catch.

The two-player Rust regression `a_visible_dip_yields_one_raw_fish_only_if_reeled_in_time` seeds the fishing draws with 12836. The fortieth submerged draw starts a bite lasting 24 ticks. One deliberate delay forfeits a bite. Reeling the next dip launches the raw fish, the observer sees the rod wear, and both see the same entity spawn and collection. Restart checks the rod and fish. The simultaneous-cast trial uses seed 12529 to exclude bites during its surface checks.

Bite onset, duration, weather influence, submersion and launch direction use estimated distributions or trajectories. The observations establish successful catch behavior and the absence of XP in these samples. They do not establish exact wait probabilities.
