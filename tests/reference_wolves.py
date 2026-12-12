"""Pair wild packs with the terrain sent to two independent explorers."""
from concurrent.futures import ThreadPoolExecutor
from collections import Counter


def census(a, b):
    def sample(peer):
        peer.wait(lambda: peer.position is not None and len(peer.columns) >= 70, seconds=25)
        peer.pump(3)
        print("population", peer.entity, Counter(k for k,_ in peer.births.values()))
        return {i for i, (kind, _) in peer.births.items() if kind == 95}

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.map(sample, (a, b))
    shared = first & second
    print("shared wolves", len(shared))
    for eid in sorted(shared):
        positions = []
        for peer in (a,b):
            pos = peer.births[eid][1]
            positions.append(pos)
            meta = peer.mobs[eid][2]
            assert meta[12] == (0,) and meta[17] == "" and meta[18] == (8,), (eid,meta)
        x, y, z = positions[0]
        if (x//16, z//16) not in a.columns or (x//16, z//16) not in b.columns:
            continue
        index = -256 + x%16 + 16*(z%16)
        biome = a.columns[x//16,z//16][1][index]
        assert b.columns[x//16,z//16][1][index] == biome
        print("wolf", eid, positions, "biome", biome,
              "ground", a.block((x,y-1,z)), "feet", a.block((x,y,z)))
