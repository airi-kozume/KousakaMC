# Creative End round trips without reconnecting

Run `python3 tests/reference_end_direct.py /path/to/server.jar` against
the original 1.2.5 server. Each trial stages two synthetic clients in an
isolated temporary world. The traveller enters the Overworld portal at
(100, 52, 4). A witness starts beside the End exit. Both flight settings
use the same protocol 29 position acknowledgements and heartbeats. The
flight toggle changes only the traveller's personal flying state and
ground flag. The movement samples span a gap in a synthetic fixture and
do not model a continuous walking path.

| End exit | Before the first deliberate movement in the End |
|---|---|
| (100, 52, 4) | `0d 09 0d 46` with credits reason 4, value 0 |
| (84, 52, 4) | `0d 09 0d` with no credits event |

The first two corrections placed the traveller at (100, 50, 0) and
(100, 49, 0) in both layouts. With coincident portals the server sent
credits before the client requested a second crossing. Clearing the
reason history upon that second request discarded this event and made
an earlier probe time out. The replay keeps one trace from Overworld
entry through return. The separate reconnect trial in
`reference_end_flight.py` disconnects after the first arrival and tests
the newly logged-in player.

With the exit 16 blocks west, the witness saw the traveller beside
the portal before the client stepped inside. The witness then received
entity removal and remained in the End. For both layouts and both flight
settings the traveller received two `ca` packets with bytes
`01 00 01 01`, then `09 0d`, after acknowledging credits. No spawn
position update accompanied either transfer. This comparison filters
to position/look, respawn, game state, spawn position and abilities.
