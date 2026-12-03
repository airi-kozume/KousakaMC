"""Observe vehicle entity packets and travel in a disposable 1.2.5 world."""

import struct


def measure(driver, witness, origin, trial, place, record):
    x, y, z = origin
    track = []
    for i in range(-1, 8):
        driver.move(x + i + 0.5, y, z + 2.5)
        dy = max(0, min(2, 2 - i)) if trial == "grade" else 0
        for h in range(dy):
            place((x + i, y + h, z), 1)
        cell = (x + i, y + dy, z)
        kind = (
            28
            if trial in ("cart", "ride") and i == 0
            else 27 if (trial == "brake" and i >= 2 or trial == "boost") else 66
        )
        place(cell, kind)
        track.append(cell)
    for i in (5, 2, 0):
        driver.move(x + i + 0.5, y, z + 2.5)
        driver.pump(0.06)
    item = {"chest-cart": 342, "furnace-cart": 343}.get(trial, 328)
    if trial == "boost":
        place((x - 2, y, z), 1)
        place((x - 1, y, z + 1), 69)
        driver.select(280)
        driver.use((x - 1, y, z + 1), 1, 280)
    start = track[0] if trial == "boost" else track[2] if trial == "grade" else track[1]
    witness.watched_blocks.add(start)
    driver.select(item)
    driver.use(start, 1, item)
    witness.wait(
        lambda: any(obj[0] in (10, 11, 12) for obj in witness.objects.values())
    )
    cart = next(e for e, obj in witness.objects.items() if obj[0] in (10, 11, 12))
    witness.trace_entity = cart
    driver.wait(lambda: cart in driver.objects)
    witness.pump(0.65)
    print(
        "created",
        item,
        witness.objects[cart],
        "settled",
        witness.entity_positions[cart],
        "metadata",
        witness.vehicle_metadata.get(cart),
        flush=True,
    )

    def use(peer, click):
        peer.send(bytes([7]) + struct.pack(">iiB", peer.entity, cart, click))

    if trial == "ride":
        before = len(driver.corrections)
        use(driver, 0)
        driver.pump(0.35)
        witness.pump(0.15)
        print(
            "mounted driver",
            driver.mounts,
            "corrections",
            driver.corrections[before:],
            "witness",
            witness.mounts,
            "flags",
            witness.flags.get(driver.entity),
            "rider position",
            witness.entity_positions.get(driver.entity),
            flush=True,
        )
        before = len(driver.corrections)
        witness.move(x + 1.5, y, z + 1.5)
        use(witness, 0)
        witness.pump(0.20)
        print("second user", witness.mounts, flush=True)
        use(driver, 0)
        driver.pump(0.3)
        witness.pump(0.15)
        print(
            "second click",
            driver.mounts,
            witness.mounts,
            "corrections",
            driver.corrections[before:],
            flush=True,
        )
    elif trial in ("push", "brake"):
        driver.move(x - 0.6, y, z + 0.5)
        for dx in (-0.4, -0.2, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4):
            driver.move(x + dx, y, z + 0.5)
            witness.pump(0.07)
        driver.move(x + 1.5, y, z + 2.0)
    elif trial == "chest-cart":
        use(driver, 0)
        driver.wait(lambda: driver.window is not None)
        print("container", driver.window, flush=True)
    elif trial == "furnace-cart":
        driver.select(263)
        use(driver, 0)
    witness.pump(2.0)
    print(
        "distance",
        witness.entity_positions.get(cart),
        "motion samples",
        witness.movement_samples,
        "velocity",
        witness.object_velocities.get(cart),
        "track",
        [witness.block(p) for p in track],
        flush=True,
    )
    if trial in ("cart", "ride"):
        driver.select(280)
        for hit in range(1, 9):
            use(driver, 1)
            witness.pump(0.12)
            print("strike", hit, witness.vehicle_metadata.get(cart), flush=True)
            if cart in witness.destroyed:
                break
        witness.pump(1.1)
        print(
            "after creative strike",
            cart in witness.destroyed,
            "drops",
            witness.drops,
            flush=True,
        )
        record("post-strike detector", [start])
        print(
            "detector changes",
            witness.block_events,
            "destroyed at",
            witness.destroyed.get(cart),
            flush=True,
        )
