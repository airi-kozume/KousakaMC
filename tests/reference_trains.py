"""Observe two period vehicles approaching on the same straight rail."""

import struct
import time


def compare(driver, observer, origin, trial, place):
    x, y, z = origin
    if trial == "bump-resume":
        observer.wait(
            lambda: len([v for v in observer.objects.values() if v[0] in (10, 11, 12)])
            >= 2
        )
        cars = sorted(i for i, v in observer.objects.items() if v[0] in (10, 11, 12))
        print(
            "initial positions", [(i, observer.objects[i][2]) for i in cars], flush=True
        )
        observer.pump(1.5)
        print(
            "resumed positions",
            [(i, observer.entity_positions[i]) for i in cars],
            flush=True,
        )
        return
    powered = trial in ("bump-wagons", "bump-storage")
    for dx in range(-1, 26):
        driver.move(x + dx + 0.5, y, z + 2.5)
        track = 27 if powered and 0 <= dx < 5 else 66
        place((x + dx, y, z), 1 if dx in (-1, 25) else track)
    if trial == "bump-parallel":
        for dx in range(25, -2, -1):
            driver.move(x + dx + 0.5, y, z + 3.5)
            place((x + dx, y, z + 1), 1 if dx in (-1, 25) else 66)
    else:
        for dx in range(22, 0, -3):
            driver.move(x + dx + 0.5, y, z + 2.5)
            driver.pump(0.08)
    if powered:
        place((x, y, z + 1), 69)
    back_item = 328 if powered else 343
    lead_item = (
        342 if trial in ("bump-storage", "bump-engine-storage") else 343 if trial == "bump-headon" else 328
    )
    gap = 6 if powered else 3

    def spawn(dx, item, lane=0):
        driver.move(x + dx + 0.5, y, z + 2.5)
        driver.select(item)
        driver.use((x + dx, y, z + lane), 1, item)
        at = ((x + dx) * 32 + 16, ((z + lane) * 32) + 16)
        observer.wait(
            lambda: any((v[2][0], v[2][2]) == at for v in observer.objects.values())
        )
        return next(i for i, v in observer.objects.items() if (v[2][0], v[2][2]) == at)

    lead = spawn(gap, lead_item, int(trial == "bump-parallel"))
    back = spawn(0, back_item)

    def use(peer, cart):
        peer.send(bytes([7]) + struct.pack(">iiB", peer.entity, cart, 0))

    driver.move(x - 1.5, y, z + 1.5)
    observer.move(x + gap + 2.0, y, z - 1.5)
    for peer in (driver, observer):
        peer.wait(lambda: back in peer.objects and lead in peer.objects)
    if trial == "bump-rider":
        use(observer, lead)
        observer.wait(lambda: (observer.entity, lead) in observer.mounts)
        observer.pump(0.35)
        observer.vehicle_input = True
    elif trial == "bump-engine-storage":
        observer.select(35, slot=37, count=23, damage=11)
        use(observer, lead)
        observer.wait(lambda: observer.window is not None)
        window = observer.window[0]
        observer.wait(lambda: observer.slots.get((window, 55)) == (35, 23, 11))
        observer.click(window, 55, 1, (35, 23, 11))
        observer.click(window, 26, 2, None)
        observer.send(bytes([101, window]))
    elif trial == "bump-headon":
        observer.select(263)
        use(observer, lead)
    if powered:
        driver.select(280)
        driver.use((x, y, z + 1), 1, 280)
    else:
        driver.select(263)
        use(driver, back)
    started = time.monotonic()
    samples = []
    for _ in range(16):
        driver.pump(0.15)
        samples.append(
            (
                round(time.monotonic() - started, 3),
                driver.entity_positions.get(back),
                driver.entity_positions.get(lead),
            )
        )
    print("train sample (seconds, rear, front)", samples, flush=True)
    print("observer", observer.mounts, "back", back, "front", lead, flush=True)
    _, rear, front = samples[-1]
    if trial == "bump-parallel":
        assert rear[0] > front[0] and front[0] == (x + gap) * 32 + 16
    elif trial == "bump-headon":
        assert 28 <= front[0] - rear[0] <= 48
    else:
        assert rear[0] < front[0] and front[0] > (x + gap + 3) * 32
