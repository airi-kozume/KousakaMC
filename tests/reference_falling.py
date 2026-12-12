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
        if mode in ("torch", "slab", "water"):
            item = {"torch": 50, "slab": 44, "water": 9}[mode]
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
            item = 13 if mode == "gravel" else 12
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
        for p in a, b:
            assert [v[0] for v in p.objects.values()] == expected
            for eid, (kind, data, pos, motion) in p.objects.items():
                assert data == 0 and motion is None and eid in p.destroyed
                assert p.object_velocities[eid] == (0, 0, 0)
            if mode in ("torch", "slab"):
                assert any(v[0] == (12, 1, 0) for v in p.drops.values())
            else:
                assert p.block((x, 4, z)) == (13 if mode == "gravel" else 12, 0)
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
