"""Compare workbench patterns and equipped output using two protocol clients."""

from contextlib import closing
from pathlib import Path


def trial(port, actor, string):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in actor, watcher:
            peer.wait(lambda: peer.position is not None)
        actor.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        at = x + 2, 4, z
        actor.select(58)
        actor.use((x + 2, 3, z), 1, 58)
        watcher.expect({at: (58, 0)})
        for line in Path(__file__).with_name("bench.txt").read_text().splitlines():
            if not line or line.startswith("#"):
                continue
            pattern, _, raw = line.partition("|")
            meta = int(raw or 0)
            result, count, damage, *grid = map(int, pattern.split())
            expected = result, count, damage
            print("Trial", line, flush=True)
            for i, item in enumerate(grid):
                if item:
                    actor.select(item, slot=36 + i, damage=meta)
            actor.use(at, 1, grid[0] or -1, meta)
            actor.wait(lambda: actor.window is not None)
            w = actor.window[0]
            actor.wait(lambda: (w, 37) in actor.slots)
            for i, item in enumerate(grid):
                if item:
                    actor.click(w, 37 + i, i * 2 + 1, (item, 1, meta))
                    actor.click(w, 1 + i, i * 2 + 2, None)
            actor.click(w, 0, 20, expected)
            actor.click(w, 37 + next(i for i, v in enumerate(grid) if v), 21, None)
            actor.send(bytes([0x65, w]))
            actor.window = None
            actor.send(bytes([16, 0, next(i for i, v in enumerate(grid) if v)]))
            watcher.wait(
                lambda: watcher.equipment.get((actor.entity, 0)) == (result, damage)
            )
            actor.send(bytes([16, 0, 0]))
            print("Accepted", expected, flush=True)


def sandstone(port, a, string):
    import struct

    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        for meta in (1, 2):
            a.select(24, damage=meta)
            a.use((x + 3, 3, z + meta), 1, 24, meta)
            for peer in a, b:
                peer.expect({(x + 3, 4, z + meta): (24, meta)})
        a.select(278)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for meta in (1, 2):
            pos = x + 3, 4, z + meta
            a.dig(pos)
            a.pump(0.35)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            for peer in a, b:
                peer.expect({pos: (0, 0)})
                peer.pump(0.35)
                drops = sorted(v[0] for v in peer.drops.values() if v[0][0] == 24)
                print("Sandstone", pos, drops, flush=True)
                assert drops == [(24, 1, i) for i in range(1, meta + 1)]


def outfit_shift(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        items = [86, 310, 311, 312, 313, 306]
        for i, item in enumerate(items):
            a.select(item, slot=36 + i)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for i, item in enumerate(items):
            a.click(0, 36 + i, 1 + i, (item, 1, 0), shift=True)
        # Accepted clicks don't echo the slot contents. Pick each item
        # back up at the predicted location and equip it manually.
        b.pump(.35)
        for slot in range(1, 5):
            assert b.equipment.get((a.entity, slot)) == (-1, 0)
        for i, item in enumerate(items):
            a.click(0, 9 + i, 10 + 2 * i, (item, 1, 0))
            dest = 4 + i if 1 <= i <= 4 else 36 + i
            a.click(0, dest, 11 + 2 * i, None)
            if 1 <= i <= 4:
                b.wait(lambda: b.equipment.get((a.entity, 5 - i)) == (item, 0))
            print("Outfit", item, 9 + i, dest, flush=True)
        for i, item in enumerate(items[1:5]):
            a.click(0, 5 + i, 30 + i, (item, 1, 0), shift=True)
            b.wait(lambda: b.equipment.get((a.entity, 4 - i)) == (-1, 0))
            a.click(0, 9, 40 + 2 * i, (item, 1, 0))
            a.click(0, 37 + i, 41 + 2 * i, None)
            print("Removed", item, 9, flush=True)
