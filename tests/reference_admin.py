"""Observe operator decisions, admission and files in a disposable original server."""

import time


def trial(port, operator, string, root, mode):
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
