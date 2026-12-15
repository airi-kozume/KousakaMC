# KousakaMC

KousakaMC preserves the April 2012 multiplayer experience by implementing Minecraft Java Edition 1.2.5 directly in Rust. Ely.by establishes identity. Each server operator decides who can participate and sets the rules for their community. See [the project philosophy](PHILOSOPHY.md).

## Development

A Windows 1.2.5 client has completed live Ely.by login and entered a Creative overworld hosted under WSL2. The [roadmap](ROADMAP.md) gives the acceptance criteria. The [compatibility matrix](COMPATIBILITY.md) records what has actually been exercised. The [overnight report](OVERNIGHT_REPORT.md) includes release verification, connection details and genuine-client checks.

This repository supplies independent server software. Players obtain and license their own client. The project distributes no proprietary Minecraft binaries or game assets and grants no entitlement to them.

## Run the server

Install a current stable Rust toolchain. In the repository run the following commands. The example listens on the local machine. Paths in the configuration are relative to the working directory.

```bash
cp server.example.toml server.toml
cargo test --locked
cargo run --locked --release -- server.toml
```

On Windows, use `Copy-Item server.example.toml server.toml` for the first command. Configure your licensed Java Edition 1.2.5 client for Ely.by’s legacy join endpoint and sign in through your launcher. Add the server under Multiplayer. [Session setup and flow](AUTHENTICATION.md)

## Play and storage

The overworld streams 16×16 columns around each player and supports the historical 256-block build height. The default view radius is ten chunks in each direction. Set `view_distance = 15` for additional terrain around a client using Far render distance. Fog and render distance are client video settings. Open the Creative inventory to change the five starter stacks. Chat, other players, movement and basic block placement work across chunk boundaries. Some block types still need their historical placement rules and simulation.

The server creates a flat world on first run. Block edits are saved in `world/region` before they are announced to players. A disconnect or Ctrl+C saves position and inventory in `world/kousaka-players/ely.by`. To test a historical world, stop its server, copy the entire world directory and point `world` at the copy. Flat worlds generate missing terrain on demand. Other historical generators can serve their existing columns. New saves can also use the seeded Overworld generator. Existing saves retain their recorded generator. An activated stronghold portal leads to a separate End island saved under `DIM1/region`. Players reconnect in their saved dimension. Nether chunks live under `DIM-1/region`. Original player files require an explicit offline import.

For test supplies, use `/give <player> <item ID> [count] [damage]`. For example, `/give Alex 383 2 92` tosses two cow eggs in front of Alex. Walk to the dropped items to collect them. Configure verified names in `give_players` for this command or in `operators` for the full local command set.

Configure the MOTD and player limit in server.toml. The console and verified operators can edit local moderation records while players are online. [Example settings](server.example.toml) · [Compatibility matrix](COMPATIBILITY.md)

### Import an original player

Stop the server and work on a backup copy of the matching world. Confirm the intended Ely.by account with the player. Names on different providers can belong to different people. From the same working directory used to launch the server, run

```sh
cargo run --locked --release -- --import-player server.toml world/players/OldName.dat ElyName
```

The configured world must already exist. Replace the example source and account with the original 1.2.5 player file and the destination Ely.by name. The command creates a new record in the configured world's `kousaka-players/ely.by` directory. It refuses an existing destination even with different capitalization. It leaves the original file intact. Relative world paths resolve from the working directory.

This transfers the saved pose, dimension, inventory, armor, bed coordinates, effects and vitals. The server controls the game mode. Active flight carries over only in Creative. The import grants no operator rights, changes no access lists and does not sign anyone in. Restart normally for Ely.by verification. See [player record evidence and limits](tests/player-nbt.md).

## Separate Survival world

Use the dedicated Survival configuration to test mob behavior with independent player inventories, terrain, and Ely.by sessions. From the repository run `cargo run --locked --release -- server.survival-qa.toml` and connect on the Windows host at **127.0.0.1:25566**. The server saves in `world-survival-qa` under its working directory. The existing Creative server can keep running on port 25565. Newly generated terrain is flat grassland. For a repeatable night, the Survival server's local console accepts `time set 15500`. [Survival configuration](server.survival-qa.toml)

## Generated Survival Overworld

Run `cargo run --release --locked -- server.overworld.toml` and connect from Windows at **127.0.0.1:25567**. This profile creates a separate Survival world with seed 12613. From the hilltop spawn at X 8, Z 8, walk east and slightly south to the village crossroads at X 76, Z 38. Farther east, an abandoned mineshaft with supply chests crosses X 147, Z 71 at feet Y 33. For a winter walk, head west from spawn to the frozen cove at X -272, Z -16. Existing generation areas keep their original climate as new terrain opens beyond them. Use F3 for coordinates. [Overworld profile](server.overworld.toml)

For a fresh save, set `world_generator = "overworld"` and choose a new directory for `world`. An optional signed 64-bit `world_seed` makes generation repeatable. Omitting it picks a seed at creation. The seed and Kousaka terrain revision live in `level.dat`. Explored columns are saved in native Anvil regions. Unmarked historical default saves continue to serve their existing terrain.

