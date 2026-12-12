"""Later passive births on controlled native grass and mixed floors."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from reference_slime_pads import light


def stage(world, mode):
    from reference_weather import stage_level
    from reference_plots import write_fields

    biome, floor, clock = mode.split("-")
    stage_level(world, "golem-duel" if clock == "night" else "dry")
    fields = []
    room_light = None
    top = 4
    cells = bytearray(4096)
    cells[:256] = bytes([7]) * 256
    cells[256:768] = bytes([3]) * 512
    for i in range(256):
        cells[768 + i] = {
            "mix": [2, 3, 110, 1][(i % 16) // 4],
            "dirt": 3,
        }.get(floor, 2)
    meta = bytearray(2048)
    if floor in ("cover", "patch"):
        for i in range(256):
            bid = (
                (0, 31, 37, 78)[(i % 16) // 4]
                if floor == "cover"
                else (0, 31, 0, 37, 0, 78, 0, 0)[i % 8]
            )
            cells[1024 + i] = bid
            if bid == 31:
                meta[512 + i // 2] |= 1 << (4 * (i % 2))
    if floor in ("tall", "snow", "flowers"):
        cells[1024:1280] = bytes([{"tall": 31, "snow": 78, "flowers": 37}[floor]]) * 256
        if floor == "tall":
            meta[512:640] = bytes([17]) * 128
    if floor.startswith("roof"):
        power = int(floor[4:])
        height = 4 + (15 - power)
        top = height + 1
        cells[height * 256 : top * 256] = bytes([89]) * 256
        lamps = bytearray(2048)
        for y in range(4, 16):
            n = 15 - abs(height - y)
            lamps[y * 128 : y * 128 + 128] = bytes([17 * n]) * 128
        sky = bytes(top * 128) + bytes([255]) * ((16 - top) * 128)
        room_light = (lamps, sky)
    for cx in range(64, 82):
        for cz in range(64, 82):
            fields.append((cx, cz, cells, meta, [top] * 256))
    write_fields(world, fields, biomes=bytes([int(biome)]) * 256, room_light=room_light)
    print("native pasture", mode, flush=True)


def observe(a, b):
    def watch(peer):
        peer.wait(lambda: peer.position and len(peer.columns) > 35, seconds=25)
        start = peer.time
        print("Probe", peer.entity, light(peer, 1128, 4, 1128), flush=True)
        peer.wait(lambda: peer.time >= start + 815, seconds=64)
        print(
            "census",
            peer.entity,
            start,
            peer.time,
            Counter(k for k, _ in peer.births.values()),
            flush=True,
        )
        return set(peer.births)

    with ThreadPoolExecutor(max_workers=2) as pool:
        left, right = pool.map(watch, (a, b))
    for eid in sorted(left & right):
        kind, (x, y, z) = a.births[eid]
        if kind not in (90, 91, 92, 93, 95, 96):
            continue
        if (x // 16, z // 16) in a.columns and (x // 16, z // 16) in b.columns:
            assert b.births[eid][0] == kind
            assert a.block((x, y - 1, z)) == b.block((x, y - 1, z))
            assert light(a, x, y, z) == light(b, x, y, z)
            print(
                "animal",
                kind,
                eid,
                (x, y, z),
                a.block((x, y - 1, z)),
                a.block((x, y, z)),
                light(a, x, y, z),
                light(b, x, y, z),
            )
