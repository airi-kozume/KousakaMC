# Absolute positions for living mobs

`python3 tests/reference_gameplay.py "$JAR" --shelter refresh` uses the
nighttime cart and door fixture. One observer traces a seated villager.
The other follows a villager on foot. Each records the first two
absolute movement packets (0x22) and the most recent world time.
Time packets have a coarser resolution than individual mob movements.

Both observers on the original received the first absolute position
at reported time 18399 and the second at 18799. Both intervals were
20.103 seconds. The rider's packed position stayed (36912,134,37104).
The pedestrian moved from (37103,128,36922) to (37101,128,36958).
Earlier paired runs with both observers watching the same subject
gave 20.100 seconds for the rider and 20.093–20.102 for the pedestrian.
A second mixed watch measured 20.099 and 20.100 seconds, with both
positions unchanged at the two checkpoints. These samples are consistent with the first three-tick update after
400 ticks. They do not establish the exact phase for late arrivals.

Rust checks the monotonic server tick count for each mob in each
observer's view. A spawn or full position starts a new interval.
At the next tracking update more than 400 ticks later, Rust sends
one absolute position even if the mob is still. A movement outside
the signed delta range already sends this packet and restarts the
interval. Normal short moves still use the existing relative packets.
This change applies to living mobs. Cart and player tracking are
separate.

Run `cargo test --locked keepers_receive_full_positions` for two TCP
connections, each tracking both villagers. The unit regression
`relative_steps_use_signed_bytes` checks a large movement just before
a refresh would otherwise be due, then a stationary refresh and the
next short step. Graphical interpolation remains unverified.
