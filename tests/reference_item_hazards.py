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
                    if stack[0] == 264 and int(pos[2]) == 12 and eid not in peer.destroyed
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
