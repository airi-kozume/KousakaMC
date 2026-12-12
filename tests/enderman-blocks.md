# Enderman block transport

Run `python3 tests/reference_gameplay.py /path/to/server.jar --carried-block palette`
in a disposable world. Repeat with `plants`, `lift`, `place` and `death`.

Each of the sixteen roofed pens surrounds an enderman with one material.
The 42-second controls showed block IDs 2, 3, 12, 13, 46, 82, 86, 103 and
110 in metadata byte 16. The plant pens also showed 37, 38, 39 and 40.
These are positive observations. A short negative observation does not
establish that a material can never be picked up.

In the placement trial both observers saw brown wool (35, 12) appear on
the floor. Metadata 16 cleared while 17 remained 12. A separate one-health
fixture spawned with native short tags `carried` and `carriedData`.
A killing blow produced a pearl but no wool in the first run.

Rust reads these tags even with block movement disabled. The local option
`enderman_blocks = true` permits moving the observed materials and setting
down imported wool. Slot changes and block changes use one save transaction.
TCP trials place dirt and a flower for an enderman to take across X=16.
Another trial starts with wool in hand. Seeds 4088 and 341655 aim at
the middle of the adjacent cell to allow for movement inside the pen.
Returning and fresh observers verify the saved hand and wall after restart.
Separate disabled controls use the same seeds.

Exact targeting probabilities, collision checks and additional materials
need more evidence. The default preserves existing player builds. No
genuine-client results have been recorded for this feature.
