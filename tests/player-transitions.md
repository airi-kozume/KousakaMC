# Player flight and falls across transitions

Run the original 1.2.5 server through the local protocol 29 harness. Each
command starts with its own disposable flat world and two synthetic clients.

```sh
python3 tests/reference_gameplay.py /path/to/server.jar --nether flying-x
python3 tests/reference_gameplay.py /path/to/server.jar --nether walking-x
python3 tests/reference_gameplay.py /path/to/server.jar --flight-state fall
python3 tests/reference_gameplay.py /path/to/server.jar --flight-state fall-early
```

## Creative travel to the Nether

Both clients initially received `0xca` with bytes `1 0 1 1`. QA built and
lit an obsidian frame in front of Watcher. In the flight trial QA sent
`0xca` with `1 1 1 1` and entered the frame airborne, one quarter block
above the floor. In the walking control QA entered on the floor with no
flight toggle. Watcher stayed in the Overworld.

Filtering the traveler’s stream to spawn position, respawn, position/look
and abilities from entry through the first 1.1 seconds after arrival gave
`0x09` then `0x0d` in both cases. There was no additional spawn position
or abilities packet. Watcher saw no dimension change or new abilities.
Reconnecting QA in the Nether restored the arrival position. The login
abilities were `1 1 1 1` in the flight trial and `1 0 1 1` in the control.
These trials cover outbound travel only.

## Survival reconnect during descent

The harness stages both players at Y=16 above grass with 20 HP and
`allow-flight=true` so they can pause in midair. Both logins report
Survival. After 3.3 seconds both descend one block per movement packet
through Y=10 with the ground flag clear. A chat round trip confirms the
server processed QA's movements before disconnect. QA rejoins at Y=10
while Watcher stays connected. Both finish with airborne steps through
Y=5 and a grounded step onto Y=4.

| Delay after QA rejoins | QA landing HP | Watcher landing HP |
| --- | ---: | ---: |
| 3.3 seconds | 12 | 12 |
| No deliberate delay | 20 | 12 |

Each row repeated in a fresh world with the same result. The delayed
trial is consistent with retaining all 11 airborne blocks of descent
across login. Counting only the five after reconnect would predict a
two-point hit. The early landing is consistent with temporary login
protection. The trials do not measure its exact duration or cover server
restart, fluid contact, climbing or dimension changes during a fall.

## Fall distance across a clean server restart

```sh
python3 tests/reference_fall_restart.py /path/to/server.jar
```

In a separate disposable flat world a Creative builder places a stone column
up to Y=9 and disconnects. Two Survival players start at Y=16.25 and descend
to Y=10. QA remains airborne. Watcher lands on the column for 3 damage.
The harness issues a clean console stop with both players connected. It
checks each compressed player record, starts a new process on the same
world and verifies both login heights. After the login protection interval
Watcher steps off the column. Both players descend from 10 through 5 in
air and report ground contact at 4. The server stops cleanly again.

| Player | First saved FallDistance | Landing damage after restart | Final saved FallDistance |
| --- | ---: | ---: | ---: |
| QA | 6.25 | 9 | 0.0 |
| Watcher | 0.0 | 2 | 0.0 |

All four `FallDistance` fields in `players/*.dat` used NBT type 5
(`TAG_Float`, four bytes, big-endian). QA went from 20 to 11 HP.
Watcher regenerated one point in the first run, going from 17 to 18 HP
before dropping to 16. The replay checks individual health decreases so
regeneration does not obscure the landing damage. The results support
retaining fractional airborne distance and clearing it on stone contact.

## Nether round trips

Run [the two-way replay](reference_portal_return.py) with
`python3 tests/reference_portal_return.py /path/to/server.jar`.
Two runs each included a Creative walker and a Survival walker making
a round trip. All eight transfers sent 09, 98 column allocation changes,
0D, 04, 68, 67, C8, 08 and 2B. Neither 06 nor CA appeared during the
portal crossing or the 1.1 seconds following the correction. Switching
to Survival before entering the portal separately produced CA.
The observer watched the outbound leg only.

The Rust Survival party test follows both directions. The Creative test
sends a flying pilot and a walker into the Nether, verifies the pilot
disappears from the walker's Overworld view and checks both positions and
personal flight flags after restarting in the Nether. The peer decoder
rejects a repeated spawn position or abilities packet on either portal
leg. Rust sends terrain before the camera correction for safe entry.
The comparison covers selected packets and leaves exact terrain ordering
and timing open.
