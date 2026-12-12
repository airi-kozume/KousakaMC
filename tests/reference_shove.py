"""Use an unsteered seated player and a walker to measure a vehicle push."""

import struct


def run(driver, walker, vehicle, x, y, z, trial):
    boat = driver.objects[vehicle][0] == 1
    platforms = trial == "shove-corner" and not boat
    if platforms:
        for side, block in [(-1, 88), (1, 44)]:
            pos = (int(x) - 1, y - 1, int(z) + side)
            driver.select(block)
            driver.use(pos, 1, block)
            walker.expect({(pos[0], y, pos[2]): (block, 0)})
    driver.send(bytes([7]) + struct.pack(">iiB", driver.entity, vehicle, 0))
    driver.wait(lambda: (driver.entity, vehicle) in driver.mounts)
    driver.vehicle_input = True
    driver.pump(.35)
    walker.pump(.2)
    initial = walker.entity_positions[vehicle]
    assert initial[0] == int(x * 32)

    def move(dx, dz, reject=False, rise=0.):
        before = len(walker.corrections)
        walker.move(x - dx, y + rise, z + dz)
        walker.pump(.45)
        driver.pump(.25)
        print("walk", dx, dz, walker.corrections[before:],
              walker.entity_positions[vehicle], flush=True)
        assert len(walker.corrections) == before + int(reject)

    if boat:
        move(.9874, 0., True)
    reach = 1.25 if boat else .99
    dx = reach - .0001
    dz = 0.
    if trial == "shove-corner":
        dx, dz = reach - .001, .98
    if trial == "shove-side":
        dx, dz = 0., .8
    if trial == "shove-edge":
        dx = .9876
    if platforms:
        move(dx, -dz, rise=.875)
        assert walker.entity_positions[vehicle][::2] == initial[::2]
    rise = .5 if platforms else 0.
    for a, b in [(reach + .0001, dz), (dx, reach + .0001)]:
        move(a, b, rise=rise)
        assert walker.entity_positions[vehicle][::2] == initial[::2]
    walker.object_velocities.pop(vehicle, None)
    move(dx, dz, rise=rise)
    for peer in walker, driver:
        peer.wait(lambda: peer.entity_positions[vehicle][0] > initial[0] + 8)
    walker.wait(lambda: walker.entity_positions[driver.entity][0] > initial[0] + 16)
    now = walker.entity_positions[vehicle]
    print("shoved", initial, now, walker.entity_positions[driver.entity],
          walker.object_velocities.get(vehicle), flush=True)
    if boat and dz:
        assert now[2] < initial[2]
    else:
        assert now[2] == initial[2]
