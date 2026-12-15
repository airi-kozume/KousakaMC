# Protocol 29 field notes

All packet IDs occupy one byte. Integers and IEEE floating-point values are big-endian. A string begins with a signed 16-bit count of UTF-16 code units. Read fields to their declared limits across TCP reads. An unknown packet has no generic length field that permits skipping it safely.

| Packet | Layout after ID |
| --- | --- |
| FE list ping | Empty. Reply FF with one string containing MOTD, online count and player limit separated by U+00A7. |
| 02 handshake | One string, typically `name;host:port`. Server replies with 02 and a server-ID string. |
| 01 login, either direction | i32 protocol version or assigned entity ID, username string, level type string, i32 game mode, i32 dimension, three bytes for difficulty, height and capacity. The reference flat login sent an empty username, `flat`, and height byte zero. Kousaka’s generated Overworld sends `default` as the level type. |
| 00 keepalive | i32 identifier, echoed by the client |
| 0D position/look | Four doubles, two floats, one boolean. Server sends X, stance, feet Y, Z. Client sends X, feet Y, stance, Z. |
| 0F block placement and item use | i32 X, byte Y, i32 Z, byte face and held slot. A Survival bucket acts on face 255 at X −1, Y 255, Z −1, using the player’s look. The reference returned changed hotbar contents with 67. |
| 32 column allocation | i32 chunk X and Z, boolean load |
| 33 map chunk | i32 chunk X and Z, whole-column flag, two u16 section masks, i32 compressed length, unused i32, zlib bytes. Arrays are grouped by kind across sections from low to high, followed by biomes for a whole column. The original server also sent partial-section replacements for large tree growth; these omit the biome tail and leave unlisted sections intact. |
| 47 thunderbolt | i32 entity ID, byte 1, then X, Y and Z as three signed i32 coordinates in units of 1/32 block. The original sent the same entity ID and position to two Overworld observers, including outside streamed columns. |
| 35 block change | i32 X, byte Y, i32 Z, byte ID, byte metadata |
| 84 update tile entity | i32 X, i16 Y, i32 Z, byte action and three i32 parameters. Native skeleton and generated zombie spawners from the original server used action 1, mob type 51 or 54 and two zeroes. Successful spawns produced effect 2004 in packet 3D. |
| FF disconnect | Reason string |

Entity metadata uses a packed field type and index with a 0x7F terminator. Inventory clicks carry a window, slot, button, transaction number, shift flag and a version-specific item slot. Implement and verify each item’s conditional NBT layout before accepting inventory transactions.

