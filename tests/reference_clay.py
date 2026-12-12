"""Measure the number of loose clay entities per mined block."""

from contextlib import closing
import struct


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        pos = x + 3, 4, z
        a.select(82)
        a.use((x + 3, 3, z), 1, 82, 0)
        for peer in a, b:
            peer.expect({pos: (82, 0)})
        a.select(277)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.dig(pos)
        a.pump(0.35)
        a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
        for peer in a, b:
            peer.expect({pos: (0, 0)})
            peer.pump(0.35)
            drops = sorted(v[0] for v in peer.drops.values() if v[0][0] == 337)
            print("Clay", pos, drops, flush=True)
            assert drops == [(337, 1, 0)] * 4
