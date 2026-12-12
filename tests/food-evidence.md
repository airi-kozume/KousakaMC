# Food effects on 1.2.5

Use `python3 tests/reference_gameplay.py "$JAR" --food-effects MODE` to replay
one row. Both clients eat in Survival, observe the other player's particle
color, and record their own food, saturation, inventory and status packets.

| Mode | Observed food and saturation gain | Status |
| --- | --- | --- |
| eyes | 2 and 3.2 | Poison I for 100 ticks |
| apples | 4 and 9.6 | Regeneration I for 100 ticks |
| full | Food stayed full, saved saturation rose from 5 to 14.6 | Regeneration I for 100 ticks |
| pork | 3 and 1.8 | None |
| chicken | 2 and 1.2 | Chance of Hunger I for 600 ticks |
| flesh | 4 and 0.8 | Chance of Hunger I for 600 ticks |
| hunger | One rotten flesh per subject | Read remaining duration and exhaustion after save |

Two players with 470 ticks left on Hunger had each accumulated 3.250003
exhaustion after 130 ticks. The Rust implementation applies 0.025 per
active tick. Milk clears the effect. In a separate Creative control the
full players retained their golden apples and received no regeneration.

Five paired trials plus a ten-player trial per meat produced 83 Hunger
applications in 100 rotten flesh meals and 51 in 180 raw chicken meals.
The implementation uses 80% and 30% respectively. The finite sample
supports these rates without proving exact thresholds.

Run `cargo test --locked -- interop_tests::food_effects::`. Two Rust peers
test poisoning and recovery, eating while full, saved nutrition, and both
sides of each chance threshold. Seed 7 gives rolls 87 and 4. The meat
replay verifies milk, observer color, retained Hunger after restarting,
saturation loss and ordinary raw pork nutrition. No graphical client test
has been performed for this change.
