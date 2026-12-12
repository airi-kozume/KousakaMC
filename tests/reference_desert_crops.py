"""Test 1.2.5 cactus and sugar cane placement, drops, growth and player contact."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import struct
import time


def trial(port, player, string, mode):
    with closing(type(player)(port, "Watcher")) as observer:
        peers = player, observer
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        x, z = player.position
        player.move(x + 0.5, 4, z + 0.5)
        player.pump(0.5)
        print("Spawn", x, z, observer.position, flush=True)

        def set_ground(xx, zz, bid):
            player.dig((xx, 3, zz))
            observer.expect({(xx, 3, zz): (0, 0)})
            player.select(bid)
            player.use((xx, 2, zz), 1, bid)
            observer.expect({(xx, 3, zz): (bid, 0)})

        def place(p, item):
            player.select(item)
            player.use((p[0], p[1] - 1, p[2]), 1, item)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        if mode == "growth":
            return growth(peers, both)
        if mode in ("contact", "armor"):
            set_ground(x + 1, z, 12)
            place((x + 1, 4, z), 81)
            observer.expect({(x + 1, 4, z): (81, 0)})
            player.send(b"\x03" + string("/gamemode QA 0"))
            player.wait(lambda: player.mode == 0)
            observer.status_events = []
            both(3.5)
            print("Starting", player.health, [player.slots.get((0, i)) for i in range(5, 9)], flush=True)
            for dx, y in [(0.70, 4), (0.75, 4), (0.5, 4), (1.5, 5.0), (1.5, 4.9375)]:
                start = time.monotonic()
                player.move(x + dx, y, z + 0.5)
                both(2.3)
                if dx == 0.70:
                    assert player.health[0] == 20
                elif dx == 0.75:
                    assert player.health[0] < 20
                    assert (
                        sum(
                            1
                            for t, e, v in observer.status_events
                            if t >= start and e == player.entity and v == 2
                        )
                        >= 3
                    )
                    if mode == "armor":
                        assert all(player.slots[(0, i)][2] > 0 for i in range(5, 9))
                print(
                    "At",
                    dx,
                    y,
                    "health",
                    [(round(t - start, 2), v) for t, v in player.health_events if t >= start],
                    "status",
                    [(round(t - start, 2), v) for t, e, v in observer.status_events if t >= start],
                    "armor",
                    [player.slots.get((0, i)) for i in range(5, 9)],
                    "correction",
                    player.corrections[-1],
                    flush=True,
                )
            return
        observer.move(x - 0.5, 4, z - 2.5)
        observer.pump(0.25)
        set_ground(x + 2, z, 12)
        set_ground(x + 1, z + 1, 3)
        player.dig((x + 1, 3, z))
        observer.expect({(x + 1, 3, z): (0, 0)})
        player.select(326)
        player.send(b"\x0d" + struct.pack(">ddddffB", x + 0.5, 4.0, 5.62, z + 0.5, -90.0, 65.0, 1))
        player.use((-1, 255, -1), 255, 326)
        observer.wait(lambda: observer.block((x + 1, 3, z))[0] in (8, 9))
        plots = [(x + 2, 4, z), (x + 1, 4, z + 1), (x + 1, 4, z - 1), (x, 4, z + 2)]
        for p in plots:
            place(p, 338)
        both(0.6)
        for peer in peers:
            assert [peer.block(p)[0] for p in plots] == [83, 83, 83, 0]
        print("Reeds on sand, dirt, grass, dry", [observer.block(p) for p in plots], flush=True)
        for yy in (5, 6, 7):
            place((x + 2, yy, z), 338)
        set_ground(x - 2, z, 12)
        set_ground(x - 2, z + 2, 12)
        place((x - 3, 4, z + 2), 1)
        place((x - 2, 4, z + 2), 81)
        place((x - 1, 4, z + 1), 81)
        for yy in (4, 5, 6, 7):
            place((x - 2, yy, z), 81)
        both(0.6)
        for peer in peers:
            assert peer.block((x - 2, 4, z + 2))[0] == peer.block((x - 1, 4, z + 1))[0] == 0
            for y in range(4, 8):
                assert peer.block((x - 2, y, z))[0] == 81 and peer.block((x + 2, y, z))[0] == 83
        print(
            "Cactus blocked, grass",
            observer.block((x - 2, 4, z + 2)),
            observer.block((x - 1, 4, z + 1)),
            flush=True,
        )
        print(
            "Columns",
            [[observer.block((xx, y, z)) for y in range(4, 8)] for xx in (x - 2, x + 2)],
            flush=True,
        )
        set_ground(x - 2, z - 2, 12)
        place((x - 2, 4, z - 2), 81)
        observer.expect({(x - 2, 4, z - 2): (81, 0)})
        player.select(1, count=64)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        start = time.monotonic()
        player.dig((x - 2, 4, z - 2))
        player.send(b"\x0e" + struct.pack(">BiBiB", 2, x - 2, 4, z - 2, 1))
        observer.expect({(x - 2, 4, z - 2): (0, 0)})
        print("Cactus hand harvest", time.monotonic() - start, flush=True)
        player.use((x - 3, 3, z), 1, 1)
        both(0.6)
        print(
            "Solid neighbor",
            [observer.block((x - 2, y, z)) for y in range(4, 8)],
            [v[0] for v in observer.drops.values()],
            flush=True,
        )
        player.use((x + 1, 2, z), 1, 1)
        both(0.6)
        print(
            "After water replaced",
            observer.block((x + 1, 3, z)),
            [observer.block(p) for p in plots],
            flush=True,
        )
        player.use((x + 1, 3, z + 2), 1, 1)
        both(0.4)
        print("Neighbor on dry cane", observer.block((x + 1, 4, z + 1)), flush=True)
        player.dig((x + 2, 4, z))
        both(0.6)
        for peer in peers:
            assert all(peer.block((xx, y, z))[0] == 0 for xx in (x - 2, x + 2) for y in range(4, 8))
            assert sum(v[0] == (81, 1, 0) for v in peer.drops.values()) == 5
            assert sum(v[0] == (338, 1, 0) for v in peer.drops.values()) >= 5
        print(
            "Cane removed",
            [observer.block((x + 2, y, z)) for y in range(4, 8)],
            [v[0] for v in observer.drops.values()],
            flush=True,
        )


def field():
    for x in (1, 3, 5, 10, 12, 14):
        for z in (1, 3, 5, 7, 9, 11, 13):
            yield x, z, 81 if x < 8 else 83, (z + 1) // 2


def stage(world):
    """One native 1.2.5 chunk with ripe and immature stalks, dry cane and stone caps."""
    import zlib

    def tag(kind, key, value):
        return struct.pack(">BH", kind, len(key)) + key.encode() + value

    def array(name, data):
        return tag(7, name, struct.pack(">i", len(data)) + data)

    blocks = bytearray(4096)
    meta = bytearray(2048)
    heights = [4] * 256
    for y, bid in enumerate([7, 3, 3, 2]):
        blocks[y * 256 : (y + 1) * 256] = bytes([bid]) * 256
    for x, z, bid, case in field():
        n = min(case, 3) if case <= 3 else 1
        i = x + 16 * z
        blocks[3 * 256 + i] = 12
        if bid == 83 and case != 6:
            blocks[3 * 256 + i + 1] = 9
        for y in range(4, 4 + n):
            blocks[y * 256 + i] = bid
        top = (3 + n) * 256 + i
        meta[top // 2] |= (15 if case != 4 else 14) << (4 * (top % 2))
        if case == 5:
            blocks[top + 256] = 1
            heights[i] = 4 + n + 1
        if case == 7:
            blocks[top - 1] = 1
            heights[i - 1] = 5
    section = (
        tag(1, "Y", bytes(1))
        + array("Blocks", blocks)
        + array("Data", meta)
        + array("BlockLight", bytes(2048))
        + array("SkyLight", bytes(512) + bytes([255]) * 1536)
        + bytes(1)
    )
    level = (
        tag(3, "xPos", struct.pack(">i", 64))
        + tag(3, "zPos", struct.pack(">i", 64))
        + tag(1, "TerrainPopulated", bytes([1]))
        + tag(4, "LastUpdate", bytes(8))
        + array("Biomes", bytes([1]) * 256)
        + tag(11, "HeightMap", struct.pack(">i", 256) + struct.pack(">256i", *heights))
        + tag(9, "Sections", struct.pack(">Bi", 10, 1) + section)
        + tag(9, "TileEntities", struct.pack(">Bi", 10, 0))
        + tag(9, "Entities", struct.pack(">Bi", 10, 0))
        + bytes(1)
    )
    payload = bytes([2]) + zlib.compress(tag(10, "", tag(10, "Level", level) + bytes(1)))
    region = bytearray(8192)
    assert len(payload) < 4092
    region[:4] = struct.pack(">I", 513)
    region.extend((struct.pack(">i", len(payload)) + payload).ljust(4096, b"\0"))
    (world / "region").mkdir(parents=True)
    (world / "region/r.2.2.mca").write_bytes(region)


def growth(peers, both):
    for peer in peers:
        peer.wait(lambda: (64, 64) in peer.columns)
        peer.watched_blocks.update((1024 + x, y, 1024 + z) for x, z, _, _ in field() for y in range(4, 8))
    start = time.monotonic()
    for _ in range(4):
        both(20)
        print("At", round(time.monotonic() - start), flush=True)
        for bid in (81, 83):
            for case in range(1, 8):
                print(
                    bid,
                    case,
                    [
                        [peers[0].block((1024 + x, y, 1024 + z)) for y in range(4, 8)]
                        for x, z, b, c in field()
                        if c == case and b == bid
                    ],
                    flush=True,
                )
    for peer in peers:
        print("Events", [(round(t - start, 2), p, v) for t, p, v in peer.block_events], flush=True)


def read_stalks(world):
    """Decode the two arrays in our single populated chunk after the Java server stops."""
    import zlib

    region = (world / "region/r.2.2.mca").read_bytes()
    i = int.from_bytes(region[:3], "big") * 4096
    size = int.from_bytes(region[i : i + 4], "big")
    assert region[i + 4] == 2
    chunk = zlib.decompress(region[i + 5 : i + 4 + size])

    def section_array(key, size):
        header = struct.pack(">BH", 7, len(key)) + key.encode() + struct.pack(">i", size)
        return chunk[chunk.index(header) + len(header) :][:size]

    data = section_array("Data", 2048)
    blocks = section_array("Blocks", 4096)
    for x, z, bid, case in field():
        saved = []
        for y in range(4, 8):
            index = y * 256 + z * 16 + x
            if blocks[index] == bid:
                saved.append((data[index // 2] >> (4 * (index % 2))) & 15)
        if case == 3:
            assert saved == [0, 0, 15]
        if case == 5:
            assert saved == [15]
        if len(saved) >= 2 and case in (1, 4):
            assert saved[0] == 0
        print("Saved", bid, case, x, z, saved)
