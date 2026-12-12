# Grass, ferns and flowers

## Dedicated server observations

Use two wired clients with fresh flat land via `python3 tests/reference_gameplay.py "$JAR" --meadow grow` or `--meadow flowers`. The helper equips test items and prepares soils using Creative before Survival cuts. Both observers compare the plots. All trials ran locally against an unmodified 1.2.5 server.

* On flat grass five trials yielded 23, 22, 22, 19 and 27 new plants on the first bone meal application. After three applications the plots held 39, 44, 40, 34 and 42 plants. The hotbar decremented once per dose, including when a plant already stood at the center. The 199 cells across all five finished plots included tall grass (31:1), 14 yellow flowers and 5 roses. Shearing the four nearest grass cells yielded four grass items with metadata 1 and took four durability.
* Fern, yellow flower and rose placement on dirt, grass and farmland succeeded. Placement on sand, stone and mycelium failed. Shearing one fern and one yellow flower yielded a fern (31:2) and the flower (37:0), costing one durability in total. Breaking the dirt below a rose yielded dirt and a loose rose.
* The bench accepted a single yellow flower for two dandelion yellow dyes and one rose for two rose red dyes.

## Rust regressions

Run `cargo test --locked interop_tests::meadow::`. One pair of Survival players fertilizes a field at (15,3,15), compares each resulting plot, keeps stone and dirt controls clear, shears the nearest grass, and checks durability and plant persistence after restart. Another pair plants across the six soil types, shears a fern and a flower, crafts each dye and checks retained equipment and inventory after restart.

Plant distribution is a statistical approximation. Uneven terrain, low light, additional dyes and exact flower selection probabilities remain outside the comparison. Graphical client confirmation is outstanding.
