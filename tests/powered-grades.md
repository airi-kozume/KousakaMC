# Minecart runs on slopes and bends

An empty cart starts beside a stone stop at X 12, Z 8. A player uses a lever to power five connected rails. Three ordinary rails follow, then four unpowered brake rails. Both players check the twelve rail states. A new observer measures the settled cart using packet 0x17. Packet positions are in 1/32 blocks. Relative movement may leave the last few units unsent.

| Course | Powered rail metadata | Original late observer X, Y, Z | Original saved travel axis | Previous Rust late position | Corrected Rust after restart |
| --- | --- | --- | --- | --- | --- |
| Level, then south | 9, 9, 9, 9, 9 | 560, 144, 372 | Z 11.630998924 | 560, 144, 376 | 560, 144, 372 |
| Climb two | 9, 9, 10, 10, 9 | 659, 208, 272 | X 20.614973166 | 659, 208, 272 | 659, 208, 272 |
| Descend two | 9, 9, 9, 11, 11 | 665, 144, 272 | X 20.792126891 | 665, 144, 272 | 665, 144, 272 |
| Climb two, then south | 9, 9, 10, 10, 9 | 560, 208, 369 | Z 11.536914286 | 560, 208, 373 | 560, 208, 369 |

Capping each horizontal component at 0.4 per tick lets the cart cover more of a bend in one tick. This changes when the cart starts braking. Two original runs showed the same outgoing packed Z samples 303 and 342 on the flat and rising courses. Sampling in a different tracker phase showed 316 and 355. Both sets fit the component limit. Straight grades retained their original positions. These tests cover unoccupied carts entering a single west-to-south curve. They do not measure the graphical ride, all junction layouts or high-speed chains of bends.

```sh
cargo test --locked a_powered_departure_climbs
for course in boost-turn boost-hill boost-down boost-bend; do
    python3 tests/reference_gameplay.py "$JAR" --rails "$course" --at 12 4 8
done
```

Add `--export-rails "$OUT/$course"` with a fresh output path to inspect the cart's native Pos in chunk (1, 0).
