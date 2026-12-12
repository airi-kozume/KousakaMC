"""Compare giant jungle shapes visible to two protocol-29 observers."""

from collections import Counter


def canopy(actors, root):
    x, y, z = root

    def sample(peer):
        region = {}
        for dy in range(35):
            for dx in range(-8, 10):
                for dz in range(-8, 10):
                    cell = peer.block((x + dx, y + dy, z + dz))
                    if cell and cell[0] in (17, 18) and cell[1] & 3 == 3:
                        region[dx, dy, dz] = cell
        return region

    for peer in actors:
        peer.pump(0.35)
    tree, view = map(sample, actors)
    assert tree == view, list(set(tree.items()) ^ set(view.items()))[:10]
    wood = {p for p, v in tree.items() if v[0] == 17}
    leaves = {p for p, v in tree.items() if v[0] == 18}
    heights = [
        sum((i, dy, j) in wood for dy in range(35)) for i in (0, 1) for j in (0, 1)
    ]
    h = heights[0]
    branches = sorted(
        (i, j - h, k) for i, j, k in wood if i not in (0, 1) or k not in (0, 1)
    )
    layers = Counter(j - h for _, j, _ in leaves)
    print(
        "Both saw heights",
        heights,
        "branches",
        branches,
        "leaf layers",
        layers,
        flush=True,
    )
    assert heights[1:] == [h - 1] * 3
    assert max(layers) == 0 and layers[-2] > layers[-1] > layers[0]
    if branches:
        assert max(j for _, j, _ in branches) in (-3, -4, -5, -6)


def blocked(actors, root, string):
    player, observer = actors
    x, y, z = root
    player.send(bytes([3]) + string("/gamemode QA 1"))
    player.wait(lambda: player.mode == 1)
    player.move(x - 1.5, 4.0, z + 0.5)
    corrections = len(observer.corrections)
    player.send(bytes([3]) + string("/tp Watcher QA"))
    observer.wait(
        lambda: len(observer.corrections) > corrections
        and observer.block((x, y, z)) is not None
    )
    player.select(4)
    for dy in (-1, 0, 1):
        player.use((x - 1, y + dy, z + 1), 1, 4)
    player.use((x - 1, y + 2, z + 1), 5, 4)
    roof = x, y + 2, z + 1
    player.expect({roof: (4, 0)})
    player.select(6, damage=3)
    square = {(x + i, y, z + j): (6, 3) for i in (0, 1) for j in (0, 1)}
    for px, _, pz in square:
        player.use((px, y - 1, pz), 1, 6, 3)
    player.expect(square)
    player.select(351, damage=15)
    player.send(bytes([3]) + string("/gamemode QA 0"))
    player.wait(lambda: player.mode == 0)
    player.use((x + 1, y, z + 1), 1, 351, 15)
    player.wait(lambda: player.slots.get((0, 36)) is None)
    for peer in player, observer:
        peer.pump(0.45)
        print(
            "Blocked square",
            [peer.block(p) for p in square],
            peer.block(roof),
            flush=True,
        )
        assert all(peer.block(p) == (6, 3) for p in square)
        assert peer.block(roof) == (4, 0)
