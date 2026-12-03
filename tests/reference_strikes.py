"""Move a Survival attacker through the rising and falling halves of a jump."""

import struct
import time


def prepare(builder, x, z, movement):
    if movement not in ("water-fall", "ladder-fall"):
        return
    builder.wait(lambda: builder.block((x, 3, z)) is not None)
    if movement == "ladder-fall":
        builder.select(1)
        builder.use((x - 1, 3, z), 1, 1)
        builder.wait(lambda: builder.block((x - 1, 4, z))[0] == 1)
        builder.select(65)
        builder.use((x - 1, 4, z), 5, 65)
        block = 65
    else:
        builder.select(9)
        builder.use((x, 3, z), 1, 9)
        block = 9
    builder.wait(lambda: builder.block((x, 4, z))[0] == block)
    print("Attacker feet block", (x, 4, z), builder.block((x, 4, z)), flush=True)


def begin(actor, witness, x, z, movement):
    if movement == "flight-fall":
        actor.send(bytes([0xca, 1, 1, 1, 1]))
    if movement == "blind-fall":
        actor.wait(
            lambda: any(row[:2] == (actor.entity, 15) for row in actor.potion_events)
        )
    actor.grounded = True
    actor.move(x, 4.0, z)
    actor.pump(0.12)
    actor.animations.clear()
    witness.animations.clear()
    if movement in ("sprint", "sprint-fall", "stop"):
        actor.send(bytes([19]) + struct.pack(">iB", actor.entity, 4))
        witness.wait(lambda: witness.flags.get(actor.entity, 0) & 8)
        if movement == "stop":
            actor.send(bytes([19]) + struct.pack(">iB", actor.entity, 5))
            witness.wait(lambda: not witness.flags.get(actor.entity, 0) & 8)
    if movement in ("ascending", "falling", "sprint-fall", "blind-fall", "water-fall", "ladder-fall", "flight-fall"):
        actor.grounded = False
        heights = [4.42, 4.75, 5.0, 5.15, 5.20]
        if movement != "ascending":
            heights.extend([5.12, 4.96])
            if movement in ("water-fall", "ladder-fall"):
                heights.extend([4.7, 4.4, 4.2])
        for height in heights:
            actor.send(
                bytes([11]) + struct.pack(">ddddB", x, height, height + 1.62, z, 0)
            )
            time.sleep(0.05)


def check(actor, witness, victim, movement):
    critical = movement in ("falling", "sprint-fall", "flight-fall")
    for peer in (actor, witness):
        if critical:
            peer.wait(lambda: (victim, 6) in peer.animations)
        else:
            assert (victim, 6) not in peer.animations
    if movement in ("sprint", "sprint-fall"):
        witness.wait(lambda: not witness.flags.get(actor.entity, 0) & 8)
    print(
        "movement",
        movement,
        "actor",
        actor.entity,
        "target",
        victim,
        "final sprint flag",
        witness.flags.get(actor.entity, 0) & 8,
        flush=True,
    )
    actor.grounded = True


def retry(actor, target, attack):
    """Hit during the target's hurt interval, then retry and compare sprint state."""
    actor.send(attack)
    target.wait(lambda: target.health and target.health[0] < 20)
    previous = target.health[0]
    actor.send(bytes([19]) + struct.pack(">iB", actor.entity, 4) + attack)
    target.pump(0.3)
    print(
        "protected target",
        target.health,
        "sprint",
        target.flags.get(actor.entity, 0),
        "flag history",
        target.flag_events,
        flush=True,
    )
    assert target.health[0] == previous and target.flags.get(actor.entity, 0) & 8
    target.pump(0.45)
    actor.send(attack)
    target.wait(lambda: target.health[0] < previous)
    target.pump(0.15)
    target.wait(lambda: not target.flags.get(actor.entity, 0) & 8)
    print(
        "second hit",
        target.health,
        "sprint",
        target.flags.get(actor.entity, 0),
        "motion",
        target.hurt_motion,
        flush=True,
    )
