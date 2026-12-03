"""Survey precipitation and the movement of the ice edge using two protocol-29 clients."""

import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor


def survey(angler, watcher):
    def observe(peer):
        peer.wait(lambda: peer.block((60, 3, 25)) is not None, seconds=20)
        watched = {(x, y, z) for x in range(64) for z in range(32) for y in (3, 4, 7)}
        peer.watched_blocks.update(watched)
        deadline = time.monotonic() + 140
        while time.monotonic() < deadline:
            peer.packet()
        for cx, name in [(0, "ice plains"), (1, "taiga"), (2, "plains"), (3, "desert")]:

            def section(xs, y, zs):
                return dict(
                    Counter(peer.block((cx * 16 + x, y, z)) for x in xs for z in zs)
                )

            fields = {
                "grass": section(range(1, 15), 4, range(1, 7)),
                "pond": section(range(1, 9), 3, range(8, 15)),
                "under glass": section(range(9, 15), 3, range(8, 15)),
                "on glass": section(range(9, 15), 7, range(8, 15)),
                "on pond": section(range(1, 9), 4, range(8, 15)),
                "water row": section(range(1, 15), 3, [25]),
                "warm strip": {z: section(range(1, 15), 4, [z]) for z in range(24, 32)},
                "materials": {z: section(range(1, 15), 4, [z]) for z in range(17, 24)},
            }
            print("Winter surfaces", peer.entity, name, fields, flush=True)
        ice = [
            (round(t, 3), p)
            for t, p, v in peer.block_events
            if v[0] == 79 and p[1] == 3
        ]
        snow = [(round(t, 3), p, v[1]) for t, p, v in peer.block_events if v[0] == 78]
        print("Freezing sequence", peer.entity, ice, flush=True)
        print("Snow sequence", peer.entity, snow, flush=True)
        return {p for _, p in ice}, {p for _, p, _ in snow}

    with ThreadPoolExecutor(max_workers=2) as readers:
        a, b = list(readers.map(observe, (angler, watcher)))
    print(
        "Independent observers shared",
        len(a[0] & b[0]),
        "new ice cells and",
        len(a[1] & b[1]),
        "new snow cells",
        flush=True,
    )


def reopen(angler, watcher):
    for player in (angler, watcher):
        player.wait(lambda: player.block((11, 3, 8)) is not None, seconds=25)
        assert player.block((10, 3, 8)) == (79, 0)
        assert player.block((10, 6, 8)) == (0, 0)
        assert player.block((11, 3, 8)) in ((8, 0), (9, 0))
        assert player.block((11, 6, 8)) == (20, 0)
    snow = next((x, 4, z) for x in range(7, 14) for z in range(4, 9)
                if all(p.block((x, 4, z)) == (78, 0) for p in (angler, watcher)))
    angler.move(snow[0] + .5, 4.125, snow[2] + 1.5)
    angler.dig(snow)
    for player in (angler, watcher):
        player.expect({snow: (0, 0)})
    print("Both original clients recovered the ice under the roof opening, liquid under glass and a snow layer they removed at",snow,flush=True)
