"""Launch, board, steer and recover boats on an isolated original 1.2.5 server."""

import struct

from reference_gameplay import string


def run(port, driver, trial, origin):
    if trial == "recipe":
        from reference_enchanting import recipes

        recipes(port, driver, [((333, 1, 0), [(5, [1, 3, 4, 5, 6])])])
        return

    x, y, z = origin
    witness = type(driver)(port, "Watcher")
    air = (-1, 255, -1)

    def aim(pitch):
        driver.send(
            bytes([13])
            + struct.pack(">ddddffB", x + 0.5, y, y + 1.62, z + 0.5, -90.0, pitch, 1)
        )

    def board(attack=False):
        driver.send(bytes([7]) + struct.pack(">iiB", driver.entity, boat, attack))

    def salvage():
        return (
            sorted(row[0] for row in witness.drops.values())
            == [(5, 1, 0)] * 3 + [(280, 1, 0)] * 2
        )

    def find_boat(peer):
        peer.wait(lambda: any(o[0] == 1 for o in peer.objects.values()))
        return next(i for i, o in peer.objects.items() if o[0] == 1)

    try:
        for peer in (driver, witness):
            peer.wait(lambda: peer.position is not None)
        witness.move(x - 1.5, y, z + 2.5)
        if trial not in ("resume", "float"):
            driver.select(333)
            if trial in ("survival", "break"):
                driver.send(bytes([3]) + string("/gamemode QA 0"))
                driver.wait(lambda: driver.mode == 0)
            driver.wait(lambda: driver.block((x + 3, y - 1, z)) is not None)
            water = driver.block((x + 3, y - 1, z))[0] in (8, 9)
            print("launch surface", driver.block((x + 3, y - 1, z)), flush=True)
            aim(-10.0 if trial == "miss" else 28.0 if water else 45.0)
            driver.use((x + 2, y - 1, z), 1, 333)
            witness.pump(0.3)
            assert not any(o[0] == 1 for o in witness.objects.values())
            print("after block click", witness.objects, flush=True)
            if trial in ("clearance", "side", "wall", "snow"):
                mat = 78 if trial == "snow" else 1
                dz = int(trial == "side")
                driver.select(mat)
                driver.use((x + 2, y - 1, z + dz), 1, mat)
                witness.wait(lambda: witness.block((x + 2, y, z + dz)) == (mat, 0))
                if trial == "wall":
                    driver.use((x + 2, y, z), 1, 1)
                    witness.wait(lambda: witness.block((x + 2, y + 1, z)) == (1, 0))
                    aim(30.0)
                driver.select(333)
            driver.use(air, 255, 333)
            if trial in ("miss", "clearance", "side", "wall", "snow"):
                witness.pump(0.6)
                print("after air click", witness.objects, flush=True)
                if trial == "miss":
                    assert not any(o[0] == 1 for o in witness.objects.values())
                else:
                    boat = find_boat(witness)
                    height = y + int(trial in ("wall", "clearance"))
                    assert witness.objects[boat][2] == (
                        (x + 2) * 32 + 16,
                        height * 32 + 9,
                        z * 32 + 16,
                    )
                return
        boat = find_boat(witness)
        assert find_boat(driver) == boat
        witness.trace_entity = boat
        for _ in range(3):
            witness.pump(0.25)
            print(
                "boat",
                witness.objects[boat],
                "now",
                witness.entity_positions[boat],
                flush=True,
            )
        driver.pump(0.2)
        print("held", driver.slots.get((0, 36)), flush=True)
        if trial in ("survival", "break"):
            assert driver.slots.get((0, 36)) is None
        if trial == "float":
            witness.pump(8.0)
            print("idle boat samples", witness.movement_samples, flush=True)
        if trial in ("ride", "crash"):
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.pump(0.3)
            driver.vehicle_input = True
            for vec in [(0.0, 0.0), (0.1, 0.0), (0.6, 0.0), (0.3, 0.0)]:
                driver.vehicle_input = vec
                witness.pump(0.65)
                driver.pump(0.08)
                print(
                    "steer",
                    vec,
                    witness.entity_positions[boat],
                    witness.entity_positions.get(driver.entity),
                    flush=True,
                )
            if trial == "crash":
                assert witness.entity_positions[boat][0] > (x + 6) * 32
                driver.vehicle_input = (0.4, 0.0)
                witness.wait(lambda: boat in witness.destroyed, seconds=8)
                witness.pump(0.3)
                witness.wait(salvage)
                print(
                    "impact",
                    witness.entity_positions[boat],
                    "salvage",
                    witness.drops,
                    flush=True,
                )
                return
            board()
            driver.wait(lambda: (driver.entity, -1) in driver.mounts)
            driver.vehicle_input = False
            driver.pump(0.35)
            witness.pump(0.25)
            print(
                "turns",
                witness.body_looks[-18:],
                "wake",
                witness.entity_positions.get(driver.entity),
                flush=True,
            )
            print("left seat", driver.corrections[-1], flush=True)
        elif trial == "break":
            for _ in range(8):
                board(True)
            witness.wait(lambda: boat in witness.destroyed)
            witness.pump(0.35)
            witness.wait(salvage)
            print("salvage", witness.drops, flush=True)
    finally:
        witness.close()
