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
        if mode in ("swings", "swing-effects"):
            from reference_swings import trial as swings
            return swings(a, b, mode == "swing-effects")
        if mode == "pickup":
            return pickup(a, b)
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

        if mode == "brush":
            brush(port,a,b,x,z,both,survival)
            return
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


def brush(port, a, b, x, z, both, survival):
    def place(base, face, item, damage=0):
        a.select(item, damage=damage)
        a.use(base, face, item, damage)

    def remove(p):
        a.dig(p)
        for peer in a, b:
            peer.expect({p: (0, 0)})

    def check(p, expected):
        both(.24)
        for peer in a, b:
            assert peer.block(p) == expected, (p, expected, peer.block(p))

    for plant in (31, 32):
        layer = x, 4, z + 2
        floor = x, 3, z + 2
        west = x - 1, 4, z + 2
        if plant == 31:
            place((x-1, 3, z+2), 1, 1)
            check(west, (1, 0))
            place(floor, 1, 32)
            check(layer, (0, 0))
        else:
            remove(floor)
            place((x, 2, z+2), 1, 12)
            check(floor, (12, 0))
        meta = int(plant == 31)
        for clicked, side, item, expected in [
            (layer, 1, 1, (1, 0)), (layer, 0, 44, (44, 8)),
            (layer, 5, 50, (50, 1)), (layer, 1, 331, (plant, meta)),
            (west, 5, 331, (plant, meta)), (layer, 1, 323, (plant, meta)),
            (west, 5, 323, (68, 5)), (layer, 1, 324, (plant, meta)),
        ]:
            place(floor, 1, plant, 1)
            check(layer, (plant, meta))
            place(clicked, side, item)
            check(layer, expected)
            print(plant, clicked, side, item, expected, flush=True)
            remove(layer)
    remove(west)
    patches = []
    for xx in (x-1, x, x+1):
        for zz in (z+2, z+3):
            p = xx, 4, zz
            base = xx, 3, zz
            if a.block(base) != (12, 0):
                remove(base)
                place((xx, 2, zz), 1, 12)
                check(base, (12, 0))
            place(base, 1, 32)
            check(p, (32, 0))
            patches.append(p)
    a.select(359)
    a.select(4, slot=37)
    survival()
    for i, p in enumerate(patches):
        if i == 3:
            a.send(b"\x10\x00\x01")
        remove(p)
    both(.5)
    drops = [{i:v for i,v in peer.drops.items() if v[0][0] == 32} for peer in (a,b)]
    assert drops[0] == drops[1] and len(drops[0]) == 3, drops
    assert all(v[0] == (32,1,0) for v in drops[0].values())
    a.close()
    b.pump(.5)
    with closing(type(a)(port, "QA")) as returning:
        returning.wait(lambda: returning.slots.get((0,36)) is not None)
        print("Shears after reconnect", returning.slots[0,36], "drops", drops[0], flush=True)
        assert returning.slots[0,36] == (359,1,0)


def pickup(a, b):
    """Shear a fern in the player's own cell. Match spawn and pickup by entity ID."""
    import time

    x, z = a.position
    cell = (x, 4, z)
    for p in a, b:
        p.wait(lambda: p.block(cell) == (0, 0))
        assert p.mode == 0
    fern = (31, 1, 2)

    def trace(p):
        seen = set(p.drops)
        collected = set(p.taken)
        p.packet_trace = []
        p.wait(lambda: p.drops.keys() != seen or p.taken.keys() != collected)
        start = time.monotonic()
        fresh = p.drops.keys() - seen
        assert len(fresh) == 1 and p.taken.keys() == collected, p.packet_trace
        item, = fresh
        assert p.drops[item][0] == fern
        p.wait(lambda: item in p.taken)
        elapsed = time.monotonic() - start
        assert p.taken[item] == a.entity
        order = [op for op in p.packet_trace if op in (0x15, 0x16)]
        assert order == [0x15, 0x16], p.packet_trace
        p.packet_trace = None
        return item, round(elapsed, 3)

    with ThreadPoolExecutor(2) as pool:
        for i in range(8):
            a.wait(lambda: a.slots.get((0, 37)) == fern)
            a.send(bytes([16]) + struct.pack(">h", 1))
            a.use((x, 3, z), 1, 31, 2)
            for p in a, b:
                p.wait(lambda: p.block(cell) == (31, 2))
            a.send(bytes([16]) + struct.pack(">h", 0))
            a.dig(cell)
            u, v = pool.map(trace, (a, b))
            assert u[0] == v[0]
            print("Fern", u[0], "spawn then collect, elapsed seconds", u[1], v[1], flush=True)
            a.wait(lambda: a.slots.get((0, 36)) == (359, 1, i + 1))
