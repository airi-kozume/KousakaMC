"""Observe grass and mycelium on paired exposed and covered dirt plots."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing

from reference_plots import write_fields


def stage(world):
    plots = []
    for cx in range(64, 69):
        for cz in range(64, 69):
            blocks = bytearray(4096)
            blocks[:256] = bytes([7]) * 256
            blocks[256:768] = bytes([3]) * 512
            heights = [4] * 256
            for i in range(256):
                x, z = i % 16, i // 16
                if x in (0, 7, 8, 15) or z in (0, 15):
                    blocks[768+i] = 1
                    continue
                species = 2 if x < 8 else 110
                blocks[768+i] = species if (x+z) % 2 else 3
                if z < 5:
                    blocks[1024+i] = 1
                    heights[i] = 5
                elif z > 11:
                    blocks[1024+i] = 20
                    heights[i] = 5
            plots.append((cx, cz, blocks, bytes(2048), heights))
    write_fields(world, plots)


def trial(port, a):
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        peers = a, b
        for peer in peers:
            peer.wait(lambda: (66, 66) in peer.columns, seconds=25)
        list(pool.map(lambda peer: peer.pump(45), peers))
        results = Counter()
        for (x,y,z), (bid, _) in a.changes.items():
            if y != 3 or not (1024 <= x < 1104 and 1024 <= z < 1104):
                continue
            if bid not in (2, 3, 110):
                continue
            cover = 'stone' if z%16 < 5 else 'glass' if z%16 > 11 else 'air'
            species = 2 if x%16 < 8 else 110
            assert bid == (3 if cover == 'stone' else species), (x,y,z,bid)
            if (x//16, z//16) not in b.columns:
                continue
            b.expect({(x,y,z): (bid, 0)})
            results[species, cover, bid] += 1
        print('Shared soil changes', results, flush=True)
        for species in (2, 110):
            for cover in ('stone','glass','air'):
                assert results[species, cover, 3 if cover == 'stone' else species]
