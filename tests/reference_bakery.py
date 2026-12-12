"""Measure cake and cookie crafting, serving, and nutrition in disposable saves."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import gzip
import struct


def stage(world, visitors, mode):
    world.mkdir(exist_ok=True)
    if mode == "table":
        gear = [(i, 354, 0, 0) for i in range(1, 7)]
    else:
        items = [296, 351, 296, 338] if mode == "cookie" else [335] * 3 + [353, 344, 353] + [296] * 3
        gear = [(i, item, 0, 0, 3 if item == 351 else 0) for i, item in enumerate(items, 9)]
    if mode == "cookie":
        gear.append((13, 351, 0, 0, 4))
    visitors(world, (1032, 4, 1032), offsets=(0.5, 2.5), equipment=gear)
    path = world / "players/QA.dat"
    raw = gzip.decompress(path.read_bytes())
    assert raw[-1] == 0
    extra = (
        b"\x03\x00\x09foodLevel" + struct.pack(">i", 6) + b"\x05\x00\x13foodSaturationLevel" + bytes(4)
    )
    path.write_bytes(gzip.compress(raw[:-1] + extra + b"\x00"))


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        x, z = a.position
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) >= 2)
        a.move(x + 0.5, 4, z + 0.5)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), (a, b)))

        def survival():
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)
            both(0.55)
            assert a.health == (20, 6, 0.0)
            print("Initial", a.health, flush=True)

        both(0.45)
        if mode == "table":
            table(a, b, x, z, both, survival)
            return
        bench = (x - 2, 4, z)
        a.select(58)
        a.use((x - 2, 3, z), 1, 58)
        b.expect({bench: (58, 0)})
        survival()
        a.send(b"\x10" + struct.pack(">h", 8))

        def open_bench():
            a.window = None
            a.use(bench, 1, -1)
            a.wait(lambda: a.window is not None)
            w = a.window[0]
            both(0.35)
            return w

        w = open_bench()
        seq = 0

        def click(s, prediction, shift=False):
            nonlocal seq
            seq += 1
            a.click(w, s, seq, prediction, shift=shift)

        def slots():
            return {s: v for (win, s), v in a.slots.items() if win == w and v}

        initial = slots()
        print("Supplies", initial, flush=True)
        if mode == "cookie":
            click(13, (338, 1, 0))
            click(5, None)
            click(0, (353, 1, 0))
            click(13, None)
        for cell in range(1, 4 if mode == "cookie" else 10):
            click(cell + 9, initial[cell + 9])
            click(cell, None)
        if mode == "cookie":
            # Lapis in the same slot does not make cookies.
            click(14, (351, 1, 4))
            click(2, (351, 1, 3))
            click(14, None)
            click(0, None)
            click(14, (351, 1, 3))
            click(2, (351, 1, 4))
            click(14, None)
        result = (357, 8, 0) if mode == "cookie" else (354, 1, 0)
        click(0, result, mode == "shift")
        if mode != "shift":
            click(45, None)
        both(0.45)
        assert b.equipment.get((a.entity, 0)) == (result[0], 0)
        print("Held", b.equipment.get((a.entity, 0)), flush=True)
        if mode != "cookie":
            # Probe the three empty buckets before the window closes.
            for cell in (38, 39, 40):
                click(cell, (325, 1, 0))
                click(cell, None)

        a.send(bytes([0x65, w]))
        both(0.6)
        w = open_bench()
        after = slots()
        assert after[45] == result
        if mode == "cookie":
            assert after[13] == (353, 1, 0)
        else:
            assert all(after[k] == (325, 1, 0) for k in (38, 39, 40))
        print("Reopened", slots(), "Drops", [v[0] for v in b.drops.values()], flush=True)
        a.send(bytes([0x65, w]))
        if mode == "cookie":
            a.use((-1, 255, -1), 255, 357)
            both(2.2)
            assert a.health[1] == 7 and abs(a.health[2] - 0.2) < 0.001
            print("Cookie nutrition", a.health, flush=True)


def table(a, b, x, z, both, survival):
    def place(p, item):
        a.select(item)
        a.use(p, 1, item)
        b.expect({(p[0], p[1] + 1, p[2]): (item, 0)})

    place((x - 2, 3, z), 1)
    place((x - 2, 4, z), 1)
    a.dig((x - 2, 4, z))
    b.expect({(x - 2, 4, z): (0, 0)})
    place((x - 2, 3, z - 2), 20)
    place((x + 2, 3, z - 2), 1)
    place((x + 2, 4, z - 2), 1)
    survival()

    def held(slot):
        a.send(b"\x10" + struct.pack(">h", slot))

    held(1)
    a.use((x + 2, 5, z - 2), 4, 354)
    both(0.4)
    assert b.block((x + 1, 5, z - 2)) == (0, 0)
    a.use((x + 2, 3, z - 2), 1, 354)
    both(0.4)
    assert b.block((x + 2, 4, z - 2)) == (1, 0)
    assert a.slots.get((0, 37)) == (354, 1, 0)
    print("No support and occupied spot both refused", flush=True)
    for i, p in enumerate(
        [(x - 2, 3, z), (x - 2, 4, z - 2), (x + 2, 3, z + 1), (x - 2, 3, z + 2), (x, 3, z + 2)], 2
    ):
        held(i)
        a.use(p, 1, 354)
        both(0.35)
        for peer in a, b:
            assert peer.block((p[0], p[1] + 1, p[2])) == (92, 0)
        print("Placement", p, b.block((p[0], p[1] + 1, p[2])), a.slots.get((0, 36 + i)), flush=True)
    held(8)
    for i in range(7):
        a.use((x + 2, 4, z + 1), 1, -1)
        both(0.25)
        eaten = min(6, i + 1)
        assert a.health[1] == 6 + 2 * eaten and abs(a.health[2] - 0.4 * eaten) < 0.001
        for peer in a, b:
            assert peer.block((x + 2, 4, z + 1)) == ((92, eaten) if eaten < 6 else (0, 0))
        print("Eat", i, a.health, b.block((x + 2, 4, z + 1)), flush=True)
    a.dig((x, 4, z + 2))
    both(0.5)
    assert a.health[1] == 20 and b.block((x, 4, z + 2)) == (92, 1)
    print("Hit", a.health, b.block((x, 4, z + 2)), flush=True)
    for i in range(2):
        a.use((x, 4, z + 2), 1, -1)
        both(0.25)
        assert b.block((x, 4, z + 2)) == (92, 1)
        print("Full", i, a.health, b.block((x, 4, z + 2)), flush=True)
    soil = x - 2, 3, z + 2
    a.dig(soil)
    both(1)
    a.send(b"\x0e" + struct.pack(">BiBiB", 2, *soil, 1))
    both(0.5)
    print("Soil", b.block(soil), b.block((x - 2, 4, z + 2)), [v[0] for v in b.drops.values()], flush=True)
    assert b.block((x - 2, 4, z + 2)) == (0, 0)
    assert all(v[0][0] != 354 for v in b.drops.values())
