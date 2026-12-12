"""Measure the number of loose clay entities per mined block."""

from contextlib import closing
import struct


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        pos = x + 3, 4, z
        a.select(82)
        a.use((x + 3, 3, z), 1, 82, 0)
        for peer in a, b:
            peer.expect({pos: (82, 0)})
        a.select(277)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        a.dig(pos)
        a.pump(0.35)
        a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
        for peer in a, b:
            peer.expect({pos: (0, 0)})
            peer.pump(0.35)
            drops = sorted(v[0] for v in peer.drops.values() if v[0][0] == 337)
            print("Clay", pos, drops, flush=True)
            assert drops == [(337, 1, 0)] * 4


def masonry(port, a, string, tool):
    import time

    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        cells = [(x + 3, 4, z + dz) for dz in (-2, -1, 0, 1, 2)]
        for (px, _, pz), item in zip(cells, (87, 45, 19, 330, 330)):
            a.select(item)
            a.use((px, 3, pz), 1, item)
        for peer in a, b:
            peer.wait(lambda: all((peer.block(p) or (-1,))[0] == bid
                                   for p, bid in zip(cells, (87,45,19,71,71))))
        if tool:
            a.select(tool, slot=37)
        a.send(bytes([16,0,1]))
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for n, pos in enumerate(cells):
            if n == 4:
                pos = pos[0], 5, pos[2]
            before = [set(peer.drops) for peer in (a, b)]
            started = time.monotonic()
            a.dig(pos)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            a.wait(lambda: a.block(pos) == (0, 0), seconds=31)
            elapsed = time.monotonic() - started
            b.expect({pos: (0, 0)})
            expected = (87, 45, 19, 330, 330)[n]
            wanted = [(expected, 1, 0)] if tool or n in (2, 4) else []
            for peer, old in zip((a, b), before):
                peer.pump(.25)
                found = [v for k, v in peer.drops.items() if k not in old]
                print(tool, n, pos, round(elapsed, 3), peer.entity, found, flush=True)
                assert [v[0] for v in found] == wanted
                if n >= 3:
                    assert peer.block(cells[n]) == (0, 0)
                    assert peer.block((pos[0], 5, pos[2])) == (0, 0)


def infested(port, a, string, mode, difficulty):
    import time

    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        cells = [(x + 3, 4, z + dz) for dz in (-2, 0, 2)]
        for damage, pos in enumerate(cells):
            a.select(97, damage=damage)
            a.use((pos[0], 3, pos[2]), 1, 97, damage)
            for peer in a, b:
                peer.expect({pos: (97, 0)})
        if mode == "pick":
            a.select(278, slot=37)
        a.send(bytes([16,0,1]))
        if mode != "creative":
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)
        for n, pos in enumerate(cells, 1):
            started = time.monotonic()
            a.dig(pos)
            if mode != "creative":
                a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            a.expect({pos: (0, 0)})
            elapsed = time.monotonic() - started
            b.expect({pos: (0, 0)})
            for peer in a, b:
                peer.pump(.15)
                fish = {k:v[1] for k,v in peer.mob_spawns.items() if v[0] == 60}
                print(mode, pos, round(elapsed,3), peer.entity, fish, peer.drops, flush=True)
                assert len(fish) == n and not peer.drops
                assert (pos[0]*32+16, 128, pos[2]*32+16) in fish.values()
                if difficulty == 0:
                    peer.wait(lambda: all(e in peer.destroyed for e in fish))
                if peer is a:
                    seen = fish
                else:
                    assert seen == fish
