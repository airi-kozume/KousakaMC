# Player throws in protocol 29

These black-box trials use the original Minecraft 1.2.5 server (SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`) with two synthetic players and a disposable flat world. No genuine-client trials yet.

## Snowballs

Run `python3 tests/reference_gameplay.py /path/to/server.jar --weather snow-player`. Repeat with `snow-survival` and `snow-creative`. The snowball and egg trials use the weather fixture for its world and player position helpers. The skies are clear.

* Both peers received object 61 with data zero, then a velocity packet. When aiming level along +Z from (9.5, 4, 8.5) both saw (298, 176, 272) in wire units. Initial Z velocities were near 12000. Rust reuses the potion launch transaction with a distinct speed, pitch and object type. Exact spread is approximate.
* A stack of 16 became 13 after three throws in Survival. It stayed at 16 in Creative. Both peers saw cow hurt events. The player target three blocks away remained at 20 HP with no hurt or recoil packets.
* Run `--weather snow-flight --export-weather NEW_PATH` followed by `--weather snow-resume --weather-world NEW_PATH`. The native chunk contained a Snowball with position and motion, without shooter identity. Both peers observed the flying projectile after restart through removal. Rust retains shooter identity while live and resumes an anonymous snowball after loading. Post-restart mob impact behavior is unverified.
* Rust TCP tests verify throw and velocity packets, cow recoil without losing health in both modes, three throws at a player, depletion, returning players seeing the final snowball mid-flight, and absence on a later restart.

## Eggs

Use `--weather egg-player`, `egg-creative` and `egg-survival` for the same trials. Both original peers saw type 62 with data zero and separate velocity. Survival consumed one egg each time. Creative retained the stack. A cow reacted and a player took no damage. In `egg-flight` the inventory retained 15 eggs but the original chunk had no in-flight egg on shutdown.

For `--weather egg-brood` the keeper throws one egg at a time and waits for the observer to see its removal. The two original trials of 256 eggs yielded 225 and 220 empty impacts, 29 and 35 singles, and 2 and 1 quadruples respectively. Both observers counted 37 and 39 chicks with negative ages. These samples are consistent with the existing dispenser model of one hatch per eight throws and four chicks per 32 successful hatches on average. They do not determine exact probabilities.

Rust shares the hatch rule for hand and dispenser throws. Its multiplayer regression seeds the pasture random stream with 0, 6 and 370 for an empty impact, one chick and four chicks. Both players observe the young, then a returning keeper and a new visitor see five chicks after restart, an empty hotbar and no restored fourth projectile. Separate tests cover cow impacts in both modes. Exact hatch coordinates on high-speed impacts and interaction with stacked entities remain approximate.

## Ender pearls

Run `python3 tests/reference_gameplay.py /path/to/server.jar --pearl wall`
and repeat with `survival`, `down`, `grace` and `creative`.
Both original observers received object 65, data zero and separate velocity
near 12,000 packed units. For a wall 3.5 blocks ahead, a level throw landed
about 3 blocks forward. The correction matches two completed ticks, before
the impact tick. A downward throw stopped above the floor. Four pearls
became three. Health fell from 20 to 15 except during login protection.
Creative left four pearls, with no projectile or correction.

Three Rust TCP scenarios cover a cross-chunk wall hit with a destination
calculated from the wire velocity, both players rejoining after restart,
Creative refusal, immediate protected travel, and logout with a second
pearl airborne. An old throw cannot transport a new connection. Exact
spread, in-flight save interchange and impacts while mounted remain open.

## Bottles o' Enchanting

`--weather xp-survival` and `xp-creative` throw item 384 at pitches 0, 65, 90, 45 and 75 degrees. Both original peers saw type 75 with data zero, matching separate velocity packets, effect 2002 with data zero and matching orb values. One level launch had velocity (−83, 1793, 5314). A straight-down launch measured (−46, −5551, −49). The samples support the existing potion aim offset and a speed near 0.7 blocks per tick. The Survival stack decreased by one per throw and the Creative stack stayed full.

In `--weather xp-rewards`, 96 downward throws yielded all integer awards from 3 through 11. Both peers saw 211 orbs worth 685 XP, collected by the Creative thrower. Rust shares the dispenser's two independent 0–4 rolls plus three. The samples establish the observed range, without proving exact random weighting.

Use `--weather xp-flight --export-weather NEW_PATH` then `--weather xp-resume --weather-world NEW_PATH`. The original wrote ThrownExpBottle with motion and position. Both peers received its resumed flight through removal. Rust multiplayer checks compare velocity, effect, orb identifiers and value, collection and retained XP after restart in both modes, plus shattering after restart and absence on a subsequent reload.
