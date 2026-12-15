# Original End transfer packets

Run `python3 tests/reference_end_transfer.py "$JAR"` with the original 1.2.5
server. Each of the four trials starts a temporary loopback server and
two protocol 29 clients. A native chunk supplies an active portal and a
stone floor in the source dimension. The entrance is close to the
destination in coordinate space. An earlier entrance at (8, 4, 8)
triggered a movement disconnect during the transfer, so the replay
uses (100, 52, 4). This measures the wire exchange with a nearby portal.
It does not test stronghold discovery or long-distance movement.

The table retains only spawn point (06), respawn (09), position and
look (0d) and player abilities (ca). Recording begins after login, with
the other player visible, and continues for 1.1 seconds after the client
has received both respawn and a position correction. IDs are hexadecimal.

| Direction | Survival | Creative |
| --- | --- | --- |
| Overworld to End | 0d 09 0d 0d | 0d 09 0d |
| End to Overworld after credits | ca ca 09 0d | ca ca 09 0d |

Entry corrected the player's feet to (100, 50, 0) before respawn, then
(100, 49, 0) above the obsidian platform after respawn. The last Survival
correction repeated that second position. The replay allows repeats at
the same coordinates. Neither mode received a spawn point or abilities
on entry.

On exit the traveller first received game event 46 with reason 4 and
value 0. The witness saw the traveller's entity destroyed before the
traveller acknowledged credits. None of the four tracked packets arrived
during the credits wait. After the client sent 09 the server sent two
identical ability payloads, then 09 and the Overworld correction. Both
payloads were `00 00 00 00` in Survival and `01 00 01 01` in Creative
with flight inactive. There was no spawn point update.

In all four trials the witness remained at the source portal, received
destroy entity 1d for the traveller, and saw neither credits nor any of
the four tracked transfer packets.

## Creative flight

Run [the flight replay](reference_end_flight.py) with
`python3 tests/reference_end_flight.py /path/to/server.jar`.
A Creative pilot entered the End while flying and reconnected there.
Login reported CA with 01 01 01 01. Without another flight toggle,
acknowledging credits produced two CA packets with 01 00 01 01,
followed by 09 and 0D. The next Overworld login retained the new return
position near spawn with flight off. A [continuous replay](end-direct.md)
also verified the return without reconnecting. At coincident portal coordinates
the original sent credits immediately. The earlier probe cleared that event
before reading it. At a separate exit, credits followed the step inside.

The Rust dragon course flies into the generated exit, checks the two
resets and rejoins after a clean restart with flight off. The Survival
credits test separately reconnects on the credits screen. Rust keeps the
camera at the source until destination terrain is available and sends
one position correction on End entry. Exact correction order differs
from the original.
