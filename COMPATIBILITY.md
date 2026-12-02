# Compatibility evidence

“Live” means a configured 1.2.5 client and the public Ely.by service participated. “Peer test” means the Rust implementation exchanged packets on TCP with a scripted client. “Partial” identifies a working subset of a larger feature.

| Behavior | Implementation | Verification |
| --- | --- | --- |
| Server discovery | Implemented | Windows PowerShell sent FE to both Windows localhost and the WSL guest IPv4 address and received FF, the configured MOTD and 0/20. Compared with vanilla 1.2.5. |
| Authenticated login | Implemented | Live Windows client reached “Login complete” and subsequently entered the play area. The server logged successful Ely.by verification. An unjoined test challenge returned HTTP 200 and NO. |
| Server key encoding | Implemented, corrected during live testing | The first play build intermittently produced an invalid-key error. An online vanilla server returned signed, unpadded hexadecimal challenges in 24 sampled handshakes. The regression test covers both signed limits and short values. |
| Parser and session failure handling | Implemented for supported packets | Peer tests cover handshake fragmentation, coalesced login, version mismatch, truncated input, login deadline, partial chat across keepalive, missing echo and invalid UTF-16. HTTP contract tests include success, denial, redirect, malformed body and service error. |
| Overworld spawn and movement | Partial | A live player entered Creative and built on the platform. The peer decodes the section masks, inflated arrays, feet/stance order and hotbar. That live run used the original single-column build. The network suite now exercises streamed terrain. |
| Creative building and chat | Partial | Two peers observe placing, breaking and replacing glass and receive chat. The starter hotbar is editable. Block IDs and metadata persist. Directional placement, special item actions, full lighting, containers, crafting and redstone still need gameplay implementations. |
| Player visibility and tick loop | Partial | Joining players receive named entities. Movement and time use a shared 20 Hz clock. A two-peer test consumes presence packets. Two genuine client views, collision, combat and AI remain unverified. |
| Saving and reconnect | Partial | Restart test reloads the glass block, position and Creative slot. Region round-trip checks a neighboring chunk, unknown NBT, glass, colored wool and edits at Y=255. Provider-scoped player records currently store pose and inventory in a separate gzip NBT directory. |
| Existing 1.2.5 worlds | Partial | Opened a copy of a vanilla flat world after pointing the copy’s spawn at a generated column. Its saved spawn pointed to a missing column, which the subsequent flat generator can now supply. In the reverse direction, vanilla loaded a copy of the Rust world and served all 4,096 matching block IDs from its edited bottom section. |
| Local administration | Partial | Configured MOTD, capacity, player/IP bans and whitelist, duplicate-name checks and Ctrl+C shutdown are implemented. Runtime operator commands, roles, kick and reload remain open. |
| Survival, dimensions and full terrain | Unimplemented | Overworld Creative construction only. The server currently has no Nether/End simulation, weather, redstone network, mobs or historical default terrain generator. |
| Plugins | Unimplemented | Deferred to Phase 7. |
| Dedicated server platforms | Verified subset | Linux x86-64 under WSL2 and native Windows x86-64 ran the initial nine automated tests. Linux and Windows release builds succeeded. The Vista client target remains open. |

## Reproduce the checks

Run `cargo test --locked` on the target platform. The socket peers use temporary worlds and a test-only verifier. The production configuration always uses Ely.by. For the live check, launch the server per the README, refresh the multiplayer menu, connect with the Ely.by-configured client, select a block in Creative, build, disconnect, restart and rejoin. Use two independently signed-in clients for visual player synchronization checks.

