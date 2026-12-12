"""Inspect naturally generated trees across shared protocol 29 columns."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(a, b):
    def arrive(peer):
        peer.wait(
            lambda: peer.position is not None and len(peer.columns) >= 60, seconds=25
        )
        peer.pump(1.5)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
    assert len(shared) >= 40
    biomes = Counter()
    wood = {}
    for cx, cz in shared:
        mask, data = a.columns[cx, cz]
        biomes.update(data[-256:])
        assert data[-256:] == b.columns[cx, cz][1][-256:]
        for sy in range(16):
            if not mask & (1 << sy):
                continue
            pos = (mask & ((1 << sy) - 1)).bit_count() * 4096
            end = pos + 4096
            while (i := data.find(b"\x11", pos, end)) != -1:
                x, y, z = (
                    cx * 16 + i % 16,
                    sy * 16 + (i % 4096) // 256,
                    cz * 16 + i % 256 // 16,
                )
                p = x, y, z
                assert a.block(p) == b.block(p)
                wood[p] = a.block(p)[1], data[-256 + i % 256]
                pos = i + 1
    if biomes[21] or biomes[22]:
        from reference_jungle_forest import inspect_jungle

        inspect_jungle(a, b, shared, wood)
    if biomes[5] or biomes[19]:
        inspect_taiga(a, b, shared, wood)
    trees = Counter()
    limbs = Counter()
    cross = Counter()
    for (x, y, z), (species, biome) in wood.items():
        if (x, y - 1, z) in wood:
            continue
        if a.block((x, y - 1, z))[0] not in (2, 3):
            limbs[biome, species] += 1
            continue
        h = 1
        while (x, y + h, z) in wood:
            h += 1
        trees[biome, species, h] += 1
        if all(
            ((x + i) // 16, (z + j) // 16) in shared for i in (-1, 1) for j in (-1, 1)
        ):

            def layer(dy):
                return sum(
                    a.block((x + i, y + dy, z + j))[0] == 18
                    for i in range(-1, 2)
                    for j in range(-1, 2)
                )

            cross[biome, species, layer(h), layer(h + 1), layer(h + 2)] += 1
    print(
        "Shared",
        len(shared),
        "biomes",
        biomes,
        "trunks",
        trees,
        "limbs",
        limbs,
        "tops",
        cross,
        flush=True,
    )


def inspect_taiga(a, b, shared, wood):
    surfaces = Counter()
    leaf_flags = Counter()
    near_wood = Counter()
    adjacent = {
        (x + i, y + j, z + k)
        for x, y, z in wood
        for i in (-1, 0, 1)
        for j in (-1, 0, 1)
        for k in (-1, 0, 1)
    }
    trees = Counter()
    for cx, cz in shared:
        mask, data = a.columns[cx, cz]
        for i, biome in enumerate(data[-256:]):
            if biome not in (5, 19):
                continue
            x, z = cx * 16 + i % 16, cz * 16 + i // 16
            y = next(
                (
                    y
                    for y in range(mask.bit_length() * 16 - 1, 0, -1)
                    if a.block((x, y, z))[0]
                ),
                0,
            )
            top = a.block((x, y, z))
            other = b.block((x, y, z))
            if other != top:
                # Natural decay checks can clear flag 8 between two arrivals.
                assert top[0] == other[0] == 18 and top[1] ^ other[1] == 8, (
                    x,
                    y,
                    z,
                    top,
                    other,
                )
                leaf_flags[top[1], other[1]] += 1
            below = a.block((x, y - 1, z))[0] if top[0] == 78 else None
            surfaces[biome, top[0], below] += 1
            if 0 < x % 16 < 15 and 0 < z % 16 < 15:
                for dy in range(max(0, y - 16), y + 1):
                    p = x, dy, z
                    bid, m = a.block(p)
                    if bid == 18 and m & 3 == 1:
                        near_wood[p in adjacent, m] += 1
    for (x, y, z), (species, biome) in wood.items():
        if (
            species != 1
            or biome not in (5, 19)
            or a.block((x, y - 1, z))[0] not in (2, 3)
        ):
            continue
        if not all(
            ((x + i) // 16, (z + j) // 16) in shared for i in (-4, 4) for j in (-4, 4)
        ):
            continue
        height = 1
        while (x, y + height, z) in wood:
            height += 1
        apex = height
        while a.block((x, y + apex + 1, z))[0] == 18:
            apex += 1
        profile = []
        for dy in range(apex, -1, -1):
            radius = 0
            for n in range(1, 5):
                if not all(
                    a.block((x + i, y + dy, z + j))[0] == 18
                    for i, j in ((-n, 0), (n, 0), (0, -n), (0, n))
                ):
                    break
                radius = n
            profile.append(radius)
        trees[biome, height, tuple(profile)] += 1
    print("Spruce leaf proximity and flags", near_wood, flush=True)
    print(
        "Cold tops",
        surfaces,
        "leaf check changes",
        leaf_flags,
        "spruce radial lower bounds",
        trees,
        flush=True,
    )
