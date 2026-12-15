# Player arm swings

Replay against a local original 1.2.5 server in two disposable flat worlds.

```sh
python3 tests/reference_gameplay.py /path/to/server.jar --meadow swings
python3 tests/reference_gameplay.py /path/to/server.jar --meadow swing-effects
```

Two Survival clients three blocks apart wait for each other's player spawn.
With an empty hand, QA sent animation packet `0x12` with QA's entity ID
and action 1. Watcher received one `0x12` with that ID and action. QA
received none. Six consecutive requests in one write gave the same result.
A batch of actions 0, 2, 3, 6 and 7 produced no animation on either stream.
When both sent action 1 together, each received only the other player's swing.

Pairs of requests spaced 50, 100, 150, 200, 250 and 300 ms apart each
produced one swing in the recorded trial. At 350 ms both came through.
To sample repeated swings both clients sent 44 requests each at roughly
50 ms intervals. The table gives consecutive gaps measured at the receiving
socket in milliseconds, grouped by the player making the swing.

| Actor | First sample | Repeat with effects |
| --- | --- | --- |
| QA, normal | 351, 350, 350, 349, 351, 350 | |
| Watcher, normal | 350, 350, 353, 353, 346, 349 | |
| QA, Haste I | 301, 298, 299, 303, 297, 301, 349 | 301, 262, 334, 254, 297, 348, 351 |
| Watcher, Mining Fatigue I | 499, 402, 449, 452 | 459, 438, 448, 549 |

The effects trial stages both effects on the respective players and checks
each player's own effect packet before sending swings. The cadence suggests
about 7 ordinary ticks, 6 with Haste I and 9 with Mining Fatigue I at 20 TPS.
The replay prints timings because scheduling and packet delivery can vary.
It checks the identities and coalescing without enforcing exact intervals.

Bare-handed digging start and finish removed a grass block without sending
any swing to either client. Planting a fern and harvesting it with shears
also produced no swing. Repeating the harvest with a single explicit swing
immediately before digging gave Watcher one swing and QA none. Each harvest
removed the fern on both streams, spawned one fern item visible to both
and consumed one point of shears durability.

## Level II and overlapping effects

```sh
for trial in swing-ii swing-ii-creative swing-both swing-both-creative swing-mixed
do
    python3 tests/reference_gameplay.py /path/to/server.jar --meadow "$trial"
done
```

Each run checks both game modes on login and the effect IDs and amplifiers
received by each player. Both players send 240 requests each about 25 ms
apart. For the separate effects QA has Haste and Watcher has Mining Fatigue.
For the combined level II trials QA has both and Watcher is the control.
The mixed Survival run gives QA Haste I and Mining Fatigue II (listed first
in the save), and Watcher Haste II and Mining Fatigue I.

| Mode | Actor effects | Gaps | Median (ms) | Range (ms) |
| --- | --- | ---: | ---: | ---: |
| Survival | None | 17 | 350 | 300–403 |
| Survival | Haste II | 24 | 250 | 199–300 |
| Survival | Mining Fatigue II | 11 | 550 | 547–598 |
| Survival | Both II | 24 | 250 | 200–300 |
| Creative | None | 17 | 349 | 302–402 |
| Creative | Haste II | 24 | 250 | 199–300 |
| Creative | Mining Fatigue II | 11 | 551 | 499–602 |
| Creative | Both II | 24 | 250 | 200–347 |
| Survival | Haste I and Mining Fatigue II | 20 | 300 | 247–361 |
| Survival | Haste II and Mining Fatigue I | 24 | 250 | 199–305 |

At 20 TPS the medians match a gap of `7 - Haste level` ticks when Haste
is present and `7 + 2 × Mining Fatigue level` otherwise, treating absent
fatigue as zero. Haste took precedence even at a lower level. This describes
levels I and II only. Socket timing gives an estimate of the tick interval.

## Synchronizing the Rust observers

In a Windows release run, Swift recorded seven of Slow's animations
while Witness recorded eight. The joining client receives nearby players
in its initial state. Existing clients learn about arrivals on a later
server tick. A swing sent before that introduction is invisible to
that observer. The count alone cannot identify which packet was absent.

Both TCP tests now wait for each nearby observer to receive packet 14
(hexadecimal) for the players it must observe before sending swings.
The distant observer stays outside tracking range. Counts must agree
exactly among the nearby observers, with no self-echo. This changes only
when the test starts measuring.
