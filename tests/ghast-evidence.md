# Ghast fireballs in Minecraft 1.2.5

These black-box observations used the original 1.2.5 server (SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`), local synthetic players and disposable worlds. No genuine client verification yet.

## Charge and launch

Run `python3 tests/reference_gameplay.py "$JAR" --mob-encounter ghast --difficulty 2 --ghast-trial charge`. With a Survival target and a Creative observer, both received the following sequence.

* The ghast's metadata byte 16 began at zero. World effect 1007 arrived about 0.55 seconds after the spawn. The byte changed to one.
* Effect 1008 and the large fireball (object 63, owner the ghast) arrived about one second after spawn. The byte returned to zero.
* The cycle repeated three seconds later. Separate extended observations at initial target distances of 7, 13 and 19 blocks recorded launches near 1.05, 4.05 and 7.05 seconds after egg use.

The measured launch point was approximately four blocks forward and 2.5 above the ghast's feet. Motion between entity position reports limits precision. Rust tests verify two complete cycles including both effects, both changes in byte 16 and the matching launch position and owner. The Survival impact test now steps beyond the launch point. The previous close-range fixture stood behind the projectile's starting position.

Remaining gaps include flight and aim variation, losing sight during preparation, direct player damage versus blast damage, and original save behavior.
