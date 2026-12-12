# Sugar cane and cactus

Use `python3 tests/reference_gameplay.py SERVER_JAR --desert-crops farm`. Every reference trial uses a temporary flat world and two protocol 29 clients. Repeat with `growth`, `contact` and `armor` in place of `farm`.

## Observed on the original server

* Cane planted on grass, dirt and sand beside water. Dry planting failed. Replacing the water with stone left the stems standing immediately. Placing stone beside a newly dry cane broke it. Digging the base of a four-block column dropped four individual pieces of cane.
* Cactus placement succeeded on sand and failed on grass and beside stone. Both crops could be stacked four high by hand. Placing stone against the lowest cactus in the column dropped all four. A separate cactus took about 0.61 seconds to break by hand.
* A native fixture initialized 42 growing columns with varied support, height and ages. Two players saw new tips grow from stages 14 and 15 over the observation period. They received no intermediate age packets. The stopped world showed an old tip at age zero beneath new growth. Three-high columns and stone-capped tips stayed unchanged at age 15. Dry cane and cactus with a blocked side could disappear on later ticks.
* A player at X 1032.70 beside the cactus at X 1033 took no damage. Moving to 1032.75 yielded one point per half second. The observer received status 2 on each hit. A full iron suit lost one durability per piece per hit. Its wearer lost one health point on the third and another on the fifth. Top contact also hurt.

## Verified on KousakaMC

Run `cargo test --locked interop_tests::desert_crops`. Four two-player Survival scenarios cover the following behaviors.

* Invalid placement preserves the supplies needed for both four-high columns. A helper removes a cactus across a chunk seam by placing a neighboring block. The grower harvests cane and both see all individual drops. The world and inventory are checked across restarts.
* Seeded plant ticks from 12529 through 12608 grow new tips. A new arrival reads the stored ages after restart. Three-high and roofed controls stay unchanged.
* Replacing water breaks cane on the next relevant neighbor update or random tick. A premature cactus mining finish returns a correction with its current age before completion.
* Bare skin and iron armor take different damage on contact. An observer checks the hurt events, and the saved outfit retains the expected wear.

The model uses the native 4-bit age and existing section random ticks. Exact timing distributions, interactions with unusual non-solid neighbors, unloaded borders, item destruction, mob contact, full natural distribution and genuine-client rendering remain open.

### Wild plants

Run `python3 tests/reference_gameplay.py "$JAR" --wild-stalks 2500 -600` against the original dedicated server on disposable seed 12529. Two observers compared 86 shared columns. They found ten cacti one to three blocks tall and nine sugar cane stands two to four blocks tall. All grew on sand, with adjacent water at soil level for each cane. Other survey locations included grass banks near 640, -800 and an independent observation of underground cane on dirt.

The Rust generator decorates fresh sand only. It uses local water checks and avoids cactus placements that would need an unloaded neighbor. It does not reproduce the original random sequence, patch sizes, underground plants or all beach placements. Existing columns are preserved. On seed 12613 the two_foragers network scenario starts beside untouched three-high plants at (-211,64,-267) and (-209,63,-260). Both players verify the plants, six drops and cleared sites across restart.
