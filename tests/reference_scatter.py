"""Measure death drop launch packets and later stack counts from two viewpoints."""

from contextlib import closing
from math import hypot


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        a.move(x + 0.5, 4.0, z + 0.5)
        for slot in range(36, 45):
            a.select(264, slot=slot, count=1)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.pump(3.5)
        a.send(b"\x03" + string("/kill"))
        a.wait(lambda: a.health and a.health[0] <= 0)
        for peer in a, b:
            peer.pump(1.1)
            sample = [
                (eid, p, v) for eid, (s, p, v) in peer.drops.items() if s[0] == 264
            ]
            print("Launch", len(sample), sample[:4], flush=True)
            if sample:
                speeds = sorted(
                    round(hypot(vx, vz), 2) for _, _, (vx, vy, vz) in sample
                )
                print(
                    "Origin",
                    x,
                    z,
                    "heights",
                    set(p[1] for _, p, _ in sample),
                    "vertical",
                    set(v[1] for _, _, v in sample),
                    "horizontal",
                    speeds,
                    flush=True,
                )
            assert len(sample) == 9
            assert all(p == (x + 0.5, 5.3125, z + 0.5) for _, p, _ in sample)
            assert all(
                vy == 25 and hypot(vx, vz) <= 64 for _, _, (vx, vy, vz) in sample
            )
        assert a.drops == b.drops
