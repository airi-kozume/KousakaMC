"""Black-box gameplay probes against a locally supplied original 1.2.5 server.

Run: python3 tests/reference_gameplay.py /path/to/server.jar
Only the temporary loopback reference instance accepts synthetic identities.
"""
import argparse
import contextlib
from concurrent.futures import ThreadPoolExecutor
import gzip
import hashlib
import math
from pathlib import Path
import shutil
import socket
import statistics
import struct
import subprocess
import tempfile
import threading
import time
import zlib


def string(value):
    data = value.encode("utf-16-be")
    return struct.pack(">H", len(data) // 2) + data


def tagged_item(item):
    return (256 <= item <= 259 or item == 261 or 267 <= item <= 279 or
            283 <= item <= 286 or 290 <= item <= 294 or 298 <= item <= 317 or item in (346,359))


class ReferencePlayer:
    def __init__(self, port, name="QA", source_address=None):
        self.socket = socket.create_connection(("127.0.0.1", port), timeout=5, source_address=source_address)
        self.disconnect_reason = None
        self.input = self.socket.makefile("rb")
        self.send_lock = threading.Lock()
        self.done = threading.Event()
        self.heartbeat = None
        self.grounded = True
        self.columns = {}
        self.high_ids = {}
        self.changes = {}
        self.signs = {}
        self.watched_blocks = set()
        self.watch_fires = False
        self.block_events = []
        self.block_actions = []
        self.actions = []
        self.window = None
        self.closed_windows = []
        self.slots = {}
        self.slot_tags = {}
        self.last_item_tag = None
        self.properties = {}
        self.acks = {}
        self.drops = {}
        self.taken = {}
        self.entity_positions = {}
        self.abilities = []
        self.mode = None
        self.health = None
        self.health_events = []
        self.players = {}
        self.flags = {}
        self.equipment = {}
        self.status = {}
        self.status_events = None
        self.respawns = []
        self.reasons = []
        self.lightning = []
        self.spawners = {}
        self.effects = []
        self.effect_times = []
        self.object_velocities = {}
        self.boat_velocities = {}
        self.potion_events = []
        self.potion_colors = {}
        self.flag_events = []
        self.air_samples = {}
        self.packet_trace = None
        self.maps = []
        self.paintings = {}
        self.mobs = {}
        self.slime_spawns = {}
        self.mob_spawns = {}
        self.births = {}
        self.wave_times = None
        self.objects = {}
        self.mounts = []
        self.vehicle_input = False
        self.vehicle_metadata = {}
        self.destroyed = {}
        self.object_times = {}
        self.explosions = []
        self.explosion_times = []
        self.orbs = {}
        self.experience = []
        self.trace_entity = None
        self.hurt_motion = []
        self.movement_samples = []
        self.head_turns = []
        self.body_looks = []
        self.position = None
        self.mob_fields = {}
        self.corrections = []
        self.beds = []
        self.animations = []
        self.chats = []
        self.time = 0
        self.send(b"\x02" + string(f"{name};localhost:{port}"))
        assert self.read(1) == b"\x02" and self.text() == "-"
        self.send(b"\x01" + struct.pack(">i", 29) + string(name) + bytes(13))

    def send(self, data):
        with self.send_lock:
            self.socket.sendall(data)

    def ticks(self):
        while not self.done.wait(.05):
            try:
                if self.vehicle_input:
                    dx, dz = self.vehicle_input if isinstance(self.vehicle_input, tuple) else (0., 0.)
                    self.send(bytes([11])+struct.pack(">ddddB",dx,-999.,-999.,dz,0))
                else:
                    self.send(bytes([10, self.grounded]))
            except OSError:
                return

    def read(self, size):
        data = self.input.read(size)
        if len(data) != size:
            raise EOFError(f"lost reference peer after {self.actions}")
        return data

    def unpack(self, layout):
        return struct.unpack(layout, self.read(struct.calcsize(layout)))

    def text(self):
        return self.read(2 * self.unpack(">H")[0]).decode("utf-16-be")

    def slot(self):
        self.last_item_tag = None
        item, = self.unpack(">h")
        if item >= 0:
            count, damage = self.unpack(">bh")
            if tagged_item(item):
                length, = self.unpack(">h")
                if length >= 0:
                    self.last_item_tag = self.read(length)
            return (item, count, damage)
        return None

    def metadata(self):
        self.last_types = {}
        fields = {}
        while True:
            header, = self.unpack(">B")
            if header == 127:
                return fields
            kind, slot = header >> 5, header & 31
            self.last_types[slot] = kind
            if kind == 4:
                fields[slot] = self.text()
            elif kind == 5:
                fields[slot] = self.slot()
            else:
                fields[slot] = self.unpack({0: ">b", 1: ">h", 2: ">i", 3: ">f", 6: ">iii"}[kind])

    def packet(self):
        packet, = self.unpack(">B")
        if self.packet_trace is not None:
            self.packet_trace.append(packet)
        sizes = {30: 4,
                 50: 9, 200: 5}
        if packet==255:
            self.disconnect_reason = self.text()
            self.done.set()
            raise ConnectionError(self.disconnect_reason)
        if packet == 6:
            self.spawn = self.unpack(">iii")
        elif packet == 202:
            self.abilities.append(tuple(self.read(4)))
        elif packet in sizes:
            self.read(sizes[packet])
        elif packet == 0:
            self.send(b"\x00" + self.read(4))
        elif packet == 1:
            self.entity, = self.unpack(">i")
            self.text()
            self.text()
            self.mode, self.login_dimension, self.difficulty, *_ = self.unpack(">iiBBB")
        elif packet == 3:
            self.chats.append(self.text())
        elif packet == 5:
            entity, slot, item, damage = self.unpack(">ihhh")
            self.equipment[entity,slot] = (item,damage)
        elif packet == 4:
            self.time, = self.unpack(">q")
        elif packet == 132:
            x,y,z,action,a,b,c = self.unpack(">ihiBiii")
            if action == 1:
                self.spawners[x,y,z] = (a,b,c)
        elif packet == 54:
            x,y,z,event,data=self.unpack(">ihiBB")
            self.block_actions.append((time.monotonic(),(x,y,z),event,data))
        elif packet == 61:
            self.effects.append(self.unpack(">iiBii"))
            self.effect_times.append(time.monotonic())
        elif packet == 17:
            self.beds.append(self.unpack(">iBiBi"))
        elif packet == 18:
            self.animations.append(self.unpack(">iB"))
        elif packet == 8:
            self.health = self.unpack(">hhf")
            self.health_events.append((time.monotonic(),self.health[0]))
        elif packet == 9:
            self.respawns.append((self.unpack(">ibbH"), self.text()))
        elif packet == 20:
            eid, = self.unpack(">i")
            self.players[self.text()] = eid
            x, y, z, _, _, _ = self.unpack(">iiiBBh")
            self.entity_positions[eid] = (x, y, z)
        elif packet == 28:
            entity, vx, vy, vz = self.unpack(">ihhh")
            if entity in self.drops:
                self.object_velocities.setdefault(entity,(vx,vy,vz))
            if entity in self.objects:
                self.object_velocities.setdefault(entity,(vx,vy,vz))
                if self.objects[entity][0] == 1:
                    self.boat_velocities.setdefault(entity, []).append((vx,vy,vz))
            if entity == self.trace_entity:
                self.hurt_motion.append(("velocity", (vx, vy, vz)))
        elif packet == 32:
            eid, yaw, pitch = self.unpack(">iBb")
            if eid == self.trace_entity:
                self.body_looks.append((yaw, pitch))
        elif packet == 35:
            eid, angle = self.unpack(">iB")
            if eid == self.trace_entity:
                self.head_turns.append(angle)
        elif packet == 38:
            eid, status = self.unpack(">ib")
            self.status[eid] = status
            if self.status_events is not None:
                self.status_events.append((time.monotonic(), eid, status))
            if eid == self.trace_entity:
                self.hurt_motion.append(("status", status))
        elif packet == 29:
            entity, = self.unpack(">i")
            self.destroyed[entity] = time.monotonic()
        elif packet == 23:
            eid, kind, x, y, z, owner = self.unpack(">iBiiii")
            velocity = self.unpack(">hhh") if owner > 0 else None
            self.objects[eid] = kind, owner, (x, y, z), velocity
            self.entity_positions[eid] = (x, y, z)
            self.object_times[eid] = time.monotonic()
        elif packet == 43:
            self.experience.append(self.unpack(">fhh"))
        elif packet == 26:
            eid, x, y, z, value = self.unpack(">iiiih")
            self.orbs[eid] = ((x,y,z), value)
            self.entity_positions[eid] = (x,y,z)
        elif packet == 60:
            x, y, z, strength, count = self.unpack(">dddfi")
            assert 0 <= count <= 65536
            blocks = list(struct.iter_unpack(">bbb", self.read(count * 3)))
            self.explosions.append(((x, y, z), strength, blocks))
            self.explosion_times.append(time.monotonic())
        elif packet == 131:
            item, damage, size = self.unpack(">hhB")
            self.maps.append((item, damage, self.read(size)))
        elif packet == 25:
            eid, = self.unpack(">i")
            self.paintings[eid] = (self.text(), self.unpack(">iiii"))
        elif packet == 24:
            eid, kind, x, y, z, yaw, pitch, head = self.unpack(">iBiiibbb")
            self.mobs[eid] = (kind, (x, y, z), self.metadata())
            if kind == 55:
                self.slime_spawns[eid] = (x,y,z)
            self.mob_spawns[eid] = (kind, (x, y, z), (yaw, pitch, head))
            if kind == 54 and self.wave_times is not None:
                self.wave_times[eid] = time.monotonic()
            self.births[eid] = (kind,(x//32,y//32,z//32))
            self.mob_fields[kind] = dict(self.last_types)
        elif packet in (31, 33, 34):
            eid, = self.unpack(">i")
            if packet == 34:
                coords = self.unpack(">iii")
            else:
                delta = self.unpack(">bbb")
                old = self.entity_positions.get(eid, self.mobs.get(eid, (0, (0, 0, 0), {}))[1])
                coords = tuple(a+b for a, b in zip(old, delta))
            if packet != 31:
                yaw, pitch = self.unpack(">Bb")
                if eid == self.trace_entity:
                    self.body_looks.append((yaw, pitch))
            self.entity_positions[eid] = coords
            if eid == self.trace_entity:
                self.hurt_motion.append(("move", coords))
                self.movement_samples.append((time.monotonic(), packet, coords))
            if eid in self.mobs:
                kind, _, meta = self.mobs[eid]
                self.mobs[eid] = kind, coords, meta
        elif packet == 41:
            self.potion_events.append(self.unpack(">iBBh"))
        elif packet == 42:
            self.potion_events.append(self.unpack(">iB"))
        elif packet == 39:
            self.mounts.append(self.unpack(">ii"))
        elif packet == 40:
            eid, = self.unpack(">i")
            fields = self.metadata()
            if eid in self.objects and self.objects[eid][0] in (1,10,11,12):
                self.vehicle_metadata.setdefault(eid, {}).update(fields)
            if 0 in fields:
                self.flags[eid] = fields[0][0]
                self.flag_events.append((eid, fields[0][0]))
            if 1 in fields:
                self.air_samples[eid] = fields[1][0]
            if 8 in fields:
                self.potion_colors[eid] = fields[8][0]
            if eid in self.mobs:
                self.mobs[eid][2].update(fields)
        elif packet == 13:
            x, stance, y, z, yaw, pitch, ground = self.unpack(">ddddffB")
            self.corrections.append((x, stance, y, z))
            self.position = (math.floor(x), math.floor(z))
            self.send(b"\x0d" + struct.pack(">ddddffB", x, y, stance, z, 0, 0, ground))
            if self.heartbeat is None:
                self.heartbeat = threading.Thread(target=self.ticks, daemon=True)
                self.heartbeat.start()
        elif packet == 21:
            eid, item, count, damage, x, y, z, vx, vy, vz = self.unpack(">ihbhiiibbb")
            self.entity_positions[eid] = x,y,z
            self.drops[eid] = (item, count, damage), (x/32, y/32, z/32), (vx, vy, vz)
        elif packet == 22:
            item, collector = self.unpack(">ii")
            self.taken[item] = collector
        elif packet == 51:
            x, z, whole, mask, add, length, unused = self.unpack(">iiBHHii")
            assert 0 < length < 256 * 1024
            data = zlib.decompress(self.read(length))
            self.store_column(x, z, whole, mask, add, data)
        elif packet == 52:
            x, z, count, size = self.unpack(">iiHi")
            assert size == 4 * count
            for packed, material in struct.iter_unpack(">HH", self.read(size)):
                p = (16 * x + (packed >> 12), packed & 255, 16 * z + ((packed >> 8) & 15))
                self.record_block(p, (material >> 4, material & 15))
        elif packet == 53:
            x, y, z, block, meta = self.unpack(">iBiBB")
            self.record_block((x,y,z), (block,meta))
        elif packet == 71:
            self.lightning.append(self.unpack(">iBiii"))
        elif packet == 70:
            reason, value = self.unpack(">BB")
            self.reasons.append((reason, value))
            if reason == 3:
                self.mode = value
        elif packet == 100:
            w, kind = self.unpack(">BB")
            title = self.text()
            size, = self.unpack(">B")
            self.window = w, kind, title, size
        elif packet == 101:
            w, = self.unpack(">B")
            self.closed_windows.append(w)
            self.window = None
        elif packet == 103:
            key = self.unpack(">Bh")
            self.slots[key] = self.slot()
            self.slot_tags[key] = self.last_item_tag
        elif packet == 104:
            w, length = self.unpack(">BH")
            for i in range(length):
                self.slots[w, i] = self.slot()
                self.slot_tags[w,i] = self.last_item_tag
        elif packet == 105:
            w, key, value = self.unpack(">Bhh")
            self.properties[w, key] = value
        elif packet == 106:
            w, seq, ok = self.unpack(">BhB")
            self.acks[w, seq] = ok
        elif packet == 130:
            pos = self.unpack(">ihi")
            self.signs[pos] = tuple(self.text() for _ in range(4))
        elif packet == 201:
            self.text()
            self.read(3)
        else:
            raise ValueError(f"unexpected packet {packet:#04x} after {self.actions}")

    def wait(self, ready, seconds=6):
        deadline = time.monotonic() + seconds
        while not ready():
            if time.monotonic() > deadline:
                raise TimeoutError(f"seed 12529, actions={self.actions}, changes={self.changes}")
            self.packet()

    def pump(self, seconds):
        until = time.monotonic() + seconds
        self.wait(lambda: time.monotonic() >= until, seconds=seconds+5)

    def move(self, x, y, z):
        self.send(b"\x0b" + struct.pack(">ddddB", x, y, y+1.62, z, 1))

    def select(self, item, slot=36, count=1, damage=0):
        packet = b"\x6b" + struct.pack(">hhBh", slot, item, count, damage)
        if tagged_item(item):
            packet += struct.pack(">h", -1)
        self.send(packet)

    def click(self, w, slot, seq, predicted, right=False, shift=False):
        self.actions.append(("click", w, slot, seq, predicted))
        stack = struct.pack(">h", -1) if predicted is None else struct.pack(">hbh", *predicted)
        if predicted is not None and tagged_item(predicted[0]):
            tag = self.slot_tags.get((w,slot))
            stack += struct.pack(">h", len(tag) if tag is not None else -1) + (tag or b"")
        self.send(b"\x66" + struct.pack(">BhBhB", w, slot, right, seq, shift) + stack)
        self.wait(lambda: (w, seq) in self.acks)
        assert self.acks[w, seq] == 1, self.actions


    def use(self, p, face, item, damage=0):
        self.actions.append(("use", p, face, item))
        if item == -1:
            self.send(bytes([15]) + struct.pack(">iBiBh", *p, face, -1))
            return
        packet=b"\x0f"+struct.pack(">iBiBhBh",*p,face,item,1,damage)
        self.send(packet + (struct.pack(">h",-1) if tagged_item(item) else b""))

    def dig(self, p):
        self.actions.append(("dig", p))
        self.send(b"\x0e" + struct.pack(">BiBiB", 0, *p, 1))

    def store_column(self, x, z, whole, mask, add, data):
        # Large edits arrive as replacement sections without a biome tail.
        old_mask, old = self.columns.get((x, z), (0, bytes(256)))
        result_mask = mask if whole else mask | old_mask
        def rank(bits, section):
            return (bits & ((1 << section) - 1)).bit_count()
        count = mask.bit_count()
        high_start = count * 10240
        for section in range(16):
            flag = 1 << section
            if add & flag:
                start = high_start + 2048 * rank(add, section)
                self.high_ids[x, z, section] = data[start:start + 2048]
            elif whole or mask & flag:
                self.high_ids.pop((x, z, section), None)
        if whole:
            self.columns[x, z] = (mask, data)
        else:
            merged = bytearray()
            for offset, width in ((0, 4096), (4096, 2048), (6144, 2048), (8192, 2048)):
                for section in range(16):
                    flag = 1 << section
                    if result_mask & flag:
                        bits, buf = (mask, data) if mask & flag else (old_mask, old)
                        start = offset * bits.bit_count() + width * rank(bits, section)
                        merged.extend(buf[start:start + width])
            merged.extend(old[-256:])
            self.columns[x, z] = (result_mask, merged)
        self.changes = {p: v for p, v in self.changes.items()
                        if (p[0] // 16, p[2] // 16) != (x, z) or not (whole or mask & (1 << (p[1] // 16)))}

    def record_block(self, p, value):
        if self.watch_fires and value[0] == 51:
            self.watched_blocks.add(p)
        if p in self.watched_blocks and self.block(p) != value:
            self.block_events.append((time.monotonic(), p, value))
        self.changes[p] = value

    def block(self, p):
        if p in self.changes:
            return self.changes[p]
        x, y, z = p
        column = self.columns.get((x // 16, z // 16))
        if not column:
            return None
        mask, data = column
        section = 1 << (y // 16)
        if not mask & section:
            return 0, 0
        rank = (mask & (section - 1)).bit_count()
        offset = rank * 4096 + (y % 16) * 256 + (z % 16) * 16 + x % 16
        nibble = data[mask.bit_count() * 4096 + offset // 2]
        high = self.high_ids.get((x // 16, z // 16, y // 16))
        upper = ((high[(offset % 4096) // 2] >> (4 * (offset % 2))) & 15) if high else 0
        return data[offset] | (upper << 8), (nibble >> (4 * (offset % 2))) & 15

    def expect(self, state):
        self.wait(lambda: all(self.block(p) == val for p, val in state.items()))

    def close(self):
        if self.done.is_set():
            return
        self.done.set()
        if self.heartbeat is not None:
            self.heartbeat.join()
        try:
            self.send(b"\xff" + string("QA complete"))
        except OSError:
            pass
        self.input.close()
        self.socket.close()


def scenario(player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    # Original player subscriptions begin incrementally. Wait for the whole work
    # area, including columns on the other side of a spawn near a chunk seam.
    player.wait(lambda: all((cx, cz) in player.columns
                            for cx in range((x-3)//16, (x+3)//16+1)
                            for cz in range((z-3)//16, (z+3)//16+1)))
    # Let the reference finish its player-tracker tick before the first edit.
    start = time.monotonic()
    player.wait(lambda: time.monotonic()-start >= 1)
    # Flat generator: bedrock, two layers of dirt, then grass at Y=3.
    base = (x + 2, 3, z)
    lower, upper = (x + 2, 4, z), (x + 2, 5, z)
    player.select(324)
    player.use(base, 1, 324)
    player.expect({lower: (64, 1), upper: (64, 8)})
    player.use(upper, 2, 324)
    player.expect({lower: (64, 5)})
    player.dig(upper)
    player.expect({lower: (0, 0), upper: (0, 0)})

    player.select(330)
    player.use(base, 1, 330)
    player.expect({lower: (71, 1), upper: (71, 8)})
    switch = (x + 2, 4, z + 1)
    player.select(69)
    player.use((switch[0], 3, switch[2]), 1, 69)
    player.wait(lambda: player.block(switch) in [(69, 5), (69, 6)])
    mount = player.block(switch)[1]
    for opened in [True, False]:
        player.use(switch, 2, 69)
        player.expect({lower: (71, 5 if opened else 1), switch: (69, mount | (8 if opened else 0))})

    foot, head = (x - 2, 4, z), (x - 2, 4, z + 1)
    player.select(355)
    player.use((foot[0], 3, foot[2]), 1, 355)
    player.expect({foot: (26, 0), head: (26, 8)})
    player.dig(head)
    player.expect({foot: (0, 0), head: (0, 0)})
    print(f"seed 12529, origin {x},{z}: wooden door 1/8 -> 5/8 -> air; "
          f"iron door 1/8 -> 5/8 -> 1/8; lever {mount} -> {mount|8} -> {mount}; bed 0/8 -> air")

    player.dig(switch)
    player.expect({switch: (0, 0)})
    support = (x + 2, 4, z + 2)
    player.select(1)
    player.use((support[0], 3, support[2]), 1, 1)
    player.expect({support: (1, 0)})
    player.select(77)
    player.use(support, 2, 77)
    player.expect({switch: (77, 4)})
    player.use(switch, 2, 77)
    player.expect({switch: (77, 12), lower: (71, 5)})
    start = time.monotonic()
    player.expect({switch: (77, 4), lower: (71, 1)})
    print(f"stone button 4 -> 12 -> 4, opened then closed iron door after {time.monotonic()-start:.2f}s")

    player.dig(switch)
    player.expect({switch: (0, 0)})
    player.select(70)
    player.use((switch[0], 3, switch[2]), 1, 70)
    player.expect({switch: (70, 0)})
    for px, pz, down in [(switch[0]+0.5, switch[2]+0.5, True), (x+0.5, z+0.5, False)]:
        player.actions.append(("walk", px, 4, pz))
        player.send(b"\x0b" + struct.pack(">ddddB", px, 4, 5.62, pz, 1))
        player.expect({switch: (70, int(down)), lower: (71, 5 if down else 1)})
    print("stone pressure plate 0 -> 1 -> 0, standing and stepping off opened and closed the iron door")

    # Planar dust run with a switch at the east end and a door at the west end.
    row = z + 3
    wire_door = (x-2, 4, row)
    switch_pos = (x+2, 4, row)
    player.select(330)
    player.use((x-2, 3, row), 1, 330)
    player.expect({wire_door: (71, 1)})
    player.select(331)
    for wx in [x-1, x, x+1]:
        player.use((wx, 3, row), 1, 331)
        player.expect({(wx, 4, row): (55, 0)})
    player.select(69)
    player.use((x+2, 3, row), 1, 69)
    player.wait(lambda: player.block(switch_pos) in [(69, 5), (69, 6)])
    player.use(switch_pos, 1, 69)
    player.expect({(x+1,4,row): (55,15), (x,4,row): (55,14), (x-1,4,row): (55,13), wire_door: (71,5)})
    player.dig((x,4,row))
    player.expect({(x+1,4,row): (55,15), (x,4,row): (0,0), (x-1,4,row): (55,0), wire_door: (71,1)})
    print("flat dust line 15,14,13 opened an iron door; removing the middle segment closed it", flush=True)

    player.dig(wire_door)
    player.expect({wire_door:(0,0)})
    player.select(123)
    player.use((x-2,3,row),1,123)
    player.expect({wire_door:(123,0)})
    for _ in range(3):
        player.select(331)
        player.use((x,3,row),1,331)
        player.expect({wire_door:(124,0)})
        player.dig((x,4,row))
        player.expect({(x,4,row):(0,0)})
        cut = time.monotonic()
        player.expect({wire_door:(123,0)})
        print(f"Redstone lamp 123 -> 124 -> 123, extinguished {time.monotonic()-cut:.3f}s after observed cut",flush=True)

    furnace = (x - 2, 4, z)
    player.select(61)
    player.use((x - 2, 3, z), 1, 61)
    player.expect({furnace: (61, 2)})
    player.select(12)
    player.select(263, 37)
    player.use(furnace, 2, 12)
    player.wait(lambda: player.window is not None)
    w, kind, title, size = player.window
    assert (kind, size) == (2, 3)
    player.wait(lambda: player.slots.get((w, 31)) == (263, 1, 0))
    for seq, (slot, predicted) in enumerate([(30, (12, 1, 0)), (0, None), (31, (263, 1, 0)), (1, None)], 1):
        player.click(w, slot, seq, predicted)
    player.wait(lambda: player.properties.get((w, 0), 0) > 0)
    player.wait(lambda: player.properties.get((w, 2)) == 1600)
    player.expect({furnace: (62, 2)})
    player.wait(lambda: player.slots.get((w, 2)) == (20, 1, 0), seconds=15)
    assert player.slots[w, 0] is None and player.slots[w, 1] is None
    player.click(w, 2, 5, (20, 1, 0))
    print(f"furnace {furnace}, title {title!r}, window type {kind}, {size} slots, "
          "61:2 -> 62:2, one coal burns for 1600 ticks, sand -> collectible glass")

    player.click(w, 30, 6, None)
    player.send(bytes([0x65, w]))
    # Use clear ground away from the workbench and the circuit.
    player.send(b"\x0b" + struct.pack(">ddddB", x+8.5,4,5.62,z+0.5,1))
    player.select(264)
    player.send(b"\x0e" + struct.pack(">BiBiB", 4, 0, 0, 0, 0))
    player.wait(lambda: any(stack == (264, 1, 0) for stack, _, _ in player.drops.values()))
    eid, (_, pos, velocity) = next((i, d) for i, d in player.drops.items() if d[0] == (264, 1, 0))
    print(f"Q produced pickup packet 15, entity {eid}, diamond x1 at {pos}, velocity {velocity}")

    assert velocity[2] > 0
    player.wait(lambda: player.entity_positions[eid][1] <= 4*32+5 and
                player.entity_positions[eid][2] >= (pos[2]+1)*32, seconds=10)
    print(f"Thrown diamond moved forward and fell to {tuple(c/32 for c in player.entity_positions[eid])}", flush=True)

    until = time.monotonic() + 2.5
    player.wait(lambda: time.monotonic() >= until)
    ix, _, iz = (c//32 for c in player.entity_positions[eid])
    plate = ix,4,iz
    player.send(b"\x0b" + struct.pack(">ddddB", ix+3.5,4,5.62,iz+.5,1))
    player.select(70)
    player.use((ix,3,iz),1,70)
    player.expect({plate:(70,0)})
    until = time.monotonic() + 1.1
    player.wait(lambda:time.monotonic() >= until)
    assert player.block(plate)==(70,0)
    player.dig(plate)
    player.expect({plate:(0,0)})
    player.select(72)
    player.use((ix,3,iz),1,72)
    player.expect({plate:(72,1)})
    player.send(b"\x0b" + struct.pack(">ddddB", ix+.5,4,5.62,iz+.5,1))
    player.wait(lambda:eid in player.taken)
    player.send(b"\x0b" + struct.pack(">ddddB", x+.5,4,5.62,z+.5,1))
    player.expect({plate:(72,0)})
    print("A settled diamond left stone unpowered, held down wood and released it after pickup",flush=True)

    bench = (x + 1, 4, z + 2)
    player.select(58)
    player.use((bench[0], 3, bench[2]), 1, 58)
    player.expect({bench: (58, 0)})
    player.select(5, count=3)
    player.select(280, slot=37, count=2)
    player.window = None
    player.use(bench, 1, 5)
    player.wait(lambda: player.window is not None)
    w, kind, title, size = player.window
    print(f"workbench type {kind}, title {title!r}, declared slots {size}", flush=True)
    player.wait(lambda: player.slots.get((w, 37)) == (5, 3, 0))
    clicks = [(37, (5, 3, 0), False), (1, None, True), (2, None, True), (3, None, False),
              (38, (280, 2, 0), False), (5, None, True), (8, None, False)]
    for seq, (slot, predicted, right) in enumerate(clicks, 1):
        player.click(w, slot, seq, predicted, right)
    player.click(w, 0, 8, (270, 1, 0))
    player.click(w, 37, 9, None)
    player.send(bytes([0x65, w]))
    print("workbench crafted three planks and two sticks into one wooden pickaxe")

    player.select(331,count=4)
    player.select(89,slot=37)
    player.window=None
    player.use(bench,1,331)
    player.wait(lambda:player.window is not None)
    w=player.window[0]
    player.wait(lambda:player.slots.get((w,37))==(331,4,0))
    player.click(w,37,1,(331,4,0))
    for seq,slot in [(2,2),(3,4),(4,6),(5,8)]:
        player.click(w,slot,seq,None,right=seq<5)
    player.click(w,38,6,(89,1,0))
    player.click(w,5,7,None)
    player.click(w,0,8,(123,1,0))
    player.click(w,37,9,None)
    player.send(bytes([0x65,w]))
    print("workbench crafted one redstone lamp from four dust and one glowstone",flush=True)

    log = (x + 1, 4, z - 1)
    player.select(17)
    player.use((log[0], 3, log[2]), 1, 17)
    player.expect({log: (17, 0)})
    player.send(b"\x6b" + struct.pack(">hh", 36, -1))
    player.send(b"\x03" + string("/gamemode QA 0"))
    player.wait(lambda: player.mode == 0)
    player.actions.append(("mine barehanded", log))
    player.dig(log)
    time.sleep(3.1)
    player.send(b"\x0e" + struct.pack(">BiBiB", 2, *log, 1))
    player.expect({log: (0, 0)})
    player.wait(lambda: any(stack == (17, 1, 0) for stack, _, _ in player.drops.values()))
    eid = next(i for i, d in player.drops.items() if d[0] == (17, 1, 0))
    player.send(b"\x0b" + struct.pack(">ddddB", log[0]+.5, 4, 5.62, log[2]+.5, 1))
    player.wait(lambda: eid in player.taken)
    print(f"Survival bare-hand mining at {log}, 3.1s start/finish, one oak log spawned and collected")

def respawn_transition(port, player):
    """Record same-dimension death, the wait on the death screen and the new camera position."""
    observer = ReferencePlayer(port, "Watcher")
    try:
        player.wait(lambda: player.position is not None)
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        for peer in (player, observer):
            x, z = peer.position
            peer.move(x + .5, 4, z + .5)
        player.pump(3.5)
        player.send(b"\x03" + string("/kill"))
        player.wait(lambda: player.health and player.health[0] <= 0)
        player.packet_trace = []
        player.pump(1.5)
        assert 9 not in player.packet_trace and 13 not in player.packet_trace
        player.packet_trace.clear()
        count = len(player.corrections)
        player.send(b"\x09" + struct.pack(">ibbH", 0, 1, 0, 256) + string("flat"))
        player.wait(lambda: player.respawns and len(player.corrections) > count)
        first = player.packet_trace.index(9)
        transition = player.packet_trace[first:player.packet_trace.index(13, first) + 1]
        print("Original respawn through first position", [hex(p) for p in transition],
              "destination", player.corrections[-1], flush=True)
        assert transition == [9, 13], transition
        player.wait(lambda: player.health[0] == 20)
    finally:
        observer.close()


def multiplayer_combat(port, attacker):
    victim = ReferencePlayer(port, "Visitor")
    try:
        victim.wait(lambda: victim.position is not None)
        attacker.send(b"\x03" + string("/tp Visitor QA"))
        attacker.send(b"\x03" + string("/gamemode Visitor 0"))
        victim.wait(lambda: victim.mode == 0)
        attacker.wait(lambda: "Visitor" in attacker.players)
        # Select the eighth untouched slot to compare a bare-hand hit.
        attacker.send(b"\x10" + struct.pack(">h", 7))
        time.sleep(3.5)  # Newly spawned reference players have a short damage grace period.
        attack = b"\x07" + struct.pack(">iiB", attacker.entity, victim.entity, 1)
        attacker.send(attack)
        victim.wait(lambda: victim.health and victim.health[0] < 20)
        print(f"two-player reference, bare hand {20} -> {victim.health[0]}, food {victim.health[1]}", flush=True)
        attacker.send(b"\x03" + string("/gamemode QA 1"))
        attacker.wait(lambda: attacker.mode == 1)
        attacker.select(276, 43)
        attacker.send(b"\x03" + string("/gamemode QA 0"))
        attacker.wait(lambda: attacker.mode == 0)
        time.sleep(.65)
        previous = victim.health[0]
        attacker.send(attack)
        victim.wait(lambda: victim.health[0] < previous)
        print(f"diamond sword {previous} -> {victim.health[0]}", flush=True)
        while victim.health[0] > 0:
            time.sleep(.65)
            previous = victim.health[0]
            attacker.send(attack)
            victim.wait(lambda: victim.health[0] < previous)
        victim.send(b"\x09" + struct.pack(">ibbH", 0, 1, 0, 256) + string("flat"))
        victim.wait(lambda: victim.respawns and victim.health[0] == 20)
        print(f"lethal melee and respawn {victim.respawns[-1]}, restored health and food {victim.health}", flush=True)
        victim.close()
        attacker.send(b"\x03" + string("/gamemode QA 1"))
        attacker.wait(lambda: attacker.mode == 1)
        attacker.send(b"\x10" + struct.pack(">h", 0))
        attacker.select(383, damage=90)
        x, z = attacker.position
        base = (x+1, 3, z+1)
        attacker.use(base, 1, 383, damage=90)
        center = ((base[0]*32)+16, 128, (base[2]*32)+16)
        attacker.wait(lambda: any(v[0] == 90 and v[1] == center for v in attacker.mobs.values()))
        pig, data = next((i, v) for i, v in attacker.mobs.items() if v[0] == 90 and v[1] == center)
        print(f"pig egg 383:90 -> mob type 90 at {center}, metadata {data[2]}",flush=True)
        attacker.select(296)
        attacker.send(b"\x0b" + struct.pack(">ddddB", x+5.5, 4, 5.62, z+1.5, 1))
        attacker.wait(lambda: attacker.mobs[pig][1][0] > center[0]+32, seconds=12)
        print(f"pig approached player holding wheat, moved east by {(attacker.mobs[pig][1][0]-center[0])/32:.2f} blocks",flush=True)
        attacker.select(276)
        attacker.send(b"\x03" + string("/gamemode QA 0"))
        attacker.wait(lambda: attacker.mode == 0)
        hit = b"\x07" + struct.pack(">iiB", attacker.entity, pig, 1)
        attacker.send(hit)
        attacker.wait(lambda: attacker.status.get(pig)==2)
        until = time.monotonic() + .75
        attacker.wait(lambda: time.monotonic() >= until)
        px, py, pz = (coord/32 for coord in attacker.mobs[pig][1])
        attacker.send(b"\x0b" + struct.pack(">ddddB", px+3, 4, 5.62, pz, 1))
        attacker.send(hit)
        attacker.wait(lambda: attacker.status.get(pig)==3)
        attacker.pump(1.5)
        pork = [d[0][1] for d in attacker.drops.values() if d[0][0] == 319]
        assert pork in ([], [1], [1, 1]), pork
        print(f"two diamond-sword hits killed the adult pig; raw pork entities {pork}",flush=True)
    finally:
        victim.close()


def sample_pig_loot(port, player, trials):
    observer = ReferencePlayer(port, "Counter")
    try:
        player.wait(lambda: player.position is not None)
        observer.wait(lambda: observer.position is not None)
        x,z = player.position
        player.send(b"\x03" + string("/tp Counter QA"))
        observer.pump(.8)
        observer.move(x-4.5,4,z+.5)
        player.wait(lambda: "Counter" in player.players)
        results = []
        for trial in range(trials):
            player.send(b"\x03" + string("/gamemode QA 1"))
            if trial:
                player.wait(lambda: player.mode==1)
            player.move(x+3.5,4,z+.5)
            old = set(player.mobs)
            player.select(383,damage=90)
            player.use((x,3,z),1,383,damage=90)
            player.wait(lambda: any(i not in old and p[0]==90 for i,p in player.mobs.items()))
            pig = next(i for i,p in player.mobs.items() if i not in old and p[0]==90)
            player.select(276)
            player.send(b"\x03"+string("/gamemode QA 0"))
            player.wait(lambda: player.mode==0)
            hit = b"\x07"+struct.pack(">iiB",player.entity,pig,1)
            player.send(hit)
            player.wait(lambda: player.status.get(pig)==2)
            player.pump(.7)
            px,_,pz = (v/32 for v in player.mobs[pig][1])
            player.move(px+2.2,4,pz)
            before = [set(peer.drops) for peer in (player,observer)]
            player.send(hit)
            player.wait(lambda: player.status.get(pig)==3)
            player.pump(1.5)
            observer.pump(.1)
            stacks = [sorted(d[0][1] for i,d in peer.drops.items() if i not in prior and d[0][0]==319)
                      for peer,prior in zip((player,observer),before)]
            assert stacks[0]==stacks[1] and stacks[0] in ([],[1],[1,1]), (trial,stacks)
            results.append(stacks[0])
            print(f"adult pig {trial+1}, independent peers saw raw pork stacks {stacks}",flush=True)
        print(f"Raw pork stacks per kill: {results}",flush=True)
    finally:
        observer.close()


def world_entry(player):
    player.wait(lambda: player.position is not None)
    x,z = player.position
    _,eye,feet,_ = player.corrections[-1]
    assert eye-feet == struct.unpack(">f",struct.pack(">f",1.62))[0]
    player.wait(lambda:(x//16,z//16) in player.columns)
    player.pump(.5)
    foot,head=(x+1,4,z),(x+1,4,z+1)
    player.select(355)
    player.use((x+1,3,z),1,355)
    player.expect({foot:(26,0),head:(26,8)})
    player.use(foot,1,355)
    player.wait(lambda:"You can only sleep at night" in player.chats)
    player.send(b"\x03"+string("/time set 15000"))
    player.wait(lambda:15000<=player.time<16000)
    player.use(foot,1,355)
    player.wait(lambda:(player.entity,0,*head) in player.beds)
    player.wait(lambda:(player.entity,3) in player.animations and player.time>=24000,seconds=10)
    print(f"Fresh flat spawn feet {feet}, eye {eye}; entered bed at {head} and woke at dawn",flush=True)
    for kind in (50,51,52,54,55,56,57,58,59,60,61,62,90,91,92,93,94,95,96,98,120):
        player.select(383,damage=kind)
        old=set(player.mobs)
        player.use((x-1,3,z),1,383,kind)
        player.wait(lambda:any(i not in old and m[0]==kind for i,m in player.mobs.items()))
        print(f"Spawn egg {kind}, metadata types {player.mob_fields[kind]}",flush=True)

def spawn_light_trial(port,player):
    """Use the same torch-lit and roofed bays as the Rust two-player scenario."""
    other=ReferencePlayer(port,"Watcher")
    try:
        for peer in (player,other):
            peer.wait(lambda p=peer:p.position is not None and (3,0) in p.columns,seconds=35)
        mask,data=player.columns[3,0]
        idx=4*256+8*16+1
        assert ((data[8192*mask.bit_count()+idx//2]>>4)&15)<=7, "fixture must include baked skylight beneath the roof"
        def dark_births(peer):
            return {eid:pos for eid,(kind,pos) in peer.births.items()
                    if kind in (50,51,52,54) and 32<=pos[0]<80 and pos[1]==4 and -16<=pos[2]<32}
        player.wait(lambda:len(dark_births(player))>=4,seconds=80)
        other.wait(lambda:len(dark_births(other).keys() & dark_births(player).keys())>=4,seconds=60)
        measured=[]
        for eid,(x,y,z) in dark_births(player).items():
            mask,data=player.columns[x//16,z//16]
            n=mask.bit_count()
            rank=(mask&((1<<(y//16))-1)).bit_count()
            i=(y%16)*256+(z%16)*16+x%16
            lights=[(data[base*n+2048*rank+i//2]>>(4*(i%2)))&15 for base in (6144,8192)]
            assert max(lights)<=7,(eid,x,y,z,lights)
            measured.append((x,y,z,*lights))
        print("Original midday mob sightings as (X,Y,Z,block light,sky light)",measured)
    finally: other.close()


def garden_trial(port, player):
    player.wait(lambda:player.position is not None)
    x,z=player.position
    other=ReferencePlayer(port,"Watcher")
    try:
        other.wait(lambda:other.position is not None)
        player.send(b"\x03"+string("/tp Watcher QA"))
        other.wait(lambda:len(other.corrections)>=2)
        soil=(x+1,3,z)
        player.wait(lambda:player.block(soil)==(2,0))
        crop=(x+1,4,z)
        player.select(292)
        player.use(soil,1,292)
        player.wait(lambda:player.block(soil)[0]==60)
        player.select(295)
        player.use(soil,1,295)
        other.expect({crop:(59,0)})
        player.select(351,damage=15)
        player.use(crop,1,351,15)
        other.expect({crop:(59,7)})
        leaf=(x-1,4,z)
        player.select(18,damage=2)
        player.use((x-1,3,z),1,18,2)
        other.expect({leaf:(18,6)})
        player.select(359)
        player.send(b"\x03"+string("/gamemode QA 0"))
        player.wait(lambda:player.mode==0)
        player.dig(crop)
        other.expect({crop:(0,0)})
        other.wait(lambda:any(v[0][0]==296 for v in other.drops.values()))
        player.dig(leaf)
        other.expect({leaf:(0,0)})
        other.wait(lambda:any(v[0]==(18,1,2) for v in other.drops.values()))
        print("Original two-player farm: hoe, seed, bone meal to stage 7, instant wheat harvest, and sheared birch leaves with species metadata 2.")
    finally: other.close()


def orchard_trial(port, player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    observer = ReferencePlayer(port, "Watcher")
    try:
        observer.wait(lambda: observer.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        for species in range(4):
            root = (x + 2 + 8 * species, 4, z)
            rx, ry, rz = root
            player.move(rx - 1.5, ry, rz + .5)
            player.select(6, damage=species)
            player.use((rx, ry - 1, rz), 1, 6, species)
            for peer in (player, observer):
                peer.expect({root: (6, species)})
            player.select(351, damage=15)
            player.use(root, 1, 351, 15)
            for peer in (player, observer):
                peer.wait(lambda: peer.block(root) == (17, species))
                peer.pump(.2)
                soil = peer.block((rx, ry - 1, rz))
                assert soil in ((2, 0), (3, 0)), (soil, species)
                logs = 0
                while peer.block((rx, ry + logs, rz)) == (17, species):
                    logs += 1
                leaves = [(dx,dy,dz) for dx in range(-3,4) for dy in range(1,17)
                          for dz in range(-3,4) if (cell := peer.block((rx+dx,ry+dy,rz+dz)))
                          and cell[0] == 18 and cell[1] & 3 == species]
                assert leaves and logs >= 4, (species, logs, leaves)
                assert not any(peer.block((rx+i,4+j,rz+k))[0]==106
                               for i,k in ((0,-1),(0,1),(-1,0),(1,0))
                               for j in range(logs))
            print(f"Original sapling {species} grew {logs} trunk blocks and {len(leaves)} sampled leaves; "
                  f"canopy at relative Y {min(p[1] for p in leaves)} to {max(p[1] for p in leaves)}, soil {soil}", flush=True)
        rx, rz = x + 34, z
        player.move(rx - 1.5, 4., rz + .5)
        rx += 6
        player.move(rx - 1.5, 4., rz + .5)
        player.select(6, damage=3)
        stems = [(rx + dx, 4, rz + dz) for dx in (0, 1) for dz in (0, 1)]
        for px, _, pz in stems:
            player.use((px, 3, pz), 1, 6, 3)
        player.expect({p: (6, 3) for p in stems})
        player.select(351, damage=15)
        player.use(stems[-1], 1, 351, 15)
        for peer in (player, observer):
            peer.expect({p: (17, 3) for p in stems})
            heights = []
            for px, _, pz in stems:
                h = 0
                while peer.block((px, 4 + h, pz)) == (17, 3):
                    h += 1
                heights.append(h)
            assert min(heights) >= 10, heights
        views = []
        for peer in (player, observer):
            peer.pump(.3)
            vines = []
            for t in (0,1):
                for dx,dz,mask in ((-1,t,8),(2,t,2),(t,-1,1),(t,2,4)):
                    for dy in range(max(heights)):
                        cell = peer.block((rx+dx,4+dy,rz+dz))
                        if cell[0] == 106:
                            assert dy > 0 and cell[1] == mask, (dx,dy,dz,cell)
                            vines.append((dx,dy,dz,mask))
            views.append(vines)
        assert views[0] and views[0]==views[1], views
        print("Matching trunk vines", len(views[0]), flush=True)
        print("Original 2 by 2 jungle saplings grew four trunks", heights, flush=True)
        from reference_jungle import canopy
        canopy((player, observer), stems[0])

        rx += 6
        player.move(rx - 1.5, 4., rz + .5)
        player.select(4)
        for y in (3, 4, 5):
            player.use((rx, y, rz + 1), 1, 4)
        player.use((rx, 6, rz + 1), 2, 4)
        player.expect({(rx, 6, rz): (4, 0)})
        player.select(6)
        player.use((rx, 3, rz), 1, 6)
        player.expect({(rx, 4, rz): (6, 0)})
        player.select(351, damage=15)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.use((rx, 4, rz), 1, 351, 15)
        player.wait(lambda: player.slots.get((0,36)) is None)
        player.pump(.4)
        assert player.block((rx, 4, rz)) == (6, 0)
        assert player.block((rx, 6, rz)) == (4, 0)
        print("A stone roof blocked oak growth; the Survival player spent one bone meal", flush=True)
        from reference_jungle import blocked
        blocked((player,observer), (rx+7,4,rz), string)
    finally:
        observer.close()


def fire_trial(port, player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    watcher = ReferencePlayer(port, "Watcher")
    try:
        watcher.wait(lambda: watcher.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) >= 2)
        hearth = (x + 2, 4, z)
        flame = (x + 2, 5, z)
        player.select(87)
        player.use((x + 2, 3, z), 1, 87)
        watcher.expect({hearth: (87, 0)})
        bench = (x, 4, z + 2)
        player.select(58)
        player.use((x, 3, z + 2), 1, 58)
        watcher.expect({bench: (58, 0)})
        player.select(265)
        player.select(318, slot=37)
        player.use(bench, 1, 265)
        player.wait(lambda: player.window is not None)
        w = player.window[0]
        player.wait(lambda: player.slots.get((w,37))==(265,1,0))
        for seq, (slot, predicted) in enumerate([(37,(265,1,0)),(1,None),(38,(318,1,0)),(5,None),(0,(259,1,0)),(37,None)],1):
            player.click(w,slot,seq,predicted)
        player.send(bytes([0x65,w]))
        print("Original iron and flint diagonal crafted flint and steel",flush=True)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.use(hearth, 1, 259)
        watcher.expect({flame: (51, 0)})
        player.wait(lambda: player.slots.get((0, 36)) == (259, 1, 1))
        player.pump(3.1)
        player.move(x + 2.5, 5., z + .5)
        player.wait(lambda: player.health and player.health[0] <= 19)
        watcher.wait(lambda: watcher.flags.get(player.entity, 0) & 1)
        player.move(x + .5, 4., z + .5)
        left = time.monotonic()
        watcher.wait(lambda: not watcher.flags.get(player.entity, 0) & 1, seconds=18)
        elapsed = time.monotonic() - left
        print("Original flint and steel spent one use on netherrack; dry flame afterburn lasted", elapsed, "seconds",flush=True)
        # The client digs the support face behind the non-collidable flame.
        player.send(b"\x0e" + struct.pack(">BiBiB", 0, *hearth, 1))
        watcher.expect({flame: (0, 0)})
        assert watcher.block(hearth) == (87, 0)
        print("Digging the top face extinguished the flame and preserved the netherrack", flush=True)
        player.send(b"\x03" + string("/gamemode QA 1"))
        player.wait(lambda: player.mode == 1)
        base = (x - 2, 4, z)
        fire = (x - 2, 5, z)
        player.select(1)
        player.use((x - 2, 3, z), 1, 1)
        watcher.expect({base:(1,0)})
        player.select(259)
        player.use(base, 1, 259)
        watcher.expect({fire:(51,0)})
        start=time.monotonic()
        ages=[(0,0.)]
        while watcher.block(fire)[0] == 51:
            previous=watcher.block(fire)
            watcher.wait(lambda: watcher.block(fire)!=previous, seconds=25)
            ages.append((watcher.block(fire),round(time.monotonic()-start,2)))
        print("Reference fire ages on isolated stone",ages,flush=True)
    finally:
        watcher.close()


def heat_trial(port, player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    watcher = ReferencePlayer(port, "Watcher")
    try:
        watcher.wait(lambda: watcher.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) >= 2)
        for dx, item in [(2, 10), (-2, 8)]:
            player.dig((x + dx, 3, z))
            player.expect({(x + dx, 3, z): (0, 0)})
            player.select(item)
            player.use((x + dx, 2, z), 1, item)
            watcher.wait(lambda: watcher.block((x + dx, 3, z)) in ((item,0), (item+1,0)))
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.pump(3.1)
        start = time.monotonic()
        player.move(x + 2.5, 3., z + .5)
        player.wait(lambda: player.health and player.health[0] < 20)
        first = player.health[0], time.monotonic() - start
        intermediate = []
        while player.health[0] > 12:
            last = player.health[0]
            player.wait(lambda: player.health[0] < last)
            intermediate.append((player.health[0], time.monotonic() - start))
        second = player.health[0], time.monotonic() - start
        print("Original intermediate contact updates", intermediate, flush=True)
        player.move(x + .5, 4., z + .5)
        watcher.wait(lambda: watcher.flags.get(player.entity, 0) & 1)
        player.wait(lambda: player.health[0] < second[0])
        third = player.health[0], time.monotonic() - start
        assert [first[0], second[0], third[0]] == [16, 12, 11], (first,second,third)
        player.move(x - 1.5, 3., z + .5)
        watcher.wait(lambda: not (watcher.flags.get(player.entity, 0) & 1))
        player.pump(1.5)
        assert player.health[0] >= third[0]
        print("Original lava damage, second contact, and afterburn (health, seconds)", first,second,third,flush=True)
        print("Water cleared the observer-visible burning flag and stopped fire damage",flush=True)
        player.send(b"\x03" + string("/gamemode Watcher 0"))
        watcher.wait(lambda: watcher.mode == 0)
        watcher.move(x+2.5,3.,z+.5)
        watcher.wait(lambda: watcher.health and watcher.health[0] < 20)
        watcher.move(x+.5,4.,z+.5)
        player.wait(lambda: player.flags.get(watcher.entity, 0) & 1)
        left = time.monotonic()
        player.wait(lambda: not player.flags.get(watcher.entity,0) & 1, seconds=20)
        print("Original dry afterburn lasted", time.monotonic()-left, "seconds", flush=True)
    finally:
        watcher.close()


def fluid_trial(port, player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    source = (x + 1, 4, z)
    air = (-1, 255, -1)

    def aim(pitch, offset=0):
        pose = (x + .5, 4., 5.62, z + offset + .5, -90., pitch, 1)
        player.send(b"\x0d" + struct.pack(">ddddffB", *pose))

    watcher = ReferencePlayer(port, "Watcher")
    try:
        watcher.wait(lambda: watcher.position is not None)
        player.send(b"\x03" + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) >= 2)
        player.select(326)
        player.send(b"\x03" + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        aim(55.)
        player.use((x + 1, 3, z), 1, 326)
        player.pump(.35)
        assert player.block(source) == (0, 0)
        player.use(air, 255, 326)
        player.wait(lambda: player.slots.get((0, 36)) == (325, 1, 0))
        for peer in (player, watcher):
            peer.wait(lambda: peer.block((x + 8, 4, z)) in ((8, 7), (9, 7)), seconds=12)
            row = [peer.block((x + d, 4, z)) for d in range(1, 10)]
            assert [m for _, m in row[:8]] == list(range(8)) and row[8][0] == 0, row
        print("Two reference clients measured water source and seven steps", row, flush=True)
        aim(40.)
        player.use(air, 255, 325)
        player.wait(lambda: player.slots.get((0, 36)) == (326, 1, 0))
        watcher.wait(lambda: all(watcher.block((x + d, 4, z)) == (0, 0) for d in range(1, 9)), seconds=20)
        print("Reference bucket collected the source and the stream drained", flush=True)

        player.send(b"\x03" + string("/gamemode QA 1"))
        player.wait(lambda: player.mode == 1)
        player.select(327)
        aim(55.)
        player.use(air, 255, 327)
        for peer in (player, watcher):
            peer.wait(lambda: peer.block((x + 4, 4, z)) in ((10, 6), (11, 6)), seconds=18)
            row = [peer.block((x + d, 4, z)) for d in range(1, 6)]
            assert [m for _, m in row[:4]] == [0, 2, 4, 6] and row[4][0] == 0, row
        print("Two reference clients measured Overworld lava", row, flush=True)
        player.select(326)
        aim(55., 3)
        player.use(air, 255, 326)
        for peer in (player, watcher):
            peer.wait(lambda: peer.block((x + 1, 4, z + 2)) == (4, 0), seconds=10)
            assert peer.block(source) in ((10, 0), (11, 0))
        print("Incoming water solidified level-four lava into cobblestone", flush=True)
        aim(55., 1)
        player.use(air, 255, 326)
        for peer in (player, watcher):
            peer.wait(lambda: peer.block(source) == (49, 0), seconds=15)
        print("Incoming water solidified the lava source into obsidian", flush=True)
    finally:
        watcher.close()


def water_trial(port, player):
    player.wait(lambda: player.position is not None)
    x0,z=player.position
    x,water=x0+2,6
    pool=(x,water,z)
    player.wait(lambda:player.block((x,3,z))==(2,0))
    player.select(20)
    for dx,dz in [(-1,0),(1,0),(0,1),(0,-1)]:
        for y in range(3,6):
            player.use((x+dx,y,z+dz),1,20)
            player.expect({(x+dx,y+1,z+dz):(20,0)})
    player.select(9)
    for y in range(4,7):
        player.use((x-1,y,z),5,9)
        player.wait(lambda:player.block((x,y,z))[0] in (8,9))
    spectator=ReferencePlayer(port,"Watcher")
    try:
        spectator.wait(lambda:spectator.position is not None)
        top=14
        for y in range(5,top+1):
            player.move(x0+.5,y,z+.5)
            time.sleep(.06)
        player.move(x+.5,top,z+.5)
        player.pump(.4)
        player.send(b"\x03"+string("/tp Watcher QA"))
        player.send(b"\x03"+string("/gamemode QA 0"))
        player.wait(lambda:player.mode==0)
        for y in range(top-1,water-2,-1):
            player.send(b"\x0b"+struct.pack(">ddddB",x+.5,y,y+1.62,z+.5,0))
            time.sleep(.05)
        player.move(x+.5,water-2,z+.5)
        start=time.monotonic()
        player.pump(1)
        assert player.health[0]==20,player.health
        player.wait(lambda:player.health[0]==18,seconds=20)
        first=time.monotonic()-start
        player.wait(lambda:player.health[0]==16,seconds=3)
        second=time.monotonic()-start-first
        spectator.wait(lambda:spectator.status.get(player.entity)==2,seconds=4)
        player.move(x+.5,water,z+.5)
        player.pump(2)
        assert player.health[0]>=16,player.health
        print(f"Original pool {pool}, healthy landing, drowning 20 -> 18 at {first:.2f}s -> 16 after {second:.2f}s; observer saw hurt, damage stopped on surfacing.")
    finally: spectator.close()


def imported_terrain(port, player):
    """Read the landmarks of an untouched Kousaka seed 12613 save in the original server."""
    other = ReferencePlayer(port, "Surveyor")
    landmarks = {(8,110,8):(2,0), (66,72,34):(64,1), (66,73,34):(64,8),
                 (76,71,38):(13,0), (72,71,42):(9,0), (63,72,45):(9,0),
                 (145,34,56):(16,0), (147,33,56):(66,0), (146,33,78):(54,5)}
    try:
        for observer in (player, other):
            observer.wait(lambda: all((x//16,z//16) in observer.columns for x,_,z in landmarks), seconds=45)
            for pos, block in landmarks.items():
                assert observer.block(pos) == block, (pos, observer.block(pos), block)
        print("Original 1.2.5 served the copied Kousaka hilltop, village door and well, farm, rails, shaft chest and coal to both clients.")
    finally:
        other.close()


def terrain_sample(port, player):
    """Compare immutable terrain sections as delivered to independent clients."""
    from collections import defaultdict
    player.wait(lambda: player.position is not None)
    other = ReferencePlayer(port, "Surveyor")
    try:
        other.wait(lambda: other.position is not None)
        # Both spawn within the reference server's spawn area.
        player.wait(lambda: len(player.columns) >= 36, seconds=30)
        other.wait(lambda: len(other.columns) >= 36, seconds=30)
        shared = sorted(player.columns.keys() & other.columns.keys())
        assert len(shared) >= 9, shared
        ores = defaultdict(list)
        biomes, water, surfaces = set(), set(), []
        for key in shared:
            mask, data = player.columns[key]
            mask2, other_data = other.columns[key]
            size = mask.bit_count() * 4096
            assert mask == mask2, (key, mask, mask2)
            # Grass, leaves and liquids can change while players receive their views.
            if data[:size] != other_data[:size]:
                changed = {(a,b) for a,b in zip(data[:size], other_data[:size]) if a != b}
                assert all(a not in (7,14,15,16,21,56,73) and b not in (7,14,15,16,21,56,73) for a,b in changed), (key, changed)
            assert data[-256:] == other_data[-256:]
            biomes.update(data[-256:])
            tops = [-1] * 256
            for sy in range(16):
                if not mask & (1 << sy):
                    continue
                base = (mask & ((1 << sy) - 1)).bit_count() * 4096
                for i, block in enumerate(data[base:base+4096]):
                    y = sy * 16 + i // 256
                    if block in (14, 15, 16, 21, 56, 73, 74):
                        ores[block].append(y)
                    if block in (8, 9):
                        water.add(y)
                    if block in (1, 2, 3, 12, 13, 24):
                        tops[i % 256] = y
            surfaces.extend(tops)
        assert {14, 15, 16, 21, 56, 73} <= ores.keys()
        print("Reference seed 12529, shared columns", len(shared), "biomes", sorted(biomes),
              "ground Y", (min(surfaces), max(surfaces)), "water max Y", max(water, default=None),
              "ore ID: (count, min Y, max Y)", {k:(len(v),min(v),max(v)) for k,v in sorted(ores.items())})
    finally:
        other.close()


def population(player):
    player.wait(lambda: player.position is not None)
    x,z=player.position
    player.wait(lambda:any(90<=m[0]<=93 for m in player.mobs.values()),seconds=90)
    animals={m[0] for m in player.mobs.values() if 90<=m[0]<=93}
    player.send(b"\x03"+string("/time set 15500"))
    player.wait(lambda: any(m[0] in (50,51,52,54) for m in player.mobs.values()),seconds=90)
    monsters={m[0] for m in player.mobs.values() if m[0] in (50,51,52,54)}
    print(f"Natural flat Overworld population near {x},{z}: animals {animals}, night monsters {monsters}",flush=True)

def zombie_survival(port, keeper, difficulty, species):
    keeper.wait(lambda: keeper.position is not None)
    keeper.send(b"\x03" + string("/gamemode QA 1"))
    keeper.wait(lambda: keeper.mode == 1)
    keeper.send(b"\x03" + string("/time set 15500"))
    keeper.wait(lambda: 15500 <= keeper.time < 16000)
    walker = ReferencePlayer(port, "Walker")
    try:
        walker.wait(lambda: walker.position is not None)
        keeper.send(b"\x03" + string("/tp Walker QA"))
        walker.wait(lambda: len(walker.corrections) >= 2)
        x, z = keeper.position
        keeper.move(x + .5, 4, z + .5)
        walker.move(x + 8.5, 4, z + .5)
        walker.trace_entity = walker.entity
        keeper.pump(3.2)
        keeper.select(383, damage=species)
        keeper.use((x + 2, 3, z), 1, 383, species)
        start = ((x + 2) * 32 + 16, 128, z * 32 + 16)
        assert keeper.difficulty == walker.difficulty == difficulty
        if difficulty == 0:
            for peer in keeper, walker:
                peer.wait(lambda: any(m[:2] == (species, start) for m in peer.mob_spawns.values()))
                eid = next(i for i,m in peer.mob_spawns.items() if m[:2] == (species, start))
                peer.wait(lambda: eid in peer.destroyed)
                print("Peaceful removed", species, eid, flush=True)
            assert walker.health[0] == 20
            return
        keeper.wait(lambda: any(m[:2] == (species, start) for m in keeper.mobs.values()))
        attacker = next(i for i, m in keeper.mobs.items() if m[:2] == (species, start))
        walker.wait(lambda: attacker in walker.mobs)
        keeper.wait(lambda: keeper.mobs[attacker][1][0] >= start[0] + 64, seconds=12)
        walker.wait(lambda: walker.health and walker.health[0] < 20, seconds=12)
        first = walker.health[0]
        first_hit = time.monotonic()
        keeper.wait(lambda: keeper.status.get(walker.entity) == 2)
        walker.wait(lambda: walker.health[0] < first, seconds=8)
        print("Mob hit interval", round(time.monotonic()-first_hit, 3), "victim track", walker.hurt_motion, flush=True)
        hit = ((0,3,4,6) if species == 54 else (0,2,2,3))[difficulty]
        assert (first, walker.health[0]) == (20-hit,20-2*hit), (first, walker.health)
        print("Observed", species, difficulty, first, walker.health[0], flush=True)
        print(f"Difficulty {difficulty} mob {attacker} pursued Walker across level ground. "
              f"Observer saw hurt, health 20 -> {first} -> {walker.health[0]}", flush=True)
    finally:
        walker.close()


def livestock_loot(port, player):
    observer = ReferencePlayer(port, "Counter")
    try:
        player.wait(lambda: player.position is not None)
        observer.wait(lambda: observer.position is not None)
        x,z = player.position
        player.send(b"\x03"+string("/tp Counter QA"))
        observer.pump(.8)
        observer.move(x-4.5,4,z+.5)
        for species, guaranteed in ((93,365),(91,35)):
            player.move(x+2.5,4,z+.5)
            old = set(player.mobs)
            player.select(383,damage=species)
            player.use((x,3,z),1,383,damage=species)
            player.wait(lambda: any(i not in old and m[0]==species for i,m in player.mobs.items()))
            mob = next(i for i,m in player.mobs.items() if i not in old and m[0]==species)
            observer.wait(lambda: mob in observer.mobs)
            before = set(player.drops)
            player.select(276)
            player.send(b"\x03"+string("/gamemode QA 0"))
            player.wait(lambda: player.mode==0)
            hit = b"\x07"+struct.pack(">iiB",player.entity,mob,1)
            player.send(hit)
            player.wait(lambda: mob in player.status)
            if player.status[mob] == 2:
                player.pump(.75)
                px,py,pz = (v/32 for v in player.mobs[mob][1])
                player.move(px+1.5,py,pz)
                player.send(hit)
            player.wait(lambda: player.status.get(mob)==3)
            for peer in (player,observer):
                peer.wait(lambda: any(i not in before and d[0][0]==guaranteed for i,d in peer.drops.items()))
            player.pump(1)
            observer.pump(.2)
            drops = [{i:d[0] for i,d in peer.drops.items() if i not in before} for peer in (player,observer)]
            assert drops[0] == drops[1] and sum(v[1] for v in drops[0].values() if v[0]==guaranteed)==1
            print("Species",species,"both peers saw",drops[0],flush=True)
            player.send(b"\x03"+string("/gamemode QA 1"))
            player.wait(lambda: player.mode==1)
    finally:
        observer.close()


def sunlight_experience(port, player, delay):
    observer = ReferencePlayer(port, "Watcher")
    try:
        for p in (player, observer):
            p.wait(lambda: any(m[0] == 54 for m in p.mobs.values()))
        target = next(i for i,m in player.mobs.items() if m[0] == 54)
        player.select(276)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.send(bytes([7]) + struct.pack(">iiB", player.entity, target, 1))
        observer.wait(lambda: observer.status.get(target) == 2)
        player.pump(delay+.05)
        player.send(bytes([3]) + string("/time set 6000"))
        for p in (observer,player):
            p.wait(lambda: target in p.destroyed, seconds=16)
            p.pump(.5)
            total = sum(value for _,value in p.orbs.values())
            assert total == (5 if delay == 0 else 0), (delay, total)
        print("Both peers observed sunlight death after a sword hit. Delay",delay,"seconds, XP",total,flush=True)
    finally:
        observer.close()


def mob_experience(port, player):
    observer = ReferencePlayer(port, "Counter")
    try:
        player.wait(lambda: player.position is not None)
        observer.wait(lambda: observer.position is not None)
        x, z = player.position
        player.send(bytes([3]) + string("/tp Counter QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        observer.move(x-4.5, 4, z+.5)
        player.send(bytes([3]) + string("/time set 16000"))
        for species in (93, 90, 91, 92, 96, 54, 51, 52, 59, 60, 57, 61):
            player.move(x+2.5, 4, z+.5)
            before = set(player.mobs)
            player.select(383, damage=species)
            player.use((x, 3, z), 1, 383, damage=species)
            player.wait(lambda: any(i not in before and m[0] == species for i,m in player.mobs.items()))
            target = next(i for i,m in player.mobs.items() if i not in before and m[0] == species)
            observer.wait(lambda: target in observer.mobs)
            previous = [set(p.orbs) for p in (player, observer)]
            player.select(276)
            player.send(bytes([3]) + string("/gamemode QA 0"))
            player.wait(lambda: player.mode == 0)
            for hit in range(8):
                pos = player.mobs[target][1]
                px,py,pz = (n/32 for n in pos)
                player.move(px+1.9, py, pz)
                player.send(bytes([7]) + struct.pack(">iiB", player.entity, target, 1))
                player.pump(.65)
                if player.status.get(target) == 3:
                    break
            assert player.status.get(target) == 3, (species, target, player.status)
            for peer, known in zip((player,observer),previous):
                peer.wait(lambda: any(i not in known for i in peer.orbs))
            player.pump(.6)
            observer.pump(.2)
            rewards = [sorted(o[1] for i,o in p.orbs.items() if i not in old)
                       for p,old in zip((player,observer),previous)]
            assert rewards[0] == rewards[1], (species, rewards)
            total = sum(rewards[0])
            assert (1 <= total <= 3 if species in (90,91,92,93,96) else total == (10 if species == 61 else 5)), (species, rewards)
            print("Player kill",species,"awarded",rewards[0],"to both observers",flush=True)
            player.send(bytes([3]) + string("/gamemode QA 1"))
            player.wait(lambda: player.mode == 1)
    finally:
        observer.close()


def pumpkin_golems(port,keeper):
    observer=ReferencePlayer(port,"Watcher")
    try:
        keeper.wait(lambda:keeper.position is not None)
        observer.wait(lambda:observer.position is not None)
        keeper.send(b"\x03"+string("/tp Watcher QA"))
        observer.pump(.5)
        x,z=keeper.position
        observer.move(x-3.5,4,z+.5)
        for material,species,dx in [(80,97,2),(42,99,5)]:
            cx=x+dx;cz=z+2
            keeper.move(cx+.5,4,cz-2.5)
            keeper.select(material,count=16)
            for y in [3,4]:
                keeper.use((cx,y,cz),1,material)
                keeper.wait(lambda:keeper.block((cx,y+1,cz))==(material,0))
            if species==99:
                for face,off in [(4,-1),(5,1)]:
                    keeper.use((cx,5,cz),face,material)
                    keeper.wait(lambda:keeper.block((cx+off,5,cz))==(material,0))
            keeper.select(86)
            keeper.use((cx,5,cz),1,86)
            for peer in (keeper,observer):
                peer.wait(lambda:any(m[0]==species for m in peer.mobs.values()))
                peer.wait(lambda:peer.block((cx,4,cz))==(0,0))
            print("Pumpkin build",species,next(m[1:] for m in keeper.mobs.values() if m[0]==species),flush=True)
    finally:
        observer.close()


def track_target(keeper, victim, mob, species):
    def jump_with_motion(events):
        velocity = None
        arc = []
        for kind, value in events:
            if kind == "velocity":
                velocity = value
            elif kind == "move":
                if value[1] > 128 and velocity is not None:
                    arc.append((value, velocity))
                elif value[1] == 128:
                    if (max((p[1] for p, _ in arc), default=128) >= 152
                            and any(v[1] > 0 for _, v in arc)
                            and any(v[1] < 0 for _, v in arc)):
                        return arc + [(value, velocity)]
                    arc = []
                velocity = None
        return []

    peers = (keeper, victim)
    for peer in peers:
        peer.trace_entity = mob
    matched = []
    for leg in range(24):
        # Move onto alternating sides of the same mob on a level grass field.
        mx, _, mz = (v / 32 for v in keeper.mobs[mob][1])
        dx, dz = [(0, 5), (-5, 0), (0, -5), (5, 0)][leg % 4]
        expected = round(-math.atan2(dx, dz) * 128 / math.pi) % 256
        begin = [len(peer.head_turns) for peer in peers]
        victim.move(mx + dx, 4, mz + dz)
        keeper.pump(.65)
        victim.pump(.08)
        aligned = [
            {q for q in peer.head_turns[n:] if abs((q - expected + 128) % 256 - 128) < 32}
            for peer, n in zip(peers, begin)
        ]
        if aligned[0] & aligned[1]:
            matched.append(expected)
        observed = [[pos for event, pos in peer.hurt_motion if event == "move"] for peer in peers]
        arcs = [jump_with_motion(peer.hurt_motion) for peer in peers] if species != 54 else []
        if len(set(matched)) >= 2 and all(arcs):
            if arcs:
                print("Jump positions and preceding 1C velocities for each observer", arcs, flush=True)
            print("Species", species, "both peers tracked headings", matched,
                  "head bytes", keeper.head_turns, flush=True)
            print("Observed fixed-point route", observed[0], "body looks", keeper.body_looks, flush=True)
            return
    raise AssertionError((species, matched, keeper.head_turns, keeper.hurt_motion))


def walking_cadence(peers, mob):
    # Read both sockets continuously. Draining a backlog would distort the intervals.
    def sample(peer):
        peer.trace_entity = mob
        peer.wait(lambda: len(peer.movement_samples) >= 9)

    with ThreadPoolExecutor(max_workers=2) as threads:
        list(threads.map(sample, peers))
    for peer in peers:
        samples = peer.movement_samples
        intervals = [round((b[0] - a[0]) * 1000) for a, b in zip(samples, samples[1:])]
        print("Walk packet IDs", [hex(p) for _, p, _ in samples],
              "intervals ms", intervals, "positions", [pos for _, _, pos in samples], flush=True)
        assert all(p in (0x1f, 0x21) for _, p, _ in samples[1:])
        assert 80 <= statistics.median(intervals) <= 230, intervals


def mob_encounter(port, keeper, species, sample_walk=False, arrow_range=7, venom=None, daylight=None, blaze_impact=None, difficulty=None, ghast_trial=None, ghast_fireproof=False):
    keeper.wait(lambda: keeper.position is not None)
    keeper.send(b"\x03" + string("/gamemode QA 1"))
    keeper.wait(lambda: keeper.mode == 1)
    hour=6000 if daylight else 15500
    keeper.send(b"\x03" + string(f"/time set {hour}"))
    keeper.wait(lambda: hour <= keeper.time < hour+500)
    victim = ReferencePlayer(port, "Walker")
    try:
        victim.wait(lambda: victim.position is not None)
        if ghast_trial and victim.mode==1:
            keeper.send(bytes([3])+string("/gamemode Walker 0"))
            victim.wait(lambda:victim.mode==0)
        keeper.send(b"\x03" + string("/tp Walker QA"))
        victim.wait(lambda: len(victim.corrections) >= 2)
        x, z = keeper.position
        keeper.move(x+.5, 4, z+.5)
        switch = blaze_impact in ("charge", "volley", "last")
        if blaze_impact:
            import reference_blaze
            offset = 3.75 if blaze_impact=="melee" else 6.5 if switch else 5.5
        else:
            offset = 4.5 if species == 50 or daylight else 2.5+arrow_range if species == 51 else 9.5
        if ghast_trial=="distant":
            for waypoint in (5,10,15):
                victim.move(x+waypoint,4,z+.5)
                victim.pump(.4)
            offset=18.5
        victim.move(x+offset, 4, z+.5)
        if sample_walk:
            victim.pump(.2)
            victim.move(x+16.5, 4, z+.5)
        if switch or blaze_impact=="protected" or ghast_fireproof:
            keeper.send(bytes([3])+string("/gamemode Walker 1"))
            victim.wait(lambda:victim.mode==1)
            victim.select(373, damage=8195)
            victim.pump(.3)
            keeper.send(bytes([3])+string("/gamemode Walker 0"))
            victim.wait(lambda:victim.mode==0)
            victim.use((-1,255,-1),255,373,damage=8195)
            victim.wait(lambda:victim.potion_events)
            keeper.wait(lambda:keeper.potion_colors.get(victim.entity)==14981690)
        keeper.pump(3.2)
        if switch:
            reference_blaze.shelter(keeper, victim, x, z)
        keeper.select(383, damage=species)
        keeper.use((x+2,3,z), 1, 383, species)
        start = ((x+2)*32+16, 128, z*32+16)
        keeper.wait(lambda: any(m[:2] == (species, start) for m in keeper.mobs.values()))
        mob = next(i for i,m in keeper.mobs.items() if m[:2] == (species, start))
        victim.wait(lambda: mob in victim.mobs)
        if ghast_trial:
            import reference_ghast
            return reference_ghast.observe(port,keeper,victim,mob,ghast_trial)
        if switch or blaze_impact=="melee":
            return reference_blaze.observe(keeper,victim,mob,blaze_impact,difficulty)
        if daylight:
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p:p.pump(4),(keeper,victim)))
            print("Daylight",species,victim.health,victim.potion_events,flush=True)
            assert victim.health[0]==20 and not victim.potion_events
            # A passive spider can wander during the daylight control.
            mx,_,mz=(n/32 for n in victim.mobs[mob][1])
            print("Spider at",mx,mz,"player at",x+4.5,z+.5,flush=True)
            victim.move(mx+1.5,4.,mz)
            if daylight=="dusk":
                keeper.send(b"\x03"+string("/time set 15500"))
                keeper.wait(lambda:15500<=keeper.time<16000)
            else:
                victim.send(bytes([7])+struct.pack(">iiB",victim.entity,mob,1))
                keeper.wait(lambda:keeper.status.get(mob)==2)
        if venom is not None:
            victim.wait(lambda:victim.health and victim.health[0]<20,seconds=16)
            # The observer may still be processing the time change while
            # the first poison pulse arrives on the victim's socket.
            first_health=victim.health[0]
            keeper.wait(lambda:keeper.status.get(victim.entity)==2)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p:p.pump(.25),(keeper,victim)))
            duration=(0,0,140,300)[venom] if species==59 else 0
            print("Bite",species,venom,first_health,victim.potion_events,keeper.potion_colors,flush=True)
            assert first_health==(17 if venom==3 else 18)
            assert victim.potion_events[:1]==([(victim.entity,19,0,duration)] if duration else [])
            assert keeper.potion_colors.get(victim.entity,0)==(5149489 if duration else 0)
            assert not keeper.potion_events
            return
        if sample_walk:
            walking_cadence((keeper, victim), mob)
            return
        if species in (52,54,59):
            track_target(keeper,victim,mob,species)
            return
        if species in (56,61):
            obj = 63 if species==56 else 64
            for peer in (keeper,victim):
                peer.wait(lambda:any(o[0]==obj for o in peer.objects.values()),seconds=35)
            shot=next(o for o in keeper.objects.values() if o[0]==obj)
            assert any(o==shot for o in victim.objects.values())
            print("Species",species,"observed object",shot,"shooter",mob,flush=True)
            if blaze_impact:
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(lambda p:p.pump(2),(keeper,victim)))
                shots=[e for e,o in keeper.objects.items() if o[:2]==(64,mob)]
                assert shots and all(victim.objects.get(e)==keeper.objects[e] for e in shots)
                print("Volley",shots,"health",victim.health_events,"flags",keeper.flags.get(victim.entity),"status",keeper.status.get(victim.entity),flush=True)
                if blaze_impact=="protected":
                    assert victim.health[0]==20 and victim.entity not in keeper.status,"possible melee interference, repeat trial"
                    assert not any(eid==victim.entity and f&1 for eid,f in keeper.flag_events)
                else:
                    assert len(victim.health_events)>1,"volley missed, repeat trial"
                    assert victim.health_events[1][1]==(20,17,15,13)[difficulty],"possible melee interference, repeat trial"
                    assert any(eid==victim.entity and f&1 for eid,f in keeper.flag_events)
                    assert keeper.status.get(victim.entity)==2
            return
        if species == 50:
            keeper.wait(lambda: keeper.mobs[mob][2][16] == (1,))
            for peer in (keeper, victim):
                peer.wait(lambda: bool(peer.explosions), seconds=12)
            a, b = keeper.explosions[-1], victim.explosions[-1]
            assert a[:3] == b[:3] and a[1] == 3 and a[2]
            print("Creeper blast", a[:2], "records", len(a[2]), flush=True)
        else:
            for peer in (keeper,victim):
                peer.wait(lambda: any(o[:2] == (60, mob) for o in peer.objects.values()), seconds=15)
            print("Skeleton arrow", next(o for o in keeper.objects.values() if o[:2] == (60,mob)), flush=True)
        victim.wait(lambda: victim.health and victim.health[0] < 20, seconds=30)
        keeper.wait(lambda: keeper.status.get(victim.entity) in (2,3))
        print("Walker health", victim.health[0], "observer status", keeper.status[victim.entity], flush=True)
        if species == 51:
            keeper.send(b"\x03" + string("/time set 6000"))
            keeper.wait(lambda: keeper.mobs[mob][2][0][0] & 1, seconds=18)
            print("Daylight fire metadata", keeper.mobs[mob][2][0], flush=True)
        keeper.pump(.6)
        if species==50:
            victim.pump(.1)
            dirt=[{i for i,d in peer.drops.items() if d[0][0]==3} for peer in (keeper,victim)]
            assert dirt[0]==dirt[1],dirt
            print("Dirt entities after blast",len(dirt[0]),flush=True)
    finally:
        victim.close()


def give_items(port, operator):
    operator.wait(lambda: operator.position is not None)
    guest = ReferencePlayer(port, "Guest")
    try:
        guest.wait(lambda: guest.position is not None)
        operator.send(b"\x03" + string("/tp Guest QA"))
        guest.wait(lambda: len(guest.corrections) >= 2)
        x, z = operator.position
        operator.move(x - 4.5, 4., z + .5)
        guest.move(x + .5, 4., z + .5)
        operator.send(b"\x03" + string("/give Guest 383 2 92"))
        guest.pump(1.)
        operator.pump(.3)
        observed = [{eid for eid, drop in peer.drops.items() if drop[0] == (383, 2, 92)}
                    for peer in (operator, guest)]
        assert len(observed[0]) == 1 and observed[0] == observed[1], observed
        eid, = observed[0]
        print(f"Both clients saw /give toss egg stack {guest.drops[eid]} for Guest", flush=True)
    finally:
        guest.close()


def knockback(port, attacker):
    attacker.wait(lambda: attacker.position is not None)
    x, z = attacker.position
    observer = ReferencePlayer(port, "Stockman")
    try:
        observer.wait(lambda: observer.position is not None)
        attacker.send(b"\x03" + string("/tp Stockman QA"))
        observer.wait(lambda: len(observer.corrections) >= 2)
        for offset, kind in enumerate((90, 91, 92, 54)):
            if kind == 54:
                attacker.send(b"\x03" + string("/time set 15000"))
            base = (x + 2, 3, z + 3 * offset)
            start = (base[0]*32 + 16, 128, base[2]*32 + 16)
            attacker.move(base[0]-1.5, 4., base[2]+.5)
            attacker.select(383, damage=kind)
            attacker.use(base, 1, 383, kind)
            attacker.wait(lambda: any(m[:2] == (kind, start) for m in attacker.mobs.values()))
            mob = next(i for i, m in attacker.mobs.items() if m[:2] == (kind, start))
            observer.wait(lambda: mob in observer.mobs)
            for peer in (attacker, observer):
                peer.trace_entity = mob
                peer.hurt_motion.clear()
            attacker.select(296)
            attacker.send(b"\x07" + struct.pack(">iiB", attacker.entity, mob, 1))
            attacker.wait(lambda: attacker.status.get(mob) == 2)
            attacker.pump(3.)
            observer.wait(lambda: observer.status.get(mob) == 2)
            observer.pump(.25)
            for peer in (attacker, observer):
                trail = [v for event, v in peer.hurt_motion if event == "move"]
                impulses = [v for event, v in peer.hurt_motion if event == "velocity"]
                print(f"species {kind} start {start} impulse {impulses[:3]} positions {trail[:12]} "
                      f"end {trail[-1:]}", flush=True)
                assert any(vx > 2700 and vy > 2000 for vx, vy, _ in impulses), impulses
                assert trail and max(v[1] for v in trail) > start[1], peer.hurt_motion
                if kind in (90, 91, 92):
                    path = sum(math.dist(a, b) / 32 for a, b in zip(trail, trail[1:]))
                    assert path > 5 and any(p[1] == 128 for p in trail), trail
    finally:
        observer.close()


def stage_visitors(world, cage, dimension=0, offsets=(1.5,-1.5), xp_level=0, xp_progress=0., equipment=(), target_equipment=(), target_health=20, blindness=False, names=("QA","Watcher"), target_fireproof=False, starving=False, survival=False, swing_effects=()):
    """Create minimal native player records only in the disposable reference copy."""
    x,y,z = cage
    def named(kind, name, value):
        key = name.encode()
        return struct.pack(">BH", kind, len(key)) + key + value
    def vector(name, kind, layout, values):
        return named(9,name,struct.pack(">Bi",kind,len(values)) + struct.pack(layout,*values))
    root = world / "players"
    root.mkdir(parents=True, exist_ok=True)
    for name,offset in zip(names,offsets):
        initial = target_health if name=="Watcher" else 20
        if starving:
            initial = {"QA":11, "Watcher":10, "Hungry":1}[name]
        fields = (vector("Pos",6,">ddd",(x+offset,y,z+.5)) +
                  vector("Motion",6,">ddd",(0,0,0)) + vector("Rotation",5,">ff",(0,0)) +
                  named(3,"Dimension",struct.pack(">i",dimension)) + named(2,"Health",struct.pack(">h",initial)) +
                  named(3,"playerGameType",struct.pack(">i",int(not starving and not survival))))
        if starving:
            fields+=named(3,"foodLevel",struct.pack(">i",0))+named(5,"foodSaturationLevel",struct.pack(">f",0.))
        if swing_effects:
            effects = swing_effects[name]
            if effects:
                values = b"".join(named(1, "Id", bytes([kind])) +
                                  named(1, "Amplifier", bytes([amplifier])) +
                                  named(3, "Duration", struct.pack(">i", 1600)) + bytes(1)
                                  for kind, amplifier in effects)
                fields += named(9, "ActiveEffects", struct.pack(">Bi", 10, len(effects)) + values)
        elif (blindness and name=="QA") or (target_fireproof and name=="Watcher"):
            effect = named(1,"Id",bytes([15 if name=="QA" else 12])) + named(1,"Amplifier",bytes([0])) + named(3,"Duration",struct.pack(">i",1600 if name=="QA" else 6000)) + bytes(1)
            fields += named(9,"ActiveEffects",struct.pack(">Bi",10,1)+effect)
        if target_health!=20 and name=="Watcher": fields+=named(3,"foodLevel",struct.pack(">i",16))
        kit = equipment if name=="QA" else target_equipment
        if kit:
            contents=b""
            for slot, item, effect, level, *wear in kit:
                stack=named(1,"Slot",struct.pack(">b",slot))+named(2,"id",struct.pack(">h",item))+named(1,"Count",bytes([1]))+named(2,"Damage",struct.pack(">h",wear[0] if wear else 0))
                if level:
                    row=named(2,"id",struct.pack(">h",effect))+named(2,"lvl",struct.pack(">h",level))+bytes(1)
                    stack+=named(10,"tag",named(9,"ench",struct.pack(">Bi",10,1)+row)+bytes(1))
                contents+=stack+bytes(1)
            fields+=named(9,"Inventory",struct.pack(">Bi",10,len(kit))+contents)
        if (xp_level or xp_progress) and name=="QA":
            total=sum(7 + 7*level//2 for level in range(xp_level)) + int(xp_progress*(7+7*xp_level//2))
            fields+=named(3,"XpLevel",struct.pack(">i",xp_level))+named(3,"XpTotal",struct.pack(">i",total))+named(5,"XpP",struct.pack(">f",xp_progress))
        (root / (name + ".dat")).write_bytes(gzip.compress(bytes([10,0,0])+fields+bytes(1)))


def experience_trial(port, player):
    """The copied fixture contains 25 one-point and 25 37-point native orbs."""
    observer = ReferencePlayer(port, "Watcher")
    try:
        for peer in (player,observer):
            peer.wait(lambda: peer.position is not None)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        player.wait(lambda: player.experience and player.experience[-1][2] == 950, seconds=20)
        observer.wait(lambda: len(observer.taken) == 50)
        progress, level, total = player.experience[-1]
        assert (level, total) == (21,950) and abs(progress-.9125) < .0001
        assert any(level==1 and total==7 for _,level,total in player.experience)
        initial = set(observer.orbs)
        player.send(bytes([3]) + string("/kill"))
        player.wait(lambda: player.health and player.health[0] <= 0)
        observer.wait(lambda: sum(v for i,(_,v) in observer.orbs.items() if i not in initial) == 100)
        player.send(bytes([9]) + struct.pack(">ibbH",0,1,0,256) + string("flat"))
        player.wait(lambda: player.respawns and player.experience[-1] == (0.,0,0))
        print("50 collected orbs, 950 XP at level 21, death released 100, respawn reset XP", flush=True)
    finally:
        observer.close()


def end_trial(port, player, trial, center):
    observer = ReferencePlayer(port, "Watcher")
    try:
        for peer in (player, observer):
            peer.wait(lambda: peer.position is not None)
        if trial == "enter":
            x, y, z = center
            for peer in (player, observer):
                peer.wait(lambda: peer.block(center) == (119, 0), seconds=20)
            for peer in (player, observer):
                start, _, feet, start_z = peer.corrections[-1]
                print("Approaching original portal", (start,feet,start_z), flush=True)
                peer.move(x+.5, y+.1, z+.5)
                peer.wait(lambda: any(r[0][0] == 1 for r in peer.respawns), seconds=20)
                peer.wait(lambda: peer.corrections[-1][0] == 100 and peer.corrections[-1][3] == 0)
                peer.wait(lambda: peer.block((100, 48, 0)) == (49, 0), seconds=20)
                print("End arrival", peer.respawns[-1], peer.corrections[-1], flush=True)
                if peer is player:
                    observer.pump(.2)
                    assert not observer.respawns and observer.block(center) == (119, 0)
            return
        if trial == "dragon-contact":
            peers = (player, observer)
            for peer in peers:
                assert peer.mode == 0
                peer.wait(lambda: any(k == 63 for k, _, _ in peer.mobs.values()))
            boss = next(e for e, (k, _, _) in player.mobs.items() if k == 63)
            assert observer.mobs[boss][0] == 63
            player.trace_entity = boss
            observer.trace_entity = observer.entity
            start = time.monotonic()
            last = None
            while time.monotonic() - start < 65:
                for peer in peers:
                    peer.pump(.04)
                pos = tuple(v / 32 for v in player.mobs[boss][1])
                state = tuple(p.health[0] if p.health else None for p in peers)
                if state != last or abs(pos[1] - center[1]) < 6:
                    print("Contact", player.difficulty, round(time.monotonic() - start, 2),
                          pos, player.body_looks[-1:], state, observer.hurt_motion[-2:], flush=True)
                last = state
                if 0 in state or all(any(h < 20 for _, h in p.health_events) for p in peers):
                    break
            hits = [next((h for _, h in p.health_events if h < 20), None) for p in peers]
            print("First hit health", hits, flush=True)
            assert 10 in hits and all(h in (None, 10) for h in hits), hits
            return
        if trial in ("dragon-wall","dragon-more"):
            from collections import Counter
            materials = ((1,5,7,20,41,49,89,98,121) if trial == "dragon-wall" else
                         (2,3,4,12,13,14,15,16,17,19,21,22,24,42,45,47,48,57,80,87,112))
            sites = {(x,y,z):materials[(x+3*z+5*y)%len(materials)]
                     for x in range(3,14) for y in range(125,135) for z in range(3,14)}
            for peer in (player,observer):
                peer.wait(lambda: (0,0) in peer.columns and any(m[0]==63 for m in peer.mob_spawns.values()),seconds=20)
                peer.pump(2)
                removed = {p:v for p,v in sites.items() if peer.block(p) == (0,0)}
                print(peer.entity,Counter(removed.values()),Counter(p[1] for p in removed),
                      sorted(peer.drops),flush=True)
                assert set(removed.values()) == set(materials) - {7,49,121} and not peer.drops
                if peer is player:
                    prior = removed
                else:
                    print("shared",len(set(removed)&set(prior)),flush=True)
                    assert removed == prior
            return
        if trial in ("dragon", "dragon-death", "dragon-heal"):
            for peer in (player, observer):
                peer.wait(lambda: any(m[0] == 63 for m in peer.mobs.values()), seconds=15)
            boss = next(i for i, m in player.mobs.items() if m[0] == 63)
            assert boss in observer.mobs
            initial = player.mobs[boss][1]
            if trial == "dragon":
                for peer in (player, observer):
                    peer.wait(lambda: peer.mobs[boss][1] != initial and peer.mobs[boss][2].get(16) == (200,))
                print("Both peers saw a flying type 63 with 200 health", initial, flush=True)
                return
            if trial == "dragon-death":
                x, z = initial[0]//32, initial[2]//32
                for peer in (player, observer):
                    peer.wait(lambda: peer.block((x,68,z)) == (122,0), seconds=22)
                    peer.wait(lambda: boss in peer.destroyed)
                    assert sum(peer.block((x+dx,64,z+dz)) == (119,0)
                               for dx in range(-3,4) for dz in range(-3,4)) == 20
                    print("Fountain", (x,64,z), "observed XP", sum(v for _,v in peer.orbs.values()), flush=True)
                return
            x, y, z = center
            fixed = (32*x+16,32*y,32*z+16)
            player.wait(lambda: any(o[:3] == (51,0,fixed) for o in player.objects.values()))
            crystal = next(e for e,o in player.objects.items() if o[:3] == (51,0,fixed))
            player.wait(lambda: 150 < player.mobs[boss][2].get(16,(0,))[0] < 200)
            hp = player.mobs[boss][2][16][0]
            player.send(bytes([7]) + struct.pack(">iiB",player.entity,crystal,1))
            for peer in (player, observer):
                peer.wait(lambda: crystal in peer.destroyed and
                          0 < peer.mobs[boss][2].get(16,(0,))[0] <= hp-8)
            print("Both peers observed healing and the loss of the nearby crystal", hp, flush=True)
            return
        if trial in ("crystal","crystal-survival"):
            x, y, z = center
            fixed = (32*x+16, 32*y, 32*z+16)
            for peer in (player, observer):
                peer.wait(lambda: any(o[:3] == (51,0,fixed) for o in peer.objects.values()))
                peer.wait(lambda: peer.block((x,y-1,z)) == (7,0))
            entity = next(e for e,o in player.objects.items() if o[:3] == (51,0,fixed))
            # Punch the fire above the bedrock cap, then observe its return before striking the entity.
            player.send(bytes([14]) + struct.pack(">BiBiB",0,x,y-1,z,1))
            for peer in (player,observer):
                peer.wait(lambda: peer.block(center) == (51,0))
            if trial == "crystal-survival":
                player.send(bytes([3]) + string("/gamemode QA 0"))
                player.wait(lambda: player.mode == 0)
                player.move(x+1.5,y+1.,z+.5)
                player.pump(4.)
            player.send(bytes([7]) + struct.pack(">iiB",player.entity,entity,1))
            for peer in (player,observer):
                peer.wait(lambda: entity in peer.destroyed and bool(peer.explosions))
                assert peer.explosions[-1][:2] == ((x+.5,float(y),z+.5),6.)
                peer.wait(lambda: peer.block(center) == (0,0))
                assert peer.block((x,y-1,z)) == (7,0)
            if trial == "crystal-survival":
                player.wait(lambda: player.health and player.health[0] <= 0)
                print("Unarmored climber's health after the blast", player.health[0], flush=True)
                player.send(bytes([9]) + struct.pack(">ibbH",1,1,0,256) + string("default"))
                player.wait(lambda: any(r[0][0] == 0 for r in player.respawns))
                assert not observer.respawns
            print("Both players saw object 51, its radius-six blast and the surviving cap", center, flush=True)
            return
        if trial == "credits":
            # The input save supplies the exit portal, just as it supplies the stronghold for entry.
            x, y, z = center
            for peer in (player, observer):
                peer.wait(lambda: peer.block(center) == (119, 0), seconds=20)
            player.move(x + .5, y + .2, z + .5)
            player.wait(lambda: (4, 0) in player.reasons)
            assert not player.respawns
            observer.wait(lambda: player.entity in observer.destroyed)
            player.send(bytes([9]) + struct.pack(">ibbH", 1, 1, 1, 256) + string("default"))
            player.wait(lambda: any(r[0][0] == 0 for r in player.respawns))
            assert not observer.respawns and (4, 0) not in observer.reasons
            print("Exit credits, observer saw departure, then Overworld", player.respawns[-1], flush=True)
            return
        if trial == "mine-bed":
            for peer in (player, observer):
                peer.wait(lambda: peer.block((100, 48, 0)) == (49, 0), seconds=20)
            player.select(257)
            player.select(355, slot=37)
            player.send(bytes([3]) + string("/gamemode QA 0"))
            player.wait(lambda: player.mode == 0)
            wall = (100, 50, -3)
            player.wait(lambda: player.block(wall) is not None)
            assert player.block(wall) == (121, 0), player.block(wall)
            player.dig(wall)
            time.sleep(.95)
            player.send(bytes([14]) + struct.pack(">BiBiB", 2, *wall, 3))
            for peer in (player,observer):
                peer.expect({wall: (0,0)})
                peer.wait(lambda: any(d[0] == (121,1,0) for d in peer.drops.values()))
            player.send(bytes([16]) + struct.pack(">h", 1))
            player.use((99, 48, -1), 1, 355)
            for peer in (player, observer):
                peer.wait(lambda: peer.block((99,49,-1)) and peer.block((99,49,-1))[0] == 26)
            player.use((99,49,-1), 1, -1)
            for peer in (player, observer):
                peer.wait(lambda: bool(peer.explosions))
                assert peer.explosions[-1][1] == 5.
            print("Both players saw mined end stone, its drop and the bed explosion",
                  player.explosions[-1][:2], flush=True)
            return
        if trial == "void":
            player.send(bytes([3]) + string("/gamemode QA 0"))
            player.wait(lambda: player.mode == 0)
        x, _, y, z = player.corrections[-1]
        for h in range(int(y), -70, -2):
            player.move(x, h, z)
            time.sleep(.06)
        values = []
        started = time.monotonic()
        while player.health is None or player.health[0] > 0:
            old = player.health
            player.packet()
            if old != player.health:
                values.append((round(time.monotonic()-started, 2), player.health[0]))
            assert time.monotonic() - started < 15, values
        assert [hp for _, hp in values if hp < 20] == [16,12,8,4,0], values
        player.send(bytes([9]) + struct.pack(">ibbH", 1, 1, int(trial=="creative-void"), 256) + string("default"))
        player.wait(lambda: any(r[0][0] == 0 for r in player.respawns))
        print("End void damage", values, "and Overworld respawn", player.respawns[-1], flush=True)
    finally:
        observer.close()


def frame_trial(port,player):
    player.wait(lambda:player.position is not None)
    x,z=player.position
    watcher=ReferencePlayer(port,"Watcher")
    try:
        watcher.wait(lambda:watcher.position is not None)
        player.send(b"\x03"+string("/tp Watcher QA"))
        watcher.wait(lambda:len(watcher.corrections)>=2)
        player.select(120)
        for yaw,(dx,dz) in zip([0.,90.,180.,270.],[(0,2),(-2,0),(0,-2),(2,0)]):
            player.send(b"\x0d"+struct.pack(">ddddffB",x+.5,4.,5.62,z+.5,yaw,60.,1))
            p=(x+dx,4,z+dz)
            player.use((x+dx,3,z+dz),1,120)
            watcher.wait(lambda:watcher.block(p) and watcher.block(p)[0]==120)
            print("Frame placed facing yaw",yaw,"metadata",watcher.block(p)[1],flush=True)
    finally:watcher.close()


def eye_trial(port, player):
    """Record three Survival throws and what a second player actually receives."""
    observer = ReferencePlayer(port, "Watcher")
    try:
        for peer in (player, observer):
            peer.wait(lambda: peer.position is not None)
        player.select(381, count=6)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        for attempt in range(3):
            player.pump(.2)
            known = set(player.objects)
            before = set(observer.drops)
            effects = len(observer.effects)
            player.use((-1, 255, -1), 255, 381)
            player.wait(lambda: any(i not in known and v[0] == 72 for i, v in player.objects.items()))
            entity = next(i for i, v in player.objects.items() if i not in known and v[0] == 72)
            observer.wait(lambda: entity in observer.objects)
            for peer in (player, observer):
                peer.trace_entity = entity
                peer.movement_samples.clear()
                peer.hurt_motion.clear()
            start = player.objects[entity][2]
            for peer in (player, observer):
                peer.wait(lambda: entity in peer.destroyed, seconds=12)
                assert peer.objects[entity][1] == 0 and peer.movement_samples
            observer.pump(.25)
            delta = tuple((a - b) / 32 for a, b in zip(player.entity_positions[entity], start))
            velocity = [v for kind, v in player.hurt_motion if kind == "velocity"]
            life = player.destroyed[entity] - player.object_times[entity]
            returned = [v for i, v in observer.drops.items() if i not in before and v[0][0] == 381]
            broke = any(f[0] == 2003 for f in observer.effects[effects:])
            assert bool(returned) != broke, (returned, observer.effects[effects:])
            print("Original eye", attempt + 1, "start", start, "displacement", delta,
                  "lifetime", round(life, 2), "velocity samples", velocity,
                  "returned" if returned else "shattered", flush=True)
    finally:
        observer.close()


def stronghold_trial(port, player, center):
    x, y, z = center
    player.wait(lambda: player.position is not None)
    observer = ReferencePlayer(port, "Watcher")
    try:
        observer.wait(lambda: observer.position is not None)
        observer.move(x - 3.5, y + 1., z + .5)
        frames = [(x + d, y, z - 2, 0) for d in (-1,0,1)]
        frames += [(x + 2, y, z + d, 1) for d in (-1,0,1)]
        frames += [(x + d, y, z + 2, 2) for d in (-1,0,1)]
        frames += [(x - 2, y, z + d, 3) for d in (-1,0,1)]
        for peer in (player, observer):
            peer.wait(lambda: all(peer.block(t[:3]) in ((120,t[3]),(120,t[3]|4)) for t in frames), seconds=30)
        player.wait(lambda: any(v[0]==60 for v in player.spawners.values()))
        cage=next(q for q,v in player.spawners.items() if v[0]==60)
        player.move(x-3.5,y+1.,z-3.5)
        observer.move(x-4.5,y+1.,z-3.5)
        visible=lambda peer: {i for i,(kind,pos,_) in peer.mobs.items() if kind==60 and
                               abs(pos[0]/32-cage[0])<12 and abs(pos[2]/32-cage[2])<12}
        player.wait(lambda: bool(visible(player)),seconds=60)
        observer.wait(lambda: bool(visible(player)&visible(observer)),seconds=20)
        print("Both reference players saw a silverfish near cage",cage,flush=True)
        player.select(381)
        initial = sum(bool(player.block(t[:3])[1] & 4) for t in frames)
        for fx, fy, fz, orientation in frames:
            tx = fx + (.5 if fx == x else (1.5 if fx > x else -.5))
            tz = fz + (.5 if fz == z else (1.5 if fz > z else -.5))
            player.move(tx, y + 1., tz)
            if player.block((fx,fy,fz))[1] & 4:
                continue
            player.use((fx,fy,fz), 1, 381)
            for peer in (player,observer):
                peer.expect({(fx,fy,fz): (120,orientation|4)})
        interior = {(x+dx,y,z+dz):(119,0) for dx in (-1,0,1) for dz in (-1,0,1)}
        for peer in (player,observer):
            peer.expect(interior)
        print("Two original-server players activated a twelve-frame portal at",center,
              "initial eyes",initial,"and saw all nine interior portal blocks",flush=True)
    finally:
        observer.close()


def ravine_trial(port, player, foot):
    x, y, z = foot
    other = ReferencePlayer(port, "Watcher")
    sections = []
    try:
        for peer in (player, other):
            peer.wait(lambda: (x//16,z//16) in peer.columns, seconds=30)
            shaft = [peer.block((x,h,z))[0] for h in range(y-1,110)]
            assert shaft[0] != 0 and shaft[1] == 0, (foot, shaft[:4])
            height = next((n for n,b in enumerate(shaft[1:]) if b != 0), len(shaft)-1)
            assert height >= 20, (foot, height)
            sections.append((shaft[0],height,shaft[height+1] if height+1<len(shaft) else 0))
        assert sections[0] == sections[1]
        print("Two reference clients at", foot, "measured floor ID, clear height, ceiling ID", sections[0], flush=True)
    finally:
        other.close()


def dungeon_trial(port, player, cage):
    observer = ReferencePlayer(port, "Watcher")
    try:
        for peer in (player,observer):
            peer.wait(lambda: cage in peer.spawners, seconds=30)
            assert peer.block(cage)[0] == 52
        data = player.spawners[cage]
        print("Original cage",cage,"action 1 data",data,flush=True)
        assert data == observer.spawners[cage]
        x,y,z = cage
        def close_births(peer):
            return {i for i,(kind,pos) in peer.births.items() if kind==data[0] and
                    abs(pos[0]-x)<=5 and abs(pos[1]-y)<=2 and abs(pos[2]-z)<=5}
        player.wait(lambda:bool(close_births(player)),seconds=65)
        observer.wait(lambda:bool(close_births(player)&close_births(observer)),seconds=20)
        player.wait(lambda:any(e[0]==2004 and tuple(e[1:4])==cage for e in player.effects),seconds=60)
        print("Both original clients saw a nearby spawn of type",data[0],"and cage effect 2004",flush=True)
    finally:
        observer.close()


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("jar", type=Path)
    mode = args.add_mutually_exclusive_group()
    mode.add_argument("--pig-samples", type=int, default=0,
                      help="run an independent two-player adult pig loot sample in a fresh world")
    mode.add_argument("--world-entry", action="store_true")
    mode.add_argument("--terrain-import", type=Path, metavar="WORLD",
                      help="read landmarks from a disposable copy of an explored Kousaka seed 12613 world")
    mode.add_argument("--spawn-light",type=Path,metavar="WORLD",help="use the saved two-bay gameplay fixture")
    mode.add_argument("--experience",type=Path,metavar="WORLD")
    mode.add_argument("--end", type=Path, metavar="WORLD", help="compare an End portal or an existing native DIM1 on a copy")
    args.add_argument("--end-trial", choices=("enter","mine-bed","void","creative-void","credits","crystal","crystal-survival","crystal-shot","dragon-shot","dragon-contact","dragon-wall","dragon-more","dragon","dragon-death","dragon-heal"), default="enter")
    mode.add_argument("--falling-import",type=Path)
    mode.add_argument("--falling-contact",type=Path)
    mode.add_argument("--falling",choices=("sand","gravel","egg","egg-torch","egg-use","egg-dig","egg-creative","egg-builder","torch","slab","water","stack","save"))
    mode.add_argument("--carried-block",choices=("death","lift","place","palette","plants"))
    mode.add_argument("--map-import",type=Path)
    mode.add_argument("--map-craft",action="store_true")
    args.add_argument("--map-negative", action="store_true")
    args.add_argument("--map-away", choices=("nether", "end", "distant"))
    mode.add_argument("--painting-import",type=Path)
    mode.add_argument("--paintings",choices=("faces","wall","support","save"))
    mode.add_argument("--pearl",choices=("creative","grace","survival","down","wall"))
    mode.add_argument("--eyes", type=Path, metavar="WORLD", help="observe three throws from a staged position in a disposable original world")
    mode.add_argument("--frames", action="store_true")
    mode.add_argument("--stronghold", type=Path, metavar="WORLD")
    mode.add_argument("--ravine", type=Path, metavar="WORLD", help="sample a tall cave cross section from two clients")
    mode.add_argument("--dungeon", type=Path, metavar="WORLD", help="observe a spawner in a copy of an explored save")
    args.add_argument("--cage", "--at", nargs=3, type=int, default=(1122,18,611), metavar=("X","Y","Z"))
    mode.add_argument("--desert-crops", choices=("farm","contact","armor","growth"))
    mode.add_argument("--mushrooms", type=int, choices=(39,40))
    args.add_argument("--mushroom-tool", choices=("hand","axe","silk"), default="axe")
    mode.add_argument("--bench", action="store_true")
    mode.add_argument("--cauldron", action="store_true")
    mode.add_argument("--signs", choices=("write","remove","check"))
    args.add_argument("--sign-world", type=Path)
    args.add_argument("--export-signs", type=Path)
    mode.add_argument("--gates", action="store_true")
    mode.add_argument("--snow-edits", choices=("materials", "replace", "inventory"))
    mode.add_argument("--torch-support", choices=("materials", "priority", "upper", "switches", "plates"))
    mode.add_argument("--slabs", action="store_true")
    mode.add_argument("--clay", action="store_true")
    mode.add_argument("--sandstone", action="store_true")
    mode.add_argument("--masonry", type=int, choices=(0, 270, 278))
    mode.add_argument("--infested", choices=("creative","hand","pick","alarm","remote","ten","eleven","quiet","stone","cobble","brick","mossy","plank"))
    mode.add_argument("--outfit-shift", action="store_true")
    mode.add_argument("--chat-actions", action="store_true")
    mode.add_argument("--flight-state", choices=("creative", "survival", "fall", "fall-early"))
    mode.add_argument("--sneaking", action="store_true")
    mode.add_argument("--self-respawn", choices=("creative", "survival", "early"))
    mode.add_argument("--ladder-mount", action="store_true")
    mode.add_argument("--vines", action="store_true")
    mode.add_argument("--pumpkins", action="store_true")
    mode.add_argument("--vine-world", type=Path)
    mode.add_argument("--vine-growth",type=Path)
    mode.add_argument("--vine-panel",type=Path)
    args.add_argument("--export-slide",type=Path)
    args.add_argument("--export-vines", type=Path)
    mode.add_argument("--soil-spread", action="store_true")
    mode.add_argument("--mushroom-spread", action="store_true")
    mode.add_argument("--food-effects",choices=("eyes","apples","full","flesh","chicken","pork","hunger"))
    mode.add_argument("--bakery", choices=("cake", "shift", "table", "cookie"))
    mode.add_argument("--repairs", choices=("tools", "armor", "bench"))
    mode.add_argument("--fishing", choices=("cast","water","catch","player","pig"))
    mode.add_argument("--dyes", choices=("wool", "mix"))
    mode.add_argument("--leaves", choices=("decay", "harvest"))
    from reference_swings import SWING_MODES
    mode.add_argument("--meadow", choices=("grow", "flowers", "brush", "pickup", *SWING_MODES))
    mode.add_argument("--mushroom-room", action="store_true")
    mode.add_argument("--garden", action="store_true")
    mode.add_argument("--stems", action="store_true")
    mode.add_argument("--stem-fire", action="store_true")
    mode.add_argument("--stem-harvest", choices=("hand", "axe"))
    mode.add_argument("--brewing", action="store_true")
    mode.add_argument("--graze", choices=("ground","tall","interrupt"))
    mode.add_argument("--fleece", choices=("survival","creative"))
    mode.add_argument("--breed-sheep", nargs=2, type=int, metavar=("COLOR", "COLOR"))
    mode.add_argument("--breed-herd", type=int, choices=(90, 92, 93, 96))
    mode.add_argument("--breed-import", type=Path)
    mode.add_argument("--young-follow", type=Path)
    args.add_argument("--mixed-cat-owners", action="store_true")
    mode.add_argument("--breed-cats", choices=("standing", "one-sitting", "first-sitting", "both-sitting"))
    mode.add_argument("--ocelot-lure", choices=("nearer", "farther"))
    args.add_argument("--lure-gap", type=float)
    args.add_argument("--lure-step", type=float)
    args.add_argument("--lure-steps", type=int, default=1)
    args.add_argument("--lure-turn", type=float)
    args.add_argument("--lure-pitch", action="store_true", help="apply --lure-turn vertically")
    args.add_argument("--lure-pen", action="store_true")
    args.add_argument("--lure-return", type=float, metavar="SECONDS")
    mode.add_argument("--tame-ocelot", choices=("survival", "creative"))
    mode.add_argument("--tame-wolf", choices=("survival", "creative"))
    mode.add_argument("--wolf-import", type=Path)
    mode.add_argument("--wolf-family-import", type=Path)
    mode.add_argument("--cat-family-import", type=Path)
    mode.add_argument("--breed-wolves", choices=("same-owner", "different-owners", "one-sitting", "both-sitting"))
    args.add_argument("--export-pets", type=Path)
    args.add_argument("--pet-follow", choices=("blocked", "open", "seated", "obstructed", "wall"))
    args.add_argument("--follow-distance", type=float, default=14.)
    args.add_argument("--wolf-defense", choices=("guard", "seated", "assist", "seated-assist", "zombie", "seated-zombie", "seated-spider", "seated-skeleton", "pig", "seated-pig", "arrow", "seated-arrow", "arrow-assist", "seated-arrow-assist", "arrow-pig", "seated-arrow-pig"))
    args.add_argument("--wolf-healing", action="store_true")
    args.add_argument("--wolf-angry", action="store_true")
    args.add_argument("--wolf-food", type=int, choices=(297,319,320,349,350,363,364,365,366,367))
    args.add_argument("--wolf-samples", type=int, default=0)
    args.add_argument("--wolf-feeder", choices=("owner", "watcher"), default="owner")
    args.add_argument("--follow-lead", action="store_true", help="lead a calf away from the adult in an imported pen")
    mode.add_argument("--shear-mooshroom", choices=("survival", "creative", "young", "young-dairy", "cooldown", "resume"))
    args.add_argument("--shearing-world", type=Path)
    args.add_argument("--export-shearing", type=Path)
    args.add_argument("--breed-creative", action="store_true")
    args.add_argument("--breed-feed-only", action="store_true")
    args.add_argument("--breed-interrupt", choices=("hurt", "expire"))
    args.add_argument("--export-breeding", type=Path)
    args.add_argument("--maturation-grazing", action="store_true")
    mode.add_argument("--maturation-world", type=Path)
    mode.add_argument("--fleece-import", type=Path, metavar="WORLD",
                      help="open a Kousaka shorn adult and dyed lamb on a disposable copy")
    mode.add_argument("--milk-cow", type=int, choices=(92,96))
    mode.add_argument("--potion-course", choices=("milk", "poison", "regen", "poison-strong", "regen-strong", "weakness", "strength", "cancel", "lava"))
    mode.add_argument("--repeat-doses",action="store_true")
    mode.add_argument("--drink", type=int)
    mode.add_argument("--splash", type=int)
    args.add_argument("--splash-pitch", type=float, default=65.)
    args.add_argument("--potion-distance", type=float, default=2.)
    mode.add_argument("--splash-resume", type=Path)
    mode.add_argument("--splash-hunt", action="store_true")
    mode.add_argument("--splash-mob", nargs=2, type=int, metavar=("MOB","DAMAGE"))
    mode.add_argument("--splash-flight", type=int, help="save a throw before impact")
    args.add_argument("--potion-creative", action="store_true", help="drink or throw in Creative")
    args.add_argument("--export-potion", type=Path, help="save the stopped potion trial in a new directory")
    args.add_argument("--enchant-rounds", type=int, default=1)
    args.add_argument("--enchant-level", type=int, default=60)
    args.add_argument("--enchant-creative", action="store_true")
    args.add_argument("--enchant-progress", type=float, default=0.)
    args.add_argument("--bolt-listener", type=int, default=3)
    args.add_argument("--bolt-nether", action="store_true")
    args.add_argument("--strike-offset", type=float, default=.2)
    args.add_argument("--storm-difficulty", type=int, choices=range(4), default=1)
    args.add_argument("--storm-canopy", action="store_true")
    args.add_argument("--storm-iron", action="store_true")
    args.add_argument("--storm-resistance", action="store_true")
    args.add_argument("--weather-site", type=int, default=1032)
    args.add_argument("--golem-range", type=int, choices=range(3,13), default=6)
    args.add_argument("--golem-open", action="store_true")
    args.add_argument("--golem-defender", choices=("snow","iron","iron-damage","iron-provoked","iron-built"), default="snow")
    args.add_argument("--golem-survival-observer", action="store_true")
    args.add_argument("--golem-seconds", type=int, choices=range(1,61))
    args.add_argument("--golem-target", type=int, choices=(50,51,52,54,55,56,57,58,59,60,61,62,92), default=54)
    args.add_argument("--wet-species", type=int, choices=(58, 61, 92, 97), default=61)
    args.add_argument("--weather-roof", type=int, default=0)
    mode.add_argument("--weather", choices=("rain", "cycle", "toggle", "sleep", "storm", "samples", "nether", "nether-rain", "thunder-on", "thunder-off", "exposure", "slab", "dry-control", "fields", "sunburn", "lightning", "lightning-life", "lightning-injury", "storm-rescue", "storm-fire", "winter-wet", "winter-clear", "winter-load", "winter-tools", "winter-thaw", "cow-fire", "snow-resume", "snow-flight", "xp-rewards", "xp-resume", "xp-flight", "xp-survival", "xp-creative", "egg-flight", "egg-brood", "egg-creative", "egg-survival", "egg-player", "snow-player", "snow-creative", "snow-survival", "golem-blazes", "pigman-punch","pigman-rally","pigman-import","pigman-idle","pigman-lethal","pigman-snowball","siege-melee", "siege-fist", "siege-hp4", "siege-hp5", "siege-both", "siege-both-far", "siege-open", "siege-wood", "siege-iron", "siege-wood-player", "siege-iron-player", "siege-shut-player", "siege-rooms", "siege-rooms-open", "siege-rooms-iron", "siege-rooms-power", "golem-duel", "golem-climate", "golem-trail", "wet-rain", "wet-water", "ordinary-fuse", "charged-fuse"))
    args.add_argument("--weather-world", type=Path)
    args.add_argument("--export-weather", type=Path)
    mode.add_argument("--record-hunt",type=Path,help="draw a skeleton arrow through a creeper enclosure on a private world copy")
    args.add_argument("--record-player-kill",action="store_true")
    mode.add_argument("--notes", choices=("recipe", "tune", "instruments", "power", "reopen",
                                         "break", "distance", "held", "mine"),
                      help="measure note block actions on flat ground with --at 16 4 9")
    mode.add_argument("--jukebox",choices=("recipe","all","keep","break","survival","reopen","late","distance"))
    args.add_argument("--record-distance",type=float,default=63.)
    args.add_argument("--record-world",type=Path)
    args.add_argument("--export-records",type=Path)
    mode.add_argument("--rare-bow-import",type=Path,metavar="WORLD",help="recover an exported skeleton bow on the original server")
    mode.add_argument("--melee-weapon",nargs=3,type=int,metavar=("ITEM","EFFECT","LEVEL"))
    args.add_argument("--melee-rounds",type=int,default=1)
    args.add_argument("--melee-save-power-bow",action="store_true",help="drop a recovered enchanted skeleton bow and finish the survey for export")
    args.add_argument("--melee-loot-survey",action="store_true",help="collect uncommon skeleton, zombie or pigman drops and record their inventory NBT")
    args.add_argument("--melee-creative",action="store_true",help="leave the mob hunter in Creative")
    args.add_argument("--melee-movement",choices=("ground","sprint","stop","ascending","falling","sprint-fall","retry","stronger","timing","blind-fall","water-fall","ladder-fall","flight-fall"))
    args.add_argument("--melee-mob",type=int)
    args.add_argument("--melee-once",action="store_true")
    args.add_argument("--export-melee",type=Path)
    mode.add_argument("--dispenser",choices=("faces","recipe","empty","pulse","hold","fire","neighbor","upper","reopen","save","impact","target","cow","protected-cow","timer","reopen-timer"))
    args.add_argument("--dispenser-origin", type=int, nargs=2, default=(1032,1032),metavar=("X","Z"))
    args.add_argument("--dispenser-world",type=Path)
    args.add_argument("--export-dispenser",type=Path)
    args.add_argument("--dispenser-fireproof",action="store_true")
    args.add_argument("--dispenser-item",type=int,default=1)
    args.add_argument("--dispenser-data",type=int,default=0)
    mode.add_argument("--rails", choices=("recipes","junctions","slopes","power","detector","connections","rigid","incremental","power-break","press","bridge","shelf","supports","water","handoff","reopen","cart","ride","push","grade","brake","boost","chest-cart","furnace-cart","reopen-station","boost-turn","boost-hill","boost-down","boost-bend","curve-down","cart-shaft","engine","engine-reverse","engine-creative","charcoal","engine-stack","engine-dismantle","engine-resume","engine-burnout","engine-overflow","engine-relight","freight-moving","freight-break","freight-load","freight-resume","freight-access","freight-cursor","bump-engine","bump-rider","bump-wagons","bump-storage","bump-headon","bump-parallel","bump-engine-storage","bump-resume","shove","shove-side","shove-corner","washed","meet","meet-bend","turnout","turnout-trace","turnout-up","turnout-down","livestock-boats","livestock-cargo","livestock-seats","livestock-return","loose-flat","loose-rail","loose-moving","loose-boat","loose-drop","free","stacked","deck","offset","offset-empty","cart-first","boat-first","hazards"))
    mode.add_argument("--ladder-world", type=Path)
    mode.add_argument("--shape-world", type=Path)
    mode.add_argument("--item-hazards", type=Path)
    mode.add_argument("--item-slide", type=Path)
    mode.add_argument("--item-lava", type=Path)
    mode.add_argument("--vehicle-exit",type=Path)
    mode.add_argument("--vehicle-portal",type=Path)
    mode.add_argument("--vehicle-web",type=Path)
    mode.add_argument("--rail-web",type=Path)
    mode.add_argument("--orb-course", type=Path)
    mode.add_argument("--orb-web", type=Path)
    args.add_argument("--export-orbs", type=Path)
    mode.add_argument("--overlap-stacks", type=Path)
    mode.add_argument("--boats", choices=("recipe","bank","survival","ride","crash","break","resume","float","clearance","side","wall","snow","miss","speed","impact-speeds","components","glance","impact-exit","contact","nudge","diagonal","turn","immersion","pads","launch","pond-launch","pad-ride","currents","item-flow","shove","shove-edge","waterfalls","shove-corner","hazards"))
    args.add_argument("--boat-input", type=float, default=.02, help="eastward mounted displacement per input in the boat speed trial")
    args.add_argument("--turn-ticks", type=int, default=32, metavar="TICKS",
                      help="southward steering inputs after 40 eastward strokes, negative for north")
    args.add_argument("--boat-world",type=Path)
    args.add_argument("--export-boats",type=Path)
    args.add_argument("--rail-world",type=Path)
    args.add_argument("--export-rails",type=Path)
    mode.add_argument("--piston",choices=("facing","push","sticky","plate","pull-plate","mounted","pull-mounted","limit12","limit13","obsidian","chest","wire","freight","pull-freight","vehicles","recipes","pulse","quasi","save","save-retract","break-head","break-base","break-survival","load","reopen","person","person-load","person-top","person-lift","person-retract","person-wall","item","pig"))
    args.add_argument("--piston-offset", type=float,default=0.5)
    args.add_argument("--piston-world",type=Path)
    args.add_argument("--piston-load",type=int,default=35)
    args.add_argument("--piston-load-meta",type=int,default=0)
    args.add_argument("--export-piston",type=Path)
    mode.add_argument("--primed", choices=("flint","power","chain","save","reopen","recipes","water","flame"))
    args.add_argument("--primed-world",type=Path)
    args.add_argument("--export-primed",type=Path)
    mode.add_argument("--redstone", choices=("torch","wall","burnout","repeater","pulse","stairs","import","recipes"))
    args.add_argument("--redstone-import",type=Path)
    args.add_argument("--armor-trial",choices=("melee","arrow","fall","lava","blast","dive","seabed","outfit","recipes"))
    args.add_argument("--dive-tool",type=int,default=278)
    args.add_argument("--dive-floating",action="store_true")
    args.add_argument("--armor-height",type=int,default=14)
    args.add_argument("--armor-health",type=int,default=20)
    args.add_argument("--armor-wear",type=int,default=0)
    args.add_argument("--armor-piece",type=int,nargs=3,action="append",default=[],metavar=("ITEM","EFFECT","LEVEL"))
    mode.add_argument("--enchanted-bow", nargs=2, type=int, metavar=("EFFECT","LEVEL"))
    args.add_argument("--bow-trial", choices=("player","flight","empty","chicken","wall"),default="player")
    args.add_argument("--bow-draw",type=float,default=.40)
    args.add_argument("--bow-shots",type=int,default=1)
    args.add_argument("--enchanted-arrow-world",type=Path)
    args.add_argument("--export-bow",type=Path)
    mode.add_argument("--enchanted-tool", nargs=4, type=int, metavar=("TOOL","EFFECT","LEVEL","BLOCK"))
    args.add_argument("--tool-interrupt", choices=("cancel-start","cancel-finish","switch-finish","walk-finish","predict"))
    args.add_argument("--tool-rounds", type=int, default=1)
    args.add_argument("--enchant-import", type=Path)
    args.add_argument("--enchant-mining", action="store_true")
    args.add_argument("--enchant-shift", action="store_true")
    args.add_argument("--enchant-slot-check", action="store_true")
    args.add_argument("--enchant-recipes", action="store_true")
    args.add_argument("--enchant-close", action="store_true")
    args.add_argument("--export-enchant", type=Path)
    args.add_argument("--enchant-samples", type=int, default=1)
    args.add_argument("--enchant-blocked", action="store_true")
    mode.add_argument("--enchant", nargs=3, type=int, metavar=("ITEM","SHELVES","CHOICE"))
    mode.add_argument("--brew-shift", action="store_true")
    mode.add_argument("--brew-bottles", action="store_true")
    mode.add_argument("--brew-import", type=Path, help="resume a Kousaka brewing stand on the original server")
    mode.add_argument("--brew-matrix", type=int, nargs=4, metavar=("INGREDIENT", "FIRST", "SECOND", "THIRD"))
    args.add_argument("--export-brew",type=Path,help="save the stopped original brewing fixture in a new directory")
    mode.add_argument("--fluids", action="store_true")
    mode.add_argument("--lilies", action="store_true")
    mode.add_argument("--orchard", action="store_true")
    mode.add_argument("--spruce", action="store_true")
    mode.add_argument("--broadleaf", type=int, choices=(0, 2, 3))
    mode.add_argument("--fire-spread", choices=("dry", "rain", "controls", "materials", "tnt", "height", "music", "ages", "charge"))
    mode.add_argument("--lava-ignition", choices=("edge", "height", "cap", "furniture", "storage"))
    mode.add_argument("--furnace-burn", type=Path)
    mode.add_argument("--furnace-stacks", type=Path)
    mode.add_argument("--furnace-shift", action="store_true")
    mode.add_argument("--smelting", action="store_true")
    mode.add_argument("--furnace-fuels", action="store_true")
    mode.add_argument("--fire", action="store_true")
    mode.add_argument("--heat", action="store_true")
    mode.add_argument("--water", action="store_true")
    mode.add_argument("--respawn", action="store_true")
    mode.add_argument("--scatter",action="store_true")
    mode.add_argument("--terrain", action="store_true")
    mode.add_argument("--local-admin", choices=("open", "listed", "spawn"), nargs="?", const="open",
                      help="exercise local moderation with an initially open or white-listed reference server")
    mode.add_argument("--winter-shore", type=Path, help="visit a Kousaka winter shoreline on a private copy")
    mode.add_argument("--cat-grounds", type=Path)
    mode.add_argument("--lava-drain", type=Path)
    mode.add_argument("--pond-world", type=Path)
    mode.add_argument("--spring-world", type=Path)
    mode.add_argument("--spring-survey", type=int, nargs=3, metavar=("SEED","X","Z"))
    mode.add_argument("--swamp-survey", type=int, nargs=2, metavar=("X","Z"))
    mode.add_argument("--coast", type=int, nargs=3, metavar=("SEED","X","Z"))
    mode.add_argument("--fort-survey",action="store_true")
    mode.add_argument("--shaft-survey", type=int, nargs=3, metavar=("SEED","X","Z"))
    mode.add_argument("--village-roads", action="store_true")
    mode.add_argument("--ridges", type=int, nargs=3, metavar=("SEED","X","Z"))
    mode.add_argument("--island", type=int, nargs=3, metavar=("SEED","X","Z"))
    mode.add_argument("--island-habitat", choices=[
        f"{biome}-{zone}" for biome in ("1", "14", "15", "mix")
        for zone in ("cave", "night", "tank")
    ])
    mode.add_argument("--pasture", choices=(
        "1-grass-day", "1-grass-night", "1-dirt-night", "1-mix-day", "1-roof8-night",
        "1-roof9-night", "1-cover-night", "1-cover-day", "12-cover-day", "1-tall-night",
        "12-snow-night", "1-flowers-day", "4-grass-night", "12-patch-day", "12-patch-night",
    ))
    mode.add_argument("--island-pasture", choices=("14", "15", "14-mycelium", "14-night", "1"))
    args.add_argument("--no-herds", action="store_true", help="disable animals during the --island survey")
    mode.add_argument("--squid-tank", metavar="LOW-HIGH", help="water heights in one section, optionally suffixed -open, -flow, or -disabled")
    args.add_argument("--squid-periods", type=int, choices=range(1,5), default=1)
    args.add_argument("--squid-census", action="store_true", help="observe squid at --forest X Z")
    mode.add_argument("--wolf-response", choices=("wild", "owned", "lethal", "pursuit"))
    args.add_argument("--wolf-census", type=int, metavar="SEED")
    args.add_argument("--cat-census", choices=("both", "animals", "monsters"))
    mode.add_argument("--forest", type=int, nargs=2, metavar=("X", "Z"))
    args.add_argument("--guardian-sample",choices=("controls","disabled","threshold","carts"),default="controls")
    args.add_argument("--villager-sample",choices=("doors","capacity","ages"),default="doors")
    mode.add_argument("--village-return", nargs="?", const="rooms", choices=("rooms", "steps", "pairs", "eaves"))
    mode.add_argument("--village-patrol", choices=("oak","iron","edge","single","above","below","east","west","north","south","sill","halves","shade","split"))
    mode.add_argument("--siege-waves",type=int,nargs=2,metavar=("DOORS","RESIDENTS"))
    args.add_argument("--siege-view", choices=("center","roof","east","corner","far","south","loft","rim","outer","beyond"), default="center")
    args.add_argument("--midnights",type=int,default=40)
    mode.add_argument("--golem-roses",choices=("day","night"))
    mode.add_argument("--fence-pens", action="store_true")
    mode.add_argument("--village-defense", choices=("wild","lethal","iron","empty","built","creative","snow"))
    mode.add_argument("--shelter", choices=("night","dusk","rain","desert","rain-mixed","desert-mixed","clear","open","iron","carts","refresh"))
    mode.add_argument("--villager-watch",type=int,metavar="SECONDS")
    mode.add_argument("--guardian-watch",type=int,metavar="SECONDS")
    mode.add_argument("--library",action="store_true")
    mode.add_argument("--village-walk", type=Path)
    mode.add_argument("--village-irrigation", type=Path)
    args.add_argument("--field-seed", type=int, choices=(12, 12613), default=12)
    mode.add_argument("--library-import",type=Path)
    mode.add_argument("--smithy",action="store_true")
    mode.add_argument("--smithy-import",type=Path)
    mode.add_argument("--resident-import",type=Path)
    mode.add_argument("--resident-census", action="store_true")
    args.add_argument("--wheat-age", type=int, metavar="TICKS")
    mode.add_argument("--wild-stalks", type=int, nargs=2, metavar=("X","Z"))
    mode.add_argument("--winter-terrain", type=int, nargs=2, metavar=("X", "Z"),
                      help="survey two explorers' copy of fresh terrain near these coordinates")
    mode.add_argument("--population", action="store_true")
    mode.add_argument("--night-census", action="store_true")
    mode.add_argument("--slime-census",action="store_true")
    mode.add_argument("--slime-pads", type=int, choices=(0, 1), help="compare elevated spawning pads in either arrangement")
    args.add_argument("--difficulty", type=int, choices=range(4), default=1)
    args.add_argument("--attacker", type=int, choices=(52,54), default=54)
    mode.add_argument("--starvation", action="store_true")
    mode.add_argument("--zombie-survival", action="store_true")
    mode.add_argument("--walk-cadence", action="store_true")
    mode.add_argument("--knockback", action="store_true")
    mode.add_argument("--give", action="store_true")
    args.add_argument("--arrow-range", type=int, choices=(5,7), default=7)
    args.add_argument("--ghast-trial",choices=("charge","reflect","return","distant","high","low"))
    args.add_argument("--ghast-fireproof",action="store_true")
    args.add_argument("--blaze-impact",choices=("control","protected","melee","charge","volley","last"))
    args.add_argument("--spider-day",choices=("dusk","provoke"))
    args.add_argument("--venom",action="store_true",help="observe the first spider bite")
    mode.add_argument("--mob-encounter", choices=("skeleton", "creeper", "ghast", "blaze", "spider", "cave-spider", "zombie"))
    mode.add_argument("--sunlight-experience", type=Path, metavar="WORLD")
    args.add_argument("--credit-delay", choices=(0,6), type=int, default=0)
    args.add_argument("--nether-import",type=Path,help="copy a prepared portal or fluid range for a Nether trial")
    args.add_argument("--export-nether", type=Path, help="copy the newly generated Nether trial world to a new local directory")
    mode.add_argument("--nether", choices=("frame-x","frame-z","creative-x","survival-x","flying-x","walking-x","survey","return","return-short","environment","ecology","blaze","wart","overworld-wart","linked-roundtrip","growth","overworld-growth"))
    mode.add_argument("--archery", choices=("shots","recipes"))
    mode.add_argument("--recover-arrow", type=Path, metavar="WORLD")
    mode.add_argument("--mob-experience", action="store_true")
    mode.add_argument("--livestock-loot", action="store_true")
    mode.add_argument("--pumpkin-golems", action="store_true")
    options = args.parse_args()
    if options.wheat_age is not None and (
        not options.resident_census or not 100 <= options.wheat_age <= 11000 or options.wheat_age % 100
    ):
        args.error("--wheat-age requires --resident-census and 100 to 11000 daylight ticks in steps of 100")
    if options.no_herds and not options.island:
        args.error("--no-herds requires --island")
    if options.village_roads:
        options.ridges = [12, 228, 340]
    if options.spring_survey:
        options.ridges = options.spring_survey
    if options.swamp_survey:
        options.forest = options.swamp_survey
    if options.coast:
        options.ridges = options.coast
    if options.shaft_survey:
        options.forest = options.shaft_survey[1:]
    if options.fort_survey:
        options.forest = [-615,673]
    if options.ridges:
        options.forest = options.ridges[1:]
    if options.island:
        options.forest = options.island[1:]
    if options.slime_pads is not None:
        options.slime_census = True
    if options.squid_census and (not options.forest or options.cat_census or options.wolf_census is not None):
        args.error("--squid-census requires --forest without another census")
    if options.wolf_census is not None and (not options.forest or options.cat_census):
        args.error("--wolf-census requires --forest without --cat-census")
    if options.cat_census and not (options.cat_grounds or options.forest):
        args.error("--cat-census requires --forest or --cat-grounds")
    if options.cat_grounds and not options.cat_census:
        options.cat_census = "both"
    if options.lure_gap is not None and (not 4 <= options.lure_gap <= 7.5 or options.lure_pen or options.lure_steps != 1 or options.lure_step is None or not .1 < options.lure_step <= .2):
        args.error("--lure-gap requires 4 to 7.5 blocks with one open-field step over 0.1 and up to 0.2")
    if options.lure_steps != 1 and (options.lure_step is None or not 2 <= options.lure_steps <= 5 or options.lure_step * options.lure_steps > .5):
        args.error("--lure-steps requires 2 to 5 small steps totaling at most half a block")
    if options.lure_pitch and (options.lure_turn is None or options.lure_turn > 90):
        args.error("--lure-pitch requires --lure-turn up to 90 degrees")
    if options.lure_return is not None and (not options.lure_pen or options.lure_turn is None or not 0.5 <= options.lure_return <= 12):
        args.error("--lure-return requires --lure-pen and --lure-turn with a delay from 0.5 to 12 seconds")
    if options.lure_pen and options.lure_step is None and options.lure_turn is None:
        args.error("--lure-pen requires a step or turn trial")
    if options.lure_step is not None and (options.ocelot_lure != "farther" or not 0 <= options.lure_step <= 2):
        args.error("--lure-step requires --ocelot-lure farther and a step from 0 to 2")
    if options.lure_turn is not None and (options.ocelot_lure != "farther" or options.lure_step is not None or not 0 <= options.lure_turn <= 180):
        args.error("--lure-turn requires a separate farther trial with 0 to 180 degrees")
    if options.mixed_cat_owners and not options.breed_cats:
        args.error("--mixed-cat-owners requires --breed-cats")
    if options.export_pets and (options.export_pets.exists() or not (options.breed_cats or options.tame_ocelot or options.tame_wolf or options.wolf_import or options.wolf_family_import or options.cat_family_import or options.breed_wolves)):
        args.error("--export-pets requires a pet trial and a new destination")
    if options.melee_movement == "stronger" and (options.melee_weapon != [276,16,0] or options.melee_mob or options.armor_trial):
        args.error("stronger requires a duel with --melee-weapon 276 16 0")
    if options.pet_follow == "wall" and not 11 <= options.follow_distance <= 16:
        args.error("The wall comparison requires a walking distance of 11 to 16 blocks")
    if options.pet_follow and ("creative" not in (options.tame_wolf, options.tame_ocelot) or options.wolf_samples or options.wolf_healing or not 6 <= options.follow_distance <= 30):
        args.error("--pet-follow requires creative wolf or ocelot taming with a distance from 6 to 30")
    if options.wolf_defense and (options.tame_wolf != "survival" or options.wolf_healing or options.wolf_angry or options.wolf_food):
        args.error("--wolf-defense requires a separate Survival taming trial")
    if options.wolf_healing and not options.tame_wolf:
        args.error("--wolf-healing requires --tame-wolf")
    if options.wolf_angry and (options.tame_wolf != "survival" or options.wolf_healing):
        args.error("--wolf-angry requires --tame-wolf survival and excludes healing")
    if options.wolf_food and (options.tame_wolf != "survival" or options.wolf_healing or options.wolf_angry):
        args.error("--wolf-food requires a separate Survival taming trial")
    if options.wolf_samples and (options.tame_wolf != "creative" or not 1 <= options.wolf_samples <= 256):
        args.error("--wolf-samples requires Creative taming and a count from 1 to 256")
    if options.wolf_feeder != "owner" and not options.wolf_food:
        args.error("--wolf-feeder requires --wolf-food")
    if options.follow_lead and not options.young_follow:
        args.error("--follow-lead requires --young-follow and its exported penned fixture")
    if options.export_shearing and (options.export_shearing.exists() or not options.shear_mooshroom):
        args.error("--export-shearing requires a shearing trial and a new destination")
    if options.shear_mooshroom in ("young", "young-dairy", "cooldown", "resume") and not options.shearing_world:
        args.error("young/cooldown/resume shearing requires an exported --shearing-world family")
    if options.shearing_world and not options.shear_mooshroom:
        args.error("--shearing-world requires a shearing trial")
    if options.breed_sheep and not all(0 <= c < 16 for c in options.breed_sheep):
        args.error("sheep colors must be between 0 and 15")
    if options.export_breeding and (options.export_breeding.exists() or
                                   not (options.breed_sheep or options.breed_herd or options.breed_import)):
        args.error("--export-breeding requires a breeding trial and a new destination")
    if options.boats in ("speed", "impact-speeds","components","glance","impact-exit", "contact", "nudge", "diagonal", "turn", "immersion", "pads", "launch", "pond-launch", "pad-ride", "currents","item-flow","shove","shove-edge","waterfalls","shove-corner","hazards") and not options.boat_world:
        args.error("the measured boat course requires its exported --boat-world fixture")
    if options.boats == "turn" and not 1 <= abs(options.turn_ticks) <= 32:
        args.error("--turn-ticks must be between 1 and 32 in either direction")
    if options.boats in ("speed", "turn") and not 0 < options.boat_input <= 1:
        args.error("--boat-input must be a positive displacement of at most one block")
    if not 0 <= options.pig_samples <= 1000:
        args.error("--pig-samples must be between 0 and 1000")
    if options.export_enchant and (not options.enchant or options.export_enchant.exists()):
        args.error("--export-enchant requires an enchanting trial and a new destination")
    if not 1<=options.enchant_rounds<=9 or not 1<=options.enchant_samples<=256 or not 0<=options.enchant_level<=1000:
        args.error("enchant trials allow 1–9 rounds, 1–256 samples and level 0–1000")
    if options.export_potion and (options.export_potion.exists() or (options.drink is None and options.splash is None and options.splash_flight is None and options.splash_mob is None)):
        args.error("--export-potion requires a potion trial and a new destination")
    if options.export_brew and (not (options.brewing or options.brew_matrix) or options.export_brew.exists()):
        args.error("--export-brew requires a brewing trial and a new destination")
    if options.export_nether and (not options.nether or options.export_nether.exists()):
        args.error("--export-nether requires a Nether trial and a new destination")
    if options.export_primed and (not options.primed or options.export_primed.exists()):
        args.error("--export-primed requires a TNT trial and a new destination")
    if options.dispenser in ("cow","protected-cow") and options.dispenser_item not in (262,385):
        args.error("cow target trials require --dispenser-item 262 or 385")
    if options.dispenser_fireproof and options.dispenser!="target":
        args.error("--dispenser-fireproof requires --dispenser target")
    if options.rails in ("washed","meet","meet-bend","turnout","turnout-trace","turnout-up","turnout-down","livestock-boats","livestock-cargo","livestock-seats","livestock-return","loose-flat","loose-rail","loose-moving","loose-boat","loose-drop","free","stacked","deck","offset","offset-empty","cart-first","boat-first","hazards") and not options.rail_world:
        args.error(f"--rails {options.rails} requires --rail-world")
    if options.export_orbs and (not options.orb_course or options.export_orbs.exists()):
        args.error("provide --orb-course and a new export directory")
    if options.export_slide and (not options.item_slide or options.export_slide.exists()):
        args.error("--export-slide requires --item-slide and a new destination")
    if options.export_signs and (not options.signs or options.export_signs.exists()):
        args.error("--export-signs requires --signs and a new destination")
    if options.signs in ("remove","check") and not options.sign_world:
        args.error("Sign replay requires --sign-world")
    if options.export_vines and (not options.vine_world or options.export_vines.exists()):
        args.error("--export-vines requires --vine-world and a new destination")
    if options.export_dispenser and (not options.dispenser or options.export_dispenser.exists()):
        args.error("--export-dispenser requires a dispenser trial and a new destination")
    if options.spider_day and not options.venom:
        args.error("--spider-day requires --venom")
    if options.ghast_fireproof and options.ghast_trial not in ("high","low"):
        args.error("--ghast-fireproof requires a high or low impact trial")
    if options.ghast_trial and (options.mob_encounter!="ghast" or options.difficulty==0):
        args.error("--ghast-trial requires --mob-encounter ghast and nonzero difficulty")
    if options.blaze_impact and (options.mob_encounter!="blaze" or options.difficulty==0):
        args.error("--blaze-impact requires --mob-encounter blaze and nonzero difficulty")
    if options.venom and (options.mob_encounter not in ("spider","cave-spider") or options.difficulty==0):
        args.error("--venom requires --mob-encounter spider or cave-spider and non-Peaceful difficulty")
    jar = options.jar.resolve()
    if hashlib.sha1(jar.read_bytes()).hexdigest() != "d8321edc9470e56b8ad5c67bbd16beba25843336":
        raise ValueError("This reference test expects the original 1.2.5 server")
    with tempfile.TemporaryDirectory(prefix="kousaka-reference-") as root:
        world = Path(root)
        if options.furnace_stacks or options.furnace_burn:
            shutil.copytree(options.furnace_stacks or options.furnace_burn, world / "world")
            stage_visitors(world / "world", (9,4,10), offsets=(.5,1.5), equipment=[(1,263,0,0)] if options.furnace_stacks else [])
        if options.wolf_import or options.wolf_family_import or options.cat_family_import:
            shutil.copytree(options.wolf_import or options.wolf_family_import or options.cat_family_import, world / "world")
            stage_visitors(world / "world", (13,4,8), offsets=(-.5,1.5), names=("Keeper","Watcher"))
        if options.young_follow:
            shutil.copytree(options.young_follow, world / "world")
            stage_visitors(world / "world", (11,4,6), offsets=(.5,1.5))
        if options.shearing_world:
            shutil.copytree(options.shearing_world, world / "world")
            if options.shear_mooshroom == "resume":
                stage_visitors(world / "world", (12,4,6), offsets=(.5,1.5))
        if options.falling_contact:
            shutil.copytree(options.falling_contact,world/"world")
            stage_visitors(world/"world",(4,7,5),offsets=(.5,2.5,4.5),names=("QA","Watcher","Chief"))
        if options.falling_import:
            shutil.copytree(options.falling_import,world/"world")
            stage_visitors(world/"world", options.cage, offsets=(-1.5,2.5))
        if options.carried_block:
            from reference_carried import stage
            stage(world/"world",stage_visitors,options.carried_block)
        if options.map_import:
            shutil.copytree(options.map_import,world/"world")
            if options.map_away:
                from reference_maps import away
                away(world/"world", options.map_away)
            kit=[(0,358,0,0)]
            stage_visitors(world/"world",(8,4,8),offsets=(.5,4.5),equipment=kit,target_equipment=kit)
        if options.map_craft:
            import reference_maps
            reference_maps.pads(world / "world")
            gear = [(i, 345 if i in (13,22) else 339, 0, 0) for i in range(9,27)]
            center = (-26,4,-2) if options.map_negative else (1032,4,1032)
            stage_visitors(world / "world", center, offsets=(.5,2.5), equipment=gear)
        if options.painting_import:
            shutil.copytree(options.painting_import, world / "world")
            stage_visitors(world / "world",(17,4,10),offsets=(.5,1.5))
        if options.breed_import:
            shutil.copytree(options.breed_import, world / "world")
            stage_visitors(world / "world", (16, 4, 6), offsets=(.5, 1.5))
        if options.maturation_world:
            shutil.copytree(options.maturation_world, world / "world")
            stage_visitors(world / "world", (10,4,8), offsets=(.5,1.5))
        if options.fleece_import:
            shutil.copytree(options.fleece_import, world / "world")
            stage_visitors(world / "world", (10,4,8), offsets=(.5,1.5))
        if options.terrain_import or options.spawn_light or options.dungeon or options.ravine or options.stronghold or options.eyes or options.end or options.experience or options.sunlight_experience or options.recover_arrow:
            shutil.copytree(options.terrain_import or options.spawn_light or options.dungeon or options.ravine or options.stronghold or options.eyes or options.end or options.experience or options.sunlight_experience or options.recover_arrow, world / "world")
        if options.lava_drain:
            shutil.copytree(options.lava_drain, world / "world")
            stage_visitors(world / "world", (6,5,8), offsets=(.5,2.5))
        if options.pond_world:
            shutil.copytree(options.pond_world, world / "world")
            assert options.pond_world.name in ("lava", "water")
            lava = options.pond_world.name == "lava"
            x, y, z = (-141,98,184) if lava else (-221,31,120)
            stage_visitors(world/"world", (x,y,z), offsets=(.5,), names=("QA",), equipment=[(0,325,0,0)])
            stage_visitors(world/"world", (x,y,z-2), offsets=(.5,), names=("Watcher",))
        if options.spring_world:
            shutil.copytree(options.spring_world, world / "world")
            assert options.spring_world.name in ("lava", "water")
            lava = options.spring_world.name == "lava"
            stage_visitors(world/"world", (-8,14,102) if lava else (249,17,62),
                           offsets=(.5,2.5), equipment=[(0,325,0,0)])
        if options.winter_shore:
            shutil.copytree(options.winter_shore, world / "world")
            stage_visitors(world / "world", (-233,63,72), offsets=(.5,-.5))
        if options.island_habitat:
            import reference_grotto
            reference_grotto.stage(world / "world", options.island_habitat)
            feet = 64 if options.island_habitat.endswith("-tank") else 4
            stage_visitors(world / "world", (1128,feet,1128), offsets=(.5,1.5))
        if options.island_pasture or options.pasture:
            if options.pasture:
                import reference_pasture as pasture
            else:
                import reference_islands as pasture
            pasture.stage(world / "world", options.pasture or options.island_pasture)
            stage_visitors(world / "world", (1128,4,1128), offsets=(.5,1.5))
        if options.squid_tank or options.squid_census:
            import reference_squid
        if options.squid_tank:
            reference_squid.stage(world/"world", options.squid_tank)
            stage_visitors(world/"world",(1128,64,1128),offsets=(.5,1.5))
        if options.wolf_response:
            import reference_wolves
            reference_wolves.stage(world / "world", options.wolf_response)
            stage_visitors(world / "world", (1051,4,1051), offsets=(-1.5,-2.5))
        if options.cat_grounds:
            shutil.copytree(options.cat_grounds, world / "world")
            stage_visitors(world / "world", (8,65,8), offsets=(.5,1.5))
        if options.village_return:
            import reference_return
            reference_return.stage(world / "world", options.village_return)
            stage_visitors(world / "world", (1152,4,1152), offsets=(.5,-1.5))
        elif options.village_patrol:
            import reference_patrol
            reference_patrol.stage(world / "world", options.village_patrol)
            stage_visitors(world / "world", (1152,4,1152), offsets=(.5,-1.5))
        elif options.siege_waves:
            import reference_waves
            pos = reference_waves.stage(world / "world", options.siege_waves, options.siege_view)
            stage_visitors(world / "world", pos, offsets=(.5,-1.5))
        elif options.golem_roses:
            import reference_roses
            reference_roses.stage(world / "world", options.golem_roses)
            stage_visitors(world / "world", (1159,4,1158), offsets=(.5,-1.5))
        elif options.fence_pens:
            import reference_pens
            reference_pens.stage(world / "world")
            stage_visitors(world / "world", (1159,4,1158), offsets=(.5,-1.5))
        elif options.village_defense:
            import reference_village_defense
            reference_village_defense.stage(world / "world", options.village_defense)
            stage_visitors(world / "world", (1159,4,1158), offsets=(.5,-1.5))
        elif options.shelter:
            import reference_shelter
            reference_shelter.stage(world / "world", options.shelter)
            stage_visitors(world / "world", (1167,4,1166), offsets=(.5,.6))
        elif options.villager_watch:
            import reference_families
            reference_families.stage(world / "world", options.villager_sample)
            stage_visitors(world / "world", (1152,4,1152), offsets=(.5,-.5))
        elif options.guardian_watch:
            import reference_guardians
            reference_guardians.stage(world / "world", options.guardian_sample)
            stage_visitors(world / "world", (1152,4,1152), offsets=(.5,-.5))
        elif options.village_irrigation:
            import reference_irrigation
            reference_irrigation.stage(world / "world", options.village_irrigation,
                                       options.field_seed, stage_visitors)
        elif options.village_walk:
            root = world / "world"
            shutil.copytree(options.village_walk, root)
            stage_visitors(root, (109,93,161), names=("QA",), offsets=(.5,), survival=True)
            stage_visitors(root, (109,93,164), names=("Watcher",), offsets=(.5,),
                           target_equipment=[(0,295,0,0)], survival=True)
            stage_visitors(root, (112,93,178), names=("Visitor",), offsets=(.5,), survival=True)
        elif options.library_import:
            shutil.copytree(options.library_import,world/"world")
            stage_visitors(world / "world", (110,93,159), offsets=(.5,1.5))
        elif options.library:
            stage_visitors(world / "world", (80,5,45), offsets=(.5,1.5))
        elif options.smithy_import:
            shutil.copytree(options.smithy_import,world/"world")
            stage_visitors(world / "world", (65,66,46), offsets=(.5,-.5))
        elif options.smithy:
            stage_visitors(world / "world", (68,5,43), offsets=(.5,1.5))
        elif options.resident_import:
            shutil.copytree(options.resident_import,world/"world")
            stage_visitors(world / "world", (66,72,32), offsets=(.5,2.5))
        elif options.resident_census:
            stage_visitors(world / "world", (-280, 5, 286), offsets=(.5,1.5))
        if options.winter_terrain or options.wild_stalks or options.forest:
            x,z = options.winter_terrain or options.wild_stalks or options.forest
            stage_visitors(world / "world", (x,100,z), offsets=(.5,1.5))
        if options.weather:
            import reference_weather
            if options.weather_world:
                shutil.copytree(options.weather_world, world / "world")
            else:
                reference_weather.stage_level(world / "world", options.weather)
            if options.weather in ("winter-wet", "winter-clear", "winter-load"):
                if not options.weather_world:
                    args.error("the winter survey requires --weather-world with the staged ponds")
                if options.weather != "winter-load":
                    reference_weather.stage_level(world / "world", options.weather)
                stage_visitors(world / "world", (10,4,6), offsets=(.5,3.5))
            elif options.weather == "winter-thaw":
                if not options.weather_world:
                    args.error("the thaw survey requires --weather-world with a staged ice shelf")
                stage_visitors(world / "world",(16,4,14),offsets=(.5,1.5))
            elif options.weather == "winter-tools":
                stage_visitors(world / "world", (34,4,8), offsets=(.5,2.5),equipment=[(1,277,0,0),(2,278,0,0),(3,278,33,1),(4,277,33,1)])
            elif options.weather in ("exposure", "slab", "dry-control"):
                stage_visitors(world / "world", (options.weather_site,4,8), offsets=(.5,2.5), equipment=[(0,267,20,2)])
            elif options.weather == "golem-blazes":
                import reference_snowman
                reference_snowman.stage_blazes(world / "world")
                stage_visitors(world / "world",(1031,4,1034),offsets=(-3.5,5.5))
            elif options.weather.startswith("pigman-"):
                import reference_pigmen
                reference_pigmen.stage(world / "world", options.weather)
                stage_visitors(world / "world", (1031,4,1031), offsets=(-1.5, -2.5))
            elif options.weather in ("siege-melee", "siege-fist"):
                import reference_lethal
                reference_lethal.stage(world / "world", options.melee_mob)
                stage_visitors(world / "world", (1031,4,1034), offsets=(.5,.5))
            elif options.weather.startswith("siege-"):
                import reference_siege
                reference_siege.stage(world / "world", options.weather[6:])
                stage_visitors(world / "world", (1031,4,1034), offsets=(.5,.5))
            elif options.weather == "golem-duel":
                import reference_snowman
                if options.golem_defender == "iron-damage":
                    import reference_iron
                    reference_iron.stage(world / "world")
                else:
                    reference_snowman.stage_duel(world / "world", options.golem_target, options.golem_range, options.golem_open, options.golem_defender)
                stage_visitors(world / "world", (1031,4,1037-options.golem_range), offsets=(2.5, -1.5))
            elif options.weather == "golem-trail":
                import reference_snowman
                reference_snowman.stage_offsets(world / "world")
                stage_visitors(world / "world", (1032,6,1032))
            elif options.weather == "golem-climate":
                import reference_snowman
                reference_snowman.stage(world / "world")
                stage_visitors(world / "world", (1026,4,1026), offsets=(.5, -1.5))
            elif options.weather in ("ordinary-fuse", "charged-fuse"):
                from reference_lightning import stage_herd
                if not options.weather_world:
                    stage_herd(world / "world", options.weather)
                center = options.cage if options.weather_world else (2, 4, 2)
                stage_visitors(world / "world", center, offsets=(.5, 8.5))
            elif options.weather in ("lightning", "lightning-life", "lightning-injury"):
                if options.weather in ("lightning-life", "lightning-injury") and not options.weather_world:
                    from reference_lightning import stage_herd
                    stage_herd(world / "world", injury=options.weather == "lightning-injury")
                stage_visitors(world / "world", (8,4,8), offsets=(.5, options.bolt_listener+.5))
            elif options.weather == "storm-rescue":
                if options.storm_canopy:
                    from reference_lightning import stage_herd
                    stage_herd(world / "world", canopy=True)
                armor = [(100+i, 309-i, 0, 0) for i in range(4)] if options.storm_iron else ()
                stage_visitors(world / "world", (8,4,8), target_equipment=armor, target_fireproof=options.storm_resistance)
            elif options.weather in ("fields", "sunburn"):
                stage_visitors(world / "world", (8,4,8), offsets=(.5,2.5))
            else:
                stage_visitors(world / "world", (8,4,8))
            if options.weather in ("nether", "nether-rain") or options.bolt_nether:
                target = world / "world" / "players" / "Watcher.dat"
                data = gzip.decompress(target.read_bytes())
                field = bytes([3,0,9]) + b"Dimension" + bytes(4)
                assert data.count(field) == 1
                target.write_bytes(gzip.compress(data.replace(field, field[:-4] + bytes([255])*4)))
        if options.record_hunt:
            shutil.copytree(options.record_hunt,world/"world")
            stage_visitors(world/"world",(8,4,12),offsets=(.5,8.5),equipment=[(0,267,0,0)])
        if options.jukebox or options.notes:
            if options.record_world:
                shutil.copytree(options.record_world,world/"world")
            (world/"world").mkdir(exist_ok=True)
            x,y,z = options.cage
            distant = "distance" in (options.jukebox, options.notes)
            stage_visitors(world/"world", (x,y,z), offsets=(-2.5, options.record_distance if distant else 2.5))
        if options.rare_bow_import:
            shutil.copytree(options.rare_bow_import,world/"world")
            stage_visitors(world/"world",(8,4,5),offsets=(.5,3.5))
        if options.ghast_trial in ("high","low") and options.armor_piece:
            armor=[(103-(item-298)%4,item,effect,level) for item,effect,level in options.armor_piece]
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,1.5),names=("QA","Walker"),target_equipment=armor)
        if options.dispenser:
            if options.dispenser_world: shutil.copytree(options.dispenser_world,world/"world")
            (world/"world").mkdir(exist_ok=True)
            armor=[(103-(item-298)%4,item,effect,level) for item,effect,level in options.armor_piece]
            stage_visitors(world/"world",(options.dispenser_origin[0],4,options.dispenser_origin[1]-2),offsets=(.5,2.5),target_fireproof=options.dispenser_fireproof,target_equipment=armor)
        if options.vehicle_web:
            shutil.copytree(options.vehicle_web, world/"world")
            stage_visitors(world/"world",(4,4,4),offsets=(.5,2.5,4.5,6.5),names=("QA","Watcher","Chief","After"))
        if options.vehicle_exit or options.vehicle_portal:
            shutil.copytree(options.vehicle_exit or options.vehicle_portal, world/"world")
            entry=(4,8,2) if options.vehicle_exit else (2,4,4)
            stage_visitors(world/"world",entry,offsets=(.5,2.5))
        if options.orb_course or options.orb_web or options.rail_web:
            shutil.copytree(options.orb_course or options.orb_web or options.rail_web,world/"world")
            stage_visitors(world/"world",(2,4,-9),offsets=(.5,3.5,5.5),names=("QA","Watcher","Chief"))
        if options.shape_world or options.ladder_world or options.item_slide or options.overlap_stacks or options.item_lava or options.item_hazards:
            shutil.copytree(options.shape_world or options.ladder_world or options.item_slide or options.overlap_stacks or options.item_lava or options.item_hazards,world/"world")
            stage_visitors(world/"world",(2,4,0),offsets=(.5,3.5))
        if options.boats:
            if options.boat_world:
                shutil.copytree(options.boat_world, world / "world")
            (world / "world").mkdir(exist_ok=True)
            if options.boats in ("glance","impact-exit"):
                stage_visitors(world/"world",tuple(options.cage),offsets=(.5,-1.5,-2.5),names=("QA","Watcher","Chief"))
            elif options.boats == "hazards":
                stage_visitors(world/"world",(4,4,-12),offsets=(.5,2.5,4.5),names=("QA","Watcher","Chief"))
            else:
                stage_visitors(world / "world", tuple(options.cage), offsets=(.5,-1.5))
        if options.rails:
            if options.rail_world:
                shutil.copytree(options.rail_world, world / "world")
            (world / "world").mkdir(exist_ok=True)
            if options.rails in ("livestock-seats","livestock-return"):
                stage_visitors(world/"world",(1,4,2),offsets=(4.5,2.5,.5),names=("QA","Watcher","Chief"))
            elif options.rails in ("stacked","deck","loose-drop","offset","offset-empty"):
                stage_visitors(world/"world",(9,8,6),offsets=(.5,2.5,4.5),names=("QA","Watcher","Chief"))
            elif options.rails in ("turnout-up","turnout-down"):
                stage_visitors(world/"world",(4,4,10),offsets=(.5,1.5,-.5),names=("QA","Watcher","Chief"))
            elif options.rails in ("meet","meet-bend","turnout","turnout-trace","livestock-boats","livestock-cargo","loose-flat","loose-rail","loose-moving","loose-boat","free","boat-first","cart-first"):
                stage_visitors(world/"world",(2,4,-9),offsets=(.5,3.5,5.5),names=("QA","Watcher","Chief"))
            elif options.rails == "hazards":
                stage_visitors(world/"world",(4,4,-12),offsets=(.5,2.5,4.5),names=("QA","Watcher","Chief"))
            elif options.rails == "washed":
                stage_visitors(world/"world",(1,4,-4),offsets=(.5,2.5,4.5),names=("QA","Watcher","Chief"))
            else:
                stage_visitors(world / "world", tuple(options.cage), offsets=(.5,2.5))
        if options.piston:
            if options.piston_world: shutil.copytree(options.piston_world,world/"world")
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",tuple(options.cage),offsets=(.5,2.5))
        if options.primed:
            if options.primed_world: shutil.copytree(options.primed_world,world/"world")
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",tuple(options.cage),offsets=(.5,2.5),equipment=[(0,261,50,1)] if options.primed=="flame" else ())
        if options.redstone:
            if options.redstone=="import":
                if not options.redstone_import: args.error("use --redstone-import with the lit circuit save")
                shutil.copytree(options.redstone_import,world/"world")
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(15,4,7) if options.redstone=="import" else (1032,4,1032),offsets=(.5,2.5))
        if options.enchant:
            if options.enchant_import: shutil.copytree(options.enchant_import,world/"world")
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(9,4,9) if options.enchant_import else (1032,4,1032),offsets=(.5,2.5),xp_level=options.enchant_level,xp_progress=options.enchant_progress)
        if options.melee_weapon:
            (world/"world").mkdir(exist_ok=True)
            armor=[(103-(item-298)%4,item,effect,level,options.armor_wear) for item,effect,level in options.armor_piece]
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5),equipment=[(0,*options.melee_weapon)],target_equipment=armor,target_health=options.armor_health,blindness=options.melee_movement=="blind-fall")
        if options.enchanted_bow:
            if options.enchanted_arrow_world: shutil.copytree(options.enchanted_arrow_world,world/"world")
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(8,4,13) if options.enchanted_arrow_world else (1032,4,1032),offsets=(.5,2.5),equipment=[(0,261,*options.enchanted_bow)])
        if options.signs:
            if options.sign_world:
                shutil.copytree(options.sign_world, world / "world")
            (world / "world").mkdir(exist_ok=True)
            stage_visitors(world / "world", (14, 4, 6), offsets=(.5, 2.5))
        if options.vine_world or options.vine_growth or options.vine_panel:
            shutil.copytree(options.vine_world or options.vine_growth or options.vine_panel, world / "world")
            stage_visitors(world / "world", (15, 4, 9), offsets=(.5, 1.5))
        if options.bench or options.cauldron or options.gates or options.snow_edits or options.torch_support or options.slabs or options.self_respawn or options.chat_actions or options.outfit_shift or options.masonry is not None or options.infested or options.sandstone or options.clay or options.ladder_mount or options.vines or options.pumpkins:
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5))
        if options.sneaking:
            stage_visitors(world / "world", (1032,4,1032), offsets=(.5,2.5,4.5), names=("QA","Watcher","Bystander"), survival=True)
        if options.soil_spread or options.mushroom_spread:
            if options.soil_spread:
                from reference_soil import stage
            else:
                from reference_mushrooms import stage
            stage(world/"world")
            stage_visitors(world/"world",(1064,4,1064),offsets=(.5,2.5))
        if options.food_effects:
            from reference_food_effects import stage
            stage(world/"world",stage_visitors,options.food_effects)
        if options.bakery:
            from reference_bakery import stage
            stage(world/"world", stage_visitors, options.bakery)
        if options.repairs:
            from reference_repairs import kit
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5),equipment=kit(options.repairs))
        if options.fishing:
            from reference_fishing import stage
            stage(world/"world",stage_visitors,options.fishing)
        if options.dyes:
            from reference_dyes import kit
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5),equipment=kit(options.dyes))
        if options.leaves:
            from reference_leaves import stage
            stage(world / "world", stage_visitors, options.leaves)
        if options.meadow in SWING_MODES:
            (world / "world").mkdir(exist_ok=True)
            stage_visitors(world / "world", (1032, 4, 1032), offsets=(.5, 3.5),
                           equipment=[(1, 359, 0, 0), (2, 31, 0, 0, 2), (3, 31, 0, 0, 2)],
                           survival=not options.meadow.endswith("-creative"),
                           swing_effects=SWING_MODES[options.meadow])
        elif options.meadow == "pickup":
            (world / "world").mkdir(exist_ok=True)
            stage_visitors(world / "world", (1032, 4, 1032), offsets=(.5, 3.5),
                           equipment=[(0, 359, 0, 0), (1, 31, 0, 0, 2)], survival=True)
        elif options.meadow or options.mushrooms:
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5),equipment=[(1,279,33,1)] if options.mushroom_tool=="silk" else ())
        if options.desert_crops:
            if options.desert_crops=="growth":
                from reference_desert_crops import stage
                stage(world/"world")
            (world/"world").mkdir(exist_ok=True)
            armor = [(100+i, 309-i, 0, 0) for i in range(4)] if options.desert_crops=="armor" else ()
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,-1.5),equipment=armor)
        if options.enchanted_tool:
            (world/"world").mkdir(exist_ok=True)
            tool,effect,level,_=options.enchanted_tool
            stage_visitors(world/"world",(1032,4,1032),offsets=(.5,2.5),equipment=[(0,tool,effect,level)])
        if options.splash_resume:
            shutil.copytree(options.splash_resume,world/"world")
        if options.splash_flight is not None or options.splash_resume:
            (world/"world").mkdir(exist_ok=True)
            stage_visitors(world/"world", (1032,4,1032), offsets=(.5,2.5))
        if options.brew_import:
            shutil.copytree(options.brew_import,world/"world")
            stage_visitors(world/"world",(9,4,8),offsets=(.5,2.5))
        if options.flight_state in ("fall", "fall-early"):
            (world / "world").mkdir(exist_ok=True)
            stage_visitors(world / "world", (1032, 16, 1032), offsets=(.5, 3.5), survival=True)
        if options.nether_import:
            shutil.copytree(options.nether_import, world / "world")
            starting = list(options.cage)
            if options.nether=="linked-roundtrip":starting[2]-=1
            stage_visitors(world / "world", tuple(starting), 0 if options.nether in ("overworld-wart","linked-roundtrip","overworld-growth") else -1, offsets=(.5,2.5))
        if options.dungeon or options.ravine or options.stronghold or options.eyes:
            stage_visitors(world / "world", options.cage)
        if options.recover_arrow:
            x,y,z=options.cage
            stage_visitors(world / "world", (x,y,z-3), offsets=(.5,3.5))
        if options.sunlight_experience:
            stage_visitors(world / "world", (10,4,10), offsets=(-1.5,12.5))
        if options.experience:
            stage_visitors(world / "world", tuple(options.cage), offsets=(.5,14.5))
        if options.end:
            x, y, z = options.cage
            if options.end_trial == "enter":
                stage_visitors(world / "world", (x-4,y+1,z), offsets=(1.5,0.5))
            elif options.end_trial == "dragon-contact":
                stage_visitors(world / "world", (x,y,z), 1, offsets=(.5,5.5), survival=True)
            elif options.end_trial == "dragon-shot":
                stage_visitors(world / "world", (0,128,-9), 1, offsets=(.5,5.5))
            elif options.end_trial == "crystal-shot":
                stage_visitors(world / "world", (x,y+1,z-11), 1, offsets=(.5,3.5))
            elif options.end_trial in ("crystal","crystal-survival","dragon-wall","dragon-more","dragon","dragon-death","dragon-heal"):
                stage_visitors(world / "world", (x,y,z), 1)
            elif options.end_trial == "credits":
                stage_visitors(world / "world", (x+1,y,z+1), 1)
            else:
                stage_visitors(world / "world", (100,49,0) if options.end_trial == "mine-bed" else (162,2,0), 1)
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        if options.slime_pads is not None:
            from reference_slime_pads import pads
            pads(world / "world", stage_visitors, options.slime_pads)
        if options.starvation:
            stage_visitors(world / "world", (-371,4,199), offsets=(0.5,2.5,4.5), names=("QA","Watcher","Hungry"), starving=True)
        (world / "server.properties").write_text(
            f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nlevel-type={'DEFAULT' if options.terrain or options.wild_stalks or options.forest or options.winter_terrain or options.winter_shore or options.terrain_import or options.eyes else 'FLAT'}\ngenerate-structures=true\nallow-flight={str(bool(options.water or options.eyes or options.end or options.armor_trial == 'fall' or options.flight_state in ('fall','fall-early'))).lower()}\n"
            f"level-seed={1 if options.smithy or options.library else options.shaft_survey[0] if options.shaft_survey else options.ridges[0] if options.ridges else options.island[0] if options.island else options.wolf_census if options.wolf_census is not None else 12529}\ndifficulty={options.storm_difficulty if options.weather else options.difficulty}\ngamemode={0 if options.flight_state == 'survival' or options.starvation or options.zombie_survival or options.mob_encounter or options.walk_cadence or options.respawn else 1}\n"
            f"view-distance={10 if options.end_trial == 'dragon-contact' else 8 if options.weather in ('lightning-life','lightning-injury','storm-fire') else 12 if options.terrain_import else 9 if options.nether in ('growth','overworld-growth') else 6 if options.village_return or options.village_patrol or options.siege_waves or options.golem_roses or options.fence_pens or options.village_defense or options.shelter or options.villager_watch or options.guardian_watch or options.library or options.village_walk or options.library_import or options.island_habitat or options.pasture or options.island_pasture or options.smithy or options.smithy_import or options.resident_import or options.resident_census or options.map_craft or options.squid_tank or options.cat_census or options.wild_stalks or options.forest or options.slime_census or options.night_census or options.population or options.spawn_light or options.nether in ('ecology','blaze') else 3}\nspawn-animals={str(not options.no_herds and not (options.guardian_watch and options.guardian_sample != 'controls') and options.cat_census != 'monsters' and not (options.squid_tank or '').endswith('-disabled')).lower()}\n"
            f"spawn-monsters={str(bool(options.island_habitat or options.infested or options.cat_census in ('both', 'monsters') or options.weather in ('golem-blazes','sunburn', 'lightning-life', 'ordinary-fuse', 'charged-fuse') or options.wolf_defense in ('zombie','seated-zombie','seated-spider','seated-skeleton') or options.record_hunt or options.slime_census or options.night_census or options.population or options.zombie_survival or options.knockback or options.spawn_light or options.dungeon or options.stronghold or options.sunlight_experience or options.splash_mob or options.melee_mob or options.nether in ('ecology','blaze'))).lower()}\nspawn-npcs={str(bool(options.village_return or options.village_patrol or options.siege_waves or options.golem_roses or options.fence_pens or options.village_defense or options.shelter or options.villager_watch or options.guardian_watch or options.library or options.village_walk or options.library_import or options.smithy or options.smithy_import or options.resident_census or options.resident_import or options.weather and options.weather.startswith('siege-'))).lower()}\n")
        (world / "ops.txt").write_text("QA\nWatcher\n" if options.jukebox or options.notes or options.furnace_fuels or options.furnace_stacks or options.smelting or options.furnace_shift or options.furnace_burn else "QA\n")
        if options.local_admin == "listed":
            with (world / "server.properties").open("a") as settings:
                settings.write("white-list=true\n")
            (world / "white-list.txt").write_text("witness\n")
        with (world / "console.log").open("w") as log:
            proc = subprocess.Popen(["java", "-Xmx384M", "-jar", str(jar), "nogui"],
                                    cwd=world, stdin=subprocess.PIPE, stdout=log, stderr=log)
            try:
                for _ in range(150):
                    if "Done (" in (world / "console.log").read_text(errors="replace"):
                        break
                    if proc.poll() is not None:
                        raise RuntimeError((world / "console.log").read_text(errors="replace"))
                    time.sleep(.1)
                player = ReferencePlayer(port, "Keeper" if options.wolf_import or options.wolf_family_import or options.cat_family_import else "QA")
                try:
                    if options.starvation:
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher, contextlib.closing(ReferencePlayer(port,"Hungry")) as hungry:
                            peers = player, watcher, hungry
                            for peer in peers:
                                peer.wait(lambda: peer.health is not None)
                                print("Initial",peer.difficulty,peer.entity,peer.mode,peer.health,flush=True)
                            with ThreadPoolExecutor(max_workers=3) as pool:
                                list(pool.map(lambda p:p.pump(5.5),peers))
                            for peer in peers:
                                print("Starvation",peer.entity,peer.health,peer.health_events,peer.status,flush=True)
                            hp = tuple(peer.health[0] for peer in peers)
                            assert all(peer.difficulty == options.difficulty and peer.health[1] == 0 for peer in peers)
                            if options.difficulty == 0:
                                assert all(v > initial for v, initial in zip(hp, (11,10,1))),hp
                            else:
                                assert hp == {1:(10,10,1),2:(10,9,1),3:(10,9,0)}[options.difficulty], hp
                                if options.difficulty == 3:
                                    assert all(p.status.get(hungry.entity)==2 for p in (player,watcher))
                    elif options.local_admin:
                        from reference_admin import trial
                        trial(port, player, string, world, options.local_admin)
                    elif options.weather:
                        import reference_weather
                        reference_weather.trial(port, player, string, options.weather, world / "world", proc.stdin, options.weather_roof, options.strike_offset, options.storm_canopy, options.wet_species, (options.golem_target, options.golem_range, options.golem_seconds, options.golem_survival_observer, options.golem_defender))
                    elif options.dispenser:
                        import reference_dispenser
                        reference_dispenser.run(port,player,string,options.dispenser,options.dispenser_item,options.dispenser_data,options.dispenser_origin,options.armor_piece)
                    elif options.overlap_stacks:
                        import reference_item_hazards
                        reference_item_hazards.overlap(port, player)
                    elif options.rail_web:
                        from reference_vehicle_web import rails
                        rails(port,player)
                    elif options.vehicle_web:
                        from reference_vehicle_web import survey
                        survey(port,player)
                    elif options.vehicle_portal:
                        from reference_vehicle_exits import portal
                        portal(port,player)
                    elif options.vehicle_exit:
                        from reference_vehicle_exits import survey
                        survey(port,player)
                    elif options.orb_web:
                        from reference_orbs import web
                        web(port,player)
                    elif options.orb_course:
                        from reference_orbs import survey
                        survey(port,player)
                    elif options.item_lava:
                        import reference_item_hazards
                        reference_item_hazards.lava(port, player)
                    elif options.item_slide:
                        import reference_item_hazards
                        reference_item_hazards.slide(port, player)
                    elif options.item_hazards:
                        import reference_item_hazards
                        reference_item_hazards.run(port, player)
                    elif options.ladder_world:
                        import reference_ladder
                        reference_ladder.run(port, player, string)
                    elif options.shape_world:
                        import reference_shapes
                        reference_shapes.run(port, player)
                    elif options.boats:
                        from reference_boats import run
                        run(port, player, options.boats, tuple(options.cage), options.boat_input, options.turn_ticks)
                    elif options.rails:
                        from reference_rails import run
                        run(port, player, options.rails, tuple(options.cage))
                    elif options.piston:
                        import reference_piston
                        reference_piston.run(port,player,options.piston,tuple(options.cage),options.piston_load,options.piston_load_meta,options.piston_offset)
                    elif options.primed:
                        import reference_primed
                        reference_primed.run(port,player,string,options.primed,tuple(options.cage))
                    elif options.redstone:
                        import reference_redstone
                        reference_redstone.run(port, player, options.redstone)
                    elif options.nether:
                        import reference_nether
                        reference_nether.portal(port,player,string,options.nether,options.cage)
                    elif options.graze:
                        from reference_grazing import observe
                        observe(port, player, string, options.graze)
                    elif options.fleece:
                        from reference_fleece import run
                        run(port, player, string, options.fleece)
                    elif options.breed_sheep or options.breed_herd:
                        from reference_breeding import observe
                        observe(port, player, string, options.breed_sheep or (0, 0),
                                options.breed_creative, options.breed_herd or 91,
                                options.breed_feed_only, options.breed_interrupt)
                    elif options.breed_import:
                        from reference_breeding import resume
                        resume(port, player, string)
                    elif options.young_follow:
                        from reference_following import observe
                        observe(port, player, options.follow_lead)
                    elif options.breed_cats:
                        from reference_pets import cats
                        cats(port, player, string, options.breed_cats, options.mixed_cat_owners)
                    elif options.ocelot_lure:
                        from reference_pets import lure
                        lure(port, player, string, options.ocelot_lure, options.lure_step, options.lure_turn, options.lure_pen, options.lure_return, options.lure_pitch, options.lure_steps, options.lure_gap)
                    elif options.tame_ocelot:
                        from reference_pets import ocelot
                        ocelot(port, player, string, options.tame_ocelot == "creative", options.pet_follow, options.follow_distance)
                    elif options.tame_wolf:
                        from reference_pets import wolf, sample
                        if options.wolf_samples:
                            sample(port, player, options.wolf_samples)
                        else:
                            wolf(port, player, string, options.tame_wolf == "creative", options.wolf_healing, options.wolf_angry, options.wolf_food, options.wolf_feeder, options.wolf_defense, options.pet_follow, options.follow_distance)
                    elif options.wolf_import:
                        from reference_pets import resume
                        resume(port, player)
                    elif options.cat_family_import:
                        from reference_pets import resume_cats
                        resume_cats(port, player)
                    elif options.wolf_family_import:
                        from reference_pets import resume_family
                        resume_family(port, player)
                    elif options.breed_wolves:
                        from reference_pets import breed
                        breed(port, player, string, options.breed_wolves)
                    elif options.shear_mooshroom:
                        from reference_shearing import mooshroom
                        mooshroom(port, player, string, options.shear_mooshroom)
                    elif options.maturation_world:
                        from reference_maturation import observe
                        observe(port, player, options.maturation_grazing)
                    elif options.fleece_import:
                        from reference_fleece import resume
                        resume(port, player)
                    elif options.milk_cow:
                        import reference_potions
                        reference_potions.milk_cow(port, player, string, options.milk_cow)
                    elif options.repeat_doses:
                        import reference_potions
                        reference_potions.repeat_doses(port,player,string)
                    elif options.potion_course:
                        import reference_potions
                        reference_potions.course(port, player, string, options.potion_course)
                    elif options.splash_hunt:
                        import reference_potions
                        reference_potions.hunt(port,player,string)
                    elif options.splash_mob:
                        import reference_potions
                        reference_potions.splash_mob(port,player,string,*options.splash_mob)
                    elif options.splash_resume:
                        import reference_potions
                        reference_potions.resume_flight(port, player)
                    elif options.splash_flight is not None:
                        import reference_potions
                        reference_potions.flight(port, player, string, options.splash_flight)
                    elif options.drink is not None or options.splash is not None:
                        import reference_potions
                        damage = options.splash if options.splash is not None else options.drink
                        reference_potions.use(port, player, string, damage, options.splash is not None, options.potion_creative, options.splash_pitch, options.potion_distance)
                    elif options.record_hunt:
                        import reference_records
                        reference_records.hunt(port,player,string,options.record_player_kill)
                    elif options.notes:
                        import reference_notes
                        reference_notes.trial(port, player, string, options.notes, tuple(options.cage))
                    elif options.jukebox:
                        import reference_records
                        reference_records.jukebox(port,player,string,options.jukebox,tuple(options.cage))
                    elif options.rare_bow_import:
                        import reference_loot
                        reference_loot.recover_bow(port,player,string)
                    elif options.melee_weapon:
                        import reference_melee
                        if options.armor_trial:
                            import reference_armor
                            reference_armor.trial(port,player,string,options.melee_rounds,options.armor_trial,options.armor_height,options.dive_tool,options.dive_floating)
                        elif options.melee_mob:
                            reference_melee.hunt(port,player,string,options.melee_mob,options.melee_rounds,options.melee_once,options.melee_movement,options.melee_creative,options.melee_loot_survey,options.melee_save_power_bow)
                        else: reference_melee.duel(port,player,string,options.melee_rounds,options.melee_weapon[1],options.melee_movement)
                    elif options.enchanted_bow:
                        import reference_enchanted_bows
                        if options.enchanted_arrow_world: reference_enchanted_bows.revisit(port,player,string)
                        else: reference_enchanted_bows.run(port,player,string,*options.enchanted_bow,options.bow_trial,options.bow_draw,options.bow_shots)
                    elif options.enchanted_tool:
                        import reference_enchanted_tools
                        reference_enchanted_tools.run(port,player,string,options.enchanted_tool,options.tool_rounds,options.tool_interrupt)
                    elif options.enchant:
                        import reference_enchanting
                        if options.enchant_import: reference_enchanting.inspect_chest(port, player, string)
                        elif options.enchant_mining: reference_enchanting.mining(port, player, string)
                        elif options.enchant_recipes: reference_enchanting.recipes(port, player)
                        else: reference_enchanting.trial(port, player, string, *options.enchant, options)
                    elif options.brew_shift:
                        import reference_brewing
                        reference_brewing.shift(port,player,string)
                    elif options.brew_bottles:
                        import reference_brewing
                        reference_brewing.bottles(port, player, string)
                    elif options.brew_import:
                        import reference_brewing
                        reference_brewing.resume(port, player, string)
                    elif options.brewing or options.brew_matrix:
                        import reference_brewing
                        reference_brewing.run(port, player, string, options.brew_matrix)
                    elif options.archery:
                        import reference_archery as bows
                        if options.archery == "shots": bows.bow_trial(port,player,string)
                        else: bows.recipes(port,player)
                    elif options.recover_arrow:
                        import reference_archery as bows
                        bows.recover_arrow(port,player,string)
                    elif options.end and options.end_trial == "dragon-shot":
                        import reference_archery as bows
                        bows.dragon_shot(port,player)
                    elif options.end and options.end_trial == "crystal-shot":
                        import reference_archery as bows
                        bows.crystal_shot(port,player,tuple(options.cage))
                    elif options.experience:
                        experience_trial(port,player)
                    elif options.end:
                        end_trial(port,player,options.end_trial,tuple(options.cage))
                    elif options.falling_contact:
                        from reference_falling import contacts
                        contacts(port,player)
                    elif options.falling_import:
                        from reference_falling import resume
                        resume(port,player,options.cage)
                    elif options.falling:
                        from reference_falling import trial
                        trial(port,player,string,options.falling)
                    elif options.carried_block:
                        from reference_carried import trial
                        trial(port,player,options.carried_block)
                    elif options.map_import and options.map_away:
                        from reference_maps import observe_away
                        observe_away(port, player)
                    elif options.map_import:
                        from reference_maps import resume
                        resume(port,player)
                    elif options.map_craft:
                        from reference_maps import trial
                        trial(port,player,string)
                    elif options.painting_import:
                        from reference_paintings import resume
                        resume(port,player)
                    elif options.paintings:
                        from reference_paintings import trial
                        trial(port,player,string,options.paintings)
                    elif options.pearl:
                        from reference_pearl import trial
                        trial(port,player,string,options.pearl)
                    elif options.eyes:
                        eye_trial(port, player)
                    elif options.frames:
                        frame_trial(port, player)
                    elif options.stronghold:
                        stronghold_trial(port, player, tuple(options.cage))
                    elif options.ravine:
                        ravine_trial(port, player, tuple(options.cage))
                    elif options.dungeon:
                        dungeon_trial(port, player, tuple(options.cage))
                    elif options.scatter:
                        from reference_scatter import trial
                        trial(port,player,string)
                    elif options.respawn:
                        respawn_transition(port, player)
                    elif options.spawn_light:
                        spawn_light_trial(port,player)
                    elif options.stem_harvest:
                        from reference_stems import harvest
                        harvest(port, player, string, options.stem_harvest)
                    elif options.stem_fire:
                        from reference_stems import fire_plots
                        fire_plots(port, player, string)
                    elif options.stems:
                        from reference_stems import stems
                        stems(port, player, string)
                    elif options.desert_crops:
                        from reference_desert_crops import trial
                        trial(port, player, string, options.desert_crops)
                    elif options.signs:
                        from reference_signs import trial
                        trial(port, player, string, options.signs)
                    elif options.vine_panel:
                        from reference_vines import panels
                        panels(port,player)
                    elif options.vine_growth:
                        from reference_vines import growth
                        growth(port,player)
                    elif options.vine_world:
                        from reference_vines import imported
                        imported(port, player, bool(options.export_vines))
                    elif options.pumpkins:
                        from reference_pumpkins import trial
                        trial(port, player, string)
                    elif options.vines:
                        from reference_vines import trial
                        trial(port, player, string)
                    elif options.ladder_mount:
                        from reference_ladder_mount import trial
                        trial(port, player, string)
                    elif options.self_respawn:
                        from reference_messages import self_respawn
                        self_respawn(port, player, string, options.self_respawn)
                    elif options.flight_state in ("fall", "fall-early"):
                        from reference_messages import fall
                        fall(port, player, string, options.flight_state == "fall-early")
                    elif options.flight_state:
                        from reference_messages import flight
                        flight(port, player, string)
                    elif options.sneaking:
                        from reference_messages import sneak
                        sneak(port, player)
                    elif options.chat_actions:
                        from reference_messages import trial
                        trial(port, player, string)
                    elif options.outfit_shift:
                        from reference_bench import outfit_shift
                        outfit_shift(port, player, string)
                    elif options.infested:
                        from reference_clay import infested
                        infested(port, player, string, options.infested, options.difficulty)
                    elif options.masonry is not None:
                        from reference_clay import masonry
                        masonry(port, player, string, options.masonry)
                    elif options.sandstone:
                        from reference_bench import sandstone
                        sandstone(port, player, string)
                    elif options.clay:
                        from reference_clay import trial
                        trial(port, player, string)
                    elif options.slabs:
                        from reference_slabs import trial
                        trial(port, player, string)
                    elif options.snow_edits:
                        from reference_snow_edits import trial
                        trial(port, player, string, options.snow_edits)
                    elif options.torch_support:
                        from reference_torches import trial
                        trial(port, player, string, options.torch_support)
                    elif options.gates:
                        from reference_gates import trial
                        trial(port, player, string)
                    elif options.cauldron:
                        from reference_cauldron import trial
                        trial(port, player, string)
                    elif options.bench:
                        from reference_bench import trial
                        trial(port, player, string)
                    elif options.soil_spread:
                        from reference_soil import trial
                        trial(port, player)
                    elif options.mushroom_spread:
                        from reference_mushrooms import spread
                        spread(port, player)
                    elif options.food_effects:
                        from reference_food_effects import trial
                        trial(port,player,string,options.food_effects)
                    elif options.bakery:
                        from reference_bakery import trial
                        trial(port, player, string, options.bakery)
                    elif options.repairs:
                        from reference_repairs import trial
                        trial(port, player, string, options.repairs)
                    elif options.fishing:
                        from reference_fishing import trial
                        trial(port,player,string,options.fishing)
                    elif options.dyes:
                        from reference_dyes import trial
                        trial(port, player, string, options.dyes)
                    elif options.leaves:
                        from reference_leaves import trial
                        trial(port, player, string, options.leaves)
                    elif options.meadow:
                        from reference_meadow import trial
                        trial(port, player, string, options.meadow)
                    elif options.mushroom_room:
                        from reference_mushrooms import room
                        room(port, player, string)
                    elif options.mushrooms:
                        from reference_mushrooms import trial
                        trial(port, player, string, options.mushrooms, options.mushroom_tool)
                    elif options.garden:
                        garden_trial(port,player)
                    elif options.lilies:
                        import reference_lilies
                        reference_lilies.run(port, player)
                    elif options.fluids:
                        fluid_trial(port,player)
                    elif options.broadleaf is not None:
                        from reference_broadleaf import trial
                        trial(port, player, string, options.broadleaf)
                    elif options.spruce:
                        from reference_conifers import trial
                        trial(port, player, string)
                    elif options.orchard:
                        orchard_trial(port, player)
                    elif options.fire_spread:
                        from reference_fire import trial
                        trial(port, player, string, options.fire_spread)
                    elif options.lava_ignition:
                        from reference_lava import trial
                        trial(port, player, string, options.lava_ignition)
                    elif options.furnace_burn:
                        from reference_fuel import burn
                        burn(port,player)
                    elif options.furnace_stacks:
                        from reference_fuel import stacks
                        stacks(port,player)
                    elif options.furnace_fuels or options.smelting or options.furnace_shift:
                        from reference_fuel import trial
                        trial(port, player, string, options.smelting, options.furnace_shift)
                    elif options.fire:
                        fire_trial(port, player)
                    elif options.heat:
                        heat_trial(port, player)
                    elif options.water:
                        water_trial(port,player)
                    elif options.terrain_import:
                        imported_terrain(port, player)
                    elif options.winter_shore:
                        from reference_winter import visit_shore
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            visit_shore(player,watcher)
                    elif options.shaft_survey:
                        from reference_fort import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher, shafts=True)
                    elif options.fort_survey:
                        from reference_fort import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher)
                    elif options.lava_drain:
                        from reference_drain import watch
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            watch(player, watcher)
                    elif options.pond_world:
                        from reference_springs import dip
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            dip(player, watcher, lava, string)
                    elif options.spring_world:
                        from reference_springs import gather
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            gather(player, watcher, lava, string)
                    elif options.spring_survey:
                        from reference_springs import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher)
                    elif options.swamp_survey:
                        from reference_swamp import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher)
                    elif options.village_roads:
                        from reference_residents import roads
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            roads(player, watcher)
                    elif options.ridges:
                        from reference_ridges import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher, coast=bool(options.coast))
                    elif options.island_habitat:
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_grotto.observe(player, watcher)
                    elif options.pasture or options.island_pasture:
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            pasture.observe(player, watcher)
                    elif options.island:
                        from reference_islands import census
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            census(player, watcher)
                    elif options.squid_tank or options.squid_census:
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher:
                            reference_squid.census(player,watcher,options.squid_periods)
                    elif options.wolf_response:
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher:
                            reference_wolves.response(player, watcher, string, options.wolf_response)
                    elif options.wolf_census is not None:
                        from reference_wolves import census
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher:
                            census(player, watcher)
                    elif options.cat_census:
                        from reference_wildcats import census
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher:
                            census(player, watcher)
                    elif options.forest:
                        from reference_forest import survey
                        with contextlib.closing(ReferencePlayer(port,"Watcher")) as watcher:
                            survey(player,watcher)
                    elif options.village_return:
                        import reference_return
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_return.observe(player, watcher, string, options.village_return)
                    elif options.village_patrol:
                        import reference_patrol
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_patrol.observe(player, watcher, options.village_patrol)
                    elif options.siege_waves:
                        import reference_waves
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_waves.observe(player, watcher, options.siege_waves, string, options.midnights)
                    elif options.golem_roses:
                        import reference_roses
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_roses.observe(player, watcher, options.golem_roses)
                    elif options.fence_pens:
                        import reference_pens
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_pens.observe(player, watcher)
                    elif options.village_defense:
                        import reference_village_defense
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_village_defense.observe(player, watcher, options.village_defense, string)
                    elif options.shelter:
                        import reference_shelter
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_shelter.observe(player, watcher, options.shelter)
                    elif options.villager_watch:
                        import reference_families
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_families.observe(player, watcher, options.villager_watch, options.villager_sample)
                    elif options.guardian_watch:
                        import reference_guardians
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_guardians.observe(player, watcher, options.guardian_watch, options.guardian_sample)
                    elif options.village_irrigation:
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_irrigation.observe(player, watcher, options.field_seed)
                    elif options.village_walk:
                        from reference_residents import walk
                        walk(port, player, string)
                    elif options.library or options.library_import:
                        import reference_residents
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_residents.library(player, watcher, string, bool(options.library_import))
                    elif options.smithy or options.smithy_import:
                        import reference_residents
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            reference_residents.smithy(player, watcher, string, bool(options.smithy_import))
                    elif options.resident_census or options.resident_import:
                        import reference_residents
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            if options.wheat_age:
                                from reference_wheat_age import survey
                                survey(player, watcher, options.wheat_age)
                            else:
                                reference_residents.survey(player, watcher, string, bool(options.resident_import))
                    elif options.wild_stalks:
                        from reference_stalk_survey import survey
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            survey(player, watcher)
                    elif options.winter_terrain:
                        from reference_winter import landscape
                        with contextlib.closing(ReferencePlayer(port, "Watcher")) as watcher:
                            landscape(player,watcher,*options.winter_terrain)
                    elif options.terrain:
                        terrain_sample(port, player)
                    elif options.pumpkin_golems:
                        pumpkin_golems(port,player)
                    elif options.sunlight_experience:
                        sunlight_experience(port,player,options.credit_delay)
                    elif options.mob_experience:
                        mob_experience(port,player)
                    elif options.livestock_loot:
                        livestock_loot(port, player)
                    elif options.walk_cadence:
                        mob_encounter(port, player, 54, sample_walk=True)
                    elif options.mob_encounter:
                        mob_encounter(port, player, {"skeleton":51,"creeper":50,"blaze":61,"ghast":56,"spider":52,"cave-spider":59,"zombie":54}[options.mob_encounter], arrow_range=options.arrow_range, venom=options.difficulty if options.venom else None, daylight=options.spider_day, blaze_impact=options.blaze_impact, difficulty=options.difficulty, ghast_trial=options.ghast_trial, ghast_fireproof=options.ghast_fireproof)
                    elif options.give:
                        give_items(port, player)
                    elif options.knockback:
                        knockback(port, player)
                    elif options.world_entry:
                        world_entry(player)
                    elif options.zombie_survival:
                        zombie_survival(port, player, options.difficulty, options.attacker)
                    elif options.slime_pads is not None:
                        from reference_slime_pads import census
                        census(port, player, string)
                    elif options.slime_census:
                        from reference_population import slimes
                        slimes(port,player,string)
                    elif options.night_census:
                        from reference_population import census
                        census(port, player, string)
                    elif options.population:
                        population(player)
                    elif options.pig_samples:
                        sample_pig_loot(port,player,options.pig_samples)
                    else:
                        scenario(player)
                        multiplayer_combat(port, player)
                except Exception:
                    print((world / "console.log").read_text(errors="replace")[-3500:], flush=True)
                    raise
                finally:
                    player.close()
            finally:
                if proc.poll() is None:
                    proc.stdin.write(b"stop\n")
                    proc.stdin.flush()
                    try:
                        proc.wait(timeout=12)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait()
            if options.villager_watch:
                reference_families.saved(world / "world")
            if options.lava_drain:
                from reference_drain import saved
                saved(world / "world")
            if options.resident_census:
                reference_residents.saved(world / "world")
            if options.weather and options.weather.startswith("pigman-"):
                reference_pigmen.verify(world/"world", options.weather)
            if options.food_effects in ("full","hunger"):
                from reference_food_effects import saved
                saved(world/"world", options.food_effects)
            if options.desert_crops=="growth":
                from reference_desert_crops import read_stalks
                read_stalks(world/"world")
            if options.map_craft:
                reference_maps.colors(world / "world", options.map_negative)
            if options.export_weather:
                shutil.copytree(world / "world", options.export_weather)
            if options.export_breeding:
                shutil.copytree(world / "world", options.export_breeding)
            if options.export_shearing:
                shutil.copytree(world / "world", options.export_shearing)
            if options.export_pets:
                shutil.copytree(world / "world", options.export_pets)
            if options.export_orbs:
                shutil.copytree(world / "world",options.export_orbs)
            if options.item_slide and options.export_slide:
                shutil.copytree(world / "world", options.export_slide)
            if options.export_signs:
                shutil.copytree(world / "world", options.export_signs)
            if options.export_vines:
                shutil.copytree(world / "world", options.export_vines)
            if options.export_dispenser:
                shutil.copytree(world/"world",options.export_dispenser)
            if options.export_boats:
                shutil.copytree(world / "world",options.export_boats)
            if options.export_rails:
                shutil.copytree(world / "world",options.export_rails)
            if options.export_piston:
                shutil.copytree(world/"world",options.export_piston)
            if options.export_primed:
                shutil.copytree(world/"world",options.export_primed)
            if options.export_brew:
                shutil.copytree(world / "world",options.export_brew)
            if options.export_records:
                shutil.copytree(world/"world",options.export_records)
            if options.export_melee:
                shutil.copytree(world/"world",options.export_melee)
            if options.export_bow:
                shutil.copytree(world/"world",options.export_bow)
            if options.export_enchant:
                shutil.copytree(world/"world",options.export_enchant)
            if options.export_potion:
                shutil.copytree(world / "world", options.export_potion)
            if options.export_nether:
                shutil.copytree(world / "world", options.export_nether)


if __name__ == "__main__":
    main()
