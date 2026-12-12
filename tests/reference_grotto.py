"""Two-player controls for hostile and aquatic spawns near island borders."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import reference_plots
from reference_weather import stage_level


def stage(world, mode):
    biome, zone = mode.split("-")
    biomes = bytes(
        [1, 14, 15, 1][(i % 16) // 4] if biome == "mix" else int(biome)
        for i in range(256)
    )
    if zone == "tank":
        import reference_squid

        reference_squid.stage(world, "48-62", biomes=biomes)
        return
    stage_level(world, "golem-duel" if zone == "night" else "dry")
    top = 4
    room = None
    b = bytearray(4096)
    b[:256] = bytes([7]) * 256
    b[256:1024] = bytes([1]) * 768
    if zone == "cave":
        top = 9
        b[2048:2304] = bytes([1]) * 256
        room = (bytes(2048), bytes(1152) + bytes([255]) * 896)
    plots = [
        (cx, cz, b, bytes(2048), [top] * 256)
        for cx in range(64, 81)
        for cz in range(64, 81)
    ]
    reference_plots.write_fields(world, plots, biomes=biomes, room_light=room)
    print(mode, flush=True)


def observe(a, b):
    def watch(p):
        p.wait(lambda: p.position and len(p.columns) > 36, seconds=24)
        start = p.time
        p.wait(lambda: p.time >= start + 205, seconds=18)
        print(
            "births",
            p.entity,
            p.position,
            start,
            p.time,
            Counter(k for k, _ in p.births.values()),
            flush=True,
        )
        return set(p.births)

    with ThreadPoolExecutor(max_workers=2) as pool:
        left, right = pool.map(watch, (a, b))
    counts = Counter()
    for i in sorted(left & right):
        k, (x, y, z) = a.births[i]
        key = (x // 16, z // 16)
        if key not in a.columns or key not in b.columns:
            continue
        if k > 59 and k != 94:
            continue
        idx = (z % 16) * 16 + (x % 16)
        biome = a.columns[key][1][-256 + idx]
        assert b.columns[key][1][-256 + idx] == biome
        assert b.births[i][0] == k
        counts[biome, k, y] += 1
        if biome in (14, 15):
            print("crossing", i, k, (x, y, z), b.births[i][1], biome)
    print("profile", counts, flush=True)
