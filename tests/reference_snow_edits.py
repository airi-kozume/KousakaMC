"""Paired observations of placed snow and block clicks through a layer."""
from contextlib import closing


def trial(port, author, string, mode):
    with closing(type(author)(port, "Watcher")) as reader:
        for peer in author, reader:
            peer.wait(lambda: peer.position is not None)
        author.send(b"\x03" + string("/tp Watcher QA"))
        reader.wait(lambda: len(reader.corrections) > 1)
        x, z = author.position
        floor, layer, top = [(x, y, z + 2) for y in (3, 4, 5)]
        west = x - 1, 4, z + 2

        def place(p, face, item):
            author.select(item)
            author.use(p, face, item)

        def both(p, expected):
            for peer in author, reader:
                peer.expect({p: expected})

        def check(p, expected):
            for peer in author, reader:
                peer.pump(.15)
                assert peer.block(p) == expected, (p, peer.block(p), expected)

        def remove(p):
            author.dig(p)
            both(p, (0, 0))

        if mode == "inventory":
            author.select(78, count=5, damage=7)
            author.send(b"\x03" + string("/gamemode QA 0"))
            author.wait(lambda: author.mode == 0)
            for pos in floor, layer, layer, floor:
                author.use(pos, 1, 78, damage=7)
                check(layer, (78, 0))
                assert author.slots.get((0, 36)) == (78, 4, 7)
                assert reader.block(top) == (0, 0)
                print("Used at", pos, "remaining", author.slots[0, 36], flush=True)
            return

        if mode == "materials":
            for item in (1, 18, 35, 46, 80, 85, 113, 20, 79, 102, 44, 53):
                place(floor, 1, item)
                author.wait(lambda: author.block(layer) is not None and author.block(layer)[0] == item)
                place(layer, 1, 78)
                accepted = item in (1, 18, 35, 46, 80)
                check(top, (78, 0) if accepted else (0, 0))
                remove(layer)
                check(top, (0, 0))
                for peer in author, reader:
                    assert not any(d[0][0] in (78, 332) for d in peer.drops.values())
                print("Support", item, "accepted", accepted, flush=True)
            return

        place((x-1, 3, z+2), 1, 1)
        both(west, (1, 0))
        for clicked, face, item, expected in [
            (layer, 5, 1, (1, 0)), (layer, 0, 44, (44, 0)),
            (layer, 1, 323, (78, 0)), (layer, 1, 324, (78, 0)),
            (layer, 5, 50, (50, 5)), (layer, 5, 331, (55, 0)),
            (west, 5, 331, (78, 0)), (west, 5, 50, (50, 1)),
            (west, 5, 323, (68, 5)), (floor, 1, 323, (63, 8)),
        ]:
            place(floor, 1, 78)
            both(layer, (78, 0))
            place(clicked, face, item)
            check(layer, expected)
            assert reader.block(top) == (0, 0)
            print(clicked, face, item, expected, flush=True)
            remove(layer)
