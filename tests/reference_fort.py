"""Measure masonry in the seed 12529 portal complex through protocol 29."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(a, b):
    def arrive(p):
        p.wait(lambda: p.position and len(p.columns) >= 70, seconds=30)
        p.pump(3)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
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
