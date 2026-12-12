# Mushroom Island and Mushroom Island Shore

## Original 1.2.5 observations

Run `python3 tests/reference_gameplay.py "$JAR" --island 4 404 -523` to generate a disposable Java world and survey it through two protocol clients. The sampled area depends on streaming timing. Both clients agreed on biome arrays and terrain tops across 125 shared columns on the recorded run.

| Biome | Horizontal sites | Surface Y | Surface counts below vegetation |
| --- | ---: | --- | --- |
| 14 | 13,775 | 62–98, mean 69.89 | 11,108 mycelium, 2,652 water, 15 dirt |
| 15 | 12,197 | 62–86, mean 62.03 | 12,168 water, 29 mycelium |

The island had 81 brown and 14 red small mushrooms, nine giant brown mushrooms and six giant red ones. Giants occupied five through seven layers, from the first stem block through the cap. The giants had dirt underneath. Sand and dirt predominated on the underwater shelf. The probe also saw clay.

## KousakaMC tests

Run `cargo test --locked island -- --nocapture` and `cargo test --locked interop_tests::mushrooms::`.

* A 64-column survey of native seed 12613 around (960, 0) found 5,329 mycelium sites, 1,050 water sites in biome 14 and 4,890 water sites in biome 15. It found 45 brown and ten red small mushrooms and three brown and five red giants. Generated caps reuse the shapes tested in planted mushroom trials.
* Two Survival clients checked a brown cap extending across the X=944 chunk boundary. They harvested a small brown mushroom, saw the same item entity, planted a red mushroom in its place, restarted, and verified the replanted mushroom and intact cap.
* The region policy test saves one side of a generation boundary, then generates the opposite side, twice in each order. Version 4 joins the island across the boundary. Version 3 keeps the ocean on both sides. The original saved column stays byte-identical in both cases.

The location algorithm, relief, spacing and densities are independent approximations. The current shore stays submerged and lacks targeted clay patches. This evidence covers original server observations and synthetic clients only. No genuine client check was performed.

## Initial herds and later births

The original `--island 4 404 -523` run gave both observers 42 adult mooshrooms in several groups on newly populated land. Adding `--no-herds` disabled animal spawning. Neither observer retained a herd, though the first saw 27 of these entities destroyed shortly after creation.

`--island-pasture MODE` imports a populated, flat 13×13 column area. The mixed pasture repeats eight blocks of mycelium, four grass and four dirt. Two clients watched for 820 world ticks. These are individual runs. Counts vary.

| Mode | Biome | Start time observed | Shared adult mooshrooms |
| --- | --- | ---: | ---: |
| 14 | Island | 6339 | 10 |
| 15 | Shore | 6339 | 10 |
| 14-night | Island | 18339 | 9 |
| 14-mycelium | Island, all mycelium | 6339 | 0 |

All 29 shared births on mixed pastures were over grass. Open sky worked at night. This supports distinguishing terrain population from later spawning. The light threshold and shaded sites need further comparison.

The Rust `island_herds` test visits fresh seed 12613 near (985, 68, -9) with animal spawning disabled and enabled. Two players agree on nine adults, shear one and see its replacement and five mushroom drops. The save retains eight mooshrooms and one cow through restart. The `island_and_shore_grass` test replays hostile and passive draws with seed 7 at midnight on a striped pasture. Both clients see four adult mooshrooms on grass across the two biomes.

Fresh herd frequency, group sizes and offsets are estimates. Groups stay in their owning chunk, and later animal passes use the existing KousakaMC population budget and spacing. Generation skips herds when disabled, avoiding the short-lived Java spawn packets. Existing populated chunks receive no new terrain herds.

### Movement during join

An integrated run failed when a test looked for an adult still at (985, 68, -7) after streaming. A replay of `cargo test --locked island_herds -- --nocapture` showed the same entity 1073741824 at fixed-point positions (31534, 2176, -207) and (31524, 2176, -191) on the two initial snapshots. The latter has crossed into Z=-6. Both clients received the same nine distinct IDs.

The pre-tick check validates all nine distinct spawn sites and IDs, the exact original site, biome and mycelium. The two live players compare unique IDs, and the player with shears selects the closest adult using the most recent movement packets. The restart still requires exactly eight mooshrooms and one ordinary cow.
