# Pumpkin and melon farming

## December 12 reference observations

Run `python3 tests/reference_gameplay.py SERVER_JAR --stems` on a local original 1.2.5 server. The runner creates a disposable flat world on seed 12529, plants 24 stems, and has a second client observe their growth. The first trial with grass between stems produced both fruit types by 155 seconds. With tilled land and irrigation between stems the trial saw both by 54 seconds. Individual waiting times vary. Each planted stem reached stage 7 with one dose of bone meal. Fruit appeared in a horizontal neighbor with metadata zero. Land tilled between the stems read as dirt under the new fruit.

Use `--stem-harvest hand` or `--stem-harvest axe` in place of `--stems` for the shorter crafting, planting and harvesting trial. The workbench produced four seeds from a pumpkin, one seed from a melon slice and a melon block from nine slices. A mature stem still consumed a dose of bone meal in Survival. Breaking stems removed them immediately. Five trials using separate immature and mature rows yielded 0, 1, 2, 4 and 7 seeds per 20 young stems and 32, 26, 30, 35 and 33 per 21 mature stems. Each drop was an individual item. Bare hands took about 1.5 seconds to remove either fruit. A diamond axe broke a pumpkin on the early finish packet at about 0.25 seconds. A melon still took 1.5 seconds. A separate cross-check with an earlier finish packet recorded 0.164 to 0.197 seconds for pumpkin.

The original trial `--enchanted-tool 278 33 1 103` produced a whole melon with Silk Touch. Two runs of `--enchanted-tool 278 35 3 103 --tool-rounds 12` and `--tool-rounds 30` with Fortune III produced three to nine slices. An independent run of 24 more yielded the same range.

## KousakaMC evidence

Run `cargo test --locked interop_tests::stems`. Three two-player Survival scenarios cover the following behaviors.

* An invalid face and wrong soil leave the seed intact. The players sow, replay random ticks, fertilize and restart. Both see the saved growth stage and spent inventory. They harvest two fruits across a chunk boundary, see the same individual drops and grow new fruit from the original stems. Seeds 12546, 12660 and 13110 select the relevant growth rolls.
* The gardeners craft both seed types and a melon block, recover the placed block with Silk Touch, mine another with Fortune III and reopen the inventory.
* Two rows of mature stems are harvested directly and by removing the last supporting farmland in each row. The players compare seed drops and the test checks the world after shutdown.

The soil, light and crowding model extends the existing wheat random ticks. Exact growth probabilities, seed rolls, Fortune weighting and the full range of soil and lighting edge cases remain uncertain. The timing comparisons use synthetic clients. Genuine-client acceptance remains open. Try planting both seeds from a mineshaft chest beside irrigated farmland, fertilizing them and harvesting each fruit twice.

## Fire cross-check

Run the reference player with `--stem-fire`. Two clients watched 14 netherrack flames spread beside two rows of crops. After 65 seconds, all eight mature stems and four fruit blocks retained their original block IDs. Both wool controls disappeared. In the combined KousakaMC implementation, `flames_consume_wool_but_leave_the_crop_row_intact` compares two Survival observers of a seeded fire tick with each fruit and both mature stems next to a hearth. A wool control in the neighboring chunk catches fire.

## Placed fruit and jack o’lanterns

Use `--pumpkins` on the original server. Two clients saw pumpkin and lantern metadata 2, 3, 0 and 1 at yaw 0, 90, 180 and 270. Placement beside a floating block, on glass and on a bottom slab failed. Removing the floor under an existing lantern left it in place. Mining with a diamond axe yielded one item of the original block type and damage zero in about 0.2 seconds. The existing stem trial still produces metadata zero.

Rust builders spend four of each in Survival, undercut one lantern, restart and check all eight faces and light 14 on the next column. They also compare both drops. Exact support rules on other partial blocks remain open.

### Natural fruit

In six Java views, `--wild-stalks -620 432` on seed 12529 found three plains pumpkins at (−578,68,467), (−583,68,469) and (−581,69,474), over grass or dirt, with metadata 2 or 3. The other sampled views contained none. This supports sparse clusters with varying directions. It does not establish a particular noise function, abundance or biome exclusion.

New Kousaka plains use independent patch origins and sample nearby exposed grass. Two Survival foragers on seed 12613 harvested the fruit at (12,95,−181). The second player picked up the drop, crafted four seeds in the personal grid and retained the stack across restart. Both checked that two adjacent pumpkins remained and the harvested one stayed gone.
