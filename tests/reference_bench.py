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
