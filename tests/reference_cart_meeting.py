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
