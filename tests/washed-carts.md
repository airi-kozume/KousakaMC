# Unoccupied minecarts on wet and dry ground

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_WASHED_RAILS="$OUT/world" cargo test --locked unrailed_carts
python3 tests/reference_gameplay.py "$JAR" --rails washed --rail-world "$OUT/world" --export-rails "$OUT/saved"
```

Each lane pairs a submerged cart with one on dry grass. The unpowered
passenger, freight and furnace carts show no additional drift or water drag.
Two original observers tracked them throughout and a third measured settled
cart positions. Both Kousaka players and a late viewer saw the same settled
positions, which also survived a clean restart.

| Input and starting state | Wet final packed X | Dry final packed X |
|---|---:|---:|
| Resting passenger, east current | 144 | 368 |
| Resting chest, west current | 144 | 368 |
| Grounded furnace, speed .2 | 150 | 374 |
| All three types falling from Y 16, speed .2 | 247 | 469 |
| Grounded passenger, speed 1 | 252 | 380 |
| Passenger without ground flag at floor, speed 1 | 169 | 393 |

An additional Java save with speed .2 gave .2 displacement with OnGround
set and .4 without. Speed 1 yielded .4 and .8 respectively. Thus the model
caps horizontal components at .4 and halves grounded velocity before the
step. Previously the grounded furnace coasted to packed X 156. The original
airborne samples traveled 3.227300 and 3.186632 blocks, consistent with
five percent drag on ticks ending in air. The wet floor is one block lower.

Java tracking positions for existing viewers sometimes differed by several
packed units from fresh spawns and native saves. The test compares exact
fresh positions. Packet cadence and the effect on occupied carts remain
unverified on the original. No graphical client was used.
