"""Survey precipitation and the movement of the ice edge using two protocol-29 clients."""

import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(angler, watcher):
    def observe(peer):
        peer.wait(lambda: peer.block((60, 3, 25)) is not None, seconds=20)
        watched = {(x, y, z) for x in range(64) for z in range(32) for y in (3, 4, 7)}
        peer.watched_blocks.update(watched)
        deadline = time.monotonic() + 140
        while time.monotonic() < deadline:
            peer.packet()
        for cx, name in [(0, "ice plains"), (1, "taiga"), (2, "plains"), (3, "desert")]:

            def section(xs, y, zs):
                return dict(
                    Counter(peer.block((cx * 16 + x, y, z)) for x in xs for z in zs)
                )

            fields = {
                "grass": section(range(1, 15), 4, range(1, 7)),
                "pond": section(range(1, 9), 3, range(8, 15)),
                "under glass": section(range(9, 15), 3, range(8, 15)),
                "on glass": section(range(9, 15), 7, range(8, 15)),
                "on pond": section(range(1, 9), 4, range(8, 15)),
                "water row": section(range(1, 15), 3, [25]),
                "warm strip": {z: section(range(1, 15), 4, [z]) for z in range(24, 32)},
                "materials": {z: section(range(1, 15), 4, [z]) for z in range(17, 24)},
            }
            print("Winter surfaces", peer.entity, name, fields, flush=True)
        ice = [
            (round(t, 3), p)
            for t, p, v in peer.block_events
            if v[0] == 79 and p[1] == 3
        ]
        snow = [(round(t, 3), p, v[1]) for t, p, v in peer.block_events if v[0] == 78]
        print("Freezing sequence", peer.entity, ice, flush=True)
        print("Snow sequence", peer.entity, snow, flush=True)
        return {p for _, p in ice}, {p for _, p, _ in snow}

    with ThreadPoolExecutor(max_workers=2) as readers:
        a, b = list(readers.map(observe, (angler, watcher)))
    print(
        "Independent observers shared",
        len(a[0] & b[0]),
        "new ice cells and",
        len(a[1] & b[1]),
        "new snow cells",
        flush=True,
    )


def reopen(angler, watcher):
    for player in (angler, watcher):
        player.wait(lambda: player.block((11, 3, 8)) is not None, seconds=25)
        assert player.block((10, 3, 8)) == (79, 0)
        assert player.block((10, 6, 8)) == (0, 0)
        assert player.block((11, 3, 8)) in ((8, 0), (9, 0))
        assert player.block((11, 6, 8)) == (20, 0)
    snow = next(
        (x, 4, z)
        for x in range(7, 14)
        for z in range(4, 9)
        if all(p.block((x, 4, z)) == (78, 0) for p in (angler, watcher))
    )
    angler.move(snow[0] + 0.5, 4.125, snow[2] + 1.5)
    angler.dig(snow)
    for player in (angler, watcher):
        player.expect({snow: (0, 0)})
    print(
        "Both original clients recovered the ice under the roof opening, liquid under glass and a snow layer they removed at",
        snow,
        flush=True,
    )


