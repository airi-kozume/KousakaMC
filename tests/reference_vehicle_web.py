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


def rails(port, driver):
    endpoints = [
        (146, 144),
        (345, 139),
        (151, 144),
        (370, 144),
        (145, 144),
        (356, 144),
        (145, 144),
        (348, 139),
        (166, 139),
        (365, 144),
        (170, 139),
        (360, 144),
        (179, 139),
        (358, 144),
        (187, 139),
        (359, 144),
    ]
    with closing(type(driver)(port, "Watcher")) as watcher, ThreadPoolExecutor(
        2
    ) as pool:
        ids = markers(driver)
        assert ids == markers(watcher)
        list(pool.map(lambda p: p.pump(4.2), [driver, watcher]))
        elevated = driver.objects[ids[0]][2][1] > 300
        inclined = driver.block((4, 4, 0)) == (66, 2)
        landing = driver.block((5, 4, 0)) == (66, 1)
        if landing:
            endpoints = []
            for east in [197, 197, 198, 197, 197, 196, 195, 212]:
                endpoints.extend(((east, 139), (511 - east, 139)))
        if inclined:
            xs = [
                168,
                327,
                173,
                322,
                166,
                330,
                169,
                327,
                173,
                328,
                176,
                319,
                183,
                324,
                181,
                323,
            ]
            endpoints = [(x, 171 if i % 2 == 0 else 139) for i, x in enumerate(xs)]
        if elevated:
            endpoints = []
            for row, east in enumerate([177, 179, 179, 180, 180, 181, 181, 181]):
                y = 363 - 32 * row
                endpoints.extend(((east, y), (511 - east, y)))
        for peer in driver, watcher:
            if landing:
                assert peer.entity_positions[ids[0]][0] > 192
                assert peer.entity_positions[ids[-1]][0] < 320
                continue
            if inclined:
                for i in range(8):
                    assert peer.entity_positions[ids[2 * i]][1] >= 165
                    assert peer.entity_positions[ids[2 * i + 1]][1] < 145
                continue
            if elevated:
                assert peer.entity_positions[ids[0]][1] >= 360
                assert peer.entity_positions[ids[-1]][1] < 150
                continue
            for i in range(4):
                assert peer.entity_positions[ids[2 * i]][1] == 144
                assert peer.entity_positions[ids[2 * i + 8]][1] == 139
                assert peer.entity_positions[ids[2 * i + 9]][1] == 144
        with closing(type(driver)(port, "Chief")) as late:
            assert ids == markers(late)
            grid = [late.objects[i][2] for i in ids]
            print("Rail stops", grid)
            for i, (x, y) in enumerate(endpoints):
                assert grid[i] == (x, y, 16 + 64 * (i // 2)), (i, grid[i])