A ravine floor on seed 12613 starts at X −205, Y 14, Z 316 and runs east across a chunk boundary. Ravines form in new areas of generated worlds.

On the deployed seed, a zombie dungeon is at X −11, Y 29, Z −281 in previously unexplored terrain. Its mossy floor borders a cave. Lighting the room suppresses new hostile spawns. An iron pick can break the cage.

The village wheat can be harvested and replanted. Break golden wheat, select seeds and use them on the top of the farmland. One bone meal ripens a young plant. Keeping water within four blocks hydrates the soil.

To raise intact farms and wells in an older Kousaka generated save, stop that server, back up its world, then run `/path/to/kousaka-mc --repair-villages /path/to/server.toml` from the server’s usual working directory. The command checks the saved blocks in each structure against the old and new layouts. A player edit that differs from both layouts skips that entire farm or well. The command reports each repair and can be run again.

## Connect from Windows to WSL2 in NAT mode

On the Windows host running WSL, first try **127.0.0.1:25565** in Multiplayer. WSL2 normally forwards Windows localhost to a Linux listener. Check the port from PowerShell with `Test-NetConnection 127.0.0.1 -Port 25565`. In Linux, `ss -lnt 'sport = :25565'` shows the bound address. [WSL networking](https://learn.microsoft.com/en-us/windows/wsl/networking) · [localhostForwarding setting](https://learn.microsoft.com/en-us/windows/wsl/wsl-config)

If localhost fails, set `bind = "0.0.0.0:25565"` in server.toml and restart the server. In Windows PowerShell, choose the distro shown by `wsl.exe -l -v`. Get the source IPv4 address used by its default route. Then test that address and enter it directly in Multiplayer.

```powershell
$distro = "Ubuntu"  # Replace with your distro name
$route = wsl.exe -d $distro -- ip -4 route get 1.1.1.1
$guestIp = [regex]::Match(($route -join ' '), '\bsrc\s+([0-9.]+)').Groups[1].Value
if (-not $guestIp) { throw "Could not find the WSL guest IPv4 address" }
Test-NetConnection $guestIp -Port 25565
"${guestIp}:25565"
```

For a stable Windows loopback address when automatic forwarding is unavailable, use **elevated PowerShell** after the guest-IP test succeeds. This example reserves a different host port to avoid competing with WSL’s automatic forwarding.

```powershell
netsh interface portproxy add v4tov4 listenaddress=127.0.0.1 listenport=25575 connectaddress=$guestIp connectport=25565
netsh interface portproxy show v4tov4
Test-NetConnection 127.0.0.1 -Port 25575
```

Use **127.0.0.1:25575** in the Windows client. After a WSL restart, recalculate `$guestIp` and use `netsh interface portproxy set v4tov4` with the same arguments to refresh the destination. Remove the rule with `netsh interface portproxy delete v4tov4 listenaddress=127.0.0.1 listenport=25575`. The loopback rule serves clients on this Windows host.

For a **separate LAN client**, use the Windows host’s LAN IPv4 address as the proxy listen address and as the Minecraft destination. In elevated PowerShell, allow the chosen host port on the private network with `New-NetFirewallRule -DisplayName "KousakaMC LAN" -Direction Inbound -Action Allow -Protocol TCP -LocalPort 25575 -Profile Private -RemoteAddress LocalSubnet`. Remove it with `Remove-NetFirewallRule -DisplayName "KousakaMC LAN"` and delete the proxy using its LAN listen address. A TCP proxy can make multiple clients appear under one IP to the server. [Microsoft NAT forwarding instructions](https://learn.microsoft.com/en-us/windows/wsl/networking#accessing-a-wsl-2-distribution-from-your-local-area-network-lan)

On a private Windows LAN where the shell cannot install a persistent port-proxy rule, the included foreground relay can forward the LAN address to the working Windows localhost listener. It accepts peers in the supplied subnet. In PowerShell with Python 3.11 or later, run the following from the repository, substituting the actual Ethernet or Wi-Fi address and prefix. Ctrl+C stops the relay. Windows Firewall rules for the private profile still govern access from other machines.

```powershell
py tools/wsl_lan_relay.py 192.168.1.40/24
```

The installed Survival world uses a server-generated random seed. The fixed-seed landmarks above apply to the example profile. From Windows, connect to **127.0.0.1:25567**. The current private LAN address is **192.168.68.71:25567**. The WSL user service is `kousaka-overworld.service`. To restore the LAN relay after a Windows restart, start WSL and run the following from the repository in PowerShell. Keep the relay running and adjust the address and prefix if the Ethernet network changes.

```powershell
wsl.exe -d Ubuntu -- systemctl --user start kousaka-overworld.service
py tools/wsl_lan_relay.py 192.168.68.71/22 --listen-port 25567 --server-port 25567
```

## Survival difficulty

Set `difficulty` in server.toml and restart. The numeric choices are 0 Peaceful, 1 Easy, 2 Normal and 3 Hard. The default is Easy. Login, respawn, zombie and spider attacks, starvation and Peaceful healing have protocol tests. [Difficulty coverage](tests/difficulty-evidence.md) is partial.

## Fire spread

Set `dragon_blocks = true` to let the End dragon clear [tested building materials](tests/dragon-flight.md) in flight. This permanently removes blocks without drops. The default is off.

Set `silverfish_blocks = true` to allow idle silverfish to hide in stone, cobblestone or stone bricks and injured silverfish to release nearby occupants. This is off by default to preserve existing builds. Either setting allows players to [release a silverfish by mining its host](tests/colony.md).

The optional setting `enderman_blocks = true` allows endermen to pick up and set down [certain blocks](tests/enderman-blocks.md), including parts of player builds. The default is off. Both settings display carried blocks from existing saves.

To reproduce [original brewing stand reloads](tests/stand-evidence.md#native-countdown-on-reload), set `restart_brewing_on_load = true`. Loading a chunk restarts unfinished batches with two or more ticks left. A final tick can still complete. Leaving the option false or omitted preserves progress across restarts.

The sample configuration explicitly enables `fire_spread`. A flame can burn a nearby wooden wall and ignite TNT. Settled lava can also light nearby fuel. Before using the sample with an existing save, back up the world and inspect fireplaces or set `fire_spread = false`. Older files that omit this setting and launches without a settings file keep spread disabled. Fire can still hurt players and creatures.

## Local console and operators

Type `list`, `say <message>`, `time set <ticks>`, `time add <ticks>`, `toggledownfall`, `kick <player> [reason]` or `stop` in the server terminal. Players can use `/list`, `/help`, `/me <action>` and `/tell <player> <message>`. In Survival, `/kill` ends your own life and drops your inventory after login protection expires. Use `op <player>` and `deop <player>` to change operator privileges during play. The default operator list is empty. A kick saves the player's inventory and permits a later reconnect. The world clock resumes from the historical `Time` field in level.dat after a clean shutdown.

Set `spawn_protection = 16` in the server TOML to reserve the 33 by 33 square centered on Overworld spawn for operators. Ordinary players can still click a block outside the boundary to place into the edge. Operators can build anywhere. The example uses 16. A value of zero or an omitted setting keeps building unrestricted. If there are no operators, use `op <player>` from the local console to authorize a builder. Restart after changing the radius.

The console and operators can issue `ban <player>`, `pardon <player>`, `ban-ip <address>` and `pardon-ip <address>`. A name ban disconnects the player and an IP ban applies at the next login. Behind a TCP relay, IP bans apply to the peer address seen by the server. Commands save their records to the same TOML file used at startup.

Use `whitelist add <player>`, `whitelist remove <player>` and `whitelist list` to manage names. Membership changes affect the next login. Following 1.2.5, `whitelist on` and `whitelist off` select enforcement for the next server start. Operators may join a white-listed server. Use `whitelist reload` to apply hand-edited membership. Older TOML files infer enforcement from a nonempty list until an explicit `whitelist_enabled` setting is saved.

Run the extended multiplayer construction and smelting scenario with a recorded seed on Linux or WSL. Test servers bind ephemeral loopback ports and create fresh disposable worlds.

```bash
KOUSAKA_QA_SEED=12529 KOUSAKA_QA_TRACE=1 cargo test --locked --release build_visit -- --nocapture
```

Set `game_mode = "survival"` to run the implemented Survival subset. New Survival players start empty, can harvest supported blocks, collect drops, craft and spend inventory stacks on construction. Omit the setting to follow an existing world's GameType. New worlds default to Creative. The compatibility matrix lists Survival systems still in development.


## Replay multiplayer gameplay

With Cargo and Python 3.9 or later on the native test platform, run the courtyard, furnished house, food stand and loot recovery scenarios together. Each seed starts disposable servers, connects independent protocol players, builds across chunk boundaries, and checks late arrivals and clean restarts. The runner prints a new trace directory and the seed needed to replay a failure.

```bash
python3 tests/gameplay_soak.py --seed 20261202 --rounds 16
```

Add `--villages` to run the fixed village scenarios once before the seeded rounds. They cover a generated settlement, families, shelter at dusk and in rain, guardian behavior and an opt-in siege. Each scenario has a separate trace.

For a single focused case, use `cargo test --locked --release <test-name> -- --nocapture`. The compatibility matrix includes the command for differential tests against an operator-supplied 1.2.5 reference jar.

### Replay original animal saves

With an operator-supplied original 1.2.5 dedicated server jar, run the following command from the project root.

```bash
python3 tests/original_saves.py /local/path/to/server.jar
```

The runner creates fresh sheep, wolf, wolf-family and cat-family saves using paired protocol players on the original server. Four normally skipped Rust tests then load private copies. Add `--players` to export synthetic Survival and Creative player records and run the [offline import checks](tests/player-nbt.md#offline-import-checks) in the same session. Add `--full` to include the standard release suite. Add `--output /new/directory` to retain the generated saves locally. The default temporary directory is removed on exit. These comparisons use synthetic clients.

## License

KousakaMC is released under the [MIT License](LICENSE). Dependencies retain their own licenses. See [third-party notices](THIRD_PARTY_NOTICES.md) for the dependency inventory, research sources and distribution guidance.
