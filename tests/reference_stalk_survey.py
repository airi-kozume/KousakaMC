"""Count naturally generated dead bushes, pumpkins, vines, lily pads, clay, mushrooms, cactus and sugar cane on a shared view."""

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
    assert len(shared) >= 40, len(shared)
    cells = Counter()
    plants = Counter()
    bushes = Counter()
    shrub_positions = []
    beds = Counter()
    vines = Counter()
    vine_lengths = Counter()
    pumpkins = Counter()
    patches = []
    pads = Counter()
    pad_positions = set()
    samples = []
    examples = {}
    lights = Counter()
    for cx, cz in sorted(shared):
        mask, data = a.columns[cx, cz]
        assert data[-256:] == b.columns[cx, cz][1][-256:]
        assert mask == b.columns[cx, cz][0]
        cells.update(data[-256:])
        for sy in range(16):
            if not mask & (1 << sy):
                continue
            offset = (mask & ((1 << sy) - 1)).bit_count() * 4096
            section = data[offset : offset + 4096]
            for species in (32, 39, 40, 81, 82, 83, 86, 106, 111):
                other = b.columns[cx, cz][1][offset : offset + 4096]
                assert section.count(species) == other.count(species), (cx, cz, sy, species, section.count(species), other.count(species))
                i = section.find(bytes([species]))
                while i >= 0:
                    x, y, z = (
                        16 * cx + i % 16,
                        16 * sy + i // 256,
                        16 * cz + (i // 16) % 16,
                    )
                    i = section.find(bytes([species]), i + 1)
                    soil = a.block((x, y - 1, z))[0]
                    if species == 32:
                        pos = (x, y, z)
                        assert a.block(pos) == b.block(pos)
                        assert b.block((x, y - 1, z))[0] == soil
                        bushes[data[-256 + x % 16 + 16 * (z % 16)], soil, a.block(pos)[1]] += 1
                        shrub_positions.append(pos)
                        continue
                    if species == 86:
                        pos = (x, y, z)
                        assert a.block(pos) == b.block(pos)
                        pumpkins[data[-256 + x % 16 + 16 * (z % 16)], soil, a.block(pos)[1]] += 1
                        patches.append(pos)
                        continue
                    if species == 106:
                        pos = (x, y, z)
                        assert a.block(pos) == b.block(pos)
                        biome = data[-256 + x % 16 + 16 * (z % 16)]
                        meta = a.block(pos)[1]
                        for bit, dx, dz in [(1, 0, 1), (2, -1, 0), (4, 0, -1), (8, 1, 0)]:
                            if meta & bit:
                                wall = a.block((x + dx, y, z + dz))
                                if wall is not None:
                                    vines[biome, wall[0], a.block((x, y + 1, z))[0]] += 1
                        if soil != 106:
                            n = 1
                            while y + n < 256 and a.block((x, y + n, z))[0] == 106:
                                n += 1
                            vine_lengths[biome, n] += 1
                        continue
                    if species == 111:
                        assert a.block((x, y, z)) == b.block((x, y, z))
                        support = a.block((x, y - 1, z))
                        assert support == b.block((x, y - 1, z))
                        pads[data[-256 + x % 16 + 16 * (z % 16)], y, support] += 1
                        pad_positions.add((x, y, z))
                        continue
                    if species == 82:
                        assert b.block((x, y, z))[0] == species
                        top = a.block((x, y + 1, z))[0]
                        beds[data[-256 + x % 16 + 16 * (z % 16)], top, soil] += 1
                        if len(samples) < 30:
                            samples.append((x, y, z))
                        continue
                    if species in (39, 40):
                        assert b.block((x, y, z))[0] == species
                        assert b.block((x, y - 1, z))[0] == soil
                        idx = offset + (y % 16) * 256 + (z % 16) * 16 + x % 16

                        def lighting(buf):
                            return tuple(
                                (
                                    buf[mask.bit_count() * stride + idx // 2]
                                    >> (4 * (idx % 2))
                                )
                                & 15
                                for stride in (6144, 8192)
                            )

                        light = lighting(data)
                        assert light == lighting(b.columns[cx, cz][1])
                        lights[species, *light] += 1
                        plants[species, soil, y // 16] += 1
                        examples.setdefault(species, (x, y, z))
                        continue
                    if soil == species:
                        continue
                    height = 0
                    while a.block((x, y + height, z))[0] == species:
                        assert b.block((x, y + height, z))[0] == species
                        height += 1
                    neighbors = [
                        a.block((x + dx, y - 1, z + dz))
                        for dx, dz in [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    ]
                    wet = (
                        None
                        if None in neighbors
                        else any(p[0] in (8, 9) for p in neighbors)
                    )
                    key = (
                        species,
                        data[-256 + x % 16 + 16 * (z % 16)],
                        soil,
                        height,
                        wet,
                    )
                    plants[key] += 1
                    examples.setdefault(species, (x, y, z))
    print(
        "Shared",
        len(shared),
        "biomes",
        cells,
        "plants",
        plants,
        "fungi (id, block, sky)",
        lights,
        "examples",
        examples,
        flush=True,
    )
    print("Clay (biome, over, under)", beds, "sample", samples, flush=True)
    pairs = sum(
        (x + dx, y, z + dz) in pad_positions
        for x, y, z in pad_positions
        for dx, dz in [(0, 1), (1, 0)]
    )
    print("Pads (biome, y, support)", pads, "adjacent pairs", pairs, flush=True)
    print("Vines (biome, support, above)", vines, "lengths", vine_lengths, flush=True)
    print("Pumpkins (biome, soil, facing)", pumpkins, "sample", patches[:25], flush=True)
    print("Dead bushes (biome, soil, metadata)", bushes, "sample", shrub_positions[:25], flush=True)
