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
