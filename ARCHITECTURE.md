# Server architecture

A Tokio task owns each client’s socket and handshake deadline. The protocol module consumes fixed fields and bounded strings directly from the stream. The connection moves through handshake, version/name validation, provider verification, local admission and play. Only admitted players count towards the multiplayer-menu population.

The provider interface accepts a name and connection challenge and returns a verification decision. The transport owns TLS, request construction, response limits and timeout. Admission owns the local name registry. A disconnect releases the slot.

The first world uses historical NBT and Anvil storage. Serialize mutations and save before publishing block updates. Keep disk operations off the async network workers. Initially constrain movement and interaction to the generated play area. Extend simulation and chunk subscriptions as the playable milestone grows.

Valence separates protocol, world and game logic into Rust crates. Pumpkin similarly distinguishes network and world subsystems. Their modern packet and gameplay models target different releases. KousakaMC uses small internal modules and general-purpose Rust libraries. [Valence](https://github.com/valence-rs/valence) · [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)
