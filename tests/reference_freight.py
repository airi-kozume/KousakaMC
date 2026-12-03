"""Share a chest minecart on the period server and measure access in motion."""

import struct


def goods(driver, witness, origin, trial, place):
    x, y, z = origin
    if trial != "freight-resume":
        for offset in range(-1, 16):
            driver.move(x + offset + 0.5, y, z + 2.5)
            place(
                (x + offset, y, z),
                1 if offset in (-1, 15) else 27 if offset < 9 else 66,
            )
        for offset in (12, 9, 6, 3, 0):
            driver.move(x + offset + 0.5, y, z + 2.5)
            driver.pump(0.08)
        place((x, y, z + 1), 69)
        driver.select(342)
        driver.use((x, y, z), 1, 342)
    for peer in (driver, witness):
        peer.wait(lambda: any(o[0] == 11 for o in peer.objects.values()))
    cart = next(k for k, v in witness.objects.items() if v[0] == 11)
    witness.trace_entity = cart
    current = witness.entity_positions[cart][0] / 32
    driver.move(current - 0.5, y, z + 2.5)
    witness.move(current + 0.5, y, z - 2.5)

    def use(peer, attack=False):
        peer.send(bytes([7]) + struct.pack(">iiB", peer.entity, cart, attack))

    if trial != "freight-resume":
        driver.select(35, slot=37, count=45, damage=11)
    for peer in (driver, witness):
        use(peer)
        peer.wait(lambda: peer.window is not None)
        assert peer.window[1:] == (0, "container.minecart", 27)
    w, v = driver.window[0], witness.window[0]
    if trial == "freight-resume":
        witness.wait(lambda: witness.slots.get((v, 26)) == (35, 45, 11))
        print("both opened saved freight", witness.slots[v, 26], flush=True)
        return
    driver.wait(lambda: driver.slots.get((w, 55)) == (35, 45, 11))
    driver.click(w, 55, 1, (35, 45, 11))
    driver.click(w, 26, 2, None)
    witness.wait(lambda: witness.slots.get((v, 26)) == (35, 45, 11))
    print("shared last slot", witness.slots[v, 26], flush=True)
    if trial == "freight-access":
        for dx in (4.0, 6.0, 7.9, 7.99, 8.0, 8.1, 9.0):
            witness.move(current + dx, y, z + 0.5)
            witness.pump(0.25)
            print(
                "reader distance",
                dx,
                "panel open",
                v not in witness.closed_windows,
                flush=True,
            )
            if v in witness.closed_windows:
                break
    elif trial == "freight-moving":
        driver.send(bytes([101, w]))
        driver.select(280)
        driver.use((x, y, z + 1), 1, 280)
        witness.wait(lambda: v in witness.closed_windows)
        print(
            "moving cart closed window", witness.entity_positions.get(cart), flush=True
        )
    elif trial in ("freight-break", "freight-cursor"):
        if trial == "freight-cursor":
            witness.click(v, 26, 1, (35, 45, 11))
        driver.send(bytes([101, w]))
        driver.select(280)
        for _ in range(8):
            use(driver, True)
        witness.wait(lambda: cart in witness.destroyed)
        witness.pump(0.5)
        print(
            "freight break",
            witness.drops,
            "closed panels",
            witness.closed_windows,
            "reader cursor",
            witness.slots.get((255, -1)),
            flush=True,
        )
