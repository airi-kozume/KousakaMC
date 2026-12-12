"""Check what two clients can burn in an original 1.2.5 furnace."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import struct


def samples(recipes):
    if recipes:
        outputs = {
            4: (1, 0),
            12: (20, 0),
            14: (266, 0),
            15: (265, 0),
            17: (263, 1),
            81: (351, 2),
            319: (320, 0),
            337: (336, 0),
            349: (350, 0),
            363: (364, 0),
            365: (366, 0),
            16: (263, 0),
            21: (351, 4),
            56: (264, 0),
            73: (331, 0),
        }
        controls = (74, 82, 87, 98, 103, 110, 111, 112, 121, 367, 263, 1, 2, 3, 5, 6, 13, 18, 24, 80)
        for source, (result, damage) in outputs.items():
            yield source, (263, 1, 0), 1600, (result, 1, damage)
        for source in controls:
            yield source, (263, 1, 0), 0, None
    else:
        wood = (5, 17, 25, 47, 53, 54, 58, 63, 64, 68, 72, 84, 85, 96, 107)
        controls = (26, 35, 43, 44, 50, 65, 69, 268, 269, 270, 271, 290, 323, 324, 333)
        durations = {6: 100, 280: 100, 263: 1600, 369: 2400, 327: 20000}
        for item in wood + controls + tuple(durations):
            yield 12, (item, 1, 2 if item == 44 else 0), durations.get(
                item, 300 if item in wood else 0
            ), None


def routing(actor, watcher, x, z):
    inputs = (16, 17, 21, 56, 73, 12, 15)
    fuels = (25, 263, 280, 327, 5, 84)
    for i, item in enumerate(inputs + fuels + (324,)):
        at = (x - 3 + i % 7, 4, z + (-2, 2)[i // 7])
        actor.select(61)
        actor.use((at[0], 3, at[2]), 1, 61)
        watcher.wait(lambda: watcher.block(at) and watcher.block(at)[0] == 61)
        actor.select(item, slot=37)
        for peer in actor, watcher:
            peer.use(at, 2, 61 if peer == actor else -1)
            peer.wait(lambda: peer.window is not None)
            w = peer.window[0]
            peer.wait(lambda: (w, 31) in peer.slots)
        w = actor.window[0]
        stack = (item, 1, 0)
        assert actor.slots[w, 31] == stack
        actor.send(bytes([102]) + struct.pack(">BhBhBhbh", w, 31, 0, 1, 1, *stack))
        actor.wait(lambda: (w, 1) in actor.acks)
        assert actor.acks[w, 1]
        watcher.pump(0.35)
        slots = tuple(watcher.slots[watcher.window[0], k] for k in range(3))
        print("Shift", item, slots, flush=True)
        assert slots == (stack if item in inputs else None, stack if item in fuels else None, None)
        for peer in actor, watcher:
            peer.send(bytes([101, peer.window[0]]))
            peer.window = None


def trial(port, actor, string, recipes, shift):
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = actor, watcher
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        if shift:
            return routing(actor, watcher, x, z)
        results = {}
        for i, (source, fuel, total, output) in enumerate(samples(recipes)):
            bx, bz = x - 3 + i % 7, z + (-2, 2, -3, 3, 1)[i // 7]
            at = (bx, 4, bz)
            actor.select(61)
            actor.use((bx, 3, bz), 1, 61)
            watcher.wait(lambda: watcher.block(at) and watcher.block(at)[0] == 61)
            actor.select(source)
            actor.select(fuel[0], slot=37, damage=fuel[2])
            actor.use(at, 2, source)
            watcher.use(at, 2, -1)
            for peer in peers:
                peer.wait(lambda: peer.window is not None)
                w, kind, _, size = peer.window
                assert (kind, size) == (2, 3)
                peer.wait(lambda: (w, 1) in peer.slots)
            w = actor.window[0]
            actor.wait(lambda: actor.slots.get((w, 31)) == fuel)
            for seq, (slot, expected) in enumerate(
                [(30, (source, 1, 0)), (0, None), (31, fuel), (1, None)], 1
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
            print("Input", source, "Fuel", fuel, values, flush=True)
            if output:
                results[at] = (source, output)
            expected = (62, total, None) if total else (61, 0, fuel)
            assert values == [expected, expected], (at, fuel, expected, values)

        # Reopen after the negative controls have given every lit furnace time to finish.
        for at, (source, output) in results.items():
            for peer in peers:
                peer.use(at, 2, -1)
                peer.wait(lambda: peer.window is not None)
                w = peer.window[0]
                peer.wait(lambda: (w, 2) in peer.slots)
                slots = tuple(peer.slots[w, i] for i in range(3))
                print("Output", source, slots, flush=True)
                assert slots == (None, None, output), (at, source, output, slots)
                peer.send(bytes([101, w]))
                peer.window = None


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


def burn(port, actor):
    """Observe property 2 when a native tile stores only BurnTime."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = actor, watcher
        for x, total in enumerate((1600, 0, 100, 0, 1600), 7):
            at = (x, 4, 8)
            for peer in peers:
                peer.wait(lambda: peer.block(at) and peer.block(at)[0] in (61, 62))
                peer.use(at, 1, -1)
                peer.wait(lambda: peer.window is not None)
                w = peer.window[0]
                peer.wait(lambda: all((w, k) in peer.properties for k in range(3)))
                values = tuple(peer.properties[w, k] for k in range(3))
                print("Open", x, peer.slots[w, 1], values, flush=True)
                assert values[2] == total and (values[1] > 0) == (x < 11)
            if x == 7:
                w = actor.window[0]
                actor.click(w, 1, 1, (263, 1, 0))
                actor.click(w, 31, 2, None)
                watcher.wait(lambda: watcher.slots[watcher.window[0], 1] is None)
                watcher.pump(0.5)
                assert watcher.properties[watcher.window[0], 2] == 1600
            for peer in peers:
                peer.send(bytes([101, peer.window[0]]))
                peer.window = None
