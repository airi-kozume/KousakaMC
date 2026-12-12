"""Survey tree forms, swamp beds and hanging vines on original Java terrain."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(a, b):
    def arrive(p):
        p.wait(lambda: p.position and len(p.columns) >= 65, seconds=22)
        p.pump(2)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
    assert len(shared) >= 40
    print("columns", len(shared))
    biomes = {}
    for cx, cz in shared:
        data = a.columns[cx, cz][1][-256:]
        assert data == b.columns[cx, cz][1][-256:]
        for i, m in enumerate(data):
            biomes[cx * 16 + i % 16, cz * 16 + i // 16] = m
    print("biomes", Counter(biomes.values()))

    def bid(x, y, z):
        q = a.block((x, y, z))
        return q[0] if q else -1

    beds = Counter()
    clay = Counter()
    beds_below = Counter()
    roots = Counter()
    surface = Counter()
    layers = Counter()
    vines = Counter()
    climate = Counter()
    water = Counter()
    templates = Counter()
    crowns = Counter()
    for (x, z), biome in biomes.items():
        if biome != 6:
            continue
        for y in range(94, 0, -1):
            k, m = a.block((x, y, z))
            if not k:
                continue
            if k in (17, 18, 31, 32, 37, 38, 39, 40, 78, 81, 83, 86, 106, 111):
                if bid(x, y - 1, z) == k:
                    continue
                climate[k, m] += 1
                if k not in (106, 17):
                    continue
                assert b.block((x, y, z))[0] == k
                top = y
                while bid(x, top + 1, z) == k:
                    top += 1
                if k == 106:
                    vines[top + 1 - y] += 1
                    continue
                roots[m, bid(x, y - 1, z), top + 1 - y] += 1
                wet = sum(
                    bid(x + dx, y, z + dz) in (8, 9)
                    for dx, dz in [(0, 1), (0, -1), (1, 0), (-1, 0)]
                )
                water[y, wet] += 1
                if any(
                    (x + dx, z + dz) not in biomes or bid(x + dx, top, z + dz) == 17
                    for dx in range(-5, 6)
                    for dz in range(-5, 6)
                    if dx or dz
                ):
                    continue
                col = []
                for yy in range(top - 3, top + 3):
                    rows = []
                    for dz in range(-3, 4):
                        row = "".join(
                            {17: "T", 18: "#", 106: "v"}.get(
                                bid(x + dx, yy, z + dz), "."
                            )
                            for dx in range(-3, 4)
                        )
                        rows.append(row)
                    count = sum(row.count("#") for row in rows)
                    layers[yy - top, count] += 1
                    col.append(count)
                    templates[
                        yy - top, "/".join(r.replace("v", ".") for r in rows)
                    ] += 1
                crowns[tuple(col)] += 1
                continue
            surface[y, k] += 1
            if k in (8, 9):
                d = 1
                while bid(x, y - d, z) in (8, 9):
                    d += 1
                cell = bid(x, y - d, z)
                beds[d, cell] += 1
                if cell in (3, 12, 82):
                    thick = 1
                    while bid(x, y - d - thick, z) == cell:
                        thick += 1
                    support = bid(x, y - d - thick, z)
                    beds_below[cell, thick, support] += 1
                    if cell == 82:
                        assert b.block((x, y - d, z))[0] == 82
                        neighbors = sum(
                            bid(x + dx, y - d, z + dz) == 82
                            for dx, dz in [(0, 1), (0, -1), (1, 0), (-1, 0)]
                        )
                        clay[thick, support, neighbors] += 1
            break
    for label, c in [
        ("surfaces", surface),
        ("beds", beds),
        ("bed profiles", beds_below),
        ("clay", clay),
        ("plants", climate),
        ("roots", roots),
        ("water", water),
        ("layers", layers),
        ("crowns", crowns),
        ("vines", vines),
    ]:
        print(label, c.most_common(20))
    for level in range(-3, 3):
        print(
            level, [(r, n) for (l, r), n in templates.most_common() if l == level][:2]
        )
