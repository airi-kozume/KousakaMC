# Ghast fireballs in Minecraft 1.2.5

These black-box observations used the original 1.2.5 server (SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`), local synthetic players and disposable worlds. No genuine client verification yet.

## Charge and launch

Run `python3 tests/reference_gameplay.py "$JAR" --mob-encounter ghast --difficulty 2 --ghast-trial charge`. With a Survival target and a Creative observer, both received the following sequence.

* The ghast's metadata byte 16 began at zero. World effect 1007 arrived about 0.55 seconds after the spawn. The byte changed to one.
* Effect 1008 and the large fireball (object 63, owner the ghast) arrived about one second after spawn. The byte returned to zero.
* The cycle repeated three seconds later. Separate extended observations at initial target distances of 7, 13 and 19 blocks recorded launches near 1.05, 4.05 and 7.05 seconds after egg use.

The measured launch point was approximately four blocks forward and 2.5 above the ghast's feet. Motion between entity position reports limits precision. Rust tests verify two complete cycles including both effects, both changes in byte 16 and the matching launch position and owner. The Survival impact test now steps beyond the launch point. The previous close-range fixture stood behind the projectile's starting position.

Remaining gaps include flight and aim variation, losing sight during preparation, and original save behavior.

## Returning a large fireball

Repeat the command with `--ghast-trial reflect`, `distant` and `return`. The original ghast moves unpredictably. A shot can be too far away when Walker swings, and a reflected shot can miss.

* After a close punch looking up at pitch −70°, both original peers saw velocity (0, 7517, 2736) and then (0, 7855, 2859). Scout joined in flight. The same object now named Walker as owner and carried acceleration (0, 751, 273). The distant control left the original ghast owner and acceleration intact.
* On a successful return aimed at the firing ghast, both observers saw a strength-one explosion, death and five XP in orbs worth 3, 1 and 1. Separate packet traces showed hurt followed by death. The observations establish a lethal return against an ordinary healthy ghast, without determining its raw damage value.
* Rust network tests cover the redirected velocity, a distant second player's failed punch, ownership and direction for a new arrival, a return against the shooter, both statuses, matching explosion and orb identities, and ghast removal from the saved chunk. Moving orbs can first reach observers on different ticks, so the check compares each orb's ID and XP value.

Deflection uses the existing six-block attack range. The precise original boundary, deflection by another projectile, credit after the reflector disconnects and persistence of a ghast projectile in flight remain unverified.

## Player contact and blast

Use `--mob-encounter ghast --difficulty 2 --ghast-trial high` or `low`, then add `--ghast-fireproof` to repeat after drinking Fire Resistance. A peer intercepts the moving shot and an observer checks the explosion. Repeat attempts that miss the chosen distance band.

* Outside the two-block explosion radius, a direct hit left 16 HP on Easy, Normal and Hard. On Normal the protected player retained all 20 HP at distance 2.212.
* At distances 1.696 and 1.262 on clear flat terrain, the first unprotected health packet showed 16 and 15 HP respectively. Protected players had 18 HP at 1.698 and 17 HP at 1.487. These samples fit an initial four points on contact with only excess blast damage added. Fire Resistance removes contact damage while leaving the full blast.
* Add `--armor-piece 298 1 4 --armor-piece 301 1 4` for a leather cap and boots with Fire Protection IV. Repeat with enchantment 4 or 3. Outside blast range, samples left 19 HP with Fire or Projectile Protection and 17 with Blast Protection. Each piece took one wear in those three trials.
* Rust TCP tests compare the two observers' explosion and hurt reports, the player's health and equipped item wear across ten trajectories and equipment combinations. The armor passes for contact and any excess blast are inferred. The original sometimes delivered a later additional damage point or extra armor wear. Exact secondary damage timing, shielding by terrain and fire after a blast remain open.
