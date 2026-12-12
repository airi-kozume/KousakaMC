"""Observe independent views of a small firebreak on an isolated flat save."""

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
        if mode == "charge":
            return charge(peers, x, z, string)
        if mode == "ages":
            return ages(peers, x, z, port, string)
        if mode == "music":
            return music(peers, x, z + 1)
        if mode == "height":
            return height(peers, x, z)
        if mode in ("materials", "tnt"):
            return materials(peers, x, z, mode)
        stage = {}
        for dz in (-1, 1):
            for dx in range(-3, 4):
                # One row of fuel at flame height, stone footings throughout.
                stage[x + dx, 4, z + 3 * dz] = 1
                stage[x + dx, 5, z + 3 * dz] = (
                    (25 if dz == -1 else 1) if mode == "controls" else (35 if dz == -1 else 5)
                )
                stage[x + dx, 4, z + 2 * dz] = 87 if dz == -1 else 1
        for block in dict.fromkeys(stage.values()):
            actor.select(block)
            for (bx, by, bz), bid in stage.items():
                if bid == block:
                    actor.use((bx, by - 1, bz), 1, block)
        for peer in peers:
            peer.expect({p: (bid, 0) for p, bid in stage.items()})
            peer.watched_blocks.update(stage)
            peer.watch_fires = True
        if mode == "rain":
            actor.send(b"\x03" + string("/toggledownfall"))
            for peer in peers:
                peer.wait(lambda: (1, 0) in peer.reasons, seconds=16)
        actor.select(259)
        sources = {(x + dx, 5, z + dz) for dx in range(-3, 4, 2) for dz in (-2, 2)}
        for bx, by, bz in sorted(sources):
            actor.use((bx, by - 1, bz), 1, 259)
        for peer in peers:
            peer.expect({p: (51, 0) for p in sources})
        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(40), peers))
        for peer in peers:
            extra = [
                (round(t - start, 2), (a - x, b, c - z), meta)
                for t, (a, b, c), (bid, meta) in peer.block_events
                if (a, b, c) not in sources and bid == 51
            ]
            print("Secondary fires", peer.entity, extra, flush=True)
            for dz in (-1, 1):
                fuel = [peer.block((x + dx, 5, z + 3 * dz)) for dx in range(-3, 4)]
                fires = [peer.block((x + dx, 5, z + 2 * dz)) for dx in range(-3, 4, 2)]
                print("Final", peer.entity, dz, fuel, fires, flush=True)
                if dz == -1:
                    assert all(bid == 51 for bid, _ in fires)
                elif mode == "rain":
                    assert all(bid == 0 for bid, _ in fires)
                if mode == "controls":
                    assert all(bid == (25 if dz == -1 else 1) for bid, _ in fuel)
            if mode == "dry":
                assert extra
            if mode == "controls":
                assert not extra


def materials(peers, x, z, mode):
    actor, watcher = peers
    choices = (5, 17, 18, 35, 47, 53, 85, 107, 25, 58, 84, 20, 1, 45)
    stage = {}
    targets = {}
    for i, block in enumerate(choices):
        dz = -1 if i < 7 else 1
        bx = x - 3 + i % 7
        if mode == "tnt" and (dz < 0 or bx != x):
            continue
        base = (bx, 4, z + 2 * dz)
        target = (bx, 5, z + 3 * dz)
        stage[base] = 87
        stage[bx, 4, z + 3 * dz] = 1
        targets[target] = 46 if mode == "tnt" else block
    for p, block in (stage | targets).items():
        actor.select(block)
        actor.use((p[0], p[1] - 1, p[2]), 1, block)
    for peer in peers:
        peer.wait(
            lambda: all(
                peer.block(p) and peer.block(p)[0] == bid for p, bid in (stage | targets).items()
            )
        )
        peer.watched_blocks.update(targets)
    actor.select(259)
    for p, bid in stage.items():
        if bid == 87:
            actor.use(p, 1, 259)
    if mode == "tnt":
        for peer in peers:
            peer.wait(lambda: any(ob[0] == 50 for ob in peer.objects.values()), seconds=30)
        now = time.monotonic()
        watcher.wait(lambda: watcher.explosions, seconds=8)
        print("TNT ignited, seconds to blast", round(time.monotonic() - now, 2), flush=True)
        return
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p: p.pump(65), peers))
    for peer in peers:
        print(
            "Fuel trials", peer.entity, [(bid, peer.block(p)) for p, bid in targets.items()], flush=True
        )


def height(peers, x, z):
    actor, watcher = peers
    points = [(x + dx, z + dz, 10 if dz > 0 else 11) for dx in range(-2, 3) for dz in (-2, 2)]
    actor.select(87)
    for bx, bz, _ in points:
        actor.use((bx, 3, bz), 1, 87)
    actor.select(1)
    actor.use((x, 3, z + 1), 1, 1)
    actor.use((x, 4, z + 1), 1, 1)
    watcher.expect({(x, 5, z + 1): (1, 0)})
    actor.move(x + 0.5, 6.0, z + 1.5)
    for dz in (2, -2):
        actor.move(x + 0.5, 6.0, z + dz / 2 + 0.5)
        for bx, bz, y in points:
            if bz != z + dz:
                continue
            actor.select(1)
            for by in range(4, y - 1):
                actor.use((bx, by, bz), 1, 1)
            actor.select(35)
            actor.use((bx, y - 1, bz), 1, 35)
            watcher.expect({(bx, y, bz): (35, 0)})
            for by in range(5, y):
                actor.dig((bx, by, bz))
            watcher.expect({(bx, by, bz): (0, 0) for by in range(5, y)})
    actor.move(x + 0.5, 4.0, z + 0.5)
    actor.select(259)
    for peer in peers:
        peer.watch_fires = True
    for bx, bz, _ in points:
        actor.use((bx, 4, bz), 1, 259)
    for peer in peers:
        peer.expect({(bx, 5, bz): (51, 0) for bx, bz, _ in points})
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p: p.pump(90), peers))
    for peer in peers:
        print(
            "Height",
            peer.entity,
            [(y, peer.block((bx, y, bz))) for bx, bz, y in points],
            "secondary",
            [
                (a - x, b, c - z, m)
                for _, (a, b, c), (bid, m) in peer.block_events
                if bid == 51 and b > 5
            ],
            flush=True,
        )


