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


def stage(world):
    stage_level(world, "clear", 15000)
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


def observe(a, b, string):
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
        while time.monotonic() - start < 130:
            if not release and time.monotonic() - start > 75:
                a.send(bytes([3]) + string("/time set 6000"))
                release = True
            list(pool.map(lambda p: p.pump(0.5), (a, b)))
            for p in (a, b):
                positions = {}
                for i, (x, z) in subjects.items():
                    u, v, w = p.mobs[i][1]
                    if not release and w / 32 < z and v == 128:
                        seen[p.entity].add(rooms[x, z])
                    positions[rooms[x, z]] = (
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
        assert not {"iron", "trap"} & entered
        assert {"wall", "open", "corner"} <= entered
