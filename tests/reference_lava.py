"""Compare two players' views of matched lava channels in a disposable flat world."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import time


def trial(port, actor, string, mode):
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = actor, watcher
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) >= 2)
        x, z = actor.position
        wall = {}
        banks = {"edge": (1, 5), "furniture": (58, 25), "storage": (54, 84)}.get(mode, (1, 1))
        lava = []
        for sign in [-1, 1]:
            for dx in range(-3, 4):
                wall[(x + dx, 4, z + sign)] = 1
                wall[(x + dx, 4, z + 3 * sign)] = banks[int(sign > 0)]
                if abs(dx) == 3:
                    wall[(x + dx, 4, z + 2 * sign)] = 1
                else:
                    lava.append((x + dx, 4, z + 2 * sign))
                if wall[x + dx, 4, z + 3 * sign] == 54 and dx % 2:
                    wall[x + dx, 4, z + 3 * sign] = 1
        for block in sorted(set(wall.values())):
            actor.select(block)
            for p, bid in wall.items():
                if block == bid:
                    actor.use((p[0], 3, p[2]), 1, block)
        watcher.wait(
            lambda: all(watcher.block(p) and watcher.block(p)[0] == bid for p, bid in wall.items())
        )
        targets = {p for p, bid in wall.items() if bid != 1}
        if mode in ("height", "cap"):
            for bx, _, bz in lava:
                y = 6 if mode == "cap" else 7 if bz > z else 8
                actor.select(1)
                for sy in range(3, y - 1):
                    actor.use((bx, sy, bz), 1, 1)
                actor.select(35)
                actor.use((bx, y - 1, bz), 1, 35)
                watcher.expect({(bx, y, bz): (35, 0)})
                targets.add((bx, y, bz))
                for sy in range(4, y):
                    actor.dig((bx, sy, bz))
                watcher.expect({(bx, sy, bz): (0, 0) for sy in range(4, y)})
        actor.select(11)
        for bx, _, bz in lava:
            actor.use((bx, 3, bz), 1, 11)
        if mode == "cap":
            actor.select(1)
            for dx in range(-3, 4):
                actor.use((x + dx, 4, z - 1), 1, 1)
                actor.use((x + dx, 5, z - 1), 2, 1)
                actor.use((x + dx, 4, z - 3), 1, 1)
            watcher.expect({(x + dx, 5, z + dz): (1, 0) for dx in range(-3, 4) for dz in (-1, -2, -3)})
        for peer in peers:
            peer.wait(lambda: all(peer.block(p) in ((10, 0), (11, 0)) for p in lava))
            peer.watch_fires = True
            peer.watched_blocks.update(targets)
        print("Lava", mode, lava, flush=True)
        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(120), peers))
        for peer in peers:
            print(
                "First fires",
                peer.entity,
                [
                    (round(t - start, 2), (a - x, b, c - z), bid, m)
                    for t, (a, b, c), (bid, m) in peer.block_events
                ][:20],
                flush=True,
            )
            print(
                "Final fuel",
                [(a - x, b, c - z, peer.block((a, b, c))) for a, b, c in sorted(targets)],
                flush=True,
            )
            if mode in ("furniture", "storage"):
                assert all(peer.block(p)[0] == wall[p] for p in targets)
            if mode == "edge":
                assert all(peer.block(p)[0] == 1 for p, bid in wall.items() if bid == 1)
            elif mode == "cap":
                assert all(peer.block(p)[0] == 35 for p in targets if p[2] < z)
