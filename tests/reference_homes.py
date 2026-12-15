"""Compare golem approaches to isolated entrances on four separate plots."""

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature

corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)]


def stage_homes(world, sample, cases):
    plots = {}
    mobs = defaultdict(list)
    for cx in range(65, 79):
        for cz in range(65, 79):
            blocks = bytearray(4096)
            for y, block in enumerate((7, 3, 3, 2)):
                blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
            plots[cx, cz] = blocks, bytearray(2048), [4] * 256

    def put(x, y, z, block, data=0):
        cells, meta, heights = plots[x // 16, z // 16]
        col = z % 16 * 16 + x % 16
        idx = y * 256 + col
        cells[idx] = block
        meta[idx // 2] |= data << (4 * (idx % 2))
        if block == 1:
            heights[col] = max(y + 1, heights[col])

    def resident(x, y, z):
        put(x, y - 1, z, 1)
        for dx, dz in [(0, 1), (0, -1), (1, 0), (-1, 0)]:
            for h in (y, y + 1):
                put(x + dx, h, z + dz, 20)
        mobs[x // 16, z // 16].append(creature(x + 0.5, z + 0.5, b"Villager", 20, y))

    # For the north/south tests keep the entire row of observers and
    # residents within 64 blocks along Z, even at the outermost offsets.
    row = {"north": 44, "south": 44, "split": 62}.get(sample, 56)
    for (sx, sz), case in zip(corners, cases):
        x, z = 1152 + sx * 62, 1152 + sz * row
        rise = case if sample in ("above", "below") else 0
        dx = case if sample in ("east", "west") else 6
        if sample == "sill":
            rise = -5 if case == "raised" else case
        if sample == "halves":
            rise = {"above": 3, "below": -5}.get(case, 0)
        dz = case if sample in ("north", "south") else 0
        y = 4 + max(rise, 0)
        offsets = (-case // 2, case // 2) if sample == "split" else (0,)
        for offset in offsets:
            az = z + offset
            resident(x - dx, y - rise, az - dz)
            put(x, y - 1, az, 1)
            for h, m in [(y, 1), (y + 1, 8)]:
                put(x, h, az, 71 if case == "iron" else 64, m)
            put(x, y + (int(case == "raised") if sample == "sill" else 3), az - 1, 1)
            if sample == "halves":
                put(x, y + (3 if case == "equal" else 0), az + 1, 1)
            if case in ("balanced", "unequal"):
                put(x, y + 3, az + 1, 1)
            if case == "unequal":
                put(x, y + 3, az - 5, 1)
        for dz in (-9, -3, 3, 9):
            gx, gz = x - sx * 44, z + dz
            mobs[gx // 16, gz // 16].append(
                creature(gx + 0.5, gz + 0.5, b"VillagerGolem", 100)
            )
    write_fields(world, [(x, z, *data) for (x, z), data in plots.items()], mobs)


def observe_homes(a, b, sample, cases):
    arrive_together(a, b)
    sites = {(sx, sz): case for (sx, sz), case in zip(corners, cases)}
    subjects = {
        i: (1 if x > 1152 else -1, 1 if z > 1152 else -1)
        for i, (kind, (x, _, z)) in a.births.items()
        if kind == 99 and i in b.births
    }
    assert len(subjects) == 16, subjects
    with ThreadPoolExecutor(max_workers=2) as pool:
        for second in range(0, 31, 5):
            if second:
                list(pool.map(lambda p: p.pump(5), (a, b)))
            for peer in (a, b):
                distances = defaultdict(list)
                for i, (sx, sz) in subjects.items():
                    x, y, z = peer.mobs[i][1]
                    along = round(62 - sx * (x / 32 - 1152.5), 1)
                    side = round(z / 32 - 1152.5 - sz * 62, 1)
                    distances[sites[sx, sz]].append(
                        (along, side) if sample == "split" else along
                    )
                print(sample, peer.entity, second, dict(distances), flush=True)
