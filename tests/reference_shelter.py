"""Two observers compare seven villagers in separate level lanes."""

from concurrent.futures import ThreadPoolExecutor
import time

from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature
from reference_weather import stage_level


def stage(world, sample):
    rain = sample in ("rain", "desert")
    day = 6000 if rain or sample == "clear" else 12000 if sample == "dusk" else 18000
    stage_level(world, "rain" if rain else "clear", day)
    blocks = bytearray(4096)
    meta = bytearray(2048)
    heights = [4] * 256
    for y, b in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([b]) * 256

    def place(x, y, z, block, data=0):
        col = z * 16 + x
        i = 256 * y + col
        blocks[i] = block
        meta[i // 2] |= data << (4 * (i % 2))
        if block == 1:
            heights[col] = max(heights[col], y + 1)

    people = []
    for x in range(1, 14, 2):
        for z in range(15):
            for y in (4, 5):
                for u in (x - 1, x + 1):
                    place(u, y, z, 1)
                if z in (0, 14):
                    place(x, y, z, 1)
            if z <= 5 and sample != "open":
                place(x, 6, z, 1)
        door = 71 if sample == "iron" else 64
        place(x, 4, 6, door, 1)
        place(x, 5, 6, door, 8)
        people.append(creature(1152.5 + x, 1163.5, b"Villager", 20))
    write_fields(
        world,
        [(72, 72, blocks, meta, heights)],
        {(72, 72): people},
        biomes=bytes([2 if sample == "desert" else 1]) * 256,
    )


def observe(a, b, sample):
    arrive_together(a, b)
    ids = sorted(
        i for i, (k, p) in a.births.items()
        if k == 120 and i in b.births and 1152 <= p[0] < 1168 and 1152 <= p[2] < 1168
    )
    assert len(ids) == 7
    start = time.monotonic()

    def line(peer):
        return [round(peer.mobs[i][1][2] / 32 - 1152, 1) for i in ids]

    occupied = set()
    with ThreadPoolExecutor(max_workers=2) as pool:
        while time.monotonic() - start < (46 if sample == "dusk" else 23):
            list(pool.map(lambda p: p.pump(2), (a, b)))
            u, v = line(a), line(b)
            occupied.update(i for i, x, y in zip(ids, u, v) if x < 6 and y < 6)
            print("Day tick", a.time, u, v, "effects", len(a.effects), len(b.effects), flush=True)
    print("Both saw these villagers enter", sorted(occupied), flush=True)
    if sample == "iron":
        assert not occupied
    if sample in ("dusk", "night", "rain", "desert"):
        assert len(occupied) >= 4
