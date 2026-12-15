# KousakaMC overnight development report · December 2, 2026

Links to historical logs and captures open the [local test archive index](tests/ARTIFACTS.md). It lists the original filenames and explains how to run fresh tests. Backup identifiers refer to private operator storage.

## December 12, 05:03 Eastern · shelter, families and rivers

Build `86edb0e` is live on all three services with Ely.by. Linux and Windows each passed 649 tests, including optional fixtures. Formatting, strict Clippy and 16 extended multiplayer scenarios passed. All three processes matched the qualified binary. Verified backups of the stopped saves and previous binaries are in [Backup](tests/ARTIFACTS.md#private-backups) (`wetland-20261212-050350-vupp9wwj`).

Windows reached **127.0.0.1:25567** and **192.168.68.71:25567** and received the expected rejection of unverified sessions. A separate LAN device and a successful genuine-client login were not tested in this rollout.

Villagers can seek shelter at dusk and in rain, have children when there is housing capacity, and receive help from naturally spawned iron golems. These mechanics have focused original-server comparisons. Village layouts, pathfinding around obstacles and defense boundaries remain approximate. A full village walkthrough is still being tested.

New exploration can reveal rivers, frozen water, marsh oaks, cave springs and webbed cave-spider galleries. Changes also cover fence navigation, minecarts on bends, boat and cart collisions and dragon head contact. Dragon block removal stays disabled. Later changes, including revised lava drainage and optional sieges, are outside this build.
## December 12, 04:41 Eastern · villages, transport and exploration

Build `a9c9ccf` is running on all three services with Ely.by. Linux and Windows each passed **620 tests** including the optional import fixtures. Formatting, strict Clippy and 16 extended multiplayer scenarios across four seeds passed. The stopped-world backup and previous binaries are in [Backup](tests/ARTIFACTS.md#private-backups) (`delta-20261212-044148-irh44ua2`). All three running executables matched the qualified build.

Survival is at **127.0.0.1:25567** from Windows or **192.168.68.71:25567** on the LAN. The first check reported the Ely.by service unavailable and denied entry. On retry Windows reached both addresses and the server rejected unverified sessions. A second physical LAN device and genuine client checks are outstanding.

* Try a new coastline, mushroom island or village. Previously explored chunks keep their existing terrain. New villages can have working smithies, libraries, chapels, butcher shops and residents. Villagers use wooden doors and occupied villages can gain defenders.
* Try the same boat course straight and diagonally, then hit a solid bank at speed. Check the broken boat, salvage and where you land. Both horizontal speed components are now capped independently. Rust's measured straight crash distance was 7.95 blocks against about 7.94–8.02 in the original course. Cart slopes, webs and vehicle collisions also received changes.
* Compare a map after crossing a chunk boundary and a restart. Other changes include wild wolf defense, squid and mooshroom groups, mining and silverfish, dragon egg movement and falling, and Hard-only zombie door breaking. The live difficulty remains Easy and optional silverfish burrowing stays off.

The source tree includes additional work pending its own release checks. See [compatibility evidence](COMPATIBILITY.md) for behavior and remaining gaps.

## December 12, 03:42 Eastern · wildlife, transport and player commands

Build `c6d751e` is live on all three services. Each platform passed **562 tests** including the optional imports. Strict Clippy, formatting and all 16 multiplayer scenarios passed with seeds 121273, 1012381636, 843014227 and 1914890646. Verified copies of the stopped worlds, configurations and executables are in [Backup](tests/ARTIFACTS.md#private-backups) (`rider-20261212-034212-ghkr14jt`).

Windows reached **127.0.0.1:25567** and **192.168.68.71:25567**. Ely.by rejected unverified sessions. The LAN address was tested from Windows on the host. A second LAN machine and a genuine Minecraft client have yet to check this release.

Look for wolves in forests and taiga or ocelots in jungle. Try mining a decorative sandstone block and checking its variant. The release also changes pigman group reactions, zombie attacks on villagers, cart and boat hazards and rider exits. Try `/me waves` or `/tell YourName hello`. The Survival `/kill` command drops inventory and costs a life. Use only a disposable loadout to check the respawn screen. Newer integration changes have their own entries in the roadmap.


## December 12, 03:24 Eastern · maps, falling blocks and new jungles

Build `50f39d9` is running on all three services. Linux and Windows each passed **544 tests** with zero skips. Formatting and strict Clippy passed. All 16 extended game scenarios passed with seeds 121242, 960781361, 1651255260 and 944415115. The empty services were stopped for verified backups in [Backup](tests/ARTIFACTS.md#private-backups) (`atlas-20261212-032410-tkfzlpdo`).

Windows reached Survival at **127.0.0.1:25567** and **192.168.68.71:25567**. Both attempts rejected unverified sessions through Ely.by. A second LAN device and a genuine 1.2.5 client have yet to verify this build.

Try crafting a map, walking with it equipped, returning after reconnect, and watching sand fall onto a torch. New chunks may contain taiga or jungle terrain. Existing builds and world seeds are preserved. Iron and snow golems have new combat behavior. Enderman block edits remain disabled on these worlds. Maps still need work on water shading and other dimensions. [Falling-block comparisons](tests/falling-blocks.md) show a difference when loading an in-flight block in Java.


## December 12, 03:06 Eastern · paintings, throws, forests and transport

Build `8572faf` is running on all three servers. Windows and Linux each passed **523 tests** with no skips. Formatting, strict Clippy and 16 multiplayer scenarios passed. The first seed was 4268906880, which had previously exposed a client keepalive timeout. The [offline backup](tests/ARTIFACTS.md#private-backups) (`gallery-20261212-030641-z3_8smq_`) preserves all three worlds and previous builds. No terrain reset or authentication changes were made.

Connect to Survival from Windows at **127.0.0.1:25567** or use **192.168.68.71:25567** on the LAN. Windows reached both addresses and Ely.by refused unverified logins. A separate LAN device and genuine-client check remain outstanding.

Try crafting and hanging a painting, throwing a Survival pearl at a wall, or pushing a rider with an extending piston. This build also includes throwable eggs, snowballs and experience bottles, powered-rail corrections, tree shapes and denser forests in new chunks. Newer work including maps, taiga and jungle changes, enderman block transport and falling blocks remains in integration.

## December 12, 02:50 Eastern · natural spawning and environmental interactions

All three empty servers moved to `d26abc0`. The [offline backup](tests/ARTIFACTS.md#private-backups) (`canopy2-20261212-025044-yatm2jol`) contains the previous builds and verified copies of the existing worlds. The deployed binary starts with SHA-256 `b2d345a24469`. Windows reached **127.0.0.1:25567** and **192.168.68.71:25567** and an unverified session was refused over each route. Creative remains on 25565 and the flat Survival lab on 25566. A separate LAN machine and a genuine client have not been tested in this release.

Windows and Linux each passed **502 tests**, including the original-save fixtures. Formatting and Clippy passed. In the first longer run the final route on seed 4268906880 exposed a simulated-client timeout. Collecting nearby stacks early let both clients stop reading keepalives. Commit `d2bb43b` drains both sockets at each stop. All **16 scenarios** then passed beginning with that seed. Rebuilding after the test change gave a byte-identical server.

Try a snow golem on different ground, push a ridden vehicle by walking into it, or visit a low slime chunk in daylight. This release includes natural Overworld endermen and slimes, snow golem targeting and trails, vine growth, leaf decay flags, dead bushes, stationary piston shapes and currents. Spawn frequencies still need tuning. Later integration commits have their own release checks.

## December 12, snow, web contact and multiplayer recovery

At 02:24 Eastern all three servers were empty and moved to `d290c5c`. The [verified offline backups](tests/ARTIFACTS.md#private-backups) (`grove-20261212-022445-5x9gcq81`) include the unchanged world directories and previous binaries. Each running executable matched SHA-256 `acb08875a325e23cd3c46260eb35a24e788ac305850b2dd4bd1d375b12333a46`. Windows reached **127.0.0.1:25567** and **192.168.68.71:25567**. Both unverified sessions were denied through Ely.by. A second physical LAN machine and a genuine authenticated client remain untested on this build.

Windows and Linux each passed **483 tests** with no skips. Formatting and all-target Clippy passed. All 16 longer multiplayer runs passed from seed 121192, including four new recovery routes. A witness and collector checked nine pickups, the chest deposit and two restarts, then a new visitor verified the combined inventory.

Try placing a block directly on snow, falling into a web from a short height, and growing four jungle saplings together. The build also covers loose items in webs and lava, sliding across ice and soul sand, pushed attachments, pressure plates, direct ghast impacts, and rain damage to vulnerable mobs. See [the roadmap](ROADMAP.md) for subsequent changes still in testing.

## December 12, fishing, wetlands and creature encounters

At 02:06 Eastern the three empty servers moved to `8a8f234`. Survival uses the existing generated world at **127.0.0.1:25567** from Windows and **192.168.68.71:25567** on the host's LAN interface. Creative remains on 25565 and Survival QA on 25566. All three stopped worlds matched the [backup](tests/ARTIFACTS.md#private-backups) (`ember-20261212-020620-lm_5mmb5`). Running binaries matched SHA-256 `42908014b9aedac30cb00779b0907491f6e62d32b7e6089927422d488768ff08`. Windows reached both Survival addresses and Ely.by refused an unverified session on each. A genuine authenticated client and a separate LAN machine have not tested this build.

* New terrain can contain swamp lowlands, lilies, hanging vines, clay deposits and pumpkins. Old chunks were preserved. Check fishing, creature hooks, ladder and vine climbing, tool drops and torch, button and lever supports.
* Stair, door, cake, fence, pane and workstation collision changed. A pig can walk out when a closing plate door overlaps it. Try walking through a plate door beside an animal.
* Cave spider venom, daylight behavior, blaze volleys, ghast charge and reflected kills have reference and protocol evidence. Check ghast timing in a genuine client. Linked sign text survives reload and unsupported chains detach. Death inventory scatters. Loose stacks react to fire, lava and cactus.
* Linux and Windows passed **467 tests each** including all four original animal saves. Clippy and formatting passed. Four seeds starting at 121177 passed 12 multiplayer scenarios. Earlier failed candidates exposed a closing-door collision, environmental changes to ice, leaf and farmland test fixtures and an early spectator snapshot on Windows. All reproductions passed in this build.

See [compatibility evidence](COMPATIBILITY.md) and [remaining work](ROADMAP.md). The later commits for pressure plates, webs, surface drag, wet mobs, ghast direct damage, planted giant vines and seeded loot recovery are separate from this deployment.

## December 12, crafting, brewing and construction are live

Build `0918644` adds 43 workbench cases checked on Java, inventory repairs, furnace fuel totals, brewing transfers and splash recipes, cake sharing, milk returns, cauldrons, food effects, gates, trapdoors, slab joins, stair orientations and horizontal water currents. Rods can be cast and reeled on this build. Timed catches, mob hooks, clay beds and later collision work are in the next integration batch.

Linux and Windows each passed 419 tests with four optional save fixtures skipped. The previous Windows build exposed an observer waiting on chat before both hulls had arrived. The fixed test waits for the matching spawn. Seeds 121163, 829283886, 940019637 and 549477776 each passed the courtyard, house and three-restart Survival food stand. [Traces and release logs](tests/ARTIFACTS.md#2026-12-11-ocelot-lure) include the exact revision.

All three services were empty. Stopped worlds matched the [backup](tests/ARTIFACTS.md#private-backups) (`banquet-20261212-012716-2etj7szu`). The three processes matched SHA-256 `b45d091ccfedea80c0a59431083473fde20cdeddaf0bde8c79b619aa884fb1f4`. Windows reached 127.0.0.1:25567 and 192.168.68.71:25567. Both endpoints rejected an unverified Ely.by session. A second physical device and a genuine client still need checks.

Try joining two matching slabs, filling a cauldron and withdrawing three bottles, eating part of a cake while hungry and returning after reconnect. Imported brewing timers remain a known discrepancy. See [compatibility evidence](COMPATIBILITY.md) for reference trials, test coverage and uncertainties.

## December 12, meadows, furnaces and boat movement are live

Build `32d66aa` adds seeded cane and cactus (`2e778fc`), cave mushrooms (`90482fe`), mushroom plots and stew (`34be2a3`), meadow growth (`16ae29b`), grass and mycelium spread (`002b07f`), dye mixes and white wool coloring (`4c31541`). New wild plants appear in new terrain. Existing columns remain in place. The generator samples sites independently and does not reproduce original seed layouts. Brown mushrooms can differ by one level of block light.

Boat corrections include five buoyancy bands, small turn suppression and lily impact height (`6e93e19`, `58d743b`). The furnace accepts period fuels and four additional ore recipes (`2cd5b52`, `221cf3f`). In 1.2.5 a furnace consumes a lava bucket including its container. Fire spread remains disabled on these worlds.

Linux and Windows each passed 382 tests with four optional native-save fixtures skipped. On the first Windows run one two-hit combat case recorded 12 health instead of 13. Five repeats and a full rerun passed on the same executable. The follow-up test in `069990e` removes a chat round trip between strikes to keep both hits within the immunity window. All eight extended multiplayer scenarios passed using seeds 121161, 825954836, 160880227 and 3257813094.

All profiles were empty. The stopped saves matched the [backup](tests/ARTIFACTS.md#private-backups) (`shore-20261212-010622-l55bhnw0`). All three running binaries matched the [tested release](tests/ARTIFACTS.md#2026-12-11-ocelot-lure). Both Windows endpoints **127.0.0.1:25567** and **192.168.68.71:25567** reached the Overworld and rejected an unverified session through Ely.by. A separate physical LAN client remains untested.

For a genuine-client check, use bone meal on grass, shear tall grass, dye white wool and reconnect. Look for cane along new sandy shores or mushrooms on underground stone. Try a slow boat turn and watch the hull settle after you stop. Water currents, manual lily placement and the newer recipes are in the following candidate.

## December 12, difficulty, boats and desert farming are live

All three servers are running `bfd1def`. This includes boat collisions (`ac5d9a0`), selectable difficulty and starvation (`6d85645`, `bedf2c7`), skeleton arrow damage (`23cd5ba`), opt-in lava ignition (`41257fa`) and sugar cane and cactus farming (`9d3faac`). Existing saves, Easy difficulty, Ely.by and the disabled spread and spawn restrictions remain in place.

Linux and Windows each passed 358 tests, with four optional native-save fixtures skipped. Two Windows pet scenarios timed out in the first run. Both passed eleven paired repeats and the complete rerun on the same executable. All eight extended multiplayer scenarios passed with seeds 121160, 824290311, 4066277818 and 317013457.

All three profiles were empty. The stopped saves matched the [backup](tests/ARTIFACTS.md#private-backups) (`survival-20261212-004835-jo3r51n7`) and all running binaries matched the [qualified build](tests/ARTIFACTS.md#2026-12-11-ocelot-lure). The Windows host reached **127.0.0.1:25567** and **192.168.68.71:25567**. Both endpoints rejected an unverified session through Ely.by. A separate LAN device and genuine-client gameplay remain unchecked for this build.

For a client check, plant sugar cane beside water, break a lower segment and collect the falling items. Try placing a solid block beside a cactus. On open water, nudge an empty boat slowly and compare with a full-speed approach. New terrain decorations, revised buoyancy, mushroom farming and furnace changes are still in integration.

## December 12, farming, note blocks and pet detours are live

Build `a0dd37c` includes melon and pumpkin farming (`8c59a19`), note blocks (`64a0e82`), pet navigation (`7d6bc46`), local spawn permissions (`56f6801`) and opt-in fire spread (`cc24323`). All three live settings files keep spread and spawn restrictions disabled. No world was regenerated.

Linux and Windows each passed 340 tests with four optional save fixtures skipped. Eight multiplayer scenarios passed with seeds 121159, 822625786, 3676708113 and 1671181116. In a joint Survival trial a guest could plant and play music after promotion. A new visitor saw the mature melon stem and received the saved note pitch after restart.

All three servers were empty before the restart. Their stopped worlds matched the [backups](tests/ARTIFACTS.md#private-backups) (`farm-20261212-003205-un195ky0`). The running binaries matched the [tested release](tests/ARTIFACTS.md#2026-12-11-ocelot-lure). Windows reached **127.0.0.1:25567** and **192.168.68.71:25567** and received the expected Ely.by denial for an unverified session. A separate physical LAN client remains untested.

For a genuine 1.2.5 check, plant both seed types next to watered farmland with open dirt nearby. Fertilize, wait for fruit and harvest twice without breaking the stems. Place a note block on planks, tune it, then trigger it with a lever after reconnecting. Check that a tame wolf or cat follows around a three-wide two-high wall when you walk fourteen blocks away.

## December 12, pet teleportation and defense against arrows are live

Build `62d5f61` includes `b87adc5`. Standing wolves and cats can leave an enclosure when the owner gets far enough away. Wolves defend their owner against player arrows. To check with a genuine client, stand a tame pet inside a two-high pen. Walk twelve blocks away on level ground with open space nearby. Check for arrival near you, then repeat with the pet seated.

Linux and Windows each passed 321 tests with four optional saves skipped. Eight multiplayer scenarios passed across four seeds starting at 121158. All three services were empty. Stopped worlds matched the [backup](tests/ARTIFACTS.md#private-backups) (`pet-follow-20261212-001813-nfb_nf4t`), and all three running binaries matched the [verified build](tests/ARTIFACTS.md#2026-12-11-ocelot-lure). From Windows, generated Survival answered both **127.0.0.1:25567** and **192.168.68.71:25567** and rejected unverified sessions through Ely.by. A separate LAN device and genuine login remain unchecked.

Wall detours in `7d6bc46` and local spawn protection in `56f6801` passed focused tests separately and are awaiting combined release testing.

## December 12, wolf defense against mobs and assisted hunting are live

Release `f2a9b58` includes `dc84fa2`. Wolves can now defend their owner against zombies, spiders and skeletons. A standing wolf also joins a melee hunt. For a genuine-client check on generated Survival, sit your wolf before a zombie approaches. Watch whether the wolf stands when the zombie hits you and sits again when the fight ends. The correction distinguishing player arrows from melee is in a later build.

Both Linux and Windows passed 315 regular tests with four optional fixture tests skipped. Eight multiplayer scenarios passed across four seeds starting at 121157. [Release logs](tests/ARTIFACTS.md#2026-12-11-ocelot-lure)

All three services were empty before the restart. Each stopped world matched its [backup](tests/ARTIFACTS.md#private-backups) (`wolf-hunt-20261212-000424-26jmhm0f`), and the running executable hashes matched the release. Both **127.0.0.1:25567** and **192.168.68.71:25567** reached generated Survival from Windows and rejected an unjoined session through Ely.by. A separate physical LAN device and genuine client were unavailable.

## December 11, wolf defense in player fights is live

Release `1939ac8` lets tame wolves defend their owner in player melee and restores their previous posture when the opponent leaves. A standing wolf also helps if the owner attacks first. Stronger melee blows during the hurt interval apply only the additional damage. [Comparison details](COMPATIBILITY.md#wolves-in-player-fights)

Linux and Windows each passed 311 regular tests with four optional fixtures skipped. Eight multiplayer scenarios passed from seed 121156. All three servers were empty before shutdown, the stopped worlds matched their [backups](tests/ARTIFACTS.md#private-backups) (`wolf-guard-20261211-235626-bxc2zhjj`), and all running executable hashes matched the release. Windows reached **127.0.0.1:25567** and **192.168.68.71:25567** and received the expected Ely.by rejection on an unjoined session. There was no separate physical LAN or authenticated client check. [Release evidence](tests/ARTIFACTS.md#2026-12-11-ocelot-lure)

For a genuine client test with a second player, sit a tamed wolf, let the other player punch you once, then have them disconnect. Check that the wolf stands, pursues and sits again. Mob defense and assisted hunting are in later builds.

## December 11, wild ocelot approaches are live

Build `4d7111a` includes bystander selection in `cdd9feb` and close movement sensitivity. Keep raw fish selected and stand still as a wild ocelot approaches. A small step or turn can scare it away. For a genuine 1.2.5 check, try moving while the cat is distant, then again within five blocks. Turn back toward your previous facing and wait for the cat to return. [Reference comparisons](COMPATIBILITY.md#ocelot-taming-and-cat-commands)

Linux and Windows each passed 306 regular tests with four optional fixtures excluded. Two further Linux network tests in `e366c66` and `9337963` covered pitch, cumulative movements and distance. Eight multiplayer scenarios passed across four seeds starting with 121155. [Release logs](tests/ARTIFACTS.md#2026-12-11-ocelot-lure)

All three servers were empty. The stopped worlds matched their [backups](tests/ARTIFACTS.md#private-backups) (`ocelot-approach-20261211-234715-5zoswwrg`), and all running executable hashes match the release. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.71:25567**. Both routes rejected an unjoined Ely.by session. These checks originated on the Windows host. A separate LAN device and a genuine authenticated client were unavailable.

## December 11, kittens and inherited coats are live

Build `6cc32d7` lets a standing tame cat breed with another fed adult, including a seated partner. Both sitting prevents courtship. A kitten starts standing with 10 health and inherits its initiating parent's owner and coat. The original and Kousaka servers each reopened a family saved by the other. In three original mixed-owner trials and the additional network regression in `799c972`, feeding both parents did not override the initiating parent's ownership. [Kitten evidence](COMPATIBILITY.md#kitten-births)

Linux passed 303 regular tests. Windows passed 302 regular tests from the same runtime source, built before the additional mixed-owner test. Four optional fixture tests were excluded on each platform. The original cat and wolf family fixtures passed separately on Linux. All eight seeded multiplayer construction scenarios passed. [Test and reference logs](tests/ARTIFACTS.md#2026-12-11-kittens)

All three Ely.by servers stopped empty and their worlds matched the new backups. The running binaries match the release. Windows reached Survival at **127.0.0.1:25567** and **192.168.68.71:25567** and rejected an unjoined session on each route. The LAN check originated on Windows. [Stopped backups](tests/ARTIFACTS.md#private-backups) (`kittens-20261211-232924-muy35g1g`) · [Running binaries](tests/ARTIFACTS.md#2026-12-11-kittens)

For a genuine-client check, feed two tame cats raw fish while both sit. Stand one with an empty hand, watch for a kitten with that parent's coat and reconnect to check the family.

## December 11, wolf families and ocelot taming are live

The live release includes wolf breeding (`44a9961`), ocelot taming and cat commands (`8ec6043`), and the controlled piston test clock (`3aaceae`, test builds only). A wolf pup starts at 8 health. Both wolves must stand. Raw fish used to tame an approaching ocelot costs one even in Creative. Once tame, the cat keeps its coat, owner and sitting state. Kitten births are under separate qualification. [Wolf family evidence](COMPATIBILITY.md#wolf-breeding) · [Cat evidence](COMPATIBILITY.md#ocelot-taming-and-cat-commands)

Linux and Windows each passed 300 regular tests with three optional original-save fixtures excluded. Eight seeded multiplayer construction scenarios passed. Windows also passed three runs of all ten piston tests. The initial wolf-only release had one short-pulse failure. The first combined Windows run reported a stack overflow during the pigman loot test while another build targeted the same executable path. The exact cause is uncertain. A separately copied executable passed the isolated case and the full suite with the default stack. [Qualification logs](tests/ARTIFACTS.md#2026-12-11-cats)

All three Ely.by servers stopped empty. The stopped worlds matched their backups and all running binaries match the release. Windows reached Survival at **127.0.0.1:25567** and **192.168.68.71:25567** and saw an unjoined session rejected on both routes. The LAN probe ran on the Windows host. [Backups](tests/ARTIFACTS.md#private-backups) (`cats-20261211-232344-ecimuy9o`) · [Running binaries](tests/ARTIFACTS.md#2026-12-11-cats)

For genuine-client acceptance, feed meat to two standing full-health tame wolves. Check the pup after reconnecting. Hold raw fish still for a wild ocelot, feed it as it approaches, toggle the cat's sitting state with an empty hand and reconnect to check its coat. These visual checks remain open.

## December 11, wolf ownership and healing are live

Release `f3b85c6` adds bone taming, owner-only sitting commands, angry-wolf taming rejection and meat healing. Survival spends accepted bones and food; Creative preserves them. The original-server comparisons cover seven meats, three food controls, healing by another player, owner injury and a 100-wolf taming sample. Wolves tamed on either server reopened on the other with ownership intact. Network testing also exposed and fixed missing owner and health metadata updates. [Pet compatibility](COMPATIBILITY.md#wolf-taming-sitting-and-healing)

All **295 regular release tests passed on Linux and native Windows**, with two optional fixture tests excluded. The original owned-wolf fixture passed separately, as did six focused pet scenarios, Clippy and eight seeded multiplayer construction scenarios. The interrupted Windows run from the pause was retained; its complete rerun passed. [Qualification and reference evidence](tests/ARTIFACTS.md#2026-12-10-pets)

All three Ely.by services stopped empty, their worlds matched fresh backups, and their running executable hashes match the qualified build. Existing worlds and the house are preserved. Windows reached Survival at **127.0.0.1:25567** and **192.168.68.71:25567**, with an unjoined session rejected on both routes. The Ethernet address had changed, so the private LAN relay was restarted for the new address. The LAN-address test ran on Windows; a second physical LAN client remains untested. [World backups](tests/ARTIFACTS.md#private-backups) (`pets-20261211-230154-xxvvp0f8`) · [Running binaries](tests/ARTIFACTS.md#2026-12-10-pets)

For genuine-client acceptance, tame a wolf with bones, toggle sitting with an empty hand, heal an injured tame wolf with meat and reconnect. Completed wolf breeding is being qualified separately and is **not in this deployed build**. Owner defense, teleporting, more complex pet navigation and new graphical-client acceptance remain open.

## December 10, youngsters follow the herd

Release `8118014` adds a first pass at young pigs, sheep, cows, chickens and mooshrooms following nearby adults of their own species. Parents on breeding cooldown remain eligible. Eight network scenarios cover chunk crossings, both observers, wheat interruption, late arrival and clean restarts, plus controls for adult animals, different species and the observed horizontal search boundary. Original-server trials covered all five species, the 8.89/8.91-block cow boundary and a replay of Kousaka's exported penned family. Precise movement cadence, complex navigation, long-range target retention and vertical search bounds remain unfinished. [Following evidence](COMPATIBILITY.md#young-livestock-following-adults)

The reference replay also found that a closer empty-handed player prevents a farther wheat holder from attracting the animal. Kousaka now applies that rule. Three older pig scenarios needed their observers moved back; `844ebea` preserves their movement, plate, combat, metadata and restart assertions. Eleven pig-related scenarios passed, followed by the complete release suites: **289 passed on Linux and 289 on native Windows**, with one optional original-family fixture excluded on each. Clippy and eight seeded multiplayer construction scenarios passed. [Qualification logs](tests/ARTIFACTS.md#2026-12-10-following)

All three Ely.by services stopped empty. Their saved worlds matched new backups before installation, and all three running executables match the qualified binary. Windows reached Survival at **127.0.0.1:25567** and **192.168.68.65:25567**, with an unjoined session rejected on each route. This LAN-address check ran on Windows, not a second physical device. The existing worlds and house remain preserved. [World backups](tests/ARTIFACTS.md#private-backups) (`following-20261210-080850-20_a48rt`) · [Running binaries](tests/ARTIFACTS.md#2026-12-10-following)

For genuine-client acceptance, breed a pair of livestock, put the wheat away, and watch the youngster follow a wandering adult; reconnect and watch the family again. This release includes the earlier mooshroom shearing and calf dairy fixes. A new graphical-client check of following remains open.

The next pet milestone has original-server evidence committed in `43091be` and `1c7b72b`: bone taming, owner-only sitting, angry-wolf rejection, raw-pork healing and feeding readiness at full health. These pet interactions are **not implemented yet**. The native owner, sitting, health, inventory and InLove records corroborate the packet observations. Taming probability and completed pet breeding remain unverified. [Pet observations](COMPATIBILITY.md#wolf-taming-sitting-and-healing)

## December 10, mooshrooms become cows

Build `884f752` implements adult mooshroom shearing: a new ordinary cow retains the animal's health and heading, five individual red mushrooms appear, and the shears remain unworn. Calves reject shearing. The original also accepts a bucket of milk from a calf but refuses mushroom stew; Kousaka now makes the same distinction. Two network scenarios cover Survival and Creative, competing interactions, independent observers, late arrival, item collection and clean restarts. The original server reopened Kousaka's cow, calf and five mushrooms and supplied milk. Exact visual acceptance with a genuine client remains open. [Shearing evidence](COMPATIBILITY.md#mooshroom-shearing)

Linux and native Windows release suites each passed 281 tests, with the optional original-family fixture excluded. Eight seeded multiplayer construction scenarios and Clippy passed. Linux qualification exposed a creeper test reading cached health before receiving the victim's death update. Test commit `a91c17e` waits for that packet while retaining the death-observer and saved-crater checks; the corrected case passed on both platforms and the complete Linux suite passed again. The seven boat scenarios also passed again. [Qualification and reference logs](tests/ARTIFACTS.md#2026-12-10-shearing)

All three services stopped empty, and their world copies matched fresh backups before installation. Their running binaries match the qualified release. Windows reached Survival at **127.0.0.1:25567** and **192.168.68.65:25567**; Ely.by rejected an unjoined session on both routes. The LAN-address check originated on Windows, without a second physical device. Existing worlds and the house are preserved. [Backups](tests/ARTIFACTS.md#private-backups) (`shearing-20261210-074447-81j2tuav`) · [Running binaries](tests/ARTIFACTS.md#2026-12-10-shearing)

For a genuine-client check, shear an adult mooshroom, collect five mushrooms, milk the resulting cow and reconnect. Young-animal following, pet breeding and more complex mating navigation remain unfinished; original-server following observations are underway.

## December 10, persistent livestock families

Build `48eff01` adds wheat breeding for pigs, sheep, cows, chickens and mooshrooms. Survival spends wheat; Creative keeps it. Ready parents approach each other, produce one young animal and enter a five-minute cooldown. Sheep offspring inherit a parent's fleece color. Feeding state, both parents and offspring use native Anvil records, with atomic inventory/feeding and family commits. Readiness expires after 30 seconds or cancels on damage. Eight network ranch scenarios cover both observers, late arrival, costs, interruption and restarts before mating and after birth. The original server resumed Kousaka's fed pair and completed family; Kousaka also reopened the reference server's family. [Breeding evidence](COMPATIBILITY.md#livestock-breeding)

The full Linux release and native Windows release suites passed 279 tests each. The optional original-family fixture test passed separately on Linux. Eight seeded multiplayer construction scenarios and Clippy passed. Two test-client defects surfaced during validation: a stationary shepherd tried to shear a sheep that had wandered beyond six-block reach, and the sailor imposed a wall-clock distance bound during concurrent Windows tests. `d6800bf` makes the shepherd follow the grown sheep on a pasture that isolates natural aging; `22af4fd` keeps the sailor steering until impact. The seven boat scenarios passed again, including the crash, five salvage items, observers and restart. Vehicle physics was unchanged. [Qualification logs](tests/ARTIFACTS.md#2026-12-10-breeding)

All three services stopped empty and their saved worlds matched fresh backups before deployment. Their running executables match the qualified binary. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.65:25567**, with Ely.by rejecting an unjoined session on both routes. This LAN-address check used the Windows host, not a second physical device. The existing worlds and house are preserved. [Stopped world backups](tests/ARTIFACTS.md#private-backups) (`breeding-20261210-071751-mp06o_bb`) · [Running binaries](tests/ARTIFACTS.md#2026-12-10-breeding)

For genuine-client acceptance, feed wheat to two nearby adult livestock, watch for the young animal, and reconnect to check the family and spent wheat. For differently colored sheep, expect one parent's color. This milestone has network and reference verification; a new graphical-client check remains open. Young animals following adults, tame pet breeding and more complex mating navigation remain unfinished. The next mooshroom-shearing reference trials are also recorded: adults become cows, retain remaining health and yield five red mushrooms without wearing the shears; calves reject shearing. That transformation is not implemented yet. [Next interaction evidence](COMPATIBILITY.md#mooshroom-shearing)

## December 10, lambs grow up

Build `3dfb0dc` advances native animal ages toward adulthood or the end of their breeding cooldown. Sheep grazing also adds 1,200 ticks of growth, capped at adulthood. Two original-server observers measured both age directions and the grazing bonus. Two network scenarios cover a lamb maturing after restart and a grazing lamb reaching adulthood while its neighbor on stone remains young. Both players can shear the newly grown sheep. Breeding and inherited colors remain unfinished; genuine-client visual acceptance of maturation remains open. [Growth evidence](COMPATIBILITY.md#growing-lambs)

All 271 tests passed on Linux release and native Windows release, Clippy passed, and eight seeded multiplayer construction scenarios passed. All three Ely.by services stopped empty, their world backups matched byte for byte, and the qualified binary is now running on each. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.65:25567**; both routes rejected an unjoined Ely.by session. The LAN-address check originated on Windows, without a second physical LAN client. The existing worlds and house are preserved. [Stopped backups](tests/ARTIFACTS.md#private-backups) (`maturation-20261210-064208-1ap978du`) · [Release and reference logs](tests/ARTIFACTS.md#2026-12-10-maturation)

## December 10, grazing and a second fleece

Build `5debdea` lets sheep eat grass blocks or tall grass and regrow their existing fleece color. The eaten block and regrown fleece are saved together. Two Survival players sheared a cyan sheep, watched its grazing animation and block effects, restarted, and harvested a second fleece. A separate trial removed the pasture during chewing and confirmed that the sheep stayed shorn after restart. The original-server players observed both food types and the interrupted meal. [Grazing compatibility](COMPATIBILITY.md#grazing-and-fleece-regrowth) · [Original interruption](tests/ARTIFACTS.md#2026-12-10-fleece)

Lamb maturation, the growth benefit from eating, breeding and inherited fleece colors remain unfinished. The grazing selection rates still need a statistical reference comparison. A genuine-client visual check of sheep grazing remains open. To check it, shear a sheep on a grassy pasture and watch for the head-lowering animation, a patch of dirt and regrown wool of the same color.

The complete Linux release and native Windows release suites each passed 269 tests. Eight seeded multiplayer construction scenarios passed. The three services stopped empty and their saves matched the backups before deployment. Windows reached Ely.by verification on **127.0.0.1:25567** and **192.168.68.65:25567**. The LAN check ran on the Windows host. [World backups](tests/ARTIFACTS.md#private-backups) (`sheep-pasture-20261210-063159-x_sd863s`) · [Release checks](tests/ARTIFACTS.md#2026-12-10-fleece)

## December 10, how fast a boat reaches the bank

Build `eb3abdd` restores historical acceleration under ordinary player steering. A timed 24.75-block pond crossing with the forward input measured on a genuine client took 7.95 seconds on the original and 7.93 on Kousaka. The previous live build reached the wall more slowly and stopped intact. A genuine 1.2.5 client also boarded and crashed on each server. An independent shore observer recorded three planks and two sticks at X 40.25 in both trials. A seven-boat wall test confirmed that a 0.200-block-per-tick approach survives and a 0.201 approach breaks. For a live check, give the boat room to accelerate on open water and then steer straight into a solid bank. [Boat measurements](COMPATIBILITY.md#boats) · [Gameplay traces and graphical trial](tests/ARTIFACTS.md#2026-12-10-boat-speed)

This release also includes sheep dye and shears from `99f1ff6`. Two players raced to shear one sheep, collected its colored wool and returned to the same pen after restart. The original server reopened Kousaka’s shorn adult and dyed lamb. Grazing and fleece regrowth are still under development. [Sheep evidence](COMPATIBILITY.md#sheep-dye-and-shears)

All 266 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer house and courtyard scenarios passed. All three Ely.by services were empty when stopped, and each save matched its backup before deployment. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.65:25567**. An unjoined session received the expected Ely.by rejection on both routes. The LAN check originated on the Windows host. [Stopped world backups](tests/ARTIFACTS.md#private-backups) (`boat-speed-20261210-062239-0my75w_s`) · [Course comparison](tests/ARTIFACTS.md#2026-12-10-boat-speed)

## December 10, boat steering and local moderation

Generated Survival is running build `d903dc1`. Boat movement and heading now travel together, and operators can manage local bans, operator status and whitelist membership during play. The original-server trials covered boat turns and admission changes, including a banned player reconnecting with different capitalization. The boat regression checked the rider, a shore observer and a late arrival. For a genuine-client check, board a boat, steer through a right-angle turn and watch the hull from third person. [Boat comparison](COMPATIBILITY.md#boats) · [Moderation trials](tests/reference_admin.py)

The release passed 263 Linux tests in debug and release and eight seeded multiplayer construction scenarios. One Windows lava test observed a point of natural healing during its final swim. Test revision `844a938` gives the swimmer 17 food, and the focused test passes on Linux and Windows. All three services stopped empty. Each saved world matched its backup, including the Creative house and the randomly seeded Survival world. Windows reached Ely.by verification on **127.0.0.1:25567** and **192.168.68.65:25567**. The LAN probe ran on the Windows host. [Stopped backups](tests/ARTIFACTS.md#private-backups) (`local-admin-20261210-055637-0wa5ihh_`) · [Release evidence](tests/ARTIFACTS.md#2026-12-10-local-admin)

## December 4, fresh Survival world

Generated Survival on port 25567 now runs build `6e080e7`, including shovel harvesting and light-driven thawing. The release passed 259 tests each on Linux debug, Linux release and native Windows release, plus eight seeded multiplayer runs. The service stopped with zero players. Its former world, player records, configuration and executable are in the verified backup. [Backup](tests/ARTIFACTS.md#private-backups) (`survival-before-fresh-20261204-015215-xg5jlzpm`) · [Release checks](tests/ARTIFACTS.md#2026-12-03-thaw)

The installed profile now lets the server choose its seed. The new level opened in Survival with an empty player directory and a different seed from the previous world. Windows reached both **127.0.0.1:25567** and the current Ethernet relay at **192.168.68.50:25567**. Ely.by rejected an unjoined session on both paths. The LAN probe ran on the Windows host.

## December 3, snowy terrain and frozen ponds

Build `8f7256c` went live at 15:13 Eastern. The generated Survival Overworld now includes snowy hills and ice plains. Walk west of spawn to **X -272, Z -16** for a frozen cove. Two hikers reached it on a copy of the deployed world and found their location and the ice intact after restarting. A genuine 1.2.5 client showed the snowbank and a cobblestone marker on a separately generated coast. The original server reopened that coast and both players removed the marker. Original wet and clear trials also established how snow collects and pond edges freeze during play. [Original comparisons and genuine-client coverage](COMPATIBILITY.md#snowfall-and-pond-ice)

The full release passed **256 tests each** on Linux debug, Linux release and native Windows release, plus eight seeded multiplayer construction runs. During qualification one hunter missed a free-roaming chicken, and a rail observer checked the ground before receiving the water packet. A pen gave both hunters a reproducible shot. Both track builders now wait for the block update as well as the item. All three Ely.by services were empty during deployment. Each save, including the Creative house, matched its stopped backup byte for byte. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.68:25567**. The LAN test originated on the host. [Build results](tests/ARTIFACTS.md#2026-12-03-cold-terrain) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-cold-terrain-Gwu6GS0m`)

## December 3, livestock standing in fire

Build `c325868` went live at 14:51 Eastern. An exposed cow in rain lost health while standing in a fire. Under glass it continued burning after the keepers extinguished the fire block. Kousaka reopened a burning cow saved by the original 1.2.5 server, and a network player collected its cooked beef in front of a witness. [Original trials and TCP regressions](COMPATIBILITY.md#livestock-standing-in-fire)

All 250 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer construction runs passed. All three Ely.by servers were empty for deployment and their saves matched the stopped backups. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.68:25567**. The Creative house is on **25565** and flat Survival on **25566**. The LAN check originated on the Windows host. [Release checks](tests/ARTIFACTS.md#2026-12-03-mob-fire) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-mob-fire-caPmp8An`)

## December 3, lightning injuries and fires

Build `9a10b32` went live at 14:41 Eastern. A strike can injure nearby players and livestock more than once and kindle the grass beneath it. The rain extinguishes exposed fire. An unarmored player lost five health, a player in iron lost two, and a player who drank Fire Resistance stayed at full health. A genuine 1.2.5 client under glass showed seven and a half hearts. Two field observers saw a fire resume after a clean restart and then extinguish. [Storm trials and genuine-client screenshots](COMPATIBILITY.md#storm-damage-fire-and-shelter)

All 247 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer construction runs passed. All three Ely.by services were empty for deployment, and their saves matched their stopped backups byte for byte. Windows reached generated Survival at **127.0.0.1:25567** and the host LAN endpoint **192.168.68.68:25567**. The Creative house remains on **25565**. An independent physical LAN device remains untested. [Release checks](tests/ARTIFACTS.md#2026-12-03-storm-damage) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-storm-damage-ycZw7c2R`)

## December 3, lightning and charged creepers

Build `44faee5` went live at 14:24 Eastern. Thunderstorms can strike a field or the top of a structure. Nearby pigs turn into zombie pigmen and creepers become charged. The original server reopened a creeper charged on Kousaka and both players saw its strength-6 explosion. An ordinary creeper measured 3. A genuine 1.2.5 player saw lightning strike the glass tower built by the automated players. Direct lightning injury and ignition remain in development. [Gameplay and original-server measurements](COMPATIBILITY.md#lightning-and-charged-creepers) · [Client screenshot](tests/ARTIFACTS.md#2026-12-03-lightning)

All 243 tests passed independently on Linux debug, Linux release and native Windows release. Eight seeded multiplayer construction runs passed. All three Ely.by servers were empty before deployment, and their saves matched the stopped backups, including the Creative house. Generated Survival is **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the LAN. The Creative house is on **25565**. Windows reached the loopback and host LAN addresses. Testing from a second physical LAN device remains open. [Release checks](tests/ARTIFACTS.md#2026-12-03-lightning) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-lightning-ahEbHH1t`)

## December 3, rain shelter and field irrigation

Build `908359e` went live at 14:15 Eastern. Rain waters exposed plains farmland and puts out burning players and mobs. Glass shelters a player from rain even though it admits sunlight. Two farmers opened a hole in a greenhouse and returned after restart to find moisture beneath it. A genuine Survival client walked out from under glass and saw the fire overlay clear. The original-server trials included four zombie pens, 64 planted cells and an uncovered lower slab on which a player continued burning. [Shelter comparisons and genuine-client screenshots](COMPATIBILITY.md#rain-exposure-shelter-and-farmland)

Release testing caught delayed simulation ticks advancing newly toggled weather. The server now accounts for elapsed ticks before an operator changes the weather or sleepers clear it. All 241 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer construction runs. The three Ely.by servers were empty for deployment. All three worlds, including the Creative house, matched their stopped backups. Windows reached **127.0.0.1:25567** and **192.168.68.68:25567** for generated Survival. Creative remains on **25565** and flat Survival QA on **25566**. A second physical LAN device has yet to be tested. [Release results](tests/ARTIFACTS.md#2026-12-03-shelter) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-shelter-9FhKfdzL`)

## December 3, rain and thunderstorms

Build `e7c7202` went live at 14:00 Eastern. Rain now begins and clears during play, persists across clean restarts and appears on joining an already wet world. Operators can use `/toggledownfall`. Two players can sleep through a daytime thunderstorm or an ordinary rainy night. A genuine 1.2.5 client showed rain on arrival and clear skies from the same position after the console toggle. The original server reopened a Kousaka wet save. [Weather measurements and screenshots](COMPATIBILITY.md#overworld-weather-and-sleep)

The Windows suite caught a returning test client reaching the server before its first connection had finished logging out. The client now sends the period logout packet and waits for the server to close the connection. All 236 tests subsequently passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer construction runs passed. The three Ely.by servers were empty for deployment and all three saves matched their stopped backups. Windows reached the loopback and host LAN endpoints. An independent physical LAN device remains untested. Generated Survival is **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. [Release logs](tests/ARTIFACTS.md#2026-12-03-rain) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-rain-aU5kBgwd`)

## December 3, jukeboxes and skeleton-earned records

Build `9942f5a` went live at 13:43 Eastern. A Survival player can now draw a skeleton's fire through a creeper and recover a music disc. Two original-server players saw one disc apiece from 92 skeleton kills and none from a direct player kill. On Kousaka a second player collected the record, rejoined after a restart and played it for both listeners. All eleven period discs play, jukeboxes preserve their contents, and the original and Kousaka each recovered a record saved by the other. A genuine 1.2.5 client displayed “Now playing: C418 - 13” after reinserting the original's disc. [Record trials and client screenshots](COMPATIBILITY.md#music-discs-and-jukeboxes)

All 233 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer construction scenarios. All three Ely.by servers were empty when the deployment began. Each world, including the Creative house, matched its stopped backup byte for byte. Windows reached loopback and the host LAN address. A second physical LAN device remains untested. Generated Survival is **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. To try the music in the genuine client, put a disc in a jukebox while another player stands nearby, then eject and recover it. [Release checks](tests/ARTIFACTS.md#2026-12-03-records) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-records-RVFNqp95`)

## December 3, rare equipment

Build `49f070c` went live at 13:27 Eastern. Skeletons can drop ordinary and enchanted bows, zombies can drop four kinds of iron equipment or materials, and zombie pigmen can drop gold swords and ingots. A hunter and collector on the original server recorded 883 completed kills. Both servers reopened a bow saved by the other. A Kousaka archer recovered the original bow, restarted and shot another player with it. A genuine Minecraft 1.2.5 client displayed the recovered bow's Power I tooltip. The relative odds and additional pigman equipment still need comparison. Two clients also exposed an item appearing at different initial heights when gravity moved it between their polls. They now see the same release position. [Hunts, restart checks and screenshots](COMPATIBILITY.md#rare-equipment-from-mobs)

All 228 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer construction scenarios. All three Ely.by servers were empty during deployment, and every world matched its stopped backup. Windows reached both loopback and the host's LAN address. Generated Survival is **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. In generated Survival, hover over a bow dropped by a skeleton to check its enchantments. [Release results](tests/ARTIFACTS.md#2026-12-03-loot) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-loot-0DVz7OHH`)

## December 3, sprint knockback and falling criticals

Build `a5eb7ca` went live at 13:14 Eastern. Sprinting into a successful melee hit pushes the target farther. A hit during the target's hurt interval preserves the sprint and the weapon's durability. A descending strike can deal critical damage. A genuine 1.2.5 Survival player jumped off a pen rim, hit a pig with an unenchanted iron sword and saw the critical particles. On the original server, rising, blindness, water and a ladder suppressed that effect. A stationary target took the same Knockback II impulse on both servers. Exact timing for a freshly moving victim still varies on the original. [Client screenshots, original comparisons and network trials](COMPATIBILITY.md#original-server-sprint-and-falling-strike-measurements)

All 224 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer construction scenarios. All three services use Ely.by. Their empty worlds matched the stopped backups byte for byte. The Windows host reached loopback and the LAN address through WSL forwarding. A second physical LAN device remains untested for this release. Generated Survival is **127.0.0.1:25567** on Windows and **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. To try the new combat in flat QA, compare a standing hit, a double-tap-forward sprint hit and a hit on the descending half of a jump. [Release results](tests/ARTIFACTS.md#2026-12-03-duels) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-duels-1LML600v`)

## December 3, boats

Build `a8d2486` went live at 12:52 Eastern with Ely.by enabled. Players can craft a five-plank boat, launch it, board, steer, dismount and recover three planks and two sticks from a broken hull. A genuine Minecraft 1.2.5 client sailed an original-server boat across a chunk boundary on Kousaka. Three independent network clients observed a high-speed wreck at X 40.25, the same shoreline contact as the original server. Both servers reopened a boat saved by the other. Water currents, boat-to-boat collisions and precise buoyancy and turning remain open. [Boat comparisons and screenshots](COMPATIBILITY.md#boats)

All 218 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer house and courtyard scenarios passed. All three world directories matched their stopped backups, including the Creative house. The Windows host reached the loopback and LAN endpoints and Ely.by rejected an unjoined challenge. A second physical LAN device remains untested. Play generated Survival at **127.0.0.1:25567** on Windows or **192.168.68.68:25567** from the LAN. The Creative house is on **25565**. For a client test, craft a boat with five planks, launch it from a shore, turn across open water, and compare a slow landing with a fast one. [Release results](tests/ARTIFACTS.md#2026-12-03-boats) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-boats-yMj4sfPT`)

## December 3, minecart collisions

Build `5d564f9` went live at 12:39 Eastern on all three Ely.by servers. A furnace cart can push an occupied coach or a loaded wagon across chunks. Two opposing engines hold their spacing. An ordinary cart launched by powered rails can keep a wagon moving after both leave the powered track. Two players unloaded all 23 wool from a moving original-server freight save after Kousaka resumed it. The original also resumed a Kousaka train. A genuine Minecraft 1.2.5 player fueled an engine and watched it push the empty coach while the cart on a parallel line stayed parked. Curved and mixed-grade impacts still need comparisons. [Comparison and screenshots](COMPATIBILITY.md#cart-collisions)

All 213 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer construction scenarios passed. All three saves matched their stopped backups byte for byte, including the Creative house. The Windows host reached its loopback and LAN endpoints through the existing forwarding, and Ely.by rejected an unjoined session. Generated Survival is at **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. To try a train in QA, place an empty cart three blocks ahead of a furnace cart on a straight. Stand behind the furnace cart and right-click it with coal. [Full verification](tests/ARTIFACTS.md#2026-12-03-trains) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-trains-xbtifEBh`)

## December 3, freight trains

The three Ely.by-enabled services are running build `398de99`, deployed at 12:22 Eastern. Storage carts now carry a shared 27-slot inventory along with their position and motion. An automated Survival crew loaded a train, watched it depart, restarted it and verified that two attempts to take its last stack had exactly one winner. The original and Kousaka each opened a loaded cart saved by the other. A genuine Minecraft 1.2.5 client shift-clicked 45 blue wool from an original-server cart into its hotbar. [Cargo and cursor evidence](COMPATIBILITY.md#storage-minecarts)

All 208 tests passed on Linux debug, Linux release and native Windows release. Eight seeded house and courtyard scenarios passed. Every deployed save matched its stopped backup. The Windows host reached all services through the existing forwarding and the Ely.by check rejected an unjoined session. For a client check, craft a chest directly above a minecart, place it and try carrying supplies between two stops. Generated Survival is available at **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the LAN. The Creative house is on port **25565**. [Complete verification](tests/ARTIFACTS.md#2026-12-03-freight) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-freight-H5ItfIAa`)

## December 3, furnace minecarts

Build `47dc99e` went live at 12:14 Eastern. A genuine Minecraft 1.2.5 player placed a furnace cart, used coal and saw it depart smoking. Two automated Survival players supplied charcoal, followed an engine across a chunk boundary, restarted while it was moving and salvaged the separate cart and furnace. Each server resumed an engine saved by the other. [Reference trials and genuine client screenshots](COMPATIBILITY.md#furnace-minecarts)

All 205 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. Every live world matched its stopped backup, including the Creative house. The Windows host reached loopback and its LAN address with Ely.by enabled. To try the engine in flat QA on port **25566**, stand behind it on a straight rail and right-click with coal. [Full regression and deployment results](tests/ARTIFACTS.md#2026-12-03-locomotives) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-locomotives-6O6Car8g`)

## December 3, passenger trains and detector rails

Build `caa697a` went live at 12:04 Eastern. A genuine 1.2.5 passenger rode across a chunk boundary while another connected player operated the departure lever. The original ran the same Kousaka station, and the two saved carts stopped within one millionth of a block of each other. A Kousaka Survival crew recovered a cart and operated a detector from the original server’s save. Riders, distant observers and reconnecting players have separate regression checks. [Original, genuine and network comparisons](COMPATIBILITY.md#minecarts-and-detector-rails)

All 201 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. All three live worlds matched their stopped backups. Windows reached the Ely.by-enabled services through loopback and the host’s LAN address. In flat Survival QA on port **25566**, try building a station with a stone end stop, powered rail, lever and an unpowered rail for braking. Right-click once to board and again to get out. [Full regression and deployment logs](tests/ARTIFACTS.md#2026-12-03-railcars) · [Stopped world backups](tests/ARTIFACTS.md#private-backups) (`pre-railcars-YHk20E8j`)

## December 3, railway construction

Build `633a740` went live at 11:38 Eastern. Players can build a junction, throw its lever, run powered track across chunk boundaries and recover rails when their supports break or water washes over them. A genuine 1.2.5 client watched the eastern arm switch between its north and south approaches. Each server reopened and operated a junction saved by the other. The deployed build includes the three track recipes and the empty minecart recipe. Usable minecarts and detector activation are in development. [Gameplay, reference and graphical checks](COMPATIBILITY.md#rails-and-junctions)

All 195 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. The three live saves matched their stopped backups. Windows reached the Ely.by-enabled servers via loopback and the host’s LAN address. For a client check in flat QA on port **25566**, lay three arms of an ordinary T-junction first, place its center last and toggle a lever beside the center. [Suite and deployment](tests/ARTIFACTS.md#2026-12-03-railway) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-railway-A0qzQdSz`)

## December 3, piston contact with players, mobs and items

Revision `321d322` went live at 11:33 Eastern. The original and Kousaka pushed the same genuine 1.2.5 client from X 15.5 to 16.625 and saved the same coordinates. Network players also tried a wall, an upward stroke, standing atop a sliding payload, a pig and loose wool crossing a chunk boundary. A late observer and returning players saw the new positions. [Original and multiplayer measurements](COMPATIBILITY.md#piston-contact-with-entities)

The full regression run exposed a villager stopping on an exact block edge and a client test waiting for an extra movement packet after a stationary rider had already appeared. The walking collision and observer checks are corrected. All 188 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. All three saves matched their stopped backups. Ely.by rejected an unjoined session, and Windows reached the servers on loopback and its LAN address. For a client check, stand in front of a horizontal piston in flat QA on port **25566**, switch it and reconnect. [Suite and connectivity](tests/ARTIFACTS.md#2026-12-03-riderwatch) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-riderwatch-Kps4avkm`)

## December 3, dispensers

Dispensers went live at 11:12 Eastern on revision `ee780a7`. Two players stocked and fired a shared dispenser across a chunk boundary. The original server and Kousaka each resumed a pending shot saved by the other. A genuine 1.2.5 client loaded blue wool, watched one piece leave the machine and found the other in its inventory. The Windows run caught two viewers receiving different launch positions for the same item. They now receive the same initial position and velocity. [Dispenser comparisons and six multiplayer scenarios](COMPATIBILITY.md#dispensers)

All 184 tests passed on Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. All three live saves matched the backups taken with the servers stopped. Windows reached the services on loopback and through the host’s LAN address. Ely.by rejected an unjoined session. Generated Survival is **127.0.0.1:25567** from Windows and **192.168.68.68:25567** on the LAN. The Creative house is on **25565** and flat Survival QA is on **25566**. A separate physical LAN client remains untested for this build. [Suite and deployment](tests/ARTIFACTS.md#2026-12-03-stockroom) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-stockroom-QESdB8JD`)

## December 3, pistons

Normal and sticky pistons went live at 10:45 Eastern on build `09e0bbf`. Two builders crafted the pistons and operated a wool press across a chunk boundary. Both servers resumed a moving piston saved by the other. A genuine 1.2.5 client exposed a brief disappearance of the wool on retraction. Removing a redundant air update restored continuous movement in a repeat comparison with the same client on the original server. Pushing players and mobs remains open. [Piston evidence](COMPATIBILITY.md#normal-and-sticky-pistons)

All 178 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. An earlier Windows run timed out while the armor test waited for a second health packet. The test now uses the health received alongside the hit. All three servers were empty at deployment, and their saves matched their stopped backups. Windows reached the services through the existing forwarding and the unjoined Ely.by session was rejected. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. A genuine-client check is to run a sticky piston against a colored block in flat QA on port **25566**. [Deployment and suite](tests/ARTIFACTS.md#2026-12-03-pistoncheck) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-pistoncheck-qtzqnScu`)

## December 3, TNT

Revision `b9ebb42` went live at 10:23 Eastern. Players can craft TNT, recover an unprimed block, light it with flint and steel or redstone and trigger a chain across chunk borders. Submerged TNT preserved the floor in both servers. A genuine 1.2.5 client clicked the quarry lever and saw three charges clear the site to bedrock. Two network players on Kousaka resumed a fuse from an original server save. The original also reopened Kousaka's fuse and primed the neighboring blocks. A Flame arrow lodged in TNT on both servers. [Timed trials, saved entities and genuine-client screenshots](COMPATIBILITY.md#primed-tnt)

All 172 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. All three deployed worlds matched their stopped backups. Windows reached the Ely.by-enabled services through loopback and its LAN-facing address. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. For a client check, use the flat QA world on port **25566** and compare a dry charge with one submerged in water. [Suite and deployment](tests/ARTIFACTS.md#2026-12-03-primed) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-primed-mAGWGVny`)

## December 3, redstone circuits

Revision `b2ca1d5` went live at 10:10 Eastern. Players can now craft torch inverters and repeaters, set all four delays, run dust up and down solid steps and operate lamps across chunk boundaries. An eighth rapid switch-off burned out a torch in both servers. A brief pulse into a fourth-delay repeater produced a full-length output pulse. Two original clients opened the Kousaka-built save and operated its circuit. A genuine graphical client also clicked the lever and saw the dust, repeater and lamp go dark and light again. [Measurements, network trials and screenshots](COMPATIBILITY.md#redstone-torches-repeaters-and-wire-steps)

All 167 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. All three deployed worlds matched their stopped backups, and Windows connected through loopback and its LAN-facing address with Ely.by enabled. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. To try the new behavior, build a wire up one block and place stone above the lower wire. The lamp should go out. Replacing that stone with glass should restore it. [Suite and deployment](tests/ARTIFACTS.md#2026-12-03-circuits) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-circuits-2JCjkTxA`)

## December 3, protective armor enchantments and underwater play

Revision `35a7ace` went live at 10:05 Eastern with protective enchantments from `ac8bf78`. Protection, Fire Protection, Blast Protection, Projectile Protection and Feather Falling now affect their respective damage sources. Respiration preserves air longer, and Aqua Affinity restores mining speed while standing underwater. The original seabed trials measured 1.45 seconds to mine stone with an ordinary helmet and 0.34 seconds with Aqua Affinity. Both servers also applied an additional penalty while floating. A genuine client broke submerged stone with a 0.46-second click while wearing the enchanted helmet. [Armor comparisons and graphical evidence](COMPATIBILITY.md#protective-enchantments-and-underwater-tools)

All 163 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. The full run exposed two assumptions in the automated players. Standing players now report contact with the floor after login, and quarry miners inspect the receiving inventory before trading a pick because collected cobblestone can occupy the next slot. All three worlds matched their stopped backups. Windows connected through loopback and the LAN-facing address with Ely.by enabled. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. A genuine-client check is to mine the same submerged stone while standing on the bottom, then while swimming, with and without Aqua Affinity. [Suite and deployment](tests/ARTIFACTS.md#2026-12-03-wardverified) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-wardverified-vWLGMkNf`)

## December 3, armor and equipment

Revision `d6f9fb1` went live at 09:47 Eastern with armor from `5b718d9`. Five material sets now have crafting, damage reduction, durability, breakage and multiplayer equipment updates. A genuine client equipped full diamond armor and swapped its helmet for a pumpkin. The original confirmed that falls bypass plain armor, and that the final grounded movement packet contributes no distance to a fall. Two respawn tests had used a fourteen-block final movement packet. They now send a full descent, and both the camera-floor and bed-respawn checks pass. [Crafting, combat, reference and genuine-client evidence](COMPATIBILITY.md#armor-and-worn-equipment)

All 158 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. Each of the three live worlds matched its stopped backup, and the Windows loopback and LAN-facing probes passed with Ely.by enabled. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. A genuine-client check is to make a chestplate, equip it in the inventory, take a hit and trade it through a chest. [Deployment and suite results](tests/ARTIFACTS.md#2026-12-03-armorfalls) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-armorfalls-H25Z2QEk`)

## December 3, enchanted melee weapons

Revision `b650a7c` went live at 09:27 Eastern. Melee material damage, Sharpness, Smite, Bane, Knockback, Fire Aspect and common Looting drops now affect play. Two original players supplied damage, velocity and loot comparisons. A genuine client visibly ignited a cow, saw the blue hit particles and collected four steak and three leather. [Duel, hunting, restart and original-server evidence](COMPATIBILITY.md#enchanted-melee-weapons)

All 153 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. The three deployed saves matched their stopped backups and Windows confirmed all three listening services with Ely.by authentication. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. A genuine-client check is to hunt a spider and a zombie with the same Smite sword, then compare the visible hit particles. [Deployment and regression evidence](tests/ARTIFACTS.md#2026-12-03-melee) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-melee-o0LHTTH0`)

## December 3, Nether wart reference correction

The original-server comparison had staged both gardens in dimension 0. After checking the dimension on each login, two observers saw 67 of 1,024 wart plants advance in the Nether over 45 seconds. Rejoining showed 69. The identical Overworld garden had zero changes. This confirms the dimension rule already running on Kousaka. [Corrected trials](COMPATIBILITY.md#nether-fortresses-and-wart)

## December 3, enchanted bows

Revision `1d14266` went live at 09:18 Eastern with Power, Punch, Flame and Infinity from `3b3324a`. A genuine client exposed an arrow lodging inside a wall. After correction, the flame remained visible when the player approached, and both servers saved the arrow two position units in front of the wall. Two hunters also found cooked chicken after rejoining a hunt interrupted by a restart. [Range trials, original imports and screenshots](COMPATIBILITY.md#enchanted-bows)

All 149 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. The debug suite initially caught two garden observers sampling different growth stages. The revised check requires both to receive every stage already seen by either, then verifies those stages again after restart. All three deployed worlds matched their stopped backups. The certified executables passed the Windows loopback and LAN-address probes with Ely.by enabled. The generated Survival address is **127.0.0.1:25567** from Windows or **192.168.68.68:25567** over the LAN. A genuine-client check is to shoot a Flame bow at a wall, approach it and have a second player shoot from a different angle. [Complete verification and deployment](tests/ARTIFACTS.md#2026-12-03-bowverified) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-bowverified-Ne84HiYR`)

## December 3, enchanted tools

Revision `d4154d3` went live at 08:56 Eastern with the mining implementation from `38f7cdc`. Efficiency, Fortune, Silk Touch and Unbreaking now affect mining. The full suite found that an early digging finish must also send the standing block back to the digger. The original confirmed this with a log, then both players saw it break about three seconds later. A genuine client mined and collected obsidian in a 3.22-second swing with Efficiency IV. [Mining evidence](COMPATIBILITY.md#enchanted-mining-tools) · [Early-finish comparison](tests/ARTIFACTS.md#2026-12-03-enchanted-tools)

All 145 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. A running-binary check initially raced service startup. All three running executables subsequently matched the certified binary, and the worlds matched their stopped backups. Windows loopback and LAN-address checks passed with Ely.by enabled. Generated Survival is **127.0.0.1:25567** or **192.168.68.68:25567**. A client check is to mine the same material with a plain and an enchanted pick, then trade the enchanted pick and inspect its wear. [Deployment checks](tests/ARTIFACTS.md#2026-12-03-miningfix) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-miningfix-zneFRgkB`)

## December 3, enchanting tables

Revision `e9766f2` went live at 08:35 Eastern. Players can craft paper, books, bookshelves and an enchantment table, spend levels and exchange enchanted equipment. The original server read an enchanted sword from a Kousaka chest. A genuine 1.2.5 client bought **Unbreaking I** for a diamond pickaxe. This release implements the table and equipment data. The effects on mining, durability, combat and armor are still in development. [Gameplay, reference comparisons and screenshots](COMPATIBILITY.md#enchanting-tables-and-bookshelves)

All 141 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. The three live worlds matched their stopped backups. From Windows, generated Survival is **127.0.0.1:25567**, or **192.168.68.68:25567** on the LAN. For a genuine client check, surround a table with two rows of bookshelves and one block of open space, enchant a tool and check its tooltip after reconnecting. [Verification and deployment](tests/ARTIFACTS.md#2026-12-03-enchanting) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-enchanting-nynugre5`)

## December 3, splash potions

Revision `6a2ac4b` went live at 08:19 Eastern with splash potions from `e86e2ef`. Three network players compared a direct hit, a nearby recipient and a player beyond the splash radius. The original server supplied duration and immunity comparisons and reloaded a projectile saved by Kousaka. Both servers lose the contents of a bottle saved in flight. A genuine 1.2.5 client threw a swiftness potion and displayed the resulting effect. [Splash tests and screenshot](COMPATIBILITY.md#splash-potions)

All 137 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. Each of the three live world directories matched its stopped backup. Windows reached the services over loopback and the host LAN address. The generated Survival world is **127.0.0.1:25567** from Windows and **192.168.68.68:25567** on the LAN. For a client check, throw a splash potion between yourself and a mob and compare the particles on both. [Deployment checks](tests/ARTIFACTS.md#2026-12-03-splashfix) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-splashfix-qqO0BzZZ`)

## December 3, drinking and dairy

Revision `76c9acf` went live at 08:04 Eastern with drinking and dairy from `3ee6376`. A genuine Survival client drank Speed II and Fire Resistance, saw both timers and cleared them with milk. Network players exercised those effects across reconnects and restarts, dueled with strength and weakness, treated poison, and filled buckets and bowls from cows and mooshrooms. On the original server, milk ended fire resistance and immediately exposed a player standing in lava to four points of damage. [Potion and dairy evidence](COMPATIBILITY.md#drinking-milk-and-potion-effects)

All 133 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. An earlier hunting replay stalled after the pig died. The spotter now identifies the dropped experience orb and watches the hunter walk over and collect it. The three saves matched their stopped backups. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.68:25567**. To try it, brew sugar into an awkward potion, drink it, open the inventory to see Speed, then use an empty bucket on a cow and drink the milk. [Verification and deployment](tests/ARTIFACTS.md#2026-12-03-potionsfix) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-potionsfix-3rHyUCzX`)

## December 3, brewing stands

Revision `108d284` went live at 07:45 Eastern. Two Survival players crafted a stand and glass bottles, filled them from a water source and brewed three healing potions together across a restart. A genuine 1.2.5 client watched the stand brew and identified the finished awkward potion. The original server completed a Kousaka-saved batch and supplied comparison results for 29 three-bottle batches. Drinking and thrown potion effects are in development. [Brewing observations and screenshots](COMPATIBILITY.md#brewing)

All 128 tests passed in Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. The Creative house and both Survival saves matched their stopped backups. Generated Survival is **127.0.0.1:25567** from Windows or **192.168.68.68:25567** through the host LAN address. The Creative house is on **25565**. For a client check, put three water bottles and one wart in a stand. After about 20 seconds, hover over a bottle, then add a glistering melon to brew healing potions. [Verification and deployment](tests/ARTIFACTS.md#2026-12-03-brewing) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-brewing-l4qKoaHn`)

## December 3, Nether fortresses

Revision `5b9ba7c` went live at 07:27 Eastern. New Nether terrain can contain raised bridges, a wart gallery, a lava well and a blaze cage. Two players walked from the garden to the balcony, marked the crossing, observed the same blaze and removed the cage after a restart. The original server spawned a blaze in the exported fortress and accepted both harvesting and replanting its wart. A seeded Kousaka replay grew wart in the Nether. Historical growth timing remains under investigation. [Fortress evidence](COMPATIBILITY.md#nether-fortresses-and-wart)

All 123 tests passed in Linux debug, Linux release and native Windows release, followed by eight seeded multiplayer scenarios. The three saves matched their stopped backups. Windows reached Ely.by-authenticated generated Survival on **127.0.0.1:25567** and **192.168.68.68:25567**. The original Creative house is on **25565**. For a graphical visit on the generated Survival seed, a candidate blaze balcony is at Nether **X −233, Y 66, Z 192** in previously unexplored terrain. [Verification and deployment](tests/ARTIFACTS.md#2026-12-03-fortress) · [Stopped backups](tests/ARTIFACTS.md#private-backups) (`pre-fortress-bOccbyIF`)

## December 3, travel to the Nether

Revision `62f6c51` went live at 07:12 Eastern. A genuine 1.2.5 client and the original server each made a round trip using the same pair of Kousaka portal frames. Three automated Survival players tested carrying supplies, staying in different dimensions, placing glass and restarting with both construction and inventories intact. The Nether now has netherrack caverns, lava seas, glowstone, soul sand, gravel and native mobs. Water buckets evaporate, lava flows seven blocks, and beds explode. The original server reproduced all three interactions in Kousaka's test chamber. Fortresses are the next build. [Nether evidence](COMPATIBILITY.md#nether-travel-and-terrain)

All 120 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. The complete worlds matched their stopped backups and Windows reached the authenticated deployment. To try it, build a four-by-five obsidian frame with a two-by-three opening, light the inner bottom, step up onto it and wait about four seconds. Generated Survival is **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the host LAN address. The Creative house is on **25565**. [Verification logs](tests/ARTIFACTS.md#2026-12-03-nether) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-nether-hJu0DMFH`)

## December 3, player archery

Revision `027d598` went live at 06:53 Eastern with bows and persistent arrows from `ae88973`. Two players crafted, hunted, recovered missed shots and restarted with an arrow in flight. A genuine 1.2.5 Survival client destroyed a crystal from a firing platform and used one of five arrows. The original server accepted both bow recipes, reproduced the ranged crystal hit and let a player recover an arrow saved by Kousaka. The Windows replay also exposed experience occasionally sinking through grass. A two-player regression covers the fix through restart and collection. [Archery observations](COMPATIBILITY.md#bows-and-player-fired-arrows)

All 115 tests passed in Linux debug, Linux release and native Windows release, plus eight seeded multiplayer scenarios. All three world directories matched their stopped backups. Windows reached generated Survival at **127.0.0.1:25567** and **192.168.68.68:25567** and Ely.by rejected an unjoined session. The Creative house is on **25565**. [Test and deployment logs](tests/ARTIFACTS.md#2026-12-03-archeryfix) · [Stopped backup](tests/ARTIFACTS.md#private-backups) (`pre-archeryfix-r7yBArmA`)

## December 3, experience from hunting

Revision `ddf0fac` went live at 06:33 Eastern. Adult livestock, hostiles and slimes now release experience after player-credited kills. Two Survival players recovered a spider’s reward after restarting during its death animation. The original server reproduced twelve species’ payouts in one run, including five points from a zombie and ten from a blaze. On both servers sunlight finishing a recently struck zombie paid five points. After six seconds at night, the same final sunlight hit paid zero. The multiplayer replay also uncovered an incorrect fallback when an imported creature omitted its health tag. [Hunting and reference evidence](COMPATIBILITY.md#experience-from-mob-kills)

All 108 tests passed on Linux debug, Linux release and native Windows release, plus eight seeded multiplayer scenarios. The three complete save directories matched their stopped backups. The Windows loopback and host LAN addresses reached the live servers, and Ely.by rejected an unjoined session. Generated Survival runs on **127.0.0.1:25567** or **192.168.68.68:25567**. The house remains on **25565**. In a genuine client, compare the experience from an adult chicken with a zombie and watch for the orbs as each death animation finishes. [Verification logs](tests/ARTIFACTS.md#2026-12-03-mobxp) · [Stopped backup](tests/ARTIFACTS.md#private-backups) (`pre-mobxp-FFp7PTgy`)

## December 3, experience and dragon rewards

Revision `c88d642` went live at 06:22 Eastern. Players can share the dragon’s 20,000 experience points. Two network players restarted the server after its first reward wave and accounted for the full payout. Two Survival players also tested collection, death, recovery by another player and a respawn at zero. The original server gave 950 points for the 50-orb fixture. A genuine 1.2.5 client collected the same fixture on Kousaka, reached level 21 and retained all 950 points in its save. Other experience sources and spending levels remain open at this revision. [Experience evidence](COMPATIBILITY.md#experience-orbs-levels-and-the-dragon-reward)

All 106 tests passed on Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. The stopped backups matched the three live world directories. Windows reached the Ely.by deployment on **127.0.0.1:25567** and **192.168.68.68:25567** for generated Survival. The Creative house remains on port **25565**. [Verification and deployment logs](tests/ARTIFACTS.md#2026-12-03-xp) · [Stopped backup](tests/ARTIFACTS.md#private-backups) (`pre-xp-dj8Pc6yo`)

## December 3, the Ender dragon

Revision `ff14192` went live at 06:14 Eastern with the dragon implementation from `ca1669e`. Two network players chased a generated dragon with swords, broke its healing crystal in a separate fight, and witnessed the boss health change. They restarted during the death ascent and returned to find an exit fountain. One took the portal to the Overworld carrying the sword. The original server independently completed the death sequence from a copy of Kousaka's saved dragon. A genuine 1.2.5 client saw the health bar and crystal beam, flew up a pillar and destroyed the crystal. The full fight and credits still need a graphical playthrough. Dragon flight and part hitboxes are approximate. [Fight and graphical evidence](COMPATIBILITY.md#the-ender-dragon-and-exit-fountain)

The first debug run exposed a race in the crystal replay when entity removal reached the observer before the glass update. The replay now waits for both events. All 104 tests then passed on Linux debug, Linux release and native Windows release, plus eight seeded multiplayer scenarios. All three live saves matched their stopped backups. Windows reached generated Survival on **127.0.0.1:25567** and **192.168.68.68:25567**, and Ely.by rejected an unjoined session. The Creative house remains on port **25565**. A separate physical LAN client was unavailable. [Full test and deployment logs](tests/ARTIFACTS.md#2026-12-03-dragonfix) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-dragonfix-jsIrHYSc`)

## December 3, End crystals

Revision `65626b7` went live at 05:56 Eastern. New End columns can generate obsidian pillars with a crystal burning on a bedrock cap. Two Creative climbers observed a single shared blast and returned after restart to inspect which blocks survived. A Survival climber died in the blast while the distant observer stayed unharmed. The original 1.2.5 server loaded both its own pillar and a copy of Kousaka’s pillar. Two players witnessed the same explosion on each. The original reported −60 health on a lethal hit in this trial. Kousaka reports zero. [Crystal gameplay and comparison](COMPATIBILITY.md#end-pillars-and-crystals)

All 102 tests passed on Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. The stopped backups matched all three live world directories. Windows localhost and LAN forwarding reached the Ely.by deployment. Use **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the LAN for generated Survival. The house remains on **25565**. A genuine-client test can inspect the crystal and its flame from Creative flight in a disposable End. [Verification logs](tests/ARTIFACTS.md#2026-12-03-crystals) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-crystals-FqjVuBn3`)

## December 3, travel into the End

Revision `92e0e95` went live at 05:45 Eastern. The generated Survival server at **127.0.0.1:25567** on Windows or **192.168.68.68:25567** on the LAN now takes players through a completed stronghold portal. A genuine 1.2.5 client stepped onto the obsidian arrival platform and returned there after a clean restart with its stack of glass. The Creative house remains on port **25565**. [Graphical entry and reconnect](COMPATIBILITY.md#the-end)

Five new multiplayer replays cover building across dimensions, late observers, Endermen, End stone, bed explosions, void death, credits and saved inventory. Original-server trials confirmed entry coordinates, bed blast strength, void damage in both modes and the order of credits and respawn. The island and geometry are independently generated. At this revision a new End has no dragon or exit fountain. Void death is available as a return route and drops carried inventory. For a genuine-client check, enter carrying a countable stack, leave a marker outside the five-by-five pad, and verify both on reconnect.

All 100 tests passed on Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. All three live worlds matched their stopped backups. Windows localhost and the host LAN address reached the live servers, and Ely.by rejected an unjoined challenge. [Full verification logs](tests/ARTIFACTS.md#2026-12-03-end) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-end-yyOXwgu5`)

## December 3, finding a stronghold

Revision `dfa6330` went live at 05:17 Eastern. On the generated Survival server, throw an Eye of Ender to find one of the three strongholds. A distant eye travels twelve blocks in the direction of the structure and rises about eight. Near the portal room the eye dives. It can return as an item or shatter. A genuine 1.2.5 graphical client threw one, saw its flight and particles, and had three of its original four eyes in its saved inventory. [Flight and client evidence](COMPATIBILITY.md#following-eyes-of-ender)

Two network players followed an eye across a chunk boundary, restarted midway through flight, and reunited with the eye at its destination. A second pair exercised both terminal outcomes and the surviving item through pickup and restart. Original-server players saw approximately four seconds of flight. A single-session triangulation recorded downward travel from five to eleven blocks according to the throwing position. Exact recovery odds and steering remain open. [Flight observations](tests/ARTIFACTS.md#2026-12-03-eyes)

All 95 tests passed on Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. The three live save directories matched their stopped backups. Windows localhost and LAN forwarding reached Ely.by on **127.0.0.1:25567** and **192.168.68.68:25567**. The original Creative house remains on port **25565**. [Complete regression results](tests/ARTIFACTS.md#2026-12-03-eyes) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-eyes-00Va6Z5G`)

## December 3, strongholds and Survival fire

Revision `94a0c25` went live at 05:09 Eastern. The generated Survival Overworld has three candidate stronghold sites. In seed 12613, the portal we tested is at X 447, Y 27, Z −449. The room has a silverfish cage and a library down the corridor. Craft blaze powder from a blaze rod, combine it with an ender pearl, and place the eye in a frame. Completing the ring opens the portal surface. Travel through it is still in development. The live seed had no saved columns in any of its three candidate areas before deployment. [Stronghold evidence](COMPATIBILITY.md#strongholds-and-end-portal-frames)

This release also includes lava and flame contact, burning after leaving a fire, extinguishing in water, and flint and steel. Ordinary blocks can now replace a flowing liquid. The original server reproduced Survival afterburn and extinguishing. Two original-server peers also operated both its own portal room and a copy of Kousaka's generated room. Two Kousaka Survival players looted the library, crafted an eye and reopened the save with its portal intact. Three Creative players tested a reversed frame. Genuine graphical acceptance for these additions remains open. [Heat evidence](COMPATIBILITY.md#lava-fire-and-flint-and-steel)

The full suite exposed timing assumptions in earlier farming, aquarium, dungeon and orchard replays. The dungeon observers now approach the cage together, and orchard observers track individual block updates and wait for the neighboring crown. All 93 tests passed on Linux debug, Linux release and native Windows release using a build directory dedicated to this revision. Eight extended multiplayer scenarios passed. All three save directories matched their stopped backups byte for byte. Windows localhost and the LAN address reached the live Ely.by listener. Use **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the LAN. Gameplay revisions include `b844615`, `66422e9` and `a0bbb3c`. [Full QA logs](tests/ARTIFACTS.md#2026-12-03-exploration) · [Stopped world backup](tests/ARTIFACTS.md#private-backups) (`pre-exploration-06vhmFwv`)

## December 3, orchards

Sapling growth revision `4b119f8` and pursuit regression revision `921db06` went live at 04:37 Eastern. Oak, spruce, birch and jungle saplings grow with daylight and time or with bone meal. Planting four jungle saplings in a square can produce a large tree. Two network players grew all four species and revisited the trunks after restarting. A separate pair verified naturally sampled growth, a blocked sapling, tool consumption and a drop after removing the soil. Two original-server players reproduced all four species, four jungle trunks and the blocked planting. Exact canopy shapes and large-tree branches remain open. [Orchard evidence](COMPATIBILITY.md#saplings-and-grown-trees)

The full suite exposed a test assumption about dry land. Water had begun flowing across an Enderman's pursuit path after its escape. The two players now collect the source before testing pursuit. Five consecutive focused replays passed. All 87 tests passed on each of Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. The save directories matched the stopped backups. The Windows localhost and LAN probes reached the Ely.by server. [QA archive](tests/ARTIFACTS.md#2026-12-03-orchard) · [World backup](tests/ARTIFACTS.md#private-backups) (`pre-orchard-54TPEkMc`)

## December 3, buckets and currents

Revision `78c1cdf` went live at 04:26 Eastern. In Survival, craft a bucket from three iron ingots, pour it on grass and collect the source again. Water crosses seven blocks on level ground. Overworld lava travels three. Water meeting flowing lava can make cobblestone, and water beside a lava source can make obsidian. The generated server is **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the LAN.

The original server reproduced both liquid depth patterns, bucket exchange and stone types. Kousaka network players verified cross-chunk flow, a mid-flow restart, drainage, falling water and renewable sources. A genuine 1.2.5 graphical client poured water, drifted with the current, swam back and recovered the bucket of water. All 85 tests passed on Linux debug, Linux release and native Windows release, plus eight extended multiplayer scenarios. The full save directories matched their stopped backups. Windows localhost and LAN forwarding responded and Ely.by rejected the unsigned probe. [QA evidence](tests/ARTIFACTS.md#2026-12-03-fluids) · [World backup](tests/ARTIFACTS.md#private-backups) (`pre-fluids-kq6y5eak`) · [Fluid limitations](COMPATIBILITY.md#buckets-and-flowing-liquids)

## December 3, ravine exploration

Revision `2a04659` went live at 04:10 Eastern. Ravines generate in previously unexplored areas of the Survival Overworld. Two network players crossed a chunk boundary along a ravine floor, placed a torch and found it again after restarting. Two players on the original server measured a 38-block opening in its own terrain and a 28-block opening in a copy of Kousaka terrain. The generation uses an independent layout. In a fresh world with seed 12613, the tested floor begins at X −205, Y 14, Z 316. Previously explored areas retain their terrain.

All 82 tests passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. All three complete save directories matched their stopped backups. Windows reached the generated world on **127.0.0.1:25567** and **192.168.68.68:25567**, and Ely.by rejected the unsigned probe. [QA logs](tests/ARTIFACTS.md#2026-12-03-ravines) · [World backup](tests/ARTIFACTS.md#private-backups) (`pre-ravines-PxBcTzxu`)

## December 3, dungeon exploration

Revision `3f27ab2` went live at 04:03 Eastern. On the generated Survival server at **127.0.0.1:25567** or **192.168.68.68:25567**, a cave opens into a zombie dungeon at X −11, Y 29, Z −281. The location was unexplored before deployment. Look for mossy cobblestone, a central cage and a chest. Bring torches and a pick.

Two Kousaka players observed a spawn, shared chest inventory and a cage break. A restart preserved the collected bucket and cleared cage. The original 1.2.5 server ran both a native skeleton dungeon and a copy of the new zombie dungeon. The complete 80-test suite passed on Linux debug, Linux release and native Windows release. Eight seeded multiplayer scenarios passed. Each running executable matched the tested binary and each world matched its stopped backup after deployment. Windows localhost and LAN probes confirmed the Overworld MOTD and Ely.by rejection of an unsigned session. [Gameplay and reference results](tests/ARTIFACTS.md#2026-12-03-dungeons) · [World backup](tests/ARTIFACTS.md#private-backups) (`pre-dungeon-lkPnHAeJ`)

## December 2, respawn camera

After deployment, the Windows player reported five deaths and five correct respawns on the live server.

Revision `269f449` went live at 15:32 Eastern. The previous build removed the landing terrain before releasing the respawn camera. On a disposable generated world, a genuine client fell through the hill from Y 111 to below Y 0. After the fix, the same client went from the death screen to standing on the hill in two replays over a slowed connection. One replay required a new landing column. Both held feet Y 111 through a seven-second observation. These measurements used an isolated session provider with the production respawn code.

Two original-server replays established that the respawn and position packets are consecutive. Three network players exercised a distant death, a delayed position acknowledgment, duplicate input, walking and a clean restart. The saved-bed replay also checks packet order. All 78 tests passed on Linux debug, Linux release and native Windows release. Eight additional multiplayer construction and restart scenarios passed. The Windows player independently confirmed wheat growth, planting, farming and tree leaf decay on the live world. [Verification details](COMPATIBILITY.md#respawn-camera) · [Static client view after respawn](tests/ARTIFACTS.md#2026-12-02-respawn)

All three servers were empty at the upgrade. Their complete world directories matched their stopped backups after restart. The running binaries match the tested SHA-256 `91a14a512380f04fa6b6a65da69c66016400e6b67ffbd5800ca9008be70a2aa2`. Windows reached **127.0.0.1:25567** and **192.168.68.68:25567**, and Ely.by rejected the unjoined test identity. Creative on 25565 and flat Survival on 25566 also passed their Windows connection checks. [Backup](tests/ARTIFACTS.md#private-backups) (`pre-respawn-camera-6vtOQnAZ`) · [QA logs](tests/ARTIFACTS.md#2026-12-02-respawn)

## December 2, village and Survival fixes

Gameplay revision `1792420` went live at 15:11 Eastern on all three Ely.by servers. Join the generated Survival Overworld at **127.0.0.1:25567** from Windows or **192.168.68.68:25567** over the private LAN. Creative remains on 25565 and flat Survival on 25566.

The old village generator placed the farm border and soil level with the road and set the well rim too low. After a clean stop and backup, the repair raised two intact farms and two wells in the existing save. A second pass found zero repairs. The Creative house world, flat Survival world, all three server configurations, and the generated world's level file and player records matched their backups across the upgrade. [Pre-update backup](tests/ARTIFACTS.md#private-backups) (`pre-village-survival-ATxoO3W7`)

Survival players can harvest wheat, till dirt or grass, replant seeds and grow a crop. Natural tree leaves break by hand, yield their leaf species with shears and decay when separated from wood. Water landings cancel fall damage. Staying underwater deals one heart of damage about 16 seconds after submersion and another heart each second until the player surfaces. Natural spawning checks the light at the prospective mob’s feet. A dark cave can produce common hostiles in daylight, and a sufficiently lit chamber stays clear of new spawns. Sun exposure for burning is checked separately.

All 77 tests passed on Linux debug, Linux release and native Windows release. Eight additional seeded multiplayer construction, smelting and restart scenarios passed. In the original server, two peers saw a farmer till, plant, ripen and harvest wheat, shear birch leaves and recover the matching leaf item. A diver’s first two damage intervals measured 15.95 seconds and 1.00 second. Four reference hostiles appeared in the dark portion of the same daytime test enclosure. A genuine 1.2.5 client on an isolated session fixture broke a leaf by hand and rendered the raised field and well. The Windows player independently confirmed cave ambience while exploring the generated world. [Gameplay and reference logs](tests/ARTIFACTS.md#2026-12-02-village-survival) · [Genuine client after breaking the leaf](tests/ARTIFACTS.md#2026-12-02-village-survival)

Each running process matched the tested release SHA-256 `761d6a34d0bcb947e66dd8aadab43545eb46e4fe7f719e6cf82c789280d64351`. Windows reached all three localhost ports and the Creative and generated Overworld LAN endpoints. A WSL probe also traversed the Overworld LAN relay. Each service rejected an unjoined Ely.by session. A signed player login on the updated build and a connection from a second physical LAN device remain live acceptance checks.

For a genuine-client retest, walk to the village crossroads at X 76, Z 38, harvest golden wheat and replant the seeds. Fall into deep water at full health, then stay submerged long enough to see the first damage tick. To check spawning, light an enclosed room and observe it from more than 24 blocks away. Mobs already in the world can walk in through an open entrance. Exact natural spawn rates, other period crops, sapling growth, fluid flow and enchantments still need work. [Verification by mechanic](COMPATIBILITY.md#villages-farming-water-and-mob-light)

## December 2, generated Survival Overworld

The new Ely.by Survival world went live at 14:36 Eastern. Join **127.0.0.1:25567** from Windows or **192.168.68.68:25567** on the private LAN. The original Creative house on 25565 and flat Survival world on 25566 stayed online under their original process IDs. Their level files matched their pre-deployment checksums. The generated save has its own directory, player records and systemd service. The operator’s existing local `/give` permission carries over.

**First trip.** Seed 12613 starts on a hill at X 8, Y 111, Z 8. Walk east and slightly south to the village crossroads at X 76, Z 38. Farther east, a timbered mineshaft crosses X 147, Z 71 at feet Y 33. It contains naturally exposed ore and a stocked chest. On a genuine client, try opening a house, walking on through the village and returning after reconnecting. [Genuine client view from the hill](tests/ARTIFACTS.md#2026-12-02-overworld)

**Implementation.** Revision `648055e` added seeded terrain, ore veins, caves, vegetation, villages, mineshafts, Anvil persistence and the separate Survival profile. Revision `f4c85b4` stocked shaft chests and verified all six ore harvests. Reference samples exposed excessive ore density in the first prototype. The final generator uses smaller veins with depth limits per ore. Generation is original Rust. Exact seed reproduction, the complete set of historical biomes and structures, villagers, crop growth and fluid flow remain open.

**Gameplay checks.** Two players walked from the hill to the village and opened a door. A late visitor and returning players saw the edit. Two miners observed a coal vein disappear, the dropped coal and its pickup. Restart preserved tool wear and the mined space. Two scouts shared a chest, removed a stack and confirmed its absence and the receiving inventory after restart. Six Survival miners collected drops from naturally exposed coal, iron, gold, lapis, redstone and diamond. The full 71-test suite passed on Linux debug, Linux release and native Windows release. Eight additional seeded construction, persistence and smelting scenarios passed. [QA logs](tests/ARTIFACTS.md#2026-12-02-overworld)

**Reference and deployment.** Two original-server players sampled vanilla seed 12529. A second sample established the materials and items found beside original underground rails and timber supports. The original server also loaded a copy of the generated Kousaka save and sent both clients the expected hilltop, door halves, well, irrigation, shaft chest, ore and rails. A genuine graphical 1.2.5 client on an isolated session fixture rendered the hillside, coast, village and farm. Production ran the tested binary with SHA-256 `3e766a0a5717d7d7d22646f167cea32adbc12848761814667b39c8d9362fca73`. Windows localhost and the LAN relay returned the production MOTD and rejected an unjoined Ely.by session. A WSL peer independently traversed the Windows LAN endpoint. A signed player login on the new production port and a connection from a separate physical LAN device remain for live acceptance. [Compatibility details](COMPATIBILITY.md#generated-survival-overworld)


## Spider flight

Gameplay revision `bbdeee2` went live at 13:40 Eastern. The Windows player passed ordinary flat-ground movement on the previous build and reported choppy spider jumps. The new build sends regular and cave spiders’ changing velocity alongside their airborne positions. A viewer arriving mid-jump also receives the saved velocity. A genuine 1.2.5 client recorded a regular spider from the side on the previous build, this build and the original 1.2.5 dedicated server. The updated spider showed a full rise and descent close to the reference. [Three-way playback](tests/ARTIFACTS.md#2026-12-02-spider-flight) · [Packet and gameplay evidence](COMPATIBILITY.md#spider-flight-in-a-genuine-client)

All 65 tests passed on Linux debug, Linux release and native Windows release. The wire suite checks rising, falling and settling velocities for both spider species and initialization after a midair restart. A Windows test also exposed a livestock knockback check that assumed the animal remained exactly east of the player after spawning. The player now lines up with the observed animal and checks the horizontal impulse magnitude as well as its direction. Eight extended multiplayer scenarios passed.

For a live check, join Easy Survival at **127.0.0.1:25566** from Windows and strafe past a spider at night on open ground. Creative is at **127.0.0.1:25565**. After a clean stop, both worlds’ regions, player records and configurations matched their backups across deployment. Both running executables matched the tested release with SHA-256 `4c0ae6c482236096a474f768707f55432615a4989d5cdb6acf99d76d8e1c01f4`. Windows reached both services and the private LAN Creative endpoint **192.168.68.68:25565**. Both services rejected an unjoined Ely.by session. Wall climbing and uneven-ground jumps remain open. [World backups](tests/ARTIFACTS.md#private-backups) (`pre-spider-flight-T3Dy9E31`)

## Smoother mob movement

Gameplay revision `9a2d654` went live at 13:25 Eastern on December 2. The Windows player confirmed the previous head-tracking and spider-lunge fixes, then reported that walking mobs appeared to jump between positions. Mobs now walk on the game’s 50 ms tick. Each viewer receives relative steps at roughly 150 ms intervals, the cadence two independent clients measured on the original 1.2.5 server.

A genuine client watched a pig follow wheat along the same route before and after the fix. The previous build left it visibly stationary for up to 400 ms at a time. On the updated build the pig advanced in every 50 ms sample during the measured stretch. Two clients also followed a zombie, three tracked a pig crossing a chunk boundary, and two watched a walking target in a herd of 40 pigs. All 64 tests passed in Linux debug, Linux release and native Windows release. Eight extended multiplayer scenarios passed. Uneven-ground movement and species-specific acceleration remain open. [Side-by-side playback](tests/ARTIFACTS.md#2026-12-02-mob-walking) · [Compatibility evidence](COMPATIBILITY.md#walking-cadence)

From Windows, join **127.0.0.1:25566** for Survival or **127.0.0.1:25565** for the Creative house. Watch a zombie walking across your view at night, or hold wheat and walk sideways beside a pig. Both services answered Windows probes and rejected an unjoined Ely.by session. Windows also reached Creative at the WSL address and the private LAN endpoint **192.168.68.68:25565**. Both worlds’ regions, player records and configurations matched their clean-stop backups after restart. Both running binaries matched the tested release with SHA-256 `b4d858e1086b7b431e29b53cebe49395d979c6102292a472c6cbac789d83f7c0`. [World backups](tests/ARTIFACTS.md#private-backups) (`pre-mob-walking-ZkcT363F`)

## Spider lunges and head tracking

Gameplay revision `8cd8e5c` went live at 12:47 Eastern on December 2. On the Windows host, connect to **127.0.0.1:25566** for Easy Survival or **127.0.0.1:25565** for the Creative house. To try the change, approach a naturally spawned spider on open ground at night. Strafe sideways about four blocks away, then let it close the distance. Its head should follow you through the turn and its jump should carry it forward. Zombies also turn their heads as you change sides.

Regular and cave spiders can now leap from the ground toward an attack target and damage it when they reach it. A genuine 1.2.5 client sidestepped a naturally spawned regular spider and lost health. A separate observer recorded two jumps and 19 changes of head angle. This graphical session used a disposable Survival world and its own session provider. Two protocol clients on the original server established the head-turn and flat-ground movement comparisons for both spiders and the zombie. Exact jump frequency and historical head-turn speed are still unmeasured. Wall climbing remains open. [Encounter details](COMPATIBILITY.md#spider-lunges-and-moving-targets) · [Client frames and packet traces](tests/ARTIFACTS.md#2026-12-02-spider-pursuit)

All 61 tests passed in Linux debug, Linux release and native Windows release. The new network tests check what the runner, an independent observer and a late joiner see, and cover a clean restart during a jump. Four seeds passed eight additional multiplayer construction scenarios.

The Creative and Survival services stopped cleanly with zero connections. Both configurations, both worlds' regions and both sets of player records matched their backups after restart. Both running executables matched the tested Linux release with SHA-256 `250b402fbeb38bdc4a0b483fa7e1d6ca8738a9cfd6773c0c5bcb41ee78470add`. Native Windows probes reached both localhost services and reached Creative through the WSL address and **192.168.68.68:25565**. Both services rejected an unjoined Ely.by session. The private LAN endpoint was probed from the Windows host. [World backups](tests/ARTIFACTS.md#private-backups) (`pre-spider-pursuit-eNDdR2J6`)

## Species AI deployment

The December 2 mob build went live at 12:18 Eastern. Connect from the Windows host to **127.0.0.1:25566** for Easy Survival or **127.0.0.1:25565** for the Creative house. Windows reached both services, the WSL address and the private-LAN Creative endpoint **192.168.68.68:25565**. Both production services rejected an unjoined Ely.by session. The LAN endpoint check originated on the Windows host. A second physical LAN client and a fresh positive live Ely.by session remain owner acceptance checks.

The first pass covers the 21 period egg species, constructed snow and iron golems, and a dragon loaded from an Anvil save. Chickens supply meat and can drop feathers. Unsheared adult sheep supply their fleece color. Skeletons fire arrows that can hit a player. A creeper can defuse when the player backs away or explode, damage nearby entities and leave a persistent crater. Zombies and skeletons ignite in open daylight and extinguish in water. Other encounters cover jumping slimes, swimming squid, ocelot temptation, retaliation and fireballs. Full pathfinding, hostile habitats, special effects such as cave-spider poison, and the End boss fight remain open. [Species coverage and limits](COMPATIBILITY.md)

**Playable check.** On Survival, use `/give rootedprotogen 383 1 51` for a skeleton egg and `/give rootedprotogen 383 1 50` for a creeper egg. Collect the tossed egg and use it on grass. At night, give the skeleton several blocks of clear ground. At sunrise, compare an exposed skeleton with one under a solid roof. Use open ground away from buildings for the creeper check. Staying close through the fuse can be lethal. Chicken and sheep egg damage values are 93 and 91.

**Verification.** All 57 tests passed in Linux debug, Linux release and native Windows release. Four seeds produced eight additional multiplayer house and courtyard runs. The original 1.2.5 server supplied black-box comparisons for chicken and sheep drops, skeleton arrows and fire metadata, a strength-3 creeper blast with dirt drops, ghast and blaze projectiles, and both pumpkin golem patterns. A genuine graphical 1.2.5 client in an isolated Survival fixture took arrow damage, rendered the skeleton burning and saw the crater, blast particles and death screen. That fixture used a separate test session provider. [Local captures and test results](tests/ARTIFACTS.md#2026-12-02-species-ai)

**Preservation and revisions.** Both worlds were backed up during a clean stop. Their regions, player records and server configurations matched their backups after restart. Both services run the Linux release with SHA-256 `75393f5a3b7ff338acbc2f2103ea01143add0bbcdf18ddb805675d213c8463c3`. The reference scenarios are in `fc6c89f`, the deployed server code in `9724bc2`, the source-use clarification in `6d56303`, and the additional dragon, magma cube and loot verification in `95f4243`. [World backups](tests/ARTIFACTS.md#private-backups) (`pre-species-ai-tJEMWVPL`) · [Third-party research boundary](THIRD_PARTY_NOTICES.md)

## Livestock, melee and test supplies

At 11:36 Eastern the Creative and Survival services received gameplay revision `b1f4c8d`. The authenticated tester can now issue `/give` on either world. In Survival on the Windows host, connect to **127.0.0.1:25566**. Use `/give <your name> 383 3 90` for pig eggs, and walk forward to collect them. Sheep use damage 91, cows 92 and zombies 54.

A genuine 1.2.5 client collected a granted egg, spawned a pig, and saw it rise on impact and run after landing. An independent reference pair measured a grounded hit's initial horizontal and vertical impulses. The Easy zombie attacked a stationary player about once a second and pushed them. Two Rust players checked the impulse, damage, subsequent movement and behavior across restart. Panic paths and sprint or enchantment modifiers still have incomplete parity.

All 43 tests passed in Linux debug, Linux release and native Windows release. Eight additional seeded multiplayer construction scenarios passed. Each service runs the verified release binary with Ely.by authentication. Both worlds' player saves and regions matched their pre-update backups after restart. [Compatibility details](COMPATIBILITY.md) · [Local test evidence](tests/ARTIFACTS.md#2026-12-02-mob-reactions) · [World backups](tests/ARTIFACTS.md#private-backups) (`pre-mob-reactions-wuYgKEpR`)

## Follow-up after the morning client report

At 10:55 Eastern the updated Creative world went live at **127.0.0.1:25565** on the Windows host and **192.168.68.68:25565** on the private LAN. A separate Easy Survival server is running at **127.0.0.1:25566** on the Windows host. Both verify sessions through Ely.by. The Survival service is `kousaka-survival-qa.service` and stores its own world and player records under `~/.local/share/kousaka-mc/survival-lab/world-survival-qa`.

- **First-person spawn.** On a copy of the saved house, the genuine client fell from floor Y=4 to Y=3 on the overnight build. Correcting the precision of eye height let the player walk 1.4 blocks immediately at Y=4. The same client subsequently slept in the existing bed and woke at dawn. The wire suite checks occupied beds, multiple sleepers, clean restarts and respawn beside a bed after a lethal fall.
- **Horizon and population.** The Creative deployment now streams fifteen chunks in every direction. A genuine client on Far render distance showed continuous grassland to a distant horizon. The original server sent ten chunks in each direction by default. All 21 Creative eggs now spawn the corresponding species. The genuine client saw passive and hostile mobs outdoors and created a creeper with an egg. Natural surface population covers four plains animals and four nocturnal monster species. Cave, water and biome populations, daylight burning, and creeper fuses and explosions remain open.
- **Survival AI.** A zombie pursues a nearby visible player across flat ground and deals three points of unarmored damage on Easy. An observer saw the hurt event and health fell from 20 to 17 to 14 on each server. The Rust test restarted the world and verified a further hit, persisted health and consumption of the original egg. Full pathfinding, knockback and other hostile species' attacks remain open.
- **Verification.** All 40 tests passed on Linux debug, Linux release and native Windows release. Twelve furnished houses and twelve seeded courtyards passed, including 1,728 randomized courtyard edits and 60 clean restarts. Reference replays covered the overnight gameplay, all egg species, sleep, natural creatures and zombie pursuit. The unmodified graphical client used an isolated session fixture. The Windows player independently confirmed live smelting, crafting, doors, reconnect persistence and the day/night cycle. Redstone still awaits a genuine-client check.
- **Preservation and reachability.** The Creative service stopped with zero connected players. The house region files and player saves matched the immediate pre-update backup byte for byte after restart. Native Windows probes reached Creative via localhost, the WSL VM address and the host's LAN address, and reached Survival via localhost. Both services rejected an unjoined identity. A connection from a second physical LAN device remains unverified. [Pre-update backup](tests/ARTIFACTS.md#private-backups) (`pre-morning-fixes-QSZ8VRQj`) · [Local verification logs and gameplay traces](tests/ARTIFACTS.md#2026-12-02-client-fixes)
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

The untouched pre-development backup is at [Backup](tests/ARTIFACTS.md#private-backups) (`pre-overnight-1ot8n4Tc/world`). Tests used disposable worlds or copies. After final deployment the house region and saved player file compared byte-for-byte equal to the backup. Every decoded level.dat field also matched except Time, which advanced to 130407 ticks. GameType remained 1 (Creative). A door that previously vanished before it reached the save must be placed again.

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

A local archive contains all 32 soak traces, both platform results, the original-server observations, early regression logs, the release digest and the house comparison. [Verification archive](tests/ARTIFACTS.md#2026-12-02)

## Remaining work and genuine-client checks

The deployed world supports Creative building. A separate Survival world can exercise resource gathering, crafting, food, combat and death. Remaining work includes the historical default terrain generator, Nether and End, hostile mobs, complete recipes and armor, special block and fluid physics, item merging, advanced redstone, full protocol behavior and finer-grained administration. Pig movement currently covers level terrain. The visual lighting and door repairs still need a genuine client pass. [Roadmap](ROADMAP.md)

1. Enter the existing house world from Windows and inspect the lighting before placing a block.
2. Place a wooden door, click each half, leave it open, disconnect and return. Both halves should remain and the floor should have consistent lighting after removal.
3. Place a torch or glowstone near a chunk boundary. Walk away and return, then remove it and recheck the neighboring blocks.
4. Try a sign, a double chest and a furnace with sand and coal. If a second client is available, watch the same window and try the LAN address from that machine.
5. For a visual cross-chunk circuit check, put a lever and three pieces of dust in a straight line leading to a redstone lamp. Switch it on, cut the middle dust, then repair it. Watch the adjacent wall brighten, darken and brighten again.
