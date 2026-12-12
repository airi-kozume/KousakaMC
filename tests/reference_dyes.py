"""Two Survival clients check dye mixes and the original wool palette."""

from contextlib import closing
import struct

MIXES = [
    ((0, 15), 8),
    ((8, 15), 7),
    ((15, 0, 15), 7),
    ((15, 4), 12),
    ((4, 2), 6),
    ((1, 4), 5),
    ((15, 1), 9),
    ((1, 11), 14),
    ((15, 2), 10),
    ((5, 9), 13),
    ((9, 4, 1), 13),
    ((4, 1, 15, 1), 13),
]


def recipes(mode):
    if mode == "wool":
        rows = [([(35, 0), (351, dye)], (35, 1, 15 - dye)) for dye in range(16)]
        rows.append(([(351, 4), (35, 14)], None))
    else:
        rows = [
            ([(351, d) for d in ingredients], (351, len(ingredients), result))
            for ingredients, result in MIXES
        ]
        rows.append(([(351, 4), (351, 11)], None))
    return rows


def kit(mode):
    items = [item for inputs, _ in recipes(mode) for item in inputs]
    assert len(items) <= 35
    return [(slot % 36, item, 0, 0, meta) for slot, (item, meta) in enumerate(items, 9)]


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        x, z = a.position
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) >= 2)
        a.move(x + 0.5, 4, z + 0.5)
        a.pump(0.45)
        rows = recipes(mode)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.send(b"\x10" + struct.pack(">h", 8))
        slot = 9
        seq = 0

        def click(s, predicted):
            nonlocal seq
            seq += 1
            a.click(0, s, seq, predicted)

        for i, (inputs, out) in enumerate(rows):
            first = slot
            for (item, meta), cell in zip(inputs, [4, 1, 2, 3]):
                click(slot, (item, 1, meta))
                click(cell, None)
                slot += 1
            click(0, out)
            print("Accepted", inputs, out, flush=True)
            if out is None:
                break
            click(44, None)
            b.wait(lambda: b.equipment.get((a.entity, 0)) == (out[0], out[2]))
            if mode == "wool":
                p = x - 1 + i % 4, 3, z + [-2, -1, 1, 2][i // 4]
                a.use(p, 1, 35, out[2])
                for peer in a, b:
                    peer.expect({(p[0], 4, p[2]): (35, out[2])})
            else:
                click(44, out)
                click(first, None)
                b.wait(lambda: b.equipment.get((a.entity, 0)) == (-1, 0))
