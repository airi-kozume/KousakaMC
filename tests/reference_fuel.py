"""Check what two clients can burn in an original 1.2.5 furnace."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def trial(port, actor, string):
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = actor, watcher
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        wood = (5, 17, 25, 47, 53, 54, 58, 63, 64, 68, 72, 84, 85, 96, 107)
        controls = (26, 35, 43, 44, 50, 65, 69, 268, 269, 270, 271, 290, 323, 324, 333)
        durations = {6: 100, 280: 100, 263: 1600, 369: 2400, 327: 20000}
        items = wood + controls + tuple(durations)
        for i, item in enumerate(items):
            damage = 2 if item == 44 else 0
            bx, bz = x - 3 + i % 7, z + (-2, 2, -3, 3, 1)[i // 7]
            at = (bx, 4, bz)
            actor.select(61)
            actor.use((bx, 3, bz), 1, 61)
            watcher.wait(lambda: watcher.block(at) and watcher.block(at)[0] == 61)
            actor.select(12)
            actor.select(item, slot=37, damage=damage)
            actor.use(at, 2, 12)
            watcher.use(at, 2, -1)
            for peer in peers:
                peer.wait(lambda: peer.window is not None)
                w, kind, _, size = peer.window
                assert (kind, size) == (2, 3)
                peer.wait(lambda: (w, 1) in peer.slots)
            w = actor.window[0]
            fuel = (item, 1, damage)
            actor.wait(lambda: actor.slots.get((w, 31)) == fuel)
            for seq, (slot, expected) in enumerate(
                [(30, (12, 1, 0)), (0, None), (31, fuel), (1, None)], 1
            ):
                if slot == 1:  # Accepted clicks do not echo predicted slot contents.
                    actor.slots[w, 1] = fuel
                actor.click(w, slot, seq, expected)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(0.4), peers))
            values = []
            for peer in peers:
                w = peer.window[0]
                values.append((peer.block(at)[0], peer.properties.get((w, 2), 0), peer.slots[w, 1]))
                peer.send(bytes([101, w]))
                peer.window = None
            print("Fuel", fuel, values, flush=True)
            total = durations.get(item, 300 if item in wood else 0)
            expected = (62, total, None) if total else (61, 0, fuel)
            assert values == [expected, expected], (at, fuel, expected, values)


def stacks(port, actor):
    """Open three native furnaces with full, incompatible and nearly full outputs."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = actor, watcher
        sand = (12, 2, 0)
        coal = (263, 1, 0)
        full = (20, 64, 0)
        for x, output in enumerate([full, (1, 1, 0), (20, 63, 0)], 8):
            at = (x, 4, 8)
            for peer in peers:
                peer.wait(lambda: peer.block(at) and peer.block(at)[0] == 61)
                peer.use(at, 1, -1)
                peer.wait(lambda: peer.window is not None)
                w = peer.window[0]
                peer.wait(lambda: (w, 31) in peer.slots)
                slots = tuple(peer.slots[w, j] for j in range(3))
                print("Opening", at, slots, flush=True)
                assert slots == (sand, coal if x < 10 else None, output)
                if x < 10:
                    peer.send(bytes([101, w]))
                    peer.window = None
        w = actor.window[0]
        actor.click(w, 31, 1, coal)
        actor.click(w, 1, 2, None)

        def progress(peer):
            win = peer.window[0]
            return tuple(peer.properties.get((win, i), 0) for i in range(3))

        def wait_for(check, seconds=6):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.wait(lambda: check(p), seconds), peers))
            print("Progress", list(map(progress, peers)), flush=True)

        wait_for(lambda p: progress(p)[0] >= 30)
        actor.click(w, 0, 3, sand)
        wait_for(lambda p: progress(p)[0] == 0 and 0 < progress(p)[1] < 1560)
        actor.click(w, 0, 4, None)
        wait_for(lambda p: progress(p)[0] > 0)
        wait_for(lambda p: p.slots[p.window[0], 2] == full, 16)
        wait_for(lambda p: progress(p)[1] < 1300)
        for peer in peers:
            win = peer.window[0]
            slots = tuple(peer.slots[win, j] for j in range(3))
            print("After", slots, progress(peer), flush=True)
            assert slots == ((12, 1, 0), None, full)
            assert progress(peer)[0] == 0 and progress(peer)[1] > 0
