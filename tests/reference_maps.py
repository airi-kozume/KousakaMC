"""Craft and carry a map in a disposable original world."""

import struct
from contextlib import closing


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.wait(lambda: p.position is not None)
        x, z = a.position
        for _ in range(4):
            x += 6
            a.move(x + 0.5, 4, z + 0.5)
            a.pump(0.25)
        a.select(58)
        bench = (x - 2, 4, z)
        a.use((x - 2, 3, z), 1, 58)
        a.expect({bench: (58, 0)})
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.send(b"\x10" + struct.pack(">h", 8))
        a.use(bench, 1, -1)
        a.wait(lambda: a.window is not None)
        w = a.window[0]
        a.pump(0.4)
        for i in range(9):
            a.click(w, i + 10, 2 * i + 1, a.slots[w, i + 10])
            a.click(w, i + 1, 2 * i + 2, None)
        a.pump(0.3)
        print("result", a.slots.get((w, 0)), flush=True)
        a.click(w, 0, 19, (358, 1, 0))
        a.click(w, 45, 20, None)
        a.send(bytes([101, w]))
        a.pump(1.6)
        held = len(a.maps)
        assert held > 10
        a.send(bytes([16, 0, 1]))
        a.pump(2.4)
        assert len(a.maps) > held + 10
        a.send(bytes([16, 0, 8]))
        a.pump(3.5)
        assert not b.maps
        assert a.maps[0] == (358, 0, bytes([1, 0, 0, 0]))
        assert [p[:3] for i, d, p in a.maps if p[0] == 0][:128] == [
            bytes([0, (11 * n) % 128, 0]) for n in range(128)
        ]
        assert all(
            i == 358 and d == 0 and 4 <= len(p) <= 131 and p[2] + len(p) - 3 <= 128
            for i, d, p in a.maps
            if p[0] == 0
        )
        print(
            "markers", [(i, p.hex()) for i, (_, _, p) in enumerate(a.maps) if p[0] == 1]
        )
        b.pump(0.4)
        print(
            "inventory",
            a.slots.get((0, 44)),
            a.slots.get((w, 45)),
            "maps",
            len(a.maps),
            len(b.maps),
            flush=True,
        )
        print([(i, d, len(p), p[:9].hex()) for i, d, p in a.maps[:18]], flush=True)
        first = len(a.maps)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        if x < 0:
            x, z = 0, 0
        b.move(x + 4, 4, z + 4)
        b.pump(.4)
        b.select(1)
        surface = {}
        for dx in range(8):
            for dz in range(1, 7):
                if dx in (3, 4) and dz in (3, 4):
                    continue
                b.use((x + dx, 3, z + dz), 1, 1)
                surface[x + dx, 4, z + dz] = (1, 0)
        b.pump(0.5)
        changed = bytes([0, 64, 64, 45])
        a.wait(lambda: any(v == changed for _, _, v in a.maps[first:]), seconds=8)
        assert sum(b.block(p) == v for p, v in surface.items()) > 32
        assert not b.maps
        print("Updated pixel", changed.hex(), flush=True)
        if bench[0] < 0:
            return
        a.move(x + 0.5, 4, z - 1.5)
        a.pump(0.4)
        a.move(x - 2.5, 4, z - 1.5)
        a.pump(0.4)
        a.move(x - 5.5, 4, z - 1.5)
        a.pump(0.4)
        b.pump(0.3)
        assert b.entity_positions[a.entity] == (33616, 128, 32976)
        a.send(bytes([16, 0, 7]))
        a.window = None
        a.use(bench, 1, -1)
        a.wait(lambda: a.window is not None)
        w = a.window[0]
        a.pump(0.4)
        for i in range(9):
            a.click(w, i + 19, 2 * i + 1, a.slots[w, i + 19])
            a.click(w, i + 1, 2 * i + 2, None)
        a.click(w, 0, 19, (358, 1, 0))
        a.click(w, 44, 20, None)
        a.send(bytes([101, w]))
        a.pump(0.5)
        print(
            "second",
            a.slots.get((0, 43)),
            a.slots.get((w, 44)),
            [(d, p[:4].hex()) for i, d, p in a.maps[-6:]],
        )
        assert a.slots[0, 43] == (358, 1, 1)
        assert any(i == 358 and d == 1 for i, d, p in a.maps)
        a.pump(2.0)


MATERIALS = [
    1,
    2,
    3,
    4,
    5,
    7,
    12,
    13,
    14,
    15,
    16,
    17,
    18,
    20,
    21,
    22,
    24,
    35,
    41,
    42,
    45,
    47,
    48,
    49,
    56,
    57,
    60,
    73,
    79,
    80,
    82,
    86,
    87,
    88,
    89,
    91,
    98,
    103,
    110,
    112,
    121,
]