The May–August 2012 changes to login, handshake, column allocation and chunk data make later packet tables unsuitable as drop-in specifications. [Historical change log](https://c4k3.github.io/wiki.vg/Protocol_History.html) · [Version table](https://c4k3.github.io/wiki.vg/Protocol_version_numbers.html) · [ViaLegacy 1.2.4/5 interoperability research](https://github.com/ViaVersion/ViaLegacy/tree/61e8e58e09bce745be4d713374190a8c8c9546ae/src/main/java/net/raphimc/vialegacy/protocol/release/r1_2_4_5tor1_3_1_2)

## Live findings

The online reference handshake returns a Java signed 64-bit integer rendered in lowercase base 16. Negative values carry a leading minus and magnitudes have no zero padding. Rendering the same random bits as an unsigned 16-digit number caused intermittent client rejection. Generate random bytes independently for every connection and format the signed value.

In play, the server sends 06 spawn, CA Creative abilities, 32 allocation, 33 chunk, 0D position and 67 slot updates. The client selects a hotbar index with 10 and sets Creative inventory slots with 6B. Placement uses 0F and a face. Digging uses 0E. Its last byte identifies the clicked face, including when that face carries a flame. Player metadata 28, byte field 0 bit 0, communicates a burning player to the acting client and observers. The authoritative stack in the selected slot determines the placed block and metadata. Item stacks carry a signed short ID, byte count and short damage. Empty slots end at ID −1. A period-specific set of damageable items also carries a length-prefixed compressed tag.

The server issues numbered keepalives and requires the matching echo. Chat, block updates and entity events may arrive while an inbound packet is incomplete. Keep its partial read alive until completion or timeout. A slow peer that falls behind the bounded broadcast queue disconnects and can reload the current world by rejoining.

## Serverbound packet coverage

The protocol-29 serverbound ID list and field boundaries were checked against ViaLegacy’s version-specific packet splitter. Unknown IDs close the stream. The following table distinguishes frame consumption from implemented gameplay.

| IDs (hex) | Current play behavior |
| --- | --- |
| 00, 01, 02, 03, FE, FF | Keepalive, login, handshake, chat, ping and disconnect have handlers in their corresponding connection phases. |
| 07, 09 | Entity-use carries a sender, target and action. A respawn request from a living Creative player receives a position correction. Survival attacks are resolved against nearby players and dead players can respawn. |
| 0A–0D | Ground, position and look variants are consumed. Position and orientation update the session. A seated player can turn and send vehicle input with −999 for both Y and stance. The cart supplies the passenger position. |
| 0E–10 | Creative digging, Survival mining, dropping, food use, face interactions and hotbar selection. Some items have dedicated placement rules. |
| 12, 13 | Animation 1 broadcasts the sender’s arm swing to nearby observers. Repeated requests coalesce over a seven-tick interval modified by Haste and Mining Fatigue. Other inbound animations are ignored. Entity actions 1 and 2 begin and end sneaking. Entity action 3 leaves a bed. Entity actions 4 and 5 start and stop sprinting. |
| 65, 66, 6A–6C | Container close, click, acknowledgment, Creative set-slot and window-button layouts. Creative slot updates work. Ordinary clicks and acknowledgments handle the player grid, table, chest and furnace. |
| 82 | Decode signed world coordinates and four bounded UTF-16 strings. Only the session that placed a sign can commit its pending edit. Standing and wall signs use native NBT tile entities. |
| CA | Four booleans in order of invulnerability, flying, flight permission and Creative mode. A Creative player can toggle flying. The server derives the other three fields from game mode. |
| FA | Consume bounded custom payloads. |

Run `python3 tests/reference_gameplay.py "$JAR" --flight-state creative`
and repeat with `survival`. On the original server two fresh Creative players
received CA bytes `01 00 01 01`. When the first player switched flight on,
the observer received no abilities update. The first player's next login
returned `01 01 01 01`. After switching flight off and rejoining, the same
player received the original four bytes again. Survival remained all zero
through both reconnects. The `personal_flight` TCP regression also exercises
a full Rust restart and a game mode change. KousakaMC stores the player's
last flying bit in its own player record. Older records default to off.
These observations cover abilities and persistence only. No movement
validation, fall damage or speed rule is inferred from CA.

The paired `--sneaking` original trial sends 13 actions 1, 1, 4, 2, 1, 5 and 2.
The sender and observer received metadata byte zero values 2, 10, 8, 10, 2 and 0.
The repeated start caused no duplicate. In two runs a third player joining
while the first crouched received only the final zero. Kousaka sends the
current nonzero flags at spawn as well as subsequent transitions. The Rust
`sneaking_survives` test verifies both transitions and that extra snapshot.
These observations concern metadata. Movement speed and ledge handling were
not examined.

Serverbound decoding coverage does not imply all clientbound packets or behaviors are implemented. Current clientbound traffic includes 00, 01, 02, 03, 04, 05, 06, 08, 09, 0D, 11, 12, 14–18, 1C, 1D, 1F–23, 26–2B, 32, 33, 35, 36, 3C, 3D, 64–6A, 82, 84, CA and FF. Remaining families include additional entity types, vehicles, other block events, effects, statistics and other inventory and administration packets. [Reference splitter](https://github.com/ViaVersion/ViaLegacy/blob/61e8e58e09bce745be4d713374190a8c8c9546ae/src/main/java/net/raphimc/vialegacy/protocol/release/r1_2_4_5tor1_3_1_2/packet/ServerboundPackets1_2_4.java)

Window transactions now handle left/right and shift clicks on supported slots. An accepted prediction receives 6A, authoritative 68 contents, and a cursor slot update. A failed prediction waits for the client acknowledgment. Chests use 64 open, 65 close, 68 contents and 67 cursor updates. Visible players receive held-item ID and damage through 05 equipment updates.

Furnaces open a type 2 window with three container slots. Packet 69 carries a window ID followed by two signed shorts. Properties 0, 1 and 2 carry cooking progress, remaining burn time and total fuel duration.

Dig status 4 drops one held item. A Creative set-slot with slot −1 can create a loose stack. Peers see pickup spawns in 15, collection in 16 and removal in 1D. Spawn coordinates use 32 fixed-point units per block. The final three signed bytes carry approximate velocity in units of 1/128 block per tick. Moving items receive position updates through 22.

Login carries the actual world game mode. Survival uses mode 0, four false ability booleans in CA and the initial short health, short food and float saturation fields in 08. Dig status 0 starts a timed harvest, 1 cancels and 2 finishes. Creative retains its instant-dig path. A successful Survival placement updates the held slot.

Crafting tables advertise type 1, the title Crafting and nine slots in 64. The inventory snapshot includes the output at index 0, nine personal input slots, the main bag and the hotbar. The reference accepted the predicted wooden pickaxe result in a 66 click.

The server handles attacks in 07, emits 08 for health/food/saturation, and exchanges 09 for a dead Survival player's respawn. Nearby clients receive entity status 26 for hurt and death. Food use begins with 0F face 255 and may be cancelled with 0E status 5. Eating completion is reported through status 9 on the eating player.

On a same-dimension respawn the genuine 1.2.5 client retains terrain it already knows. Supply a missing landing column while the death screen is still up. Both the [original near and distant deaths](tests/login-respawn-order.md) and the Rust Survival tests show two CA resets followed by consecutive 09 and 0D. Neither repeats 06. The original unloaded terrain and sent the destination column after the camera correction. Kousaka keeps the landing terrain available to avoid camera shaking. The client acknowledges 0D with its new feet, stance and look in serverbound 0D. Kousaka ignores movement left in flight until it receives that position, then resumes normal movement. Stream the rest of the view around the new position.

An underwater player and tracking peers receive the remaining air as signed-short metadata index 1 in packet 28. The normal surface value is 300 ticks. The Survival TCP replay tracks air exhaustion, the diver’s 08 health update, the observer’s hurt status and air restoration after surfacing. A newly tracking peer receives the current air value.

Packet 18 spawns a pig with entity ID, type 90, three fixed-point coordinates, body yaw, pitch, head yaw and terminated metadata. The black-box reference returned entries 0 (flags byte), 1 (air short 300), 8 (effect color int), 12 (age int) and 16 (saddle byte). Walking pigs use 1F or 21. Larger corrections use 22, hurt and death use 26, and departing entities use 1D.

The original server sends eye height as Java's float `1.62F` promoted to a double. At saved feet Y=4 the 0D stance is 5.620000004768372. Using the double literal 1.62 puts the genuine client's reconstructed feet below the floor. A fresh reference flat-world player began at feet 5.620000004768372 before settling onto Y=4.

A successful bed use sends 11 with the player's i32 entity ID, a zero byte, and the bed head as i32 X, byte Y and i32 Z. Wake animation 12 carries the same ID and byte 3. The occupied bit is 4 on the head. A daytime attempt returns the chat message “You can only sleep at night”.

Item 383 uses its damage value to choose among 21 egg species. All use mob spawn 18 with species-specific metadata. A fresh creeper has byte −1 at index 16 and byte 0 at index 17. Lightning charges the creeper and changes index 17 to byte 1. In original-server trials packet 3C reported explosion strength 3 for an ordinary creeper and 6 for a charged creeper. The reference replay prints each species' metadata field types.

Packet 1C carries an i32 entity ID followed by three signed big-endian i16 velocities in units of 1/8000 block per tick. The reference delivered hurt status 2 and a velocity impulse to the clients tracking a struck mob. Subsequent movement packets showed its rise and landing. A zombie hitting a player also sent 1C to the victim.

## Observed mob combat packets

| Packet | Protocol 29 observations |
| --- | --- |
| 17 object spawn | i32 entity, byte kind, three i32 coordinates in 1/32 blocks, i32 owner. A positive owner is followed by three signed i16 motion components. The reference gave type 60 for the skeleton arrow, 63 for the ghast fireball and 64 for the blaze fireball. Both clients saw the shooter's entity ID. |
| 1C spider velocity | i32 entity and three signed i16 components in units of 1/8000 block per tick. Two reference clients received changing velocity before the relative position sample during ascent and descent. Vertical speed can already be negative at the highest sampled position. An airborne KousakaMC spider entering a viewer’s range also sends its current velocity immediately after 18. |
| 1F relative move, 21 relative move and look | An i32 entity ID precedes three signed byte deltas in units of 1/32 block. Packet 21 adds body yaw and pitch. Two original-server viewers received these packets about every 150 ms from a walking zombie. Each viewer accumulates deltas from its own last fixed-point position. |
| 20 entity look | i32 entity followed by body yaw and pitch, one byte each. A full turn is 256 angle units. This packet can change pitch while the entity stays in place. |
| 22 entity teleport | An i32 entity ID, three absolute fixed-point i32 coordinates and two angle bytes establish a new baseline. KousakaMC uses this when any displacement falls outside −128 through 127 fixed-point units. Living mobs also receive a [periodic position refresh](tests/mob-position-refresh.md) at the next tracking update after 400 ticks. |
| 23 entity head look | i32 entity followed by one absolute head yaw byte. Two reference clients received this separately as a target circled a spider, cave spider or zombie. A newly tracking client gets the current head angle in 18. |
| 28 entity metadata | i32 entity followed by indexed metadata and 7F. Byte 0 bit 0 signals fire. Creeper byte 16 changes from −1 to 1 while swelling. |
| 3C explosion | Three f64 coordinates, f32 strength, i32 count and three signed byte offsets per record. The next packet starts immediately after the offsets. A close creeper produced strength 3 and hundreds of records in the flat reference world. |
| 18 native golems | Type 97 for snow and 99 for iron. The constructed iron golem’s byte 16 was 1 in the reference. |

## End portal frames

On the original server, the placement directions sampled at yaw 0, 90, 180 and 270 degrees produced frame metadata 2, 3, 0 and 1 respectively. A block-targeted Eye of Ender use sets bit 4 of frame block 120. Two clients saw block 119 fill the three-by-three interior when the last frame was filled. The saved portal contains one native tile named `Airportal` per interior block. A silverfish cage announces species 60 in packet 84. [Reference and multiplayer evidence](COMPATIBILITY.md#strongholds-and-end-portal-frames)

## Thrown Eyes of Ender

Item 381 uses a face-255 air action. Original-server observers received object spawn 17 with type 72, data zero and no appended velocity shorts. Subsequent 1C velocity packets and movement updates carried the flight. Despawn used 1D. The observers saw effect 1002 at launch and either a loose eye item or shatter effect 2003 at the endpoint. The native saved entity name is `EyeOfEnderSignal`. [Flight measurements](COMPATIBILITY.md#following-eyes-of-ender)

## End travel and credits

Login 01 carries the saved dimension as an i32. Entering the End switches worlds on the existing connection with 09, dimension 1, difficulty 1, the current mode, height 256 and level type `default`. Kousaka loads the destination terrain and sends the position before accepting further gameplay there. A player using the End exit receives 46 with reason 4 and value 0. The client requests respawn using 09 when the credits are dismissed. After credits, the server clears active flight and sends CA twice before 09 for dimension 0. Neither leg repeats 06. [Original End traces](tests/end-transfer.md) include an extra pre-transfer correction on entry and another correction at Y=49. Kousaka keeps a single correction at Y=50 once the platform is loaded. A void death also accepts 09, after health reaches zero. [Reference and multiplayer checks](COMPATIBILITY.md#the-end)

A crystal uses object spawn 17 with type 51, its fixed-point position and object data zero. The original server sent the explosion at the crystal’s precise coordinates with strength 6 and destroyed the entity with 1D. [Pillar and crystal evidence](COMPATIBILITY.md#end-pillars-and-crystals)

The dragon uses mob type 63 and integer metadata field 16 for boss health. Reserve the next seven entity IDs for the client’s multipart dragon. In period-server sword trials child ID +1 took full damage, while hits on +2, +3, +4, +6 and +7 gave reduced damage from the sampled position. Two original peers saw the ten-second death ascent and the exit blocks at the dragon’s death coordinates. [Dragon observations](COMPATIBILITY.md#the-ender-dragon-and-exit-fountain)

## Experience

Spawn experience orb 1A carries an entity ID, three fixed-point i32 coordinates and a signed short value. Collect 16 identifies the orb and its collector. Experience 2B carries a float level fraction, a short level and a short total. Native player saves use full integer totals and levels. Original observers recorded values 617, 307, 73 and 3 in each 1,000-point dragon wave, followed at the end by four 2,477s, a 73, a 17 and two ones. [Gameplay and genuine HUD](COMPATIBILITY.md#experience-orbs-levels-and-the-dragon-reward)

## Bows and arrows

Using a held bow sends 0F with face 255. Releasing it sends digging packet 0E with status 5. Player metadata byte 0 sets bit 4 while drawing. Original observers saw object 17 type 60 with the shooter’s entity ID and a velocity vector when that ID was positive. A zero data field omits the appended velocity shorts. The flight uses fixed-point movement and velocity packets. An embedded collectible arrow uses pickup 16 and entity removal 1D. Native Arrow records include the short block coordinates, byte block ID and data, in-ground and pickup flags, a double damage value, position and motion. [Original and genuine gameplay](COMPATIBILITY.md#bows-and-player-fired-arrows)

## Obsidian portal frames

The original 1.2.5 server transmitted block 90 with metadata zero in both orientations. Its six portal cells disappeared when an observer removed a supporting obsidian edge. A Nether transition uses respawn packet 09 with signed dimension −1. Both Creative and Survival reference players spent about four seconds in the portal before the transition. A flat source retained the level type `flat` in the Nether. [Both directions in Creative and Survival](tests/player-transitions.md#nether-round-trips) omit 06 and CA during travel. Kousaka sends 09 on both legs, transmits the new terrain and waits for a matching movement acknowledgement. Reconnecting directly to the Nether uses signed dimension −1 in packet 01. [Frame observations](COMPATIBILITY.md#obsidian-portal-frames)

Nether forts use the same 84 spawner description as Overworld dungeons. The entity field is 61 for a blaze. Wart is block 115 with growth stages 0 through 3 and item 372 on harvest. [Fortress and crop observations](COMPATIBILITY.md#nether-fortresses-and-wart)

## Brewing stands

The original opens window type 5 with the title `container.brewing` and four slots. Slots 0–2 contain the bottles and slot 3 holds the ingredient. Property 0 counts down from 400. Block 117 metadata bits 0–2 identify occupied bottle slots. The native tile entity ID is `Cauldron`, with short `BrewTime` and an `Items` list. [Wire, save and graphical checks](COMPATIBILITY.md#brewing)

## Drinking and status effects

Air use 0F starts a drink and digging status 5 cancels it. Nearby peers see bit 4 of entity flags during use. The affected client gets 29 with entity ID, effect byte, amplifier byte and duration short in ticks. Removal 2A carries entity ID and effect byte. Integer entity metadata field 8 carries the mixed particle color to other observers. Cow and mooshroom milking uses 07 with action byte zero. Observers see the resulting held item in 05. [Gameplay and native save observations](COMPATIBILITY.md#drinking-milk-and-potion-effects)

A thrown potion uses 17 type 73. The object data is the bottle's damage value. A positive value is followed by three velocity shorts. At impact 3D carries event 2002, the impact coordinates and the potion damage, followed by removal of the bottle entity. A nearby player receives 29 for their own timed effects. Affected mobs and nearby players show the particle color in integer metadata field 8. After a native in-flight save and reload the original sent zero object data and zero impact data. [Throw, splash and reload comparisons](COMPATIBILITY.md#splash-potions)

## Enchanting tables

Open-window 64 identifies type 4, title `Enchanting` and header size 9. Window-items 68 contains 37 slots. The input is slot 0. Backpack slots start at 1 and hotbar slots at 28. Three 69 properties, indexed 0–2, report the current level costs to the person using the table. The client sends 6C, window ID byte and zero-based option byte. A successful selection changes the equipment tag and sends updated experience. The native tile ID is `EnchantTable` with its three integer coordinates. The equipment carries a gzip-compressed compound with an `ench` list of compounds containing short `id` and `lvl`. [Multiplayer and original server observations](COMPATIBILITY.md#enchanting-tables-and-bookshelves)

Digging 0E status 0 starts mining and status 2 requests completion. The original can receive both near the beginning of a swing and send block removal when the mining time elapses. A finish accepted for a distant or replaced target is rechecked against Kousaka's authoritative world before removal. Each unit of mined diamond, coal, redstone, lapis, book, clay or glowstone dust has its own 15 entity spawn and pickup ID. [Mining traces and timing comparisons](COMPATIBILITY.md#enchanted-mining-tools)

For an enchanted player arrow, object spawn 17 still carries type 60. A fresh Flame arrow sends 28 with metadata byte field 0 bit 0 set. A player who catches fire gets their own health and flag changes. Nearby observers receive the flag change for that player. A shooter and an independent target can observe the additional Punch impulse in 1C, in units of 1/8000 block per tick. In Anvil, an Arrow's double `damage`, short `Fire` and byte `player` preserve Power, remaining burn time and pickup eligibility. The original reloaded a lodged Kousaka arrow at the same fixed-point position with pickup disabled. [Reference and multiplayer trials](COMPATIBILITY.md#enchanted-bows)

A melee attack uses 07 with attacker ID, target ID and action byte 1. A successful Sharpness hit, or a target-specific damage bonus from Smite or Bane, produces 12 with the target entity ID and animation byte 7. Both original observers saw the animation against an applicable mob, and both duelists saw it on an affected player. The original sent no such animation for Smite against a cow. Knockback uses 1C, and Fire Aspect uses byte metadata field 0 bit 0. [Combat traces and screenshots](COMPATIBILITY.md#enchanted-melee-weapons)

Entity action 13 carries the player's entity ID and one action byte. Action 4 sets metadata 28 byte field 0 bit 0x08 and action 5 clears it. A successful sprinting melee hit also clears the bit. A descending critical uses animation 12 with the victim's entity ID and action 6. A sharp falling strike can produce actions 6 and 7 on the same target. [Original and multiplayer strike trials](COMPATIBILITY.md#original-server-sprint-and-falling-strike-measurements)

Equipment 05 carries entity ID, equipment slot short, item ID short and damage short. Slots 0 through 4 represent hand, boots, leggings, chestplate and helmet. Inventory window 0 stores armor in the reverse order in slots 5 through 8. A wearer sees inventory wear through 67. The original kept an existing observer's last equipment damage value during normal wear, sent item ID -1 on break, and sent the current wear to a player joining later. [Original durability and multiplayer trials](COMPATIBILITY.md#armor-and-worn-equipment)

A diver's remaining air is short field 1 in entity metadata 28. Respiration reduces the frequency of air changes. The diver and another original client both received the decreasing value. On resurfacing it returned to 300. Digging a submerged block still uses the normal 0E start and finish sequence. The effective tool, helmet, head immersion and the on-ground bit from movement affect completion time. [Calibrated range and diving trials](COMPATIBILITY.md#protective-enchantments-and-underwater-tools)

Redstone updates use ordinary block changes and chunk snapshots. A standing torch alternates between IDs 75 and 76 with metadata 5. An east wall-mounted torch keeps metadata 1. Repeater block IDs 93 and 94 carry facing in the lower two bits and the player-selected delay in the upper two bits. The original mapped yaw 0 to facing 2, pointing toward positive Z. Dust 55 carries strength in its four metadata bits. A neighboring observer saw lamp 124 appear with the repeater's rising edge and lamp 123 after its own four-tick delay. [Pulse and cross-server measurements](COMPATIBILITY.md#redstone-torches-repeaters-and-wire-steps)

Primed TNT appears as object 50 in 17 with owner 0 and a separate velocity packet 1C. At rest on a full block, the center settles 0.49 blocks above the floor. The original sent small relative position updates during flight and removed the entity at detonation. Explosion 3C carries strength 4 and a list of signed relative block coordinates, which was empty in the submerged trial. The period client receives the active entity without an explicit remaining-fuse field. [TNT measurements](COMPATIBILITY.md#primed-tnt)

The original sends block action 36 for piston movement. The twelve payload bytes carry signed X i32, Y i16, Z i32, action u8 and facing u8. Action 0 extends and action 1 retracts. A new observer sees the extended bit in the base's chunk metadata. Sticky head block 34 uses the facing plus bit 8. The moving wool's block change arrived about three game ticks after the extension action. Sending air at the old head during a sticky pull interrupted the animation in a genuine client. [Wire and graphical comparison](COMPATIBILITY.md#normal-and-sticky-pistons)

Dispensers open window 0x64 with type 3, text key `container.dispenser` and nine storage slots before the player's inventory. A shot sends effect 0x3D at the machine. Sound IDs are 1000 for ordinary ejection, 1001 for an empty click, 1002 for most ammunition and 1009 for a fire charge. Successful shots also send effect 2000. Its data is 1 for north, 3 for west, 5 for east and 7 for south. The original gave its dispensed arrow object type 60 and used its own entity ID as the positive data value. The splash bottle used type 73 and its potion damage as data. [Dispenser trials](COMPATIBILITY.md#dispensers)

When a piston pushes a stationary player, the original sends the block action to the rider. Observers receive relative movement (0x1F). A rider centered in front of the head moved 36 fixed-point units across the two extension steps without receiving a position/look correction (0x0D). [Observer packets and genuine-client comparison](COMPATIBILITY.md#piston-contact-with-entities)

A junction switch uses ordinary block metadata updates. On normal rails (66), 0 and 1 select the north–south and east–west straights. Values 2 through 5 ascend east, west, north and south. Curves 6 through 9 connect southeast, southwest, northwest and northeast. Powered and detector rails (27 and 28) use bit 3 for power and the low bits for straight or rising track. A late observer reads the chosen route directly in its Anvil section. [Measured routes and imported saves](COMPATIBILITY.md#rails-and-junctions)

## Minecart passengers

Placing item 328 on rail sends object spawn 17, kind 10, with a zero data field. Right-clicking the cart sends entity use 07, action 0. The ascending and descending passenger receives attachment 27 with two signed big-endian entity IDs. A second ID of −1 detaches. The original also sent a position correction on each transition. Observers received the rider flag (mask 0x04, metadata field 0) and the rider’s position. A hit produces integer fields 17–19 for rocking time, direction and accumulated damage. A detector broadcasts its powered bit through ordinary block changes and resumes its scheduled check from native TileTicks. [Station and shaft trials](COMPATIBILITY.md#minecarts-and-detector-rails)

## Furnace minecarts

Placing item 343 on rail produces object 17, type 12, with zero data. Entity use 07, action 0, supplies coal or charcoal from the selected slot. Byte field 16 of metadata packet 28 carries the burning flag in its low bit. The original sent this change when the engine began smoking and again when it ran out of fuel. Native Minecart Type 2 records carry a signed-short Fuel and double PushX and PushZ. [Fuel, travel and native interoperability](COMPATIBILITY.md#furnace-minecarts)

## Storage minecarts

Using a storage cart (object 17, type 11) sends a chest window 64, kind 0, title `container.minecart`, with 27 slots. Window items 68 contains those 27 followed by the player’s 36 inventory slots. Left, right and shift clicks use the existing transaction acknowledgment. Packet 65 closes a distant or destroyed cart. Type 1 Minecart records keep the native Items list on the entity in its current column. [Cargo, range and interchange evidence](COMPATIBILITY.md#storage-minecarts)

## Cart collisions

Observers receive ordinary entity movement and velocity updates when carts push one another. A seated player continues to receive movement for the occupied cart. On level straight track, two ordinary carts can build up far more native horizontal motion than either can travel in a tick. The 1C velocity packet saturates at ±31,200 while the native doubles and the positions on the wire retain their own ranges. [Multiplayer and original-server comparisons](COMPATIBILITY.md#cart-collisions)

## Boats

Aimed air use 0F with face 255 and item 333 launches object 17, type 1, with zero data. The client uses 07 to board and dismount. While aboard, a movement packet can carry horizontal steering in its X and Z doubles with both Y and stance set to −999. The server tracks the rider and boat separately. Boat saves carry the native Boat entity name, Pos, Motion, Rotation and OnGround. [Launch, salvage and save interchange](COMPATIBILITY.md#boats)

## Music discs

Using a jukebox sends world effect 0x3D with effect 1005 at the block coordinates. The data field holds item ID 2256 through 2266 on insertion and zero on ejection. Current listeners receive the event within 64 blocks even across their chunk subscription boundary. A client loading an occupied jukebox receives block 84 with metadata 1. Its native `RecordPlayer` tile stores the disc ID in the integer `Record` field. [Original-server and genuine-client trials](COMPATIBILITY.md#music-discs-and-jukeboxes)

## Weather

Change Game State (0x46) carries two unsigned bytes. The original sent reason 1 with value zero for rain and reason 2 with value zero for clearing. During a wet login, the first reason followed the time update and preceded chunk data. There was no clear-weather announcement at dry login. A connected Nether observer received an Overworld rain transition. A Nether player rejoining the same running world did not receive the transition again. [Native clock, sleep and dimension trials](COMPATIBILITY.md#overworld-weather-and-sleep)
