"""Reset the original day/night cycle over an occupied disposable village."""

import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

from reference_guardians import stage_plots
from reference_residents import arrive_together


def stage(world, sample, view):
    doors, residents = sample
    dx, dy, dz = {"center": (0,0,0), "roof": (0,10,0), "east": (30,0,0),
                  "corner": (26,0,26), "far": (38,0,0),
                  "south": (0,0,31), "loft": (0,10,31),
                  "rim": (0,0,32), "outer": (0,0,33), "beyond": (0,0,34)}[view]
    pos = (1152 + dx, 4 + dy, 1152 + dz)
    print("Siege observers", view, pos, flush=True)
    stage_plots(
        world, {(1152, 1152): (doors, residents, 1, "oak")}, False, lit_survey=True,
        balcony=pos if dy else None,
    )
    return pos


def observe(a, b, sample, string, attempts):
    for peer in (a, b):
        peer.wave_times = {}
    arrive_together(a, b)
    for peer in (a, b):
        counts = Counter(k for k, _ in peer.births.values())
        print("Starting population", peer.entity, peer.difficulty, counts, flush=True)
        assert counts[120] == sample[1] and not counts[54]

    def survey(peer):
        zombies = {}
        for eid, (kind, (x, y, z)) in peer.births.items():
            if kind != 54:
                continue
            mask, data = peer.columns[x // 16, z // 16]
            offset = 256 * y + 16 * (z % 16) + x % 16
            light = (
                data[mask.bit_count() * 6144 + offset // 2] >> (4 * (offset % 2))
            ) & 15
            floor = peer.block((x, y - 1, z))
            feet = peer.block((x, y, z))
            zombies[eid] = peer.mob_spawns[eid][1]
            print(
                "Zombie",
                peer.entity,
                eid,
                zombies[eid],
                "support",
                floor,
                "feet",
                feet,
                "light",
                light,
                "removed",
                eid in peer.destroyed,
                flush=True,
            )
        stamps = sorted(peer.wave_times.values())
        print(
            "Intervals",
            peer.entity,
            [round(y - x, 3) for x, y in zip(stamps, stamps[1:])],
            flush=True,
        )
        return zombies

    with ThreadPoolExecutor(max_workers=2) as pool:

        def poll(seconds):
            list(pool.map(lambda p: p.pump(seconds), (a, b)))

        poll(5)
        for n in range(attempts):
            a.send(bytes([3]) + string("/time set 6000"))
            poll(0.6)
            a.send(bytes([3]) + string("/time set 17996"))
            poll(1.8)
            print("Trial", n + 1, a.time, b.time, flush=True)
            if a.wave_times or b.wave_times:
                poll(6)
                assert survey(a) == survey(b)
                return
        print("No visible wave in", attempts, "trials", flush=True)
