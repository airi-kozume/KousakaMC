# Server architecture

A Tokio task owns each client’s socket and handshake deadline. The protocol module consumes fixed fields and bounded strings directly from the stream. The connection moves through handshake, version/name validation, provider verification, local admission and play. Only admitted players count towards the multiplayer-menu population.

The provider interface accepts a name and connection challenge and returns a verification decision. The transport owns TLS, request construction, response limits and timeout. Admission owns the local name registry. A disconnect releases the slot.

The Overworld reads historical level.dat and Anvil columns, streams a square view around each player and generates missing columns for flat worlds and versioned Kousaka Overworld saves. A dedicated blocking worker advances tile timers and furnace state while socket tasks handle authenticated player input.

Valence separates protocol, world and game logic into Rust crates. Pumpkin similarly distinguishes network and world subsystems. Their modern packet and gameplay models target different releases. KousakaMC uses small internal modules and general-purpose Rust libraries. [Valence](https://github.com/valence-rs/valence) · [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)

## Running implementation

| Module | Responsibility |
| --- | --- |
| `config` and `main` | Load validated operator settings, bind TCP and open the world. |
| `protocol` and `server` | Encode network primitives, negotiate login, enforce connection limits and local policy, manage tasks and the shared tick clock. |
| `auth` | Generate connection challenges and check legacy Ely.by sessions. |
| `play` and `inventory` | Decode client actions, maintain per-player slot state and position, publish time, entity and block updates. |
| `world` | Read/write gzip NBT and Anvil regions, format chunk arrays, serialize edits and save player records. |

A world mutex serializes edits on blocking workers. Single-region edits replace a synced temporary region image. Multi-region edits, shared-container transfers and item pickups stage the participating regions and player data together. A directory rename publishes the transaction. On restart, pending images take precedence and installation resumes. A process lock excludes other KousakaMC writers. Region copying limits throughput on large saves.

World creation stores the signed seed and `KousakaTerrainVersion` in native `level.dat`. For each missing column, the generator evaluates its absolute coordinates and the nearby cells containing feature origins. Trees, ore walks, village grades and mine corridors therefore cross column boundaries independently of the direction of exploration. Disk columns take precedence. The server lights a group of nine generated columns against a surrounding one-column border and saves newly visited columns as a batch before sending the view. Structure loot is generated only when the owning column is first created. [Terrain generation](src/world/terrain.rs)

A player's view records the world revision used to send each column. New subscriptions take their snapshot under the same lock used to publish changes. Peers receive allocations, chunk arrays, signs and later block changes. Lighting calculations include neighboring geometry across column and region boundaries. Online subscriptions pin terrain in memory. The cache retains an additional allowance for nearby or recently visited columns. Fresh generated flat neighborhoods reuse their known light arrays. Edits and imported columns use the lighting solver. Each client has a bounded event backlog and a write deadline.

The shared clock ticks at 20 Hz. A separate monotonic tick count drives simulation, so an operator changing world time does not advance a furnace. Furnaces batch work in ten-tick increments. The session tracks inventory predictions and per-player workbench input, while shared containers and native Item entities live in the world. Dropped inventory and player ownership commit together. Time is saved in level.dat. A clean stop closes admission, drains player sessions and finishes pending simulation work.

Loaded entity state drives wire-visible item motion, pickup, creature movement and pressure plates. Crossing a region boundary commits the source removal and destination insertion together. Each session tracks the last fixed-point position it sent. A player entering an existing view receives full spawn data for its current entities.

The Overworld owns the session registry and level metadata. The End opens on first use and has its own region directory, transaction journal, simulation, subscriptions and entity visibility. Both dimensions resolve players through the same provider-scoped records. Transfers retain the verified connection, admission slot, selected item and keepalive state. A transfer to the End commits the arrival platform and destination player record together. Startup recovers pending dimension writes before routing returning players.

## Creature simulation and reference method

The creature simulation uses species and native Anvil tags for decisions, health, timers and movement. Combat targets live Survival avatars. Projectile flight advances on simulation ticks and tests the swept path against blocks, players and other mobs. The server tracks the viewers of each projectile as it moves between their loaded areas. A lethal melee hit saves the dying creature and its drops together. The blast transaction removes its source creeper and applies block, lighting and container changes together.

Reproduce historical behavior with isolated black-box sessions, gameplay observations and captured protocol fields. Keep the original server and licensed client outside the repository. Implement each behavior independently in Rust and record the limits of each comparison in the compatibility ledger.
