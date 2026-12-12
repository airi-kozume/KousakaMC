"""Observe operator decisions, admission and files in a disposable original server."""

import time


def trial(port, operator, string, root, mode):
    if mode == "spawn":
        return spawn_trial(port, operator, string)
    last_connection = {}

    def connect(name, octet, accept):
        # The original closes rapid repeat connections from the same source before handshake.
        elapsed = time.monotonic() - last_connection.get(octet, 0)
        if elapsed < 5.5:
            time.sleep(5.5 - elapsed)
        last_connection[octet] = time.monotonic()
        peer = type(operator)(port, name, ("127.0.0." + str(octet), 0))
        try:
            peer.wait(lambda: peer.position is not None)
        except ConnectionError:
            assert peer.disconnect_reason is not None
        print(
            "Connect",
            name,
            "position",
            peer.position,
            "disconnect",
            peer.disconnect_reason,
            flush=True,
        )
        assert (peer.position is not None) == accept
        return peer

    def command(peer, text):
        start = len(peer.chats)
        peer.send(bytes([3]) + string("/" + text))
        peer.pump(0.3)
        print("Command", text, peer.chats[start:], flush=True)

    def disconnect(peer):
        try:
            peer.wait(lambda: peer.disconnect_reason is not None)
        except ConnectionError:
            assert peer.disconnect_reason is not None
        print("Disconnect", peer.disconnect_reason, flush=True)
        peer.close()

    def files():
        for name in (
            "banned-players.txt",
            "ops.txt",
            "white-list.txt",
            "banned-ips.txt",
        ):
            p = root / name
            if p.exists():
                print(
                    "File",
                    name,
                    [
                        line
                        for line in p.read_text().splitlines()
                        if line and not line.startswith("#")
                    ],
                    flush=True,
                )

    operator.wait(lambda: operator.position is not None)
    if mode == "listed":
        connect("Witness", 3, True).close()
        connect("Guest", 4, False).close()
        command(operator, "whitelist add Guest")
        connect("Guest", 5, True).close()
        command(operator, "whitelist remove Guest")
        connect("Guest", 6, False).close()
        command(operator, "op Guest")
        connect("Guest", 7, True).close()
        command(operator, "deop Guest")
        command(operator, "whitelist off")
        connect("Guest", 8, False).close()
        return
    visitor = connect("Visitor", 2, True)
    witness = connect("Witness", 3, True)
    try:
        command(visitor, "ban QA")
        command(operator, "ban Visitor")
        disconnect(visitor)
        connect("vIsItOr", 2, False).close()
        files()
        command(operator, "pardon visitor")
        visitor = connect("Visitor", 2, True)
        command(operator, "whitelist add Witness")
        command(operator, "whitelist on")
        command(operator, "whitelist list")
        visitor.close()
        time.sleep(0.3)
        # This original writes the property immediately but still admits the unlisted visitor.
        connect("Visitor", 2, True).close()
        command(operator, "op Visitor")
        visitor = connect("Visitor", 2, True)
        command(visitor, "say Local operator")
        command(operator, "deop Visitor")
        command(visitor, "ban QA")
        command(operator, "whitelist remove Witness")
        command(operator, "whitelist off")
        command(operator, "ban-ip 127.0.0.2")
        # Observe whether a connected player immediately loses its socket.
        try:
            visitor.pump(0.5)
        except ConnectionError:
            assert visitor.disconnect_reason is not None
        print("IP ban current peer", visitor.disconnect_reason, flush=True)
        visitor.close()
        connect("Scout", 2, False).close()
        command(operator, "pardon-ip 127.0.0.2")
        visitor = connect("Scout", 2, True)
        files()
    finally:
        visitor.close()
        witness.close()


def spawn_trial(port, op, string):
    from contextlib import closing

    with closing(type(op)(port, "Builder")) as builder:
        for peer in op, builder:
            peer.wait(lambda: peer.position is not None)
            peer.select(1)
            peer.wait(lambda: peer.slots.get((0, 36)) == (1, 1, 0))
            print("Spawn", peer.spawn, peer.position, flush=True)
        sx, _, sz = op.spawn
        for dx, dz in [
            (0, 0),
            (16, 0),
            (17, 0),
            (16, 16),
            (16, 17),
            (-16, 0),
            (-17, 0),
        ]:
            x, z = sx + dx, sz + dz
            for peer in op, builder:
                ax, az = peer.position
                count = max(abs(x + 2 - ax), abs(z - az)) // 4 + 1
                for i in range(1, count + 1):
                    peer.move(
                        ax + 0.5 + (x + 2 - ax) * i / count,
                        4.0,
                        az + 0.5 + (z - az) * i / count,
                    )
                peer.position = (x + 2, z)
            tile = (x, 4, z)
            builder.changes.pop(tile, None)
            builder.use((x, 3, z), 1, 1)
            builder.wait(lambda: tile in builder.changes)
            op.pump(0.15)
            print(
                "Place", dx, dz, builder.changes[tile], op.changes.get(tile), flush=True
            )
            inside = max(abs(dx), abs(dz)) <= 16
            assert builder.changes[tile] == (int(not inside), 0)
            assert op.changes.get(tile) == (None if inside else (1, 0))
            if inside:
                op.use((x, 3, z), 1, 1)
                builder.wait(lambda: builder.changes.get(tile) == (1, 0))
            builder.pump(0.15)
            builder.changes.pop(tile)
            builder.dig(tile)
            builder.wait(lambda: tile in builder.changes)
            builder.pump(0.15)
            op.pump(0.15)
            print(
                "Dig", dx, dz, builder.changes[tile], op.changes.get(tile), flush=True
            )
            assert op.changes[tile] == builder.changes[tile] == (int(inside), 0)
        # Last target is just outside, west of spawn. Place eastward into the square.
        nearby = (sx - 17, 4, sz + 1)
        edge = (sx - 16, 4, sz + 1)
        op.use((nearby[0], 3, nearby[2]), 1, 1)
        builder.wait(lambda: builder.changes.get(nearby) == (1, 0))
        builder.use(nearby, 5, 1)
        builder.pump(0.3)
        op.pump(0.3)
        print(
            "Outside toward inside",
            builder.changes.get(edge),
            op.changes.get(edge),
            flush=True,
        )
        assert builder.changes[edge] == op.changes[edge] == (1, 0)
        op.send(b"\x03" + string("/deop QA"))
        op.pump(0.4)
        op.dig((sx - 16, 4, sz))
        builder.pump(0.3)
        op.pump(0.3)
        print(
            "No operators",
            op.chats,
            op.changes.get((sx - 16, 4, sz)),
            builder.changes.get((sx - 16, 4, sz)),
            flush=True,
        )
        assert op.changes[sx - 16, 4, sz] == builder.changes[sx - 16, 4, sz] == (1, 0)
