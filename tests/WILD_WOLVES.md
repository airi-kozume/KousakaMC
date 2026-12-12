# Wild wolf behavior in protocol 29

## Health before taming

Two Java trials with `python3 tests/reference_gameplay.py "$JAR" --tame-wolf survival --wolf-angry` found the egg-spawned wolf's initial health field (index 18) was zero. Both peers then saw eight while the owner remained empty. A bare-handed hit while holding a bone lowered that field to seven and raised the anger bit. Three subsequent bone uses left the wolf wild and the stack intact.

Rust previously sent zero even for an injured wolf until it was tamed. The initial egg snapshot still uses zero. Later snapshots and changes now carry health regardless of ownership. The network regression `wild_wolf_health_follows_the_initial_egg_packet_hit_and_restart` compares the egg packet and both updates on two Survival peers, checks the saved Health tag, and observes seven on a new visitor's first packet after restart. The separate angry-wolf fixture starts with eight and still rejects bones. No graphical client was used.

## Natural packs

The original server was explored twice on seed 12613 and once on seed 12529, with fresh worlds and paired protocol clients.

| Survey | Shared wild wolves | Confirmed biomes |
| --- | ---: | --- |
| `--forest -80 400 --wolf-census 12613` | 32 | Forest and Forest Hills |
| `--forest 96 432 --wolf-census 12613` | 21 | Forest and Forest Hills |
| `--forest -128 384 --wolf-census 12529` | 4 | Taiga |

Run each with `python3 tests/reference_gameplay.py "$JAR"`. The clients checked adulthood, empty owners and health eight. Four nearby adults in Taiga stood on grass at Y61 or Y64, one in thin snow and another in tall grass. Overlapping surveys commonly found groups of four connected entity IDs. A few forest wolves were already over sand or among foliage when observed, which does not establish the block underneath them at creation.

Rust selects up to four wolves on the normal animal pass in Forest, Taiga and their hill variants. Eligible feet can contain air, tall grass or a thin snow cover. The normal population budget and spawn exclusions apply. The test `forest_and_taiga_packs_arrive_together_and_stay_wild_on_restart` runs a seeded animal attempt at noon in two generated worlds on seed 12613. Two Survival peers compare all four entity IDs, positions, support, ages, health and empty ownership. One pack spans x=352 in Taiga Hills and three wolves stand in snow. The test then checks both native saves and reopens each on a new connection.

The one-in-twelve attempt rate, placement within four blocks of the first wolf, daylight check and hill-biome coverage are estimates. Taiga Hills remains inferred. Exact Java world-generation populations, including crowding or repeated positions, remain open. Wolves are currently recruited by the live animal pass, so a full animal budget can delay them.

## Nearby wolves answering an attack

Run `python3 tests/reference_gameplay.py "$JAR" --wolf-response wild` on the original 1.2.5 server. Repeat with `owned`, `lethal`, and `pursuit`. The first three scenes isolate wolves behind walls. The last leaves one pack member free between the player who hit the wolf and an initially closer observer.

* A nonlethal Survival hit alerted wild wolves through walls. In three repeated grids with the target at a block center, horizontal offsets -16 and +17 on either axis were inside. Offsets -17 and +18 were outside. Diagonal (+17,+12) was inside. Four blocks higher was inside, five higher outside. In a separate offset trial, higher cells sometimes joined after the struck wolf moved, so the exact vertical timing is uncertain.
* Two seated neighbors, one owned by each of two distinct names, changed flags from 5 to 7. The unaffected health and seating bit remained visible to both peers.
* Hitting one's own wolf or killing the target in a single punch left the others calm. Both clients saw status 2 then 3 for a one-health target. A separate one-health pig control gave the same sequence.
* During free pursuit both clients saw the initially uninjured wolf become angry. The attacker lost two health per hit on Normal. The nearer witness stayed at full health.

Rust tests run with `cargo test --locked wolf_response`. Both Survival clients check flags, health, lethal packet order and target selection. After stopping the grid server, the test reads the Anvil records including per-wolf markers and attacker's name. The pack update uses one save transaction across all affected columns. It tests the observed bounds at impact, and reuses existing 600-tick enemy tracking. Exact Java selection timing, duration, prior target conflicts, negative vertical limits, projectile attacks and non-player retaliation remain open. The correction for lethal packet order in this change applies to direct player hits on wolves.
