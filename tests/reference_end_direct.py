"""Replay both Creative End crossings on one connection with coincident and separate portals."""

from contextlib import closing
from pathlib import Path
import struct
import sys
from tempfile import TemporaryDirectory

from reference_end_flight import FLYING, WALKING, Traveller
from reference_end_transfer import game, portal, server, transfer


def step(player, x, y, z):
    player.send(b"\x0b" + struct.pack(">ddddB", x, y, y + 1.62, z, player.grounded))
    player.pump(.2)


def cross(player, witness, center, flying):
    player.wait(lambda: player.block((100, 52, 4)) == (119, 0), seconds=20)
    if flying:
        player.send(bytes([202, *FLYING]))
        player.grounded = False
    player.pump(.4)
    assert player.abilities == [WALKING]
    # Keep the same trace and automatic 0d acknowledgements through both
    # crossings. Calling enter() again would discard earlier reason packets.
    player.enter()
    player.wait(lambda: player.respawns and len(player.poses) >= 2, seconds=20)
    player.pump(1.1)
    witness.wait(lambda: witness.players.get("QA") == player.entity)
    witness.pump(.4)
    print("Before further movement", center, flying, player.poses, player.reasons,
          [p for p in player.packet_trace if p in (13, 9, 70)], flush=True)
    assert player.respawns == [((1, 1, 1, 256), "flat")]
    assert player.poses[0][:3] == (100, 50, 0)
    assert player.poses[1][:3] == (100, 49, 0)
    if center[0] == 100:
        assert (4, 0) in player.reasons
    else:
        assert (4, 0) not in player.reasons and player.entity not in witness.destroyed
        assert player.block(center) == (119, 0)
        # Synthetic position samples across the gap to the second chunk.
        for y in (49, 52, 54):
            step(player, 100, y, 0)
        for i in range(1, 4):
            step(player, 100 - 4 * i, 54, i)
        step(player, 86.5, 52.2, 4.5)
        witness.wait(lambda: witness.entity_positions.get(player.entity) == (2768, 1670, 144))
        player.pump(.4)
        print("Beside portal", witness.entity_positions[player.entity], player.reasons, flush=True)
        assert (4, 0) not in player.reasons
        step(player, 84.5, 52.2, 4.5)
        player.wait(lambda: (4, 0) in player.reasons)
    witness.wait(lambda: player.entity in witness.destroyed)
    player.pump(.4)
    before = transfer(player)
    assert before[:3] == [13, 9, 13] and all(p == 13 for p in before[3:])
    assert not player.abilities
    assert not witness.respawns and (4, 0) not in witness.reasons
    assert witness.block(center) == (119, 0)
    pose_count = len(player.poses)
    player.send(b"\x09" + struct.pack(">ibbH", 1, 1, 1, 256) + game.string("default"))
    player.wait(lambda: len(player.respawns) == 2 and len(player.poses) > pose_count, seconds=20)
    player.pump(1.1)
    after = transfer(player)[len(before):]
    print("Return", after, player.abilities, player.poses[-1], flush=True)
    assert after == [202, 202, 9, 13]
    assert player.abilities == [WALKING, WALKING]
    assert player.respawns[-1] == ((0, 1, 1, 256), "flat")


def run(root, jar, chunk, flying):
    world = root / "world"
    portal(world, 6)
    portal(world / "DIM1", chunk)
    x = 16 * chunk + 4
    game.stage_visitors(world, (97, 52, 4), 0, names=("QA",))
    game.stage_visitors(world, (x, 52, 4), 1, names=("Watcher",))
    with server(jar, root) as port, closing(game.ReferencePlayer(port, "Watcher")) as witness:
        center = (x, 52, 4)
        witness.wait(lambda: witness.block(center) == (119, 0), seconds=20)
        with closing(Traveller(port)) as player:
            cross(player, witness, center, flying)


if __name__ == "__main__":
    for chunk in (5, 6):
        for flying in (True, False):
            with TemporaryDirectory() as tmp:
                run(Path(tmp), Path(sys.argv[1]).resolve(), chunk, flying)
