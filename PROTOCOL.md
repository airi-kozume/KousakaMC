# Protocol 29 field notes

All packet IDs occupy one byte. Integers and IEEE floating-point values are big-endian. A string begins with a signed 16-bit count of UTF-16 code units. Read fields to their declared limits across TCP reads. An unknown packet has no generic length field that permits skipping it safely.

| Packet | Layout after ID |
| --- | --- |
| FE list ping | Empty. Reply FF with one string containing MOTD, online count and player limit separated by U+00A7. |
| 02 handshake | One string, typically `name;host:port`. Server replies with 02 and a server-ID string. |
| 01 login, either direction | i32 protocol version or assigned entity ID, username string, level type string, i32 game mode, i32 dimension, three bytes for difficulty, height and capacity. The reference sent empty username, `flat`, and height byte zero. |
| 00 keepalive | i32 identifier, echoed by the client |
| 0D position/look | Four doubles, two floats, one boolean. Server sends X, stance, feet Y, Z. Client sends X, feet Y, stance, Z. |
| 32 column allocation | i32 chunk X and Z, boolean load |
| 33 map chunk | i32 chunk X and Z, whole-column flag, two u16 section masks, i32 compressed length, unused i32, zlib bytes. Arrays are grouped by kind across sections from low to high, followed by biomes for a whole column. |
| 35 block change | i32 X, byte Y, i32 Z, byte ID, byte metadata |
| FF disconnect | Reason string |

Entity metadata uses a packed field type and index with a 0x7F terminator. Inventory clicks carry a window, slot, button, transaction number, shift flag and a version-specific item slot. Implement and verify each item’s conditional NBT layout before accepting inventory transactions.

The May–August 2012 changes to login, handshake, column allocation and chunk data make later packet tables unsuitable as drop-in specifications. [Historical change log](https://c4k3.github.io/wiki.vg/Protocol_History.html) · [Version table](https://c4k3.github.io/wiki.vg/Protocol_version_numbers.html) · [ViaLegacy 1.2.4/5 interoperability research](https://github.com/ViaVersion/ViaLegacy/tree/61e8e58e09bce745be4d713374190a8c8c9546ae/src/main/java/net/raphimc/vialegacy/protocol/release/r1_2_4_5tor1_3_1_2)

## Live findings

The online reference handshake returns a Java signed 64-bit integer rendered in lowercase base 16. Negative values carry a leading minus and magnitudes have no zero padding. Rendering the same random bits as an unsigned 16-digit number caused intermittent client rejection. Generate random bytes independently for every connection and format the signed value.

In play, the server sends 06 spawn, CA Creative abilities, 32 allocation, 33 chunk, 0D position and 67 slot updates. The client selects a hotbar index with 10 and sets Creative inventory slots with 6B. Placement uses 0F and a face. Digging uses 0E. The authoritative stack in the selected slot determines the placed block and metadata. Item stacks carry a signed short ID, byte count and short damage. Empty slots end at ID −1. A period-specific set of damageable items also carries a length-prefixed compressed tag.

The server issues numbered keepalives and requires the matching echo. Chat, block updates and entity events may arrive while an inbound packet is incomplete. Keep its partial read alive until completion or timeout. A slow peer that falls behind the bounded broadcast queue disconnects and can reload the current world by rejoining.

## Serverbound packet coverage

The protocol-29 serverbound ID list and field boundaries were checked against ViaLegacy’s version-specific packet splitter. Unknown IDs close the stream. The following table distinguishes frame consumption from implemented gameplay.

| IDs (hex) | Current play behavior |
| --- | --- |
| 00, 01, 02, 03, FE, FF | Keepalive, login, handshake, chat, ping and disconnect have handlers in their corresponding connection phases. |
| 07, 09 | Entity-use carries a sender, target and action. A respawn request from a living Creative player receives a position correction. Survival attacks are resolved against nearby players and dead players can respawn. |
| 0A–0D | Ground, position and look variants are consumed. Position and orientation update the session. Historical physics and vehicles remain open. |
| 0E–10 | Creative digging, Survival mining, dropping, food use, face interactions and hotbar selection. Some items have dedicated placement rules. |
| 12, 13 | Swing and entity-action fields are consumed. |
| 65, 66, 6A–6C | Container close, click, acknowledgment, Creative set-slot and window-button layouts. Creative slot updates work. Ordinary clicks and acknowledgments handle the player grid, table, chest and furnace. |
| 82 | Decode signed world coordinates and four bounded UTF-16 strings. Only the session that placed a sign can commit its pending edit. Standing and wall signs use native NBT tile entities. |
| CA, FA | Consume the four ability booleans and bounded custom payloads. Server-side game mode governs permissions. |

Serverbound decoding coverage does not imply all clientbound packets or behaviors are implemented. Current clientbound traffic includes 00, 01, 02, 03, 04, 05, 06, 08, 09, 0D, 14–16, 18, 1D, 22, 26, 32, 33, 35, 64–6A, 82, CA and FF. Remaining families include additional entity types, vehicles, block events, explosions, effects, statistics and other inventory and administration packets. [Reference splitter](https://github.com/ViaVersion/ViaLegacy/blob/61e8e58e09bce745be4d713374190a8c8c9546ae/src/main/java/net/raphimc/vialegacy/protocol/release/r1_2_4_5tor1_3_1_2/packet/ServerboundPackets1_2_4.java)

Window transactions now handle left/right and shift clicks on supported slots. An accepted prediction receives 6A, authoritative 68 contents, and a cursor slot update. A failed prediction waits for the client acknowledgment. Chests use 64 open, 65 close, 68 contents and 67 cursor updates. Visible players receive held-item ID and damage through 05 equipment updates.

Furnaces open a type 2 window with three container slots. Packet 69 carries a window ID followed by two signed shorts. Properties 0, 1 and 2 carry cooking progress, remaining burn time and total fuel duration.

Dig status 4 drops one held item. A Creative set-slot with slot −1 can create a loose stack. Peers see pickup spawns in 15, collection in 16 and removal in 1D. Spawn coordinates use 32 fixed-point units per block. The final three signed bytes carry approximate velocity in units of 1/128 block per tick. Moving items receive position updates through 22.

Login carries the actual world game mode. Survival uses mode 0, four false ability booleans in CA and the initial short health, short food and float saturation fields in 08. Dig status 0 starts a timed harvest, 1 cancels and 2 finishes. Creative retains its instant-dig path. A successful Survival placement updates the held slot.

Crafting tables advertise type 1, the title Crafting and nine slots in 64. The inventory snapshot includes the output at index 0, nine personal input slots, the main bag and the hotbar. The reference accepted the predicted wooden pickaxe result in a 66 click.

The server handles attacks in 07, emits 08 for health/food/saturation, and exchanges 09 for a dead Survival player's respawn. Nearby clients receive entity status 26 for hurt and death. Food use begins with 0F face 255 and may be cancelled with 0E status 5. Eating completion is reported through status 9 on the eating player.

Packet 18 spawns a pig with entity ID, type 90, three fixed-point coordinates, body yaw, pitch, head yaw and terminated metadata. The black-box reference returned entries 0 (flags byte), 1 (air short 300), 8 (effect color int), 12 (age int) and 16 (saddle byte). Moving pigs use 22, hurt and death use 26, and departing entities use 1D.
