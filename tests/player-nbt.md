# Original 1.2.5 player records

Run `python3 tests/reference_player_nbt.py /path/to/server.jar`. This replay
uses a temporary flat world and three simultaneous clients. QA is in
Survival with an active effect and three items. Watcher is in Creative,
selects slot 8 and enables flight. Builder joins fresh in Creative.
The script stops the server, reads all three records, inserts markers,
starts a new process on the same disposable world, checks the login
abilities and stops again to compare records.

## Optional player fixtures

To retain the two synthetic player files after the second clean stop, run

```sh
python3 tests/reference_player_nbt.py /path/to/server.jar --export-players NEW_DIR
```

The parent directory must exist and `NEW_DIR` must be new. Only `QA.dat`
and `Watcher.dat` are exported. Without the flag the replay retains no
files. Use the files for offline tests in a disposable world. Keep the
generated binaries outside version control.

QA starts at (1032.5, 4, 1032.5) in Survival with a Silk Touch I diamond
axe (slot 0, damage 7), one cobblestone (slot 9), diamond boots (slot 100)
and Blindness I. The second save includes the spawn coordinates and
surviving item markers described below. Watcher starts at (1035.5, 4,
1032.5) in Creative with one plank block in slot 8 and flight active.
Both have zero XP. Read the printed second-save values for the precise
remaining effect duration, which varies with elapsed server ticks.

## Observed schema

Each `world/players/<name>.dat` is gzip compressed with an unnamed NBT
compound at the root. The following fields were present in all three
first saves. Names are case sensitive.

| NBT type | Root fields |
| --- | --- |
| Byte | `OnGround`, `Sleeping` |
| Short | `Air`, `AttackTime`, `DeathTime`, `Fire`, `Health`, `HurtTime`, `SleepTimer` |
| Int | `Dimension`, `XpLevel`, `XpTotal`, `foodLevel`, `foodTickTimer`, `playerGameType` |
| Float | `FallDistance`, `XpP`, `foodExhaustionLevel`, `foodSaturationLevel` |
| List of three Doubles | `Motion`, `Pos` |
| List of two Floats | `Rotation` |
| List | `Inventory` |
| Compound | `abilities` |

QA also had `ActiveEffects`, a list of compounds with Byte `Id`, Byte
`Amplifier` and Int `Duration`. Adding the three Int fields `SpawnX`,
`SpawnY` and `SpawnZ` to QA's first save preserved their values on the
second save. The trial did not exercise respawn at those coordinates.
No selected-slot field appeared after Watcher changed slots.

All four fields under `abilities` were Bytes. These values matched the
corresponding login abilities after restart.

| Player | invulnerable | flying | mayfly | instabuild |
| --- | ---: | ---: | ---: | ---: |
| QA | 0 | 0 | 0 | 0 |
| Watcher | 1 | 1 | 1 | 1 |
| Builder | 1 | 0 | 1 | 1 |

A populated `Inventory` used list element type 10 (Compound). Builder's
empty list had length zero and element type 1 (Byte). Each item contained
Byte `Slot`, Byte `Count`, Short `id` and Short `Damage`. QA's slots were
0, 9 and 100 for the hotbar axe, cobblestone and boots. The worn axe had
an additional compound `tag` with `ench`, a list of compounds containing
Short `id` (33) and Short `lvl` (1).

## Unknown fields on re-save

With the original server stopped, the replay inserted an Int named
`Foreign` with value 12529 in every compound of each record. It parsed
the edited records before restarting. After the second clean stop the
marker survived in the axe's `tag` and `tag.ench[0]`. It disappeared
from the root, `abilities`, the active effect and every inventory slot
compound, including the axe's outer slot.

This measures one marker type on these fixtures. The original's omissions
do not require another implementation to discard unfamiliar fields.

## Kousaka extension fields

Kousaka keeps local player records in `kousaka-players/ely.by`. The
server treats unknown root fields as opaque data associated with that
player. This local preservation policy differs from the original behavior
above. The server continues to use its own inventory slot numbering,
compressed item tags and `KousakaFlying`. It does not load arbitrary
original player files into authenticated accounts.

Run `cargo test --locked player_extensions` for a disposable two-peer
check. The test adds a compound with a signed integer array and a nested
string named Health, then removes FallDistance to simulate an older save.
It checks that no managed vitals enter the extension data. A second player
sees the first player's block placement. The file is inspected immediately
after that edit and again after death, respawn and a clean restart. The
block survives, the spent inventory stays gone and the observer's record
does not inherit the extension. The check covers semantic preservation of
this compound. It does not establish byte-for-byte identity, arbitrary
nested extensions in managed fields or general original player import.

## Offline import checks

See the [operator instructions](../README.md#import-an-original-player).
For a two-player replay using the actual exported saves, run

```sh
KOUSAKA_ORIGINAL_PLAYERS=NEW_DIR cargo test --locked player_records
```

Without the environment variable, the tests generate equivalent input
fields locally. The importer maps original hotbar slots 0–8 to 36–44,
keeps 9–35 and reverses armor slots 100–103 into 8–5. The Survival pair
checks the enchanted tool, boots, effect, pose, and a placement using
the other player's last hotbar slot. Both return to check the edit
and spent item. A separate Creative world checks the flight bit.

The command handles gzip player records with the measured 1.2.5 fields.
Use the matching world so that position, bed and map coordinates make
sense. It cannot establish that two names belong to the same person.
The destination's access list, game mode and authentication are separate.
No automatic name matching, account merge or world conversion is attempted.
Motion, sleep and transient damage timers are outside the replay.
The importer rejects unsupported slot numbers, duplicates and records
carrying a modern DataVersion. File recognition does not identify every
historical version. Keep the source file for any later migration.

The separate `cargo test --locked two_miners_exchange` check transfers
a tagged tool from a player through a chest to another player across two
restarts. It compares nested compounds and typed arrays on the wire,
in the native chest and in both compressed player records.
