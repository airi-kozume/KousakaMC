"""Record the removal times of native diamond drops over several landing surfaces."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from time import monotonic


def run(port, a):
    start = monotonic()

    def watch(peer):
        peer.wait(lambda: peer.position is not None)
        while monotonic() - start < 8:
            peer.pump(0.2)
            if peer is a:
                locations = {
                    int(pos[0]): peer.entity_positions[eid][1]
                    for eid, (stack, pos, _) in peer.drops.items()
                    if stack[0] == 264
                    and int(pos[2]) == 12
                    and eid not in peer.destroyed
                }
                print(round(monotonic() - start, 2), locations, flush=True)
        return {
            (int(pos[0]), int(pos[2])): (
                round(peer.destroyed[eid] - start, 2) if eid in peer.destroyed else None
            )
            for eid, (stack, pos, _) in peer.drops.items()
            if stack[0] == 264
        }

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            for result in pool.map(watch, (a, b)):
                print("Observed", sorted(result.items()), flush=True)

                assert len(result) == 20
                for (x, z), removed in result.items():
                    assert (removed is None) == (x in (2, 14)), (x, z, removed)
                assert 2.6 < result[5, 12] - result[5, 3] < 3.4
                assert 1.2 < result[8, 12] - result[8, 3] < 1.9


def slide(port, a):
    def follow(peer):
        peer.wait(lambda: len(peer.drops) == 4)

        def lanes():
            return sorted(
                (z, x, y)
                for eid in peer.drops
                for x, y, z in [peer.entity_positions[eid]]
            )

        for _ in range(9):
            peer.pump(1)
            if peer is a:
                print(lanes(), flush=True)
        return lanes()

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(follow, (a, b))
        print("Slide", first, second, flush=True)
        with closing(type(a)(port, "Builder")) as late:
            late.wait(lambda: len(late.drops) == 4)
            print(
                "Rest",
                sorted(
                    (z, x, y)
                    for x, y, z in late.entity_positions.values()
                    if z in (144, 240, 336, 432)
                ),
                flush=True,
            )
            expected = [
                (144, 111, 132),
                (240, 94, 128),
                (336, 403, 132),
                (432, 90, 128),
            ]
            assert (
                sorted(
                    (z, x, y)
                    for eid in late.drops
                    for x, y, z in [late.entity_positions[eid]]
                )
                == expected
            )


def overlap(port, a):
    def stacks(peer):
        peer.wait(lambda: peer.position is not None)
        peer.pump(4)
        result = sorted(
            (s[1], eid, peer.entity_positions[eid])
            for eid, (s, _, _) in peer.drops.items()
            if eid not in peer.destroyed
        )
        print("Remaining", result, flush=True)
        return result

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(stacks, (a, b))
        with closing(type(a)(port, "Builder")) as late:
            third = stacks(late)
            for sample in (first, second, third):
                assert [n for n, _, _ in sample] == [1, 2, 3, 4, 40, 50]
                assert [eid for _, eid, _ in sample] == [eid for _, eid, _ in first]
            a.move(2.5, 4.0, 6.5)
            for _, eid, _ in first[:2]:
                for peer in (a, b, late):
                    peer.wait(lambda: eid in peer.taken)
                    assert peer.taken[eid] == a.entity
            a.wait(lambda: (264, 3, 0) in a.slots.values())
            print(
                "Two distinct collections produced one three-diamond stack", flush=True
            )


def lava(port, a):
    def trace(peer):
        peer.wait(lambda: len(peer.drops) == 20)
        eid = next(
            e
            for e, (_, pos, _) in peer.drops.items()
            if int(pos[0]) == 11 and int(pos[2]) == 12
        )
        samples = []
        start = monotonic()
        while monotonic() - start < 5 and eid not in peer.destroyed:
            peer.packet()
            velocity = peer.object_velocities.pop(eid, None)
            if velocity and velocity[1] > 0:
                samples.append(velocity)
        print("Lava impulse", eid, samples, flush=True)
        assert samples and samples[0][1] == 1568
        return eid, samples[0]

    with closing(type(a)(port, "Watcher")) as b:
        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(trace, (a, b))
        assert first == second
