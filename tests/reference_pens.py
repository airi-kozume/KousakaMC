"""Watch 196 native subjects in seven pen designs across one flat region.

The x chunk indexes 69 and 70 use four isolated wooden or Nether posts.
71 and 72 use complete rings. 73 and 74 substitute closed and open gates
in a wood ring. 75 uses one-block stone walls as a jumping control.
"""

from concurrent.futures import ThreadPoolExecutor
from collections import Counter
from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature


def stage(world):
    plots = []
    pop = {}
    for cx in range(69, 76):
        for cz in range(69, 76):
            cells = bytearray(4096)
            meta = bytearray(2048)
            people = []
            for y, b in enumerate([7, 3, 3, 2]):
                cells[256 * y : 256 * y + 256] = bytes([b]) * 256

            def place(x, z, id, m=0):
                i = 1024 + 16 * z + x
                cells[i] = id
                meta[i // 2] |= m << (4 * (i % 2))

            for k, kind in enumerate([b"Villager", b"Chicken", b"Pig", b"Sheep"]):
                x = 3 + 8 * (k % 2)
                z = 3 + 8 * (k // 2)
                for u in (-1, 0, 1):
                    for v in (-1, 0, 1):
                        if u == v == 0:
                            continue
                        if cx in (69, 70) and u * v != 0:
                            continue
                        if cx in (73, 74) and u == 0 and v == 1:
                            place(x + u, z + v, 107, 4 if cx == 74 else 0)
                        else:
                            place(
                                x + u,
                                z + v,
                                1 if cx == 75 else (113 if cx in (70, 72) else 85),
                            )
                people.append(creature(cx * 16 + x + 0.5, cz * 16 + z + 0.5, kind, 10))
            pop[cx, cz] = people
            plots.append((cx, cz, cells, meta, [4] * 256))
    write_fields(world, plots, pop)


def observe(a, b):
    arrive_together(a, b)

    def pen(pos):
        return pos[0] // 16, (pos[0] // 8) * 8 + 3.5, (pos[2] // 8) * 8 + 3.5

    subjects = {
        i: (k, *pen(pos)) for i, (k, pos) in a.births.items() if k in (120, 93, 90, 91)
    }
    assert len(subjects) == 196
    print(Counter((k, cx) for k, cx, x, z in subjects.values()), flush=True)
    exited = set()
    jumped = set()
    with ThreadPoolExecutor(max_workers=2) as pool:
        for t in range(600):
            list(pool.map(lambda p: p.pump(0.2), (a, b)))
            for i, (k, cx, x, z) in subjects.items():
                if not all(i in p.mobs for p in (a, b)):
                    continue
                if a.mobs[i][1][1] > 145:
                    jumped.add(i)
                if all(
                    max(abs(p.mobs[i][1][0] / 32 - x), abs(p.mobs[i][1][2] / 32 - z))
                    > 1.5
                    for p in (a, b)
                ):
                    exited.add(i)
            if t % 50 == 0 or t == 599:
                print(
                    t,
                    "exit",
                    sorted(Counter(subjects[i][:2] for i in exited).items()),
                    "jump",
                    sorted(Counter(subjects[i][:2] for i in jumped).items()),
                    flush=True,
                )
    for i in exited:
        assert subjects[i][1] in (70, 74, 75), subjects[i]
    for cx in (74, 75):
        assert {subjects[i][0] for i in exited if subjects[i][1] == cx} == {
            90,
            91,
            93,
            120,
        }
