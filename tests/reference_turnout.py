"""A rising stem meets uphill and downhill branches in four orientations."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def observe(port, a):
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        for p in a, b:
            p.wait(lambda: len(p.objects) == 4 and p.block((5, 5, 3)) is not None)
        list(pool.map(lambda p: p.pump(2.5), (a, b)))
        # The starting arm has an ordinary rail instead of a brake.
        if a.block((5, 6, 1))[0] == 66:
            expected = [(83, 144, 112), (428, 144, 112), (176, 144, 436), (336, 144, 436)]
        elif a.block((5, 4, 5))[0] == 66:
            expected = [(176, 208, 60), (336, 208, 60), (84, 144, 368), (427, 144, 368)]
        else:
            expected = [(176, 208, 63), (336, 208, 63), (176, 144, 428), (336, 144, 428)]
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: len(c.objects) == 4)
            for p in a, b, c:
                assert p.objects.keys() == c.objects.keys()
                assert not p.destroyed.keys() & c.objects.keys()
                print("Tracked", sorted((i, p.entity_positions[i]) for i in p.objects))
            assert sorted(v[2] for v in c.objects.values()) == sorted(expected)


def powered(port, a, up):
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        for p in a, b:
            p.wait(lambda: p.block((7, 5, 8)) is not None and p.objects)
            assert p.block((7, 5, 8)) == (66, 7)
        if up:
            a.use((8, 5, 8), 1, -1)
            b.wait(lambda: b.block((7, 5, 8)) == (66, 8))
        a.use((1, 4, 9), 1, -1)
        list(pool.map(lambda p: p.pump(3.5), (a, b)))
        stop = (240, 208, 203) if up else (240, 144, 344)
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: c.block((7, 5, 8)) is not None and c.objects)
            cart, = c.objects
            for p in a, b, c:
                for x, meta in enumerate((9, 10, 9, 11, 9, 10), 1):
                    assert p.block((x, 5 if x == 3 else 4, 8)) == (27, meta)
                assert p.block((7, 5, 8)) == (66, 8 if up else 7)
                pos = p.entity_positions[cart]
                assert all(abs(u - v) < 4 for u, v in zip(pos, stop)), pos
                print("Uphill" if up else "Downhill", pos)
            assert c.objects[cart][2] == stop


def tracking(port, a):
    """Compare two different launch phases and an observer arriving after braking."""
    a.wait(lambda: len(a.objects) == 4)
    cart = min(a.objects)
    a.trace_entity = cart
    a.pump(.25)
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(3) as pool:
        b.wait(lambda: cart in b.objects)
        b.trace_entity = cart
        list(pool.map(lambda p: p.pump(2.5), (a, b)))
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: cart in c.objects)
            c.trace_entity = cart
            stop = c.objects[cart][2]
            assert stop == (176, 208, 63)
            for peer in a, b, c:
                print("Spawn", peer.objects[cart][2], "tracked", peer.entity_positions[cart],
                      "updates", [(op, pos) for _, op, pos in peer.movement_samples], flush=True)

            def correction(peer):
                peer.wait(lambda: any(op == 34 and pos == stop
                                      for _, op, pos in peer.movement_samples), seconds=28)
                return peer.time, peer.entity_positions[cart]

            result = list(pool.map(correction, (a, b, c)))
            print("Absolute corrections at latest reported day ticks", result, flush=True)
            assert all(pos == stop for _, pos in result)
