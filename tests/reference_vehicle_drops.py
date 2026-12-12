"""Loose stacks and XP block a moving vehicle on flat ground and track."""

import struct
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def compare(port, driver, case):
    with closing(type(driver)(port, "Watcher")) as watcher, ThreadPoolExecutor(
        2
    ) as pool:
        if case == "drop":
            for peer in driver, watcher:
                peer.wait(lambda: len(peer.objects) == 8 and len(peer.drops) == 8)
            cart = next(i for i, v in driver.objects.items() if v[2][2] == 208)
            item = next(i for i, v in driver.drops.items() if v[1][2] == 6.5)
            toggle = bytes([7]) + struct.pack(">iiB", driver.entity, cart, 0)
            driver.send(toggle)
            driver.wait(lambda: (driver.entity, cart) in driver.mounts)
            driver.dig((7, 7, 6))
            for peer in driver, watcher:
                peer.wait(lambda: peer.taken.get(item) == driver.entity)
        list(pool.map(lambda p: p.pump(2.0), (driver, watcher)))
        expected = {
            "rail": [389, 224, 229, 234, 239, 245, 255, 332],
            "boat": [249, 0, 0, 0, 0, 245, 249, 249],
            "moving": [249, 224, 229, 234, 242, 249, 249, 249],
            "drop": [224] * 8,
            "flat": [249, 224, 229, 234, 239, 245, 249, 249],
        }[case]
        count = sum(bool(n) for n in expected)
        with closing(type(driver)(port, "Chief")) as late:
            late.pump(0.75)
            for peer in driver, watcher, late:
                ids = peer.objects.keys() - peer.destroyed.keys()
                assert len(ids) == count and ids == late.objects.keys(), (
                    ids,
                    count,
                    late.objects,
                    peer.destroyed,
                )
                orbs = 4 if case in ("rail", "boat", "flat") else 0
                assert len(peer.orbs) == orbs
                seen = Counter(v[0] for v in peer.drops.values())
                assert seen[(264, 1, 0)] == 8 - orbs - int(
                    peer is late and case == "drop"
                )
                assert seen[(5, 1, 0)] == 3 * (8 - count)
                assert seen[(280, 1, 0)] == 2 * (8 - count)
            markers = sorted((z, x, y) for _, _, (x, y, z), _ in late.objects.values())
            print(case, markers, flush=True)
            for z, x, y in markers:
                row = (z - 16) // 64
                tolerance = 2 if case == "rail" and row == 0 else 0
                assert abs(x - expected[row]) <= tolerance
                height = (
                    147
                    if case == "drop" and row in (0, 1, 2, 4)
                    else {"rail": 144, "boat": 137}.get(case, 139)
                )
                assert y == height
        if case == "drop":
            driver.send(toggle)
            driver.wait(lambda: (driver.entity, -1) in driver.mounts)
