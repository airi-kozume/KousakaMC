"""Observe enderman block metadata in disposable native pens."""

from contextlib import closing
import struct
from reference_plots import write_fields


def stage(world, visitors, mode):
    def tag(kind, key, value):
        return struct.pack(">BH", kind, len(key)) + key.encode() + value

    blocks = bytearray(4096)
    for y, bid in enumerate((7, 3, 3, 1)):
        blocks[256 * y : 256 * (y + 1)] = bytes([bid]) * 256
    heights = [4] * 256
    entities = []
    spots = (
        [(8, 10)]
        if mode == "death"
        else [(x, z) for x in (2, 6, 10, 14) for z in (2, 6, 10, 14)]
    )
    palette = [1, 2, 3, 4, 5, 12, 13, 17, 18, 20, 35, 46, 82, 86, 103, 110]
    if mode == "plants":
        palette = [6, 30, 31, 32, 37, 38, 39, 40, 78, 79, 80, 81, 83, 87, 88, 91]
    for slot, (x, z) in enumerate(spots):
        for dx in range(-1, 2):
            for dz in range(-1, 2):
                i = 16 * (z + dz) + x + dx
                blocks[256 * 7 + i] = 1
                heights[i] = 8
                if dx or dz:
                    for y in range(4, 7):
                        blocks[256 * y + i] = (
                            20 if y == 5 else (3 if mode == "lift" and y == 4 else 1)
                        )
                    if mode in ("palette", "plants"):
                        blocks[256 * 4 + i] = palette[slot]
                        if mode == "plants":
                            blocks[256 * 3 + i] = 12 if palette[slot] in (32, 81) else 3
                            if palette[slot] == 81 and dx * dz:
                                blocks[256 * 4 + i] = 0
                    if mode == "place":
                        blocks[256 * 4 + i] = 0
        carried = 0 if mode in ("lift", "palette", "plants") else 35
        entities.append(
            tag(8, "id", b"\0\x08Enderman")
            + tag(9, "Pos", struct.pack(">Biddd", 6, 3, x + 1024.5, 4.0, z + 1024.5))
            + tag(9, "Motion", struct.pack(">Biddd", 6, 3, 0.0, 0.0, 0.0))
            + tag(9, "Rotation", struct.pack(">Biff", 5, 2, 0.0, 0.0))
            + tag(2, "Health", struct.pack(">h", 1))
            + tag(2, "carried", struct.pack(">h", carried))
            + tag(2, "carriedData", struct.pack(">h", 12 if carried else 0))
            + tag(2, "Air", struct.pack(">h", 300))
            + tag(1, "OnGround", bytes([1]))
            + bytes(1)
        )
    if mode == "death":
        for y in range(4, 7):
            blocks[256 * y + 16 * 9 + 8] = 0
    write_fields(world, [(64, 64, blocks, bytes(2048), heights)], {(64, 64): entities})
    visitors(world, (1032, 4, 1032), offsets=(0.5, 1.5))


def trial(port, a, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.wait(lambda: any(k == 58 for k, _, _ in p.mobs.values()))

        def info(p):
            return {i: (m[16], m[17]) for i, (k, _, m) in p.mobs.items() if k == 58}

        print("before", info(a), info(b), flush=True)
        if mode == "death":
            a.send(bytes([7]) + struct.pack(">iiB", a.entity, next(iter(info(a))), 1))
            a.pump(2)
            b.pump(0.4)
            assert info(a) == info(b)
            assert not any(
                drop[0][0] == 35 for p in (a, b) for drop in p.drops.values()
            )
            print("drops", a.drops, b.drops, flush=True)
        else:
            from concurrent.futures import ThreadPoolExecutor

            with ThreadPoolExecutor(max_workers=2) as pool:
                list(
                    pool.map(
                        lambda peer: peer.pump(
                            42 if mode in ("palette", "plants") else 20
                        ),
                        (a, b),
                    )
                )
            b.pump(0.5)
            print("after", info(a), info(b), flush=True)
            print("lifted", sorted({v[0][0] for v in info(a).values()}))
            if mode == "place":
                shared = [
                    (x, z)
                    for x in range(1024, 1040)
                    for z in range(1024, 1040)
                    if a.block((x, 4, z)) == b.block((x, 4, z)) == (35, 12)
                ]
                assert shared
                assert any(
                    v == ((0,), (12,)) and info(b).get(eid) == v
                    for eid, v in info(a).items()
                )
                for peer in a, b:
                    print(
                        "wool",
                        [
                            (x, z, peer.block((x, 4, z)))
                            for x in range(1024, 1040)
                            for z in range(1024, 1040)
                            if peer.block((x, 4, z))[0] == 35
                        ],
                    )
