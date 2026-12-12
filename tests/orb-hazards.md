# Experience orbs in currents and damaging blocks

Reproduce with an empty temporary directory and the supplied original 1.2.5 server.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_ORB_COURSE="$OUT/world" cargo test --locked -- orb_hazards orb_lava
python3 tests/reference_gameplay.py "$JAR" --orb-course "$OUT/world" --export-orbs "$OUT/saved"
```

Two protocol clients follow 32 distinct native XPOrb values outside attraction range.
A third client then inspects the surviving values. Java and Rust agree on ten survivors.
The Rust course also returns both initial viewers after a clean restart.

* East and west channels move orbs away from X 4.5. A still channel leaves the
  control centered. Fresh snapshots place resting centers at packed Y 100 on
  a channel bed at 3 and Y 132 on grass or under water at 4. A foot-height
  spawn also settles at 132. Java sometimes briefly lifts that sample.
* Ordinary health 5 orbs falling from Y 60 into cactus, fire and lava all
  disappear. Health 60 prolongs cactus contact by about 2.75 seconds and
  fire contact by about 1.4 seconds. A burning health 5 orb survives under
  water with Health 5 and Fire -1. A dry counterpart burns away.
* Lava produces upward velocity 1568 in packet 0x1c. Paired Java clients
  measured these removal delays for increasing health, relative to the first
  contact. The enclosed health 60 sample remains in the pit.

| Health | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Seconds | 0 | .05 | .05 | .10 | .65 | 1.15 | 1.30 | 1.35 | 1.40 | 2.00 | 2.05 | 2.10 |
| Ticks | 0 | 1 | 1 | 2 | 13 | 23 | 26 | 27 | 28 | 40 | 41 | 42 |

Landing the center near Y 4.72, 4.73, 4.27 and 4.28 yields delays of 1,
14, 2 and 1 ticks respectively for health 5. The model uses .275 and .725 as
the lower and upper boundaries of deeper immersion. The exact endpoints,
multi-layer lava and partial fluid edges remain uncertain.

The deterministic Rust replay checks these 16 removal times, saves and
reloads during burning, then checks native Health 44 and Fire 95 at Age 180.
An original save showed those values and a second save at Age 185 showed
Health 44 and Fire 90. A separate high-health control on Java saved Health
220 as signed short -36. The simulation preserves the low byte on read.

Exact random lateral spray, packet cadence and initial ejection from solid
blocks remain unverified. The tests use automated clients and native saves.
Genuine client rendering has not been checked.
