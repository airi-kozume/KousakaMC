"""Census of the original generated flat village near -280 260 on seed 12529."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import re
import struct
import zlib


def arrive_together(a, b):
    def arrive(peer):
        peer.wait(
            lambda: peer.position is not None and len(peer.columns) >= 60, seconds=25
        )
        peer.pump(1.5)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))


def survey(a, b, string, imported):
    arrive_together(a, b)
    residents = {
        i: meta for i, (kind, _, meta) in a.mobs.items() if kind == 120 and i in b.mobs
    }
    for i, meta in residents.items():
        assert b.mobs[i][2][16] == meta[16]
        assert b.mobs[i][2][12] == meta[12] == (0,)
    print(
        "Shared resident professions",
        {i: m[16][0] for i, m in residents.items()},
        flush=True,
    )
    a.send(bytes([3]) + string("/gamemode QA 0"))
    a.wait(lambda: (3, 0) in a.reasons)
    if imported:
        assert len(residents) == 3 and all(m[16] == (0,) for m in residents.values())
    x, z = (66.5, 32.5) if imported else (-279.5, 286.5)
    target = next(
        i
        for i in residents
        if abs(a.mobs[i][1][0] / 32 - x) < 3 and abs(a.mobs[i][1][2] / 32 - z) < 3
    )
    for p in (a, b):
        p.status_events = []
    a.packet_trace = []
    a.send(bytes([7]) + struct.pack(">iiB", a.entity, target, 0))
    a.pump(0.5)
    assert a.window is None and 0x64 not in a.packet_trace
    assert not any(i == target for _, i, _ in a.status_events)
    a.send(bytes([7]) + struct.pack(">iiB", a.entity, target, 1))
    for peer in (a, b):
        peer.wait(lambda: any(i == target and s == 2 for _, i, s in peer.status_events))
    print("Survival use opened no window, then both saw hurt", target, flush=True)


def saved(world):
    # The reference writes Profession as an int in each saved villager record.
    roles = Counter()
    for path in (world / "region").glob("*.mca"):
        region = path.read_bytes()
        for i in range(0, 4096, 4):
            off = int.from_bytes(region[i : i + 3], "big") * 4096
            if not off:
                continue
            size = int.from_bytes(region[off : off + 4], "big")
            chunk = zlib.decompress(region[off + 5 : off + 4 + size])
            for match in re.finditer(rb"\x03\x00\x0aProfession(.{4})", chunk, re.S):
                roles[struct.unpack(">i", match[1])[0]] += 1
    print("Saved professions", roles, flush=True)
    assert set(roles) == set(range(5))


def smithy(a, b, string, imported):
    arrive_together(a, b)
    if imported:
        chest = (65, 66, 45)
        furnace = (65, 67, 48)
        lava = [(67, 66, 49), (68, 66, 49)]
        bars = [(67, 67, 50), (68, 67, 50)]
    else:
        chest = (69, 5, 44)
        furnace = (67, 6, 45)
        lava = [(69, 5, 46), (69, 5, 47)]
        bars = [(68, 6, 48), (69, 6, 48)]
    shared = [
        i
        for i, (k, _, meta) in a.mobs.items()
        if k == 120 and meta[16] == (3,) and i in b.mobs and b.mobs[i][2][16] == (3,)
    ]
    assert shared
    print("Shared smiths", shared, flush=True)
    for peer in [a, b]:
        assert all(peer.block(p) == (11, 0) for p in lava)
        assert all(peer.block(p)[0] == 101 for p in bars)
    a.send(bytes([3]) + string("/gamemode QA 0"))
    a.wait(lambda: (3, 0) in a.reasons)
    x, y, z = furnace
    for pos in (chest, furnace, (x, y + 1, z)):
        seen = []
        for peer in (a, b):
            peer.window = None
            peer.use(pos, 1, -1)
            peer.wait(
                lambda: peer.window
                and (peer.window[0], peer.window[3] - 1) in peer.slots
            )
            w, k, _, size = peer.window
            assert (k, size) == ((0, 27) if pos == chest else (2, 3))
            seen.append({i: peer.slots[w, i] for i in range(size) if peer.slots[w, i]})
        assert seen[0] == seen[1], seen
        print("Both opened", pos, seen[0], flush=True)
        if pos == chest:
            slot = min(seen[0])
            picked = seen[0][slot]
            a.click(a.window[0], slot, 1, picked, shift=True)
            b.wait(lambda: b.slots[b.window[0], slot] is None)
            print("Both saw transfer", picked, flush=True)
        else:
            assert seen[0] == ({2: (265, 1, 0)} if imported and pos == furnace else {})
        for peer in (a, b):
            peer.send(bytes([101, peer.window[0]]))


def library(a, b, string, imported):
    arrive_together(a, b)
    professions = Counter(
        meta[16][0]
        for i, (kind, _, meta) in a.mobs.items()
        if kind == 120 and i in b.mobs and meta[16] == b.mobs[i][2][16]
    )
    print("Shared professions", professions, flush=True)
    assert set(professions) == set(range(5))
    if imported:
        shelves = [(x, 95, 157) for x in range(106, 113)]
        bench = (112, 93, 160)
        table = (107, 94, 159)
        rungs = [(96, y, 166) for y in range(93, 102)]
        pen, counter = (96, 93, 159), (89, 93, 157)
    else:
        shelves = [(78, 7, z) for z in range(43, 50)]
        bench = (81, 5, 49)
        table = (79, 6, 46)
        rungs = [(66, y, 73) for y in range(5, 14)]
        pen, counter = (70, 5, 53), (66, 5, 57)
    a.send(bytes([3]) + string("/gamemode QA 0"))
    a.wait(lambda: (3, 0) in a.reasons)
    for peer in (a, b):
        assert all(peer.block(p)[0] == 47 for p in shelves)
        assert all(peer.block(p)[0] == 65 for p in rungs)
        assert peer.block(table)[0] == 72
        assert peer.block(pen)[0] == 85
        assert peer.block(counter)[0] == 43
        peer.use(bench, 1, -1)
        peer.wait(lambda: peer.window)
        assert peer.window[1] == 1 and peer.window[3] == 9
        peer.send(bytes([101, peer.window[0]]))
    print("Both saw fixtures and opened a crafting grid", flush=True)
    pos = shelves[2]
    a.dig(pos)
    a.pump(2.8)
    a.send(bytes([14]) + struct.pack(">BiBiB", 2, *pos, 1))
    def books(peer):
        return {i for i, (stack, _, _) in peer.drops.items() if stack == (340, 1, 0)}
    for peer in (a, b):
        peer.wait(lambda: peer.block(pos) == (0, 0) and len(books(peer)) == 3)
    assert books(a) == books(b)
    print("Shared three individual book pickups", books(a), flush=True)
