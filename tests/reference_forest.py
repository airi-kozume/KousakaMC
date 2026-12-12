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
