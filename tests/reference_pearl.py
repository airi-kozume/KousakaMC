"""Observe Ender Pearl throws without inspecting server code."""

from contextlib import closing
import struct


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        x, z = x + 0.5, z + 0.5
        b.move(x + 3, 4, z)
        if mode == "wall":
            a.select(1)
            for y in range(3, 7):
                a.use((int(x // 1), y, int(z // 1) + 4), 1, 1)
            a.expect({(int(x // 1), 5, int(z // 1) + 4): (1, 0)})
        a.select(368, count=4)
        if mode != "creative":
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)
        a.pump(0.2 if mode == "grace" else 3.3)
        a.send(
            b"\x0d"
            + struct.pack(
                ">ddddffB", x, 4.0, 5.62, z, 0.0, 85.0 if mode == "down" else 0.0, 1
            )
        )
        a.use((-1, 255, -1), 255, 368)
        a.pump(2)
        b.pump(0.5)
        print(
            "Before",
            x,
            z,
            "mode",
            mode,
            "owner",
            a.entity,
            "HP",
            a.health,
            "slot",
            a.slots.get((0, 36)),
            "corrections",
            a.corrections[-2:],
            flush=True,
        )
        for p in a, b:
            print(
                "Shots",
                [
                    (
                        eid,
                        v,
                        p.entity_positions.get(eid),
                        p.object_velocities.get(eid),
                        eid in p.destroyed,
                    )
                    for eid, v in p.objects.items()
                    if v[0] == 65
                ],
                "actor",
                p.entity_positions.get(a.entity),
                "hurt",
                p.status.get(a.entity),
                flush=True,
            )
        shots = [{eid: v for eid, v in p.objects.items() if v[0] == 65} for p in (a, b)]
        assert a.slots[0, 36] == (368, 4 if mode == "creative" else 3, 0)
        assert a.health[0] == (20 if mode in ("creative", "grace") else 15)
        assert shots[0] == shots[1]
        if mode == "creative":
            assert not shots[0] and len(a.corrections) == 1
            return
        (eid,) = shots[0]
        assert shots[0][eid][1] == 0 and shots[0][eid][3] is None
        assert all(eid in p.destroyed for p in (a, b))
        velocity = a.object_velocities[eid]
        assert velocity == b.object_velocities[eid]
        assert 11500 < sum(v * v for v in velocity) ** 0.5 < 12500
        assert len(a.corrections) > 1
        px, _, py, pz = a.corrections[-1]
        assert abs(px - x) < 1 and 4 <= py < 6
        if mode == "wall":
            assert 2.8 < pz - z < 3.2
        elif mode == "down":
            assert abs(pz - z) < 0.3
        else:
            assert 10 < pz - z < 18
        assert all(
            abs(v / 32 - coord) < 0.1
            for v, coord in zip(b.entity_positions[a.entity], (px, py, pz))
        )
