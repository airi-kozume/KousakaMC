"""Measure note block actions on a private protocol-29 server."""

from contextlib import closing
from pathlib import Path
import struct
import time


def trial(port, actor, string, mode, p):
    if mode == "recipe":
        from reference_enchanting import recipes

        recipes(port, actor, [((25, 1, 0), [(5, [1, 2, 3, 4, 6, 7, 8, 9]), (331, [5])])])
        return

    x, y, z = p
    base = (x, y - 1, z)
    with closing(type(actor)(port, "Watcher")) as observer:
        if mode == "distance":
            observer.wait(lambda: observer.position is not None)
            actor.wait(lambda: actor.block(p) is not None)
            actor.select(25)
            actor.use(base, 1, 25)
            actor.expect({p: (25, 0)})
            actor.use(p, 1, 25)
            actor.wait(lambda: actor.block_actions)
            observer.pump(0.6)
            print(
                "distance",
                observer.corrections[-1],
                p,
                observer.block(p),
                actor.block_actions,
                observer.block_actions,
                flush=True,
            )
            dx = observer.corrections[-1][0] - x
            assert bool(observer.block_actions) == (dx * dx + 0.25 < 64**2)
            return
        peers = actor, observer
        for peer in peers:
            peer.wait(lambda: peer.block(p) is not None)

        def put(q, block, face=1):
            actor.select(block)
            actor.use(q, face, block)
            dst = (q[0], q[1] + 1, q[2]) if face == 1 else (q[0], q[1], q[2] - 1)
            for peer in peers:
                peer.wait(lambda: peer.block(dst)[0] == block)

        def listen(label, expected=None, q=p):
            events = []
            for peer in peers:
                if expected is None:
                    peer.pump(0.16)
                else:
                    peer.wait(lambda: any(pos == q for _, pos, _, _ in peer.block_actions))
                events.append([(i, pitch) for _, pos, i, pitch in peer.block_actions if pos == q])
                peer.block_actions.clear()
            print(label, q, actor.block(q), events, flush=True)
            assert events[0] == events[1] == ([] if expected is None else [expected])

        if mode == "held":
            lever = (x, y, z + 1)
            other = (x, y, z - 1)
            put((x, y - 1, z + 1), 69)
            actor.use(lever, 1, 69)
            actor.wait(lambda: actor.block(lever)[1] & 8)
            put(base, 25)
            listen("placed powered")
            put((x, y - 1, z - 1), 69)
            listen("second lever placed", (0, 0))
            for index, q in enumerate((other, lever, other, lever, other, lever, other)):
                actor.use(q, 1, 69)
                listen(("switch", q), (0, 0) if index == 3 else None)
            return
        if mode == "mine":
            for tool in (25, 279, 278):
                put(base, 25)
                actor.select(tool)
                actor.send(bytes([3]) + string("/gamemode QA 0"))
                actor.wait(lambda: actor.mode == 0)
                t = time.monotonic()
                actor.dig(p)
                actor.send(b"\x0e" + struct.pack(">BiBiB", 2, *p, 1))
                observer.expect({p: (0, 0)})
                print("mine", tool, time.monotonic() - t, observer.block_actions, flush=True)
                actor.expect({p: (0, 0)})
                actor.send(bytes([3]) + string("/gamemode QA 1"))
                actor.wait(lambda: actor.mode == 1)
            return
        if mode == "instruments":
            # Use a temporary pillar so that crafting tables, chests and
            # other interactive materials below the note can also be surveyed.
            put((x, y - 1, z + 1), 1)
            put((x, y, z + 1), 1)
            samples = Path(__file__).with_name("note-instruments.tsv")
            for row in samples.read_text().splitlines():
                block, instrument = map(int, row.split())
                put(base, block)
                q = (x, y + 1, z)
                put((x, y + 1, z + 1), 25, 2)
                actor.use(q, 1, 25)
                listen(block, (instrument, 1), q)
                for pos in (q, p):
                    actor.dig(pos)
                    for peer in peers:
                        peer.expect({pos: (0, 0)})
            return
        if mode != "reopen":
            put(base, 25)
        else:
            actor.select(25)
        listen("join")
        if mode == "tune":
            actor.select(259)
            for step in range(1, 27):
                actor.use(p, 1, 259)
                listen("tune", (0, step % 25))
            side = (x, y, z + 1)
            put((x, y - 1, z + 1), 1)
            put(side, 1)
            put((x, y + 1, z + 1), 20, 2)
            actor.use(p, 1, 20)
            listen("covered")
            actor.dig((x, y + 1, z))
            actor.expect({(x, y + 1, z): (0, 0)})
            actor.use(p, 1, 20)
            listen("uncovered", (0, 3))
        elif mode == "power":
            actor.use(p, 1, 25)
            listen("tune", (0, 1))
            lever = (x, y, z + 1)
            put((x, y - 1, z + 1), 69)
            for step in range(3):
                actor.use(lever, 1, 69)
                listen(("switch", step), (0, 1) if step != 1 else None)
                print("Lever", actor.block(lever), flush=True)
        elif mode == "break":
            actor.dig(p)
            listen("creative strike")
            put(base, 25)
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
            actor.dig(p)
            listen("survival strike", (0, 0))
            actor.send(b"\x0e" + struct.pack(">BiBiB", 2, *p, 1))
            listen("finish")
            for peer in peers:
                peer.expect({p: (0, 0)})
                peer.wait(lambda: any(v[0] == (25, 1, 0) for v in peer.drops.values()))
            print("broken", actor.block(p), actor.drops, flush=True)
        elif mode == "reopen":
            actor.use(p, 1, 25)
            listen("reopened", (0, 4))
