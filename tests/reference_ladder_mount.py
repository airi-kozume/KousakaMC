"""Two clients inspect ladder attachments and support drops."""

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

        post = x, 4, z - 3
        place((x, 3, z - 3), 1, 1)
        a.expect({post: (1, 0)})
        place((x + 2, 3, z), 1, 65)
        assert sample("Floor", (x + 2, 4, z)) == (0, 0)
        for face, (dx, dz) in enumerate([(0, -1), (0, 1), (-1, 0), (1, 0)], 2):
            p = x + dx, 4, z - 3 + dz
            place(post, face, 65)
            assert sample("Wall", p) == (65, face)
        a.dig(post)
        assert sample("Detached", (x, 4, z - 2)) == (0, 0)
        for peer in a, b:
            print("Detached drops", sorted(v[0] for v in peer.drops.values()), flush=True)
            assert sum(v[0] == (65, 1, 0) for v in peer.drops.values()) == 4
        for i, support in enumerate([20, 44, 1, 5]):
            px, pz = x - 3 + i * 2, z + 2
            place((px, 3, pz), 1, support)
            a.expect({(px, 4, pz): (support, 0)})
            place((px, 4, pz), 3, 65)
            valid = support in (1, 5)
            assert sample("Support " + str(support), (px, 4, pz + 1)) == ((65, 3) if valid else (0, 0))
            place((px, 3, pz - 1), 1, 65)
            assert sample("Floor beside " + str(support), (px, 4, pz - 1)) == ((65, 2) if valid else (0, 0))
        for dx, dz in [(0, -1), (0, 1), (1, 0), (-1, 0)]:
            place((x + dx, 3, z - 3 + dz), 1, 1)
            a.expect({(x + dx, 4, z - 3 + dz): (1, 0)})
        for preferred in range(2,6):
            place((x, 3, z - 3), 1, 65)
            _, face = sample("Preferred", post)
            assert face == preferred
            offset = {2: (0, 1), 3: (0, -1), 4: (1, 0), 5: (-1, 0)}
            dx, dz = offset[face]
            a.dig((x + dx, 4, z - 3 + dz))
            a.expect({post: (0, 0)})
        a.select(258)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for label, px, slot in [("Axe", x + 3, 0), ("Hand", x + 1, 6)]:
            pos = px, 4, z + 3
            a.send(b"\x10" + struct.pack(">h", slot))
            assert b.block(pos) == (65, 3)
            start = time.monotonic()
            a.dig(pos)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            b.expect({pos: (0, 0)})
            print(label, pos, time.monotonic() - start, flush=True)
            a.expect({pos: (0, 0)})
