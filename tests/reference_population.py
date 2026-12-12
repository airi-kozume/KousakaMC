"""Count monsters seen by both protocol observers after nightfall on a fresh flat world."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def census(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in (a, b):
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        a.send(b"\x03" + string("/time set 15500"))
        a.wait(lambda: 15500 <= a.time < 16000)
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p: p.pump(10), (a, b)))
        shared = {}
        for eid in a.mobs.keys() & b.mobs.keys():
            kind, pos, _ = a.mobs[eid]
            if kind < 90:
                assert b.mobs[eid][0] == kind
                shared[eid] = (kind, pos)
        assert shared
        print("Shared", Counter(k for k, _ in shared.values()), flush=True)
        print(
            "Endermen",
            [(eid, p) for eid, (k, p) in shared.items() if k == 58],
            flush=True,
        )
