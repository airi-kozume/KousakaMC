# KousakaMC: Independent Minecraft 1.2.5 Server Implementation in Rust

## Project origins and philosophy

Minecraft multiplayer was historically built around a decentralized model: individuals could operate their own servers, establish their own communities, and decide who could participate under their own rules.

We believe that authentication and moderation are fundamentally separate responsibilities. An authentication provider should establish a player's identity. The operator of an independently hosted server should determine whether that player is welcome within their community.

We disagree philosophically with Microsoft's introduction of centralized player reporting and multiplayer account restrictions that extend to independently operated Minecraft servers. While individual communities should have effective moderation tools, we believe decisions concerning participation in privately operated communities should ultimately belong to those communities.

This project is an exercise in software preservation, protocol interoperability, independent infrastructure, and server operator autonomy.

Minecraft Java Edition 1.2.5 has been selected because it represents a particular historical era of Minecraft that we wish to preserve, rather than continually adapting older gameplay to the requirements of contemporary Minecraft infrastructure.

Rust has been selected to provide a modern, maintainable, memory-safe foundation without requiring the original proprietary Java server implementation at runtime.

Ely.by has been selected as an established independent identity provider with documented support for legacy Minecraft authentication protocols.

**This is not a project to pirate Minecraft, distribute proprietary game clients, defeat purchase verification, obtain unauthorized access to Microsoft services, or evade bans on third-party infrastructure.**

Client acquisition and licensing remain the responsibility of the user. The project will not distribute Mojang's proprietary client or server binaries, game assets, account credentials, or copyrighted source code.

We are implementing our own server software, operating our own infrastructure, and selecting our own identity provider for that infrastructure.

Our guiding principles are:

- Authentication establishes identity.
- Moderation belongs to the individual server operator.
- Independently operated infrastructure should remain independent.
- Historical software should not become unusable merely because its original supporting services have changed.
- Modern infrastructure does not require modernizing the experience it serves.
- Interoperability is a legitimate engineering objective.

## Primary objective

Develop an original, native Minecraft Java Edition 1.2.5 dedicated server implementation in Rust, using Ely.by as its default authentication provider.

The intended result is a server that offers the authentic Minecraft experience of April 2012 while providing modern maintainability, independent authentication, and locally administered multiplayer communities.

This is not a modern Minecraft server with a legacy protocol translation layer. Minecraft 1.2.5 is the native target, and its observable behavior is the compatibility specification.

## Non-negotiable requirements

- Native Minecraft 1.2.5 protocol compatibility, protocol version 29.
- Original implementation written in Rust.
- No Java runtime dependency for the production server.
- Compatibility with existing Minecraft 1.2.5 clients configured for Ely.by authentication.
- Proper authenticated multiplayer rather than reliance on unauthenticated offline mode.
- Server-local moderation, bans, whitelists and administrative permissions.
- No dependency on Microsoft or Mojang authentication infrastructure.
- No externally imposed player moderation lists.
- No mandatory telemetry.
- Preserve original gameplay mechanics, limitations and observable quirks wherever reasonably possible.
- Compatibility with existing Minecraft 1.2.5 Anvil worlds.
- No redistribution of proprietary Minecraft software or assets.

## Phase 0: Research and technical foundations

Before implementing substantial functionality:

1. Locate historical protocol 29 documentation, archived wiki.vg materials, and relevant public interoperability research.
2. Investigate existing Rust Minecraft server implementations for architectural ideas and appropriately licensed reusable components.
3. Examine version-specific packet formats, login behavior, chunk encoding, entity metadata, inventory transactions and world serialization.
4. Research Ely.by's documented legacy session authentication interfaces.
5. Where legally obtained reference software is available, use a vanilla Minecraft 1.2.5 server for black-box behavioral and interoperability testing.
6. Identify relevant licensing considerations for third-party dependencies.
7. Document the proposed architecture, implementation milestones and compatibility testing strategy.

Useful starting references:

- https://docs.ely.by/en/minecraft-auth.html
- https://c4k3.github.io/wiki.vg/Protocol_History.html
- https://c4k3.github.io/wiki.vg/Protocol_version_numbers.html

Do not assume contemporary Minecraft documentation applies to historical versions.

Implement original Rust code based on public documentation and observable protocol behavior. Do not transplant proprietary Minecraft implementation code or indiscriminately incorporate code from repositories with absent or incompatible licenses.

## Phase 1: Native protocol implementation

Implement the original Minecraft 1.2.5 TCP protocol.

