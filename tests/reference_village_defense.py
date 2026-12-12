"""Check attribution of a villager's injury on a disposable 1.2.5 plot."""
from concurrent.futures import ThreadPoolExecutor
import struct
import time

from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature


def stage(world, sample):
    blocks = bytearray(4096)
    meta = bytearray(2048)
    heights = [4] * 256
    for y, b in enumerate((7, 3, 3, 2)):
        blocks[y*256:(y+1)*256] = bytes([b]) * 256

    def place(x, y, z, b, m=0):
        col = z * 16 + x
        i = 256 * y + col
        blocks[i] = b
        meta[i // 2] |= m << (4 * (i % 2))
        if b == 1:
            heights[col] = max(heights[col], y + 1)

    for x in range(4, 11):
        for z in range(2, 13):
            if x in (4, 10) or z in (2, 12):
                for y in (4, 5):
                    if x == 5 and z == 2 and sample != "empty":
                        place(x, y, z, 71 if sample == "iron" else 64, 1 if y == 4 else 8)
                    else:
                        place(x, y, z, 1)
    place(5, 6, 1, 1)
    for x, z in [(6, 4), (8, 4), (7, 3), (7, 5)]:
        place(x, 4, z, 85)
    people = [creature(1159.5, 1156.5, b"Villager", 1 if sample == "lethal" else 20)]
    if sample != "built":
        people.append(creature(1159.5, 1161.5, b"VillagerGolem", 100))
    write_fields(world, [(72, 72, blocks, meta, heights)], {(72, 72): people})


def observe(a, b, sample, string):
    arrive_together(a, b)
    if sample == "built":
        a.select(42, count=16)
        for y, face, x, level in [(3,1,1159,4), (4,1,1159,5), (5,4,1158,5), (5,5,1160,5)]:
            a.use((1159, y, 1161), face, 42)
            a.expect({(x, level, 1161): (42, 0)})
        a.select(86)
        a.use((1159, 5, 1161), 1, 86)
        a.send(bytes([16]) + struct.pack(">h", 1))
    b.move(1158.5, 4, 1160.5)
    for p in (a, b):
        p.wait(lambda: any(k == 99 for k, _ in p.births.values()))
    if sample == "snow":
        a.select(332)
    if sample != "creative":
        for name, p in [("QA", a), ("Watcher", b)]:
            a.send(bytes([3]) + string("/gamemode " + name + " 0"))
            p.wait(lambda: (3, 0) in p.reasons)
    v = next(i for i, (k, pos) in a.births.items() if k == 120 and pos[0] == 1159)
    g = next(i for i, (k, pos) in a.births.items() if k == 99)
    for p in (a, b):
        p.status_events = []
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p: p.pump(8), (a, b)))
        print(sample, "before", a.entity, b.entity, v, g, a.mobs[v], a.mobs[g], flush=True)
        for p in (a, b):
            assert p.mobs[g][2][16][0] == int(sample == "built")
            assert not any(i == g and s == 4 for _, i, s in p.status_events)
            p.status_events = []
            p.health_events = []
        start = time.monotonic()
        if sample == "snow":
            a.send(bytes([12]) + struct.pack(">ffB", 180., 0., 1))
            a.use((-1, 255, -1), 255, 332)
        else:
            a.send(bytes([7]) + struct.pack(">iiB", a.entity, v, 1))
        list(pool.map(lambda p: p.pump(10), (a, b)))
        for p in (a, b):
            events = [(i, s) for t, i, s in p.status_events]
            print(sample, p.entity, [(round(t-start, 2), i, s) for t, i, s in p.status_events],
                  p.health_events, p.mobs.get(g), flush=True)
            assert (v, 2) in events and (b.entity, 2) not in events
            assert ((v, 3) in events) == (sample == "lethal")
            defend = sample in ("wild", "lethal", "snow")
            assert ((g, 4) in events) == defend
            assert ((a.entity, 2) in events) == defend
