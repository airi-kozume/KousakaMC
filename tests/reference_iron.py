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
