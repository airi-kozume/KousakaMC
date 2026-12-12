"""Head-on cart arrivals on level track and opposing grades."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def compare(port, driver):
    def markers(peer):
        peer.wait(lambda: len(peer.objects) == 16)
        return sorted(
            peer.objects, key=lambda i: (peer.objects[i][2][2], peer.objects[i][2][0])
        )

    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        ids = markers(driver)
        assert ids == markers(witness)
        driver.wait(lambda: driver.block((7, 4, 0)) is not None)
        mirrored = driver.block((8, 4, 0)) == (66, 3)
        grade = mirrored or driver.block((7, 4, 0)) == (66, 2)
        list(pool.map(lambda p: p.pump(4.2), (driver, witness)))
        for peer in driver, witness:
            assert not peer.destroyed.keys() & set(ids)
            assert all(
                peer.entity_positions[i][0] != peer.objects[i][2][0] for i in ids
            )
        with closing(type(driver)(port, "Chief")) as late:
            assert ids == markers(late)
            points = [(x, y, z) for _, _, (x, y, z), _ in late.objects.values()]
            print("Meetings", points)
            if mirrored:
                points = [(511 - x, y, z) for x, y, z in points]
            points.sort(key=lambda v: (v[2], v[0]))
            target = (
                [
                    94,
                    166,
                    94,
                    169,
                    81,
                    119,
                    131,
                    363,
                    93,
                    138,
                    147,
                    364,
                    219,
                    247,
                    146,
                    266,
                ]
                if grade
                else [
                    179,
                    298,
                    277,
                    402,
                    178,
                    300,
                    149,
                    273,
                    93,
                    168,
                    241,
                    365,
                    219,
                    293,
                    146,
                    254,
                ]
            )
            for i, (x, y, z) in enumerate(points):
                assert z == 16 + 64 * (i // 2)
                tolerance = 0 if i == 15 else 22 if grade and i == 6 else 11
                assert abs(x - target[i]) <= tolerance, (i, x, y, z)
                if not grade or i not in (7, 11, 13, 15):
                    assert y == 144
                elif i != 13:
                    assert y == 176


def off_track(port, driver, course):
    import struct

    stack = course != "free"
    riding = course in ("offset", "stacked", "deck")
    deck = course == "deck"
    offset = course == "offset"

    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        for peer in driver, witness:
            peer.wait(lambda: len(peer.objects) == 16 and peer.position is not None)
        if stack:
            upper = next(
                k for k, v in driver.objects.items() if v[2][2] == 208 and v[2][1] > 180
            )
            toggle = bytes([7]) + struct.pack(">iiB", driver.entity, upper, 0)
            if riding:
                driver.send(toggle)
                driver.wait(lambda: (driver.entity, upper) in driver.mounts)
            driver.dig((7, 7, 6))
        list(pool.map(lambda p: p.pump(3.0 if offset else 2.0), (driver, witness)))
        for peer in driver, witness:
            assert not peer.destroyed.keys() & driver.objects.keys()
            if stack:
                assert peer.entity_positions[upper][1] in (
                    range(136, 143)
                    if offset
                    else range(155, 162) if deck else range(158, 165)
                )
        with closing(type(driver)(port, "Chief")) as late:
            late.wait(lambda: len(late.objects) == 16)
            assert (
                late.objects.keys() == driver.objects.keys() == witness.objects.keys()
            )
            points = sorted((z, x, y) for _, _, (x, y, z), _ in late.objects.values())
            xs = (
                [
                    224,
                    224,
                    224,
                    224,
                    224,
                    224,
                    224,
                    224,
                    224,
                    255,
                    221,
                    261,
                    224,
                    224,
                    224,
                    224,
                ]
                if stack
                else [
                    220,
                    260,
                    223,
                    263,
                    233,
                    273,
                    244,
                    287,
                    239,
                    279,
                    233,
                    274,
                    234,
                    273,
                    222,
                    261,
                ]
            )
            if deck:
                xs[10:12] = [224, 255]
            if offset:
                xs[6:8] = [195, 243]
            if course == "offset-empty":
                xs[7] = 232
            print("Off-track", points, flush=True)
            for i, (z, x, y) in enumerate(points):
                assert z == 16 + 64 * (i // 2)
                assert x == xs[i]
                if deck:
                    assert y == (158 if i % 2 else 137)
                    continue
                assert y == (
                    161
                    if stack and i % 2 == 1 and i != 11 and not (offset and i == 7)
                    else 139
                )
        if riding:
            driver.send(toggle)
            driver.wait(lambda: (driver.entity, -1) in driver.mounts)
            driver.pump(0.2)
            assert (
                abs(
                    driver.corrections[-1][2]
                    - (4.7 if offset else 5.3 if deck else 5.4)
                )
                < 1e-5
            )


def mixed(port, driver, boat_first):
    from collections import Counter

    carts = (
        [240, 243, 243, 272, 276, 276, 252, 265]
        if boat_first
        else [246, 225, 229, 232, 249, 249, 225, 225]
    )
    boats = (
        [246, 0, 0, 0, 0, 0, 0, 225] if boat_first else [240, 0, 0, 272, 0, 0, 265, 0]
    )
    broken = boats.count(0)

    def survivors(peer):
        peer.wait(lambda: len(peer.drops) >= 5 * broken)
        counts = Counter(drop[0] for drop in peer.drops.values())
        assert counts == {(5, 1, 0): 3 * broken, (280, 1, 0): 2 * broken}, counts
        return peer.objects.keys() - peer.destroyed.keys()

    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        list(pool.map(lambda p: p.pump(2.0), (driver, witness)))
        ids = survivors(driver)
        assert len(ids) == 16 - broken and ids == survivors(witness)
        with closing(type(driver)(port, "Chief")) as late:
            late.pump(0.7)
            assert ids == survivors(late)
            observed = sorted(
                (kind, z, x, y) for kind, _, (x, y, z), _ in late.objects.values()
            )
            print("Mixed pairs", observed, flush=True)
            for kind, z, x, y in observed:
                row = (z - 16) // 64
                assert z == 16 + 64 * row
                if kind == 1:
                    assert (x, y) == (boats[row], 137)
                else:
                    assert kind == 10 and y == 139
                    # The original moving carts sometimes stop early among fresh debris.
                    if boat_first and row in (1, 2):
                        assert carts[row] <= x <= carts[row] + 13
                    elif boat_first and row == 6:
                        assert carts[row] <= x <= carts[row] + 7
                    elif not boat_first and row in (4, 5):
                        assert carts[row] - 13 <= x <= carts[row]
                    else:
                        assert x == carts[row]


def bend(port, driver):
    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        for peer in driver, witness:
            peer.wait(lambda: len(peer.objects) == 16)
        driver.wait(lambda: driver.block((3, 4, 0)) is not None)
        mirror = driver.block((3, 4, 0)) == (66, 6)
        list(pool.map(lambda p: p.pump(4.5), (driver, witness)))
        for peer in driver, witness:
            assert not peer.destroyed.keys() & driver.objects.keys()
            # A braked cart may already be at its stop when the observer joins.
            moving = [
                i
                for i in peer.objects
                if peer.entity_positions[i] != peer.objects[i][2]
            ]
            assert len(moving) >= 8, moving
        with closing(type(driver)(port, "Chief")) as late:
            late.wait(lambda: len(late.objects) == 16)
            assert (
                driver.objects.keys() == witness.objects.keys() == late.objects.keys()
            )
            cells = []
            for _, _, (x, y, z), _ in late.objects.values():
                assert y == 144
                lane = z // 128 * 2 + x // 256
                cells.append((lane, 255 - x % 256 if mirror else x % 256, z % 128))
            cells.sort()
            print("Bends", mirror, cells, flush=True)
            endpoints = [
                (63, 16),
                (144, 68),
                (63, 16),
                (144, 69),
                (50, 16),
                (93, 16),
                (60, 16),
                (119, 16),
                (48, 16),
                (114, 16),
                (56, 16),
                (119, 16),
                (112, 16),
                (144, 64),
                (62, 16),
                (118, 16),
            ]
            for i, (row, x, z) in enumerate(cells):
                assert row == i // 2
                target_x, target_z = endpoints[i]
                tolerance = 9 if i in (7, 9, 11, 15) else 2
                assert abs(x - target_x) <= tolerance and abs(z - target_z) <= 2, (
                    i,
                    x,
                    z,
                )
