"""Check the response of flat grass and low plants in paired reference sessions."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
import struct


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        peers = a, b
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        x, z = a.position
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) >= 2)
        a.move(x + 0.5, 4, z + 0.5)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        both(0.65)

        def survival():
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)

        if mode == "grow":
            a.select(351, count=8, damage=15)
            a.select(359, slot=37)
            survival()
            for n in range(3):
                a.use((x, 3, z), 1, 351, 15)
                both(0.65)
                field = {}
                for dx in range(-9, 10):
                    for dz in range(-9, 10):
                        p = x + dx, 4, z + dz
                        block = b.block(p)
                        assert a.block(p) == block, (p, a.block(p), block)
                        if block != (0, 0):
                            field[p] = block
                assert field.get((x, 4, z)) in [(31, 1), (37, 0), (38, 0)]
                assert a.slots.get((0, 36)) == (351, 7 - n, 15)
                print(
                    "Growth",
                    n,
                    field.get((x, 4, z)),
                    Counter(field.values()),
                    a.slots.get((0, 36)),
                    flush=True,
                )
                print("Radius", Counter(max(abs(xx - x), abs(zz - z)) for xx, y, zz in field), flush=True)
            a.send(b"\x10" + struct.pack(">h", 1))
            grass = sorted(
                (p for p in field if field[p] == (31, 1)), key=lambda p: (p[0] - x) ** 2 + (p[2] - z) ** 2
            )
            for p in grass[:4]:
                a.dig(p)
                b.expect({p: (0, 0)})
            both(0.5)
            assert a.slots.get((0, 37)) == (359, 1, 4)
            assert [v[0] for v in b.drops.values()].count((31, 1, 1)) == 4
            print("Grass cuts", a.slots.get((0, 37)), [v[0] for v in b.drops.values()], flush=True)
        else:
            flowers(a, b, x, z, both, survival)


def flowers(a, b, x, z, both, survival):
    a.select(58)
    a.use((x + 3, 3, z + 3), 1, 58)
    a.expect({(x + 3, 4, z + 3): (58, 0)})
    a.select(37)
    a.select(38, slot=37)
    a.use((x + 3, 4, z + 3), 1, 37)
    a.wait(lambda: a.window is not None)
    w = a.window[0]
    a.wait(lambda: a.slots.get((w, 37)) == (37, 1, 0))
    actions = [
        (37, (37, 1, 0)),
        (5, None),
        (0, (351, 2, 11)),
        (37, None),
        (38, (38, 1, 0)),
        (9, None),
        (0, (351, 2, 1)),
        (38, None),
    ]
    for seq, (slot, predicted) in enumerate(actions, 1):
        a.click(w, slot, seq, predicted)
    a.send(bytes([0x65, w]))
    print("Dyes", actions, flush=True)
    for zz in range(z - 1, z + 2):
        for xx, bid in [(x - 2, 3), (x - 1, 1), (x + 1, 110), (x + 2, 12)]:
            a.dig((xx, 3, zz))
            b.expect({(xx, 3, zz): (0, 0)})
            a.select(bid)
            a.use((xx, 2, zz), 1, bid)
            b.expect({(xx, 3, zz): (bid, 0)})
    for zz, bid, meta in ((z - 1, 37, 0), (z, 38, 0), (z + 1, 31, 2)):
        a.select(bid, count=8, damage=meta)
        for xx in range(x - 2, x + 3):
            a.use((xx, 3, zz), 1, bid, meta)
        both(0.35)
        for peer in a, b:
            assert [peer.block((xx, 4, zz)) for xx in range(x - 2, x + 3)] == [
                (bid, meta),
                (0, 0),
                (bid, meta),
                (0, 0),
                (0, 0),
            ]
        print("Flower", bid, meta, [b.block((xx, 4, zz)) for xx in range(x - 2, x + 3)], flush=True)
    for xx, bid in ((x - 1, 38), (x, 31), (x + 1, 37)):
        a.select(290)
        a.use((xx, 3, z - 3), 1, 290)
        b.expect({(xx, 3, z - 3): (60, 0)})
        a.select(bid, damage=int(bid == 31))
        a.use((xx, 3, z - 3), 1, bid, int(bid == 31))
    both(0.35)
    for peer in a, b:
        assert [peer.block((xx, 4, z - 3)) for xx in range(x - 1, x + 2)] == [(38, 0), (31, 1), (37, 0)]
    print("Farmland", [b.block((xx, 4, z - 3)) for xx in range(x - 1, x + 2)], flush=True)
    a.select(359)
    survival()
    a.dig((x, 4, z + 1))
    a.dig((x, 4, z - 1))
    both(0.4)
    assert a.slots.get((0, 36)) == (359, 1, 1)
    assert sorted(v[0] for v in b.drops.values()) == [(31, 1, 2), (37, 1, 0)]
    print("Fern and flower", a.slots.get((0, 36)), [v[0] for v in b.drops.values()], flush=True)
    a.send(b"\x10" + struct.pack(">h", 3))
    soil = (x - 2, 3, z)
    a.dig(soil)
    both(0.8)
    a.send(b"\x0e" + struct.pack(">BiBiB", 2, *soil, 1))
    b.expect({soil: (0, 0), (x - 2, 4, z): (0, 0)})
    both(0.4)
    print("Support removal", [v[0] for v in b.drops.values()], flush=True)
    assert (38, 1, 0) in [v[0] for v in b.drops.values()]
