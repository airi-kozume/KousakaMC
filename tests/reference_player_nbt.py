"""Measure original player records before and after an offline marker round trip."""

import argparse
from contextlib import ExitStack
import gzip
from io import BytesIO
from pathlib import Path
import struct
import tempfile

from reference_fall_restart import server
from reference_gameplay import ReferencePlayer, stage_visitors, string


def inspect(raw):
    """Read this fixture's NBT types and locate compound ends for marker insertion."""
    stream = BytesIO(raw)
    ends = {}
    types = {}

    def read(fmt):
        return struct.unpack(">" + fmt, stream.read(struct.calcsize(">" + fmt)))[0]

    def text():
        return stream.read(read("H")).decode()

    def value(kind, path):
        types[path] = ("End", "Byte", "Short", "Int", "Long", "Float", "Double",
                       "ByteArray", "String", "List", "Compound")[kind]
        if 1 <= kind <= 6:
            return read("bhiqfd"[kind - 1])
        if kind == 8:
            return text()
        if kind == 9:
            elem = read("B")
            types[path] += f"({elem})"
            return [value(elem, path + (i,)) for i in range(read("i"))]
        if kind == 10:
            obj = {}
            while child := read("B"):
                key = text()
                obj[key] = value(child, path + (key,))
            ends[path] = stream.tell() - 1
            return obj
        raise ValueError((kind, path))

    assert read("B") == 10 and text() == ""
    root = value(10, ())
    assert not stream.read()
    return root, types, ends


def marker(key, number):
    name = key.encode()
    return struct.pack(">BH", 3, len(name)) + name + struct.pack(">i", number)


def verify(name, again, root, types):
    expected = {}
    for kind, names in (
        ("Byte", "OnGround Sleeping"),
        ("Short", "Air AttackTime DeathTime Fire Health HurtTime SleepTimer"),
        ("Int", "Dimension XpLevel XpTotal foodLevel foodTickTimer playerGameType"),
        ("Float", "FallDistance XpP foodExhaustionLevel foodSaturationLevel"),
        ("List(6)", "Motion Pos"),
        ("List(5)", "Rotation"),
        ("Compound", "abilities"),
    ):
        expected.update(dict.fromkeys(names.split(), kind))
    expected["Inventory"] = "List(1)" if name == "Builder" else "List(10)"
    if name == "QA":
        expected["ActiveEffects"] = "List(10)"
        if again:
            expected.update(dict.fromkeys(("SpawnX", "SpawnY", "SpawnZ"), "Int"))
            assert [root[k] for k in ("SpawnX", "SpawnY", "SpawnZ")] == [1030, 4, 1030]
        effect = ("ActiveEffects", 0)
        assert {key: types[effect + (key,)] for key in root["ActiveEffects"][0]} == {
            "Id": "Byte", "Amplifier": "Byte", "Duration": "Int"}
    assert {k: types[k,] for k in root} == expected
    creative = int(name != "QA")
    assert root["playerGameType"] == creative
    assert root["abilities"] == {"flying": int(name == "Watcher"), "mayfly": creative,
                                 "invulnerable": creative, "instabuild": creative}
    assert all(types["abilities", k] == "Byte" for k in root["abilities"])
    slots = {"QA": [0, 9, 100], "Watcher": [8], "Builder": []}
    assert [item["Slot"] for item in root["Inventory"]] == slots[name]
    for i, item in enumerate(root["Inventory"]):
        item_types = {"Slot": "Byte", "Count": "Byte", "id": "Short", "Damage": "Short"}
        if item["Slot"] == 0:
            item_types["tag"] = "Compound"
            marker_fields = {"Foreign": 12529} if again else {}
            assert item["tag"] == {"ench": [{"id": 33, "lvl": 1, **marker_fields}], **marker_fields}
            assert types["Inventory", i, "tag", "ench"] == "List(10)"
            assert all(types["Inventory", i, "tag", "ench", 0, k] == "Short" for k in ("id", "lvl"))
        assert {key: types["Inventory", i, key] for key in item} == item_types


def examine(world, name, again):
    path = world / "players" / f"{name}.dat"
    raw = gzip.decompress(path.read_bytes())
    root, types, ends = inspect(raw)
    print(name, "second" if again else "first", flush=True)
    for parent in ends:
        fields = [(p[-1], kind) for p, kind in types.items() if p[:-1] == parent and p]
        print(parent, sorted(fields), flush=True)
    print("values", root, flush=True)
    verify(name, again, root, types)
    if not again:
        additions = {offset: marker("Foreign", 12529) for offset in ends.values()}
        if name == "QA":
            for key, pos in zip(("SpawnX", "SpawnY", "SpawnZ"), (1030, 4, 1030)):
                additions[ends[()]] += marker(key, pos)
        for offset in sorted(additions, reverse=True):
            raw = raw[:offset] + additions[offset] + raw[offset:]
        _, modified_types, _ = inspect(raw)
        assert all(modified_types[p + ("Foreign",)] == "Int" for p in ends)
        path.write_bytes(gzip.compress(raw))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("jar", type=Path)
    parser.add_argument("--export-players", type=Path, metavar="NEW_DIR",
                        help="retain QA.dat and Watcher.dat after the second clean stop")
    options = parser.parse_args()
    jar = options.jar.resolve(strict=True)
    output = options.export_players
    if output is not None and (output.exists() or output.is_symlink()):
        parser.error("--export-players requires a new directory")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        world = root / "world"
        stage_visitors(world, (1032, 4, 1032), offsets=(.5,), names=("QA",),
                       equipment=[(0, 279, 33, 1, 7), (9, 4, 0, 0), (100, 313, 0, 0)],
                       blindness=True, survival=True)
        stage_visitors(world, (1035, 4, 1032), offsets=(.5,), names=("Watcher",),
                       target_equipment=[(8, 5, 0, 0)])
        names = ("QA", "Watcher", "Builder")
        for again in (False, True):
            with ExitStack() as peers, server(jar, root) as port:
                for name in names:
                    p = ReferencePlayer(port, name)
                    peers.callback(p.close)
                    p.wait(lambda: p.position is not None and p.health is not None)
                    print(name, p.mode, p.abilities, p.slots.get((0, 36)), flush=True)
                    mode = int(name != "QA")
                    assert p.mode == mode
                    assert p.abilities == [(mode, int(again and name == "Watcher"), mode, mode)]
                    if name == "Watcher" and not again:
                        p.send(bytes([16, 0, 8]))
                        p.send(bytes([202, 1, 1, 1, 1]))
                    p.send(b"\x03" + string("ready"))
                    p.wait(lambda: f"<{name}> ready" in p.chats)
            for name in names:
                examine(world, name, again)
        if output is not None:
            output.mkdir(mode=0o700)
            for filename in ("QA.dat", "Watcher.dat"):
                with (output / filename).open("xb") as target:
                    target.write((world / "players" / filename).read_bytes())
            print("Saved synthetic player fixtures in", output, flush=True)


if __name__ == "__main__":
    main()
