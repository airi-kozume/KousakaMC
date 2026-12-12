"""Observe standing and wall signs across an actual save and two restarts."""
from contextlib import closing
import struct


def trial(port, author, string, mode):
    with closing(type(author)(port, "Watcher")) as watcher:
        peers = author, watcher
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        post = (15, 4, 9)
        standing = (15, 5, 9)
        wall = (16, 4, 9)
        end = (17, 4, 9)
        fixed = (13, 4, 9)
        mounts = [
            (post, 1, standing, (63, 8), "Standing"),
            (post, 5, wall, (68, 5), "Wall"),
            (wall, 5, end, (68, 5), "Extension"),
            ((13, 3, 9), 1, fixed, (63, 8), "Keep"),
        ]
        if mode == "write":
            author.select(85)
            author.use((15, 3, 9), 1, 85)
            for peer in peers:
                peer.expect({post: (85, 0)})
            author.select(323)
        for base, face, p, expected, label in mounts:
            if mode == "check" and p != fixed:
                for peer in peers:
                    peer.expect({p: (0, 0)})
                continue
            if mode == "write":
                author.use(base, face, 323)
            for peer in peers:
                peer.expect({p: expected})
            lines = (label, "Crossing", "Chunk edge", "125")
            if mode == "write":
                author.send(bytes([130]) + struct.pack(">ihi", *p) + b"".join(map(string, lines)))
            for peer in peers:
                peer.wait(lambda: peer.signs.get(p) == lines)
            print(mode, p, author.signs[p], watcher.signs[p], flush=True)
        if mode == "remove":
            author.dig(post)
            observed = []
            for peer in peers:
                peer.expect({p: (0, 0) for p in (post, standing, wall, end)})
                peer.wait(lambda: len([d for d in peer.drops.values() if d[0][0] == 323]) >= 3)
                drops = {eid: d[:2] for eid, d in peer.drops.items() if d[0][0] == 323}
                assert len(drops) == 3 and all(d[0] == (323, 1, 0) for d in drops.values())
                observed.append(drops)
            assert observed[0] == observed[1]
            print("Both saw", observed[0], flush=True)
        if mode == "check":
            for peer in peers:
                peer.pump(0.25)
                assert all(p not in peer.signs for p in (standing, wall, end))
