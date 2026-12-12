# Lava recession on the original server

The fixture holds seven isolated cells and 21 stone-lined three-cell runs
with no source. All start as flowing lava with a scheduled tick. Isolated
cells use level 2, runs use levels 2, 4 and 6. The original reads the same
initial column as the Rust multiplayer test. The two observers sample the
block IDs and metadata together, and the tool counts pending ticks in the
stopped first column.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_DRAIN="$OUT/lanes" cargo test --locked paired_miners_watch
python3 tests/reference_gameplay.py "$JAR" --lava-drain "$OUT/lanes"
```

| Original trial | Isolated cells gone | Runs starting to recede | Runs retaining a flowing head |
| --- | ---: | ---: | ---: |
| 1 | 7 | 5 | 16 |
| 2 | 7 | 10 | 11 |
| 3 | 7 | 4 | 17 |
| 4 | 7 | 3 | 18 |
| 5 | 7 | 2 | 19 |

At about 1.5 seconds a receding run typically had a flowing level 6
head and two air blocks. A retained run had flowing 2, stationary 4 and
stationary 6. In runs 3 and 4 the first column had zero pending ticks after
12 seconds despite many retained heads. In trial 5 there were two pending
ticks. Longer recordings showed some heads change after tens of seconds and
others still present past 100 seconds. Starting a fresh trial can change
which streams recede. There is no single expected completion time.

Rust uses a one-in-four chance for a horizontal lava level to recede when
a weaker contributor remains, based on the observed 24 of 105. A deferred
head can try again on random block updates or when a neighbor changes.
The random retry rate is an estimate. The original can remove downstream
blocks in the same tick, while Rust still evaluates scheduled cells against
a common snapshot. No changes to ordinary source placement, water timing
or Nether spread are intended.

The Rust test gives the two observers the same 21 lanes and seven controls,
sets the scheduled draw seed to 12529, then checks a mixture of stalled
and draining lanes. A returning client sees the same heads after restart.
The test replays section draws from 12529 through 12768 to exercise delayed
heads on the wire. The separate spring bucket test uses scheduled seed 6
at pickup and targets extra block updates only at the revisited spring.
This avoids assuming all lava drains within a real-time test deadline.
Neither test changes the production tick rate. With 20 seconds of warm-up
on the original spring course, both observers still saw level 2 at the mouth
and level 6 at the tip 180 seconds after collection in one trial.