Initial functionality:

- Legacy server-list ping.
- Protocol version validation.
- Handshake and login.
- Keepalive packets.
- Disconnect messages.
- Legacy string serialization.
- Packet encoding and decoding.
- Connection state management.
- Handling fragmented and coalesced TCP traffic.
- Appropriate malformed packet handling.

Use Tokio or another suitable asynchronous networking runtime.

Do not introduce modern Minecraft VarInt framing, contemporary login states, modern encryption handshakes or later packet layouts.

The original plaintext game transport is an intentional compatibility decision. Preserve the protocol as implemented by historical clients.

Apply modern defensive programming practices to packet parsing, memory allocation, connection management and resource consumption without changing the wire protocol.

## Phase 2: Independent authentication

Ely.by is the default authentication authority because this project operates independently of Microsoft's multiplayer infrastructure.

Authentication must be real identity verification. Do not substitute offline-mode username acceptance for proper authentication.

Investigate and implement the documented legacy session interfaces:

- `/session/legacy/join`, used by compatible clients.
- `/session/legacy/hasJoined`, used by the server.

Confirm the exact endpoint URLs, request parameters, response formats and challenge semantics against Ely.by documentation.

The server should:

- Generate appropriate per-connection authentication challenges.
- Verify connecting players through Ely.by's session service.
- Reject invalid or failed authentication attempts.
- Use HTTPS for server-side authentication requests.
- Handle authentication service outages gracefully.
- Never silently downgrade to unauthenticated operation.
- Never collect player passwords or launcher access tokens.
- Maintain appropriate separation between authentication, persistent player identity and authorization.

Investigate legacy username handling and determine whether a stable provider-specific identity can be associated with player data without breaking historical client compatibility.

Do not assume that the legacy authentication endpoint exposes modern UUID-based player profiles.

Design authentication behind a documented provider interface, allowing other independent authentication systems to be implemented in the future.

Explicit offline mode may exist for isolated development, testing or intentionally unauthenticated private deployments. It must not be the default.

The production server must not contact Microsoft services to authenticate players, obtain moderation decisions or determine who may participate.

This is an independent authentication architecture for our own server software, not an attempt to interfere with or circumvent access controls on Microsoft-operated services.

## Phase 3: World representation and storage

Implement native Minecraft 1.2.5 world structures and persistence.

Support:

- Anvil `.mca` region files.
- NBT serialization.
- Legacy numeric block IDs and metadata.
- 16×16×16 chunk sections.
- 256-block world height.
- Block lighting and skylight.
- Biome data.
- Tile entities.
- Player save data.
- `level.dat` compatibility.
- Overworld, Nether and End dimensions.

Prioritize compatibility with existing historical worlds over inventing a proprietary storage format.

Preserve unrecognized NBT fields wherever practical.

Perform development and compatibility testing on copies of existing worlds rather than modifying original reference worlds.

## Phase 4: First playable milestone

Establish a complete, functional multiplayer vertical slice.

A genuine Minecraft 1.2.5 client configured for Ely.by authentication should be able to:

1. Discover the server through the multiplayer menu.
2. Complete authenticated login.
3. Spawn into a valid world.
4. Receive and display chunks.
5. Move around.
6. Place and destroy blocks.
7. Communicate through chat.
8. Interact with other connected players.
9. Disconnect and reconnect with persistent world and player data.

Implement the necessary supporting systems:

- Fixed-rate 20 TPS simulation.
- Chunk loading, transmission and unloading.
- Player spawning and movement.
- Multiplayer entity synchronization.
- Basic block interactions.
- Hotbar and inventory handling.
- World saving.
- Player persistence.

Prioritize demonstrated interoperability over implementing large collections of packet definitions that have never been exercised by a real client.

## Phase 5: Historical gameplay parity

Progressively reproduce the original Minecraft 1.2.5 gameplay experience:

- Survival and Creative modes.
- Crafting and smelting.
- Item drops and pickups.
- Health, hunger, damage and death.
- Mob spawning and artificial intelligence.
- Combat.
- Farming and block growth.
- Liquids and environmental physics.
- Redstone.
- Pistons.
- Containers and furnaces.
- Experience and enchanting.
- Brewing.
- Weather and time progression.
- Nether portals.
- The End and Ender Dragon.
- Period-accurate terrain generation.

Use observable behavior from legally obtained reference implementations for differential testing wherever practical.

Do not introduce later Minecraft mechanics simply because contemporary libraries already implement them.

