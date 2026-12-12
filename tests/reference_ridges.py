"""Observe 1.2.5 hill and coastal surfaces and boundaries through two protocol clients."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(a, b, coast=False):
    def arrive(p):
        p.wait(lambda: p.position and len(p.columns) >= 70, seconds=25)
        p.pump(3)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
    assert len(shared) >= 45
    biomes = {}
    for cx, cz in shared:
        data = a.columns[cx, cz][1][-256:]
        assert data == b.columns[cx, cz][1][-256:]
        for i, biome in enumerate(data):
            biomes[cx * 16 + i % 16, cz * 16 + i // 16] = biome
    print("shared", len(shared), "biomes", Counter(biomes.values()))
    for target in ((16, 7, 11, 10) if coast else (2, 17, 3, 20, 4, 18)):
        sites = [p for p, biome in biomes.items() if biome == target]
        if not sites:
            continue
        boundary = Counter()
        top = Counter()
        plants = Counter()
        surface = Counter()
        bed = Counter()
        depths = Counter()
        heights = []
        updates = Counter()
        for x, z in sites:
            for dx, dz in ((0, 1), (0, -1), (1, 0), (-1, 0)):
                other = biomes.get((x + dx, z + dz))
                if other is not None and other != target:
                    boundary[other] += 1
            for y in range(160, 0, -1):
                block, meta = a.block((x, y, z))
                other = b.block((x, y, z))
                if (block, meta) != other:
                    updates[(block, meta), other] += 1
                    break
                if not block:
                    continue
                if block in (17, 18, 31, 32, 37, 38, 39, 40, 78, 81, 83, 86, 106):
                    if a.block((x, y - 1, z))[0] != block:
                        plants[block, meta] += 1
                    continue
                top[block] += 1
                heights.append(y)
                surface[y, block] += 1
                if block in (8, 9, 79):
                    depth = 1
                    while a.block((x, y - depth, z))[0] in (8, 9):
                        depth += 1
                    bed[depth, a.block((x, y - depth, z))[0]] += 1
                if block == 12:
                    d = 1
                    while a.block((x, y - d, z))[0] == 12:
                        d += 1
                    depths[d, a.block((x, y - d, z))[0]] += 1
                break
        print(
            target,
            "y",
            min(heights),
            round(sum(heights) / len(heights), 2),
            max(heights),
            "top",
            top,
            "border",
            boundary,
        )
        print(
            target,
            "changes between joins",
            updates,
            "plants",
            plants,
            "sand depth and substrate",
            depths.most_common(8),
        )

        if coast:
            print(
                target, "ground", surface.most_common(16), "beds", bed.most_common(12)
            )
