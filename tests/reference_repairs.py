"""Observe remaining durability and enchantments after paired grid repairs."""

from contextlib import closing
import struct


def rows(mode):
    # Each tuple carries the item, input damage, predicted damage and enchantment IDs.
    tools = [
        (278, 1000, 1000, 283, None, None),
        (278, 1000, 1000, 283, 32, 34),
        (257, 240, 210, 175, 32, None),
        (269, 51, 58, 45, None, None),
        (274, 110, 103, 69, None, None),
        (294, 30, 27, 22, None, None),
        (259, 57, 61, 48, None, None),
        (359, 185, 225, 149, None, None),
        (346, 60, 60, 50, None, None),
        (261, 255, 315, 148, 48, None),
        (278, 11, 23, 0, None, None),
        (278, 0, 0, 0, None, None),
    ]
    if mode == "armor":
        return [
            (298, 51, 49, 40, 0, None),
            (303, 230, 226, 192, None, None),
            (308, 173, 184, 110, None, None),
            (313, 406, 405, 340, None, 0),
            (314, 75, 71, 62, None, None),
        ]
    return tools if mode == "tools" else tools[1:3]


def kit(mode):
    gear = []
    for item, a, b, _, e, f in rows(mode):
        for damage, effect in ((a, e), (b, f)):
            gear.append((9 + len(gear), item, effect or 0, int(effect is not None), damage))
    for item in (257, 278):
        gear.append((9 + len(gear), item, 0, 0, 140))
    return gear


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        x, z = a.position
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) >= 2)
        a.move(x + 0.5, 4, z + 0.5)
        bench = (x - 2, 4, z)
        a.select(58)
        a.use((x - 2, 3, z), 1, 58)
        b.expect({bench: (58, 0)})
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.send(b"\x10" + struct.pack(">h", 8))
        w = 0
        if mode == "bench":
            a.use(bench, 1, -1)
            a.wait(lambda: a.window is not None)
            w = a.window[0]
        a.pump(0.45)
        seq = 0
        slot = 10 if w else 9
        out = 45 if w else 44

        def click(n, stack):
            nonlocal seq
            seq += 1
            a.click(w, n, seq, stack)

        for item, left, right, damage, e, f in rows(mode):
            start = slot
            for wear, ench, cell in ((left, e, 1), (right, f, 9 if w else 4)):
                if ench is not None:
                    assert a.slot_tags.get((w, slot))
                click(slot, (item, 1, wear))
                click(cell, None)
                slot += 1
            click(0, (item, 1, damage))
            click(out, None)
            b.wait(lambda: b.equipment.get((a.entity, 0)) == (item, damage))
            click(out, (item, 1, damage))
            click(start, None)
            b.wait(lambda: b.equipment.get((a.entity, 0)) == (-1, 0))
            print("Accepted", item, left, right, damage, e, f, flush=True)
        for cell, item in [(1, 257), (2, 278)]:
            click(slot, (item, 1, 140))
            click(cell, None)
            slot += 1
        click(0, None)
        print("Rejected mismatched picks", flush=True)
        # Return mismatched picks to their slots before the independent inventory readback.
        for cell in (1, 2):
            click(cell, ((257 if cell == 1 else 278), 1, 140))
            click(slot - 3 + cell, None)
        if w:
            a.send(bytes([0x65, w]))
        a.window = None
        a.use(bench, 1, -1)
        a.wait(lambda: a.window is not None)
        w = a.window[0]
        a.wait(lambda: (w, 45) in a.slots)
        for i, (item, _, _, damage, _, _) in enumerate(rows(mode)):
            key = (w, 10 + 2 * i)
            assert a.slots[key] == (item, 1, damage)
            assert a.slot_tags[key] is None
            assert a.slots[w, 11 + 2 * i] is None
        print("All results have no item tag", flush=True)
