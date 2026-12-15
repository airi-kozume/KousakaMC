"""Measure track shape, power, support and cart detection with two protocol-29 players."""

from itertools import combinations


def run(port, builder, trial, origin):
    if trial in ("cart-first","boat-first"):
        from reference_cart_meeting import mixed

        return mixed(port,builder,trial=="boat-first")
    if trial in ("free","stacked","deck","offset","offset-empty"):
        from reference_cart_meeting import off_track

        return off_track(port,builder,trial)
    if trial in ("livestock-seats","livestock-return"):
        from reference_vehicle_animals import seats

        return seats(port,builder,trial=="livestock-return")
    if trial in ("livestock-boats","livestock-cargo"):
        from reference_vehicle_animals import traffic

        return traffic(port,builder,trial=="livestock-boats")
    if trial.startswith("loose-"):
        from reference_vehicle_drops import compare

        return compare(port,builder,trial[6:])
    if trial in ("turnout-up", "turnout-down"):
        from reference_turnout import powered

        return powered(port, builder, trial == "turnout-up")
    if trial == "turnout-trace":
        from reference_turnout import tracking

        return tracking(port, builder)
    if trial == "turnout":
        from reference_turnout import observe

        return observe(port, builder)
    if trial == "meet-bend":
        from reference_cart_meeting import bend

        return bend(port,builder)
    if trial == "meet":
        from reference_cart_meeting import compare

        return compare(port, builder)
    if trial == "hazards":
        from collections import Counter
        from concurrent.futures import ThreadPoolExecutor
        from contextlib import closing

        def observe(peer):
            peer.wait(lambda: len(peer.objects) >= 16)
            broken = {
                i
                for i, (_, _, (x, _, z), _) in peer.objects.items()
                if x < 320 and z < 480
            }
            assert len(broken) == 7
            peer.wait(lambda: broken <= peer.destroyed.keys())
            peer.pump(0.5)
            assert peer.destroyed.keys() & peer.objects.keys() == broken
            counts = Counter(d[0] for d in peer.drops.values())
            print("Cart component and cargo drops", counts)
            assert counts == Counter(
                {
                    (328, 1, 0): 7,
                    (61, 1, 0): 2,
                    (54, 1, 0): 2,
                    (265, 8, 0): 1,
                    (266, 8, 0): 1,
                }
            )
            fields = {i: peer.vehicle_metadata.get(i, {}) for i in broken}
            print("Final observed damage", fields)
            for meta in fields.values():
                assert meta[17] == (10,) and meta[19][0] in (10, 19, 28, 37)
            return broken, peer.drops

        with closing(type(builder)(port, "Watcher")) as b, ThreadPoolExecutor(
            2
        ) as pool:
            a_seen, b_seen = pool.map(observe, (builder, b))
            assert a_seen == b_seen
            with closing(type(builder)(port, "Chief")) as late:
                late.wait(lambda: len(late.objects) >= 9)
                late.pump(0.3)
                assert len(late.objects) == 9
                assert all(
                    x == 368 or (x, y, z) == (144, 107, 496)
                    for _, _, (x, y, z), _ in late.objects.values()
                )
        return
    if trial == "washed":
        from concurrent.futures import ThreadPoolExecutor
        from contextlib import closing

        def observe(peer, fresh=False):
            peer.wait(lambda: len(peer.objects) >= 16)
            markers = sorted(
                peer.objects,
                key=lambda i: (peer.objects[i][2][2], peer.objects[i][2][0]),
            )
            if not fresh:
                peer.pump(3)
            assert not set(markers).intersection(peer.destroyed)
            pos = [peer.entity_positions[i] for i in markers]
            print("Fresh carts" if fresh else "Tracking carts", pos)
            if fresh:
                pairs = [
                    (144, 368),
                    (144, 368),
                    (150, 374),
                    (247, 469),
                    (247, 469),
                    (247, 469),
                    (252, 380),
                    (169, 393),
                ]
                expected = [
                    (x, y, 48 + 64 * n)
                    for n, (wet, dry) in enumerate(pairs)
                    for x, y in ((wet, 107), (dry, 139))
                ]
                assert pos == expected
            else:
                assert pos[:4] == [
                    (144, 107, 48),
                    (368, 139, 48),
                    (144, 107, 112),
                    (368, 139, 112),
                ]
                assert all(y < 145 for _, y, _ in pos)
            return markers

        with closing(type(builder)(port, "Watcher")) as b, ThreadPoolExecutor(
            2
        ) as pool:
            ids, other = pool.map(observe, (builder, b))
            assert ids == other
            with closing(type(builder)(port, "Chief")) as late:
                assert ids == observe(late, True)
        return
    if trial == "recipes":
        from reference_enchanting import recipes

        sides = [1, 3, 4, 6, 7, 9]
        recipes(
            port,
            builder,
            [
                ((66, 16, 0), [(265, sides), (280, [5])]),
                ((27, 6, 0), [(266, sides), (280, [5]), (331, [8])]),
                ((28, 6, 0), [(265, sides), (70, [5]), (331, [8])]),
                ((328, 1, 0), [(265, [1, 3, 4, 5, 6])]),
                ((343, 1, 0), [(61, [2]), (328, [5])]),
                ((342, 1, 0), [(54, [2]), (328, [5])]),
            ],
        )
        return

    witness = type(builder)(port, "Watcher")
    x, y, z = origin
    directions = dict(N=(0, -1), S=(0, 1), W=(-1, 0), E=(1, 0))

    def place(cell, kind):
        bx, by, bz = cell
        builder.select(kind)
        builder.use((bx, by - 1, bz), 1, kind)
        witness.wait(lambda: witness.block(cell) and witness.block(cell)[0] == kind)

    def remove(cell):
        builder.dig(cell)
        witness.expect({cell: (0, 0)})

    def record(label, cells):
        witness.pump(0.18)
        result = {cell: witness.block(cell) for cell in cells}
        builder.expect(result)
        print(label, list(result.values()), flush=True)

    def toggle(lever):
        builder.select(280)
        builder.use(lever, 1, 280)
        witness.pump(0.15)

    try:
        for peer in (builder, witness):
            peer.wait(lambda: peer.position is not None)
        builder.move(x + 2.5, y, z + 2.5)
        witness.move(x - 2.5, y, z + 2.5)
        center = (x, y, z)
        neighbors = {name: (x + dx, y, z + dz) for name, (dx, dz) in directions.items()}
        if trial.startswith("bump-"):
            from reference_trains import compare

            compare(builder, witness, origin, trial, place)
        elif trial.startswith("freight-"):
            from reference_freight import goods

            goods(builder, witness, origin, trial, place)
        elif trial in (
            "engine-resume",
            "engine-burnout",
            "engine-overflow",
            "engine-relight",
        ):
            from reference_minecart import resume_engine

            resume_engine(builder, witness, origin, trial)
        elif trial in (
            "engine",
            "engine-reverse",
            "engine-creative",
            "charcoal",
            "engine-stack",
            "engine-dismantle",
        ):
            from reference_minecart import locomotive

            locomotive(builder, witness, origin, trial, place)
        elif trial in (
            "cart",
            "ride",
            "shove",
            "shove-side",
            "shove-corner",
            "push",
            "grade",
            "brake",
            "boost",
            "chest-cart",
            "furnace-cart",
        ):
            from reference_minecart import measure

            measure(builder, witness, origin, trial, place, record)
        elif trial == "cart-shaft":
            builder.move(x + 0.5, y, z + 2.0)
            place(center, 66)
            builder.select(328)
            builder.use(center, 1, 328)
            witness.wait(lambda: any(obj[0] == 10 for obj in witness.objects.values()))
            cart = next(i for i, obj in witness.objects.items() if obj[0] == 10)
            witness.trace_entity = cart
            remove(center)
            witness.pump(0.8)
            print("cart resting on grass", witness.entity_positions[cart], flush=True)
            for h in range(y - 1, -1, -1):
                remove((x, h, z))
            witness.wait(lambda: cart in witness.destroyed, 14)
            print(
                "last position before removal",
                witness.entity_positions.get(cart),
                "last samples",
                witness.movement_samples[-6:],
                "drops",
                witness.drops,
                flush=True,
            )
        elif trial.startswith("boost-"):
            from reference_grade import trial as grade
            grade(port, builder, witness, origin, trial, place)
        elif trial == "curve-down":
            place((x - 1, y, z), 1)
            place((x - 1, y + 1, z), 66)
            for dx, dz in ((0, 0), (1, 0), (1, 1), (1, 2), (1, 3), (1, 4)):
                place((x + dx, y, z + dz), 66)
            builder.move(x + 0.5, y, z - 3.0)
            witness.move(x - 2.0, y, z + 2.0)
            builder.select(328)
            builder.use(center, 1, 328)
            witness.wait(lambda: any(obj[0] == 10 for obj in witness.objects.values()))
            cart = next(i for i, obj in witness.objects.items() if obj[0] == 10)
            witness.trace_entity = cart
            witness.pump(4.0)
            print(
                "curved descent",
                witness.entity_positions[cart],
                "trace",
                witness.movement_samples,
                flush=True,
            )
        elif trial == "reopen-station":
            import struct
            from reference_gameplay import string

            builder.send(bytes([3]) + string("/op Watcher"))
            builder.move(x + 0.5, y, z + 2.5)
            witness.move(x + 1.5, y, z + 2.5)
            for peer in (builder, witness):
                peer.wait(lambda: any(obj[0] == 10 for obj in peer.objects.values()))
            cart = next(i for i, obj in builder.objects.items() if obj[0] == 10)
            witness.trace_entity = cart
            builder.send(bytes([7]) + struct.pack(">iiB", builder.entity, cart, 0))
            builder.wait(lambda: (builder.entity, cart) in builder.mounts)
            builder.pump(0.4)
            builder.vehicle_input = True
            witness.wait(
                lambda: witness.block((x, y, z + 1))
                and witness.block((x, y, z + 1))[0] == 69
            )
            witness.select(280)
            witness.use((x, y, z + 1), 1, 280)
            witness.wait(
                lambda: witness.block((x, y, z)) and witness.block((x, y, z))[1] & 8
            )
            witness.pump(3.2)
            print(
                "post-brake cart",
                witness.entity_positions[cart],
                "rider",
                witness.entity_positions[builder.entity],
                "flags",
                witness.flags.get(builder.entity),
                "wire trace",
                witness.movement_samples,
                flush=True,
            )
            print(
                "line",
                [witness.block((x + i, y, z)) for i in range(-1, 13)],
                flush=True,
            )
            builder.send(bytes([7]) + struct.pack(">iiB", builder.entity, cart, 0))
            builder.wait(lambda: (builder.entity, -1) in builder.mounts)
            print("original mounted and dismounted the saved cart", flush=True)
        elif trial in ("handoff", "reopen"):
            if trial == "handoff":
                for dx, dz in ((0, -1), (0, 1), (1, 0), (0, 0)):
                    place((x + dx, y, z + dz), 66)
                place((x - 1, y, z), 69)
                toggle((x - 1, y, z))
            for peer in (builder, witness):
                peer.expect({center: (66, 9), neighbors["E"]: (66, 1)})
            print("Both peers received powered NE turnout", flush=True)
            if trial == "reopen":
                toggle((x - 1, y, z))
                for peer in (builder, witness):
                    peer.expect({center: (66, 6), neighbors["E"]: (66, 1)})
                print(
                    "Both peers switched the imported turnout toward the south",
                    flush=True,
                )
        elif trial in ("press", "bridge", "shelf"):
            import struct

            builder.move(x + 0.5, y, z - 2.5)
            builder.send(bytes([12]) + struct.pack(">ffB", 90.0, 0.0, 1))
            place(center, 33)
            moving = neighbors["E"]
            destination = (x + 2, y, z)
            if trial == "shelf":
                place(moving, 1)
                place((x + 1, y + 1, z), 66)
            else:
                if trial == "bridge":
                    remove((x + 2, y - 1, z))
                place(moving, 66)
            place(neighbors["S"], 69)
            toggle(neighbors["S"])
            witness.pump(0.4)
            record(trial, [moving, destination, (x + 1, y + 1, z), (x + 2, y + 1, z)])
            print("dropped", witness.drops, flush=True)
        elif trial == "supports":
            cell = (x, y + 1, z)
            for block in (
                1,
                20,
                18,
                89,
                44,
                60,
                85,
                33,
                53,
                79,
                86,
                17,
                123,
                46,
                98,
                5,
            ):
                place(center, block)
                builder.select(66)
                builder.use(center, 1, 66)
                record(f"rail on {block}", [cell])
                if witness.block(cell)[0]:
                    remove(cell)
                remove(center)
        elif trial == "water":
            place(center, 66)
            builder.select(8)
            builder.use((x, y - 1, z - 1), 1, 8)
            witness.pump(1.0)
            record("water flow across rail", [center, neighbors["N"]])
            print("items", witness.drops, flush=True)
        elif trial == "junctions":
            # Attach the lever over the junction so all four track approaches remain available.
            pillar = neighbors["E"]
            over = (pillar[0], y + 1, pillar[2])
            place(pillar, 1)
            place(over, 1)
            remove(pillar)
            lever = (x, y + 1, z)
            builder.select(69)
            builder.use(over, 4, 69)
            witness.wait(lambda: witness.block(lever) and witness.block(lever)[0] == 69)
            for count in (2, 3, 4):
                for arms in combinations("NSWE", count):
                    for d in arms:
                        place(neighbors[d], 66)
                    place(center, 66)
                    record(
                        "".join(arms) + " off", [center] + [neighbors[d] for d in arms]
                    )
                    toggle(lever)
                    record(
                        "".join(arms) + " on", [center] + [neighbors[d] for d in arms]
                    )
                    toggle(lever)
                    remove(center)
                    for d in arms:
                        remove(neighbors[d])
        elif trial in ("connections", "rigid", "incremental"):
            for arms in (
                list(combinations("NSWE", 2))
                + list(combinations("NSWE", 3))
                + [tuple("NSWE")]
            ):
                if trial == "incremental":
                    place(center, 66)
                for d in arms:
                    place(neighbors[d], 66)
                if trial != "incremental":
                    place(center, 27 if trial == "rigid" else 66)
                record("".join(arms), [center] + [neighbors[d] for d in arms])
                remove(neighbors[arms[0]])
                record("remove " + arms[0], [center])
                remove(center)
                for d in arms[1:]:
                    remove(neighbors[d])
        elif trial == "slopes":
            for kind in (66, 27, 28):
                for d, (dx, dz) in directions.items():
                    p = neighbors[d]
                    high = (p[0], y + 1, p[2])
                    place(p, 1)
                    place(high, kind)
                    place(center, kind)
                    record(f"ascending {d} kind {kind}", [center, high])
                    remove(p)
                    record("lost uphill support", [center, high])
                    if witness.block(center)[0]:
                        remove(center)
        elif trial in ("power", "power-break"):
            track = [(x + i, y, z) for i in range(13)]
            for rail in track:
                builder.move(rail[0] + 0.5, y, z + 2.5)
                place(rail, 27)
            for i in (9, 6, 3, 0):
                builder.move(x + i + 0.5, y, z + 2.5)
                builder.pump(0.06)
            lever = (x, y, z + 1)
            place(lever, 69)
            toggle(lever)
            record("powered from end", track)
            if trial == "power-break":
                builder.move(x + 4.5, y, z + 2.5)
                remove(track[4])
                record("cut", track)
                place(track[4], 66)
                record("normal rail insert", track)
            else:
                toggle(lever)
                record("switched off", track)
        elif trial == "detector":
            place(center, 28)
            lamp = (x + 1, y, z)
            place(lamp, 123)
            builder.move(x + 0.5, y, z + 0.5)
            record("player on detector", [center, lamp])
            builder.move(x + 2.5, y, z + 0.5)
            builder.select(328)
            builder.use(center, 1, 328)
            record("cart on detector", [center, lamp])
            print("Observer objects", witness.objects, flush=True)
    finally:
        witness.close()
