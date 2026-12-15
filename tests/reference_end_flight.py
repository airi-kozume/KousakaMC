"""Run python3 tests/reference_end_flight.py /path/to/server.jar.

A Creative flyer uses two portals in sequence. An intermediate
login checks flight at the End platform. The original
server disabled flight at credits acknowledgement and returned the player
near world spawn instead of restoring the earlier Overworld position.
"""

from contextlib import closing
from pathlib import Path
import struct
import sys
from tempfile import TemporaryDirectory
import time

from reference_end_transfer import game, portal, server, transfer


WALKING = (1, 0, 1, 1)
FLYING = (1, 1, 1, 1)
CENTER = (100, 52, 4)


class Traveller(game.ReferencePlayer):
    def __init__(self, port):
        self.poses = []
        super().__init__(port)

    def unpack(self, layout):
        fields = super().unpack(layout)
        if layout == ">ddddffB":
            x, _, y, z, yaw, pitch, _ = fields
            self.poses.append((x, y, z, yaw, pitch))
        return fields

    def enter(self):
        self.packet_trace = []
        self.abilities.clear()
        self.reasons.clear()
        self.respawns.clear()
        self.poses.clear()
        # Deliberately use a nonzero look and airborne movement at both portals.
        self.send(b"\x0d" + struct.pack(">ddddffB", 100.5, 52.2, 53.82, 4.5, 60., 15., 0))


def reach_end(player):
    player.wait(lambda: player.block(CENTER) == (119, 0), seconds=20)
    print("Origin", player.poses, player.spawn, player.abilities, flush=True)
    assert player.login_dimension == 0 and player.abilities == [WALKING]
    assert player.poses == [(98.5, 52, 4.5, 0, 0)]
    player.send(bytes([202, *FLYING]))
    player.grounded = False
    player.pump(.5)
    player.enter()
    player.wait(lambda: player.respawns and len(player.poses) >= 2, seconds=20)
    player.pump(1.1)
    print("Arrival", transfer(player), player.poses, player.abilities, flush=True)
    assert transfer(player)[:3] == [13, 9, 13] and not player.abilities
    assert player.respawns == [((1, 1, 1, 256), "flat")]
    assert player.poses[0] == (100, 50, 0, 0, 0)
    assert player.poses[1] == (100, 49, 0, 90, 0)


def leave_end(player, witness):
    witness.wait(lambda: witness.players.get("QA") == player.entity)
    player.grounded = False
    player.enter()
    player.wait(lambda: (4, 0) in player.reasons)
    witness.wait(lambda: player.entity in witness.destroyed)
    player.pump(.4)
    assert not transfer(player)
    player.send(b"\x09" + struct.pack(">ibbH", 1, 1, 1, 256) + game.string("default"))
    player.wait(lambda: player.respawns and player.poses, seconds=20)
    player.pump(1.1)
    print("Back", transfer(player), player.poses, player.abilities, player.respawns, flush=True)
    assert transfer(player) == [202, 202, 9, 13]
    assert player.abilities == [WALKING, WALKING]
    assert player.respawns == [((0, 1, 1, 256), "flat")]
    assert not witness.respawns and (4, 0) not in witness.reasons
    return player.poses[0]


def run(root, jar):
    world = root / "world"
    portal(world, 6)
    portal(world / "DIM1", 6)
    game.stage_visitors(world, (97, 52, 4), 0, names=("QA",))
    game.stage_visitors(world, (100, 52, 4), 1, names=("Watcher",))
    with server(jar, root) as port, closing(game.ReferencePlayer(port, "Watcher")) as witness:
        witness.wait(lambda: witness.block(CENTER) == (119, 0), seconds=20)
        with closing(Traveller(port)) as player:
            reach_end(player)
        time.sleep(.6)
        with closing(Traveller(port)) as player:
            player.wait(lambda: player.block(CENTER) == (119, 0), seconds=20)
            player.pump(.4)
            print("End login", player.login_dimension, player.poses, player.abilities, flush=True)
            assert player.login_dimension == 1 and player.abilities == [FLYING]
            assert player.poses[0][:3] == (100, 49, 0)
            returned = leave_end(player, witness)
        time.sleep(.6)
        with closing(Traveller(port)) as player:
            player.wait(lambda: player.poses)
            player.pump(.4)
            print("After login", player.login_dimension, player.poses, player.spawn, player.abilities, flush=True)
            assert player.login_dimension == 0 and player.abilities == [WALKING]
            assert player.poses == [returned]
            x, y, z, yaw, pitch = returned
            sx, sy, sz = player.spawn
            assert abs(x - sx) <= 11 and abs(z - sz) <= 11
            assert abs(y - sy - 1.62) < .001 and yaw == pitch == 0


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(tmp), Path(sys.argv[1]).resolve())
