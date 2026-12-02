# Implementation roadmap

| Phase | Deliverable | Acceptance evidence |
| --- | --- | --- |
| 0. Foundations | Source ledger, architecture, test plan, dependency review | Resolve the wire layout against period behavior. Record unresolved inputs. |
| 1. Network | Async listener, ping, bounded codec, handshake and login | Capture a 1.2.5 reference reply. Exercise fragmentation, coalescing, truncation, bad versions and timeouts. |
| 2. Authentication | Fresh connection challenge, HTTPS session verification, local admission | Script positive, negative and unavailable provider responses. Observe discovery and successful live Ely.by login from a configured 1.2.5 client. |
| 3. Storage | Anvil sections, NBT, level and player records | Read copies of period saves. Round-trip unknown fields, block metadata, lights, entities and dimensions. |
| 4. First playable world | Spawn, chunks, movement, block edits and chat, then full player synchronization and inventory | Two clients observe edits. Restart, reconnect and inspect the same blocks and player state. |
| 5. Historical gameplay | Survival and Creative, crafting, mobs, combat, terrain, redstone, fluids and dimensions | Differential tests per mechanic against a legal 1.2.5 reference. |
| 6. Administration | Console, roles, bans, whitelist, settings, save and shutdown | Exercise every privilege boundary and restart with the same moderation records. |
| 7. Extensions | Evaluate scripting, WebAssembly and administrative APIs | Select a design only after profiling and compatibility tests for the core. |

The first play area will be a bounded Creative overworld. Each milestone must build on Linux, with a later Windows release test and a Vista client compatibility run. See [the compatibility matrix](COMPATIBILITY.md) for current evidence.

## First playable checkpoint

The live Windows-to-WSL login and single-column Creative spawn have been exercised. The two-peer suite now covers building, chat, saving and restart on both server platforms. The next playable increment is view-distance-based chunk streaming and unloading, followed by differential tests for inventory transactions, block orientation and neighboring light updates. Preserve the glass-building and signed-challenge regressions while expanding the world. [Compatibility evidence](COMPATIBILITY.md)

The door and initial-light regressions have network tests, including observer, late-join and clean-restart cases. The gameplay peer now decodes whole columns, section masks, metadata, block light and skylight, and can select, use and dig through the TCP listener.

Multi-chunk loading, view-distance streaming, flat generation, persistence and seeded house construction now have multiplayer coverage. Historical default terrain, biome selection, structures and dimension-specific generation remain open.

Paired beds, wooden and iron doors, mounted torches, a lever powering a door, cross-region updates and restart recovery have focused test coverage. The reproducible vanilla reference runner is in `tests/reference_gameplay.py`.

Standing and wall signs, a subset of two-by-two recipes, inventory click reconciliation, shared single and double chests, and furnace smelting now have network gameplay tests. Furnaces resume after a mid-smelt restart.

Local console commands, named operators, kick, broadcast, list, time control and graceful stop are implemented. The operator/guest multiplayer test verifies command permissions, kick persistence and the world clock across restart. Runtime ban editing and finer-grained permissions remain open.

Stone buttons and player-operated pressure plates can power a nearby door. Their scheduled checks use the native chunk TileTicks list. A partially elapsed button pulse resumes on restart. The reference runner and the multiplayer suite cover direct door circuits.

Dropped items, pickup by another player, and releasing stored contents from demolished chests and furnaces are implemented. The gameplay peers verify exchange, late arrival, native Item persistence and conservation across restarts. Survival harvesting and item motion remain separate steps.

Survival now has empty starter inventories, restricted Creative actions, timed block harvesting, native drops, crafting and transactional placement costs. Continue with larger recipes, tool durability, health, combat, hunger, death and respawn.

Three-by-three personal crafting-table windows, selected tool recipes and mining-tool wear now have multiplayer coverage. Closing a table releases leftover ingredients as native item entities. Damage, health, hunger and respawn are the next Survival systems.

Two-player reference and three-client regression runs cover basic unarmored player combat, regeneration, death, dropped inventory and Overworld respawn. The suite also exercises timed eating, cancellation and fall damage. Remaining work includes armor, critical hits, movement and collision, AI, environmental damage and the full food and loot tables.
