"""Track imported XP orbs from two viewpoints outside their pickup radius."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing

SURVIVORS = {1, 4, 6, 8, 9, 11, 12, 13, 14, 31}


def watch(p):
    p.wait(lambda: len(p.orbs) == 32)
    ids = {v: eid for eid, (_, v) in p.orbs.items()}
    assert set(ids) == set(range(1, 33))
    p.trace_entity = ids[8]
    p.wait(lambda: ids[10] in p.destroyed, seconds=12)
    p.pump(0.3)
    gone = {v: t for v, eid in ids.items() if (t := p.destroyed.get(eid)) is not None}
    assert set(ids) - gone.keys() == SURVIVORS, gone
    print("Depth controls", [round(gone[v] - gone[15], 2) for v in range(27, 31)])
    delta = [round(gone[v] - gone[15], 2) for v in range(15, 27)]
    print("XP lava removal seconds for health 1 through 12", delta)
    assert 1.6 < delta[-1] < 3.5 and gone[3] < gone[7] < gone[10]
    assert max(gone[v] for v in (27, 29, 30)) < gone[28]
    assert any(kind == "velocity" and data[1] == 1568 for kind, data in p.hurt_motion)
    assert p.entity_positions[ids[11]][0] > 210 and p.entity_positions[ids[12]][0] < 76
    assert p.entity_positions[ids[13]][0] == 144
    return ids


def survey(port, a):
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        lhs, rhs = pool.map(watch, (a, b))
        assert lhs == rhs
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: len(c.orbs) >= len(SURVIVORS))
            c.pump(0.5)
            positions = {v: pos for pos, v in c.orbs.values()}
            print("Late XP positions", positions)
            assert positions.keys() == SURVIVORS
            assert all(positions[v][1] == 132 for v in [1, 4, 6, 9, 14])
            assert positions[13] == (144, 100, 240)
            assert positions[31] == (176, 100, 240)
            assert positions[11][0] > 210 and positions[12][0] < 76


def web(port, a):
    def watch_web(peer):
        peer.wait(lambda: len(peer.orbs) == 16)
        markers = {v: eid for eid, (_, v) in peer.orbs.items()}
        peer.pump(4.8)
        positions = {v: peer.entity_positions[eid] for v, eid in markers.items()}
        print("Tracking XP web", positions)
        assert positions[1][1] > 265 and positions[2][1] == 132
        assert positions[5][1] > 170 and positions[6][1] == 132
        assert positions[11][0] < positions[15][0]
        return markers

    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        left, right = pool.map(watch_web, (a, b))
        assert left == right
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: len(c.orbs) == 16)
            assert left == {v: eid for eid, (_, v) in c.orbs.items()}
            positions = {v: pos for pos, v in c.orbs.values()}
            print("Late XP web", positions)
            for v, (_, y, _) in positions.items():
                target = {1: 276, 5: 178, 9: 157, 10: 147}.get(v)
                if target is None:
                    assert y == 132, (v, y)
                else:
                    assert abs(y - target) <= 5, (v, y)
            assert positions[11] == (344, 132, 336)
            assert positions[15] == (354, 132, 464)