The official 1.2.5 reference server matched SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`. The loopback reference returned `Reference§0§20` to FE. In an isolated offline fixture it returned a dash for the challenge and then 01 login, 06 spawn, CA abilities and 04 time. Online reference probes stopped after receiving the challenge. All world checks used temporary copies. [Official version metadata](https://piston-meta.mojang.com/v1/packages/5158765caf1ca14958cb6c45d52c8e09ed9b046c/1.2.5.json)

### Door and lighting regressions

Two network players place a wooden door, click each half, watch both metadata updates and break the upper half. A third arrives while the door is open. After a clean restart the returning players inspect both blocks and their light arrays. The loopback vanilla 1.2.5 reference returned block 64 with lower metadata 1 and upper metadata 8 at yaw zero. Using the upper half changed lower metadata to 5. The updated server matches those observations. The reference also confirmed the array order in 33 against the copied house NBT.

Chunk snapshots now include rebuilt skylight, propagated light under roofs and light from emitters. A peer joining after a torch was placed reads 14 at the torch and 13 above it. A separate player observes removal. Earlier house saves are relit when opened. A door that existed only in a client's predicted world must be placed again. Genuine client rendering of the fix and full parity of light transmission for special blocks remain open.

### Streaming and construction checkpoint

The TCP gameplay scenario with seed 12529 assigns two builders to a house spanning two chunk columns. They select Creative materials, build walls, windows, a roof, a light and a door, walk and fly across boundaries, and revisit the house after an out-of-view update. A restart and a third player independently verify the saved block IDs, metadata and light. Scripted clients cover these behaviors. Visual testing on the genuine client is pending.

The server generates the four-layer historical flat terrain profile and reads existing Anvil columns. Unedited flat terrain can be regenerated after cache eviction. Edits are flushed to their region. The server loads and unloads a square view per client and limits its resident column cache to 256. Cross-column light propagation is tracked separately from streaming.

The lighting solver now includes neighboring columns. Two network peers see glowstone at X=15 illuminate X=16, reload the same light after restart, and see it disappear when the emitter is removed. This checks boundary propagation for emitted light. Exact opacity and emission of every period block have not been compared against vanilla.

### Paired blocks and direct power

Two independent peers verify a lever controlling an iron door across a region boundary. The lever's mounted and powered bits and the door's open bit survive a restart. A second scenario places a bed with its head and foot in different region files and breaks the head after restart. The region writer stages related updates together and can finish an interrupted installation at next startup. A storage test reopens a half-installed two-region transaction.

Run `python3 tests/reference_gameplay.py /path/to/server.jar` with a locally supplied original 1.2.5 jar. This starts a disposable loopback server and a synthetic Creative player. It checks wooden door placement, upper-half use, paired removal, iron doors opened and closed by an adjacent floor lever, and bed placement/removal. Vanilla returned both observed floor-lever orientations 5 and 6 in separate runs. Sleeping, redstone wire networks and timed buttons are separate gameplay features.

A network player places a standing sign and sends its four text lines through 82. A second client sees the update, cannot overwrite a sign it did not place, and reloads the text from the NBT tile entity after restart. Standing sign orientation and wall mounting still need genuine-client inspection.

The inventory peer test picks up a birch log, crafts four matching planks in the player grid, places one plank with a right-click, submits a stale slot prediction, acknowledges its rejection and completes the transfer. An independent peer receives the held-item equipment update. Restart restores the resulting stack. The implemented 2×2 recipes cover planks, sticks, torches, a crafting table and several compressed materials. Shift movement and armor slot restrictions are implemented with partial coverage. Recipe parity, armor equipment rendering and full window behavior remain open.

A two-player double-chest test deposits a diamond in the second half, observes the change from both windows, restarts, and races two predicted pickups. Exactly one cursor receives the diamond. Shared container and player records commit together through the recoverable storage transaction. Single and double chests store slots in native Anvil tile entities. Container destruction and item drops are tracked separately.

Two network players supply sand and coal separately, see the furnace ignite and its progress advance, stop the server mid-smelt, and return to a lit furnace. They see one glass output, then one player collects it and the other sees the empty slot. The original 1.2.5 server confirmed window type 2, the three slots, title `container.furnace`, block 61 changing to 62 with facing metadata 2, coal's 1600-tick fuel property and the glass result. The network test additionally checks light 12 beside the restarted furnace. Other recipes and fuels have partial implementation. Simulation advances loaded furnaces in ten-tick batches. Breaking a container with contents still lacks dropped items.

A two-player test exercises local operator authorization through ordinary chat packets. A guest cannot change time, stop the process or kick the operator. A configured operator lists both players, sets night, broadcasts an announcement, kicks the guest with a reason and shuts down cleanly. The guest reconnects after restart with the saved inventory and the resumed world time. Static bans and whitelist settings are separate from operator status.

The original server opened an adjacent iron door when a wall-mounted stone button changed metadata from 4 to 12, then closed it about one second later. A stone plate changed from 0 to 1 under a player and back to 0 after stepping off. KousakaMC's three-player network test also stops the server during a button pulse, then uses two independent players on one plate. A third observer sees the door held open after the first player leaves. The loaded plate releases after the last player leaves. Wooden plates detect players. Detection of loose items and mobs remains open.

The extended house sequence now furnishes the house with a furnace and chest. Two builders supply sand and coal, restart while the furnace is lit, collect the glass, hand it to the other builder through the chest, fit it into the building, restart again and inspect the finished structure with a third identity. Set `KOUSAKA_QA_SEED` to reproduce the builder assignments. Set `KOUSAKA_QA_TRACE=1` and use `-- --nocapture` to record packet IDs alongside the players, actions, coordinates and predicted stacks.

Three network players observe a dropped diamond, stop the server, find its native Item entity after restart and see it collected by a different player. They put the same diamond in a chest, demolish the chest and recover its contents. A second restart verifies its final owner. Item removal and inventory insertion share a disk transaction. Dropped items carry a pickup delay and age out after 6000 loaded simulation ticks. The reference also produced a diamond through 0E status 4 and packet 15. Its throw had nonzero velocity. Throw trajectories, falling, item merging and environmental damage remain open in this build.
