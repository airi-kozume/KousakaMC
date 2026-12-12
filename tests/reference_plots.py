"""Native one-section crop fixtures in region (2, 2) of a fresh reference save."""

import struct


def write_fields(world, plots, entities=None, biomes=bytes([1]) * 256):
    import zlib

    def tag(kind, key, value):
        return struct.pack(">BH", kind, len(key)) + key.encode() + value

    def array(name, data):
        return tag(7, name, struct.pack(">i", len(data)) + data)

    region = bytearray(8192)
    for cx, cz, blocks, meta, heights in plots:
        assert cx // 32 == 2 and cz // 32 == 2
        sky = bytearray(512) + bytearray([255]) * 1536
        for i in range(256):
            if blocks[1024 + i] == 1:
                sky[512 + i // 2] &= 15 if i % 2 else 240
        section = (
            tag(1, "Y", bytes(1))
            + array("Blocks", blocks)
            + array("Data", meta)
            + array("BlockLight", bytes(2048))
            + array("SkyLight", sky)
            + bytes(1)
        )
        placed = (entities or {}).get((cx, cz), ())
        level = (
            tag(3, "xPos", struct.pack(">i", cx))
            + tag(3, "zPos", struct.pack(">i", cz))
            + tag(1, "TerrainPopulated", bytes([1]))
            + tag(4, "LastUpdate", bytes(8))
            + array("Biomes", biomes)
            + tag(11, "HeightMap", struct.pack(">i", 256) + struct.pack(">256i", *heights))
            + tag(9, "Sections", struct.pack(">Bi", 10, 1) + section)
            + tag(9, "TileEntities", struct.pack(">Bi", 10, 0))
            + tag(9, "Entities", struct.pack(">Bi", 10, len(placed)) + b"".join(placed))
            + bytes(1)
        )
        payload = bytes([2]) + zlib.compress(tag(10, "", tag(10, "Level", level) + bytes(1)))
        assert len(payload) < 4092
        index = 4 * ((cz % 32) * 32 + cx % 32)
        region[index : index + 4] = struct.pack(">I", len(region) // 4096 * 256 + 1)
        region.extend((struct.pack(">i", len(payload)) + payload).ljust(4096, b"\0"))
    (world / "region").mkdir(parents=True)
    (world / "region/r.2.2.mca").write_bytes(region)
