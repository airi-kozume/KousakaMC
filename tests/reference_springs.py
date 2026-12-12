"""Observe isolated spring outlets and enclosed water or lava pools on Java terrain."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from reference_slime_pads import light


def survey(a, b):
    def arrive(p):
        p.wait(lambda: p.position and len(p.columns) >= 65, seconds=22)
        p.pump(3)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(arrive, (a, b)))
    shared = a.columns.keys() & b.columns.keys()
    print("shared", len(shared))
    assert len(shared) >= 40

    def cell(x, y, z):
        return a.block((x, y, z)) if (x // 16, z // 16) in shared else (-1, -1)

    def near(x, y, z):
        for dx, dz in [(0, 1), (0, -1), (-1, 0), (1, 0)]:
            yield x + dx, y, z + dz

    sources = {}
    stats = Counter()
    for cx, cz in shared:
        mask, data = a.columns[cx, cz]
        for sy in range(8):
            layer = 1 << sy
            if not mask & layer:
                continue
            rank = (mask & (layer - 1)).bit_count()
            for idx, k in enumerate(data[rank * 4096 : (rank + 1) * 4096]):
                if k not in (8, 9, 10, 11):
                    continue
                y = sy * 16 + idx // 256
                if y < 11:
                    continue
                pos = (cx * 16 + idx % 16, y, cz * 16 + idx // 16 % 16)
                val = cell(*pos)
                if val[0] not in (8, 9, 10, 11):
                    continue
                stats[val] += 1
                if val[1] == 0:
                    sources[pos] = val[0] // 2
    print("fluids", stats)
    springs = Counter()
    pools = Counter()
    agree = Counter()
    while sources:
        p, fam = sources.popitem()
        todo = [p]
        component = {p}
        border = False
        while todo:
            x, y, z = todo.pop()
            for q in [*near(x, y, z), (x, y - 1, z), (x, y + 1, z)]:
                if (q[0] // 16, q[2] // 16) not in shared:
                    border = True
                if sources.get(q) == fam:
                    todo.append(q)
                    component.add(q)
                    del sources[q]
        if border:
            continue
        x, y, z = p
        if len(component) == 1:
            sides = sorted(cell(*q) for q in near(x, y, z))
            above = cell(x, y + 1, z)[0]
            below = cell(x, y - 1, z)[0]
            if above == 1 and below == 1 and sides[:3] == [(1, 0)] * 3:
                springs[fam, y // 10, sides[-1]] += 1
                agree["spring", a.block(p) == b.block(p)] += 1
                print("spring", p, cell(*p), sides[-1], light(a, *p), light(b, *p))
                agree["light", light(a, *p) == light(b, *p)] += 1
        elif 8 <= len(component) <= 512:
            ys = Counter(q[1] for q in component)
            top = max(ys)
            ceiling = Counter(cell(i, j + 1, k)[0] for i, j, k in component if j == top)
            if ceiling[0] < 5:
                continue
            wall = Counter(
                cell(*q)[0]
                for site in component
                for q in near(*site)
                if q not in component
            )
            pools[fam, top // 10] += 1
            agree["pool", all(a.block(q) == b.block(q) for q in component)] += 1
            surface = [q for q in component if q[1] == top]
            width = max(q[0] for q in surface) - min(q[0] for q in surface) + 1
            depth = max(q[2] for q in surface) - min(q[2] for q in surface) + 1
            roof = Counter()
            for x, y, z in surface:
                h = 0
                while h < 12 and cell(x, y + h + 1, z)[0] == 0:
                    h += 1
                roof[h] += 1
            floor = Counter(
                cell(x, y - 1, z)[0]
                for x, y, z in component
                if (x, y - 1, z) not in component
            )
            print(
                "pool",
                fam,
                p,
                sorted(ys.items()),
                "extent",
                width,
                depth,
                "headroom",
                dict(roof),
                "wall",
                dict(wall),
                "floor",
                dict(floor),
            )
    print("springs", springs)
    print("pools", pools)
    print("agree", agree)
    # Native light can change between the two chunk snapshots even with
    # unchanged water. Report that observation and separately require the
    # same source blocks. The imported fixture has a fixed lighting check.
    assert not agree["spring", False] and not agree["pool", False], agree


def gather(a, b, lava, string):
    """Replay the Survival bucket test in a copy of each exported save."""
    import struct

    source, tip = (
        ((-8, 15, 98), (-12, 13, 101)) if lava else ((249, 20, 58), (246, 16, 59))
    )
    x, y, z = source
    mouth = (x, y, z + 1)
    for peer in (a, b):
        peer.wait(lambda: peer.position and peer.block(tip), seconds=20)
        assert peer.block(source) == (11 if lava else 9, 0)
        assert peer.block(mouth) == ((11, 2) if lava else (9, 1))
        print("Before", source, peer.block(tip), light(peer, *mouth), flush=True)
        if lava:
            peer.wait(lambda: peer.block((0, 15, 100)), seconds=20)
            print("Across seam", light(peer, 0, 15, 100), flush=True)
            assert light(peer, *mouth) == [15, 0]
            assert light(peer, 0, 15, 100) == [7, 0]
    if lava:
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda peer: peer.pump(20), (a, b)))
    if a.mode != 0:
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
    a.send(b"\x0c" + struct.pack(">ffB", 180, 0 if lava else -25, 1))
    a.use((-1, 255, -1), 255, 325)
    a.wait(lambda: a.slots.get((0, 36)) == (327 if lava else 326, 1, 0))

    def watch(peer):
        peer.wait(lambda: peer.block(source) == (0, 0), seconds=10)
        for sample in range(19):
            states = tuple(peer.block(p) for p in [source, mouth, tip])
            print("After scoop", sample * 10, states, flush=True)
            if states == ((0, 0),) * 3 or sample == 18:
                break
            peer.pump(10)
        return states

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(watch, (a, b)))
    assert results[0] == results[1], results


def dip(a, b, lava, string):
    """Replay the two bucket actions on exported lakes."""
    import struct

    source = (-140, 97, 184) if lava else (-220, 30, 120)
    for peer in (a, b):
        peer.wait(lambda: peer.position and peer.block(source), seconds=20)
        assert peer.block(source) == (11 if lava else 9, 0)
        peer.watched_blocks.add(source)
        print("Source", source, light(peer, *source), flush=True)
    # On these imports, a cold server took about 15 s to react to the
    # first fluid change for either material. Let that queue clear.
    for peer in (a, b):
        peer.pump(15)
        print("Warm-up", len(peer.columns), peer.time, flush=True)
    if a.mode != 0:
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
    a.send(b"\x0c" + struct.pack(">ffB", -90, 58, 1))
    a.use((-1, 255, -1), 255, 325)
    a.wait(lambda: a.slots.get((0, 36)) == (327 if lava else 326, 1, 0))

    def watch(peer):
        peer.pump(8)
        history = [
            (round(t - peer.block_events[0][0], 2), v)
            for t, p, v in peer.block_events
            if p == source
        ]
        state = peer.block(source)
        print("Refill", source, history, state, flush=True)
        expected = (
            [(0, 0), (10, 2), (11, 2)] if lava else [(0, 0), (8, 1), (8, 0), (9, 0)]
        )
        assert [v for _, v in history] == expected, history
        return state

    with ThreadPoolExecutor(max_workers=2) as pool:
        states = list(pool.map(watch, (a, b)))
    assert states[0] == states[1], states
