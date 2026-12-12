"""Original stair orientation, upper slabs and joining half blocks."""

from contextlib import closing
import struct


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position

        def use(p, face, item, damage=0):
            a.select(item, damage=damage)
            a.use(p, face, item, damage)

        def at(label, p):
            a.pump(0.15)
            b.pump(0.1)
            print(label, p, a.block(p), b.block(p), flush=True)
            assert a.block(p) == b.block(p)
            return a.block(p)

        def post(px, pz):
            for y in (3, 4):
                use((px, y, pz), 1, 1)
                a.expect({(px, y + 1, pz): (1, 0)})
            a.dig((px, 4, pz))
            a.expect({(px, 4, pz): (0, 0)})
            return px, 5, pz

        for i in range(4):
            a.send(b"\x0c" + struct.pack(">ffB", i * 90, 0, 1))
            px = x - 2 + i
            use((px, 3, z + 2), 1, 53)
            assert at("Lower", (px, 4, z + 2)) == (53, [2, 1, 3, 0][i])
            top = post(px, z - 2)
            use(top, 0, 67)
            assert at("Inverted", (px, 4, z - 2)) == (67, [6, 5, 7, 4][i])
        p = x - 2, 4, z
        use((p[0], 3, z), 1, 44, 2)
        assert at("Bottom", p) == (44, 2)
        use(p, 1, 44, 2)
        assert at("Join", p) == (43, 2)
        assert at("Above", (p[0], 5, z)) == (0, 0)
        top = post(x + 2, z)
        q = x + 2, 4, z
        use(top, 0, 44, 5)
        assert at("Upper", q) == (44, 13)
        use(q, 0, 44, 5)
        assert at("JoinDown", q) == (43, 5)
        r = x, 4, z + 1
        use((x, 3, z + 1), 1, 44, 1)
        use(r, 1, 44, 3)
        assert at("Different", r) == (44, 1)
        assert at("DifferentAbove", (x, 5, z + 1)) == (44, 3)
        use(p, 5, 44, 4)
        assert at("Side", (x - 1, 4, z)) == (44, 4)
        use(p, 5, 44, 4)
        assert at("SideAgain", (x - 1, 4, z)) == (43, 4)
        a.select(278)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for pos, variant in [(p, 2), (q, 5), ((x - 1, 4, z), 4)]:
            a.dig(pos)
            a.pump(0.7)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            for peer in a, b:
                peer.expect({pos: (0, 0)})
                peer.pump(0.15)
                peer.wait(
                    lambda: sum(v[0] == (44, 1, variant) for v in peer.drops.values())
                    == 2
                )
                print(
                    "Drops", pos, sorted(v[0] for v in peer.drops.values()), flush=True
                )
