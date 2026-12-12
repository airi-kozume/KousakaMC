"""Two clients inspect vine faces and harvesting."""

from contextlib import closing
import struct
import time


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position

        def sample(label, p):
            a.pump(0.18)
            b.pump(0.12)
            print(label, p, a.block(p), b.block(p), flush=True)
            assert a.block(p) == b.block(p)
            return a.block(p)

        def place(target, face, item):
            a.select(item)
            a.use(target, face, item)

        post = x, 4, z - 3
        place((x, 3, z - 3), 1, 1)
        a.expect({post: (1, 0)})
        place((x + 2, 3, z), 1, 106)
        assert sample("Floor", (x + 2, 4, z)) == (0, 0)
        for face, (dx, dz) in enumerate([(0, -1), (0, 1), (-1, 0), (1, 0)], 2):
            p = x + dx, 4, z - 3 + dz
            place(post, face, 106)
            assert sample("Wall", p) == (106, [1, 4, 8, 2][face - 2])
        place((x + 1, 3, z - 2), 1, 1)
        place((x + 1, 4, z - 2), 4, 106)
        assert sample("Second face", (x, 4, z - 2)) == (106, 8)
        for i, support in enumerate([20, 44, 1, 18]):
            px, pz = x - 3 + i * 2, z + 2
            place((px, 3, pz), 1, support)
            a.pump(0.2)
            place((px, 4, pz), 3, 106)
            assert sample("Support " + str(support), (px, 4, pz + 1)) == ((106, 4) if support in (1, 18) else (0, 0))
        place((x - 2, 3, z), 1, 1)
        place((x - 2, 4, z), 1, 1)
        a.dig((x - 2, 4, z))
        a.expect({(x - 2, 4, z): (0, 0)})
        place((x - 2, 5, z), 0, 106)
        assert sample("Ceiling", (x - 2, 4, z)) == (0, 0)
        # Leave the lower vine hanging from its matching upper face.
        place(post, 1, 1)
        a.expect({(x, 5, z - 3): (1, 0)})
        place((x, 5, z - 3), 2, 106)
        upper = (x, 5, z - 4)
        lower = (x, 4, z - 4)
        assert sample("Upper", upper) == (106, 1)
        a.dig(post)
        a.expect({post: (0, 0)})
        assert sample("Hanging", lower) == (106, 1)
        assert sample("Other face", (x, 4, z - 2)) == (106, 8)
        a.dig(upper)
        assert sample("Released", lower) == (0, 0)
        a.select(359)
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        for label, px, slot in [("Shears", x + 1, 0), ("Hand", x + 3, 6)]:
            pos = px, 4, z + 3
            a.send(b"\x10" + struct.pack(">h", slot))
            start = time.monotonic()
            a.dig(pos)
            a.send(b"\x0e" + struct.pack(">BiBiB", 2, *pos, 1))
            b.expect({pos: (0, 0)})
            print(label, time.monotonic() - start, flush=True)
            a.expect({pos: (0, 0)})
            for peer in a, b:
                peer.pump(0.2)
                print(label, sorted(v[0] for v in peer.drops.values()), flush=True)
                assert [v[0] for v in peer.drops.values() if v[0][0] == 106] == [(106, 1, 0)]


def imported(port, a, prepare):
    """Check a two-face strand across X=16 before and after a native save."""
    lower = 16, 4, 6
    upper = 16, 5, 6
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)

        def inspect(label, blocks):
            for peer in a, b:
                peer.pump(0.3)
                observed = {p: peer.block(p) for p in blocks}
                print(label, observed, flush=True)
                assert observed == blocks

        if prepare:
            inspect("Imported", {lower: (106, 6), upper: (0, 0)})
            a.select(106)
            a.use((15, 5, 6), 5, 106)
            inspect("Attached", {lower: (106, 6), upper: (106, 2)})
            a.dig((15, 4, 6))
            inspect("Hanging", {lower: (106, 6), (14, 4, 6): (0, 0)})
        else:
            inspect("Reloaded", {lower: (106, 6), upper: (106, 2)})
            a.dig(upper)
            inspect("One wall", {lower: (106, 4), upper: (0, 0)})
            a.dig((16, 4, 5))
            inspect("No walls", {lower: (0, 0)})


def growth(port, a):
    from concurrent.futures import ThreadPoolExecutor

    def inspect(peer):
        peer.wait(lambda: peer.position is not None)
        peer.pump(18)
        hanging = set()
        for x in range(1, 31):
            for z in (2, 5, 8, 11, 14):
                for y in (6, 11, 16, 21, 26, 31):
                    p = (x, y, z)
                    cell = peer.block(p)
                    if x % 5 == 0:
                        assert cell == (1, 0), (p, cell)
                    elif cell[0] == 106:
                        hanging.add((p, cell[1]))
        print("New hanging strands", len(hanging), sorted(hanging)[:6], flush=True)
        return hanging

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(inspect, (a, b))
        assert first & second
        print(
            "Dual masks",
            sorted(mask for (_, y, _), mask in first & second if y >= 16),
            flush=True,
        )
        assert all(mask == 4 for (_, y, _), mask in first | second if y < 16)
        assert all(mask in (1, 4, 5) for (_, y, _), mask in first | second if y >= 16)
        assert any(y >= 16 for (_, y, _), _ in first & second)


def panels(port, a):
    from concurrent.futures import ThreadPoolExecutor
    from collections import Counter

    def inspect(peer):
        peer.wait(lambda: peer.position is not None)
        peer.pump(44)
        samples = set()
        for x in range(2, 31, 8):
            for z in [2, 12]:
                for y in [*range(7, 72, 4), *range(79, 215, 4)]:
                    assert peer.block((x, y, z)) == (106, 4), (x, y, z)
                    for dx, dy, dz in [
                        (-1, 0, 0),
                        (1, 0, 0),
                        (0, 1, 0),
                        (-1, 0, -1),
                        (1, 0, -1),
                    ]:
                        v = peer.block((x + dx, y + dy, z + dz))
                        if v[0] == 106:
                            samples.add((z != 12, dx, dy, dz, v[1], x, y, z))
        print("Panel", Counter(s[:5] for s in samples), flush=True)
        return samples

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(inspect, (a, b))
        print("Shared", Counter(s[:5] for s in first & second), flush=True)
        print(
            "Density",
            Counter((s[6] >= 79, s[6] >= 147, s[2]) for s in first & second),
            flush=True,
        )
        shared = first & second
        assert shared
        for panel, dx, dy, dz, mask, x, y, z in first | second:
            if dy and not panel and y < 211:
                continue
            if not dy:
                assert y < 147, (x, y, z)
            if panel:
                assert dz == 0 and mask == 4
            else:
                assert dz == -1 and mask == (8 if dx < 0 else 2)
