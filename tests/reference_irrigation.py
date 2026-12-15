"""Observe imported irrigated single and double wheat beds after Rust random ticks."""

import shutil

# West edge, soil Y, northern border, number of beds and accessible crop X.
FIELDS = {12: (110, 93, 179, 1, 111), 12613: (55, 72, 43, 2, 62)}


def stage(world, source, seed, visitors):
    _, y, z, _, x = FIELDS[seed]
    shutil.copytree(source / str(seed), world)
    visitors(world, (x, y + 1, z), offsets=(.5, 1.5),
             target_equipment=[(0, 295, 0, 0)], survival=True)


def observe(a, b, seed):
    left, y, z, beds, x = FIELDS[seed]
    cells = [(left + dx, y, z + dz) for dx in range(6 * beds + 1) for dz in range(9)]
    for p in (a, b):
        p.wait(lambda: p.position and all(p.block(cell) is not None for cell in cells), seconds=20)
        assert p.mode == 0
        for u, _, v in cells:
            below = p.block((u, y, v))
            above = p.block((u, y + 1, v))
            if (u - left) % 6 == 0 or v in (z, z + 8):
                assert (below, above) == ((17, 0), (0, 0))
            elif (u - left) % 6 == 3:
                assert below in ((8, 0), (9, 0)) and above == (0, 0)
            else:
                assert below == (60, 7) and above[0] == 59
    wheat = next((x, y + 1, r) for r in range(z + 1, z + 4)
                 if a.block((x, y + 1, r)) == b.block((x, y + 1, r)) == (59, 7))
    a.dig(wheat)
    soil = (x, y, wheat[2])
    for p in (a, b):
        p.wait(lambda: p.block(wheat) == (0, 0))
        p.wait(lambda: any(stack[0] == 296 for stack, _, _ in p.drops.values()))
        assert p.block(soil) == (60, 7)
    b.use(soil, 1, 295)
    for p in (a, b):
        p.wait(lambda: p.block(wheat) == (59, 0))
        assert p.block(soil) == (60, 7)
    print("Hydrated soil", beds * 28, "harvested and replanted", wheat)
