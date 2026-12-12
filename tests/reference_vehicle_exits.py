"""Measure ordinary and forced dismounts on the local Java reference."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import struct


def survey(port, driver):
    with closing(type(driver)(port, "Watcher")) as watcher, ThreadPoolExecutor(
        2
    ) as pool:
        for p in driver, watcher:
            p.wait(lambda: p.position is not None and len(p.objects) == 1)
        driver.wait(lambda: driver.block((2, 7, 2)) == (1, 0))
        vehicle = next(iter(driver.objects))
        boat = driver.objects[vehicle][0] == 1
        block = driver.block((2, 4, 2))[0]
        if not block:
            block = driver.block((2, 3, 2))[0]
        if block == 10:
            block = 11  # A neighboring update activates the same lava source.
        assert block in (2, 11, 51, 81)

        def toggle(board):
            count = len(driver.corrections)
            driver.send(bytes([7]) + struct.pack(">iiB", driver.entity, vehicle, 0))
            driver.wait(lambda: len(driver.corrections) > count)
            assert driver.mounts[-1] == (driver.entity, vehicle if board else -1)
            watcher.wait(lambda: bool(watcher.flags.get(driver.entity, 0) & 4) == board)

        toggle(True)
        toggle(False)
        manual = driver.corrections[-1]
        toggle(True)
        for p in driver, watcher:
            p.packet_trace = []
        if block == 2:
            for _ in range(8):
                watcher.send(
                    bytes([7]) + struct.pack(">iiB", watcher.entity, vehicle, 1)
                )
        else:
            driver.dig((2, 7, 2))

        def observe(p):
            p.wait(lambda: vehicle in p.destroyed)
            p.pump(0.3)
            assert not p.flags.get(driver.entity, 0) & 4

        list(pool.map(observe, (driver, watcher)))
        forced = driver.corrections[-1]
        print(
            "kind",
            driver.objects[vehicle][0],
            "block",
            block,
            "manual",
            manual,
            "forced",
            forced,
            "mounts",
            driver.mounts,
            "witness",
            watcher.mounts,
        )
        assert not watcher.mounts
        assert driver.mounts == [(driver.entity, vehicle), (driver.entity, -1)] * 2
        trace = driver.packet_trace
        assert trace.index(39) < trace.index(13) < trace.index(29)
        expected = {
            2: (8.6, 8.7),
            11: (4.0773231455377115, 3.7),
            51: (4.6, 4.7),
            81: (5.5375, 5.6375),
        }
        for pos, y in [
            (manual, 8.6 if boat else 8.7),
            (forced, expected[block][0 if boat else 1]),
        ]:
            assert all(abs(a - b) < 1e-5 for a, b in zip(pos, (2.5, y + 1.62, y, 2.5)))


def portal(port, driver):
    from time import monotonic

    with closing(type(driver)(port, "Watcher")) as watcher, ThreadPoolExecutor(
        2
    ) as pool:
        for peer in driver, watcher:
            peer.wait(
                lambda: len(peer.objects) == 1
                and peer.position is not None
                and peer.block((2, 4, 2)) is not None
            )
        vehicle = next(iter(driver.objects))
        tile = driver.block((2, 4, 2))[0]
        assert tile in (119, 90)
        end = tile == 119
        mount = bytes([7]) + struct.pack(">iiB", driver.entity, vehicle, 0)
        driver.send(mount)
        driver.wait(lambda: (driver.entity, vehicle) in driver.mounts)
        driver.vehicle_input = True
        driver.move(2.0, 4.7, 2.5)
        list(pool.map(lambda p: p.pump(1.3 if end else 5.2), (driver, watcher)))
        driver.vehicle_input = False
        assert driver.mounts == [(driver.entity, vehicle)]
        assert watcher.flags[driver.entity] & 4
        assert not driver.respawns and not watcher.respawns
        assert vehicle not in watcher.destroyed
        driver.send(mount)
        driver.wait(lambda: (driver.entity, -1) in driver.mounts)
        x, _, y, z = driver.corrections[-1]
        start = monotonic()
        driver.move(x, y, z)
        driver.wait(lambda: driver.respawns, seconds=16)
        elapsed = monotonic() - start
        assert driver.respawns[-1][0][0] == (1 if end else -1)
        if not end:
            assert elapsed > 3.4
        watcher.pump(0.4)
        assert not watcher.respawns and vehicle not in watcher.destroyed
        print(
            "Vehicle",
            driver.objects[vehicle][0],
            "portal",
            tile,
            "after dismount",
            round(elapsed, 2),
            "seconds",
        )
