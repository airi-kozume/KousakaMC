"""Observe protocol 29 ghast preparation, discharge and flight."""

from concurrent.futures import ThreadPoolExecutor
import math
import struct
import time


def observe(port, keeper, victim, mob, trial):
    if trial in ("high", "low"):
        return intercept(keeper, victim, mob, trial)
    if trial != "charge":
        return reflect(port, keeper, victim, mob, trial)

    def watch(p):
        start = time.monotonic()
        previous = None
        charge = []
        shots = []
        while time.monotonic() - start < 7:
            p.packet()
            _, pos, meta = p.mobs[mob]
            active = meta.get(16, (0,))[0]
            if active != previous:
                charge.append((round(time.monotonic() - start, 3), active))
                previous = active
            for eid, shot in p.objects.items():
                if shot[:2] != (63, mob) or eid in shots:
                    continue
                shots.append(eid)
                print("Peer", p.entity, "ghast", pos, "shot", eid, shot, flush=True)
            if len(shots) == 2 and not active:
                break
        sounds = [(round(t - start, 3), effect) for t, effect in zip(p.effect_times, p.effects)
                  if effect[0] in (1007, 1008)]
        print("Peer", p.entity, "charge", charge, "sounds", sounds, flush=True)
        assert [v for _, v in charge] == [0, 1, 0, 1, 0]
        assert [effect[0] for _, effect in sounds] == [1007, 1008] * 2
        assert len(shots) == 2
        print("Launch times", [round(p.object_times[e] - start, 3) for e in shots], flush=True)
        return [(eid, p.objects[eid]) for eid in shots]

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.map(watch, (keeper, victim))
    assert first == second


def reflect(port, keeper, victim, mob, trial):
    victim.wait(lambda: any(o[:2] == (63, mob) for o in victim.objects.values()))
    eid, shot = next((i, o) for i, o in victim.objects.items() if o[:2] == (63, mob))
    yaw, pitch = 0., -70.
    if trial == "return":
        pos = victim.mobs[mob][1]
        x, y, z = ((m - v) / 32 for m, v in zip(pos, shot[2]))
        yaw = math.degrees(math.atan2(-x, z))
        pitch = -math.degrees(math.atan2(y + 2, math.hypot(x, z)))
    victim.trace_entity = eid
    keeper.trace_entity = eid
    victim.send(bytes([12]) + struct.pack(">ffB", yaw, pitch, 1))
    victim.send(bytes([7]) + struct.pack(">iiB", victim.entity, eid, 1))
    keeper.wait(lambda: eid in keeper.objects)
    assert keeper.objects[eid] == shot
    print("Deflection", eid, shot, "heading", yaw, pitch, flush=True)
    if trial in ("reflect", "distant"):
        victim.pump(.12)
        late = type(keeper)(port, "Scout")
        try:
            late.wait(lambda: eid in late.objects)
            print("New arrival", late.objects[eid], flush=True)
            kind, owner, _, acceleration = late.objects[eid]
            if trial == "distant":
                assert (kind, owner, acceleration) == (63, mob, shot[3])
                return
            assert (kind, owner, acceleration) == (63, victim.entity, (0, 751, 273))
        finally:
            late.close()
        for p in (keeper, victim):
            p.pump(.3)
            print("Peer", p.entity, "velocity", p.hurt_motion[:5], flush=True)
            assert ("velocity", (0, 7517, 2736)) in p.hurt_motion
    else:
        for p in (keeper, victim):
            p.wait(lambda: eid in p.destroyed and p.status.get(mob) == 3)
            p.wait(lambda: sum(v for _, v in p.orbs.values()) == 5)
            print("Peer", p.entity, "status", p.status, "orbs", p.orbs, flush=True)
            assert p.explosions[0][1] == 1.
        assert keeper.orbs == victim.orbs
        assert keeper.explosions[0] == victim.explosions[0]


def intercept(keeper, victim, mob, trial):
    victim.wait(lambda: any(o[:2] == (63, mob) for o in victim.objects.values()))
    eid, shot = next((i, o) for i, o in victim.objects.items() if o[:2] == (63, mob))
    x, y, z = (n / 32 for n in shot[2])
    dx, dy, dz = shot[3]
    assert dy < 0, "ascending shot, repeat trial"
    # Step into the ray at head or knee height. The original fireball's
    # path varies, so only use shots that cross nearby on the flat world.
    advance = (4 + (1.9 if trial == "high" else .4) - y) / dy
    feet = (x + advance * dx, 4., z + advance * dz)
    kx, kz = keeper.position
    print("Incoming", eid, shot, "intercept", feet, flush=True)
    assert advance > 0 and math.dist((kx + 9.5, 4, kz + .5), feet) < 8, "repeat trial"
    victim.move(*feet)
    for p in (keeper, victim):
        p.wait(lambda: eid in p.destroyed and p.explosions)
        p.pump(.25)
    assert keeper.objects[eid] == victim.objects[eid]
    assert keeper.explosions[0] == victim.explosions[0]
    center, strength, _ = keeper.explosions[0]
    distance = math.dist(center, feet)
    resistant = keeper.potion_colors.get(victim.entity) == 14981690
    print("Impact", center, "distance", distance, "resistance", resistant,
          "health", victim.health_events, "observer", keeper.status, flush=True)
    assert strength == 1 and (distance > 2) == (trial == "high"), "repeat trial"
    armor = [victim.slots.get((0, i)) for i in range(5, 9)]
    if any(armor):
        print("Armor after impact", armor, flush=True)
        return
    fraction = 1 - distance / 2
    blast = int(8 * (fraction * fraction + fraction) + 1) if distance < 2 else 0
    damage = max(blast, 0 if resistant else 4)
    if damage:
        assert victim.health_events[1][1] == 20 - damage
        assert keeper.status.get(victim.entity) == 2
    else:
        assert victim.health[0] == 20 and victim.entity not in keeper.status
