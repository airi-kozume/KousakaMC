"""Measure masonry in the seed 12529 portal complex through protocol 29."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(a, b, shafts=False):
    def arrive(p):
        p.wait(lambda: p.position and len(p.columns) >= 70, seconds=30)
        p.pump(3)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
    if shafts:
        points = {}
        for cx,cz in sorted(shared):
            bits, data = a.columns[cx,cz]
            for section in range(4):
                if not bits & (1<<section):
                    continue
                start = 4096 * (bits & ((1<<section)-1)).bit_count()
                for i, block in enumerate(data[start:start+4096]):
                    if block in (30,52,54,66,85):
                        pos = cx*16+i%16, section*16+i//256, cz*16+(i//16)%16
                        assert b.block(pos)[0] == block
                        points[pos] = block
        print(len(shared),Counter(points.values()),flush=True)
        for pos, block in points.items():
            if block == 52:
                assert a.spawners.get(pos) == b.spawners.get(pos)
                print(pos, a.spawners.get(pos), Counter(v for q,v in points.items()
                      if max(abs(i-j) for i,j in zip(q,pos)) <= 5),flush=True)
                if a.spawners.get(pos,(0,))[0] == 59:
                    x,y,z = pos
                    for dy in range(-1,4):
                        print("layer",dy)
                        for dz in range(-4,5):
                            print("".join({0:".",1:"#",30:"W",52:"C",5:"=",85:"F",66:"R",50:"t"}.get(
                                (a.block((x+dx,y+dy,z+dz)) or (-1,))[0],"X") for dx in range(-4,5)))
                    break
        return
    counts = Counter()
    examples = {}
    for cx, cz in sorted(shared):
        for x in range(cx*16, cx*16+16):
            for z in range(cz*16, cz*16+16):
                for y in range(6, 55):
                    pos = x, y, z
                    block = a.block(pos)
                    if block and block[0] in (97,98,120,52,47):
                        assert b.block(pos) == block
                        counts[block] += 1
                        examples.setdefault(block,pos)
    print(len(shared),counts,examples,flush=True)
    assert sum(n for (block, _),n in counts.items() if block == 120) == 12
    assert counts[97,2] > 0 and not counts[97,0] and not counts[97,1]
    assert counts[98,0] > counts[98,1] > counts[98,2] > counts[97,2]
