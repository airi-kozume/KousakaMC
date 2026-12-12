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


def wet(keeper, witness, species, water):
    x, z = 11, 8
    keeper.select(20)
    for dx, dz in ((-1, 0), (1, 0), (0, -1), (0, 1)):
        for h in (4, 5, 6):
            target = (x + dx, h, z + dz)
            keeper.use((x + dx, h - 1, z + dz), 1, 20)
            witness.expect({target: (20, 0)})
    if water:
        keeper.use((x, 6, z - 1), 1, 20)
        witness.expect({(x, 7, z - 1): (20, 0)})
        keeper.use((x, 7, z - 1), 3, 20)
        witness.expect({(x, 7, z): (20, 0)})
    began = time.monotonic()
    keeper.status_events = []
    witness.status_events = []
    if species == 97:
        keeper.select(80)
        for h in (4, 5):
            keeper.use((x, h-1, z), 1, 80)
            witness.expect({(x, h, z): (80, 0)})
        keeper.select(86)
        keeper.use((x, 5, z), 1, 86)
    else:
        keeper.select(383, damage=species)
        keeper.use((x, 3, z), 1, 383, species)
    witness.wait(lambda: any(k == species for k, _ in witness.births.values()))
    target = next(i for i, (k, _) in witness.births.items() if k == species)
    keeper.wait(lambda: target in keeper.mobs)
    if water:
        witness.pump(1.4)
        assert not any(i == target for _, i, _ in witness.status_events)
        keeper.select(9)
        keeper.use((x, 3, z), 1, 9)
        witness.expect({(x, 4, z): (9, 0)})
    if species in (61, 97):
        witness.wait(lambda: any(i == target and s == 3 for _, i, s in witness.status_events), seconds=18)
    else:
        witness.pump(2.6)
    keeper.pump(.2)
    for p in (keeper, witness):
        events = [(round(t-began, 3), s) for t, i, s in p.status_events if i == target]
        print("Wet", species, "water", water, "peer", p.entity, "rain", p.reasons,
              "statuses", events, "position", p.mobs.get(target), flush=True)
        statuses = [s for _, s in events]
        if species == 58:
            assert 2 in statuses
            x, _, z = p.mobs[target][1]
            assert abs(x - 368) + abs(z - 272) > 80
        elif species == 92:
            assert not statuses
        else:
            assert statuses == [2] * (20 if species == 61 else 4) + [3]