def landscape(angler, watcher, x, z):
    """Describe the blocks above ground without consulting generator internals."""
    from collections import defaultdict

    keys = [(x // 16 + dx, z // 16 + dz) for dx in range(-2, 3) for dz in range(-2, 3)]

    def arrive(player):
        player.wait(lambda: player.position is not None, seconds=16)
        player.wait(lambda: len(player.columns) >= 12, seconds=25)
        player.pump(2)

    with ThreadPoolExecutor(max_workers=2) as readers:
        list(readers.map(arrive, (angler, watcher)))
    keys = [key for key in keys if all(key in p.columns for p in (angler, watcher))]
    assert len(keys) >= 9, (
        angler.position,
        watcher.position,
        sorted(angler.columns),
        sorted(watcher.columns),
    )
    count = Counter()
    tops, soils, cover, bark, leaves, exposed, trunks = [
        defaultdict(Counter) for _ in range(7)
    ]
    examples = {}
    for key in keys:
        mask, data = angler.columns[key]
        assert watcher.columns[key][1][-256:] == data[-256:]
        for cell, biome in enumerate(data[-256:]):
            count[biome] += 1
            if biome not in (5, 10, 11, 12, 13, 19):
                continue
            px, pz = key[0] * 16 + cell % 16, key[1] * 16 + cell // 16
            ground = next(
                (
                    y
                    for y in range(124, 0, -1)
                    if angler.block((px, y, pz))[0] in (1, 2, 3, 12, 13, 24)
                ),
                0,
            )
            if not ground:
                continue
            tops[biome][ground] += 1
            soils[biome][angler.block((px, ground, pz))[0]] += 1
            cover[biome][angler.block((px, ground + 1, pz))] += 1
            examples.setdefault(biome, (px, ground, pz))
            sky = next(
                y
                for y in range(127, ground - 1, -1)
                if angler.block((px, y, pz))[0] != 0
            )
            exposed[biome][angler.block((px, sky, pz))] += 1
            tree_height = 0
            for y in range(ground + 1, min(128, ground + 22)):
                block, meta = angler.block((px, y, pz))
                if block == 17:
                    bark[biome][meta] += 1
                    tree_height += 1
                if block == 18:
                    leaves[biome][meta] += 1
            if tree_height:
                trunks[biome][tree_height] += 1
    print(
        "Seed 12529 fresh landscape",
        (x, z),
        len(keys),
        "shared columns, biome cell counts",
        sorted(count.items()),
        flush=True,
    )
    for biome in sorted(tops):
        print(
            "Cold biome",
            biome,
            "sample",
            examples[biome],
            "ground height range",
            (min(tops[biome]), max(tops[biome])),
            "top ground",
            soils[biome],
            "first block above",
            cover[biome],
            "sky-facing material",
            exposed[biome],
            "logs",
            bark[biome],
            "leaves",
            leaves[biome],
            "trunk lengths",
            trunks[biome],
            flush=True,
        )


def visit_shore(angler, watcher):
    marks = {(-232, 63, 72): (4, 0), (-232, 62, 72): (79, 0)}
    for peer in (angler, watcher):
        peer.wait(lambda: peer.position is not None, seconds=20)
        peer.expect(marks)
        cx, cz = -232 // 16, 72 // 16
        biomes = peer.columns[cx, cz][1][-256:]
        assert biomes[72 % 16 * 16 + -232 % 16] == 12
    angler.dig((-232, 63, 72))
    for peer in (angler, watcher):
        peer.expect({(-232, 63, 72): (0, 0), (-232, 62, 72): (79, 0)})
    print(
        "Two original players found the explorers' cobblestone on ice in biome 12 and removed it without disturbing the ice.",
        flush=True,
    )


def harvest(actor, watcher, string):
    import struct

    actor.wait(lambda: actor.block((34, 3, 8)) is not None)
    # Keep the builder's cabin clear. The miner can reach all stations from the center.
    sites = [
        ((32, 4, 8), 78, 5),
        ((33, 4, 9), 78, 1),
        ((34, 4, 10), 80, 5),
        ((35, 4, 10), 80, 1),
        ((33, 4, 6), 78, 4),
        ((35, 4, 6), 80, 4),
        ((36, 4, 9), 79, 2),
        ((37, 4, 8), 79, 3),
        ((35, 6, 8), 79, 2),
    ]
    for p, block, slot in sites:
        x, y, z = p
        if y == 6:
            actor.select(5)
            for yy in (4, 5):
                actor.use((x, yy - 1, z), 1, 5)
                actor.expect({(x, yy, z): (5, 0)})
        actor.select(block)
        actor.use((x, y - 1, z), 1, block)
        actor.expect({p: (block, 0)})
        watcher.expect({p: (block, 0)})
        if y == 6:
            for yy in (5, 4):
                actor.dig((x, yy, z))
                actor.expect({(x, yy, z): (0, 0)})
    actor.send(bytes([3]) + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    for p, block, slot in sites:
        for c in (actor, watcher):
            c.watched_blocks.add(p)
        prior = set(actor.drops)
        actor.send(bytes([16]) + struct.pack(">h", slot))
        start = time.monotonic()
        actor.dig(p)
        time.sleep(0.065)
        actor.send(bytes([14]) + struct.pack(">BiBiB", 2, *p, 1))
        actor.wait(lambda: actor.block(p)[0] != block)
        elapsed = time.monotonic() - start
        watcher.wait(lambda: watcher.block(p)[0] != block)
        for c in (actor, watcher):
            c.pump(0.25)
        rows = [
            (e, stack, pos)
            for e, (stack, pos, _) in actor.drops.items()
            if e not in prior
        ]
        shared = [
            stack
            for e, stack, pos in rows
            if e in watcher.drops and watcher.drops[e][0] == stack
        ]
        if block == 78:
            expected = [(332, 1, 0)] if slot in (1, 4) else []
        elif block == 80:
            expected = (
                [(332, 1, 0)] * 4 if slot == 1 else [(80, 1, 0)] if slot == 4 else []
            )
        else:
            expected = []
        assert shared == expected, (p, block, slot, shared)
        for peer in (actor, watcher):
            if block == 79 and p[1] == 4:
                assert peer.block(p) in ((8, 0), (9, 0)), (p, peer.block(p))
            else:
                assert peer.block(p) == (0, 0), (p, peer.block(p))
        print(
            "Harvest",
            p,
            "block",
            block,
            "hotbar",
            slot,
            "became",
            actor.block(p),
            watcher.block(p),
            "shared drops",
            shared,
            "break seconds",
            round(elapsed, 3),
            flush=True,
        )


def thaw(actor, watcher):
    def observe(peer):
        peer.wait(lambda: peer.block((27, 4, 26)) is not None, seconds=20)
        sampled = [
            (x, 4, z)
            for x in range(5, 27)
            for z in list(range(5, 12)) + list(range(21, 28))
        ]
        peer.watched_blocks.update(sampled)

        def light(p):
            x, y, z = p
            mask, data = peer.columns[x // 16, z // 16]
            index = (
                (mask & ((1 << (y // 16)) - 1)).bit_count() * 4096
                + (y % 16) * 256
                + (z % 16) * 16
                + x % 16
            )
            return (
                data[mask.bit_count() * 6144 + index // 2] >> (4 * (index % 2))
            ) & 15

        print(
            "Initial block light",
            peer.entity,
            [(d, light((15, 4, 4 + d)), light((15, 4, 20 + d))) for d in range(1, 8)],
            flush=True,
        )
        peer.pump(155)
        for d in range(1, 8):
            ice = Counter(peer.block((x, 4, 4 + d)) for x in range(5, 27))
            snow = Counter(peer.block((x, 4, 20 + d)) for x in range(5, 27))
            print("After thaw", peer.entity, d, "ice", ice, "snow", snow, flush=True)
            assert ice[(79, 0)] < 22 if d <= 2 else ice[(79, 0)] == 22
            assert snow[(78, 0)] < 22 if d <= 3 else snow[(78, 0)] == 22
        return {p for _, p, v in peer.block_events if v[0] in (0, 8, 9)}

    with ThreadPoolExecutor(max_workers=2) as readers:
        a, b = list(readers.map(observe, (actor, watcher)))
    print("Shared thawed positions", len(a & b), flush=True)
