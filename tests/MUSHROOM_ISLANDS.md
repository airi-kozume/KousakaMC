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
