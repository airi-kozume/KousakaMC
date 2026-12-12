"""Direct and alternate torch mounts with a second protocol observer."""
from contextlib import closing


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        post = x, 4, z + 2
        floor = x, 3, z + 2
        top = x, 5, z + 2
        east = x + 1, 4, z + 2
        west = x - 1, 4, z + 2

        def place(p, face, item):
            a.select(item)
            a.use(p, face, item)

        def dig(p):
            a.dig(p)
            a.expect({p: (0, 0)})

        def check(positions):
            a.pump(0.18)
            b.pump(0.10)
            state = [a.block(p) for p in positions]
            assert state == [b.block(p) for p in positions]
            return state

        def ceiling():
            place(floor, 1, 1)
            a.expect({post: (1, 0)})
            place(post, 1, 1)
            a.expect({top: (1, 0)})
            dig(post)

        if mode == "plates":
            for item, block in [(70, 70), (72, 72), (331, 55), (356, 93)]:
                for support in (85, 113, 89, 46, 1):
                    place(floor, 1, support)
                    a.expect({post: (support, 0)})
                    place(post, 1, item)
                    state = check([top])
                    print("Support", support, item, state, flush=True)
                    valid = (support == 1 or (support == 85 and block in (70, 72))
                             or (support == 89 and block == 55))
                    assert state[0][0] == (block if valid else 0)
                    old = set(b.drops)
                    dig(post)
                    assert check([top]) == [(0, 0)]
                    drops = {i for i in set(b.drops) - old if b.drops[i][0] == (item, 1, 0)}
                    assert len(drops) == int(valid)
                    assert all(a.drops[i] == b.drops[i] for i in drops)
            return

        if mode == "switches":
            # Three walls and the floor are valid alternate mounts. The
            # player clicks the west wall and both peers inspect the center.
            for dx, dz in [(1, 0), (0, 1), (0, -1)]:
                place((x + dx, 3, z + 2 + dz), 1, 1)
                a.expect({(x + dx, 4, z + 2 + dz): (1, 0)})
            for block in (89, 46, 20, 113, 85, 86, 1):
                place((x - 1, 3, z + 2), 1, block)
                a.wait(lambda: a.block(west)[0] == block)
                for item in (69, 77):
                    place(west, 5, item)
                    state = check([post])
                    print("Switch", block, item, state, flush=True)
                    assert state == [(item, 1) if block in (1, 86) else (0, 0)]
                    if state[0][0]:
                        dig(post)
                dig(west)
            return

        if mode == "priority":
            ceiling()
            walls = [west, east, (x, 4, z + 1), (x, 4, z + 3)]
            for p in walls:
                place((p[0], 3, p[2]), 1, 1)
                a.expect({p: (1, 0)})

            def mount(p, side, expected):
                place(p, side, 50)
                state = check([post])
                print("Mount", p, side, state, flush=True)
                assert state == [(50, expected) if expected else (0, 0)]
                if expected:
                    dig(post)

            mount(floor, 1, 5)
            for i, p in enumerate(walls):
                mount(p, 5 - i, i + 1)
            for i, p in enumerate(walls):
                mount(top, 0, i + 1)
                dig(p)
            mount(top, 0, 5)
            dig(floor)
            mount(top, 0, 0)
            return

        dig((x + 1, 3, z + 2))
        for torch in [50, 76]:
            blocks = [1, 85, 113, 20, 102, 101, 44, 53, 18, 79, 89, 103, 86, 80, 35, 5]
            if mode == "upper":
                blocks = [44, 53, 67, 108, 109, 114]
            for block in blocks:
                if mode == "upper":
                    ceiling()
                    place(top, 0, block)
                    a.wait(lambda: a.block(post)[0] == block)
                    dig(top)
                else:
                    place(floor, 1, block)
                    a.wait(lambda: a.block(post)[0] == block)
                place(post, 1, torch)
                place(post, 5, torch)
                place(post, 4, torch)
                before = check([post, top, east, west])
                old = set(b.drops)
                dig(post)
                after = check([post, top, east, west])
                drops = [d[0] for i, d in b.drops.items() if i not in old and d[0][0] == torch]
                print(torch, block, before, after, drops, flush=True)
                side = block in (1, 103, 86, 80, 35, 5)
                upright = side or block in (85, 113, 20) or (mode == "upper" and block != 44)
                assert before[1:] == [
                    (torch, 5) if upright else (0, 0),
                    (torch, 1) if side else (0, 0),
                    (torch, 2 if side else 5),
                ]
                assert after == [(0, 0)] * 3 + [(0, 0) if side else (torch, 5)]
                assert len(drops) == 2 * int(side) + int(upright)
                if not side:
                    dig(west)
