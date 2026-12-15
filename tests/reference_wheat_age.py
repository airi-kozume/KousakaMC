"""Watch the untouched plains village on flat seed 12529 in daylight."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor

from reference_residents import arrive_together
from reference_slime_pads import light


# world/plants.rs draws three times per active section per tick. Rust normally
# groups ten ticks and processes each selected position once within that batch.
BATCH_HIT = 1 - (4095 / 4096) ** 30


def projected_steps(snapshot):
    """Expected Rust age increments per normal batch at the sampled moisture."""
    total = 0.
    for (x, z), (wet, age) in snapshot.items():
        if age == 7:
            continue
        # Every sampled plant has wheat on a diagonal. This halves fertility.
        fertility = 1 + (3 if wet else 1)
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                neighbor = snapshot.get((x + dx, z + dz))
                if (dx or dz) and neighbor:
                    fertility += (3 if neighbor[0] else 1) / 4
        total += BATCH_HIT / (int(50 / fertility) + 1)
    return total


def survey(a, b, ticks):
    arrive_together(a, b)
    for peer in (a, b):
        peer.wait(lambda: all((x, z) in peer.columns for x in range(-20, -14)
                              for z in range(15, 21)), seconds=12)
    cells = []
    for cx, cz in sorted(a.columns.keys() & b.columns.keys()):
        if not (-20 <= cx <= -15 and 15 <= cz <= 20):
            continue
        for x in range(cx * 16, cx * 16 + 16):
            for z in range(cz * 16, cz * 16 + 16):
                if a.block((x, 5, z))[0] == 59 and a.block((x, 4, z))[0] == 60:
                    cells.append((x, z))
    assert len(cells) == 420, len(cells)
    positions = set(cells)
    for x, z in cells:
        assert any((x + dx, z + dz) in positions for dx in (-1, 1) for dz in (-1, 1))
        for peer in (a, b):
            assert peer.columns[x // 16, z // 16][1][-256 + z % 16 * 16 + x % 16] == 1
            assert light(peer, x, 5, z)[1] == 15

    def sample(peer):
        peer.wait(lambda: peer.time >= target, seconds=14)
        state = {}
        for x, z in cells:
            soil, wet = peer.block((x, 4, z))
            crop, age = peer.block((x, 5, z))
            assert (soil, crop) == (60, 59) and wet in (0, 7) and 2 <= age <= 7
            state[x, z] = wet, age
        return state

    start = max(a.time, b.time) + 40
    previous = None
    projected = 0.
    with ThreadPoolExecutor(2) as pool:
        for target in range(start, start + ticks + 1, 100):
            u, v = pool.map(sample, (a, b))
            assert a.time == b.time and u == v
            assert 0 <= a.time < 12000
            dry = sum(wet == 0 for wet, _ in u.values())
            ages = Counter(age for _, age in u.values())
            age_sum = sum(ages[i] * i for i in ages)
            rate = projected_steps(u)
            if previous is None:
                first, initial, unwatered = a.time, age_sum, dry
            else:
                assert all(s >= previous[p][0] and c >= previous[p][1] for p, (s, c) in u.items())
                projected += (last_rate + rate) / 2 * (a.time - last) / 10
            previous, last_rate, last = u, rate, a.time
            print("Tick", a.time, "dry", dry, "ages", sorted(ages.items()),
                  "increments", age_sum - initial, "projected", round(projected, 1), flush=True)
    estimate = unwatered * (1 - BATCH_HIT) ** ((last - first) / 10)
    print("Dry remaining", dry, "projected", round(estimate, 1), flush=True)
