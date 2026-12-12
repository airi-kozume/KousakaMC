"""Observe vehicle entity packets and travel in a disposable 1.2.5 world."""

import struct
import time


def resume_engine(driver, witness, origin, trial):
    x, y, z = origin
    for peer in (driver, witness):
        peer.move(x + 2.5, y, z + 2.5)
        peer.wait(lambda: any(obj[0] == 12 for obj in peer.objects.values()))
    cart = next(i for i, obj in witness.objects.items() if obj[0] == 12)
    witness.trace_entity = cart
    initial = witness.objects[cart][2]
    started = time.monotonic()
    witness.pump(3.5)
    print(
        "reloaded engine",
        initial,
        witness.entity_positions[cart],
        witness.vehicle_metadata.get(cart),
        flush=True,
    )
    if trial == "engine-burnout":
        witness.wait(
            lambda: witness.vehicle_metadata.get(cart, {}).get(16) == (0,), 190
        )
        print(
            "observed extinguishing after",
            time.monotonic() - started,
            witness.entity_positions[cart],
            flush=True,
        )
    elif trial == "engine-resume":
        assert witness.entity_positions[cart][0] > initial[0] + 32
    elif trial == "engine-relight":
        current = witness.entity_positions[cart][0] / 32.0
        driver.move(current - 1.5, y, z + 2.0)
        driver.select(263, count=7)
        click = bytes([7]) + struct.pack(">iiB", driver.entity, cart, 0)
        for _ in range(6):
            driver.send(click)
        driver.pump(0.3)
        witness.pump(0.15)
        print(
            "six coal after wrapped save",
            driver.slots.get((0, 36)),
            witness.vehicle_metadata.get(cart),
            flush=True,
        )
        assert (witness.vehicle_metadata.get(cart) or {}).get(16) != (1,)
        driver.send(click)
        witness.wait(lambda: witness.vehicle_metadata.get(cart, {}).get(16) == (1,))
        driver.pump(0.2)
        print(
            "seventh piece",
            driver.slots.get((0, 36)),
            witness.vehicle_metadata[cart],
            flush=True,
        )


def locomotive(driver, witness, origin, trial, place):
    """Compare fuel, heading, runtime metadata and the saved Type 2 record."""
    from reference_gameplay import string

    x, y, z = origin
    for offset in range(-4, 16):
        driver.move(x + offset + 0.5, y, z + 2.5)
        place((x + offset, y, z), 1 if offset in (-4, 15) else 66)
    for offset in range(12, -1, -3):
        driver.move(x + offset + 0.5, y, z + 2.5)
        driver.pump(0.10)
    driver.move(x - 1.5, y, z + 2.5)
    witness.move(x + 0.5, y, z - 2.5)
    driver.select(343)
    driver.use((x, y, z), 1, 343)
    witness.wait(lambda: any(obj[0] == 12 for obj in witness.objects.values()))
    cart = next(i for i, obj in witness.objects.items() if obj[0] == 12)
    witness.trace_entity = cart
    driver.wait(lambda: cart in driver.objects)

    def click(attack=False):
        driver.send(bytes([7]) + struct.pack(">iiB", driver.entity, cart, attack))

    driver.select(280)
    click()
    witness.pump(0.7)
    print(
        "without fuel",
        witness.entity_positions[cart],
        witness.vehicle_metadata.get(cart),
        flush=True,
    )
    driver.select(
        263, count=16 if trial == "engine-stack" else 3, damage=int(trial == "charcoal")
    )
    if trial != "engine-creative":
        driver.send(bytes([3]) + string("/gamemode QA 0"))
        driver.wait(lambda: driver.mode == 0)
    for _ in range(12 if trial == "engine-stack" else 1):
        click()
    witness.pump(0.65)
    driver.pump(0.15)
    print(
        "first coal",
        driver.slots.get((0, 36)),
        witness.entity_positions[cart],
        witness.vehicle_metadata.get(cart),
        flush=True,
    )
    if trial == "engine-reverse":
        current = witness.entity_positions[cart][0] / 32.0
        driver.move(current + 2.5, y, z + 1.5)
        click()
        witness.pump(1.2)
        driver.pump(0.15)
        print(
            "opposite approach",
            driver.slots.get((0, 36)),
            witness.entity_positions[cart],
            flush=True,
        )
    if trial == "engine-dismantle":
        current = witness.entity_positions[cart][0] / 32.0
        driver.move(current + 1.5, y, z + 1.5)
        for _ in range(8):
            click(True)
        witness.wait(lambda: cart in witness.destroyed)
        witness.pump(0.4)
        print("dismantled locomotive", witness.drops, flush=True)
    print("engine travel", witness.movement_samples, flush=True)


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

    if trial.startswith("shove"):
        from reference_shove import run
        run(driver, witness, cart, x + .5, y, z + .5, trial)
        return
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
