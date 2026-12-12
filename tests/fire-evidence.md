# Fire spread and compatibility evidence

## Protecting existing worlds

The updated example configuration opts in with `fire_spread = true`. Settled lava can ignite nearby fuel. Flames can consume adjacent fuel, spread through nearby air and prime TNT. Enabling this option on an existing world could destroy wooden buildings next to fireplaces. Back up the world and inspect hearths and lava channels before enabling spread.

Omitting the setting, starting without a configuration file or choosing `fire_spread = false` disables these effects. A first operator save retains the disabled setting when the server started without a file. Players can still light or extinguish fire, and fire can still damage entities. Direct flint and steel ignition of TNT continues to work.

## Original 1.2.5 trials

Two independent clients on a private, disposable flat save used the original dedicated server with SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`. Run `python3 tests/reference_gameplay.py /path/to/server.jar --fire-spread dry` and substitute the desired trial name. The table records individual stochastic runs.

| Trial | Observations |
| --- | --- |
| dry | Both clients saw fire in former wool and plank cells, in neighboring air and above fuel. After 40 seconds all seven wool and seven plank blocks were gone. Four netherrack fires persisted and all four stone fires went out. |
| rain | The four stone fires went out and all seven planks survived. All four netherrack fires persisted. The four pieces of wool touching them vanished while three between them survived. |
| controls | All seven note blocks and seven stone blocks survived 40 seconds. Neither observer saw secondary fire. |
| materials | After 65 seconds planks, logs, leaves, wool, bookshelves, wooden stairs and fences were gone. A gate, note block, crafting table, jukebox, glass, stone and bricks survived. |
| height | After 90 seconds, four of five wool blocks five blocks above the flame had burned and all five six blocks above survived. Both peers saw a secondary flame four blocks above the source. |
| tnt | Both players saw a primed TNT object. The observer recorded a blast 4.02 seconds after priming. |

## Rust verification

The network tests in [fire_spread.rs](../src/interop_tests/fire_spread.rs) use disposable Survival worlds. Test-only draws with seeds 31 and 6 make the first burn and elevated ignition reproducible. Two clients observe fire across a chunk after a restart, compare fire metadata and light, and extinguish both cells with a third player watching. Other trials check elevated ignition, exposed rain, priming followed by a shared blast, and a legacy configuration protecting planks. One separate test verifies the initial operator save. Run `cargo test --locked fire_spread`.

The implementation processes at most 256 due sources per pass. A source spreads only within a subscribed chunk and examines already loaded terrain. Changes share the ordinary lighting, block persistence and TNT update paths. Secondary fires get independent native scheduled ticks.

The weighting of material consumption, spread and inherited ages remains an estimate. Exact random sequences, humidity, rain at roof edges, the full combustible material list and attachment drops need further work. Servers that keep spread disabled retain the earlier fixed schedule. No graphical client or production world was used in these trials.

## Instrument and fire cross-check

Run `--fire-spread music` on the original server and `cargo test --locked two_switches_hold_a_note` on the Rust server. A stone-supported note block sounds once when tuned and again on the first rising edge. Netherrack fire beside the powered instrument consumes wool on its opposite side. Trading power between levers and then releasing both stays silent. Both observers on each server heard precisely three drum notes at pitch one, including the final new rising edge.

## Settled lava ignition

On an isolated 1.2.5 Easy server, two peers built two matching lava channels and watched for 120 seconds. Reproduce the three layouts with `python3 tests/reference_gameplay.py /path/to/server.jar --lava-ignition edge`, substituting the trial name.

| Trial | Original observations |
| --- | --- |
| edge | Fire first appeared above planks after 50.77 seconds. The plank and flame disappeared together. A second consumed plank cell filled with flowing lava at level 2, then settled. The opposite stone bank remained intact. |
| height | In one trial no flames appeared. In a second, air ignited two blocks above the lava after 3.7 seconds. Four of five wool blocks three blocks above burned. All five at four blocks above survived. |
| cap | A continuous stone layer above one channel protected all five wool blocks. At the exposed channel, fire appeared at the height of the suspended wool, two blocks above the lava. Three wool blocks were lost. |

Run `cargo test --locked interop_tests::lava::`. The first Rust regression failed waiting for the initial flame on the earlier build. After the correction, two Survival clients can pour a bucket, restart with the pool still settling, see flame and light cross a chunk boundary, and watch the bank give way to flowing lava. The same pour with spread disabled leaves planks intact. Another pair checks suspended wool above three pools and mines a hole in a protective stone lid. The tests replay recorded random block tick seeds 12562, 13919, 12551 and 13093, with fire draw seed 54 for the bank.

A settled lava block can light air in a short rising path using the existing random block tick system. Flame removal after the last supporting fuel burns now occurs in the same edit. Exact odds, the remaining material list, biome effects and other difficulty settings remain unverified. No genuine client has verified these changes.

## Fire ages and wooden work surfaces

Run `--fire-spread ages` on the original server. Two players watched 14 stone fires and 14 netherrack fires. Sixteen visitors joined over 48 seconds. In the first run the stone fires expired after 9.62 to 37.28 seconds. Two stone fires survived the full second run. The highest observed isolated stone age was four. Netherrack fires remained and reached ages up to 15. In both trials, fresh chunk snapshots included age changes while connected observers received only extinction packets.

With spread enabled, Kousaka advances age on a sampled one in three ticks and schedules repeat checks 30 to 39 ticks apart. The initial delay remains 35 ticks. Isolated stone flames expire on the check following age four. These rates are estimates from the samples. A regression confirmed the previous implementation leaked age updates to connected clients. Two peers now see no age-only packets, a third reads the aged flame and a saved world reopens at the same age. Run `cargo test --locked flame_ages_arrive`.

In `--lava-ignition furniture` and `--lava-ignition storage`, lava ignited air above note blocks, crafting tables and jukeboxes. The blocks survived. Two 120-second runs showed no fire above the chests sampled. This negative observation alone cannot establish immunity. The Rust test `lava_lights_wooden` uses two players to tune a note and insert a disc. They observe the flames over all three work surfaces, restart, put out each flame and verify the saved pitch and recovered disc.
