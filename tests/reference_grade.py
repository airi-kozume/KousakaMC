"""Launch a cart up a grade or around a bend, then inspect its braking point."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from reference_gameplay import string


def trial(port, driver, observer, start, mode, place):
    x, y, z = start
    assert y == 4, "Use a fresh flat site such as --at 12 4 8"
    route = []
    turn = mode in ("boost-turn", "boost-bend")
    slope = mode in ("boost-hill", "boost-down", "boost-bend")
    step = -1 if mode == "boost-down" else 1
    if mode == "boost-down":
        y += 2
    for i in range(12):
        dx, dz = (5, i - 5) if turn and i >= 5 else (i, 0)
        h = step * min(max(i - 2, 0), 2) if slope else 0
        block = 27 if i < 5 or i >= 8 else 66
        route.append(((x + dx, y + h, z + dz), block))
    for (xx, yy, zz), block in route:
        driver.move(
            xx + 2.5 if zz != z else xx + 0.5, 4, zz + 0.5 if zz != z else zz - 2.5
        )
        for j in range(4, yy):
            place((xx, j, zz), 1)
        place((xx, yy, zz), block)
    for (xx, _, zz), _ in reversed(route):
        driver.move(
            xx + 2.5 if zz != z else xx + 0.5, 4, zz + 0.5 if zz != z else zz - 2.5
        )
    for j in range(4, y + 1):
        place((x - 1, j, z), 1)
    for j in range(4, y):
        place((x, j, z + 1), 1)
    lever = (x, y, z + 1)
    place(lever, 69)

    def snapshot():
        print("route", [observer.block(p) for p, _ in route], flush=True)

    snapshot()
    driver.select(328)
    driver.use(route[0][0], 1, 328)
    observer.wait(lambda: any(v[0] == 10 for v in observer.objects.values()))
    cart = next(i for i, v in observer.objects.items() if v[0] == 10)
    observer.trace_entity = cart
    driver.wait(lambda: cart in driver.objects)
    driver.select(280)
    driver.use(lever, 1, 280)
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p: p.pump(3.8), (driver, observer)))
    snapshot()
    print(
        "final",
        driver.entity_positions[cart],
        observer.entity_positions[cart],
        flush=True,
    )
    print("positions", [p for _, _, p in observer.movement_samples], flush=True)
    head = {
        "boost-turn": [9, 9, 9, 9, 9],
        "boost-hill": [9, 9, 10, 10, 9],
        "boost-down": [9, 9, 9, 11, 11],
        "boost-bend": [9, 9, 10, 10, 9],
    }[mode]
    metas = head + ([7] + [0] * 6 if turn else [1] * 7)
    stop = {
        "boost-turn": (560, 144, 372),
        "boost-hill": (659, 208, 272),
        "boost-down": (665, 144, 272),
        "boost-bend": (560, 208, 369),
    }[mode]
    expected = (stop[0] + 32 * (x - 12), stop[1], stop[2] + 32 * (z - 8))
    for peer in driver, observer:
        assert all(peer.block(p) == (kind, m) for (p, kind), m in zip(route, metas))
        assert all(
            abs(pos - target) < 4
            for pos, target in zip(peer.entity_positions[cart], expected)
        )
    with closing(type(driver)(port, "Chief")) as late:
        late.wait(lambda: late.position is not None)
        driver.send(b"\x03" + string("/tp Chief QA"))
        late.wait(lambda: cart in late.objects)
        print("late", late.objects[cart][2], flush=True)
        assert late.objects[cart][2] == expected
