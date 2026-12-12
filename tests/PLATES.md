# Pressure plate and floor component checks

Run with a local copy of the 1.2.5 dedicated server in JAR.

```sh
python3 tests/reference_gameplay.py "$JAR" --torch-support plates
for plate in 70 72; do
    for mode in load plate pull-plate; do
        python3 tests/reference_gameplay.py "$JAR" --at 15 4 8 --piston "$mode" --piston-load "$plate"
    done
done
cargo test --locked interop_tests::plates::
```

Two Creative clients measured the following placements and the resulting single-item drops when the supporting block was mined. The Rust trial uses Survival, checks consumption after a restart and compares both observers' drop entity IDs and coordinates.

| Support | Stone and wooden plates | Dust | Repeater |
| --- | --- | --- | --- |
| Stone | Yes | Yes | Yes |
| Wooden fence | Yes | No | No |
| Nether brick fence | No | No | No |
| Glowstone | No | Yes | No |
| TNT | No | No | No |

In additional original trials both plates and dust failed placement on upper slabs and inverted stairs. Direct Survival mining (use `--enchanted-tool TOOL 0 0 BLOCK`) yielded a stone plate after about 0.15 seconds with a diamond pickaxe. Cobblestone in hand took 2.52 seconds and yielded nothing. A wooden plate returned itself after 0.11 seconds with a diamond axe and 0.76 seconds with cobblestone. Rust retains tick-based speeds and the direct stone pickaxe requirement.

Both kinds of plate dropped on the original when pushed directly, when the wool underneath was pushed and when it was pulled back. Rust peers tested a direct push on stone, pushed support under stone and sticky pull under wood, across a chunk seam. They checked the drops and restarted to inspect the piston, payload and plate locations. Direct and indirect breaks follow separate rules. Existing activation timers and entity triggers remain unchanged.

This covers horizontal piston motion with a single payload. Vertical and multi-block cases, all alternate supports and genuine client rendering remain unverified.
