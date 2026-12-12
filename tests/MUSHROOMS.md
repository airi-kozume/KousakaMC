# Mushroom plots and stew

## Rust Survival scenarios

Run `cargo test --locked interop_tests::mushrooms::`. Two independent protocol players join each disposable world. Tests exercise brown and red mushrooms on exposed mycelium, rejection in direct sun, little and giant harvests, blocked and successful fertilization, a roof's shadow edge and workbench recipes. They compare the giant's soil, trunk and every cap cell across four chunks, reconnect after a full restart and break a stem with Silk Touch. The cook eats the crafted stew, gains six food points and the observer sees the held bowl return. Another pair plants a red mushroom at (15,4,15) and sees a daughter at (17,4,17) before a third player loads both after restart. This test advances the ordinary section sampler using seed 13841.

## Original dedicated server

Reproduce in disposable saves with `python3 tests/reference_gameplay.py "$JAR"` and the flags below. Creative prepares the plots for two protocol clients. Fertilization and mining use Survival.

* `--mushroom-room` placed red mushrooms beneath a 7×7 stone roof at Y6 on the flat Y3 surface. At one row off center only the middle three of seven cells accepted a mushroom. Stone and dirt worked under the roof, glass failed. Open grass also rejected placement at time 15033. Four uses beneath the low ceiling left all 32 bone meal. Harvest returned one red mushroom. Workbench transactions accepted the three-plank bowl recipe for four bowls, then a bowl and one of each mushroom in scattered cells for stew.
* `--mushrooms 39` and `--mushrooms 40` with optional `--mushroom-tool hand` or `--mushroom-tool silk` surveyed giants. In seven diamond-axe trials per species a stone overhead blocked growth without cost, while one dose on the clear side converted mycelium to dirt, left trunk metadata 10, and raised a cap four to six blocks above the root. Both observers agreed on the cap metadata recorded in the Rust tests. Dig start immediately followed by finish broke a segment in about 0.30 seconds by hand or 0.05 seconds with the diamond axe. Ordinary harvests included empty drops and loose small mushrooms. Silk Touch returned a giant block with metadata zero per segment.
* `--mushroom-spread` staged 225 small mushrooms on mycelium in 25 native columns and pumped both clients for two minutes. Both observers recorded 11 new mushrooms in one 124-second sample.

These observations constrain shape and outcomes. They do not determine the exact clearance volume, height distribution, opaque support list, drop probabilities, spreading odds, crowding and random-walk rules. Those remain approximations. The field test uses fixed terrain and does not check natural mushroom biome generation. Genuine graphical client verification is outstanding.
