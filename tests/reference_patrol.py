"""Compare wild and player-built golem movement with and without village homes."""

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from math import hypot
from statistics import median
import time
from reference_guardians import stage_plots
from reference_residents import arrive_together


SURVEYS = {
    "above": (0, 3, 4, 5),
    "below": (0, -4, -5, -6),
    "east": (6, 15, 16, 17),
    "west": (-6, -15, -16, -17),
    "north": (-6, -15, -16, -17),
    "south": (6, 15, 16, 17),
    "halves": ("same", "above", "below", "equal"),
    "sill": (0, -4, -5, "raised"),
    "shade": ("oak", "iron", "balanced", "unequal"),
    "split": (16, 32, 48, 64),
}


def stage(world, sample):
    if sample in SURVEYS:
        from reference_homes import stage_homes
        stage_homes(world, sample, SURVEYS[sample])
        return
    offsets = (
        (40, 48, 54, 58, 62, 66, 70, 74)
        if sample == "edge"
        else (9, 15, 21, 25, 28, 31, 34, 38, 45, 52, 59)
    )
    patrol = [
        (sign * x, z, z > 0) for sign in (-1, 1) for x in offsets for z in (-5, 5)
    ]
    rows = (
        1 if sample == "single" else 26,
        4,
        1,
        "iron" if sample == "iron" else "oak",
    )
    stage_plots(world, {(1152, 1152): rows}, False, patrol=patrol)


def observe(a, b, sample):
    if sample in SURVEYS:
        from reference_homes import observe_homes
        observe_homes(a, b, sample, SURVEYS[sample])
        return
    arrive_together(a, b)
    start = time.monotonic()
    subjects = {
        i: (x - 1152, z - 1152)
        for i, (k, (x, y, z)) in a.births.items()
        if k == 99 and i in b.births
    }
    print("Initial positions", subjects, flush=True)
    for i, (_, z) in subjects.items():
        assert all(p.mobs[i][2][16] == (int(z > 0),) for p in (a, b))
    assert len(subjects) > 20
    with ThreadPoolExecutor(max_workers=2) as pool:
        for j in range(91):
            for p in (a, b):
                by_group = defaultdict(list)
                pos = {}
                for i, (x, z) in subjects.items():
                    if i in p.destroyed:
                        continue
                    u, _, v = p.mobs[i][1]
                    pos[i] = round(u / 32 - 1152.5, 1), round(v / 32 - 1152.5, 1)
                    by_group[(abs(x), z > 0)].append(hypot(*pos[i]))
                print(p.entity, round(time.monotonic() - start, 1), pos, flush=True)
                if j % 10 == 0:
                    print(
                        "Median distance",
                        p.entity,
                        j,
                        {k: round(median(v), 1) for k, v in sorted(by_group.items())},
                        flush=True,
                    )
            list(pool.map(lambda p: p.pump(1), (a, b)))
