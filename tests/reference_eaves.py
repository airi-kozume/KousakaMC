"""A one-block street between a sheltered entrance and a neighboring overhang."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from reference_residents import arrive_together
from reference_snowman import creature

plots = {
    (1152 + x, 1152 + z): kind
    for x in range(-40, 41, 16)
    for z, kind in [(-24, "bare"), (-8, "eave"), (8, "iron"), (24, "road")]
}


def stage_eaves(place, mobs):
    for (x, z), kind in plots.items():
        for dx in range(-4, 5):
            for dz in range(-6, 6):
                if dz < 0 or (kind != "bare" and dz >= 2):
                    place(x + dx, 7, z + dz, 1)
                if abs(dx) == 4 or dz in (-6, 3) or (dz == 0 and dx):
                    for y in (4, 5):
                        place(x + dx, y, z + dz, 1)
                if dz == 1:
                    place(x + dx, 3, z + dz, 13)
        place(x, 4, z, 71 if kind == "iron" else 64, 1)
        place(x, 5, z, 71 if kind == "iron" else 64, 8)
        X, Z = x - 1.5, z + (1.5 if kind == "road" else 2.5)
        mobs[int(X) // 16, int(Z) // 16].append(creature(X, Z, b"Villager", 20))


def observe_eaves(a, b):
    arrive_together(a, b)
    subjects = {
        i: min(plots, key=lambda q: (q[0] - x) ** 2 + (q[1] - z) ** 2)
        for i, (kind, (x, _, z)) in a.births.items()
        if kind == 120 and i in b.births
    }
    assert len(subjects) == 24
    with ThreadPoolExecutor(max_workers=2) as pool:
        for second in range(0, 31, 2):
            if second:
                list(pool.map(lambda p: p.pump(2), (a, b)))
            for peer in (a, b):
                counts = Counter()
                for i, (x, z) in subjects.items():
                    _, _, w = peer.mobs[i][1]
                    if w < z * 32:
                        counts[plots[x, z]] += 1
                print(peer.entity, second, counts, flush=True)
                assert not counts["iron"]
