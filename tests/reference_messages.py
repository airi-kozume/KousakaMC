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


def self_respawn(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
            peer.status_events = []
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        b.select(4, count=3)
        a.wait(lambda: a.equipment.get((b.entity, 0)) == (4, 0))
        if mode != "creative":
            a.send(b"\x03" + string("/gamemode Watcher 0"))
            b.wait(lambda: b.mode == 0)
        if mode != "early":
            b.pump(4)
        a.pump(.1)
        for peer in a, b:
            peer.chats.clear()
        b.send(b"\x03" + string("/kill"))
        for peer in a, b:
            peer.pump(1.25)
            hurt = [s for _, target, s in peer.status_events if target == b.entity]
            drops = [d[0] for d in peer.drops.values() if d[0][0] == 4]
            dead = mode == "survival"
            print(mode, peer.entity, peer.health, hurt, drops, peer.chats, flush=True)
            assert hurt == ([2] if dead else [])
            assert ("Watcher died" in peer.chats) == dead
            assert drops == ([(4, 3, 0)] if dead else [])
        assert a.health[0] == 20
        assert b.health[0] == (-980 if dead else 20)


def sneak(port, actor):
    import struct
    actor.wait(lambda: actor.position is not None)
    with closing(type(actor)(port, "Watcher")) as watcher:
        watcher.wait(lambda: watcher.players.get("QA") == actor.entity)
        actor.wait(lambda: "Watcher" in actor.players)
        for p in (actor, watcher):
            p.pump(.2)
            p.flag_events.clear()

        def send(op):
            actor.send(b"\x13" + struct.pack(">iB", actor.entity, op))

        def trace(p):
            return [flags for eid, flags in p.flag_events if eid == actor.entity]

        for op, expected in ((1, 2), (1, 2), (4, 10), (2, 8), (1, 10), (5, 2)):
            send(op)
            for p in (actor, watcher):
                p.wait(lambda: p.flags.get(actor.entity) == expected)
                if op == 1:
                    p.pump(.1)
        with closing(type(actor)(port, "Bystander")) as late:
            late.wait(lambda: "QA" in late.players)
            late.pump(1)
            print("Late observer initial flags", late.flags.get(actor.entity), flush=True)
            send(2)
            for p in (actor, watcher, late):
                p.wait(lambda: p.flags.get(actor.entity) == 0)
                print("Sneak and sprint", p.entity, trace(p), flush=True)
            assert trace(actor) == trace(watcher) == [2, 10, 8, 10, 2, 0]
            assert trace(late)[-1] == 0
