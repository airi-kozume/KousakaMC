"""Measure spruce clearance and the full foliage profile with two 1.2.5 clients."""

from contextlib import closing


def sample(peer, root):
    x, y, z = root
    tree = {}
    for dy in range(12):
        for dx in range(-3, 4):
            for dz in range(-3, 4):
                cell = peer.block((x + dx, y + dy, z + dz))
                if cell[0] in (17, 18):
                    tree[dx, dy, dz] = cell
    return tree


def inspect(tree):
    wood = {p for p, (block, _) in tree.items() if block == 17}
    height = len(wood)
    assert wood == {(0, y, 0) for y in range(height)}
    foliage = set(tree) - wood
    top = max(y for _, y, _ in foliage)
    base = min(y for _, y, _ in foliage)
    assert 6 <= top <= 9 and top - height in (0, 1, 2)
    assert base in (1, 2)
    profile = []
    for dy in range(top, base - 1, -1):
        layer = {(x, z) for x, y, z in tree if y == dy}
        radius = max(max(abs(x), abs(z)) for x, z in layer)
        assert len(layer) == [1, 5, 21, 45][radius]
        profile.append(radius)
    assert profile[:2] in ([0, 1], [1, 0])
    print("Spruce trunk", height, "top", top, "profile", profile, flush=True)


def trial(port, player, string):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    with closing(type(player)(port, "Watcher")) as observer:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        for i, (distance, high) in enumerate(
            ((1, 6), (2, 6), (3, 6), (4, 6), (2, 5), (3, 5), (0, 0))
        ):
            rx = x + 2 + i * 18
            for dx in range(-12 if i else 0, 1, 6):
                player.move(rx + dx - 1.5, 4.0, z + 2.5)
                observer.move(rx + dx + 0.5, 4.0, z - 2.5)
            obstacle = (rx, high, z + distance)
            if high:
                player.select(4)
                for y in range(3, high):
                    player.use((rx, y, z + distance), 1, 4)
                player.expect({obstacle: (4, 0)})
            player.select(6, damage=1)
            site = (rx, 4, z)
            player.use((rx, 3, z), 1, 6, 1)
            observer.expect({site: (6, 1)})
            player.select(351, damage=15)
            player.use(site, 1, 351, 15)
            for peer in player, observer:
                peer.pump(0.35)
                if high:
                    assert peer.block(obstacle) == (4, 0)
            if player.block(site) != observer.block(site):
                print(
                    "Waiting for both views",
                    site,
                    player.block(site),
                    observer.block(site),
                    flush=True,
                )
                for peer in player, observer:
                    peer.pump(0.65)
            assert player.block(site) == observer.block(site), (
                site,
                player.block(site),
                observer.block(site),
            )
            grew = player.block(site) == (17, 1)
            print("Stone distance", distance, "top", high, "grew", grew, flush=True)
            if high == 6 and distance <= 2:
                assert not grew
            if distance in (0, 4):
                assert grew
            if grew:
                tree = sample(player, site)
                assert tree == sample(observer, site)
                inspect(tree)
