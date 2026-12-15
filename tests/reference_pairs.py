"""Compare pairs of villagers sharing a single door at night."""

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from statistics import median
import time
from reference_residents import arrive_together
from reference_snowman import creature

sites = {
    (1152 + x, 1152 + z): (1 if x < 0 else 3, z < 0)
    for x in range(-40, 41, 16)
    for z in (-24, -8, 8, 24)
}


def stage_pairs(place, mobs):
    for (x, z), (wall, occupied) in sites.items():
        for dx in range(-wall, wall + 1):
            for dz in range(-5, 8):
                if dz < 0:
                    place(x + dx, 7, z + dz, 1)
                if abs(dx) == wall or dz in (-5, 7) or (dz == 0 and dx):
                    for y in (4, 5):
                        place(x + dx, y, z + dz, 1)
        place(x, 4, z, 64, 1)
        place(x, 5, z, 64, 8)
        for offset in (-0.6 if occupied else 3.5, 5.5):
            mobs[x // 16, int(z + offset) // 16].append(
                creature(x + 0.5, z + offset, b"Villager", 20)
            )


def observe_pairs(a, b, string):
    arrive_together(a, b)
    pairs = defaultdict(list)
    for i, (kind, (x, _, z)) in a.births.items():
        if kind == 120 and i in b.births:
            site = min(sites, key=lambda s: (x - s[0]) ** 2 + (z - s[1]) ** 2)
            pairs[site].append(i)
    assert len(pairs) == 24 and all(len(v) == 2 for v in pairs.values()), pairs
    start = time.monotonic()
    a.send(bytes([3]) + string("/time set 15000"))

    def track(p):
        samples = defaultdict(list)
        while True:
            now = time.monotonic() - start
            for site, ids in pairs.items():
                coords = tuple(
                    (u - site[0] * 32, w - site[1] * 32)
                    for i in ids
                    for u, _, w in [p.mobs[i][1]]
                )
                previous = samples[site]
                if not previous or previous[-1][1] != coords:
                    previous.append((round(now, 3), coords))
            if now >= 35:
                break
            p.packet()
        return samples

    with ThreadPoolExecutor(max_workers=2) as pool:
        logs = list(pool.map(track, (a, b)))
    for peer, log in zip((a, b), logs):
        for width in (1, 3):
            rooms = {
                site: intervals(trace)
                for site, trace in sorted(log.items())
                if sites[site][0] == width
            }
            complete = [span for _, spans, _ in rooms.values() for span in spans]
            entered = sum(arrived for arrived, _, _ in rooms.values())
            close = sum(
                bool(spans) or bool(clipped) for _, spans, clipped in rooms.values()
            )
            clipped = sum(count for _, _, count in rooms.values())
            print(
                peer.entity,
                "width",
                width * 2 - 1,
                "entered",
                entered,
                "close",
                close,
                "clipped",
                clipped,
            )
            for bound in (19, 12):
                durations = [dt for dt, nearest in complete if nearest <= bound]
                if durations:
                    print(
                        "min separation at most",
                        bound,
                        "count",
                        len(durations),
                        "seconds min / median / max",
                        min(durations),
                        median(durations),
                        max(durations),
                    )
            assert entered >= 6


def intervals(trace):
    # Coalesce near-simultaneous moves for the two entities. Otherwise
    # the old position of the second can briefly overlap the new first.
    states = []
    for t, coords in trace:
        if states and t - states[-1][0] < 0.03:
            states.pop()
        states.append((t, coords))
    spans = []
    first = None
    arrived = False
    clipped = 0
    for t, ((x, z), (u, v)) in states:
        indoor = max(z, v) < 0
        arrived |= indoor
        gap = max(abs(x - u), abs(z - v))
        if indoor and gap < 20:
            if first is None:
                first = t
                nearest = gap
            nearest = min(nearest, gap)
        elif first is not None:
            if indoor and first > 0:
                spans.append((round(t - first, 3), nearest))
            else:
                clipped += 1
            first = None
    return arrived, spans, clipped + int(first is not None)
