# Furnace fuels in Minecraft 1.2.5

Run `python3 tests/reference_gameplay.py "$JAR" --furnace-fuels` with the original
1.2.5 server. In a disposable flat world, two synthetic Creative clients
opened the same furnace for each sample. One put sand and one candidate fuel
in the input slots. Both checked block state, fuel contents and window
property 2. The second client saw the changes without predicting any clicks.

All 35 samples agreed on both connections. Each accepted fuel disappeared
when the furnace lit, including the lava bucket. No empty bucket appeared.

| Total ticks | Sample IDs |
| --- | --- |
| 20,000 | 327 |
| 2,400 | 369 |
| 1,600 | 263 |
| 300 | 5, 17, 25, 47, 53, 54, 58, 63, 64, 68, 72, 84, 85, 96, 107 |
| 100 | 6, 280 |
| Unlit, item retained | 26, 35, 43, 44 with damage 2, 50, 65, 69, 268–271, 290, 323, 324, 333 |

The Creative probe injected block IDs 63, 64 and 68. Ordinary sign and door
items 323 and 324 stayed in the slot. Although wool burns in a fire, it
failed as furnace fuel.

Run `cargo test --locked -- interop_tests::fuel:: furnace` for Rust coverage.
The Survival replay uses two players to load six shared furnaces. They
test note blocks, wooden pressure plates, jukeboxes and lava buckets against
wooden slabs and wooden door items, then reopen all six after a clean restart.
The unit test covers the block and inventory ID distinction. The original
probe checked ignition and reported duration, without waiting 20,000 ticks.
No graphical client verification was performed for this change.

## Output capacity and input interruption

To compare the same native furnace fixtures in both servers, point
`KOUSAKA_QA_FURNACES` at a new directory when running
`cargo test --locked -- saturated_outputs_and_interrupted_smelt`, then run
`python3 tests/reference_gameplay.py "$JAR" --furnace-stacks "$KOUSAKA_QA_FURNACES"`.
The reference probe copies the fixture to a temporary world.

Both servers left an unused coal and two sand untouched when the output
was already 64 glass or one stone. With 63 glass, both clients observed
ignition. Removing both sand at about 30 ticks reset cooking progress to
zero and the fuel countdown continued. Returning the sand restarted cooking.
At 64 glass exactly one sand remained, progress stayed at zero and the
fuel kept burning. The Rust replay additionally verified both players saw
the same saturated inventory after restarting the server.

## Smelting inputs

Run `python3 tests/reference_gameplay.py "$JAR" --smelting` for a 35-input
comparison. Both original-server clients saw 15 furnaces light and 20 leave
coal in place. They reopened all 15 lit furnaces and agreed on each product,
count and damage value. In particular, ordinary redstone ore (73) produced
one redstone dust. Glowing redstone ore (74) stayed cold. Coal, lapis and
diamond ores yielded one coal, one dye with damage 4 and one diamond
respectively. Neither netherrack nor a clay block smelted.

The Rust Survival replay shift-clicks all four newly supported ore IDs and
coal into shared furnaces and checks both clients see each product after
restart. The separate original probe `--furnace-shift` checked 14 automatic
transfers. A second client saw all four ores and a dual-use log go to input,
note blocks and jukeboxes go to fuel, and neither furnace slot receive a
door item. Every click was accepted.

## Imported burn totals

Export five native tiles with `KOUSAKA_QA_BURN` set to a new directory and
run `cargo test --locked -- native_furnace_burn_totals`. Use
`python3 tests/reference_gameplay.py "$JAR" --furnace-burn "$KOUSAKA_QA_BURN"`
to repeat the comparison in a disposable copy.

For 900 ticks of remaining fire the original server sent property 2 as
1,600 for coal, zero for an empty slot, 100 for a stick and zero for stone.
Even an unlit furnace containing unused coal reported 1,600. Removing the
coal left the active furnace's total unchanged. Both peers agreed.

The Rust replay initially reported zero for the first coal sample. It now
derives missing totals from saved fuel once in memory on load. This step
does not trigger a save. Rust retains its existing custom totals across
restarts, including after the remaining fuel has been removed.
