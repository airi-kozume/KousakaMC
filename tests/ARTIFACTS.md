# Local test archive

[Compatibility evidence](../COMPATIBILITY.md) and the [development report](../OVERNIGHT_REPORT.md) link here for historical runs. The tables identify local files and directories by their original names. The repository contains the test drivers and written observations. The raw traces, captures, reference binaries, generated worlds and operator backups stay on the machine that produced them.

## Reproduce a check

From the repository root with Rust, Cargo and Python 3.9 or later, choose a fresh output directory outside the checkout. The following shell commands list available cases, run a focused test and collect multiplayer traces.

```sh
archive="${XDG_STATE_HOME:-$HOME/.local/state}/kousaka-mc/qa"
mkdir -p "$archive"
run="$(mktemp -d "$archive/replay-XXXXXXXX")"
cargo test --locked --release -- --list > "$run/cases.txt"
cargo test --locked --release village_shelter -- --nocapture > "$run/shelter.log" 2>&1
python3 tests/gameplay_soak.py --seed 20261202 --rounds 1 --logs "$run"
printf 'New evidence in %s\n' "$run"
```

For an original-server comparison, supply your own 1.2.5 server jar and follow the relevant scenario notes, such as [village observations](settlement-evidence.md). The [reference driver](reference_gameplay.py) exposes the available options through `--help`. The [original-save workflow](../README.md#replay-original-animal-saves) creates disposable import fixtures. Synthetic peers verify protocol behavior. Reproducing a visual observation requires a genuine client.

## Reading the index

Run `python3 tests/doc_links.py` from the checkout to validate the tracked Markdown links and headings without access to the local archive.

Each dated heading is a directory relative to the QA archive root, stored by default under `$HOME/.local/state/kousaka-mc/qa` on the original host. A dot means the whole run directory. For an authorized local copy, set `archive` to its root and append the heading and filename. A fresh run will have its own directory, timestamps and potentially different random outcomes. Match the historical commit, seed and scenario where recorded. Some early screenshots and ad hoc runs have no exact replay.

## Private backups

The report prints each backup identifier alongside its link. Operators can resolve that identifier relative to their private backup root (historically `$HOME/kousaka-backups`). These snapshots may contain player data, configuration and worlds. They are excluded from the repository and are unnecessary for the automated tests.

## QA runs

### 2026-12-02

| Artifact | Description |
| --- | --- |
| `.` | Verification archive |

### 2026-12-02-client-fixes

| Artifact | Description |
| --- | --- |
| `.` | Local verification logs and gameplay traces |

### 2026-12-02-mob-reactions

| Artifact | Description |
| --- | --- |
| `.` | Local test evidence |

### 2026-12-02-mob-walking

| Artifact | Description |
| --- | --- |
| `walk-comparison.webp` | Side-by-side playback |

### 2026-12-02-overworld

| Artifact | Description |
| --- | --- |
| `.` | QA logs |
| `hilltop-village.png` | Genuine client view from the hill |

### 2026-12-02-respawn

| Artifact | Description |
| --- | --- |
| `.` | QA logs |
| `respawn-on-hill.jpg` | Static client view after respawn, Static view after respawn |

### 2026-12-02-species-ai

| Artifact | Description |
| --- | --- |
| `.` | Local captures and test results |

### 2026-12-02-spider-flight

| Artifact | Description |
| --- | --- |
| `jump-comparison.webp` | Side-by-side playback, Three-way playback |

### 2026-12-02-spider-pursuit

| Artifact | Description |
| --- | --- |
| `.` | Client frames and packet traces |
| `night.jpg` | Local encounter capture |

### 2026-12-02-village-survival

| Artifact | Description |
| --- | --- |
| `.` | Gameplay and reference logs |
| `village-after-hand-break.png` | Genuine client after breaking the leaf |

### 2026-12-03-archery

| Artifact | Description |
| --- | --- |
| `second-drawn.png` | Drawn bow |
| `second-shot-4.png` | Impact and remaining ammunition |

### 2026-12-03-archeryfix

| Artifact | Description |
| --- | --- |
| `certified` | Test and deployment logs |

### 2026-12-03-armor

| Artifact | Description |
| --- | --- |
| `.` | Calibrated trials and original damage records, Damage, wear and inventory comparisons |
| `armor-gameplay.log` | Network scenarios |
| `gui-diving-helmet.png` | Genuine helmet |
| `gui-equipped.png` | Genuine inventory |
| `gui-icons.png` | Armor bar |
| `gui-mined.png` | After mining |
| `gui-pumpkin.png` | Pumpkin overlay |
| `gui-submerged.png` | Before mining |
| `landing-boots.log` | Original fall |
| `pumpkin-stack.log` | Original outfit |
| `recipes.log` | Original recipes |
| `submerged-air3.log` | Original diver |
| `wards-all.log` | Multiplayer trials |

### 2026-12-03-armorfalls

| Artifact | Description |
| --- | --- |
| `certified` | Deployment and suite results |

### 2026-12-03-boats

| Artifact | Description |
| --- | --- |
| `certified` | Release results |
| `crash.log` | Original collision |
| `exchanged-boats.txt` | Native records |
| `genuine-bank.png` | Before boarding |
| `genuine-sailing-5.png` | Kousaka crossing |
| `original-drive.png` | Original sailing trial |

### 2026-12-03-bowverified

| Artifact | Description |
| --- | --- |
| `certified` | Complete verification and deployment |

### 2026-12-03-brewing

| Artifact | Description |
| --- | --- |
| `certified` | Verification and deployment |
| `gui-brewing.png` | Genuine brewing window |
| `gui-complete.png` | Completed potion |
| `original-filling3.log` | Original fill comparison |
| `original-resume.log` | Original-server import |

### 2026-12-03-circuits

| Artifact | Description |
| --- | --- |
| `certified` | Suite and deployment |

### 2026-12-03-cold-harvest

| Artifact | Description |
| --- | --- |
| `.` | Recorded breaks and drops |

### 2026-12-03-cold-terrain

| Artifact | Description |
| --- | --- |
| `.` | Observed terrain samples |
| `certified` | Build results |
| `genuine-shore.png` | Genuine-client shoreline |

### 2026-12-03-crystals

| Artifact | Description |
| --- | --- |
| `certified` | Verification logs |

### 2026-12-03-dispenser

| Artifact | Description |
| --- | --- |
| `.` | Original-server trials |
| `focused.log` | Network scenarios |
| `gui-fired.png` | Ejection |
| `gui-stock-after.png` | Remaining stock |
| `gui-stock-before.png` | Before firing |
| `kousaka-original-timer.log` | Kousaka resumes original |
| `native-fields.txt` | Original projectile and tile records |
| `original-continues-timer.log` | Original resumes Kousaka |

### 2026-12-03-dragon

| Artifact | Description |
| --- | --- |
| `after-crystal.png` | After the blast |
| `crystal-aim2.png` | Before the strike |
| `crystal-hit-2.png` | Explosion |
| `gui-flight-6.png` | Boss and beam |

### 2026-12-03-dragonfix

| Artifact | Description |
| --- | --- |
| `certified` | Full test and deployment logs |

### 2026-12-03-duels

| Artifact | Description |
| --- | --- |
| `certified` | Release results |

### 2026-12-03-dungeons

| Artifact | Description |
| --- | --- |
| `.` | Gameplay and reference results |

### 2026-12-03-enchanted-bows

| Artifact | Description |
| --- | --- |
| `.` | Original range trials and native saves |
| `corrected-reload.log` | Original reading Kousaka's corrected arrow |
| `gameplay.log` | Multiplayer trials |
| `gui-drawn.png` | Draw |
| `gui-final-impact.png` | Shot |
| `gui-final-wall.png` | Approaching the wall |

### 2026-12-03-enchanted-tools

| Artifact | Description |
| --- | --- |
| `.` | Mining comparisons and original traces |
| `early-wood.log` | Early-finish comparison |
| `gameplay.log` | Multiplayer scenarios |
| `gui-before.png` | Before mining |
| `gui-mining.png` | Mining |
| `gui-pickup.png` | Hotbar after pickup |
| `natural-ores.log` | Generated ore regression |

### 2026-12-03-enchanting

| Artifact | Description |
| --- | --- |
| `.` | Comparisons and native fixtures |
| `certified` | Verification and deployment |
| `gui-enchanted.png` | Tooltip and level |
| `gui-offers.png` | Offers |
| `multiplayer.log` | Network gameplay log |
| `read-kousaka.log` | Original server reading Kousaka's chest |

### 2026-12-03-end

| Artifact | Description |
| --- | --- |
| `certified` | Full verification logs |
| `genuine-entry-frames.jpg` | Entry sequence |
| `genuine-reconnect.png` | Reconnected client |

### 2026-12-03-exploration

| Artifact | Description |
| --- | --- |
| `certified` | Full QA logs |

### 2026-12-03-eyes

| Artifact | Description |
| --- | --- |
| `.` | Flight observations |
| `certified` | Complete regression results |
| `hovering-eye.png` | Hovering eye |
| `rising-eye.png` | Rising eye |

### 2026-12-03-fluids

| Artifact | Description |
| --- | --- |
| `.` | QA evidence |
| `collected-water.png` | Collected source |
| `poured-water.png` | Poured water |

### 2026-12-03-fortress

| Artifact | Description |
| --- | --- |
| `certified` | Verification and deployment |

### 2026-12-03-freight

| Artifact | Description |
| --- | --- |
| `access.log` | Original access range |
| `certified` | Complete verification |
| `cursor.log` | Original cursor release |
| `freight-break.log` | Original dismantling |
| `genuine-cargo.png` | Genuine client before unloading |
| `genuine-unloaded.png` | After unloading |
| `reopen-on-original.log` | Original reopening Kousaka freight |

### 2026-12-03-lightning

| Artifact | Description |
| --- | --- |
| `.` | Original multiplayer storm trials, Struck livestock and native saves |
| `certified` | Release checks |
| `genuine-bolt.png` | Client screenshot, Genuine-client lightning strike |
| `native-charged.log` | Charged-creeper interchange |
| `player-iron.log` | Iron armor |
| `player-ward-control.log` | Simultaneous protected and unprotected players |
| `player-ward.log` | Expired resistance |

### 2026-12-03-locomotives

| Artifact | Description |
| --- | --- |
| `certified` | Full regression and deployment results |
| `engine-burnout.log` | Original burnout |
| `fuel-wire.log` | Original saves on Kousaka |
| `genuine-firing-7.png` | Genuine client departure |
| `genuine-placement.png` | Genuine client placement |
| `native-states.txt` | Native positions, motion and fuel |
| `relight.log` | Original relighting trial |

### 2026-12-03-loot

| Artifact | Description |
| --- | --- |
| `.` | Hunt traces and inventory tags |
| `certified` | Release results |
| `from-original.log` | Kousaka loading original equipment |
| `genuine-power-one.png` | Genuine client tooltip |
| `power-one-damage.log` | Original damage trial |
| `reopen-native.log` | Original loading Kousaka equipment |

### 2026-12-03-melee

| Artifact | Description |
| --- | --- |
| `.` | Original strike, hunt, equipment and native health records |
| `certified` | Deployment and regression evidence |
| `games.log` | Network gameplay and native-save checks |
| `gui-cut.png` | Hit |
| `gui-loot.png` | Collected drops |
| `gui-ranch.png` | Before |

### 2026-12-03-miningfix

| Artifact | Description |
| --- | --- |
| `certified` | Deployment checks |

### 2026-12-03-mob-fire

| Artifact | Description |
| --- | --- |
| `.` | Original trials and native saves |
| `certified` | Release checks |

### 2026-12-03-mobxp

| Artifact | Description |
| --- | --- |
| `.` | Comparison logs |
| `certified` | Verification logs |

### 2026-12-03-nether

| Artifact | Description |
| --- | --- |
| `45-seconds-growth.log` | Nether growth |
| `certified` | Verification logs |
| `dimension-checked-overworld-growth.log` | Overworld control |
| `fortress-survey.log` | Original block survey |
| `genuine-after-jump.png` | Genuine Nether arrival |
| `genuine-return.png` | Return to the Overworld |
| `import-blaze.log` | Original loading the generated cage |
| `import-roundtrip2.log` | Imported portal round trip |
| `import2-environment.log` | Original environment results |
| `original-harvest-wart.log` | Original harvest |
| `terrain-survey.log` | Original terrain survey |

### 2026-12-03-orchard

| Artifact | Description |
| --- | --- |
| `.` | QA archive |

### 2026-12-03-piston-riders

| Artifact | Description |
| --- | --- |
| `.` | Measurements, offset trials and saved worlds |
| `gui-after.png` | Kousaka after |
| `gui-before.png` | Kousaka before |
| `gui-original-after.png` | Original after |
| `gui-original-before.png` | Original before |

### 2026-12-03-pistoncheck

| Artifact | Description |
| --- | --- |
| `certified` | Deployment and suite |

### 2026-12-03-pistons

| Artifact | Description |
| --- | --- |
| `before-retract.txt` | Before |
| `fixed-retract-27.png` | Wool in motion |
| `fixed-retract.txt` | Corrected |
| `vanilla-retract.txt` | Original |

### 2026-12-03-potions

| Artifact | Description |
| --- | --- |
| `.` | Original health and melee measurements |
| `course-lava.log` | Original lava trial |
| `dairy-near-96.log` | Original mooshroom interaction |
| `gui-milk.png` | After milk |
| `gui-mixed.png` | Two effects |
| `gui-swiftness.png` | Speed II |
| `resume-flight.log` | Original reload |

### 2026-12-03-potionsfix

| Artifact | Description |
| --- | --- |
| `certified` | Verification and deployment |

### 2026-12-03-primed

| Artifact | Description |
| --- | --- |
| `.` | Raw measurements and disposable saves |
| `certified` | Suite and deployment |
| `gui-chain.png` | Chain reaction |
| `gui-crater.png` | Crater |
| `gui-primed.png` | Primed block |

### 2026-12-03-railcars

| Artifact | Description |
| --- | --- |
| `certified` | Full regression and deployment logs |

### 2026-12-03-railway

| Artifact | Description |
| --- | --- |
| `.` | Raw measurements and stopped saves |
| `certified` | Suite and deployment |
| `detector-recovery.log` | Imported detector replay |
| `gui-junction-after.png` | After the click |
| `gui-junction-before.png` | Before the click |
| `native-braking.txt` | Stopped native positions |
| `original-acked.log` | Original station trace |
| `original-cart-shaft.log` | Original shaft trace |
| `tuned-arrival.png` | Genuine client at the brake |
| `tuned-observer.log` | Kousaka observer |

### 2026-12-03-rain

| Artifact | Description |
| --- | --- |
| `.` | Packet traces and snapshots |
| `certified` | Release logs |
| `genuine-clear.png` | Same view after clearing |
| `genuine-wet.png` | Wet arrival |

### 2026-12-03-ravines

| Artifact | Description |
| --- | --- |
| `.` | QA logs |

### 2026-12-03-records

| Artifact | Description |
| --- | --- |
| `.` | Measurements |
| `certified` | Release checks |
| `genuine-play.png` | Playback screenshot |
| `genuine-recover.png` | Recovery screenshot |

### 2026-12-03-redstone

| Artifact | Description |
| --- | --- |
| `.` | Recorded original measurements |
| `gui-dark.png` | Switched off |
| `gui-lit.png` | Powered |
| `gui-restored.png` | Restored |

### 2026-12-03-riderwatch

| Artifact | Description |
| --- | --- |
| `certified` | Suite and connectivity |

### 2026-12-03-shelter

| Artifact | Description |
| --- | --- |
| `.` | Biome, roof and slab traces |
| `certified` | Release results |
| `fields-paired.log` | Planted fields |
| `four-pens.log` | Four original-server pens |
| `genuine-burning.png` | Under glass |
| `genuine-outside.png` | Outside |

### 2026-12-03-splash

| Artifact | Description |
| --- | --- |
| `gui-impact.png` | Genuine splash result |
| `native-mob-saves.log` | Native mob saves |
| `original-import.log` | Original reading a Kousaka throw |
| `reference-hunt.log` | Original experience drop |

### 2026-12-03-splashfix

| Artifact | Description |
| --- | --- |
| `certified` | Deployment checks |

### 2026-12-03-stockroom

| Artifact | Description |
| --- | --- |
| `certified` | Suite and deployment |

### 2026-12-03-storm-damage

| Artifact | Description |
| --- | --- |
| `.` | Original difficulty trials and saves |
| `certified` | Release checks |
| `genuine-after.png` | Client after the strike |
| `genuine-hit.png` | Client during the strike |

### 2026-12-03-strikes

| Artifact | Description |
| --- | --- |
| `.` | Original duels and mob encounters |
| `blind-effect-confirmed.log` | Blindness control |
| `flight-fall.log` | Creative flight trial |
| `genuine-jump-6.png` | Critical hit in the genuine client |
| `genuine-pen.png` | Before the jump |
| `ladder-fall.log` | Original ladder trial |
| `retry.log` | Original retry during hurt immunity |
| `settled-knockback.log` | Original settled-target Knockback II duels |
| `timing.log` | Victim movement trials |
| `water-fall.log` | Original water trial |

### 2026-12-03-thaw

| Artifact | Description |
| --- | --- |
| `.` | Original field measurements |
| `certified` | Release checks |

### 2026-12-03-trains

| Artifact | Description |
| --- | --- |
| `.` | Original position samples and stopped saves |
| `certified` | Full verification |
| `departure-2.png` | Genuine client during the push |
| `lanes-records.txt` | Original observations |
| `original-on-rust.log` | Imported train |
| `stationary.png` | Genuine client before departure |

### 2026-12-03-wardverified

| Artifact | Description |
| --- | --- |
| `certified` | Suite and deployment |

### 2026-12-03-winter

| Artifact | Description |
| --- | --- |
| `.` | Wet and clear observations |
| `genuine-pond.png` | Genuine-client view |

### 2026-12-03-xp

| Artifact | Description |
| --- | --- |
| `certified` | Verification and deployment logs |
| `orb-19.png` | Level 21 |
| `orb-3.png` | Pickup |

### 2026-12-04-ice-light

| Artifact | Description |
| --- | --- |
| `kousaka-y69.png` | Kousaka view |
| `original-deep-ice.log` | Original measurements |
| `original-y69.png` | Original server view |

### 2026-12-10-boat-speed

| Artifact | Description |
| --- | --- |
| `.` | Gameplay traces and graphical trial, Recorded course traces |
| `course-summary.json` | Course comparison |
| `gui/aligned-client.log` | Original client trial |
| `gui/fixed-sailing.png` | Kousaka sailing |
| `gui/genuine-fixed.log` | Corrected client trial |

### 2026-12-10-breeding

| Artifact | Description |
| --- | --- |
| `.` | Native family exchange, Qualification logs |
| `mooshroom-native.json` | Packet observations and saved fields |
| `running-binaries.log` | Running binaries |

### 2026-12-10-fleece

| Artifact | Description |
| --- | --- |
| `.` | Release checks |
| `original-bite-ground.log` | Original grass trial |
| `original-bite-tall.log` | Original tall-grass trial |
| `original-food-removed.log` | Original interruption |

### 2026-12-10-following

| Artifact | Description |
| --- | --- |
| `.` | Original traces, Qualification logs |
| `boundary-focused.log` | Focused results |
| `original-pen-asserted.log` | Asserted original pasture replay |
| `running-binaries.log` | Running binaries |

### 2026-12-10-local-admin

| Artifact | Description |
| --- | --- |
| `.` | Release evidence |
| `original-listed.log` | Original white-listed trial |
| `original.log` | Original open-server trial |

### 2026-12-10-maturation

| Artifact | Description |
| --- | --- |
| `.` | Age and grazing traces, Recorded trials and exported worlds, Release and reference logs |

### 2026-12-10-pets

| Artifact | Description |
| --- | --- |
| `.` | Asserted original food trials and focused results, Native fields and packet logs, Qualification and reference evidence |
| `healing-native.json` | Healing packets and native fields |
| `original-angry.log` | Angry-wolf trial |
| `reference-resume-confirmed.log` | Original native-save replay |
| `reverse-owned.log` | Reverse fixture test |
| `running-binaries.log` | Running binaries |

### 2026-12-10-shearing

| Artifact | Description |
| --- | --- |
| `.` | Cooldown and native-save comparisons, Qualification and reference logs |
| `running-binaries.log` | Running binaries |

### 2026-12-11-cats

| Artifact | Description |
| --- | --- |
| `.` | Original observations and saves, Qualification logs |
| `running-binaries.log` | Running binaries |

### 2026-12-11-kittens

| Artifact | Description |
| --- | --- |
| `.` | Before and after traces, Interchange logs, Test and reference logs |
| `native.json` | Stopped original saves |
| `running-binaries.log` | Running binaries |

### 2026-12-11-ocelot-lure

| Artifact | Description |
| --- | --- |
| `.` | Local comparison logs, Local logs, Local reference and network logs, Local traces |
| `approach` | Release logs |
| `banquet-release` | Traces and release logs |
| `farm-release` | tested release |
| `follow-release` | verified build |
| `guard-release` | Release evidence |
| `hunt-release` | Release logs |
| `shore-release` | tested release |
| `survival-release` | qualified build |

### 2026-12-11-wolf-breeding

| Artifact | Description |
| --- | --- |
| `.` | Failed run and isolated replays, Reference packets and native fields |
| `focused-final.log` | Focused results |
| `reverse-family.log` | Reverse family replay |
