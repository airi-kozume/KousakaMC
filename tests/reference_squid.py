"""Observe aquatic spawning in native water tanks or in fresh ocean biomes."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import gzip
import struct
import time

from reference_plots import write_fields
from reference_weather import stage_level


def stage(world, mode, biomes=bytes([1]) * 256):
    stage_level(world, "dry")
    # Keep world time out of phase with the first 400 server ticks.
    level = world / "level.dat"
    raw = gzip.decompress(level.read_bytes())
    clock = b"\x04\x00\x04Time"
    raw = raw.replace(clock + struct.pack(">q", 6000), clock + struct.pack(">q", 6300))
    level.write_bytes(gzip.compress(raw))
    lo, hi = map(int, mode.split("-")[:2])
    assert lo // 16 == hi // 16 and 32 <= lo <= hi <= 79
    plots, upper = [], {}
    for cx in range(64, 77):
        for cz in range(64, 77):
            floor = bytearray(4096)
            floor[:256] = bytes([7])*256
            plots.append((cx, cz, floor, bytes(2048), [hi+1]*256))
            cells = bytearray(4096)
            for y in range(lo, hi+1):
                i = 256*(y%16)
                cells[i:i+256] = bytes([8 if mode.endswith("flow") else 9])*256
            if lo%16 and not mode.endswith("open"):
                i = 256*((lo-1)%16)
                cells[i:i+256] = bytes([1])*256
            upper[cx, cz] = (lo//16, cells)
    write_fields(world, plots, upper=upper, biomes=biomes)


def census(a, b, periods):
    def sample(peer):
        peer.wait(lambda: peer.position is not None and len(peer.columns) >= 35, seconds=20)
        start = peer.time
        first = None
        deadline = time.monotonic() + 40*periods + 10
        while peer.time < start + 400*periods + 60:
            assert time.monotonic() < deadline, (peer.entity, start, peer.time)
            peer.pump(.5)
            if first is None and any(k == 94 for k, _ in peer.births.values()):
                first = peer.time
        ids = {i for i, (k, _) in peer.births.items() if k == 94}
        print("population", peer.entity, Counter(k for k, _ in peer.births.values()),
              "start", start, "first squid", first, "destroyed", sorted(ids & peer.destroyed.keys()))
        return ids

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.map(sample, (a,b))
    shared = first & second
    print("shared squid", len(shared))
    for i in sorted(shared):
        x,y,z = a.births[i][1]
        print("squid", i, a.births[i][1], b.births[i][1],
              a.block((x,y-1,z)), a.block((x,y,z)), a.block((x,y+1,z)))
