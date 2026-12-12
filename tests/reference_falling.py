"""Watch the handoff from a block to a falling object and back."""

import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.wait(lambda: p.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        a.move(x + 0.5, 4, z + 0.5)
        b.move(x - 1.5, 4, z + 0.5)
        z += 2
        a.select(1)
        for y in range(3, 8):
            a.use((x, y, z), 1, 1)
        a.expect({(x, 8, z): (1, 0)})
        x += 1
        if mode in ("egg-use", "egg-dig", "egg-creative", "egg-builder"):
            a.select(122)
            a.use((x,3,z), 1, 122)
            for peer in a,b:
                peer.expect({(x,4,z):(122,0)})
                peer.watched_blocks.add((x,4,z))
            a.send(bytes([16,0,1]))
            if mode not in ("egg-creative", "egg-builder"):
                a.send(b"\x03" + string("/gamemode QA 0"))
                a.wait(lambda: a.mode == 0)
            if mode in ("egg-use", "egg-builder"):
                a.use((x,4,z), 1, -1)
            else:
                a.dig((x,4,z))
            for peer in a,b:
                peer.pump(1.5)
                moved = [k for k,v in peer.changes.items() if v[0] == 122]
                print(mode, (x,4,z), moved, peer.objects, peer.drops, flush=True)
                assert not peer.drops
                assert any(p == (x,4,z) and v == (0,0) for _,p,v in peer.block_events)
                assert len(moved) == int(mode != "egg-creative")
                if peer is a:
                    destination = moved
                else:
                    assert moved == destination
                if moved:
                    dx, dy, dz = moved[0]
                    assert abs(dx-x) <= 15 and abs(dz-z) <= 15 and 4 <= dy <= 11
                    assert all(v[0] == 74 for v in peer.objects.values())
            return
        if mode in ("torch", "slab", "water","egg-torch"):
            item = {"egg-torch":50, "torch": 50, "slab": 44, "water": 9}[mode]
            a.select(item)
            a.use((x, 3, z), 1, item)
            a.pump(0.3)
        if mode == "stack":
            a.use((x - 1, 8, z), 5, 1)
            a.select(12)
            a.use((x, 8, z), 1, 12)
            a.select(13)
            a.use((x, 9, z), 1, 13)
            a.expect({(x, 10, z): (13, 0)})
            a.dig((x, 8, z))
        else:
            item = 122 if mode.startswith("egg") else 13 if mode == "gravel" else 12
            a.select(item)
            a.use((x - 1, 8, z), 5, item)
        start = time.monotonic()
        if mode == "save":
            a.wait(lambda: bool(a.objects))
            print(a.objects, flush=True)
            return
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(1.8), (a, b)))
        for p in a, b:
            print(
                "base",
                x,
                z,
                "blocks",
                [p.block((x, y, z)) for y in range(4, 11)],
                "drops",
                p.drops,
                flush=True,
            )
            print(
                [
                    (
                        eid,
                        v,
                        p.object_velocities.get(eid),
                        p.entity_positions.get(eid),
                        round(p.object_times[eid] - start, 2),
                        round(p.destroyed.get(eid, 0) - start, 2),
                    )
                    for eid, v in p.objects.items()
                ],
                flush=True,
            )
        expected = [70, 71] if mode == "stack" else [71 if mode == "gravel" else 70]
        if mode.startswith("egg"):
            expected = [74]
            assert a.objects == b.objects
        for p in a, b:
            assert [v[0] for v in p.objects.values()] == expected
            for eid, (kind, data, pos, motion) in p.objects.items():
                assert data == 0 and motion is None and eid in p.destroyed
                assert p.object_velocities[eid] == (0, 0, 0)
            if mode in ("torch", "slab", "egg-torch"):
                assert any(v[0] == (item, 1, 0) for v in p.drops.values())
            else:
                assert p.block((x, 4, z)) == (12 if mode == "stack" else item, 0)
                if mode == "stack":
                    assert p.block((x, 5, z)) == (13, 0)


def resume(port, a, cage):
    x, _, z = cage
    with closing(type(a)(port, "Watcher")) as b:
        for p in a, b:
            p.pump(2)
            print(
                "column",
                [(y, p.block((x, y, z))) for y in (4, 5, 8, 21, 22, 23)],
                p.objects,
                p.drops,
                flush=True,
            )


def contacts(port, a):
    cells = [(2, 2), (3, 2), (6, 2), (8, 2), (2, 6), (4, 6), (4, 9), (6, 9)]
    base = {
        (x, 4, z): ((30 if i < 2 else 0 if i in (4, 5) else 12 + i % 2), 0)
        for i, (x, z) in enumerate(cells)
    }
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        for peer in a, b:
            peer.expect({(x, 7, z): (1, 0) for x, z in cells})
            peer.wait(lambda: len(peer.objects) == 5)
            peer.expect({(4, 4, 9): (9, 2), (6, 4, 9): (9, 4)})
        for x, z in cells:
            a.dig((x, 7, z))
        list(pool.map(lambda p: p.pump(3.0), (a, b)))
        for peer in a, b:
            peer.expect(base)
            objects = {
                pos: (eid, kind)
                for eid, (kind, _, pos, _) in peer.objects.items()
                if kind in (70, 71)
            }
            assert len(objects) == 8, objects
            for i, (x, z) in enumerate(cells):
                eid, kind = objects[(x * 32 + 16, 272, z * 32 + 16)]
                assert kind == 70 + i % 2
                assert (eid in peer.destroyed) == (i >= 2)
            throws = sorted(
                (stack, pos)
                for stack, pos, _ in peer.drops.values()
                if stack[0] in (12, 13)
            )
            print("Over boats", throws)
            assert throws == [
                ((12, 1, 0), (2.5, 5.0625, 6.5)),
                ((13, 1, 0), (4.5, 5.0625, 6.5)),
            ]
        with closing(type(a)(port, "Chief")) as c:
            c.expect(base)
            c.wait(lambda: len(c.objects) == 7 and len(c.drops) >= 6)
            suspended = sorted(
                (kind, pos)
                for kind, _, pos, _ in c.objects.values()
                if kind in (70, 71)
            )
            print("Suspended", suspended)
            assert [kind for kind, _ in suspended] == [70, 71]
            assert all(154 <= pos[1] <= 165 for _, pos in suspended)
            diamonds = sorted(
                pos for stack, pos, _ in c.drops.values() if stack[0] == 264
            )
            print("Deck and grass controls", diamonds)
            assert diamonds == [
                (2.5, 4.71875, 6.5),
                (4.5, 4.71875, 6.5),
                (10.5, 4.125, 2.5),
                (12.5, 4.125, 2.5),
            ]
        for i, (x, z) in enumerate(cells[:2]):
            a.dig((x, 4, z))
            base[x, 4, z] = (12 + i, 0)
            for peer in a, b:
                peer.expect(base)
