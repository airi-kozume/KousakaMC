"""Observe the original server's creature population from two protocol peers."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import time


def census(a, b):
    def sample(peer):
        peer.wait(lambda: peer.position is not None, seconds=20)
        peer.wait(lambda: len(peer.columns) >= 45, seconds=20)
        start = time.monotonic()
        cats = {}
        while time.monotonic() - start < 20:
            peer.pump(.5)
            for eid, (kind, pos) in peer.births.items():
                if kind != 98 or eid in cats:
                    continue
                x, y, z = pos
                meta = peer.mobs[eid][2]
                assert meta[17] == "" and meta[18] == (0,), (eid, meta)
                cats[eid] = meta[12][0] < 0
                print("cat", peer.entity, eid, pos, peer.block((x, y-1, z)),
                      "age", meta[12][0], "seconds", round(time.monotonic() - start, 2))
        print("sample", peer.entity, Counter(c[0] for c in peer.births.values()),
              "destroyed cats", sorted(cats.keys() & peer.destroyed.keys()))
        return cats

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.map(sample, (a, b))
    shared = first.keys() & second.keys()
    assert all(first[eid] == second[eid] for eid in shared)
    print("shared", len(shared), "including kittens", sum(first[eid] for eid in shared))
