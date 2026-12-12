# Baking in Survival

## Original 1.2.5 reference

Run `python3 tests/reference_gameplay.py "$JAR" --bakery` followed by one of the following modes. Each trial uses two protocol clients and fresh temporary records. Creative prepares the table and supports. The baker switches to Survival with six food points and zero saturation.

* `cake` and `shift` put three milk buckets above sugar, egg and sugar above three wheat. Taking the output normally and using shift-click both returned one cake and three separate empty buckets. Accepted transactions on bench slots 38–40 verified all three buckets before closing the table. The observer saw the cake in hand, and reopening confirmed the bucket locations.
* `cookie` converted cane to one sugar and wheat, cocoa, wheat to eight cookies. Substituting lapis produced no result. Eating one changed food 6 → 7 and saturation 0 → 0.2. The previous Rust value of two food points was incorrect for this release.
* `table` verified that occupied and unsupported targets rejected cake, while one air cell below a stone roof and placement on glass both worked. Six successive uses advanced block 92 through metadata 1–5 and then air, restoring two food and 0.4 saturation per slice. Starting a dig consumed a slice from another cake, bringing food to 20. Further uses left that cake untouched. Mining away the grass beneath another cake returned dirt without a cake drop.

## Rust multiplayer regressions

Run `cargo test --locked interop_tests::bakery::`. Two clients check bucket returns, placement, shared slices and restored counts across restarts for both crafting paths. Both players take two bites before a restart and one each after rejoining. The cookie trial checks the invalid ingredient, eight cookies, nutrition and seven remaining after restart. The fourth scenario covers left-click consumption, cancellation, refusing a full player, a low roof, glass support and removal of the support.

The reference did not cover a full inventory during bucket return, all possible support materials or exact continuous mining behavior. Graphical client verification is pending.

## Cake surfaces

Use a new temporary directory and an original 1.2.5 server jar to repeat the two-player course.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_SHAPES="$OUT" cargo test --locked cake_boundaries
python3 tests/reference_gameplay.py "$JAR" --shape-world "$OUT/92"
```

Each of the six cakes has a different number of bites already taken. A late observer saw 48 drops bracket the four edges of the remaining pieces. The pairs landed at packed Y=132 on grass and 146 on cake, consistent with a 7/16 top above Y=4 after subtracting the 1/8 item radius. The cake starts 1/16 inside all four edges. Each bite advances the low-X boundary by another 1/8 until the last slice disappears.

Both servers corrected a player entering the low-X edge, with the threshold bracketed to 0.0002 for every serving. Both observers saw a standing player at Y=4.4375. The original accepted Y=4.3751 but corrected Y=4.3749. Kousaka also restored the player at Y=4.4375 over the last slice after restarting. The course uses preplaced blocks with legal metadata. The separate Survival baking trials cover players actually eating the slices.
