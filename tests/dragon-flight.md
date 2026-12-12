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
