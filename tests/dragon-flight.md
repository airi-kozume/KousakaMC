# End dragon flight through structures

Use disposable mixed-material chambers with the local reference server.
The Rust test writes a copy of each chamber before anyone enters.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_FLIGHT="$OUT" cargo test --locked dragon_flight
for trial in dragon-wall dragon-more
do
    python3 tests/reference_gameplay.py "$JAR" --end "$OUT/$trial" --end-trial "$trial" --at 8 129 19
done
```

At (8.5, 128, 8.5) the live dragon starts inside a matrix spanning
X and Z 3 through 13 and Y 125 through 134. Two independent connections
compare all 1,210 cells after it passes.

* On Java the mixed chamber lost examples of stone, planks, glass,
  gold blocks, glowstone and stone bricks. Bedrock, obsidian and
  End stone stayed. The first three passes removed 225, 223 and
  222 blocks. A later replay cleared 209. No pickups appeared.
* A second chamber lost examples of grass, dirt, cobblestone, sand,
  gravel, gold ore, iron ore, coal ore, logs, sponge, lapis ore and
  blocks, sandstone, iron blocks, bricks, bookshelves, moss stone,
  diamond blocks, snow blocks, netherrack and Nether brick.
  Gravity can account for some of the missing sand and gravel.

Rust with `dragon_blocks = true` limits destruction to these 27 materials
in the End. Both clients agree on the cleared cells and check again
after restart. Without the option, blocks survive flight. The head and
body volumes are approximate. The tests establish material behavior
and persistence, without requiring a particular trajectory or matching
the number of cleared blocks. Wing knockback, resistance slowing, other
materials, block entities and visual effects still need comparisons.

## Dragon head contact

Export the two platforms before running the paired comparison. Use a new
destination for each export. The original server chooses a fresh path, so a
65-second trial can end without an approach. The probe reports an error if
neither peer was hit. Repeat with difficulty 0, 1, 2 or 3.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_CONTACT="$OUT/contact" cargo test --locked two_survivors_share
python3 tests/reference_gameplay.py "$JAR" --end "$OUT/contact" --end-trial dragon-contact --at 3 80 7 --difficulty 2
```

The original starts at (8.5,128,8.5) with two unarmored Survival players on
End stone at (3.5,80,7.5) and (8.5,80,7.5). Both clients observed the same
dragon. Each difficulty produced 20 to 10 health on first contact. A Normal
pass at packed yaw 67 traveled east. At 20.47 and 20.57 seconds the clients
lost 10 health each, with the second reporting status 2 and a velocity packet.
Another pass at yaw 239 went toward decreasing X and Z, and hit the first
player when the latest body position was (4.5,81.72,12.53). These observations
support a head ahead of the body, with zero yaw facing north. They do not
establish exact hitbox boundaries.

Rust starts the dragon lower, approaching the second platform from the south
to keep the pass reproducible. Both observers wait for the other's hurt status
and check their own status, health, body yaw and position before the body
reaches the platform. The approach leaves time for both login protection
periods to expire. An earlier closer setup sometimes measured a second
pass after health regeneration. The head volume and flight remain estimates.
The strike uses ordinary melee impulse. Wing forces are still unverified.
