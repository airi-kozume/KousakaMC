"""Nine matched shelter rooms. Positive z is the courtyard, negative z indoors."""

from concurrent.futures import ThreadPoolExecutor
import time
from collections import defaultdict
from reference_plots import write_fields
from reference_snowman import creature
from reference_residents import arrive_together
from reference_weather import stage_level

rooms = {
    (1152 + 32 * (n % 3 - 1), 1152 + 32 * (n // 3 - 1)): label
    for n, label in enumerate(
        ["open", "wall", "wide", "corner", "shaded", "iron", "trap", "low", "zigzag"]
    )
}


grades = dict(
    zip(
        rooms,
        [
            "ridge",
            "terrace",
            "higher",
            "lower",
            "double",
            "ceiling",
            "awning",
            "fence",
            "offset",
        ],
    )
)


def stage(world, sample):
    stage_level(world, "clear", 6000 if sample == "pairs" else 15000)
    plots = {}
    mobs = defaultdict(list)

    def place(x, y, z, b, m=0):
        key = x // 16, z // 16
        if key not in plots:
            blocks = bytearray(4096)
            for j, kind in enumerate([7, 3, 3, 2]):
                blocks[j * 256 : j * 256 + 256] = bytes([kind]) * 256
            plots[key] = blocks, bytearray(2048), [4] * 256
        blocks, meta, heights = plots[key]
        i = 256 * y + 16 * (z % 16) + x % 16
        blocks[i] = b
        meta[i // 2] |= m << (4 * (i % 2))
        if b == 1:
            heights[i % 256] = max(y + 1, heights[i % 256])

    if sample == "eaves":
        from reference_eaves import stage_eaves

        stage_eaves(place, mobs)
        write_fields(world, [(x, z, *data) for (x, z), data in plots.items()], mobs)
        return

    if sample == "pairs":
        from reference_pairs import stage_pairs

        stage_pairs(place, mobs)
        write_fields(world, [(x, z, *data) for (x, z), data in plots.items()], mobs)
        return

    if sample == "steps":
        for (x, z), label in grades.items():
            floor = 5 if label == "higher" else 4
            for dz in range(-7, 15):
                for dx in range(-3, 4):
                    if abs(dx) == 3 or dz in (-7, 14) or dz == 0 and dx:
                        for y in range(4, 8):
                            place(x + dx, y, z + dz, 1)
                        continue
                    if dz < 0:
                        place(x + dx, floor + 3, z + dz, 1)
                    if (
                        label == "higher"
                        and dz <= 5
                        or label == "lower"
                        and dz >= 5
                        or label == "terrace"
                        and 4 <= dz <= 7
                    ):
                        place(x + dx, 4, z + dz, 1)
                    if dz == 5 and label not in ("higher", "lower", "terrace"):
                        place(x + dx, 4, z + dz, 85 if label == "fence" else 1)
                        if label == "double" or label == "offset" and dx != 2:
                            place(x + dx, 5, z + dz, 1)
                    if label == "ceiling" and dz == 5 or label == "awning" and dz == 6:
                        place(x + dx, 6, z + dz, 1)
            place(x, floor, z, 64, 1)
            place(x, floor + 1, z, 64, 8)
            mobs[x // 16, (z + 11) // 16].append(
                creature(
                    x + 0.5, z + 11.5, b"Villager", 20, 5 if label == "lower" else 4
                )
            )
        write_fields(world, [(cx, cz, *data) for (cx, cz), data in plots.items()], mobs)
        return

    for (x, z), label in rooms.items():
        for dx in range(-7, 8):
            for dz in range(-7, 15):
                if dz < 0:
                    place(x + dx, 7, z + dz, 1)
                barrier = (
                    dz == 5
                    and (
                        (label in ("wall", "low") and abs(dx) <= 2)
                        or (label == "wide" and abs(dx) <= 5)
                        or label == "trap"
                        or (label == "zigzag" and dx < 3)
                    )
                ) or (label == "zigzag" and dz == 8 and dx >= 0)
                if barrier or dz in (-7, 14) or abs(dx) == 7 or (dz == 0 and dx != 0):
                    for y in (4, 5):
                        if barrier and label == "low" and y == 5:
                            continue
                        place(x + dx, y, z + dz, 1)
        for y, m in [(4, 1), (5, 8)]:
            place(x, y, z, 71 if label == "iron" else 64, m)
        X, Z = x + (0.5 if label != "corner" else 5.5), z + (
            -3.5 if label == "shaded" else 11.5
        )
        mobs[int(X) // 16, int(Z) // 16].append(creature(X, Z, b"Villager", 20))
    write_fields(world, [(cx, cz, *data) for (cx, cz), data in plots.items()], mobs)


def observe(a, b, string, sample):
    if sample == "eaves":
        from reference_eaves import observe_eaves

        return observe_eaves(a, b)

    if sample == "pairs":
        from reference_pairs import observe_pairs

        return observe_pairs(a, b, string)
    plots = grades if sample == "steps" else rooms
    arrive_together(a, b)
    subjects = {
        i: min(rooms, key=lambda q: (x - q[0]) ** 2 + (z - q[1]) ** 2)
        for i, (k, (x, y, z)) in a.births.items()
        if k == 120 and i in b.births
    }
    print(subjects, flush=True)
    assert len(subjects) == 9
    seen = {p.entity: set() for p in (a, b)}
    with ThreadPoolExecutor(max_workers=2) as pool:
        start = time.monotonic()
        release = False
        while time.monotonic() - start < (35 if sample == "steps" else 130):
            if not release and time.monotonic() - start > 75:
                a.send(bytes([3]) + string("/time set 6000"))
                release = True
            list(pool.map(lambda p: p.pump(0.5), (a, b)))
            for p in (a, b):
                positions = {}
                for i, (x, z) in subjects.items():
                    u, v, w = p.mobs[i][1]
                    if (
                        not release
                        and w / 32 < z
                        and v == (160 if plots[x, z] == "higher" else 128)
                    ):
                        seen[p.entity].add(plots[x, z])
                    positions[plots[x, z]] = (
                        round(u / 32 - x, 1),
                        round(v / 32, 1),
                        round(w / 32 - z, 1),
                    )
                print(
                    p.entity,
                    round(time.monotonic() - start, 1),
                    p.time,
                    positions,
                    flush=True,
                )

    for entered in seen.values():
        print("Visited by night", sorted(entered))
        if sample == "steps":
            assert not {"double", "ceiling", "fence", "awning"} & entered
            assert {"ridge", "terrace", "higher", "lower", "offset"} <= entered
            continue
        assert not {"iron", "trap"} & entered
        assert {"wall", "open", "corner"} <= entered
