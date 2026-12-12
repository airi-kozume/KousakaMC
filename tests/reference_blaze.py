"""Two-player close attacks and interruptions of a 1.2.5 blaze volley."""

import time


def shelter(keeper, victim, x, z):
    # Limit vertical drift while leaving room for Walker to approach.
    keeper.select(4)
    for y in range(4, 7):
        keeper.use((x + 1, y - 1, z), 1, 4)
        victim.expect({(x + 1, y, z): (4, 0)})
    keeper.use((x + 1, 6, z), 5, 4)
    victim.expect({(x + 2, 6, z): (4, 0)})
    for dx in (3, 4):
        keeper.use((x + dx - 1, 6, z), 5, 4)
        victim.expect({(x + dx, 6, z): (4, 0)})
    for side, dz in ((2, -1), (3, 1)):
        keeper.use((x + 2, 6, z), side, 4)
        keeper.use((x + 2, 6, z + dz), 0, 4)
        victim.expect({(x + 2, 5, z + dz): (4, 0)})


def observe(keeper, victim, mob, trial, difficulty):
    start = time.monotonic()
    approached = trial == "melee"
    retreated = False
    charged = False
    timeline = []
    deadline = start + 8
    while time.monotonic() < deadline:
        victim.packet()
        elapsed = time.monotonic() - start
        _, pos, meta = victim.mobs[mob]
        shots = [e for e, o in victim.objects.items() if o[:2] == (64, mob)]
        charging = meta.get(16) == (1,)
        charged |= charging
        hp = victim.health[0]
        event = hp, charging, len(shots)
        if not timeline or event != timeline[-1][1]:
            timeline.append((round(elapsed, 3), event))
        if trial == "melee" and hp < 20:
            break
        if not approached and (
            (trial == "charge" and elapsed >= 1)
            or (trial == "volley" and shots)
            or (trial == "last" and len(shots) == 3)
        ):
            victim.move(pos[0] / 32 + 1, 4, pos[2] / 32)
            approached = True
        if approached and not retreated and hp < 20:
            victim.move(pos[0] / 32 + 4, 4, pos[2] / 32)
            retreated = True
        if charged and not charging:
            break
    print("Blaze", trial, "seconds (health, charging, shots)", timeline, flush=True)
    assert hp == 20 - (0, 4, 6, 9)[difficulty], "check for movement out of melee range"
    keeper.wait(lambda: keeper.status.get(victim.entity) == 2)
    assert not any(e == victim.entity and f & 1 for e, f in keeper.flag_events)
    if trial == "melee":
        assert not shots and not charged
    else:
        assert charged and retreated and not charging and len(shots) == 3
        first_hit = next(event for _, event in timeline if event[0] < 20)
        assert first_hit[1:] == (True, {"charge": 0, "volley": 1, "last": 3}[trial])
        keeper.wait(lambda: all(e in keeper.objects for e in shots))
        assert all(keeper.objects[e] == victim.objects[e] for e in shots)
