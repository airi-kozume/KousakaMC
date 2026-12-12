"""Decay flags in original chunk snapshots and leaf item metadata."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import struct


def stage(world, visitors, mode):
    from reference_plots import write_fields
    if mode == "decay":
        blocks = bytearray(4096)
        meta = bytearray(2048)
        heights = [4] * 256
        for y, bid in enumerate([7, 3, 3, 2]):
            blocks[y*256:(y+1)*256] = bytes([bid])*256

        def place(x, y, z, bid, data):
            i = x + 16*z
            pos = i + 256*y
            blocks[pos] = bid
            meta[pos//2] |= data << (4*(pos%2))
            heights[i] = max(heights[i], y+1)

        place(8, 4, 10, 17, 0)
        for i in range(1, 16):
            place(i, 5, 10, 18, 0)
            place(i, 7, 11, 18, 4)
            place(i, 5, 1, 18, 0)
            place(i, 5, 4, 18, 8)
            place(i, 6, 3, 18, 12)
            place(i, 4, 12, 17, 0)
            place(i, 5, 12, 18, 2)
        place(3, 5, 7, 18, 0)
        place(2, 6, 8, 18, 4)
        place(1, 6, 8, 18, 4)
        write_fields(world, [(64, 64, blocks, meta, heights)])
    world.mkdir(exist_ok=True)
    visitors(world, (1032, 4, 1032), offsets=(.5, 2.5),
             equipment=[(0, 359, 0, 0), (1, 278, 33, 1)] if mode == "harvest" else [])


def trial(port, actor, string, mode):
    with closing(type(actor)(port, "Watcher")) as observer:
        peers = actor, observer
        for peer in peers:
            peer.wait(lambda: peer.position is not None and (64, 64) in peer.columns)

        def both(seconds):
            with ThreadPoolExecutor(2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        both(.4)
        if mode == "harvest":
            harvest(actor, observer, string, both)
            return

        def row(peer, y, z):
            return [peer.block((1024+i, y, 1024+z)) for i in range(1, 16)]

        def snapshot(name):
            with closing(type(actor)(port, name)) as guest:
                guest.wait(lambda: guest.position is not None)
                actor.send(bytes([3]) + string("/tp " + name + " QA"))
                guest.wait(lambda: (64, 64) in guest.columns)
                rows = [row(guest, *loc) for loc in
                        [(7, 11), (5, 10), (5, 12), (5, 1), (5, 4), (6, 3), (6, 8)]]
                print(name, [[m if bid == 18 else -1 for bid, m in r] for r in rows], flush=True)
                return rows

        actor.dig((1032, 4, 1034))
        for peer in peers:
            peer.expect({(1032, 4, 1034): (0, 0)})
        both(.1)
        assert row(observer, 7, 11) == [(18, 4)] * 15
        marked = snapshot("LogCheck")
        expected = [(18, 12 if 4 <= x <= 12 else 4) for x in range(1, 16)]
        assert marked[0] == expected
        assert marked[6][:2] == [(18, 4)] * 2
        actor.move(1028.5, 4., 1030.5)
        actor.dig((1027, 5, 1031))
        observer.expect({(1027, 5, 1031): (0, 0)})
        assert snapshot("LeafCheck")[6][:2] == [(18, 4), (18, 12)]
        for n in range(1, 7):
            both(15)
            rows = snapshot(f"Decay{n}")
            assert rows[0] == expected and rows[3] == [(18, 0)] * 15
            assert rows[5] == [(18, 12)] * 15
            if (0, 0) in rows[1] and (0, 0) in rows[4] and (18, 2) in rows[2][3:12]:
                both(.25)
                for peer in peers:
                    assert (0, 0) in row(peer, 5, 10)
                    assert (0, 0) in row(peer, 5, 4)
                return
        raise AssertionError("Expected decay and supported leaf rechecks within 90 seconds")


def harvest(actor, observer, string, both):
    actor.send(bytes([3]) + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    for slot in range(2):
        actor.send(bytes([16]) + struct.pack(">h", slot))
        for species in range(4):
            p = 1030+species, 4, 1034+slot
            observer.select(18, damage=species)
            observer.use((p[0], 3, p[2]), 1, 18, damage=species)
            for peer in actor, observer:
                peer.expect({p: (18, species+4)})
            old = set(observer.drops)
            actor.dig(p)
            if slot == 1:
                actor.send(bytes([14]) + struct.pack(">BiBiB", 2, *p, 1))
            for peer in actor, observer:
                peer.expect({p: (0, 0)})
                peer.wait(lambda: bool(set(peer.drops)-old))
            drops = {i: observer.drops[i] for i in set(observer.drops)-old}
            print(slot, species, drops, flush=True)
            assert len(drops) == 1
            for i, drop in drops.items():
                assert actor.drops[i] == drop and drop[0] == (18, 1, species + 4*slot)
        both(.25)
