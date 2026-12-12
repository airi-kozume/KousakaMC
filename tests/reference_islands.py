"""Observe mushroom islands and their shores on the 1.2.5 server."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def census(a, b):
    def sample(p):
        p.wait(lambda: p.position and len(p.columns) >= 70, seconds=24)
        p.pump(3)
        return {i for i, (k, _) in p.births.items() if k == 96}

    with ThreadPoolExecutor(max_workers=2) as pool:
        left, right = pool.map(sample, (a, b))
    shared = a.columns.keys() & b.columns.keys()
    counts = Counter()
    top = Counter()
    stems = Counter()
    heights = {14: [], 15: []}
    flora = Counter()
    beds = Counter()
    for cx, cz in shared:
        data = a.columns[cx, cz][1][-256:]
        assert data == b.columns[cx, cz][1][-256:]
        counts.update(data)
        for i, biome in enumerate(data):
            if biome not in (14, 15):
                continue
            x, z = cx * 16 + i % 16, cz * 16 + i // 16
            for y in range(130, 0, -1):
                bid, meta = a.block((x, y, z))
                if bid in (39, 40, 99, 100):
                    flora[biome, bid, meta] += 1
                elif bid:
                    top[biome, bid] += 1
                    if bid == 9:
                        floor = next(
                            a.block((x, j, z))[0]
                            for j in range(y - 1, 0, -1)
                            if a.block((x, j, z))[0] != 9
                        )
                        beds[biome, floor] += 1
                    heights[biome].append(y)
                    assert b.block((x, y, z)) == (bid, meta)
                    if a.block((x, y + 1, z)) in [(99, 10), (100, 10)]:
                        height = 1
                        while a.block((x, y + height, z))[0] in (99, 100):
                            height += 1
                        stems[biome, a.block((x, y + 1, z))[0], height - 1] += 1
                    break
    print("shared", len(shared), "biomes", counts)
    print("top", top)
    for biome, ys in heights.items():
        if ys:
            print("elevation", biome, min(ys), sum(ys) / len(ys), max(ys))
    print("beds", beds)
    print("stems", stems)
    print("flora", flora)
    print("mooshrooms", len(left & right))
    print("destroyed", len(left & a.destroyed.keys()), len(right & b.destroyed.keys()))
    for i in sorted(left & right):
        x, y, z = a.births[i][1]
        print("cow", i, (x, y, z), a.block((x, y - 1, z)), a.mobs[i][2])


def stage(world, mode):
    biome = int(mode.split("-")[0])
    from reference_plots import write_fields
    from reference_weather import stage_level
    import gzip
    import struct

    stage_level(world, "dry")
    level = world / "level.dat"
    raw = gzip.decompress(level.read_bytes())
    clock = b"\x04\x00\x04Time"
    raw = raw.replace(
        clock + struct.pack(">q", 6000),
        clock + struct.pack(">q", 18300 if mode.endswith("night") else 6300),
    )
    level.write_bytes(gzip.compress(raw))
    fields = []
    for cx in range(64, 77):
        for cz in range(64, 77):
            cells = bytearray(4096)
            cells[0:256] = bytes([7]) * 256
            cells[256:768] = bytes([3]) * 512
            for i in range(256):
                cells[768 + i] = (
                    110
                    if mode.endswith("mycelium")
                    else [110, 110, 2, 3][(i % 16) // 4]
                )
            fields.append((cx, cz, cells, bytes(2048), [4] * 256))
    write_fields(world, fields, biomes=bytes([biome]) * 256)


def observe(a, b):
    periods = 2

    def watch(p):
        p.wait(lambda: p.position and len(p.columns) > 35, seconds=25)
        start = p.time
        p.wait(lambda: p.time > start + periods * 400, seconds=periods * 35 + 12)
        print(
            "births", p.entity, start, p.time, Counter(k for k, _ in p.births.values())
        )
        return set(p.births)

    with ThreadPoolExecutor(max_workers=2) as pool:
        left, right = pool.map(watch, (a, b))
    for i in sorted(left & right):
        k, (x, y, z) = a.births[i]
        print("animal", k, i, (x, y, z), a.block((x, y - 1, z)), a.mobs[i][2])
