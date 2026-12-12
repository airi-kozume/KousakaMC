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
