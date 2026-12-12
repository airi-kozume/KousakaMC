"""Two clients inspect fence gate and trapdoor metadata, support and power."""

from contextlib import closing
import struct


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position

        def look(yaw):
            a.send(b"\x0c" + struct.pack(">ffB", yaw, 0, 1))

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
            p = x - 2 + i, 4, z + 2
            look(90 * i)
            place((p[0], 3, p[2]), 1, 107)
            assert sample("Gate", p) == (107, i)
            look(90 * i + 180)
            a.use(p, 1, 107)
            assert sample("Reverse", p) == (107, (i ^ 2) | 4)
            a.use(p, 1, 107)
            assert sample("Close", p) == (107, i ^ 2)
            a.dig((p[0], 3, p[2]))
            assert sample("Undercut", p) == (107, i ^ 2)
        post = x, 4, z - 2
        place((x, 3, z - 2), 1, 1)
        a.expect({post: (1, 0)})
        for face, (dx, dz) in enumerate([(0, -1), (0, 1), (-1, 0), (1, 0)], 2):
            p = x + dx, 4, z - 2 + dz
            place(post, face, 96)
            assert sample("Trap", p) == (96, face - 2)
            a.use(p, 1, 96)
            assert sample("Open", p) == (96, face + 2)
            a.use(p, 1, 96)
            assert sample("Shut", p) == (96, face - 2)
        place((x + 2, 3, z), 1, 96)
        assert sample("Floor", (x + 2, 4, z)) == (0, 0)
        a.dig(post)
        assert sample("Detached", (x, 4, z - 1)) == (0, 0)
        p = x + 2, 4, z - 2
        place((x + 2, 3, z - 2), 1, 107)
        place((x + 2, 3, z - 1), 1, 69)
        for label in ["Power", "Release"]:
            a.use((x + 2, 4, z - 1), 1, 69)
            assert sample(label, p) == (107, 5 if label == "Power" else 1)

        place((x + 1, 3, z), 1, 1)
        place((x + 1, 4, z), 5, 96)
        for label in ["TrapPower", "TrapRelease"]:
            a.use((x + 2, 4, z - 1), 1, 69)
            assert sample(label, (x + 2, 4, z)) == (
                96,
                7 if label == "TrapPower" else 3,
            )
