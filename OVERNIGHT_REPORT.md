# KousakaMC overnight development report · December 2, 2026

## Connect and play

On the Windows machine hosting WSL2, use **127.0.0.1:25565**. A second machine on the private LAN should use **192.168.68.68:25565**. Use the same licensed Minecraft 1.2.5 client and Ely.by configuration that previously joined. The existing house world is in Creative. The server has no configured whitelist or default operator.

The final release went live at 05:05 Eastern. The gameplay source is `9d1b4b4` and the release verification checkpoint is `bc15d7a`. The running executable matched the release build byte for byte. The enabled WSL user service is `kousaka-mc.service`. Check it with `systemctl --user status kousaka-mc` and stop it cleanly with `systemctl --user stop kousaka-mc`. The executable is in `~/.local/lib/kousaka-mc/server`.

I enabled user lingering and left a Windows WSL session attached to the service, so closing a terminal leaves the game running. The private Windows relay also runs independently of the terminal. After a Windows reboot, these PowerShell commands restore this deployment. Run the second command from the repository while Ethernet still has the listed address. [Windows and WSL networking setup](README.md#connect-from-windows-to-wsl2-in-nat-mode) · [Microsoft’s WSL service lifetime notes](https://devblogs.microsoft.com/commandline/systemd-support-is-now-available-in-wsl/)

```powershell
Start-Process wsl.exe -ArgumentList '-d Ubuntu --exec /usr/bin/systemctl --user --wait start kousaka-mc.service' -WindowStyle Hidden
py tools/wsl_lan_relay.py 192.168.68.68/22
```

A native Windows process sent a multiplayer-menu ping to Windows loopback, the WSL guest address and the Windows Ethernet LAN address. Each returned the configured MOTD and player count. An unjoined identity received an authentication rejection through the LAN endpoint. The successful positive Ely.by login came from the owner's genuine client on an earlier build. A separate physical LAN machine and a genuine client were unavailable during the overnight run.

## House and reported regressions

The server now sends both halves of a door, with facing, hinge and open state. Either half operates a wooden door. Removing either half removes the pair. Coupled edits survive reconnects and restarts. The server recalculates skylight and emitted light when it loads old terrain and when geometry changes, including across chunk boundaries. The regression peers checked the first snapshot, doors under a roof, torch light, removal and relogging.

The untouched pre-development backup is at `/home/peridot/kousaka-backups/pre-overnight-1ot8n4Tc/world`. Tests used disposable worlds or copies. After final deployment the house region and saved player file compared byte-for-byte equal to the backup. Every decoded level.dat field also matched except Time, which advanced to 130407 ticks. GameType remained 1 (Creative). A door that previously vanished before it reached the save must be placed again.

## Milestones

| Commits | Changes and evidence |
| --- | --- |
| `126ca42`, `3d409bf`, `1f2b841` | Paired doors, initial and cross-column light, flat generation and streamed terrain. Multiple peers inspect IDs, metadata and both four-bit light arrays. |
| `81dba4c` | Cross-region beds, mounted levers and torches, directly powered doors, and recovery of interrupted region writes. |
| `640b5c1` | Windows private-subnet relay to the WSL localhost listener. |
| `8890abc`, `db12b4d`, `e009f2c` | Signs, personal crafting, inventory correction, held equipment, shared single/double chests and atomic item transfers. Two players race for one chest item and exactly one receives it. |
| `55ab0da`, `64e7bf0`, `41814a6` | Furnaces, local console and operator commands, saved world time, stone buttons and player-operated pressure plates. A third player verifies a door stays open until both people leave the plate. |
| `7bbd435` | Extended seeded house scenario with construction, exploration, a furnace, a chest, glassmaking, item exchange, late arrival and two clean restarts. Seeds 12529, 42 and 20261202 passed. |
| `566b602`, `c5cacae` | Native loose Item entities, pickup and container destruction, plus an opt-in Survival harvest–craft–build loop. The server rejects Creative slot changes from Survival players. Placement consumes the saved stack. |
| `ff57f87` | Independent crafting-table grids, tool recipes and wear. A player makes a wooden pickaxe and mines cobblestone after restart. |
| `4f7d95a`, `2063181` | Food, healing, fall damage, player combat, death, dropped inventory and respawn. A native Windows trace exposed a QA assumption about the order of loot and death notifications. The repaired peer passed three consecutive native Windows duel replays. |
| `5f6bce2`, `c3f4aa5` | Pigs spawned by egg, visible across chunks, attracted to wheat and vulnerable to melee. Planar redstone dust attenuates by one per step and responds to cuts and repairs. |
| `216fb9a`, `bc15d7a` | A reproducible 144-action courtyard model and a soak runner with full per-scenario packet and action traces. |
| `d9139bc`, `e3c97d7` | Thrown items move, collide and settle. Two peers track a midair restart and a region crossing, then a third collects the item. Dropped items hold wooden pressure plates down. Pigs can operate stone plates. |
| `f245379`, `9d1b4b4`, `6be27c5` | Workbench-crafted redstone lamps, four-tick switch-off, timer persistence and cross-chunk light. After a native Windows replay found a race, the observer waits for the builder's lever placement before using it. |
| `8c5ca2e` | Two reference cohorts corrected the assumed pig loot rule. Adult pigs can yield no pork or one or two separate single-item entities. The network peers account for every drop and its final owner. |

## Reference and test evidence

The original 1.2.5 dedicated server ran on loopback with a disposable flat world. Its observed door, bed, lever, timed button, plate and furnace states agree with the covered checks. Its coal fuel property was 1600, sand produced one glass, Q emitted an item spawn and barehanded log mining produced one collectible log. A second reference player took one point of damage from a bare hand and seven from a diamond sword. A lethal duel and respawn restored health 20, food 20 and saturation 5. In the final reference run a diamond launched at Y=5.3125, travelled forward and landed at Y=4.125 on grass. The settled diamond held wood down, left stone unpowered and released the plate after pickup. The original lamp went dark 0.203–0.205 seconds after a wire cut. Both servers also accepted the same four-dust, one-glowstone lamp recipe. Two observers agreed on loot from all 32 adult pigs in the separate reference cohorts. The reference jar stays outside the repository. [Reference runner](tests/reference_gameplay.py)

The final Linux debug, Linux release and native Windows x86-64 release suites each passed **33 of 33 tests**. Formatting and Clippy with warnings as errors passed. The suite includes 26 tests in the socket gameplay/session harness, plus codec, admission, authentication and storage tests. Five consecutive native Windows lamp replays passed after correcting the cross-player ordering assumption. The tests use an isolated verifier. The deployed binary uses the real Ely.by provider.

The final soak ran **16 furnished houses and 16 courtyards**, from a starting seed of 20261202. Each house run explores, returns, smelts glass, exchanges it between players, fits it into the building and reopens the save twice. Each courtyard run makes 144 randomized edits and reopens the save three times. Together these runs exercised **2,304 courtyard edits and 80 clean restarts**. The actors and independent readers checked the observed blocks, metadata, and lighting. Replay with `python3 tests/gameplay_soak.py --seed 20261202 --rounds 16`. [Soak runner](tests/gameplay_soak.py) · [Compatibility evidence](COMPATIBILITY.md) · [Protocol coverage](PROTOCOL.md)

A local archive contains all 32 soak traces, both platform results, the original-server observations, early regression logs, the release digest and the house comparison. [Verification archive](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02)

## Remaining work and genuine-client checks

The deployed world supports Creative building. A separate Survival world can exercise resource gathering, crafting, food, combat and death. Remaining work includes the historical default terrain generator, Nether and End, hostile mobs, complete recipes and armor, special block and fluid physics, item merging, advanced redstone, full protocol behavior and finer-grained administration. Pig movement currently covers level terrain. The visual lighting and door repairs still need a genuine client pass. [Roadmap](ROADMAP.md)

1. Enter the existing house world from Windows and inspect the lighting before placing a block.
2. Place a wooden door, click each half, leave it open, disconnect and return. Both halves should remain and the floor should have consistent lighting after removal.
3. Place a torch or glowstone near a chunk boundary. Walk away and return, then remove it and recheck the neighboring blocks.
4. Try a sign, a double chest and a furnace with sand and coal. If a second client is available, watch the same window and try the LAN address from that machine.
5. For a visual cross-chunk circuit check, put a lever and three pieces of dust in a straight line leading to a redstone lamp. Switch it on, cut the middle dust, then repair it. Watch the adjacent wall brighten, darken and brighten again.
