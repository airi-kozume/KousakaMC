"""Measure flower status and villager approach in 196 original-server pens.

Two columns of chunks have adults, two have children and the middle three
have no resident. Glass separates pens. Each row alternates PlayerCreated.
"""

from concurrent.futures import ThreadPoolExecutor
import struct, time
from collections import Counter
from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature


def stage(world, sample):
    if sample == "night":
        from reference_weather import stage_level

        stage_level(world, "clear", 15700)
    plots = []
    people = {}
    for x in range(69, 76):
        for z in range(69, 76):
            blocks = bytearray(4096)
            for y, b in enumerate([7, 3, 3, 2]):
                blocks[256 * y : 256 * y + 256] = bytes([b]) * 256
            entities = []
            for i in [0, 8]:
                for j in [0, 8]:
                    for u in range(8):
                        for v in range(8):
                            if u in (0, 7) or v in (0, 7):
                                for y in (4, 5, 6):
                                    blocks[256 * y + (v + j) * 16 + u + i] = 20
                    X, Z = 16 * x + i, 16 * z + j
                    golem = creature(X + 2.5, Z + 3.5, b"VillagerGolem", 100)
                    if j == 8:
                        golem = golem[:-1] + b"\x01\x00\x0dPlayerCreated\x01\x00"
                    entities.append(golem)
                    if x in (71, 72, 73):
                        continue
                    v = creature(X + 5.5, Z + 3.5, b"Villager", 20)
                    if x > 73:
                        v = (
                            v[:-1]
                            + b"\x03\x00\x03Age"
                            + struct.pack(">i", -24000)
                            + b"\x00"
                        )
                    entities.append(v)
            people[x, z] = entities
            plots.append((x, z, blocks, bytes(2048), [4] * 256))
    write_fields(world, plots, people)


def observe(a, b, sample):
    for peer in (a, b):
        peer.status_events = []
    arrive_together(a, b)
    start = time.monotonic()

    def site(p):
        return (p[0] // 8 * 8, p[2] // 8 * 8)

    residents = {site(pos): i for i, (k, pos) in a.births.items() if k == 120}
    offers = {i: site(pos) for i, (k, pos) in a.births.items() if k == 99}
    assert len(offers) == 196 and len(residents) == 112
    print("Loaded", Counter(k for k, pos in a.births.values()), flush=True)
    known = 0
    recent = {}
    with ThreadPoolExecutor(max_workers=2) as pool:
        while time.monotonic() - start < (80 if sample == "night" else 160):
            list(pool.map(lambda p: p.pump(0.5), (a, b)))
            for t, i, status in a.status_events[known:]:
                if i not in offers:
                    continue
                print(
                    "Golem status",
                    round(t - start, 2),
                    i,
                    status,
                    offers[i],
                    residents.get(offers[i]),
                    a.mobs.get(i),
                    flush=True,
                )
                recent[i] = t
            known = len(a.status_events)
            for i, t in recent.items():
                v = residents.get(offers[i])
                if time.monotonic() - t < 22 and i in a.mobs:
                    print(
                        "Positions",
                        round(time.monotonic() - start, 1),
                        i,
                        a.mobs[i][1],
                        a.mobs[v][1] if v in a.mobs else None,
                    )

    def events(peer):
        return [(i, s) for t, i, s in peer.status_events if i in offers and s == 11]

    seen = events(a)
    print("Peer status sequences", seen, events(b), flush=True)
    if sample == "night":
        assert not seen and not events(b)
        return
    shared = Counter(seen) & Counter(events(b))
    assert shared
    elapsed = time.monotonic() - start
    results = Counter()
    for i, s in shared:
        x, z = offers[i]
        appointments = [
            t - start for t, g, code in a.status_events if g == i and code == 11
        ]
        while appointments:
            t = appointments.pop(0)
            # Two successive offers can end and start on the same tick.
            batch = []
            while appointments and appointments[0] < t + 20.5:
                batch.append(appointments.pop(0))
                if batch[-1] >= t + 19.95:
                    break
            if elapsed - t < 20.5:
                continue
            group = "adult" if x < 1136 else "child" if x >= 1184 else "empty"
            print(
                group,
                i,
                "created",
                bool(z % 16),
                "seconds",
                [round(u - t, 2) for u in batch],
            )
            results[group, len(batch) + 1] += 1
    print("Complete offers by pen and number of status events", results, flush=True)
