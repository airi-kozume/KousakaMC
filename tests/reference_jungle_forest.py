"""Measure ordinary trees, shrubs and giant trunks in natural jungle terrain."""

from collections import Counter


def inspect_jungle(a, b, shared, wood):
    roots = {}
    flags = Counter()
    cover = Counter()
    for (x, y, z), (species, biome) in wood.items():
        if a.block((x, y - 1, z))[0] not in (2, 3):
            continue
        h = 1
        while (x, y + h, z) in wood:
            h += 1
        roots[x, y, z] = (species, biome, h)
    giants = Counter()
    shrubs = Counter()
    profiles = Counter()
    singles = Counter()
    occupied = set()
    for (x, y, z), (species, biome, h) in roots.items():
        if species != 3 or h < 10:
            continue
        square = {(x + i, y, z + j) for i in (0, 1) for j in (0, 1)}
        if all(p in roots and roots[p][0] == 3 and roots[p][2] >= 9 for p in square):
            heights = tuple(roots[p][2] for p in sorted(square))
            giants[biome, heights] += 1
            occupied.update(square)
    for (x, y, z), (species, biome, h) in roots.items():
        if biome not in (21, 22) or (x, y, z) in occupied:
            continue
        if species != 3 or h > 1:
            singles[biome, species, h] += 1
            continue
        if not all(
            ((x + i) // 16, (z + j) // 16) in shared for i in (-2, 2) for j in (-2, 2)
        ):
            continue
        for dy in range(3):
            count = 0
            for i in range(-2, 3):
                for j in range(-2, 3):
                    bid, m = a.block((x + i, y + dy, z + j))
                    if bid == 18:
                        count += 1
                        shrubs[dy, m] += 1
            profiles[dy, count] += 1
    for cx, cz in shared:
        mask, data = a.columns[cx, cz]
        for sy in range(3, 9):
            if not mask & (1 << sy):
                continue
            index = (mask & ((1 << sy) - 1)).bit_count() * 4096
            for i, bid in enumerate(data[index : index + 4096]):
                if bid not in (106, 31, 18):
                    continue
                biome = data[-256 + i % 256]
                if biome not in (21, 22):
                    continue
                p = cx * 16 + i % 16, sy * 16 + i // 256, cz * 16 + i % 256 // 16
                cell = a.block(p)
                other = b.block(p)
                if bid in (18, 31) and cell != other:
                    assert cell[0] == other[0] == 18 and cell[1] ^ other[1] == 8, (
                        p,
                        cell,
                        other,
                    )
                    flags[cell[1], other[1]] += 1
                cover[biome, bid, cell[1]] += 1
    print("Giant squares", giants, "others", singles, flush=True)
    print("Shrub leaf metadata", shrubs, "counts", profiles, flush=True)
    print("Cover", cover, "leaf flag changes", flags, flush=True)
