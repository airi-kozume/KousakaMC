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


def cells(mode):
    if mode == "pursuit":
        return [(0,0,0), (-2,-5,0)]
    # dx, dz, height relative to the primary wolf
    return [(0,0,0), (3,0,0), (6,0,0), (6,3,0), (8,8,0), (12,0,0),
            (15,4,0), (16,8,0), (17,12,0), (18,16,0), (18,0,0),
            (0,16,0), (4,17,0), (8,18,0), (-16,0,0), (-17,4,0),
            (-18,8,0), (0,-16,0), (4,-17,0), (8,-18,0),
            (10,3,3), (10,6,4), (10,9,5), (10,12,6), (10,15,7)]


def stage(world, mode):
    from collections import defaultdict
    from reference_plots import write_fields
    from reference_snowman import creature

    plots = {}
    entities = defaultdict(list)
    for cx in range(64,67):
        for cz in range(64,67):
            b = bytearray(4096)
            for y, bid in enumerate((7,3,3,2)):
                b[256*y:256*(y+1)] = bytes([bid])*256
            plots[cx,cz] = b
    for dx,dz,dy in cells(mode):
        x,y,z = 1051 + dx, 4 + dy, 1051 + dz
        victim = dx == dz == 0
        hp = 1 if victim and mode == "lethal" else 8
        wolf = creature(x+.5, z+.5, b"Wolf", hp, y)
        if (dx,dz) == (6,0):
            wolf = wolf[:-1] + b"\x08\x00\x05Owner\x00\x05Other\x01\x00\x07Sitting\x01\x00"
        elif (dx,dz) == (6,3) or (victim and mode == "owned"):
            wolf = wolf[:-1] + b"\x08\x00\x05Owner\x00\x02QA\x01\x00\x07Sitting\x01\x00"
        entities[x//16,z//16].append(wolf)
        plots[x//16,z//16][256*(y-1)+16*(z%16)+x%16] = 1
        if mode == "pursuit" and not victim:
            continue
        for i in range(x-1,x+2):
            for j in range(z-1,z+2):
                if i == x and j == z:
                    continue
                for h in (y,y+1):
                    if victim and i == x-1 and j == z and h == 5:
                        continue
                    plots[i//16,j//16][256*h + 16*(j%16) + i%16] = 1
    write_fields(world, [(x,z,b,bytes(2048),[4]*256) for (x,z),b in plots.items()],entities)


def response(a, b, string, mode):
    import struct
    for peer in (a,b):
        peer.wait(lambda: sum(k==95 for k,_ in peer.births.values()) >= len(cells(mode)), seconds=15)
        peer.status_events = []
    primary = next(e for e,v in a.births.items() if v == (95,(1051,4,1051)))
    a.send(bytes([3]) + string("/gamemode QA 0"))
    a.wait(lambda: (3,0) in a.reasons)
    if mode == "pursuit":
        a.send(bytes([3]) + string("/gamemode Watcher 0"))
        b.wait(lambda: (3,0) in b.reasons)
        b.move(1048.5,4,1048.5)
    a.move(1049.5,4,1051.5)
    a.pump(.2)
    a.send(bytes([7]) + struct.pack(">iiB",a.entity,primary,1))
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p:p.pump(7 if mode == "pursuit" else 1.3),(a,b)))
    for peer in (a,b):
        anger = {(x-1051,z-1051,y-4):peer.mobs[e][2][16][0]
                 for e,(k,(x,y,z)) in peer.births.items()
                 if k==95 and peer.mobs[e][2][16][0]&2}
        print("pack",mode,peer.entity,"anger",anger,"hits",peer.status_events)
        hits = [s for _,i,s in peer.status_events if i == primary]
        assert hits == ([2,3] if mode=="lethal" else [2]), hits
        if mode == "pursuit":
            assert any(i==a.entity and s==2 for _,i,s in peer.status_events)
            assert a.health[0] <= 18 and b.health[0] == 20
        elif mode == "wild":
            # Vertical edges sometimes change as the struck wolf rises.
            for x,z,y in cells(mode):
                if y == 0:
                    assert ((x,z,y) in anger) == (-16 <= x <= 17 and -16 <= z <= 17)
            assert anger[6,0,0] == anger[6,3,0] == 7
        else:
            assert not anger
