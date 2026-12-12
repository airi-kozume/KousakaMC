# Small fireballs and protection in Minecraft 1.2.5

All original observations used disposable worlds, two protocol 29 players and server SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`. These are network trials. A genuine client has not tested the changes.

## Dispenser control

Run `python3 tests/reference_gameplay.py "$JAR" --dispenser target --dispenser-item 385` with and without `--dispenser-fireproof`. Repeat with item 262 and the effect. Both original players observed the same object and its removal. Without protection the charge took Watcher from 20 to 15 health, then periodic fire damage followed. With Fire Resistance, Watcher stayed at 20 with no hurt status or visible fire. An arrow still took Watcher to 18 with the effect active.

The Rust control previously signaled a hit even when protected. The two-player trap scenarios now test an arrow, a charge, a pig and a restart with and without a potion. After the arrow, the protected target stays at 18 with no new hurt status or burning flag. The unprotected target drops to 13 and catches fire.

## Blaze volley

Run `--mob-encounter blaze --blaze-impact control --difficulty 2` with the same Python harness. Repeat at 1 and 3, then with `--blaze-impact protected` at 2. Both original clients observed small fireballs from a blaze three blocks from Walker. Unarmored projectile hits left 17, 15 and 13 health on Easy, Normal and Hard, with visible fire and subsequent burn damage. Some volleys missed. Some trials included apparent melee hits for 4 or 6 before a shot. The control rejects misses and mismatched first hits. A protected volley left 20 health and no visible fire, though a miss is possible. The dispenser test isolates a direct hit.

The Rust server previously dealt four damage without ignition. The TCP tests now check all three difficulty settings, burning metadata, a potion consumed in Survival, the observer's potion color and protected health after projectile removal. Test worlds keep the same target and shooter positions across runs.

This change does not establish exact vanilla aiming or volley cadence. Large ghast fireballs remain separate. Original ghast probes produced explosions without a clear direct hit. Blaze melee and mob targets need separate comparisons.

## Armor against a small fireball

Use the dispenser target command with item 385 and add `--armor-piece 298 1 4 --armor-piece 301 4 4` to put Fire Protection IV on a leather cap and Projectile Protection IV on leather boots. Replace the last two arguments of each piece to reproduce the other rows. These are first-hit observations on separate original worlds, before later fire ticks.

| Cap and boots | First-hit damage samples |
| --- | --- |
| Both plain (0 0) | 4 |
| Both Blast Protection IV (3 4) | 4 |
| Both Fire Protection IV (1 4) | 1, 1, 2 |
| Both Projectile Protection IV (4 4) | 1, 2, 2 |
| Fire Protection IV and Projectile Protection IV | 1, 2, 1 |

The six-player Rust test fires the same dispenser at each target, checks matching object packets, the operator's hurt and fire observations, first-hit health and wear on both pieces. Before correction the Fire Protection pair took four. With both protection types participating in the existing shared capped roll, this equipment gives one or two damage in the Rust model. The observed samples support that model. They do not establish the original distribution or bounds.

## Blaze melee and interruption of fireball volleys

Use the two-player original server harness with `--mob-encounter blaze --blaze-impact melee --difficulty 2` and repeat at 1 and 3. At 1.25 blocks Walker took 4, 6 or 9 damage on Easy, Normal or Hard with no burning. Extended open-field trials measured hits roughly one second apart. At 1.95 blocks the first attack was melee. At 2.05 it began a charge. The Rust server chooses melee below two blocks. These samples do not establish the exact edge in unusual vertical positions.

With difficulty 2, use `--blaze-impact charge`, `volley` and `last`. Walker drinks Fire Resistance and approaches during the initial charge, after shot one or after shot three. Walker retreats on taking a hit. The players observe metadata index 16 and object 64. The alcove reduces drift, but the original blaze can leave melee range and invalidate a trial. Relative times varied slightly with tick and packet timing.

* Charging took about three seconds. A target that approached during this time was hit for six when the charge finished. The first fireball followed one second after melee.
* In the middle of a volley, the blaze hit Walker when the next shot would have fired. The remaining two shots followed one second and 1.3 seconds later. Taking a melee hit left the charge indicator on.
* Immediately after the last shot, melee could still interrupt before the charge cleared. Retreat then delayed clearing by about one second.
* Uninterrupted shots were about 0.3 seconds apart. The charge flag cleared shortly after shot three. The next charge began about five seconds after clearing the flag.

Rust TCP tests cover repeated close attacks at three difficulties, a protected interruption, retreat, three matching fireball objects, both charge transitions, the subsequent cooldown and a restart during charge. Saved `KousakaBurst` values 0, 1 and 2 each have a two-client migration test. They resume three, two and one pending shots respectively. The new values −1 and 3 represent the initial charge and the short interval after the third shot. This continuity is a Rust save policy. No claim is made about original Java restart behavior, exact aim or vertical movement.

## Fire Resistance on mob targets

Two original clients built and loaded a dispenser, penned a cow, then recorded the shot, injury status and fire metadata. Run `--dispenser cow --dispenser-item 385` and repeat with `--dispenser protected-cow` using 385 and 262. With splash potion 16387 both observers saw color 14981690 on the cow. The untreated fireball target was hurt and ignited. The protected fireball target received neither effect. The protected arrow target still took damage without ignition.

The Rust scenario previously saw hurt status on the protected fireball target. Both peers now agree in all three runs. The test checks saved cow health and active effects, then joins a late observer after restarting each protected world. These player-built controls isolate small fireballs. Flame arrows, ghast blasts and melee have separate damage rules.
