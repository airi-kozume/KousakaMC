"""Measure iron golem strikes in low pens, excluding falls and armor."""

from reference_plots import write_fields
from reference_snowman import creature


def pens():
    return [(cx, cz) for cx in range(64, 67) for cz in range(64, 67)]


def stage(world):
    blocks = bytearray(4096)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    heights = [4] * 256
    for z in range(7, 13):
        for x in range(6, 11):
            cell = z * 16 + x
            heights[cell] = 8
            for y in range(4, 8):
                if y == 7 or z in (7, 12) or x in (6, 10):
                    blocks[y * 256 + cell] = 1
    write_fields(
        world,
        [(x, z, blocks, bytes(2048), heights) for x, z in pens()],
        {
            (x, z): [
                creature(16 * x + 8.5, 16 * z + 8.5, b"VillagerGolem", 100),
                creature(16 * x + 8.5, 16 * z + 10.5, b"Skeleton", 1000),
            ]
            for x, z in pens()
        },
    )


def sample(world):
    import re, zlib

    region = (world / "region/r.2.2.mca").read_bytes()
    for cx, cz in pens():
        pos = 4 * (32 * (cz % 32) + cx % 32)
        i = int.from_bytes(region[pos : pos + 3], "big") * 4096
        size = int.from_bytes(region[i : i + 4], "big")
        if not size or region[i + 4] != 2:
            continue
        data = zlib.decompress(region[i + 5 : i + 4 + size])
        for hp in re.findall(b"\x02\x00\x06Health(..)", data, re.S):
            value = int.from_bytes(hp, "big")
            if value > 200:
                yield (cx, cz), value


def trial(world, console, actor, watcher):
    import collections

    prev = {}
    damage = collections.Counter()
    print("start", dict(sample(world)), flush=True)
    actor.status_events = []
    watcher.status_events = []
    # Ignore the initial write, which includes the warm-up period before join.
    # Keep the interval shorter than one swing.
    for _ in range(75):
        console.write(b"save-all\n")
        console.flush()
        watcher.pump(0.32)
        current = dict(sample(world))
        for pos, hp in current.items():
            if pos in prev and hp < prev[pos] < 1000:
                damage[prev[pos] - hp] += 1
        prev = current
    actor.pump(0.2)
    print("damage", sorted(damage.items()), "remaining", prev, flush=True)
    for peer in [actor, watcher]:
        print(
            "observer",
            peer.entity,
            collections.Counter(s for _, _, s in peer.status_events),
            flush=True,
        )


def stage_punch(world, built):
    blocks = bytearray(4096)
    for y, b in enumerate((7, 3, 3, 2)):
        blocks[256 * y : 256 * (y + 1)] = bytes([b]) * 256
    mobs = [] if built else [creature(1031.5, 1037.5, b"VillagerGolem", 100)]
    write_fields(world, [(64, 64, blocks, bytes(2048), [4] * 256)], {(64, 64): mobs})


def punch(actor, watcher, string, built, survival):
    import struct, time

    actor.move(1031.5, 4, 1035)
    watcher.move(1028.5, 4, 1037.5)
    if built:
        actor.select(42, count=16)
        for y, face, x, level in [
            (3, 1, 1031, 4),
            (4, 1, 1031, 5),
            (5, 4, 1030, 5),
            (5, 5, 1032, 5),
        ]:
            actor.use((1031, y, 1037), face, 42)
            actor.expect({(x, level, 1037): (42, 0)})
        actor.select(86)
        actor.use((1031, 5, 1037), 1, 86)
    for peer in (actor, watcher):
        peer.wait(lambda: any(k == 99 for k, _ in peer.births.values()))
        peer.status_events = []
        peer.trace_entity = watcher.entity
        peer.health_events = []
    defender = next(i for i, (k, _) in watcher.births.items() if k == 99)
    if survival:
        actor.send(bytes([3]) + string("/gamemode Watcher 0"))
        watcher.wait(lambda: (3, 0) in watcher.reasons)
    watcher.pump(3.5)
    x, _, z = watcher.mobs[defender][1]
    watcher.move(x / 32 - 1.8, 4, z / 32)
    watcher.pump(0.12)
    assert watcher.mobs[defender][2][16] == (int(built),)
    start = time.monotonic()
    watcher.send(bytes([7]) + struct.pack(">iiB", watcher.entity, defender, 1))
    watcher.pump(4)
    actor.pump(0.2)
    for p in (watcher, actor):
        print(
            "Provocation",
            built,
            survival,
            p.entity,
            [(round(t - start, 3), i, s) for t, i, s in p.status_events],
            p.health_events,
            p.hurt_motion[:12],
            flush=True,
        )
        assert any(i == defender and s == 2 for _, i, s in p.status_events)
        assert any(i == defender and s == 4 for _, i, s in p.status_events) != built
    assert bool(watcher.health_events) == (survival and not built)
