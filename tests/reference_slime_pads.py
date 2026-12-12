"""Observe centered slime spawns with two clients on equal-area daylight pads."""

import struct
import zlib
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from collections import Counter


def pads(world, stage, pattern):
    def tag(kind, name, val):
        return struct.pack(">BH", kind, len(name)) + name.encode() + val

    def raw(name, val):
        return tag(7, name, struct.pack(">i", len(val)) + val)

    region = bytearray(8192)
    # Each chunk gets two 8 by 8 plots at either height. Invert with pattern 1.
    for cx in range(-32, -14):
        for cz in range(3, 22):
            hs = [39 + ((i % 16 // 8) ^ (i // 128) ^ pattern) for i in range(256)]
            rows = []
            for y in range(3):
                blocks = bytearray(4096)
                sky = bytearray(2048)
                for k, h in enumerate(hs):
                    for j in range(16):
                        dy = y * 16 + j
                        idx = j * 256 + k
                        if dy < h:
                            blocks[idx] = 1
                        else:
                            sky[idx // 2] |= 15 << (4 * (idx % 2))
                rows.append(
                    tag(1, "Y", bytes([y]))
                    + raw("Blocks", blocks)
                    + raw("Data", bytes(2048))
                    + raw("BlockLight", bytes(2048))
                    + raw("SkyLight", sky)
                    + bytes(1)
                )
            level = (
                tag(3, "xPos", struct.pack(">i", cx))
                + tag(3, "zPos", struct.pack(">i", cz))
                + tag(1, "TerrainPopulated", bytes([1]))
                + tag(4, "LastUpdate", bytes(8))
                + raw("Biomes", bytes([1]) * 256)
                + tag(11, "HeightMap", struct.pack(">257i", 256, *hs))
                + tag(9, "Sections", struct.pack(">Bi", 10, 3) + b"".join(rows))
                + tag(9, "Entities", struct.pack(">Bi", 10, 0))
                + tag(9, "TileEntities", struct.pack(">Bi", 10, 0))
                + bytes(1)
            )
            data = bytes([2]) + zlib.compress(
                tag(10, "", tag(10, "Level", level) + bytes(1))
            )
            assert len(data) < 4092
            offset = 4 * ((cz % 32) * 32 + cx % 32)
            region[offset : offset + 4] = struct.pack(
                ">I", len(region) // 4096 * 256 + 1
            )
            region.extend((struct.pack(">i", len(data)) + data).ljust(4096, b"\0"))
    path = world / "region"
    path.mkdir(parents=True)
    (path / "r.-1.0.mca").write_bytes(region)
    stage(world, (-371, 40, 199), offsets=(0.5, 2.5))


def light(peer, x, y, z):
    mask, data = peer.columns[x // 16, z // 16]
    n = (
        (mask & ((1 << (y // 16)) - 1)).bit_count() * 4096
        + y % 16 * 256
        + z % 16 * 16
        + x % 16
    )
    return [
        (data[mask.bit_count() * a + n // 2] >> (4 * (n % 2))) & 15
        for a in (6144, 8192)
    ]


def census(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in (a, b):
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/time set 6000"))
        a.wait(lambda: 6000 <= a.time < 8000)
        print("Site", a.position, b.position, a.block((-371, 38, 199)), flush=True)
        seen = set()
        results = Counter()
        with ThreadPoolExecutor(max_workers=2) as pool:
            for t in range(26):
                list(pool.map(lambda p: p.pump(5), (a, b)))
                for eid in (a.slime_spawns.keys() & b.slime_spawns.keys()) - seen:
                    seen.add(eid)
                    packed = a.slime_spawns[eid]
                    if packed != b.slime_spawns[eid]:
                        continue
                    px, py, pz = packed
                    if px % 32 != 16 or pz % 32 != 16 or py % 32:
                        continue
                    x, y, z = px // 32, py // 32, pz // 32
                    if not all((x // 16, z // 16) in p.columns for p in (a, b)):
                        continue
                    ground = [p.block((x, y - 1, z)) for p in (a, b)]
                    illumination = [light(p, x, y, z) for p in (a, b)]
                    print(
                        "spawn",
                        t,
                        eid,
                        x,
                        y,
                        z,
                        (x // 16, z // 16),
                        a.mobs.get(eid, [0, 0, {}])[2].get(16),
                        illumination,
                        ground,
                        flush=True,
                    )
                    assert ground == [(1, 0)] * 2
                    assert illumination == [[0, 15]] * 2
                    assert y == 39
                    results[y] += 1
                print("elapsed", t, len(seen), results, a.time, flush=True)
        assert results[39], "No shared centered spawns. Repeat in a fresh world."
