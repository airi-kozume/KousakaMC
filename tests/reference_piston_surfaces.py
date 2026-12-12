"""Check the assembled head, shaft and base after the piston stops."""


def run(a, b):
    def step(x, y, z, rejected=False):
        before = len(a.corrections)
        a.move(x, y, z)
        a.pump(0.15)
        b.pump(0.1)
        observed = b.entity_positions[a.entity]
        print("step", x, y, z, len(a.corrections) - before, observed, flush=True)
        assert len(a.corrections) == before + int(rejected)
        return observed

    if b.block((2, 6, 2))[0] == 34:
        assert len(b.drops) == 32
        for (kind, _, _), pos, _ in b.drops.values():
            x, y, z = (round(v * 32) for v in pos)
            dx, dz = x % 128 - 64, z % 128 - 64
            face = z // 128
            near = 8 if x < 256 else 24
            expected = {
                263: (4, 4),
                264: (near, 16),
                265: (16, near),
                266: (16, 16),
            }
            assert (dx, dz) == expected[kind], (kind, pos)
            assert y == ((260, 228) if kind == 266 else (204, 188))[face]
        step(2.5, 4.0, 2.5)
        assert step(2.5, 4.2624, 2.5) == (80, 136, 80)
        step(2.5, 4.2626, 2.5, True)
        return

    assert len(b.drops) == 84
    heights = [[0] * 16 for _ in range(4)]
    for (kind, _, _), (x, y, z), _ in b.drops.values():
        if 263 <= kind <= 266:
            heights[int(z // 4)][4 * int(x // 4) + kind - 263] = round(y * 32)
        else:
            assert round(y * 32) == (156 if kind in (260, 332, 334, 335) else 132)

    for face, row in enumerate(heights, 2):
        print("face", face, row, flush=True)
        shaft = 156 if face == 4 else 152
        behind = 132 if face == 4 else 152
        above = shaft + 64
        assert row == [
            164, shaft, 164, shaft,
            132, above, above, above if face == 4 else 132,
            shaft, behind, 164, 132,
            shaft, behind, 164, 132,
        ]

    assert step(2.5, 5.0, 2.125) == (80, 160, 68)
    assert step(2.5, 4.625, 2.625) == (80, 148, 84)
    step(2.5, 4.5626, 2.625)
    step(2.5, 4.5624, 2.625, True)
    step(2.5, 4.625, 2.4876)
    step(2.5, 4.625, 2.4874, True)
    step(2.0124, 4.0, 2.625)
    step(2.0126, 4.0, 2.625, True)
    step(2.5, 4.625, 3.0124)
    step(2.5, 4.625, 3.0126, True)
    for x, z in [(6.5, 2.625), (6.5, 6.375), (6.625, 10.5), (6.375, 14.5)]:
        underside = 4.5125 if z == 10.5 else 4.6375
        step(x, 4., z)
        step(x, underside - .0001, z)
        step(x, underside + .0001, z, True)
