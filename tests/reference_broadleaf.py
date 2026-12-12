"""Record paired snapshots of planted broadleaf trees on a disposable plain."""

from contextlib import closing
from collections import Counter


def sample(peer, root):
    x, y, z = root
    tree = {}
    for dy in range(22):
        for dx in range(-8, 10):
            for dz in range(-8, 10):
                cell = peer.block((x + dx, y + dy, z + dz))
                if cell and cell[0] in (17, 18, 106):
                    tree[dx, dy, dz] = cell
    return tree


def describe(tree, species):
    wood = {p for p, (block, _) in tree.items() if block == 17}
    foliage = set(tree) - wood
    height = sum(x == 0 and z == 0 for x, _, z in wood)
    assert all((0, y, 0) in wood for y in range(height))
    assert all(m & 7 == species and i in (17, 18) for i, m in tree.values())
    branches = sorted((x, y, z) for x, y, z in wood if x or z)
    layers = Counter(y for _, y, _ in foliage)
    top = max(layers)
    print(
        "Trunk",
        height,
        "branch logs",
        branches,
        "leaf layers",
        layers,
        "flags",
        Counter(tree.values()),
        flush=True,
    )
    assert layers[top] == 5
    if top == height:
        assert not branches and min(layers) == top - 3
    else:
        assert species == 0 and height < top and min(layers) <= top - 4
    return top > height


def trial(port, player, string, species):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    large = 0
    with closing(type(player)(port, "Watcher")) as observer:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        for i in range(32):
            rx = x + 2 + 18 * i
            for dx in range(-12 if i else 0, 1, 6):
                player.move(rx + dx - 1.5, 4.0, z + 0.5)
                observer.move(rx + dx + 0.5, 4.0, z - 2.5)
            player.select(6, damage=species)
            root = (rx, 4, z)
            player.use((rx, 3, z), 1, 6, species)
            player.expect({root: (6, species)})
            player.select(351, damage=15)
            player.use(root, 1, 351, 15)
            for peer in player, observer:
                peer.expect({root: (17, species)})
                peer.pump(0.2)
            tree = sample(player, root)
            view = sample(observer, root)
            assert tree == view, (
                root,
                list(set(tree.items()) ^ set(view.items()))[:15],
            )
            large += describe(tree, species)
    print("Larger crowns", large, "of 32", flush=True)
