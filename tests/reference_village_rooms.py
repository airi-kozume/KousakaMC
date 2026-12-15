"""Measure building floors, doors and saved occupants on the retained flat village sample."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
import tempfile

from reference_village_layouts import generate, load

# Preserve the original cohort. Early saves can still have moving lava, which
# is excluded by the earlier survey's selection for settled forge basins.
WELLS = {
    1: [(83, 67)],
    3: [(163, 195)],
    4: [(-845, 1091), (147, 323)],
    6: [(227, 67)],
    9: [(147, 67)],
    11: [(227, 195)],
    12: [(227, 323)],
    14: [(307, 67)],
    15: [(67, 195)],
    16: [(-1773, 771)],
}

# Bounding size, distinctive marker (height above floor, block), and floor materials.
# Material totals separate adjacent lots without needing the individual plans.
KINDS = {
    "hut": (4, 5, (1, 64), {3: 6, 4: 14}),
    "square": (5, 5, (1, 4), {4: 25}),
    "large": (9, 11, (1, 64), {4: 36, 5: 53}),
    "library": (6, 9, (1, 58), {4: 54}),
    "tower": (5, 9, (9, 65), {4: 35}),
    "smithy": (7, 10, (1, 54), {4: 70}),
    "butcher": (6, 9, (1, 43), {4: 26, 5: 19, 43: 9}),
}


def buildings(b, floor):
    floors = {
        (x, z): k for (x, y, z), k in b.items() if y == floor and k in (3, 4, 5, 43)
    }
    for kind, (w, h, marker, materials) in KINDS.items():
        anchors = {(x, z) for (x, y, z), k in b.items() if (y - floor, k) == marker}
        seen = set()
        for width, depth in sorted({(w, h), (h, w)}):
            # A square has a stone post at each corner. Other markers can
            # fall anywhere inside the measured rectangle.
            origins = (
                anchors
                if kind == "square"
                else {
                    (x - i, z - j)
                    for x, z in anchors
                    for i in range(width)
                    for j in range(depth)
                }
            )
            for a, c in sorted(origins):
                if kind == "square" and not all(
                    (x, z) in anchors for x in (a, a + 4) for z in (c, c + 4)
                ):
                    continue
                cells = frozenset(
                    (x, z)
                    for x in range(a, a + width)
                    for z in range(c, c + depth)
                    if (x, z) in floors
                )
                if len(cells) != sum(materials.values()) or cells in seen:
                    continue
                if kind == "tower" and not any(
                    b.get((x, floor + 1, z)) == 64 for x, z in cells
                ):
                    continue
                if Counter(floors[p] for p in cells) != materials:
                    continue
                seen.add(cells)
                yield kind, cells


def measure(root, seed):
    blocks, villagers, chunks = load(root)
    for wx, wz in WELLS[seed]:

        def near(x, z):
            return abs(x - wx) <= 80 and abs(z - wz) <= 80

        b = {p: k for p, k in blocks.items() if near(p[0], p[2])}
        local = [(x, y, z, m) for (x, y, z), m in villagers if near(x, z)]
        assert all(
            (x, z) in chunks
            for x in range((wx - 80) // 16, (wx + 80) // 16 + 1)
            for z in range((wz - 80) // 16, (wz + 80) // 16 + 1)
        )
        assert b[wx, 6, wz] == 85 and b[wx + 1, 8, wz + 1] == 4
        assert all(x % 1 == z % 1 == 0.5 for x, _, z, _ in local), (
            seed,
            "occupants moved",
        )
        used = set()
        houses = []
        # Flat terrain can still have a raised house next to another plot.
        for floor in (4, 5):
            for kind, cells in buildings(b, floor):
                assert not used & cells, (seed, wx, wz, kind, min(cells))
                used.update(cells)
                doors = sorted(
                    [x, floor + 1, z]
                    for x, z in cells
                    if b.get((x, floor + 1, z)) == 64
                )
                occupants = sorted(
                    m
                    for x, y, z, m in local
                    if y == floor + 1 and (math.floor(x), math.floor(z)) in cells
                )
                x, z = min(cells)
                houses.append(
                    dict(
                        kind=kind,
                        at=[x, floor, z],
                        area=len(cells),
                        doors=doors,
                        roles=occupants,
                    )
                )
        # The only other built floor cells at Y 4 are the well rim and
        # one exterior step into each butcher's pen.
        outside = Counter(
            k
            for (x, y, z), k in b.items()
            if y == 4 and k in (4, 5, 43) and (x, z) not in used
        )
        assert outside == {4: 12 + sum(h["kind"] == "butcher" for h in houses)}, (
            seed,
            outside,
        )
        halves = {(x, y, z) for (x, y, z), k in b.items() if k == 64}
        assert halves == {
            (x, y + dy, z) for h in houses for x, y, z in h["doors"] for dy in (0, 1)
        }, (seed, wx, wz)
        assert sum(len(h["roles"]) for h in houses) == len(local), (seed, local)
        yield dict(seed=seed, well=[wx, wz], houses=houses)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    parser.add_argument("seeds", type=int, nargs="*", default=list(WELLS))
    args = parser.parse_args()
    for seed in args.seeds:
        if seed not in WELLS:
            parser.error(f"choose a seed in {list(WELLS)}")
        with tempfile.TemporaryDirectory(prefix="village-rooms-") as world:
            root = Path(world)
            generate(args.jar.resolve(strict=True), root, seed, early_stop=True)
            for row in measure(root, seed):
                print(json.dumps(row), flush=True)


if __name__ == "__main__":
    main()
