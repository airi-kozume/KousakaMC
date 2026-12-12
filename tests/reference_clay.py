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
    if mode not in ("creative", "hand", "pick"):
        return colony(port, a, string, mode)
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


def colony(port, a, string, mode):
    import time
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x,z = a.position
        home = x+2,4,z
        alarm = mode in ("alarm", "remote", "quiet", "ten", "eleven")
        item, meta = {"stone":(1,0), "cobble":(4,0), "brick":(98,0),
                      "mossy":(98,1), "plank":(5,0)}.get(mode, (97,0))
        a.select(item, damage=meta)
        cells = [(x+2+i,4,z+j) for i,j in [(0,-1),(1,0),(0,1),(-1,0)]]
        if mode == "remote":
            cells = [(x-3,4,z)]
        if mode in ("ten","eleven"):
            for i in range(0,10,2):
                a.move(x+i+.5,4,z+.5)
                a.pump(.1)
            cells = [(x+2+(10 if mode=="ten" else 11),4,z)]
        for pos in cells:
            a.use((pos[0],3,pos[2]),1,item,meta)
        if not alarm:
            a.select(20)
            for pos in cells:
                a.use(pos,1,20)
            a.use((x+1,5,z),5,20)
        for peer in a,b:
            peer.expect({p:(item,meta) for p in cells})
            peer.watched_blocks.update(cells)
        if mode in ("ten","eleven"):
            for i in range(8,-1,-2):
                a.move(x+i+.5,4,z+.5)
                a.pump(.1)
            a.select(20)
            for pos in [(x+1,3,z),(x+3,3,z),(x+2,3,z+1),(x+2,3,z-1)]:
                a.use(pos,1,20)
                a.use((pos[0],4,pos[2]),1,20)
            a.use((x+1,5,z),5,20)
        a.select(383, damage=60)
        start=time.monotonic()
        a.use((home[0],3,home[2]),1,383,60)
        a.wait(lambda: any(v[0]==60 for v in a.mob_spawns.values()))
        first=next(k for k,v in a.mob_spawns.items() if v[0]==60)
        if mode in ("alarm","remote","ten","eleven"):
            a.send(bytes([16,0,1]))
            start=time.monotonic()
            a.send(b"\x07" + struct.pack(">iiB", a.entity, first, 1))
        if alarm or mode == "plank":
            a.pump(2.8)
        else:
            a.wait(lambda: first in a.destroyed, seconds=25)
            a.pump(.2)
        b.pump(.25)
        for peer in a,b:
            changes = [(round(t-start,2),p,v) for t,p,v in peer.block_events if p in cells]
            spawns = {i:v[1] for i,v in peer.mob_spawns.items() if v[0]==60}
            print(mode,peer.entity,home,changes,spawns, first in peer.destroyed,peer.status.get(first), flush=True)
            if mode in ("alarm","remote","ten"):
                assert peer.status.get(first)==2 and changes
                assert all(v == (0,0) for _,p,v in changes)
                assert len(spawns) == len(changes)+1
                if peer is a:
                    assert .75 < changes[0][0] < 2
            elif mode in ("quiet","plank","eleven"):
                assert not changes and first not in peer.destroyed
            else:
                assert first in peer.destroyed and len(changes)==1
                assert changes[0][2] == (97, {1:0,4:1,98:2}[item])
            state=(sorted((p,v) for _,p,v in changes),spawns)
            if peer is a:
                seen=state
            else:
                assert state == seen