def music(peers, x, z):
    actor, watcher = peers
    actor.move(x + 0.5, 4.0, z - 1.5)
    watcher.move(x + 2.5, 4.0, z - 1.5)
    note = x, 5, z
    west, east = (x - 1, 5, z), (x + 1, 5, z)
    base, fuel = (x, 4, z + 1), (x, 5, z + 2)
    for p, block in ((note, 25), (west, 69), (east, 69), (fuel, 35)):
        actor.select(1)
        actor.use((p[0], 3, p[2]), 1, 1)
        actor.select(block)
        actor.use((p[0], 4, p[2]), 1, block)
        watcher.wait(lambda: watcher.block(p) and watcher.block(p)[0] == block)
    actor.select(87)
    actor.use((x, 3, z + 1), 1, 87)
    watcher.expect({base: (87, 0)})
    actor.select(280)
    actor.use(note, 1, 280)

    def check(count):
        for peer in peers:
            peer.pump(0.25)
            seen = [a[2:] for a in peer.block_actions if a[1] == note]
            print("Heard", peer.entity, seen, flush=True)
            assert seen == [(1, 1)] * count
            assert peer.block(note)[0] == 25

    check(1)
    actor.use(west, 1, 280)
    check(2)
    actor.select(259)
    actor.use(base, 1, 259)
    watcher.expect({(x, 5, z + 1): (51, 0)})
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p: p.wait(lambda: p.block(fuel)[0] != 35, seconds=80), peers))
    check(2)
    actor.select(280)
    for switch, n in [(east, 2), (west, 2), (east, 2), (west, 3)]:
        actor.use(switch, 1, 280)
        check(n)


def ages(peers, x, z, port, string):
    """Collect the live packets and the independently transmitted fresh column snapshots."""
    actor, watcher = peers
    floors = {
        bid: [(x + dx, 4, z + dz * sign) for dx in range(-3, 4) for dz in (2, 3)]
        for bid, sign in ((1, -1), (87, 1))
    }
    for bid, row in floors.items():
        actor.select(bid)
        for bx, _, bz in row:
            actor.use((bx, 3, bz), 1, bid)
        watcher.expect({p: (bid, 0) for p in row})
    flames = {bid: [(bx, 5, bz) for bx, _, bz in row] for bid, row in floors.items()}
    for peer in peers:
        peer.watch_fires = True
    actor.select(259)
    for row in floors.values():
        for base in row:
            actor.use(base, 1, 259)
    for peer in peers:
        peer.expect({p: (51, 0) for row in flames.values() for p in row})
    start = time.monotonic()

    def sample(peer):
        def age(p):
            bid, m = peer.block(p)
            return m if bid == 51 else -1

        return [[age(p) for p in row] for row in flames.values()]

    snapshots = []
    for i in range(1, 17):
        delay = max(0.1, start + 3 * i - time.monotonic())
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(delay), peers))
        with closing(type(actor)(port, f"Visitor{i}")) as late:
            late.wait(lambda: late.position is not None)
            actor.send(b"\x03" + string(f"/tp Visitor{i} QA"))
            late.wait(lambda: len(late.corrections) >= 2)
            late.wait(lambda: all(late.block(p) is not None for row in flames.values() for p in row))
            snapshots.append(sample(late))
            print(
                "Ages",
                round(time.monotonic() - start, 2),
                sample(late),
                "live",
                sample(watcher),
                flush=True,
            )
    assert any(age > 0 for stone, _ in snapshots for age in stone)
    assert all(age >= 0 for _, rack in snapshots for age in rack)
    assert any(age > 4 for age in snapshots[-1][1])
    assert -1 in snapshots[-1][0]
    for peer in peers:
        assert all(bid == 0 for t, _, (bid, _) in peer.block_events if t > start)
        print(
            "Changes",
            peer.entity,
            [
                (round(t - start, 2), (a - x, b, c - z), bid, m)
                for t, (a, b, c), (bid, m) in peer.block_events
                if t > start
            ],
            flush=True,
        )


def charge(peers, x, z, string):
    actor, _ = peers
    base = x + 3, 4, z
    top = x + 3, 5, z
    other = x - 3, 4, z
    for pos, block in [(base, 87), (other, 46)]:
        actor.select(block)
        actor.use((pos[0], 3, z), 1, block)
        for peer in peers:
            peer.expect({pos: (block, 0)})
    actor.select(385, count=8)
    actor.send(b"\x03" + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    for n, (pos, face) in enumerate([
        (base, 1), (base, 1), ((x + 3, 3, z), 1), (base, 3), (other, 1)
    ], 1):
        actor.use(pos, face, 385)
        actor.wait(lambda: actor.slots.get((0, 36)) == (385, 8 - n, 0))
        expected = {top: (51, 0), base: (87, 0)}
        if n >= 4:
            expected[x + 3, 4, z + 1] = (51, 0)
        if n == 5:
            expected[x - 3, 5, z] = (51, 0)
            expected[other] = (46, 0)
        for peer in peers:
            peer.expect(expected)
        print("Charge", pos, face, 8 - n, flush=True)
