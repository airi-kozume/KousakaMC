"""Compare public actions and directed messages on three independent connections."""

from contextlib import closing


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b, closing(type(a)(port, "Bystander")) as c:
        peers = a, b, c
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
            peer.pump(.15)
            peer.chats.clear()
        for line, expected in [
            ("/me waves", [["* Watcher waves"]] * 3),
            ("/tell qA a secret", [["§7Watcher whispers a secret"], [], []]),
            ("/tell watcher myself", [[], ["§7Watcher whispers myself"], []]),
            ("/tell Missing quiet", [[], ["§cThere's no player by that name online."], []]),
            ("/tell QA", [[], [], []]),
            ("/TELL QA Hi", [["§7Watcher whispers Hi"], [], []]),
            ("/ME nods", [["* Watcher nods"]] * 3),
            ("/me", [[], [], []]),
        ]:
            b.send(b"\x03" + string(line))
            # A public message after the command provides an ordering check
            # on all three connections, including the silent bystander.
            b.send(b"\x03" + string("done"))
            for peer, messages in zip(peers, expected):
                peer.wait(lambda: "<Watcher> done" in peer.chats)
                assert peer.chats == messages + ["<Watcher> done"], (line, peer.chats)
                peer.chats.clear()
            print("Accepted", line, flush=True)
            # Keep bursts below the historical chat rate limit.
            b.pump(1.9)
