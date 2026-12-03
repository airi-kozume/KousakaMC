"""Measure a subject's position from other connections while a period piston moves."""

import struct
from reference_gameplay import string


def measure(port, actor, trial, cage, offset):
    rider = type(actor)(port, "Watcher")
    x, y, z = cage
    base = (x, y, z)
    lever = (x, y, z + 1)

    def place(p, kind, face=1, damage=0):
        actor.select(kind, damage=damage)
        actor.use(p, face, kind, damage=damage)

    def switch():
        actor.select(280)
        actor.use(lever, 1, 280)

    try:
        for p in (actor, rider):
            p.wait(lambda: p.position is not None)
        actor.move(x + 0.5, y, z - 2.5)
        rider.move(x + 0.5, y, z + 2.5)
        if trial == "person-lift":
            actor.move(x + 0.5, y + 2, z + 0.5)
        actor.send(bytes([12]) + struct.pack(">ffB", 90.0, 0.0, 1))
        place((x, y - 1, z), 29)
        facing = 1 if trial == "person-lift" else 5
        rider.expect({base: (29, facing)})
        actor.move(x + 0.5, y, z - 2.5)
        if trial in ("person-load", "person-retract", "person-top"):
            place((x + 1, y - 1, z), 35)
            rider.expect({(x + 1, y, z): (35, 0)})
        if trial == "person-wall":
            place((x + 2, y - 1, z), 4)
            rider.expect({(x + 2, y, z): (4, 0)})
        place((x, y - 1, z + 1), 69)
        rider.wait(lambda: rider.block(lever) and rider.block(lever)[0] == 69)
        if trial == "person-retract":
            switch()
            rider.expect({(x + 2, y, z): (35, 0)})
        anchor = x + 1
        if trial == "person-load":
            anchor = x + 2
        pos = (anchor + offset, y, z + 0.5)
        if trial == "person-top":
            pos = (x + 1 + offset, y + 1, z + 0.5)
        if trial == "person-lift":
            pos = (x + offset, y + 1, z + 0.5)
        if trial == "person-retract":
            pos = (x + 2 + offset, y + 1, z + 0.5)
        if trial == "pig":
            place((x + 1, y - 1, z), 383, damage=90)
            actor.wait(lambda: any(t[0] == 90 for t in actor.mobs.values()))
            target = next(e for e, t in actor.mobs.items() if t[0] == 90)
            rider.wait(lambda: target in rider.mobs)
        elif trial == "item":
            # Drop from above the head, facing down. Leave before pickup becomes possible.
            rider.select(35, damage=11)
            rider.move(x + 1 + offset, y + 1, z + 0.5)
            rider.send(bytes([12]) + struct.pack(">ffB", 0.0, 90.0, 0))
            rider.send(bytes([14, 4]) + struct.pack(">iBiB", 0, 0, 0, 0))
            rider.move(x + 3.5, y, z + 2.5)
            actor.wait(lambda: any(t[0][0] == 35 for t in actor.drops.values()))
            target = next(e for e, t in actor.drops.items() if t[0][0] == 35)
            actor.pump(1.3)
        else:
            rider.move(*pos)
            target = rider.entity
            actor.wait(lambda: target in actor.entity_positions)
            actor.pump(0.35)
        actor.trace_entity = target
        actor.movement_samples.clear()
        old = actor.entity_positions.get(target, actor.mobs.get(target, (0, None))[1])
        correction_count = len(rider.corrections)
        before_actions = len(actor.block_actions)
        switch()
        actor.wait(lambda: len(actor.block_actions) > before_actions)
        actor.pump(0.8)
        rider.pump(0.25)
        print(
            "Target",
            trial,
            "initial",
            old,
            "final",
            actor.entity_positions.get(target),
            "observer trace",
            actor.movement_samples,
            "block actions",
            actor.block_actions,
            "self corrections",
            rider.corrections[correction_count:],
            flush=True,
        )
        if trial.startswith("person"):
            before = len(actor.corrections)
            actor.send(bytes([3]) + string("/tp QA Watcher"))
            actor.wait(lambda: len(actor.corrections) > before)
            print("Server-reported destination", actor.corrections[-1], flush=True)
    finally:
        rider.close()
