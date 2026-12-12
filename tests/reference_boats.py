"""Launch, board, steer and recover boats on an isolated original 1.2.5 server."""

from collections import Counter
import json
import struct
import time
from concurrent.futures import ThreadPoolExecutor

from reference_gameplay import string


def run(port, driver, trial, origin, thrust=.02, turn_ticks=32):
    if trial == "recipe":
        from reference_enchanting import recipes

        recipes(port, driver, [((333, 1, 0), [(5, [1, 3, 4, 5, 6])])])
        return

    x, y, z = origin
    witness = type(driver)(port, "Watcher")
    air = (-1, 255, -1)

    def aim(pitch):
        driver.send(
            bytes([13])
            + struct.pack(">ddddffB", x + 0.5, y, y + 1.62, z + 0.5, -90.0, pitch, 1)
        )

    def board(attack=False):
        driver.send(bytes([7]) + struct.pack(">iiB", driver.entity, boat, attack))

    def salvage():
        return (
            sorted(row[0] for row in witness.drops.values())
            == [(5, 1, 0)] * 3 + [(280, 1, 0)] * 2
        )

    def find_boat(peer):
        peer.wait(lambda: any(o[0] == 1 for o in peer.objects.values()))
        return next(i for i, o in peer.objects.items() if o[0] == 1)

    try:
        for peer in (driver, witness):
            peer.wait(lambda: peer.position is not None)
        if trial == "hazards":
            from contextlib import closing

            def observe(peer):
                peer.wait(lambda: len(peer.objects) >= 16)
                lost = {
                    i for i, (_, _, (_, _, z), _) in peer.objects.items() if z != 464
                }
                assert len(lost) == 12
                peer.wait(lambda: lost <= peer.destroyed.keys())
                peer.pump(0.4)
                landings = Counter(
                    (int(x * 32), int(y * 32), int(z * 32), kind)
                    for (kind, n, _), (x, y, z), _ in peer.drops.values()
                    if n == 1
                )
                print(
                    "Boat planks",
                    sorted(
                        (x, y, z, n) for (x, y, z, k), n in landings.items() if k == 5
                    ),
                )
                assert len(peer.drops) == 60
                for x in [80, 208, 336, 464]:
                    for z, y in [(80, 124 if x == 80 else 105), (208, 137), (336, 167)]:
                        assert landings[x, y, z, 5] == 3 and landings[x, y, z, 280] == 2
                assert all(
                    peer.vehicle_metadata.get(i, {}).get(19, (0,))[0]
                    in (10, 19, 28, 37)
                    for i in lost
                    if peer.objects[i][2][2] == 336
                )
                assert any(peer.flags.get(i)==1 for i in lost)
                return lost, landings

            with ThreadPoolExecutor(2) as pool:
                a, b = pool.map(observe, (driver, witness))
                assert a == b
            with closing(type(driver)(port, "Chief")) as late:
                late.wait(lambda: len(late.objects) >= 4)
                late.pump(0.4)
                assert len(late.objects) == 4
                hot=next(i for i,(_,_,(x,_,_),_) in late.objects.items() if x==336)
                late.wait(lambda:late.vehicle_metadata.get(hot,{}).get(19,(0,))[0]>0,seconds=3)
                print("late hull flags and damage",late.flags,late.vehicle_metadata)
                for i, (_, _, (x, y, z), _) in late.objects.items():
                    assert z == 464
                    assert late.flags.get(i,0)==0
                    if i!=hot:
                        assert not late.vehicle_metadata.get(i,{}).get(19,(0,))[0]
            return
        if trial == "waterfalls":
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(1.4), (driver, witness)))
            for peer in driver, witness:
                boats = sorted(peer.entity_positions[i] for i, obj in peer.objects.items()
                               if obj[0] == 1)
                groups = {8: [], 11: [], 14: []}
                for i, (stack, pos, _) in peer.drops.items():
                    assert stack == (264, 1, 0)
                    groups[int(pos[2])].append(peer.entity_positions[i])
                plain, mixed, edge = [sorted(group) for group in groups.values()]
                print("falls", boats, plain, mixed, edge, flush=True)
                assert len(boats) == len(plain) == len(mixed) == len(edge) == 4
                assert min(boats[0][1], boats[1][1]) > 800
                assert boats[2:] == [(320, 784, 96), (448, 784, 96)]
                for i in range(2):
                    assert plain[i][1] > plain[i+2][1] + 30
                    assert mixed[i][1] > mixed[i+2][1] + 30
                    assert mixed[i][0] - plain[i][0] > mixed[i+2][0] - plain[i+2][0] > 0
                    assert edge[2*i][0] == plain[2*i][0]
                    assert edge[2*i+1][0] > plain[2*i+1][0] + 3
            return
        if trial == "item-flow":
            witness.move(12.5, 4., 12.5)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(2.1), (driver, witness)))
            for peer in driver, witness:
                lanes = {}
                for i, ((item, count, _), _, speed) in peer.drops.items():
                    xx, _, zz = peer.entity_positions[i]
                    assert count == 1
                    lane = zz // 128
                    lanes[lane, item] = (xx, speed[0])
                print("stack drift", lanes, flush=True)
                assert len(lanes) == 9
                for lane, direction in enumerate((1, -1, 0)):
                    for item in range(264, 267):
                        xx, vx = lanes[lane, item]
                        if direction:
                            assert 24 <= direction*(xx-144) <= 80
                        else:
                            assert (xx, vx) == (144, 0)
                    if direction:
                        iron, gold = lanes[lane,265], lanes[lane,266]
                        assert 1 <= direction*(iron[0]-gold[0]) <= 8
                        assert direction*(iron[1]-gold[1]) > 0
            return
        if trial == "currents":
            witness.move(2.5, 4., 12.5)
            driver.wait(lambda: driver.block((4, 3, 14)) is not None)
            swimmer = driver.block((4, 3, 14))[0] in (8, 9)
            if swimmer:
                driver.move(4.5, 3., 14.5)
            elif driver.block((14, 3, 4))[0] in (8, 9):
                driver.move(4.5,4.,8.5)
                driver.move(4.5,4.,4.5)
                driver.wait(lambda: any(o[0]==1 and o[2][0]==80 for o in driver.objects.values()))
                boat = next(i for i,o in driver.objects.items() if o[0]==1 and o[2][0]==80)
                board()
                driver.wait(lambda: (driver.entity,boat) in driver.mounts)
                driver.vehicle_input = (0., 0.)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(2.5), (driver, witness)))
            if swimmer:
                assert witness.entity_positions[driver.entity] == (144, 96, 464)
            for peer in driver, witness:
                ids = [i for i, o in peer.objects.items() if o[0] == 1]
                velocities = peer.boat_velocities
                print("current", velocities, peer.destroyed, peer.drops, flush=True)
                if len(ids) == 1:
                    samples = [vx for vx, _, vz in velocities[ids[0]] if vx == vz > 0]
                    assert len(samples) >= 2 and any(500 <= v <= 850 for v in samples)
                    assert ids[0] not in peer.destroyed and not peer.drops
                    continue
                assert len(ids) == 3
                axis = 0 if swimmer else 2
                if swimmer and max(peer.objects[i][2][0] for i in ids) > 190:
                    for i in ids:
                        lane = peer.objects[i][2][2]
                        speeds = [v[0] for v in velocities[i]]
                        assert i not in peer.destroyed
                        if lane in (80,208):
                            assert speeds[0] * (1 if lane == 80 else -1) in (110,220,329,436,543)
                        else:
                            assert lane == 336 and not any(speeds)
                    assert not peer.drops
                    continue
                for i in ids:
                    lane = peer.objects[i][2][2-axis]
                    speeds = [v[axis] for v in velocities[i]]
                    assert (i in peer.destroyed) == (lane != 336)
                    if lane == 80:
                        assert min(speeds) >= 0 and max(speeds) >= 1600
                    elif lane == 208:
                        assert min(speeds) <= -1600 and max(speeds) <= 0
                    else:
                        assert lane == 336 and not any(speeds)
                assert sorted(row[0] for row in peer.drops.values()) == [(5,1,0)]*6 + [(280,1,0)]*4
            return
        witness.move(x - 1.5, y, z + 2.5)
        if trial in ("pads", "launch", "pond-launch", "pad-ride"):
            if trial != "pads":
                boat = find_boat(driver)
                board()
                driver.wait(lambda: (driver.entity, boat) in driver.mounts)
                driver.vehicle_input = (.4, 0.)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(1.9), (driver, witness)))
            driver.vehicle_input = False
            for peer in driver, witness:
                lanes = {o[2][2]: peer.entity_positions[i] for i, o in peer.objects.items()
                         if o[0] == 1 and i not in peer.destroyed}
                print("trial", trial, lanes, peer.drops, peer.mounts, flush=True)
                if trial in ("pads", "pad-ride"):
                    assert sorted(v[0] for v in peer.drops.values()) == [(5,1,0)]*3 + [(280,1,0)]*2
                    if trial == "pads":
                        assert sorted(lanes) == [240, 368]
                        assert lanes[240][0] > 215 and lanes[368][0] == 200
                        assert all(peer.block((7,4,k)) == (111,0) for k in (3,7,11))
                    else:
                        assert boat in peer.destroyed and not lanes
                        assert peer.block((14,4,9)) == (111,0)
                        assert all(pos[0] == 13.25 for _, pos, _ in peer.drops.values())
                else:
                    assert lanes[304][0] > 12*32 and lanes[304][1] < 5*32
                    assert not peer.drops
            if trial.endswith("launch"):
                assert (driver.entity, -1) not in driver.mounts
                board()
                driver.wait(lambda: (driver.entity, -1) in driver.mounts)
            return
        if trial == "immersion":
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(.85), (driver, witness)))
            for peer in driver, witness:
                samples = [(i, v[2], peer.entity_positions[i], peer.boat_velocities[i])
                           for i, v in peer.objects.items() if v[0] == 1]
                print("immersed", samples, flush=True)
                assert len(samples) == 8
                for i, start, now, motion in samples:
                    assert start[0] < now[0] and start[2] == now[2]
                    assert any(vy != 0 for _, vy, _ in motion)
            return
        if trial.startswith("shove"):
            from reference_shove import run
            driver.wait(lambda: sum(v[0] == 1 for v in driver.objects.values()) == 2)
            boat = min((i for i, v in driver.objects.items() if v[0] == 1),
                       key=lambda i: driver.objects[i][2][0])
            run(driver, witness, boat, 12., 4., 9.5, trial)
            return
        if trial == "nudge":
            for peer in driver, witness:
                peer.wait(lambda: sum(v[0] == 1 for v in peer.objects.values()) == 2)
            boat, parked = sorted((i for i, v in driver.objects.items() if v[0] == 1),
                                  key=lambda i: driver.objects[i][2][0])
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.vehicle_input = (0., 0.)
            driver.pump(.25)
            send = driver.send
            strokes = 0

            def steer(packet):
                nonlocal strokes
                if packet[0] == 11 and struct.unpack_from(">d", packet, 1)[0] == .1:
                    strokes += 1
                    if strokes == 5:
                        driver.vehicle_input = (0., 0.)
                send(packet)

            driver.send = steer
            driver.vehicle_input = (.1, 0.)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(2.8), (driver, witness)))
            assert strokes == 5
            for peer in driver, witness:
                print("nudge", peer.entity_positions[boat], peer.entity_positions[parked],
                      peer.boat_velocities, peer.drops, flush=True)
                assert peer.entity_positions[boat][0] < 15*32
                assert peer.entity_positions[parked][0] > 16*32
                assert not peer.drops
            return
        if trial in ("contact", "diagonal"):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(.6), (driver, witness)))
            for peer in driver, witness:
                lanes = {}
                for i, v in sorted(peer.objects.items()):
                    if v[0] != 1 or i in peer.destroyed:
                        continue
                    xx, _, zz = peer.entity_positions[i]
                    lanes.setdefault(zz, []).append(xx)
                    motion = [(vx, vz) for vx, _, vz in peer.boat_velocities.get(i, ()) if vx]
                    print(i, v[2], "->", peer.entity_positions[i], motion, flush=True)
                    if trial == "diagonal" and zz not in (352, 448):
                        vx, vz = motion[0]
                        assert abs(vz / vx - (.5/1.699 if zz < 128 else 1.)) < .01
                if trial == "diagonal":
                    assert sum(map(len, lanes.values())) == 8
                    assert lanes[352] == [256, 256] and 256 not in lanes[448]
                    continue
                assert len(lanes) == 7
                for lane in range(7):
                    xs = sorted(lanes[48+64*lane])
                    if lane == 4:
                        assert xs == [256, 310], xs
                    elif lane == 6:
                        assert len(xs) == 1 and xs[0] > 310, xs
                    else:
                        assert len(xs) == 2 and xs[0] < 256 and xs[1] > 310, xs
                print("drops", peer.drops, flush=True)
                assert sorted(v[0] for v in peer.drops.values()) == [(5,1,0)]*3 + [(280,1,0)]*2
            return
        if trial == "components":
            with ThreadPoolExecutor(2) as pool:
                list(pool.map(lambda p: p.pump(1.7), (driver,witness)))
            for peer in (driver,witness):
                samples=set()
                for eid,(kind,_,(x,_,z),_) in peer.objects.items():
                    if kind!=1:
                        continue
                    lane=(x<256)+2*(z<256)
                    speeds=peer.boat_velocities.get(eid,[])
                    print("Diagonal launch",lane,speeds,flush=True)
                    vx,vz=[(.4,.4),(-.4,.2),(.25,-.4),(-.3,-.3)][lane]
                    expected={(int(vx*8000*.99**n),int(vz*8000*.99**n)) for n in range(1,12)}
                    assert any((a,b) in expected for a,_,b in speeds)
                    assert eid in peer.destroyed
                    samples.add(lane)
                assert samples=={0,1,2,3}
                drops=Counter(v[0][0] for v in peer.drops.values())
                print("Diagonal salvage",drops)
                assert drops=={5:12,280:8}
            return
        if trial == "impact-speeds":
            for peer in (driver, witness):
                peer.pump(1.)
            for peer in (driver, witness):
                lanes = sorted(v[2][2] // 32 for i, v in peer.objects.items()
                               if v[0] == 1 and i not in peer.destroyed)
                items = Counter()
                for (item, count, _), _, _ in peer.drops.values():
                    items[item] += count
                assert lanes == [1, 3, 5, 7], lanes
                assert items == {5: 9, 280: 6}, items
                print("surviving lanes", lanes, "salvage", dict(items), flush=True)
            return
        if trial not in ("resume", "float"):
            driver.select(333)
            if trial in ("survival", "break"):
                driver.send(bytes([3]) + string("/gamemode QA 0"))
                driver.wait(lambda: driver.mode == 0)
            driver.wait(lambda: driver.block((x + 3, y - 1, z)) is not None)
            water = driver.block((x + 3, y - 1, z))[0] in (8, 9)
            print("launch surface", driver.block((x + 3, y - 1, z)), flush=True)
            aim(-10.0 if trial == "miss" else 28.0 if water else 45.0)
            driver.use((x + 2, y - 1, z), 1, 333)
            witness.pump(0.3)
            assert not any(o[0] == 1 for o in witness.objects.values())
            print("after block click", witness.objects, flush=True)
            if trial in ("clearance", "side", "wall", "snow"):
                mat = 78 if trial == "snow" else 1
                dz = int(trial == "side")
                driver.select(mat)
                driver.use((x + 2, y - 1, z + dz), 1, mat)
                witness.wait(lambda: witness.block((x + 2, y, z + dz)) == (mat, 0))
                if trial == "wall":
                    driver.use((x + 2, y, z), 1, 1)
                    witness.wait(lambda: witness.block((x + 2, y + 1, z)) == (1, 0))
                    aim(30.0)
                driver.select(333)
            driver.use(air, 255, 333)
            if trial in ("miss", "clearance", "side", "wall", "snow"):
                witness.pump(0.6)
                print("after air click", witness.objects, flush=True)
                if trial == "miss":
                    assert not any(o[0] == 1 for o in witness.objects.values())
                else:
                    boat = find_boat(witness)
                    height = y + int(trial in ("wall", "clearance"))
                    assert witness.objects[boat][2] == (
                        (x + 2) * 32 + 16,
                        height * 32 + 9,
                        z * 32 + 16,
                    )
                return
        boat = find_boat(witness)
        assert find_boat(driver) == boat
        witness.trace_entity = boat
        for _ in range(3):
            witness.pump(0.25)
            print(
                "boat",
                witness.objects[boat],
                "now",
                witness.entity_positions[boat],
                flush=True,
            )
        driver.pump(0.2)
        print("held", driver.slots.get((0, 36)), flush=True)
        if trial in ("survival", "break"):
            assert driver.slots.get((0, 36)) is None
        if trial == "float":
            witness.pump(8.0)
            print("idle boat samples", witness.movement_samples, flush=True)
        if trial in ("glance", "impact-exit"):
            from contextlib import closing

            witness.wait(lambda: driver.entity in witness.entity_positions)
            start = witness.entity_positions[driver.entity]
            driver.packet_trace = []
            driver.send(bytes([11]) + struct.pack(">ddddB", .1, -999., -999., .03, 0))
            driver.pump(.25)
            witness.pump(.2)
            assert witness.entity_positions[driver.entity] == start
            assert 13 not in driver.packet_trace
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.pump(.25)
            witness.wait(lambda: witness.flags.get(driver.entity, 0) & 4)
            driver.packet_trace = []
            oblique = trial == "glance"
            slow = oblique and thrust == .01
            driver.vehicle_input = (thrust, thrust / 2 if oblique else 0.)
            try:
                witness.wait(
                    lambda: boat in witness.destroyed
                    or (slow and witness.entity_positions[boat][0] > 29 * 32),
                    seconds=15,
                )
            finally:
                driver.vehicle_input = False
            driver.pump(.7)
            witness.pump(.3)
            if slow:
                assert boat not in witness.destroyed
                assert abs(witness.entity_positions[boat][2] - 488) <= 4
                assert witness.flags[driver.entity] & 4
                board()
                driver.wait(lambda: (driver.entity, -1) in driver.mounts)
                print("Survived glance and dismounted",driver.mounts)
                return
            witness.wait(salvage)
            assert boat in driver.destroyed
            assert driver.mounts == [(driver.entity, boat)]
            assert 39 not in driver.packet_trace and 13 not in driver.packet_trace
            assert not witness.flags.get(driver.entity, 0) & 4
            print("Crash",driver.mounts,witness.drops)
            with closing(type(driver)(port,"Chief")) as late:
                late.wait(lambda: driver.entity in late.entity_positions)
                seat = late.entity_positions[driver.entity]
                print("Former seat",seat)
                assert 98 <= seat[1] <= 115
                if oblique:
                    assert 472 <= seat[2] <= 487
                    assert all(pos[2] == 15.25 for _,pos,_ in witness.drops.values())
                    dest=(27.5,4.,13.5)
                else:
                    assert 1258 <= seat[0] <= 1277
                    assert all(pos[0] == 40.25 for _,pos,_ in witness.drops.values())
                    dest=(38.5,4.,9.5)
                driver.move(*dest)
                for viewer in late,witness:
                    viewer.wait(lambda: all(abs(q/32-r)<.25 for q,r in zip(viewer.entity_positions[driver.entity],dest)))
                assert boat not in late.objects
            return
        if trial == "turn":
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.vehicle_input = (0., 0.)
            driver.pump(.3)
            for peer in driver, witness:
                peer.trace_entity = boat
                peer.body_looks.clear()
                peer.movement_samples.clear()
                peer.boat_velocities.clear()
            send = driver.send
            strokes = []

            def turn(packet):
                if packet[0] == 11:
                    dx, _, _, dz = struct.unpack_from(">dddd", packet, 1)
                    if dx or dz:
                        strokes.append((time.monotonic(), dx, dz))
                        if len(strokes) == 40:
                            driver.vehicle_input = (0., thrust if turn_ticks > 0 else -thrust)
                        if len(strokes) == 40 + abs(turn_ticks):
                            driver.vehicle_input = (0., 0.)
                send(packet)

            driver.send = turn
            driver.vehicle_input = (thrust, 0.)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(4.2), (driver, witness)))
            assert len(strokes) == 40 + abs(turn_ticks)
            for peer in driver, witness:
                path = [(round(t-strokes[0][0], 3), op, pos)
                        for t, op, pos in peer.movement_samples if t >= strokes[0][0]]
                print("turn", json.dumps(dict(count=len(strokes), path=path,
                      velocity=peer.boat_velocities.get(boat), look=peer.body_looks)), flush=True)
                if thrust == .01568:
                    xx, _, zz = path[-1][2]
                    assert xx > 18*32 and (zz - 304) * turn_ticks > 0
                    angles = [a for a, _ in peer.body_looks]
                    tail = angles[angles.index(128):]
                    assert all(abs(a-b) >= 4 for a,b in zip(tail, tail[1:]))
                    if turn_ticks in (-1, 1):
                        assert tail == [128] and path[-1][1] == 31
                    if turn_ticks == 32:
                        assert 156 <= tail[-1] <= 174
            assert driver.body_looks == witness.body_looks
            return
        if trial == "speed":
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.vehicle_input = (0., 0.)
            witness.pump(.3)
            inputs = []
            send = driver.send
            def record(packet):
                if packet[0] == 11 and struct.unpack_from(">d", packet, 1)[0] == thrust:
                    inputs.append(time.monotonic())
                send(packet)
            driver.send = record
            witness.movement_samples.clear()
            launch = witness.entity_positions[boat][0] / 32
            driver.vehicle_input = (thrust, 0.)
            with ThreadPoolExecutor(max_workers=1) as pool:
                def read_rider():
                    while driver.vehicle_input:
                        driver.pump(.1)
                reader = pool.submit(read_rider)
                try:
                    end = time.monotonic() + 16
                    while boat not in witness.destroyed and time.monotonic() < end:
                        witness.pump(.1)
                finally:
                    driver.vehicle_input = False
                reader.result()
            witness.pump(.25)
            assert inputs and witness.movement_samples
            t0 = inputs[0]
            samples = [(round(t-t0, 3), pos[0]/32-launch)
                       for t, _, pos in witness.movement_samples if t >= t0]
            wreck = boat in witness.destroyed
            if wreck:
                witness.wait(salvage)
            print("course", json.dumps(dict(thrust=thrust, launch=launch,
                  inputs=len(inputs), samples=samples, wreck=wreck,
                  wall_seconds=round(witness.destroyed[boat]-t0, 3) if wreck else None)),
                  flush=True)
        elif trial in ("ride", "crash"):
            board()
            driver.wait(lambda: (driver.entity, boat) in driver.mounts)
            driver.pump(0.3)
            driver.vehicle_input = True
            for vec in [(0.0, 0.0), (0.1, 0.0), (0.6, 0.0), (0.3, 0.0)]:
                driver.vehicle_input = vec
                witness.pump(0.65)
                driver.pump(0.08)
                print(
                    "steer",
                    vec,
                    witness.entity_positions[boat],
                    witness.entity_positions.get(driver.entity),
                    flush=True,
                )
            if trial == "crash":
                assert witness.entity_positions[boat][0] > (x + 6) * 32
                driver.vehicle_input = (0.4, 0.0)
                witness.wait(lambda: boat in witness.destroyed, seconds=8)
                witness.pump(0.3)
                witness.wait(salvage)
                print(
                    "impact",
                    witness.entity_positions[boat],
                    "salvage",
                    witness.drops,
                    flush=True,
                )
                return
            board()
            driver.wait(lambda: (driver.entity, -1) in driver.mounts)
            driver.vehicle_input = False
            driver.pump(0.35)
            witness.pump(0.25)
            print(
                "turns",
                witness.body_looks[-18:],
                "wake",
                witness.entity_positions.get(driver.entity),
                flush=True,
            )
            print("left seat", driver.corrections[-1], flush=True)
        elif trial == "break":
            for _ in range(8):
                board(True)
            witness.wait(lambda: boat in witness.destroyed)
            witness.pump(0.35)
            witness.wait(salvage)
            print("salvage", witness.drops, flush=True)
    finally:
        witness.close()