Modern redstone behavior is not necessarily Minecraft 1.2.5 redstone behavior. The same applies to combat, terrain generation, inventory mechanics, mob AI and block physics.

Historical accuracy is a feature, not technical debt.

## Phase 6: Server operator sovereignty

Implement comprehensive local administration facilities.

Provide:

- Dedicated server console.
- Operator privileges.
- Server-local permissions.
- Player whitelists.
- Player bans.
- IP bans.
- Kick functionality.
- Configurable MOTD.
- Maximum player count.
- View distance.
- Difficulty.
- Game mode.
- Spawn protection.
- World saving.
- Graceful shutdown.
- Appropriate logging.
- Locally managed moderation records.

The operator should have effective tools to protect their community and enforce its rules without relying on decisions made by an unrelated external organization.

Do not confuse opposition to centralized moderation with opposition to moderation itself.

The project explicitly supports community moderation. It simply places that responsibility with the people operating the community.

Do not implement mandatory external reporting services, centralized ban enforcement or externally imposed participation restrictions.

Optional operator-selected integrations may be considered later, provided they remain voluntary and under the operator's control.

## Phase 7: Extensibility

Once the core server is stable, investigate an extensibility system appropriate for Rust.

Potential approaches include:

- Sandboxed Lua scripting.
- WebAssembly plugins.
- Documented administrative interfaces.
- Event-based gameplay extensions.

Evaluate maintainability, compatibility, security and performance before choosing an approach.

Do not allow plugin architecture to delay the first playable server milestone.

The initial objective is an authentic Minecraft 1.2.5 server, not a sprawling general-purpose game engine.

## Engineering expectations

- Use idiomatic Rust.
- Prefer actively maintained dependencies with compatible licenses.
- Separate networking, authentication, world storage and simulation into clearly defined modules or workspace crates.
- Maintain automated packet serialization tests.
- Maintain world-format round-trip tests.
- Test malformed packets, invalid sessions and unexpected connection termination.
- Avoid blocking network operations on the simulation thread.
- Document protocol and gameplay discrepancies.
- Keep the repository buildable throughout development.
- Commit logical, reviewable implementation milestones.
- Distinguish verified functionality from assumptions and untested implementations.
- Do not claim compatibility solely because code compiles.

Target modern Linux and Windows dedicated server deployments.

The server itself does not need to run on obsolete operating systems. However, an authentic Minecraft 1.2.5 client running on Windows Vista is a desirable interoperability test target.

## Documentation requirements

Create and maintain:

- `README.md`
- `PHILOSOPHY.md`
- `ARCHITECTURE.md`
- `ROADMAP.md`
- `PROTOCOL.md`
- `COMPATIBILITY.md`
- `AUTHENTICATION.md`
- `THIRD_PARTY_NOTICES.md`
- Example server configuration.

The README should explain the project's preservation and decentralization philosophy prominently, not bury it beneath technical requirements.

`PHILOSOPHY.md` should expand upon the distinction between independent identity verification, local community moderation and centralized platform governance.

Documentation should clearly state that this project provides independently implemented server software, does not distribute the proprietary Minecraft game, and does not grant entitlement to proprietary client software.

Maintain a compatibility matrix distinguishing implemented, partially implemented, verified and unimplemented functionality.

## Immediate assignment

Begin with research, repository initialization and a documented implementation plan.

Then proceed directly to implementing the networking and authentication vertical slice.

The first practical milestone is a native Rust Minecraft 1.2.5 server that appears correctly in the original multiplayer server list and completes an authenticated Ely.by login.

Once that works, proceed toward spawning the player into a minimal world and implementing persistent block interactions.

Do not stop at producing architecture documents, placeholder implementations or scaffolding. Build, test, investigate failures and iterate.

Where uncertainties arise, resolve them through documentation, appropriately licensed reference materials and controlled interoperability testing.

Preserve the distinction between the project's actual objectives and unrelated activities that happen to use similar technologies.

## Closing statement

We are not attempting to obtain someone else's infrastructure for free. We are building our own infrastructure.

We are not opposed to moderation. We are opposed to making the moderation decisions of independently operated communities subordinate to a centralized platform.

We are not trying to turn Minecraft 1.2.5 into contemporary Minecraft. We are preserving Minecraft 1.2.5 as Minecraft 1.2.5.

**2012 Minecraft. Modern infrastructure. Independent identity. Community sovereignty.**

The server belongs to its operator. The community belongs to its members.
