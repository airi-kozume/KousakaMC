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

## Current priorities

Dispensers now craft, store nine shared stacks, fire projectiles and eject items. Six two-player scenarios cover cross-chunk delivery, Survival damage, random slot selection, item conservation and pending shots across restarts. Each server resumed a pending shot saved by the other, and a genuine client saw wool leave the machine. Continue with piston displacement of players and entities, rails and vehicles, and remaining redstone timing cases. [Dispenser verification](COMPATIBILITY.md#dispensers)

Players can now travel through an activated stronghold portal, explore the central End island together and rejoin there after restart. End stone, Endermen, exploding beds, void death and the credits sequence at an existing exit portal have multiplayer checks. New End columns now generate obsidian pillars and destructible crystals. A generated dragon now heals from crystals, takes multipart melee hits and creates an exit fountain and egg after its death ascent. Two network players now share the dragon’s 20,000 experience points across a restart. A genuine Survival client collected loose experience to level 21. Ordinary player-credited mob kills now release experience. Player archery, recoverable arrows and ranged dragon and crystal hits now have multiplayer coverage. A genuine client destroyed a crystal with a bow. Continue with enchanting, wing collisions and terrain damage during flight. Obsidian portal frames now light and collapse across region boundaries. A genuine client completed a round trip through a generated Nether cavern. Multiplayer coverage includes interrupted entry, linked exits, construction, restart, native mobs, beds, water and lava. New Nether areas now generate fortresses with active blaze cages and harvestable wart gardens. Two players walked the bridge network and the original server ran the exported cage. Two Survival players can craft and share a brewing stand, fill bottles and finish a saved batch after restart. A genuine client watched the stand brew three awkward potions. Drinking, active status effects, milk and mooshroom stew now have multiplayer coverage. A genuine client displayed Speed II and Fire Resistance together and cleared them by drinking milk. A genuine client threw a splash potion and received Speed. Network groups now verify direct and indirect hits, undead and spider responses, player-credited splash kills and native in-flight reloads. A private enchanting table, period book and table recipes, equipment tags and level spending now have multiplayer and genuine-client coverage. Efficiency, Silk Touch, Fortune and Unbreaking now have multiplayer mining scenarios, including harvesting, wear and trading the used pick after restart. Power, Punch, Flame and Infinity now have multiplayer combat, hunting and persistence coverage. Melee material damage, Sharpness, Smite, Bane, Knockback, Fire Aspect and common Looting drops now have multiplayer checks. Players can now craft and wear the five period armor sets, absorb hits, break a worn piece and trade it. Four armor slots are visible to other players. Protection, the three hazard-specific protections, Feather Falling, Respiration and Aqua Affinity now have multiplayer and original-server comparisons. Sprinting strikes, falling criticals and rare loot remain open. [Protective enchantments](COMPATIBILITY.md#protective-enchantments-and-underwater-tools) [Armor evidence](COMPATIBILITY.md#armor-and-worn-equipment) [Melee evidence](COMPATIBILITY.md#enchanted-melee-weapons) [Enchanted bows](COMPATIBILITY.md#enchanted-bows) [Enchanted tools](COMPATIBILITY.md#enchanted-mining-tools) A dimension-checked original-server trial now confirms Nether wart growth and the unchanged Overworld control over 900 ticks. Projectile edge cases and expanded fortress layouts remain open. [Enchanting evidence](COMPATIBILITY.md#enchanting-tables-and-bookshelves) [Splash evidence](COMPATIBILITY.md#splash-potions) [Potion effects](COMPATIBILITY.md#drinking-milk-and-potion-effects) [Brewing evidence](COMPATIBILITY.md#brewing) [Fortress evidence](COMPATIBILITY.md#nether-fortresses-and-wart) [Nether travel](COMPATIBILITY.md#nether-travel-and-terrain) [End travel evidence](COMPATIBILITY.md#the-end)

Three independently positioned strongholds per seed now offer an underground library, silverfish cage and twelve-frame End portal in eligible Overworld areas. Players can craft Eyes of Ender and activate a ring. Thrown eyes now guide players toward eligible strongholds, including after a save during flight. Remaining stronghold work includes additional room layouts and historical biome placement. [Stronghold evidence](COMPATIBILITY.md#strongholds-and-end-portal-frames)

Survival players now take lava and flame damage, continue burning on dry land and extinguish in water. Flint and steel can light a hearth. Fire on netherrack persists and fire on an isolated stone surface expires. Continue with spread through combustible blocks, ignition from nearby lava, fire resistance, armor and environmental effects on entities. [Heat evidence](COMPATIBILITY.md#lava-fire-and-flint-and-steel)

Oak, spruce, birch and jungle saplings now grow from random ticks or bone meal. Four jungle saplings can form a large tree across chunk boundaries. The original-server comparison covered all four species, the large trunk and a blocked planting. Continue with branching canopy variants, giant-tree vines and additional crops. [Orchard evidence](COMPATIBILITY.md#saplings-and-grown-trees)

Water and lava buckets now feed scheduled liquid flow. A Survival player can craft a bucket, pour it, follow the stream and recover its source. Replays cover spreading across a chunk boundary, a restart in mid-flow, waterfalls, renewable water, cobblestone and obsidian. Continue with fluid damage, fire, full block-shape interactions and dimension-specific behavior. [Fluid evidence](COMPATIBILITY.md#buckets-and-flowing-liquids)

Ravines now cut through new Overworld terrain. Two players walked the floor across a chunk seam, lit it and returned after restart. Existing exploration is preserved by recording whether each 128-block area was already in use. Continue with period biomes, further structures and fluid behavior at exposed cliffs. [Ravine evidence](COMPATIBILITY.md#ravines)

Cave-connected dungeons now generate in unexplored Overworld columns. Two TCP players looted a generated chamber, saw its zombie spawner activate, mined the cage and returned after restart. The original server also ran the generated cage. Continue comparing room frequency, loot probabilities and spawn placement. [Dungeon evidence](COMPATIBILITY.md#dungeons-and-spawners)

Preserve the same-dimension respawn transition as terrain streaming and dimensions expand. The Windows player confirmed five correct respawns in five deaths on the live server. Two isolated genuine-client replays covered landings inside and outside the current view. The player also confirmed natural wheat growth and leaf decay in the live Overworld. [Respawn verification](COMPATIBILITY.md#respawn-camera)

Village farms and wells now match the surveyed block elevations. Wheat farming, leaf harvesting and decay, water landings, drowning and light-dependent natural spawning have multiplayer regressions. The original 1.2.5 server reproduced farming, drowning cadence and daytime spawns inside a dark enclosure. Continue with biome-specific populations, spawn rates through twilight, fluid flow, sapling growth and other period crops. [Survival and village evidence](COMPATIBILITY.md#villages-farming-water-and-mob-light)

A separate playable Survival Overworld now generates rolling terrain, coasts, forests, caves, six mineable ores, villages and abandoned mineshafts with persistent, shared loot chests. Survival clients have harvested all six ores from naturally exposed veins. It shares the native Anvil storage used by the flat worlds. The next terrain milestones are a wider historical biome set, more stronghold layouts, richer village and shaft layouts and stronger differential coverage of their distributions. [Generation evidence](COMPATIBILITY.md#generated-survival-overworld)


The original bounded Creative milestone has grown into a streamed Overworld with Creative and partial Survival. The foundational genuine-client login is verified. The player confirmed wooden doors, smelting, crafting, persistent edits and the clock in a live Windows session. A genuine graphical client reproduced and verified the floor correction on a copy of the house. The automated peers run against both supported server platforms. [Compatibility matrix](COMPATIBILITY.md)

Continue with historical entity behavior, redstone networks, terrain and dimension generation. Expand the reference and multiplayer scenarios for each mechanic. Preserve the signed challenge, initial lighting, paired door, inventory conservation and clean restart regressions.

Surface population, all 21 eggs, multiplayer sleep and a wider terrain horizon now have gameplay regressions. Dedicated Survival worlds now cover zombie pursuit and observer-visible damage, plus death and respawn beside a saved bed. The first species pass now covers livestock drops, arrow and fireball attacks, creeper fuses and terrain damage, daylight exposure, neutral retaliation, aquatic movement and constructed golems. Continue with obstacle navigation, group aggression, projectile persistence, species-specific special abilities and broader natural habitats. Preserve the Creative house for client acceptance.

Melee recoil, short panic runs for livestock, the push from a zombie hit, and local `/give` now have reference and multiplayer checks. Extend collision and pathfinding around obstacles, sprinting and enchantment effects as their own historical behaviors are verified.

Regular and cave spiders now lunge toward a moving target. Tracked mobs turn their heads as the target moves, including during a jump. Multiplayer checks cover changing sides, a late observer, contact damage and a clean restart in midair. A genuine client sidestepped a naturally spawned spider and took a hit. Next spider work includes wall climbing, obstacle navigation and measuring how often a spider chooses to jump at each distance. [Encounter evidence](COMPATIBILITY.md#spider-lunges-and-moving-targets)

The Windows player confirmed moving heads and gap-closing spider jumps. Ordinary mob movement now advances on the 20 Hz world clock. A genuine client and independent TCP observers verified the shorter steps. Continue with obstacle traversal and species-specific acceleration and turning on varied terrain. [Walking comparison](COMPATIBILITY.md#walking-cadence)

The player has now passed flat-ground movement on Windows. Regular and cave spiders transmit their changing flight velocity during a lunge. Two peers exercised the arc and a midair restart. A genuine client provided a side-view comparison of a regular spider’s jump across three builds. [Spider flight comparison](COMPATIBILITY.md#spider-flight-in-a-genuine-client)

## Completed checkpoints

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

The first persistent creature is the pig. Egg placement, same-level movement toward wheat, streamed visibility, melee, raw pork and cross-chunk persistence have reference and multiplayer coverage. All period eggs now have spawning coverage. Pathfinding and environmental interactions remain open.

Planar redstone dust attenuates by one per horizontal step. A two-player circuit crosses a chunk seam, remains powered after a restart and opens or closes an iron door as players repair or cut the wire. Wire steps, torch inverters and adjustable repeaters now have original-server and network coverage. A genuine client operated a cross-chunk repeater and lamp. Crafted TNT now primes from flint or redstone, survives a restart mid-fuse and chains across chunk boundaries. A genuine client operated the circuit and the original reopened the saved primed entity. Normal and sticky pistons now carry blocks across chunks and resume interrupted travel from native moving tiles. A genuine client displayed continuous movement on both servers. Continue with dispensers, displaced entities and competing same-tick circuit updates. [Piston evidence](COMPATIBILITY.md#normal-and-sticky-pistons) [TNT evidence](COMPATIBILITY.md#primed-tnt) [Circuit evidence](COMPATIBILITY.md#redstone-torches-repeaters-and-wire-steps)

Seeded courtyard runs now combine 144 two-player edits with three clean restarts and independent checks of the resulting block metadata and light. The multiplayer test accepts a replay seed and records the action index.

Dropped items now respond to aim and gravity, collide with terrain, persist their motion across a restart and hand off between native region files. Continue with exact special shapes, fluid motion, burning, stack merging and death-drop spread.

Wooden plates detect Item entities. Both pressure plate materials detect pigs and players. The sensor uses the entity bounding box, and persists the release check and the adjacent door.

A powered redstone lamp lights the neighboring chunk. Its four-tick switch-off delay uses the native schedule, survives a restart and is cancelled when the circuit is repaired in time.

The reference adult-pig loot sample corrected the initial positive-only drop rule. Keep observational evidence for valid empty outcomes as other mobs are added.

The workbench lamp recipe has matched the reference. A multiplayer run takes its output directly from the crafting table to a switched lighting circuit at a chunk boundary.

The reusable soak runner executes both seeded construction scenarios for each requested round, records packet and action traces, and prints a replay command on failure. The overnight release passed sixteen rounds.
