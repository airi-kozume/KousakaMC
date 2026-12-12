# Item repairs on the crafting grid

Reproduce using `python3 tests/reference_gameplay.py "$JAR" --repairs tools`, then rerun with `armor` and `bench`. Each probe prepares independent inventory records in a disposable save. One Survival client places two items in opposite grid corners, takes the output, shows it in hand and returns it to inventory. Another client checks item ID and damage for every held result. The crafter then opens a fresh workbench window to check each output tag and the empty second slot.

## Original 1.2.5 observations

Two diamond picks at damage 1000 yielded one pick at 283. This included the trial pairing Efficiency with Unbreaking. Two iron picks at damage 240 and 210 yielded a pick at 175. Both recipes matched in the personal grid and the 3×3 workbench. Mixed iron and diamond picks gave no result. Two unused diamond picks produced one unused pick.

The twelve personal tool pairs, five armor pairs and two bench pairs all fit the sum of remaining durability plus 10% of maximum durability rounded down, capped at full durability. The trials included wood, stone, iron, diamond, gold, tools with enchantments, shears, fishing rods, a bow, flint and steel and every armor material. No result retained an item tag. Inputs and exact damage values are recorded in `reference_repairs.py`.

## Rust network scenarios

Run `cargo test --locked interop_tests::repairs::`. The Rust clients repeat these grid combinations and controls and reload the unenchanted results after a clean server restart. A repaired diamond pick then mines stone while a second player checks the cobblestone drop and the wear increment to 284.

These probes sample representative item classes and standard enchantment tags. Shift-click repair, nonstandard saved tags and a genuine graphical client remain unverified.
