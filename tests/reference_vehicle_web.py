"""Observe cobweb damping through native vehicle grids on the Java server."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def markers(peer):
    peer.wait(lambda: len(peer.objects) == 16)
    return sorted(
        peer.objects, key=lambda i: (peer.objects[i][2][2], peer.objects[i][2][0])
    )


def survey(port, driver):
    with closing(type(driver)(port, "Watcher")) as watcher, ThreadPoolExecutor(
        2
    ) as pool:
        ids = markers(driver)
        assert ids == markers(watcher)
        list(pool.map(lambda p: p.pump(4.2), [driver, watcher]))
        floor = 137 if driver.objects[ids[0]][0] == 1 else 139
        with closing(type(driver)(port, "Chief")) as late:
            assert ids == markers(late)
            grid = [late.objects[i][2] for i in ids]
            print("Cobweb course", grid, flush=True)
            for i, (x, y, z) in enumerate(grid):
                target = {0: 289, 1: 264, 2: 264, 4: 179, 5: 193, 8: 160, 9: 156}.get(i)
                if target is None:
                    assert y == floor, (i, x, y, z)
                else:
                    assert abs(target - y) <= 5, (i, x, y, z)
                if i >= 4 and i % 4 >= 2:
                    assert x == ({10: 344, 6: 351, 14: 351}.get(i, 479)), (i, x, y, z)
        web = (2, 5, 6)
        driver.expect({web: (30, 0)})
        driver.dig(web)
        for peer in driver, watcher:
            peer.expect({web: (0, 0)})
            peer.wait(lambda: peer.entity_positions[ids[4]][1] <= floor + 4)
        with closing(type(driver)(port, "After")) as after:
            assert ids == markers(after)
            assert after.objects[ids[4]][2][1] == floor
            assert after.objects[ids[5]][2][1] > 180
            print("Released", after.objects[ids[4]], "neighbor", after.objects[ids[5]])
