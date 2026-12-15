"""Stage moving vehicles alongside adult residents in isolated village plots."""
import struct

from reference_snowman import creature


def northbound(x, z, boat=False):
    name, y, v = (b"Boat", 4.301, 0.26) if boat else (b"Minecart", 4.5, 0.16)
    tag = creature(x, z, name, 20, y)
    # Start moving before ground friction applies.
    tag = tag.replace(b"OnGround\x01", b"OnGround\x00")
    start = tag.index(b"Motion") + len(b"Motion") + 5
    return tag[:start] + struct.pack(">ddd", 0., 0., -v) + tag[start + 24:]


def seated_population(x, z, mobs, place, n):
    for i in range(n):
        px = x + (-6, -3, 2, 5)[i % 4]
        pz = z + (-6, -3, 2, 5)[i // 4]
        if pz % 16 == 0:
            pz += 1
        for dz in (-1, 0, 1):
            place(px, 4, pz + dz, 66)
        group = mobs[px // 16, pz // 16]
        group.append(northbound(px + .5, pz + .48))
        group.append(creature(px + .5, pz - .49, b"Villager", 20))
