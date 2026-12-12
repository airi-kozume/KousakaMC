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
