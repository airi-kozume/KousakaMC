"""Light a fire under a penned cow, then compare continued contact and afterburn."""

import time


def run(keeper, witness, roof):
    x, y, z = 11, 4, 8
    keeper.select(20)
    for dx, dz in ((-1, 0), (1, 0), (0, -1), (0, 1)):
        for h in (4, 5):
            target = (x + dx, h, z + dz)
            keeper.use((x + dx, h - 1, z + dz), 1, 20)
            witness.expect({target: (20, 0)})
    if roof:
        keeper.use((x, 5, z - 1), 1, 20)
        witness.expect({(x, 6, z - 1): (20, 0)})
        keeper.use((x, 6, z - 1), 3, 20)
        witness.expect({(x, 6, z): (20, 0)})
    keeper.select(383, damage=92)
    keeper.use((x, 3, z), 1, 383, 92)
    witness.wait(lambda: any(k == 92 for k, _ in witness.births.values()))
    cow = next(eid for eid, (k, _) in witness.births.items() if k == 92)
    keeper.wait(lambda: cow in keeper.mobs)
    witness.status_events = []
    keeper.status_events = []
    keeper.select(259)
    keeper.use((x, 3, z), 1, 259)
    keeper.expect({(x, y, z): (51, 0)})
    witness.expect({(x, y, z): (51, 0)})
    began = time.monotonic()
    witness.pump(1.35)
    keeper.dig((x, 3, z))
    witness.wait(lambda: witness.block((x, y, z)) == (0, 0), seconds=6)
    witness.pump(6)
    keeper.pump(0.3)
    for p in (keeper, witness):
        print(
            "Penned cow",
            p.entity,
            "roof",
            roof,
            "rain",
            p.reasons,
            "statuses",
            [(round(t - began, 3), s) for t, i, s in p.status_events if i == cow],
            "fire flags",
            [(i, v) for i, v in p.flag_events if i == cow],
            "drops",
            [(stack, pos) for stack, pos, _ in p.drops.values()],
            flush=True,
        )
