# Server architecture

A Tokio task owns each client’s socket and handshake deadline. The protocol module consumes fixed fields and bounded strings directly from the stream. The connection moves through handshake, version/name validation, provider verification, local admission and play. Only admitted players count towards the multiplayer-menu population.

The provider interface accepts a name and connection challenge and returns a verification decision. The transport owns TLS, request construction, response limits and timeout. Admission owns the local name registry. A disconnect releases the slot.

The first world uses historical NBT and Anvil storage. Serialize mutations and save before publishing block updates. Keep disk operations off the async network workers. Initially constrain movement and interaction to the generated play area. Extend simulation and chunk subscriptions as the playable milestone grows.

Valence separates protocol, world and game logic into Rust crates. Pumpkin similarly distinguishes network and world subsystems. Their modern packet and gameplay models target different releases. KousakaMC uses small internal modules and general-purpose Rust libraries. [Valence](https://github.com/valence-rs/valence) · [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)

## Running implementation

| Module | Responsibility |
| --- | --- |
| `config` and `main` | Load validated operator settings, bind TCP and open the world. |
| `protocol` and `server` | Encode network primitives, negotiate login, enforce connection limits and local policy, manage tasks and the shared tick clock. |
| `auth` | Generate connection challenges and check legacy Ely.by sessions. |
| `play` and `inventory` | Decode client actions, maintain per-player slot state and position, publish time, entity and block updates. |
| `world` | Read/write gzip NBT and Anvil regions, format chunk arrays, serialize edits and save player records. |

A world mutex serializes edits on blocking workers. Each accepted edit produces a new chunk, copies the region into a temporary file, writes and syncs it, then atomically replaces the region. The in-memory chunk and outgoing block update follow a successful save. Copying the region per edit is suitable for the small play area and will need redesign before scaling. A process lock excludes a second KousakaMC writer. Shut down other software before opening a copy of its world.

New players subscribe while the world snapshot and avatar list are consistent. Pending movement is broadcast once per tick. Each client has its own write deadline and bounded event backlog. Ctrl+C closes admission, signals active sessions to save pose and slots, and drains the connection tasks. The tick clock starts at zero on each process launch. Time persistence, full player files and streaming across columns remain future work.
