"""Watch naturally spawned iron golems near simulated doors on original flat saves."""

from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import time

from reference_plots import write_fields
from reference_snowman import creature
from reference_residents import arrive_together


# Door count, villagers, first roof block's distance from the door, alternate design.
PLOTS = [
    (21, 16, 1, "oak"),
    (20, 16, 1, "oak"),
    (24, 15, 1, "oak"),
    (21, 16, 5, "oak"),
    (24, 20, 1, "oak"),
    (21, 16, 6, "oak"),
    (24, 16, 1, "symmetric"),
    (24, 16, 1, "iron"),
    (21, 16, 1, "oak"),
]


def sites(sample):
    plots = PLOTS
    if sample == "carts":
        return {
            (x, z): (21, n, 1, "carts")
            for x in (1092, 1212) for z, n in ((1105, 16), (1199, 15))
        }
    elif sample == "disabled":
        plots = [(24, 12, 1, "oak"), (21, 10, 1, "oak"), (24, 20, 1, "oak")] * 3
    elif sample == "threshold":
        plots = [(21, 15, 1, "oak"), (21, 16, 1, "oak"), (20, 20, 1, "oak")] * 3
    return {
        (1152 + (i % 3 - 1) * 76, 1152 + (i // 3 - 1) * 76): plot
        for i, plot in enumerate(plots)
    }


def stage(world, sample):
    disabled = sample != "controls"
    stage_plots(world, sites(sample), disabled)


def stage_plots(world, centers, open_yard, lit_survey=False, patrol=(), balcony=None):
    reach = 10 if open_yard else 7
    plots = {}
    mobs = defaultdict(list)
    # Prepopulate the surveyed area to prevent a second naturally generated
    # settlement contributing residents to a negative control.
    for cx in range(64, 81):
        for cz in range(64, 81):
            blocks = bytearray(4096)
            for y, block in enumerate((7, 3, 3, 2)):
                blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
            if lit_survey:
                for n in range(256):
                    x, z = 16 * cx + n % 16, 16 * cz + n // 16
                    if abs(x - 1152) > 7 or abs(z - 1152) > 7:
                        blocks[768 + n] = (89, 2, 20, 2, 44, 20)[(x + z) % 6]
            plots[cx, cz] = (blocks, bytearray(2048), [4] * 256)

    def place(x, y, z, block, data=0):
        cells, meta, heights = plots[x // 16, z // 16]
        col = z % 16 * 16 + x % 16
        idx = y * 256 + col
        cells[idx] = block
        meta[idx // 2] |= data << (4 * (idx % 2))
        if block == 1:
            heights[col] = max(y + 1, heights[col])

    for (x, z), (doors, n, distance, design) in centers.items():
        for radius in ((3,) if patrol else (15,) if open_yard else (3, 15)):
            for i in range(-radius, radius + 1):
                for sign in (-1, 1):
                    for y in (4, 5):
                        place(x + i, y, z + sign * radius, 20)
                        place(x + sign * radius, y, z + i, 20)
        for i in range(doors):
            u = -6 + i // 2
            v = 1 if i % 2 else -1
            block = 71 if design == "iron" else 64
            place(x + u, 4, z + v * reach, block, 3 if v == 1 else 1)
            place(x + u, 5, z + v * reach, block, 8)
            place(x + u, 7, z + v * (reach + distance), 1)
            if design == "symmetric":
                place(x + u, 7, z + v * (reach - distance), 1)
        if design == "carts":
            from reference_village_transport import seated_population
            seated_population(x, z, mobs, place, n)
            continue
        for i in range(n):
            px, pz = x - 2 + i % 5, z - 2 + i // 5
            mobs[px // 16, pz // 16].append(creature(px + .5, pz + .5, b"Villager", 20))
        for dx, dz, created in patrol:
            gx, gz = x + dx, z + dz
            g = creature(gx + .5, gz + .5, b"VillagerGolem", 100)
            if created:
                g = g[:-1] + b"\x01\x00\x0dPlayerCreated\x01\x00"
            mobs[gx // 16, gz // 16].append(g)
    if balcony:
        x, y, z = balcony
        for u in range(x - 2, x + 1):
            place(u, y - 1, z, 20)
    write_fields(world, [(cx, cz, *data) for (cx, cz), data in plots.items()], mobs,
                 block_light=bytes([255 if lit_survey else 0]) * 2048)


def observe(a, b, seconds, sample):
    centers = sites(sample)
    arrive_together(a, b)

    def site(p):
        x, _, z = p
        return min(centers, key=lambda u: (x - u[0]) ** 2 + (z - u[1]) ** 2)

    for peer in (a, b):
        counts = Counter(site(p) for k, p in peer.births.values() if k == 120)
        assert counts == {c: s[1] for c, s in centers.items()}, counts
    print("Shared starting populations", counts, flush=True)
    if sample == "carts":
        for peer in (a, b):
            mounted = Counter(
                site(peer.births[i][1]) for i, (k, _, fields) in peer.mobs.items()
                if k == 120 and fields[0][0] & 4
            )
            print("Riders", mounted, flush=True)
            assert mounted == counts
    start = time.monotonic()
    seen = set()
    census = Counter()
    with ThreadPoolExecutor(max_workers=2) as pool:
        while time.monotonic() - start < seconds:
            list(pool.map(lambda p: p.pump(5), (a, b)))
            for i, (kind, pos) in a.births.items():
                if kind != 99 or i in seen or i not in b.births:
                    continue
                assert b.births[i] == (kind, pos)
                for peer in (a, b):
                    assert peer.mobs[i][2][16] == (0,)
                center = site(pos)
                print(
                    "Wild golem", round(time.monotonic() - start), i, pos,
                    center, centers[center], a.mob_spawns[i], flush=True,
                )
                seen.add(i)
                census[center] += 1
    print("Shared births", census, flush=True)
