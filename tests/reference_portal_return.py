"""Run python3 tests/reference_portal_return.py /path/to/server.jar in disposable worlds.

Protocol 29, walking from the Overworld into the Nether and back. Record
from each portal entry until at least 1.1 seconds after the position/look
correction. The original sent 09, pre-chunks, 0d, 04, 68, 67, c8, 08, 2b
in both modes. No spawn position (06) or abilities (ca) during travel.
The initial Creative login and the optional Survival switch both sent ca.
"""

import argparse
from contextlib import closing
from itertools import groupby
from math import floor
from pathlib import Path
from tempfile import TemporaryDirectory

from reference_fall_restart import server
from reference_gameplay import ReferencePlayer, string
from reference_nether import portal


class Traveller(ReferencePlayer):
    def move(self, x, y, z):
        # The flat-world frame in portal() has its bottom at y=4.
        if y == 5 and not self.respawns:
            self.pump(.5)  # Drain the Survival game mode change before crossing.
            print("Before entry", self.mode, self.abilities, flush=True)
            self.packet_trace = []
        super().move(x, y, z)


def check(player, dimension, mode):
    packets = player.packet_trace
    transition = [p for p in packets if p in (6, 9, 13, 202)]
    groups = groupby(packets[packets.index(9):])
    trace = " ".join(f"{p:02x}({len(list(group))})" for p, group in groups)
    print(player.respawns[-1], "filtered", transition, "trace", trace, flush=True)
    assert transition == [9, 13]
    assert player.respawns[-1] == ((dimension, 1, mode, 256), "flat")
    expected = [(1, 0, 1, 1)]
    if not mode:
        expected.append((0, 0, 0, 0))
    assert player.abilities == expected


def return_step(player):
    x, _, y, z = player.corrections[-1]
    cx, cy, cz = map(floor, (x, y, z))
    tiles = [(a, b) for a in range(cx - 2, cx + 3) for b in range(cz - 2, cz + 3)
             if player.block((a, cy, b)) == (90, 0)]
    assert len(tiles) == 2
    dx, dz = (0, 1) if tiles[0][0] != tiles[1][0] else (1, 0)
    for a, b in tiles:
        for sign in (1, -1):
            tx, tz = a + sign * dx, b + sign * dz
            cells = [player.block((tx, cy + i, tz)) for i in (-1, 0, 1)]
            print("Step", tx, tz, cells, flush=True)
            if cells[0] and cells[0][0] in (49, 87) and cells[1:] == [(0, 0)] * 2:
                return (tx + .5, cy, tz + .5), (a + .5, cy, b + .5)
    raise AssertionError("No supported step beside the Nether portal")


def round_trip(port, mode):
    with closing(Traveller(port, "QA")) as player:
        portal(port, player, string, "creative-x" if mode else "survival-x", None)
        check(player, -1, mode)
        outside, inside = return_step(player)
        player.move(*outside)
        player.pump(16.5)  # Stay outside for the arrival cooldown.
        player.packet_trace = []
        count = len(player.corrections)
        player.move(*inside)
        player.wait(lambda: len(player.respawns) == 2, seconds=18)
        player.wait(lambda: len(player.corrections) > count, seconds=20)
        player.pump(1.1)
        check(player, 0, mode)


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("jar", type=Path)
    jar = args.parse_args().jar.resolve()
    for mode in (1, 0):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "ops.txt").write_text("QA\n")
            with server(jar, root) as port:
                round_trip(port, mode)
