"""Painting orientation and drops with two original-server observers."""

from contextlib import closing
import struct


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        a.move(x + 0.5, 4, z + 0.5)
        b.move(x + 3.5, 4, z + 0.5)
        a.select(1)
        p = (x, 4, z + 2)
        for dx in (range(-2, 3) if mode == "wall" else [0]):
            for y in (range(4, 9) if mode == "wall" else [4]):
                a.use((x + dx, y - 1, z + 2), 1, 1)
        a.expect({p: (1, 0)})
        if mode == "wall":
            p = (x, 5, z + 2)
            a.expect({(x + 2, 8, z + 2): (1, 0)})
        a.select(321, count=12)
        if mode == "faces":
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)
        for face in (
            [2, 3, 4, 5] if mode == "faces" else [2] * 150 if mode == "wall" else [2]
        ):
            prev = set(a.paintings)
            a.use(p, face, 321)
            a.wait(lambda: bool(a.paintings.keys() - prev))
            (eid,) = a.paintings.keys() - prev
            b.wait(lambda: eid in b.paintings)
            a.pump(0.025)
            assert a.paintings[eid] == b.paintings[eid]
            assert a.paintings[eid][1] == (*p, {2: 0, 3: 2, 4: 1, 5: 3}[face])
            print(
                p,
                face,
                eid,
                a.paintings[eid],
                b.paintings[eid],
                a.slots.get((0, 36)),
                flush=True,
            )
            if mode == "save":
                a.use(p, face, 321)
                a.pump(0.4)
                assert len(a.paintings) == 1
                return
            if mode == "support":
                a.dig(p)
            else:
                a.send(bytes([7]) + struct.pack(">iiB", a.entity, eid, 1))
            a.wait(lambda: eid in a.destroyed)
            b.wait(lambda: eid in b.destroyed)
            b.wait(
                lambda: any(
                    i > eid and value[0] == (321, 1, 0) for i, value in b.drops.items()
                )
            )
            print("drop", b.drops[max(b.drops)], flush=True)


def resume(port, a):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: bool(peer.paintings))
        assert a.paintings == b.paintings
        (eid,) = a.paintings
        assert a.paintings[eid][1] == (15, 4, 10, 3)
        print("Both observers", a.paintings)
        b.send(bytes([7]) + struct.pack(">iiB", b.entity, eid, 1))
        for peer in a, b:
            peer.wait(lambda: eid in peer.destroyed)
            peer.wait(lambda: any(v[0] == (321, 1, 0) for v in peer.drops.values()))
