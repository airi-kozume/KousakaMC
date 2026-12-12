# Player throws in protocol 29

These black-box trials use the original Minecraft 1.2.5 server (SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`) with two synthetic players and a disposable flat world. No genuine-client trials yet.

## Snowballs

Run `python3 tests/reference_gameplay.py /path/to/server.jar --weather snow-player`. Repeat with `snow-survival` and `snow-creative`. The snowball and egg trials use the weather fixture for its world and player position helpers. The skies are clear.

* Both peers received object 61 with data zero, then a velocity packet. When aiming level along +Z from (9.5, 4, 8.5) both saw (298, 176, 272) in wire units. Initial Z velocities were near 12000. Rust reuses the potion launch transaction with a distinct speed, pitch and object type. Exact spread is approximate.
* A stack of 16 became 13 after three throws in Survival. It stayed at 16 in Creative. Both peers saw cow hurt events. The player target three blocks away remained at 20 HP with no hurt or recoil packets.
* Run `--weather snow-flight --export-weather NEW_PATH` followed by `--weather snow-resume --weather-world NEW_PATH`. The native chunk contained a Snowball with position and motion, without shooter identity. Both peers observed the flying projectile after restart through removal. Rust retains shooter identity while live and resumes an anonymous snowball after loading. Post-restart mob impact behavior is unverified.
* Rust TCP tests verify throw and velocity packets, cow recoil without losing health in both modes, three throws at a player, depletion, returning players seeing the final snowball mid-flight, and absence on a later restart.
