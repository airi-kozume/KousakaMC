"""Sample native scheduled lava ticks in independent lanes."""
from collections import Counter
import time


def watch(a, b):
    peers = a, b
    lanes = [(x, z) for x in range(1, 14, 2) for z in (1, 5, 9)]

    def snapshot(peer):
        singles = [peer.block((x, 4, 13)) for x in range(1, 14, 2)]
        rows = [tuple(peer.block((x, 4, z + i)) for i in range(3)) for x, z in lanes]
        return singles, rows

    for p in peers:
        p.wait(lambda: p.block((1, 4, 1)) is not None, seconds=18)
    start = time.monotonic()
    prev = None
    while time.monotonic() - start < 12:
        for p in peers:
            p.pump(.08)
        left, right = map(snapshot, peers)
        if left == right and left != prev:
            print(round(time.monotonic() - start, 2), tuple(map(Counter, left)), flush=True)
            prev = left
            if left[0].count((0, 0)) == 7 and left[1].count(((0, 0),) * 3) == 21:
                return
    assert prev and prev[0].count((0, 0)) == 7, prev


def saved(world):
    import struct
    import zlib
    with (world / "region/r.0.0.mca").open("rb") as f:
        f.seek(int.from_bytes(f.read(3), "big") * 4096)
        size, kind = struct.unpack(">IB", f.read(5))
        assert kind == 2
        raw = zlib.decompress(f.read(size - 1))
    entry = b"\x09\x00\x09TileTicks"
    count = struct.unpack_from(">i", raw, raw.index(entry) + len(entry) + 1)[0] if entry in raw else 0
    print("Stopped column tick count", count, flush=True)
