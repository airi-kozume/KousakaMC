# Cave spider venom

Run `python3 tests/reference_gameplay.py "$JAR" --mob-encounter cave-spider --difficulty 2 --venom`.
Repeat with difficulties 1 and 3, then with `spider` for controls. The
observer spawns a spider at night and sees the hurt status on a Survival
player. Both original-server clients agreed on the attacker. Only the
victim received an effect packet. The observer saw color 5149489 when
poison was active.

| Difficulty | Damage on either species' first bite | Cave spider poison | Ordinary spider poison |
| --- | --- | --- | --- |
| Easy | 2 | None | None |
| Normal | 2 | Poison I, 140 ticks | None |
| Hard | 3 | Poison I, 300 ticks | None |

In a separate Hard trial a cave spider placed one block from the new
arrival left the player at 20 health without poison during login protection.
Its first successful hit reduced health to 17 and applied Poison I.

The Rust test `cave_spider_venom_depends_on_difficulty_and_survives_restart`
initially saw no Normal poison. The replay checks the first hit, private
status packet, particle color, active effect after restart and a newly
joined observer. Related network tests check removal without hits on
Peaceful, ordinary spider bites, zombie melee and the pursuit of a
Survival player. The scope is bites against players. No graphical client
check has been performed.

## Daylight controls

Repeat the two-client probe with `--mob-encounter cave-spider --difficulty 2 --venom --spider-day dusk`. Repeat with `provoke` and with ordinary `spider`. In all four original 1.2.5 runs Walker remained at 20 health during the four-second daylight control, then took two damage after sunset or provocation. Only the cave spider applied Poison I. The observer saw hurt status and the matching effect color.

The Rust test `cave_spiders_wait_for_darkness_or_provocation` previously saw 14 health in daylight. It now passes both transitions. Both spider kinds use the existing light check. The precise intermediate light threshold and behavior after prolonged exposure remain unverified.
