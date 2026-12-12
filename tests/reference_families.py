"""Measure profession and family age metadata in nine isolated settlements."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import re
import time
import zlib

from reference_guardians import stage_plots
from reference_residents import arrive_together


def sites(sample):
    plots = [
        (9, 2, 1, "oak"), (8, 2, 1, "oak"), (24, 5, 1, "oak"),
        (21, 5, 5, "oak"), (24, 2, 1, "oak"), (21, 5, 6, "oak"),
        (24, 5, 1, "symmetric"), (24, 5, 1, "iron"), (21, 5, 1, "oak"),
    ]
    if sample == "capacity":
        plots = [(8, 2, 1, "oak"), (9, 2, 1, "oak"), (12, 3, 1, "oak")] * 3
    elif sample == "ages":
        plots = [(21, 2, 1, "oak")] * 9
    return {
        (1152 + (i % 3 - 1) * 76, 1152 + (i // 3 - 1) * 76): plot
        for i, plot in enumerate(plots)
    }


def stage(world, sample):
    stage_plots(world, sites(sample), False)


def observe(a, b, seconds, sample):
    centers = sites(sample)
    a.status_events, b.status_events = [], []
    arrive_together(a, b)

    def site(p):
        x, _, z = p
        return min(centers, key=lambda u: (x - u[0]) ** 2 + (z - u[1]) ** 2)

    for peer in (a, b):
        counts = Counter(site(p) for k, p in peer.births.values() if k == 120)
        assert counts == {c: s[1] for c, s in centers.items()}, counts
    print("Shared starting populations", counts, flush=True)
    start = time.monotonic()
    seen = set(a.births)
    census = Counter()
    with ThreadPoolExecutor(max_workers=2) as pool:
        while time.monotonic() - start < seconds:
            list(pool.map(lambda p: p.pump(.25), (a, b)))
            for i, (kind, pos) in a.births.items():
                if kind != 120 or i in seen or i not in b.births:
                    continue
                center = site(pos)
                assert b.births[i][0] == 120 and site(b.births[i][1]) == center
                role = a.mobs[i][2][16][0]
                assert b.mobs[i][2][16] == (role,) and role in range(5)
                assert all(peer.mobs[i][2][12][0] < 0 for peer in (a, b))
                print("Birth", round(time.monotonic() - start, 2), center,
                      centers[center], i, pos, "profession", role, flush=True)
                for peer in (a, b):
                    ages = {
                        j: peer.mobs[j][2][12][0]
                        for j, (k, p) in peer.births.items()
                        if k == 120 and site(p) == center and j in peer.mobs
                    }
                    print("Observed ages", peer.entity, ages, flush=True)
                seen.add(i)
                census[center] += 1
    print("Shared births", census, flush=True)
    for peer in (a, b):
        events = [(round(t - start, 2), eid, code) for t, eid, code in peer.status_events]
        print("Family status", peer.entity, events, flush=True)


def saved(world):
    region = (world / "region/r.2.2.mca").read_bytes()
    ages = []
    for i in range(0, 4096, 4):
        off = int.from_bytes(region[i : i + 3], "big") * 4096
        if not off:
            continue
        size = int.from_bytes(region[off : off + 4], "big")
        chunk = zlib.decompress(region[off + 5 : off + 4 + size])
        if b"Villager" in chunk:
            ages.extend(
                int.from_bytes(age, "big", signed=True)
                for age in re.findall(rb"\x03\x00\x03Age(.{4})", chunk, re.S)
            )
    print("Saved Age fields in occupied columns", sorted(ages), flush=True)
