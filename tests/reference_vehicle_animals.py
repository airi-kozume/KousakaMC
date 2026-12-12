"""Mob contact with boats and rail vehicles on a clean protocol-29 server."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def traffic(port, driver, boat):
    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        list(pool.map(lambda p: p.pump(1.6), (driver, witness)))
        with closing(type(driver)(port, "Chief")) as late:
            late.pump(0.6)
            positions = sorted(
                (z // 64, x) for _, _, (x, _, z), _ in late.objects.values()
            )
            print("Livestock", positions, flush=True)
            for peer in driver, witness, late:
                assert (
                    peer.objects.keys() - peer.destroyed.keys() == late.objects.keys()
                )
                assert Counter(m[0] for m in peer.mobs.values()) == {
                    90: 4,
                    91: 1,
                    92: 1,
                }
                assert all(not (m[2][0][0] & 4) for m in peer.mobs.values())
                assert not peer.mounts
                if boat:
                    assert Counter(v[0] for v in peer.drops.values()) == {
                        (5, 1, 0): 9,
                        (280, 1, 0): 6,
                    }
            if boat:
                assert [i for i, _ in positions] == [0, 1, 2, 3, 7]
                assert positions[-1][1] >= 244
            else:
                assert len(positions) == 8
                for row, x in positions:
                    if row == 1:
                        assert x == 224
                    elif row == 7:
                        assert x >= 360
                    else:
                        assert x < 224
