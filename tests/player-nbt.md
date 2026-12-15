# Original 1.2.5 player records

Run `python3 tests/reference_player_nbt.py /path/to/server.jar`. This replay
uses a temporary flat world and three simultaneous clients. QA is in
Survival with an active effect and three items. Watcher is in Creative,
selects slot 8 and enables flight. Builder joins fresh in Creative.
The script stops the server, reads all three records, inserts markers,
starts a new process on the same disposable world, checks the login
abilities and stops again to compare records.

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
