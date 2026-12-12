"""Observe status packets after a direct player hit on one-health native mobs."""

import struct
from reference_plots import write_fields
from reference_snowman import creature

SPECIES = {
    50: "Creeper",
    51: "Skeleton",
    52: "Spider",
    54: "Zombie",
    55: "Slime",
    56: "Ghast",
    57: "PigZombie",
    58: "Enderman",
    59: "CaveSpider",
    60: "Silverfish",
    61: "Blaze",
    62: "LavaSlime",
    90: "Pig",
    91: "Sheep",
    92: "Cow",
    93: "Chicken",
    94: "Squid",
    95: "Wolf",
    96: "MushroomCow",
    97: "SnowMan",
    98: "Ozelot",
    99: "VillagerGolem",
    120: "Villager",
}


def stage(world, kind):
    if kind not in SPECIES:
        raise ValueError("Supply --melee-mob with a supported species number")
    native = creature(1031.5, 1028.5, SPECIES[kind].encode(), 1)
    blocks = bytearray(4096)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    write_fields(
        world, [(64, 64, blocks, bytearray(2048), [4] * 256)], {(64, 64): [native]}
    )


def trial(actor, watcher, armed):
    actor.move(1031.5, 4, 1030.5)
    watcher.move(1031.5, 4, 1032.5)
    actor.pump(0.25)
    target = next(
        i for i, (_, pos) in actor.births.items() if pos[0] == 1031 and pos[2] == 1028
    )
    kind = actor.births[target][0]
    assert kind == watcher.births[target][0]
    if armed:
        actor.select(276)
    for peer in (actor, watcher):
        peer.status_events = []
    actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, target, 1))
    expected = [2] if not armed and kind in (54, 57) else [2, 3]
    for peer in (actor, watcher):
        peer.pump(0.6)
        statuses = [s for _, i, s in peer.status_events if i == target]
        print(SPECIES[kind], peer.entity, armed, statuses, flush=True)
        assert statuses == expected
