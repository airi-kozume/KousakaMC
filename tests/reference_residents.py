"""Census of the original generated flat village near -280 260 on seed 12529."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import re
import struct
import zlib


def survey(a, b, string, imported):
    def arrive(peer):
        peer.wait(
            lambda: peer.position is not None and len(peer.columns) >= 60, seconds=25
        )
        peer.pump(1.5)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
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
