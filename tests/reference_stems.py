"""Measure melon and pumpkin farming on an isolated original 1.2.5 server."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import struct
import time


def plant(player, observer, crops):
    player.select(292)
    for xx, yy, zz in crops:
        player.use((xx, yy - 1, zz), 1, 292)
    observer.wait(
        lambda: all((observer.block((xx, yy - 1, zz)) or (0,))[0] == 60 for xx, yy, zz in crops)
    )
    for stem, seed in [(104, 361), (105, 362)]:
        player.select(seed, count=64)
        for (xx, yy, zz), species in crops.items():
            if species == stem:
                player.use((xx, yy - 1, zz), 1, seed)
    observer.wait(lambda: all(observer.block(p)[0] == stem for p, stem in crops.items()))
    player.select(351, count=64, damage=15)


def stems(port, player, string):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    with closing(type(player)(port, "Watcher")) as observer:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        player.move(x + 0.5, 4.0, z + 0.5)
        player.select(326)
        player.dig((x, 3, z + 1))
        observer.expect({(x, 3, z + 1): (0, 0)})
        player.send(b"\x0d" + struct.pack(">ddddffB", x + 0.5, 4.0, 5.62, z + 0.5, 0.0, 65.0, 1))
        player.use((-1, 255, -1), 255, 326)
        observer.wait(lambda: observer.block((x, 3, z + 1))[0] in (8, 9))
        # Alternate mature stems and empty land with water nearby.
        crops = {
            (x + i, 4, z + j): 104 + (i % 2)
            for i in range(-3, 4)
            for j in range(-3, 4)
            if (i + j) % 2 == 0 and (i, j) != (0, 0)
        }
        player.select(292)
        for i in range(-3, 4):
            for j in range(-3, 4):
                if (i + j) % 2 and (i, j) != (0, 1):
                    player.use((x + i, 3, z + j), 1, 292)
        plant(player, observer, crops)
        for p in crops:
            player.use(p, 1, 351, 15)
        observer.expect({p: (species, 7) for p, species in crops.items()})
        print("All 24 stems reached stage 7 after one bone meal each", flush=True)
        player.select(351, count=3, damage=15)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        plots = [(x + i, 4, z + j) for i in range(-4, 5) for j in range(-4, 5) if (i + j) % 2]
        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=2) as pool:
            while time.monotonic() - start < 300:
                list(pool.map(lambda p: p.pump(3), [player, observer]))
                fruit = {p: observer.block(p) for p in plots if observer.block(p)[0] in (86, 103)}
                if fruit:
                    print(
                        "Fruits",
                        round(time.monotonic() - start),
                        [(p, v, observer.block((p[0], 3, p[2]))) for p, v in fruit.items()],
                        flush=True,
                    )
                    if {v[0] for v in fruit.values()} == {86, 103}:
                        break
        assert {v[0] for v in fruit.values()} == {86, 103}
        player.expect(fruit)
        for p in fruit:
            player.dig(p)
            time.sleep(1.7)
            player.send(b"\x0e" + struct.pack(">BiBiB", 2, *p, 1))
            observer.expect({p: (0, 0)})
        for p in crops:
            player.dig(p)
            observer.expect({p: (0, 0)})
        observer.pump(0.3)
        print("Drops", [v[0] for v in observer.drops.values()], flush=True)


def harvest(port, player, string, tool):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    with closing(type(player)(port, "Watcher")) as observer:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        player.move(x + 0.5, 4.0, z + 0.5)
        recipes(player, x, z)
        player.pump(0.5)
        crops = {
            (x + i, 4, z + j): 104 + (i % 2)
            for i in range(-3, 4)
            for j in range(-3, 3)
            if (i, j) != (0, 0)
        }
        plant(player, observer, crops)
        for p in crops:
            if p[2] < z:
                player.use(p, 1, 351, 15)
        observer.expect({p: (species, 7) for p, species in crops.items() if p[2] < z})
        fruits = [(x + i, 4, z + 3) for i in range(-3, 4)]
        for i, p in enumerate(fruits):
            item = 86 if i % 2 else 103
            player.select(item)
            player.use((p[0], 3, p[2]), 1, item)
            observer.wait(lambda: observer.block(p)[0] == item)
        player.select(351, count=3, damage=15)
        player.select(279, slot=37)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.use(next(iter(crops)), 1, 351, 15)
        player.wait(lambda: player.slots.get((0, 36)) == (351, 2, 15))
        print("Survival spent one bone meal on a mature stem", flush=True)
        for p in crops:
            player.dig(p)
            observer.expect({p: (0, 0)})
        observer.pump(0.4)
        print(
            "Seed drops by stage",
            {m: [v[0][0] for v in observer.drops.values() if (v[1][2] < z) == (m == 7)] for m in (0, 7)},
            flush=True,
        )
        if tool == "axe":
            player.send(b"\x10" + struct.pack(">h", 1))
        for p in fruits:
            started = time.monotonic()
            player.dig(p)
            time.sleep(0.2)
            player.send(b"\x0e" + struct.pack(">BiBiB", 2, *p, 1))
            observer.expect({p: (0, 0)})
            elapsed = time.monotonic() - started
            observer.pump(0.2)
            drops = [
                v[0] for v in observer.drops.values() if v[1][0] // 1 == p[0] and v[1][2] // 1 == p[2]
            ]
            print("Fruit", p, tool, round(elapsed, 2), drops, flush=True)
            if fruits.index(p) % 2:
                assert drops == [(86, 1, 0)]
            else:
                assert 3 <= len(drops) <= 7 and set(drops) == {(360, 1, 0)}


def recipes(player, x, z):
    bench = (x, 4, z - 1)
    player.select(58)
    player.use((x, 3, z - 1), 1, 58)
    player.expect({bench: (58, 0)})
    player.select(86, count=1)
    player.select(360, slot=37, count=1)
    player.select(360, slot=38, count=9)
    player.use(bench, 1, 86)
    player.wait(lambda: player.window is not None)
    w = player.window[0]
    player.wait(lambda: player.slots.get((w, 39)) == (360, 9, 0))
    seq = 0
    for slot, item, count, result in [
        (37, 86, 1, (361, 4, 0)),
        (38, 360, 1, (362, 1, 0)),
        (39, 360, 9, (103, 1, 0)),
    ]:
        seq += 1
        player.click(w, slot, seq, (item, count, 0))
        for cell in range(1, count + 1):
            seq += 1
            player.click(w, cell, seq, None, True)
        seq += 1
        player.click(w, 0, seq, result)
        seq += 1
        player.click(w, slot, seq, None)
        print("Recipe", item, count, "produced", result, flush=True)
    player.send(bytes([0x65, w]))
    player.dig(bench)
    player.expect({bench: (0, 0)})


def fire_plots(port, player, string):
    """Observe two mirrored crop rows and two wool controls beside fire."""
    player.wait(lambda: player.position is not None)
    x, z = player.position
    with closing(type(player)(port, "Watcher")) as observer:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        player.move(x + 0.5, 4.0, z + 0.5)
        player.pump(0.5)
        stage = {}
        stems = {}
        flames = []
        targets = {}
        for row in (-1, 1):
            for dx, block in enumerate((104, 105, 86, 103, 104, 105, 35), -3):
                xx = x + dx
                zz = z + 3 * row
                stage[xx, 4, z + 2 * row] = 87
                flames.append((xx, 5, z + 2 * row))
                stage[xx, 4, zz] = 3 if block in (104, 105) else 1
                if block in (104, 105):
                    stems[xx, 5, zz] = block
                else:
                    stage[xx, 5, zz] = block
                targets[xx, 5, zz] = block
        for (xx, yy, zz), bid in stage.items():
            player.select(bid)
            player.use((xx, yy - 1, zz), 1, bid)
        observer.wait(lambda: all((observer.block(p) or (0,))[0] == bid for p, bid in stage.items()))
        plant(player, observer, stems)
        for p in stems:
            player.use(p, 1, 351, 15)
        for peer in (player, observer):
            peer.expect({p: (bid, 7) for p, bid in stems.items()})
            peer.watched_blocks.update(targets)
        player.select(259)
        for xx, yy, zz in flames:
            player.use((xx, yy - 1, zz), 1, 259)
        for peer in (player, observer):
            peer.wait(lambda: all(peer.block(p)[0] == 51 for p in flames))
        print("Lit", flames, "beside", targets, flush=True)
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(65), [player, observer]))
        for peer in (player, observer):
            print("After 65s", [(bid, peer.block(p)) for p, bid in targets.items()], flush=True)
            assert all(peer.block(p)[0] == 51 for p in flames)
            assert all(peer.block(p)[0] == bid for p, bid in targets.items() if bid != 35)
            assert any(peer.block(p)[0] != 35 for p, bid in targets.items() if bid == 35)
