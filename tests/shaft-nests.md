# Cave spiders in abandoned mineshafts

Run the survey with the locally supplied original 1.2.5 dedicated server.
The last command opens a temporary copy of a Rust-generated mine.

```sh
python3 tests/reference_gameplay.py "$JAR" --shaft-survey 12529 1122 611
python3 tests/reference_gameplay.py "$JAR" --shaft-survey 12529 2456 -642
OUT=$(mktemp -d)
KOUSAKA_QA_NEST="$OUT/world" cargo test --locked shaft_delvers
python3 tests/reference_gameplay.py "$JAR" --dungeon "$OUT/world" --cage -112 37 88
```

The original protocol clients found cage type 59 at (1097, 42, 694)
and (2415, 23, −708). They agreed on 16 and 25 webs respectively
within five blocks along each axis. Both galleries included timber
supports beside a low cage and webs at cage level and one block higher.
No rails appeared inside either sample cube.

New Rust mineshafts can include a webbed cross gallery. Nest frequency,
web distribution and geometry are estimates. KousakaMines revision 1
suppresses a whole nest touching a generation cell without that marker.
A storage test reopens a gold block on either side of a generation
boundary and verifies that the other side retains the earlier layout.

Two Rust Survival peers saw the same cave spider and effect 2004, mined
the cage, rejoined after restart and found the opening and neighboring
web intact. Two clients on the original Java server also saw cage
description (59, 0, 0), a shared cave spider and effect 2004 when
opening the exported region. No graphical-client check yet.
