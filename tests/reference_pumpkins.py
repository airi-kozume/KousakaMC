"""Two clients inspect pumpkin orientation, support and drops."""

from contextlib import closing
import struct
import time


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position

        def sample(label, p):
            a.pump(0.18)
            b.pump(0.12)
            print(label, p, a.block(p), b.block(p), flush=True)
            assert a.block(p) == b.block(p)
            return a.block(p)

        def place(target, face, item):
            a.select(item)
            a.use(target, face, item)

        for i in range(4):
            a.send(b"\x0c" + struct.pack(">ffB", i * 90, 0, 1))
            for dx, kind in [(-2, 86), (2, 91)]:
                pos = x + dx, 4, z - 2 + i
                place((pos[0], 3, pos[2]), 1, kind)
                assert sample(f"Yaw {i*90}", pos) == (kind, (i + 2) % 4)
        place((x, 3, z + 2), 1, 1)
        place((x, 4, z + 2), 1, 1)
        place((x, 5, z + 2), 5, 91)
        assert sample("Unsupported", (x + 1, 5, z + 2)) == (0, 0)
        a.dig((x + 2, 3, z + 1))
        assert sample("Undercut", (x + 2, 4, z + 1)) == (91, 1)
        for px, support in [(x - 2, 20), (x + 2, 44)]:
            place((px, 3, z + 3), 1, support)
            place((px, 4, z + 3), 1, 86)
            assert sample(f"Base {support}", (px, 5, z + 3)) == (0, 0)
        a.select(279)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for dx in [-2, 2]:
            pos = x + dx, 4, z - 1
            start = time.monotonic()
            a.dig(pos)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            b.expect({pos: (0, 0)})
            print("Removed", pos, time.monotonic() - start, flush=True)
            for peer in a, b:
                peer.pump(0.25)
                print("Drops", sorted(v[0] for v in peer.drops.values()), flush=True)
                expected = 86 if dx == -2 else 91
                assert any(v[0] == (expected, 1, 0) for v in peer.drops.values())
