# Wild ocelots in the two jungle biomes

## Reproducing the historical survey

With an unused directory and a local copy of the original 1.2.5 server, run

```sh
KOUSAKA_QA_CAT_GROUNDS="$PWD/target/cats" cargo test --locked peaceful_jungle_census
python3 tests/reference_gameplay.py "$JAR" --forest 1280 -256 --cat-census both --difficulty 0
for mode in animals monsters both; do
    python3 tests/reference_gameplay.py "$JAR" --cat-grounds target/cats --cat-census "$mode" --difficulty 0
done
```

The first survey uses fresh terrain on seed 12529. Two clients in a preliminary 28-second trial saw ten shared ocelots. Two adults each had a pair of kittens at the same coordinates. At (1301,72,-265), the observer received ages 0, -23987 and -23987. Both recorded grass under the family.

The second survey imports copies of a grass, persistent leaves, dirt and stone test plot with floor heights 61 through 64 in Jungle, Jungle Hills and Forest control lanes. Each trial records spawn coordinates, age, support and destruction for 20 seconds. The results vary between fresh trials.

| Java spawn settings on Peaceful | Shared ocelots | Shared kittens | Ocelots destroyed on both clients |
| --- | ---: | ---: | ---: |
| Both enabled, three trials | 0, 12, 5 | 0, 0, 2 | 0, 0, 0 |
| Animals only | 0 | 0 | 0 |
| Monsters only, two trials | 8, 17 | 2, 6 | 8, 17 |

With both enabled, an adult and two kittens appeared at (-16,65,4) with ages 0 and twice -23996. A second trial with animals disabled showed the adult at (1,63,-21) and both kittens at age -24000 before removal. No birth on a leaf, dirt, stone or below feet height 63 was confirmed. These packet observations cannot rule out rarer cases. The original also sent transient hostile packets on Peaceful.

## Rust verification and limits

The natural monster pass can now produce wild ocelots on grass in Jungle and Jungle Hills, in daylight and on Peaceful. Both spawn settings must be on for persistent families. Rust omits the immediately removed entities when animals are disabled. The hostile species and monster spawners retain their Peaceful guard. The chance per pass, local limit of four adults and one-in-seven chance of twins are estimates. Exact pack scheduling, leaf spawns, group spillover at biome boundaries and full despawn parity remain open.

Two Survival clients check seeded attempts 29 and 150 on the plot, compare type 98, age, untamed metadata and support, then see all six animals after a clean server restart. A separate pair observes natural entries on a generated jungle on seed 12613. These tests inject repeatable draws into the periodic spawning path, with ordinary random spawning disabled to isolate the actors. Neither test uses eggs or a genuine graphical client.
