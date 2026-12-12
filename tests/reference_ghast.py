"""Observe protocol 29 ghast preparation, discharge and flight."""

from concurrent.futures import ThreadPoolExecutor
import time


def observe(port, keeper, victim, mob, trial):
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
