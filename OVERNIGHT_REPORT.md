# KousakaMC overnight development report · December 2, 2026

## Spider flight

Gameplay revision `bbdeee2` went live at 13:40 Eastern. The Windows player passed ordinary flat-ground movement on the previous build and reported choppy spider jumps. The new build sends regular and cave spiders’ changing velocity alongside their airborne positions. A viewer arriving mid-jump also receives the saved velocity. A genuine 1.2.5 client recorded a regular spider from the side on the previous build, this build and the original 1.2.5 dedicated server. The updated spider showed a full rise and descent close to the reference. [Three-way playback](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-spider-flight/jump-comparison.webp) · [Packet and gameplay evidence](COMPATIBILITY.md#spider-flight-in-a-genuine-client)

All 65 tests passed on Linux debug, Linux release and native Windows release. The wire suite checks rising, falling and settling velocities for both spider species and initialization after a midair restart. A Windows test also exposed a livestock knockback check that assumed the animal remained exactly east of the player after spawning. The player now lines up with the observed animal and checks the horizontal impulse magnitude as well as its direction. Eight extended multiplayer scenarios passed.

For a live check, join Easy Survival at **127.0.0.1:25566** from Windows and strafe past a spider at night on open ground. Creative is at **127.0.0.1:25565**. After a clean stop, both worlds’ regions, player records and configurations matched their backups across deployment. Both running executables matched the tested release with SHA-256 `4c0ae6c482236096a474f768707f55432615a4989d5cdb6acf99d76d8e1c01f4`. Windows reached both services and the private LAN Creative endpoint **192.168.68.68:25565**. Both services rejected an unjoined Ely.by session. Wall climbing and uneven-ground jumps remain open. [World backups](/home/peridot/kousaka-backups/pre-spider-flight-T3Dy9E31)

## Smoother mob movement

Gameplay revision `9a2d654` went live at 13:25 Eastern on December 2. The Windows player confirmed the previous head-tracking and spider-lunge fixes, then reported that walking mobs appeared to jump between positions. Mobs now walk on the game’s 50 ms tick. Each viewer receives relative steps at roughly 150 ms intervals, the cadence two independent clients measured on the original 1.2.5 server.

A genuine client watched a pig follow wheat along the same route before and after the fix. The previous build left it visibly stationary for up to 400 ms at a time. On the updated build the pig advanced in every 50 ms sample during the measured stretch. Two clients also followed a zombie, three tracked a pig crossing a chunk boundary, and two watched a walking target in a herd of 40 pigs. All 64 tests passed in Linux debug, Linux release and native Windows release. Eight extended multiplayer scenarios passed. Uneven-ground movement and species-specific acceleration remain open. [Side-by-side playback](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-mob-walking/walk-comparison.webp) · [Compatibility evidence](COMPATIBILITY.md#walking-cadence)

From Windows, join **127.0.0.1:25566** for Survival or **127.0.0.1:25565** for the Creative house. Watch a zombie walking across your view at night, or hold wheat and walk sideways beside a pig. Both services answered Windows probes and rejected an unjoined Ely.by session. Windows also reached Creative at the WSL address and the private LAN endpoint **192.168.68.68:25565**. Both worlds’ regions, player records and configurations matched their clean-stop backups after restart. Both running binaries matched the tested release with SHA-256 `b4d858e1086b7b431e29b53cebe49395d979c6102292a472c6cbac789d83f7c0`. [World backups](/home/peridot/kousaka-backups/pre-mob-walking-ZkcT363F)

## Spider lunges and head tracking

Gameplay revision `8cd8e5c` went live at 12:47 Eastern on December 2. On the Windows host, connect to **127.0.0.1:25566** for Easy Survival or **127.0.0.1:25565** for the Creative house. To try the change, approach a naturally spawned spider on open ground at night. Strafe sideways about four blocks away, then let it close the distance. Its head should follow you through the turn and its jump should carry it forward. Zombies also turn their heads as you change sides.

Regular and cave spiders can now leap from the ground toward an attack target and damage it when they reach it. A genuine 1.2.5 client sidestepped a naturally spawned regular spider and lost health. A separate observer recorded two jumps and 19 changes of head angle. This graphical session used a disposable Survival world and its own session provider. Two protocol clients on the original server established the head-turn and flat-ground movement comparisons for both spiders and the zombie. Exact jump frequency and historical head-turn speed are still unmeasured. Wall climbing remains open. [Encounter details](COMPATIBILITY.md#spider-lunges-and-moving-targets) · [Client frames and packet traces](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-spider-pursuit)

All 61 tests passed in Linux debug, Linux release and native Windows release. The new network tests check what the runner, an independent observer and a late joiner see, and cover a clean restart during a jump. Four seeds passed eight additional multiplayer construction scenarios.

The Creative and Survival services stopped cleanly with zero connections. Both configurations, both worlds' regions and both sets of player records matched their backups after restart. Both running executables matched the tested Linux release with SHA-256 `250b402fbeb38bdc4a0b483fa7e1d6ca8738a9cfd6773c0c5bcb41ee78470add`. Native Windows probes reached both localhost services and reached Creative through the WSL address and **192.168.68.68:25565**. Both services rejected an unjoined Ely.by session. The private LAN endpoint was probed from the Windows host. [World backups](/home/peridot/kousaka-backups/pre-spider-pursuit-eNDdR2J6)

## Species AI deployment

The December 2 mob build went live at 12:18 Eastern. Connect from the Windows host to **127.0.0.1:25566** for Easy Survival or **127.0.0.1:25565** for the Creative house. Windows reached both services, the WSL address and the private-LAN Creative endpoint **192.168.68.68:25565**. Both production services rejected an unjoined Ely.by session. The LAN endpoint check originated on the Windows host. A second physical LAN client and a fresh positive live Ely.by session remain owner acceptance checks.

The first pass covers the 21 period egg species, constructed snow and iron golems, and a dragon loaded from an Anvil save. Chickens supply meat and can drop feathers. Unsheared adult sheep supply their fleece color. Skeletons fire arrows that can hit a player. A creeper can defuse when the player backs away or explode, damage nearby entities and leave a persistent crater. Zombies and skeletons ignite in open daylight and extinguish in water. Other encounters cover jumping slimes, swimming squid, ocelot temptation, retaliation and fireballs. Full pathfinding, hostile habitats, special effects such as cave-spider poison, and the End boss fight remain open. [Species coverage and limits](COMPATIBILITY.md)

**Playable check.** On Survival, use `/give rootedprotogen 383 1 51` for a skeleton egg and `/give rootedprotogen 383 1 50` for a creeper egg. Collect the tossed egg and use it on grass. At night, give the skeleton several blocks of clear ground. At sunrise, compare an exposed skeleton with one under a solid roof. Use open ground away from buildings for the creeper check. Staying close through the fuse can be lethal. Chicken and sheep egg damage values are 93 and 91.

**Verification.** All 57 tests passed in Linux debug, Linux release and native Windows release. Four seeds produced eight additional multiplayer house and courtyard runs. The original 1.2.5 server supplied black-box comparisons for chicken and sheep drops, skeleton arrows and fire metadata, a strength-3 creeper blast with dirt drops, ghast and blaze projectiles, and both pumpkin golem patterns. A genuine graphical 1.2.5 client in an isolated Survival fixture took arrow damage, rendered the skeleton burning and saw the crater, blast particles and death screen. That fixture used a separate test session provider. [Local captures and test results](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-species-ai)

**Preservation and revisions.** Both worlds were backed up during a clean stop. Their regions, player records and server configurations matched their backups after restart. Both services run the Linux release with SHA-256 `75393f5a3b7ff338acbc2f2103ea01143add0bbcdf18ddb805675d213c8463c3`. The reference scenarios are in `fc6c89f`, the deployed server code in `9724bc2`, the source-use clarification in `6d56303`, and the additional dragon, magma cube and loot verification in `95f4243`. [World backups](/home/peridot/kousaka-backups/pre-species-ai-tJEMWVPL) · [Third-party research boundary](THIRD_PARTY_NOTICES.md)

## Livestock, melee and test supplies

At 11:36 Eastern the Creative and Survival services received gameplay revision `b1f4c8d`. The authenticated tester can now issue `/give` on either world. In Survival on the Windows host, connect to **127.0.0.1:25566**. Use `/give <your name> 383 3 90` for pig eggs, and walk forward to collect them. Sheep use damage 91, cows 92 and zombies 54.

A genuine 1.2.5 client collected a granted egg, spawned a pig, and saw it rise on impact and run after landing. An independent reference pair measured a grounded hit's initial horizontal and vertical impulses. The Easy zombie attacked a stationary player about once a second and pushed them. Two Rust players checked the impulse, damage, subsequent movement and behavior across restart. Panic paths and sprint or enchantment modifiers still have incomplete parity.

All 43 tests passed in Linux debug, Linux release and native Windows release. Eight additional seeded multiplayer construction scenarios passed. Each service runs the verified release binary with Ely.by authentication. Both worlds' player saves and regions matched their pre-update backups after restart. [Compatibility details](COMPATIBILITY.md) · [Local test evidence](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-mob-reactions) · [World backups](/home/peridot/kousaka-backups/pre-mob-reactions-wuYgKEpR)

## Follow-up after the morning client report

At 10:55 Eastern the updated Creative world went live at **127.0.0.1:25565** on the Windows host and **192.168.68.68:25565** on the private LAN. A separate Easy Survival server is running at **127.0.0.1:25566** on the Windows host. Both verify sessions through Ely.by. The Survival service is `kousaka-survival-qa.service` and stores its own world and player records under `~/.local/share/kousaka-mc/survival-lab/world-survival-qa`.

- **First-person spawn.** On a copy of the saved house, the genuine client fell from floor Y=4 to Y=3 on the overnight build. Correcting the precision of eye height let the player walk 1.4 blocks immediately at Y=4. The same client subsequently slept in the existing bed and woke at dawn. The wire suite checks occupied beds, multiple sleepers, clean restarts and respawn beside a bed after a lethal fall.
- **Horizon and population.** The Creative deployment now streams fifteen chunks in every direction. A genuine client on Far render distance showed continuous grassland to a distant horizon. The original server sent ten chunks in each direction by default. All 21 Creative eggs now spawn the corresponding species. The genuine client saw passive and hostile mobs outdoors and created a creeper with an egg. Natural surface population covers four plains animals and four nocturnal monster species. Cave, water and biome populations, daylight burning, and creeper fuses and explosions remain open.
- **Survival AI.** A zombie pursues a nearby visible player across flat ground and deals three points of unarmored damage on Easy. An observer saw the hurt event and health fell from 20 to 17 to 14 on each server. The Rust test restarted the world and verified a further hit, persisted health and consumption of the original egg. Full pathfinding, knockback and other hostile species' attacks remain open.
- **Verification.** All 40 tests passed on Linux debug, Linux release and native Windows release. Twelve furnished houses and twelve seeded courtyards passed, including 1,728 randomized courtyard edits and 60 clean restarts. Reference replays covered the overnight gameplay, all egg species, sleep, natural creatures and zombie pursuit. The unmodified graphical client used an isolated session fixture. The Windows player independently confirmed live smelting, crafting, doors, reconnect persistence and the day/night cycle. Redstone still awaits a genuine-client check.
- **Preservation and reachability.** The Creative service stopped with zero connected players. The house region files and player saves matched the immediate pre-update backup byte for byte after restart. Native Windows probes reached Creative via localhost, the WSL VM address and the host's LAN address, and reached Survival via localhost. Both services rejected an unjoined identity. A connection from a second physical LAN device remains unverified. [Pre-update backup](/home/peridot/kousaka-backups/pre-morning-fixes-QSZ8VRQj) · [Local verification logs and gameplay traces](/home/peridot/.local/state/kousaka-mc/qa/2026-12-02-client-fixes)
- **Revisions.** `68db3dc` fixes world entry, beds, view distance and mob spawning. `20e7dc0` adds Survival zombie behavior, the dedicated Survival configuration and post-restart bed respawn coverage.

On the Windows client, reconnect to Creative and walk before jumping. At night, use the existing bed. To try a zombie encounter, enter the separate Survival server and approach a zombie on open ground after dark. The earlier overnight deployment record follows.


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
