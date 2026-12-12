# Note blocks in protocol 29

Original Minecraft 1.2.5 comparisons used two protocol clients on a disposable flat world with seed 12529. No production authentication or world files took part. To repeat, supply a local original jar to `python3 tests/reference_gameplay.py "$JAR" --notes tune --at 16 4 9`. Other trials are `recipe`, `instruments`, `break`, `mine`, `power`, `held`, `distance` and `reopen`.

- Eight planks around one redstone dust returned one block 25. Tuning used packet 0x36 with instrument and pitch bytes. Metadata stayed zero through 1–24, 0, 1. Glass above muted the following click. Removing it and tuning again produced 3. A held flint and steel still tuned the block.
- [The 59 measured supports](note-instruments.tsv) list block ID and instrument byte. Examples include stone 1, soul sand 2, glowstone 3, planks 4 and iron, gold and unlit redstone lamps 0.
- Starting a Survival dig sounded the current note. A finished dig dropped one block. Diamond axe mining took about 0.16 seconds, compared with 1.2 seconds for the pickaxe and a held block. Creative broke the block silently.
- A lever sounded the stored note on activation. Placing a note beside an already active lever was silent until a second lever was placed. That notification sounded pitch zero. Alternating two supplies produced no repeated note while power remained high. The native Music tile contained x, y, z, id and a byte named note. Power state is transient.
- With `--record-distance 63` the observer received the action even without the chunk. At 64 the observer received nothing. Both offsets used a half-block perpendicular displacement.

Run `cargo test --locked interop_tests::notes::` for the multiplayer regressions. They cover crafting, tuning, glass, pitch reset, Survival hits and harvesting, late arrival, listener range, power across a chunk seam, instrument selection and a clean restart. Two-way save checks passed with the following additional trials. Choose new output directories for each run.

```sh
python3 tests/reference_gameplay.py "$JAR" --notes tune --at 16 4 9 --export-records "$OUT/java"
KOUSAKA_QA_ORIGINAL_NOTE="$OUT/java" cargo test --locked musicians_craft
KOUSAKA_QA_SAVED_NOTE="$OUT/rust" cargo test --locked musicians_craft
python3 tests/reference_gameplay.py "$JAR" --notes reopen --at 16 4 9 --record-world "$OUT/rust"
```

Both directions recovered pitch 3 and tuned it to 4. Exact same-tick event ordering, unmeasured support materials, unusual obstruction shapes and genuine-client sound and particle rendering remain unverified.
