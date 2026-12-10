"""Observe wheat consumption, parent cooldown and a lamb on the original server."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import struct
import time


def resume(port, actor, string):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: len([m for m in peer.mobs.values() if m[0] == 91]) >= 2)
            peer.pump(.2)
        sheep = {eid: m for eid, m in actor.mobs.items() if m[0] == 91}
        if len(sheep) == 2:
            target = next(eid for eid, m in sheep.items() if m[2][16][0] == 14)
            actor.select(296, count=5)
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
            x, y, z = actor.mobs[target][1]
            actor.move(x/32, y/32, z/32-1.5)
            actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, target, 0))
            actor.send(bytes([16]) + struct.pack(">h", 1))
        def grown_family(peer):
            return [m for m in peer.mobs.values() if m[0] == 91 and m[2][12][0] < 0]
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.wait(lambda: grown_family(p), seconds=15), [actor, watcher]))
        for peer in (actor, watcher):
            peer.pump(.2)
            family = [m for m in peer.mobs.values() if m[0] == 91]
            assert len(family) == 3 and len(grown_family(peer)) == 1
            assert all(m[2][12][0] != 0 for m in family)
            assert grown_family(peer)[0][2][16][0] in (11, 14)
        if len(sheep) == 2:
            assert actor.slots[0, 36] == (296, 4, 0)
        print("Both original observers resumed the native family; initial sheep", len(sheep), flush=True)


def observe(port, actor, string, colors, creative=False, kind=91, feed_only=False, interrupt=None):
    assert all(0 <= c < 16 for c in colors)
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
            peer.status_events = []
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x+.5, 4., z+3.5)
        parents = []

        def interact(eid):
            px, py, pz = actor.mobs[eid][1]
            actor.move(px/32-1.5, py/32, pz/32)
            actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, eid, 0))

        for offset, color in enumerate(colors):
            old = set(actor.mobs)
            actor.select(383, damage=kind)
            actor.use((x+2+offset, 3, z), 1, 383, damage=kind)
            actor.wait(lambda: any(eid not in old and m[0] == kind
                                  for eid, m in actor.mobs.items()))
            eid = next(eid for eid, m in actor.mobs.items() if eid not in old and m[0] == kind)
            parents.append(eid)
            if kind == 91 and actor.mobs[eid][2][16][0] != color:
                actor.select(351, damage=15-color)
                interact(eid)
                actor.wait(lambda: actor.mobs[eid][2][16][0] == color)
        actor.select(296, count=5)
        actor.wait(lambda: actor.slots.get((0, 36)) == (296, 5, 0))
        if not creative:
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        began = time.monotonic()
        for eid in [parents[0]] * 2 if feed_only or interrupt else parents:
            interact(eid)
            actor.pump(.15)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        if feed_only or interrupt:
            expected = 5 if creative else 3
            actor.wait(lambda: actor.slots.get((0, 36)) == (296, expected, 0))
            print("Fed the same adult twice; wheat remaining", actor.slots[0, 36], flush=True)
            if interrupt == "hurt":
                actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, parents[0], 1))
                for peer in (actor, watcher):
                    peer.wait(lambda: peer.status.get(parents[0]) == 2)
                print("Both observers saw the fed adult take a hit", flush=True)
            elif interrupt == "expire":
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(lambda peer: peer.pump(31), [actor, watcher]))
                print("Both observers waited 31 seconds without feeding its neighbor", flush=True)
            return

        def offspring(peer):
            return [eid for eid, m in peer.mobs.items()
                    if m[0] == kind and eid not in parents and m[2][12][0] < 0]

        def watch(peer):
            peer.wait(lambda: offspring(peer), seconds=20)
            baby, = offspring(peer)
            return baby, (peer.entity, round(time.monotonic()-began, 3), peer.mobs[baby])

        with ThreadPoolExecutor(max_workers=2) as pool:
            (first, first_view), (second, second_view) = list(pool.map(watch, [actor, watcher]))
        print("Observer, seconds after feeding, offspring", first_view, second_view, flush=True)
        assert first == second
        expected = 5 if creative else 3
        actor.wait(lambda: actor.slots.get((0, 36)) == (296, expected, 0))
        actor.send(bytes([16]) + struct.pack(">h", 0))
        for eid in [*parents, first]:
            interact(eid)
        for peer in (actor, watcher):
            peer.pump(.3)
            assert all(5900 < peer.mobs[eid][2][12][0] <= 6000 for eid in parents)
            assert -24000 <= peer.mobs[first][2][12][0] < -23800
        assert actor.slots[0, 36] == (296, expected, 0)
        color = actor.mobs[first][2].get(16)
        if kind == 91:
            assert color[0] in colors
        print("Wheat remaining", actor.slots[0, 36], "Creative", creative,
              "offspring variant", color,
              "cooldown parents and offspring rejected further wheat", flush=True)
        print("Observer status events", actor.status_events, watcher.status_events,
              "experience orbs", actor.orbs, watcher.orbs, flush=True)
        with closing(type(actor)(port, "Visitor")) as visitor:
            actor.send(bytes([3]) + string("/tp Visitor QA"))
            # The operator remains entitled to the command in Survival mode.
            visitor.wait(lambda: first in visitor.mobs)
            assert visitor.mobs[first][0] == kind and visitor.mobs[first][2][12][0] < 0
            assert all(visitor.mobs[eid][2][12][0] > 0 for eid in parents)
            print("Late visitor sees both parents on cooldown and the same offspring", first, flush=True)
