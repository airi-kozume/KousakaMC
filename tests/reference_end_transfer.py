"""Trace both End transfers on a local original server. Pass the original server.jar."""
from contextlib import closing
import hashlib
from pathlib import Path
import struct
import sys
import tempfile
import zlib

import reference_gameplay as game
from reference_fall_restart import server


def portal(world, cx):
    """One populated Anvil chunk with an active portal on a stone floor."""
    def tag(kind, key, payload):
        return struct.pack(">BH", kind, len(key)) + key.encode() + payload

    def array(key, data):
        return tag(7, key, struct.pack(">i", len(data)) + data)

    blocks = bytearray(4096)
    blocks[:1024] = bytes([1]) * 1024
    blocks[1024 + 4 * 16 + 4] = 119
    section = (
        tag(1, "Y", bytes([3]))
        + array("Blocks", blocks)
        + array("Data", bytes(2048))
        + array("BlockLight", bytes(2048))
        + array("SkyLight", bytes(512) + b"\xff" * 1536)
        + bytes(1)
    )
    tile = tag(8, "id", b"\x00\x09Airportal") + b"".join(
        tag(3, key, struct.pack(">i", n)) for key, n in zip("xyz", (4 + cx * 16, 52, 4))
    ) + bytes(1)
    level = (
        tag(3, "xPos", struct.pack(">i", cx)) + tag(3, "zPos", bytes(4))
        + tag(1, "TerrainPopulated", bytes([1]))
        + tag(4, "LastUpdate", bytes(8))
        + array("Biomes", bytes([1]) * 256)
        + tag(11, "HeightMap", struct.pack(">257i", 256, *([52] * 256)))
        + tag(9, "Sections", struct.pack(">Bi", 10, 1) + section)
        + tag(9, "Entities", struct.pack(">Bi", 10, 0))
        + tag(9, "TileEntities", struct.pack(">Bi", 10, 1) + tile)
        + bytes(1)
    )
    payload = b"\x02" + zlib.compress(tag(10, "", tag(10, "Level", level) + bytes(1)))
    sector = struct.pack(">i", len(payload)) + payload
    assert len(sector) <= 4096
    region = world / "region"
    region.mkdir(parents=True)
    (region / "r.0.0.mca").write_bytes(
        bytes(4 * cx) + struct.pack(">I", (2 << 8) | 1)
        + bytes(8188 - 4 * cx) + sector.ljust(4096, bytes(1))
    )


def transfer(peer):
    return [p for p in peer.packet_trace if p in (0x06, 0x09, 0x0D, 0xCA)]


def trial(port, player, watcher, mode, exiting, center):
    for peer, other in ((player, "Watcher"), (watcher, "QA")):
        peer.wait(lambda: peer.block(center) == (119, 0) and other in peer.players, seconds=20)
        peer.pump(.4)
        assert peer.login_dimension == int(exiting) and peer.mode == mode
        peer.packet_trace = []
        peer.abilities.clear()
    assert watcher.players["QA"] == player.entity and player.entity not in watcher.destroyed
    corrections = len(player.corrections)
    player.move(center[0] + .5, center[1] + .2, center[2] + .5)
    if exiting:
        player.wait(lambda: (4, 0) in player.reasons)
        watcher.wait(lambda: player.entity in watcher.destroyed)
        player.pump(.3)
        assert not transfer(player)
        player.send(b"\x09" + struct.pack(">ibbH", 1, 1, mode, 256) + game.string("default"))
    player.wait(lambda: player.respawns and len(player.corrections) > corrections, seconds=20)
    player.pump(1.1)
    watcher.wait(lambda: player.entity in watcher.destroyed)
    watcher.pump(.5)
    sequence = transfer(player)
    positions = [(x, y, z) for x, _, y, z in player.corrections[corrections:]]
    print("exit" if exiting else "entry", "mode", mode, bytes(sequence).hex(" "),
          "abilities", player.abilities, "feet", positions,
          "observer destroyed", player.entity, flush=True)
    assert not transfer(watcher) and (4, 0) not in watcher.reasons
    assert watcher.block(center) == (119, 0)
    assert player.respawns == [((int(not exiting), 1, mode, 256), "flat")]
    if exiting:
        assert sequence == [0xCA, 0xCA, 0x09, 0x0D]
        assert player.abilities == [(mode, 0, mode, mode)] * 2
    else:
        assert sequence[:3] == [0x0D, 0x09, 0x0D]
        # Acknowledging the first position can elicit a repeated correction.
        assert all(p == 0x0D for p in sequence[3:])
        assert positions[0] == (100, 50, 0)
        assert all(p == (100, 49, 0) for p in positions[1:])
        player.wait(lambda: player.block((100, 48, 0)) == (49, 0), seconds=20)


def run(jar, mode, exiting):
    with tempfile.TemporaryDirectory() as root:
        world = Path(root) / "world"
        # Keep the source close to the arrival coordinates. Long jumps can
        # disconnect the original client during the first position exchange.
        cx = 0 if exiting else 6
        portal(world / "DIM1" if exiting else world, cx)
        game.stage_visitors(world, (5, 52, 5) if exiting else (97, 52, 4),
                            int(exiting), survival=not mode)
        with server(jar, Path(root)) as port, closing(game.ReferencePlayer(port)) as player:
            with closing(game.ReferencePlayer(port, "Watcher")) as watcher:
                trial(port, player, watcher, mode, exiting, (4 + cx * 16, 52, 4))


if __name__ == "__main__":
    _, path = sys.argv
    jar = Path(path).resolve()
    if hashlib.sha1(jar.read_bytes()).hexdigest() != "d8321edc9470e56b8ad5c67bbd16beba25843336":
        raise ValueError("Expected the original 1.2.5 server.jar")
    for mode in (0, 1):
        for exiting in (False, True):
            run(jar, mode, exiting)
