# Difficulty and Survival in 1.2.5

The local server setting `difficulty` uses the numeric value sent at login. The server keeps Easy when omitted. These observations use unarmored players on a disposable level seeded with 12529. They describe the first two hits by the same creature.

| Difficulty | Zombie health sequence | Spider health sequence | Health after one starvation interval starting at 11, 10 and 1 |
| --- | --- | --- | --- |
| 0 Peaceful | Appeared and disappeared | Appeared and disappeared | 15, 14 and 6 after 5.5 seconds, including regeneration |
| 1 Easy | 20 → 17 → 14 | 20 → 18 → 16 | 10, 10 and 1 |
| 2 Normal | 20 → 16 → 12 | 20 → 18 → 16 | 10, 9 and 1 |
| 3 Hard | 20 → 14 → 8 | 20 → 17 → 14 | 10, 9 and 0 |

Both original clients observed hostile egg spawns followed by removal on Peaceful. The three starving players started with zero food and saturation. On Peaceful their health rose once per second, with a hurt status at about four seconds for the two above ten health. No food appeared. On Hard the original reported hurt on the lethal starvation tick. An independent 12.5-second check found no later death status on either surviving connection. Both Kousaka observers now require hurt status 2 and reject death status 3 on this tick. The victim receives zero health and can respawn.

Repeat each command with D set to 0, 1, 2 and 3. Supply the original server locally.

```sh
python3 tests/reference_gameplay.py "$JAR" --zombie-survival --difficulty "$D"
python3 tests/reference_gameplay.py "$JAR" --zombie-survival --attacker 52 --difficulty "$D"
python3 tests/reference_gameplay.py "$JAR" --starvation --difficulty "$D"
cargo test --locked interop_tests::survival::
```

Five new network tests check both observers' login bytes, creature removal, health, hurt events, saved inventory and a Hard death followed by a respawn retaining difficulty. Existing Easy scenarios remain in the suite. The server suppresses natural hostile spawning and hostile spawners on Peaceful. Hostile removal beyond zombies and spiders, armor interactions, other difficulty-dependent projectiles, explosions, other species, cross-dimension effects and genuine-client behavior still need comparison.

## Skeleton arrows

Repeat with `--mob-encounter skeleton --arrow-range 5 --difficulty 2` and vary the range between 5 and 7 and the difficulty between 1, 2 and 3. Twelve original trials gave first-hit damage of 2 or 3 on Easy, 3 or 4 on Normal and 4 or 6 on Hard. Both clients recorded the same projectile ID and the observer saw the victim hurt. The original shot speed and direction varied. The first projectile announced was not necessarily the one that hit.

Kousaka formerly used a constant 2. It now estimates damage by applying the ordinary arrow speed calculation at impact and scaling for difficulty. Its current straight shot at five blocks deals 3, 4 and 6 respectively. The tests check those values, the arrow owner, motion and hurt signal. Exact launch spread and probabilities remain open. These changes leave player bows and dispensers on their own paths.
