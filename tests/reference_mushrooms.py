"""Survey cap geometry, growth, placement and harvesting from on-wire block changes."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import struct
import time


def trial(port, farmer, string, kind, tool):
    with closing(type(farmer)(port, "Watcher")) as helper:
        peers = farmer, helper
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        x, z = farmer.position
        farmer.send(b"\x03" + string("/tp Watcher QA"))
        helper.wait(lambda: len(helper.corrections) >= 2)
        farmer.move(x + 0.5, 4, z + 0.5)
        farmer.pump(0.6)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        def place(p, item):
            farmer.select(item)
            farmer.use((p[0], p[1] - 1, p[2]), 1, item)

        def plant(xx, zz):
            farmer.dig((xx, 3, zz))
            helper.expect({(xx, 3, zz): (0, 0)})
            place((xx, 3, zz), 110)
            helper.expect({(xx, 3, zz): (110, 0)})
            place((xx, 4, zz), kind)
            helper.expect({(xx, 4, zz): (kind, 0)})

        place((x + 2, 4, z), kind)
        both(0.4)
        print("Grass in daylight", kind, helper.block((x + 2, 4, z)), flush=True)
        assert helper.block((x + 2, 4, z)) == (0, 0)
        plant(x - 2, z)
        plant(x + 2, z)
        place((x - 1, 4, z), 1)
        place((x - 1, 5, z), 1)
        farmer.select(1)
        farmer.use((x - 1, 5, z), 4, 1)
        helper.expect({(x - 2, 5, z): (1, 0)})
        farmer.dig((x - 1, 4, z))
        farmer.dig((x - 1, 5, z))
        helper.expect({(x - 1, 4, z): (0, 0), (x - 1, 5, z): (0, 0)})
        farmer.select(351, count=32, damage=15)
        if tool == "axe":
            farmer.select(279, slot=37)
        farmer.send(b"\x03" + string("/gamemode QA 0"))
        farmer.wait(lambda: farmer.mode == 0)
        farmer.use((x - 2, 4, z), 1, 351, 15)
        both(0.45)
        print("Blocked", helper.block((x - 2, 4, z)), farmer.slots.get((0, 36)), flush=True)
        assert helper.block((x - 2, 4, z)) == (kind, 0)
        assert farmer.slots.get((0, 36)) == (351, 32, 15)
        farmer.use((x + 2, 4, z), 1, 351, 15)
        helper.expect({(x + 2, 4, z): (kind + 60, 10), (x + 2, 3, z): (3, 0)})
        farmer.wait(lambda: farmer.slots.get((0, 36)) == (351, 31, 15))
        both(0.45)
        print("Ground", helper.block((x + 2, 3, z)), flush=True)
        for y in range(4, 13):
            rows = []
            for dz in range(-3, 4):
                row = []
                for dx in range(-3, 4):
                    p = (x + 2 + dx, y, z + dz)
                    assert farmer.block(p) == helper.block(p)
                    bid, m = helper.block(p)
                    row.append(format(m, "X") if bid == kind + 60 else ".")
                rows.append("".join(row))
            print("Cap", y, rows, flush=True)
        farmer.send(b"\x10" + struct.pack(">h", 1))
        for y in range(4, 9):
            p = (x + 2, y, z)
            if helper.block(p)[0] != kind + 60:
                continue
            start = time.monotonic()
            farmer.dig(p)
            farmer.send(b"\x0e" + struct.pack(">BiBiB", 2, *p, 1))
            helper.expect({p: (0, 0)})
            print(tool, y, time.monotonic() - start, flush=True)
        both(0.45)
        print("Drops", [v[0] for v in helper.drops.values()], flush=True)


def room(port, farmer, string):
    with closing(type(farmer)(port, "Watcher")) as helper:
        peers = farmer, helper
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        x, z = farmer.position
        farmer.send(b"\x03" + string("/tp Watcher QA"))
        helper.wait(lambda: len(helper.corrections) >= 2)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        farmer.move(x + 0.5, 4, z + 0.5)
        both(0.5)
        helper.move(x + 0.5, 4, z + 4.5)
        both(0.4)
        recipes(farmer, x, z)
        # A three-block high roof, from the unshaded edge to the central shadow.
        farmer.select(1, count=64)
        for yy in (3, 4, 5):
            farmer.use((x - 3, yy, z - 3), 1, 1)
        for j in range(-3, 4):
            if j != -3:
                farmer.use((x - 3, 6, z + j - 1), 3, 1)
            for i in range(-2, 4):
                farmer.use((x + i - 1, 6, z + j), 5, 1)
        helper.expect({(x + i, 6, z + j): (1, 0) for i in range(-3, 4) for j in range(-3, 4)})
        for i, bid in [(-1, 1), (0, 20), (1, 3)]:
            p = (x + i, 3, z - 1)
            farmer.dig(p)
            helper.expect({p: (0, 0)})
            farmer.select(bid)
            farmer.use((x + i, 2, z - 1), 1, bid)
        farmer.select(40, count=64)
        for i in range(-3, 4):
            farmer.use((x + i, 3, z + 1), 1, 40)
        for i in range(-1, 2):
            farmer.use((x + i, 3, z - 1), 1, 40)
        both(0.6)
        print(
            "Daytime north room stone, glass, dirt",
            [helper.block((x + i, 4, z - 1)) for i in range(-1, 2)],
            flush=True,
        )
        print("Daytime south row", [helper.block((x + i, 4, z + 1)) for i in range(-3, 4)], flush=True)
        for peer in peers:
            assert [peer.block((x + i, 4, z - 1))[0] for i in range(-1, 2)] == [40, 0, 40]
            assert [peer.block((x + i, 4, z + 1))[0] for i in range(-3, 4)] == [0, 0, 40, 40, 40, 0, 0]
        farmer.send(b"\x03" + string("/time set 15000"))
        both(0.7)
        farmer.use((x + 4, 3, z), 1, 40)
        both(0.4)
        assert helper.block((x + 4, 4, z)) == (0, 0)
        print("Open at night", farmer.time, helper.block((x + 4, 4, z)), flush=True)
        farmer.select(351, count=32, damage=15)
        farmer.send(b"\x03" + string("/gamemode QA 0"))
        farmer.wait(lambda: farmer.mode == 0)
        for i in range(4):
            farmer.use((x + 1, 4, z - 1), 1, 351, 15)
            both(0.4)
            print(
                "Low roof fertilize",
                i,
                helper.block((x + 1, 4, z - 1)),
                farmer.slots.get((0, 36)),
                flush=True,
            )
        assert farmer.slots.get((0, 36)) == (351, 32, 15)
        farmer.dig((x + 1, 4, z - 1))
        both(0.5)
        print(
            "Normal harvest",
            helper.block((x + 1, 4, z - 1)),
            [v[0] for v in helper.drops.values()],
            flush=True,
        )


def stage(world):
    from reference_plots import write_fields

    plots = []
    for cx in range(64, 69):
        for cz in range(64, 69):
            blocks = bytearray(4096)
            for y, bid in enumerate((7, 3, 3, 110)):
                blocks[256 * y : 256 * y + 256] = bytes([bid]) * 256
            for x in range(2, 16, 5):
                for z in range(2, 16, 5):
                    blocks[1024 + 16 * z + x] = 39 + ((cx + cz + x + z) % 2)
            plots.append((cx, cz, blocks, bytes(2048), [4] * 256))
    write_fields(world, plots)


def spread(port, farmer):
    with closing(type(farmer)(port, "Watcher")) as helper:
        peers = farmer, helper
        with ThreadPoolExecutor(max_workers=2) as pool:
            for peer in peers:
                peer.wait(lambda: (66, 66) in peer.columns, seconds=25)
            start = time.monotonic()
            for _ in range(6):
                list(pool.map(lambda p: p.pump(20), peers))
                for peer in peers:
                    births = {p: v for p, v in peer.changes.items() if v[0] in (39, 40)}
                    print("Spread", round(time.monotonic() - start), births, flush=True)
            for peer in peers:
                copied = {p: v for p, v in peer.changes.items() if v[0] in (39, 40)}
                assert copied, "No new mushrooms after 120s"
                for p, v in copied.items():
                    (helper if peer is farmer else farmer).expect({p: v})


def recipes(farmer, x, z):
    p = (x + 2, 4, z)
    farmer.select(58)
    farmer.use((x + 2, 3, z), 1, 58)
    farmer.expect({p: (58, 0)})
    farmer.select(5, count=3)
    farmer.select(39, slot=37)
    farmer.select(40, slot=38)
    farmer.use(p, 1, 5)
    farmer.wait(lambda: farmer.window is not None)
    w = farmer.window[0]
    farmer.wait(lambda: farmer.slots.get((w, 37)) == (5, 3, 0))
    actions = [
        (37, (5, 3, 0), False),
        (1, None, True),
        (3, None, True),
        (5, None, False),
        (0, (281, 4, 0), False),
        (9, None, True),
        (37, None, False),
        (38, (39, 1, 0), False),
        (1, None, False),
        (39, (40, 1, 0), False),
        (3, None, False),
    ]
    for seq, (slot, predicted, right) in enumerate(actions, 1):
        farmer.click(w, slot, seq, predicted, right)
    farmer.click(w, 0, 12, (282, 1, 0))
    farmer.click(w, 38, 13, None)
    farmer.send(bytes([0x65, w]))
    farmer.dig(p)
    farmer.expect({p: (0, 0)})