def pads(world):
    from reference_plots import write_fields

    plots = []
    for cx in range(66, 70):
        for cz in range(65, 68):
            blocks = bytearray(4096)
            blocks[:768] = bytes([7]) * 256 + bytes([3]) * 512
            for x in range(16):
                for z in range(16):
                    i = (cx - 66) * 2 + x // 8 + 8 * ((cz - 65) * 2 + z // 8)
                    blocks[768 + x + 16 * z] = MATERIALS[i] if i < len(MATERIALS) else 2
            plots.append((cx, cz, blocks, bytes(2048), [4] * 256))
    for cx in (64, 65):
        blocks = bytearray(4096)
        blocks[:768] = bytes([7]) * 256 + bytes([3]) * 512
        for x in range(16):
            for z in range(16):
                pad = (cx - 64) * 2 + x // 8 + 4 * (z // 8)
                i = (x % 8) + (z % 8) * 8
                tile = (
                    [1, 2], [2, 1], [5, 4], [4, 5],
                    [12, 4], [4, 12], [1, 4, 5, 5], [1, 4, 5],
                )[pad]
                blocks[768 + x + 16 * z] = tile[i * len(tile) // 64]
        plots.append((cx, 65, blocks, bytes(2048), [4] * 256))
    # Two rows give each depth one pixel of either checkerboard parity.
    for cx in range(64, 71):
        blocks = bytearray([1]) * 3840 + bytearray(256)
        for x in range(16):
            depth = 1 + (cx - 64) * 2 + x // 8
            for y in range(15 - depth, 15):
                for z in range(16):
                    blocks[256 * y + x + 16 * z] = 9
        plots.append((cx, 68, blocks, bytes(2048), [15] * 256))
    for cx in range(64, 71):
        whole, extra = [
            (1, 12), (1, 13), (1, 14), (2, 24), (2, 25), (2, 26), (2, 27)
        ][cx - 64]
        for cz in (69, 70):
            blocks = bytearray(4096)
            heights = []
            for z in range(16):
                for x in range(16):
                    step = whole + int(x % 8 + 8 * (z % 8) < extra)
                    h = 4 + (step if ((cz == 69) == (z >= 8)) else 0)
                    heights.append(h)
                    for y in range(h):
                        blocks[256 * y + x + 16 * z] = 1
            plots.append((cx, cz, blocks, bytes(2048), heights))
    write_fields(world, plots)


def colors(world, negative=False):
    import gzip

    centers = [(-2, -2)] if negative else [(1056, 1032), (1050, 1030)]
    for k, center in enumerate(centers):
        sample = gzip.decompress((world / f"data/map_{k}.dat").read_bytes())
        for name, expected in zip((b"xCenter", b"zCenter"), center):
            assert struct.unpack_from(">i", sample, sample.index(name) + 7)[0] == expected
        start = sample.index(b"colors") + 10
        # The stone patch stays on a whole eight-block grid. The second
        # map is one pixel northwest of the first along both axes.
        assert sample[start + (64 + k) * 129] == 45
        print("Center", center, "stone at", 64 + k, flush=True)
    if negative:
        return
    data = gzip.decompress((world / "data/map_0.dat").read_bytes())
    i = data.index(b"colors") + 10
    for row, expected in [
        (65, [45, 45, 45, 45]),
        (66, [45, 45, 53, 45]),
        (71, [50, 50, 49, 49, 49, 49, 48, 49, 48, 48, 48, 48, 48, 48]),
        (72, [50, 49, 50, 49, 49, 48, 49, 48, 48, 48, 48, 48, 48, 48]),
        (74, [45, 45, 45, 46, 45, 46, 45, 46, 45, 46, 46, 46]),
        (76, [45, 45, 44, 45, 44, 45, 44, 45, 44, 45, 44, 44]),
    ]:
        start = i + 128 * row + 60
        actual = list(data[start:start + len(expected)])
        print("Survey", row, actual, flush=True)
        assert actual == expected
    print(
        "Pads",
        [
            (bid, data[i + (65 + j // 8) * 128 + 64 + j % 8])
            for j, bid in enumerate(MATERIALS)
        ],
    )
    assert [
        data[i + (65 + j // 8) * 128 + 64 + j % 8] for j in range(len(MATERIALS))
    ] == [
        45,
        5,
        41,
        45,
        53,
        45,
        9,
        9,
        45,
        45,
        45,
        53,
        29,
        41,
        45,
        45,
        45,
        13,
        25,
        25,
        45,
        53,
        45,
        45,
        45,
        25,
        41,
        45,
        21,
        33,
        37,
        29,
        45,
        9,
        41,
        29,
        45,
        29,
        5,
        45,
        45,
    ]


def resume(port, a):
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.wait(lambda: p.position is not None)
        a.send(bytes([12]) + struct.pack(">ffB", 90.0, 0.0, 1))
        a.pump(1.0)
        a.move(8.5, 4, 1.5)
        a.pump(0.65)
        b.send(bytes([12]) + struct.pack(">ffB", 180.0, 0.0, 1))
        a.move(13.5, 4, 1.5)
        a.pump(0.6)
        for p in a, b:
            p.wait(
                lambda: any(v[:3] == bytes([0, 64, 0]) for i, d, v in p.maps),
                seconds=10,
            )
            print(
                "Icons",
                [(n, v.hex()) for n, (i, d, v) in enumerate(p.maps) if v[0] == 1],
            )
            print(
                "Middle",
                [
                    (n, v[67])
                    for n, (i, d, v) in enumerate(p.maps)
                    if v[:3] == bytes([0, 64, 0])
                ],
            )
            expected = 64 if p is a else 128
            assert any(
                v == bytes([1, expected, 1, 255, expected, 1, 0]) for i, d, v in p.maps
            )
            assert any(v[:3] == bytes([0, 64, 0]) and v[67] == 5 for i, d, v in p.maps)


def away(world, trial):
    import gzip

    path = world / "data/map_0.dat"
    data = bytearray(gzip.decompress(path.read_bytes()))
    if trial == "distant":
        struct.pack_into(">i", data, data.index(b"xCenter") + 7, 1024)
    else:
        data[data.index(b"dimension") + 9] = 255 if trial == "nether" else 1
    path.write_bytes(gzip.compress(data))


def observe_away(port, a):
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.wait(lambda: p.position is not None)
            p.wait(lambda: any(d == 0 and v[:3] == bytes([0, 64, 0])
                               for _, d, v in p.maps), seconds=10)
            assert [v for _, _, v in p.maps if v[0] == 1] == [bytes([1])]
            assert any(v[:3] == bytes([0, 64, 0]) and v[67] == 5
                       for _, _, v in p.maps)
            print("Preserved distant map", p.entity, flush=True)
