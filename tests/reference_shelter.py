"""Two observers compare seven villagers in separate level lanes."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import time

from reference_plots import write_fields
from reference_residents import arrive_together
from reference_snowman import creature
from reference_village_transport import northbound
from reference_weather import stage_level


def stage(world, sample):
    if sample == "refresh":
        sample = "carts"
    mixed = sample.endswith("-mixed")
    rain = mixed or sample in ("rain", "desert")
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
                    if sample != "carts" or u != 14:
                        place(u, y, z, 1)
                if z in (0, 14):
                    place(x, y, z, 1)
            if z <= 5 and sample != "open" and not (mixed and x == 11):
                place(x, 6, z, 1)
        door = 71 if sample == "iron" or (mixed and x == 13) else 64
        place(x, 4, 6, door, 1)
        place(x, 5, 6, door, 8)
        px, pz = 1152.5 + x, 1163.5
        if sample == "carts":
            if x <= 5:
                for z in range(7, 14):
                    place(x, 4, z, 66)
                if x == 1:
                    pz = 1158.73
                people.append(northbound(px, pz + .97))
            elif x == 13:
                px = 1166.
                people.append(northbound(px, 1164.75, boat=True))
        people.append(creature(px, pz, b"Villager", 20))
    write_fields(
        world,
        [(72, 72, blocks, meta, heights)],
        {(72, 72): people},
        biomes=bytes([2 if sample.startswith("desert") else 1]) * 256,
    )


def observe(a, b, sample):
    arrive_together(a, b)
    ids = sorted(
        i for i, (k, p) in a.births.items()
        if k == 120 and i in b.births and 1152 <= p[0] < 1168 and 1152 <= p[2] < 1168
    )
    assert len(ids) == 7
    if sample == "refresh":
        return refresh(a, b, ids)
    if sample == "carts":
        seats = {1153: 240, 1155: 393, 1157: 393}
        riders = {i: seats[x] for i in ids if (x := a.births[i][1][0]) in seats}
        assert len(riders) == 3
        for peer in (a, b):
            assert Counter(d[0] for d in peer.drops.values()) == {
                (5, 1, 0): 3, (280, 1, 0): 2,
            }
    start = time.monotonic()

    def line(peer):
        return [round(peer.mobs[i][1][2] / 32 - 1152, 1) for i in ids]

    mixed = sample.endswith("-mixed")
    if mixed:
        ids.sort(key=lambda i: a.births[i][1][0])
        lanes = {i: a.births[i][1][0] - 1152 for i in ids}
        assert list(lanes.values()) == list(range(1, 14, 2))
        exited = set()
    duration = 55 if mixed else 46 if sample == "dusk" else 23
    occupied = set()
    with ThreadPoolExecutor(max_workers=2) as pool:
        while time.monotonic() - start < duration:
            list(pool.map(lambda p: p.pump(1 if mixed else 2), (a, b)))
            u, v = line(a), line(b)
            if mixed:
                assert a.reasons[-1] == b.reasons[-1] == (1, 0)
                exited.update(lanes[i] for i, x, y in zip(ids, u, v)
                              if i in occupied and min(x, y) > 7)
            occupied.update(i for i, x, y in zip(ids, u, v) if x < 6 and y < 6)
            print("Day tick", a.time, u, v, "effects", len(a.effects), len(b.effects), flush=True)
            if sample == "carts":
                for peer in (a, b):
                    for i, z in riders.items():
                        _, pos, fields = peer.mobs[i]
                        assert fields[0][0] & 4 and pos[1:] == (134, 1152 * 32 + z), pos
                    assert not any(
                        effect == 1003 and x in seats and z == 1158
                        for effect, x, _, z, _ in peer.effects
                    )
    if sample == "carts":
        assert occupied and occupied.isdisjoint(riders)
    print("Both saw these villagers enter", sorted(occupied), flush=True)
    if mixed:
        entered = {lanes[i] for i in occupied}
        print("Entered lanes", sorted(entered), "later exited", sorted(exited))
        assert 13 not in entered and len(entered - {11}) >= 4
    if sample == "iron":
        assert not occupied
    if sample in ("dusk", "night", "rain", "desert"):
        assert len(occupied) >= 4


def refresh(a, b, ids):
    """Track the first seated resident and a neighbor on foot, one per connection."""
    lanes = {a.births[i][1][0] - 1152: i for i in ids}
    for peer, x in ((a, 1), (b, 7)):
        peer.trace_entity = lanes[x]
        assert bool(peer.mobs[lanes[x]][2][0][0] & 4) == (x == 1)

    def corrections(peer):
        events = []
        for _ in range(2):
            peer.wait(lambda: any(op == 0x22 for _, op, _ in peer.movement_samples), seconds=27)
            when, _, pos = next(row for row in peer.movement_samples if row[1] == 0x22)
            events.append((peer.time, when, pos))
            peer.movement_samples.clear()
        assert 380 <= events[1][0] - events[0][0] <= 420, events
        print("Entity", peer.trace_entity, "absolute positions", events,
              "seconds apart", round(events[1][1] - events[0][1], 3), flush=True)
        return events

    with ThreadPoolExecutor(2) as pool:
        seated, walking = pool.map(corrections, (a, b))
    assert seated[0][2] == seated[1][2] == (36912, 134, 37104)
    for rider, walker in zip(seated, walking):
        assert abs(rider[0] - walker[0]) <= 20
