# Pistons acting on occupied and parked vehicles

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_ACTUATORS="$OUT/yard" cargo test --locked actuators_move
python3 tests/reference_gameplay.py "$JAR" --piston vehicles --piston-world "$OUT/yard" --at 12 4 8
```

Four sticky pistons start unpowered in a fresh yard. The mechanic operates each lever twice. The second player rides the two horizontal targets and watches the two upward lifts from the ground. Each player sees the extension and the retraction. Both original-server trials gave the same settled packet 0x17 positions to a new observer.

| Target | Position before extension | Position after retraction |
| --- | --- | --- |
| Occupied minecart | 15.5, 4.35, 2.5 | 16.625, 4.35, 2.5 |
| Occupied boat | 15.75, 4.3, 6.5 | 16.875, 4.3, 6.5 |
| Parked minecart | 15.5, 4.35, 10.5 | 15.5, 4.35, 10.5 |
| Parked boat | 15.5, 4.3, 14.5 | 15.5, 4.3, 14.5 |

Displayed heights are nominal physical centers. The late observer checks the packed Y values 139 and 137. Early Java viewers sometimes retained slightly different packed heights after the first landing. For these players the vertical comparison uses the displacement from their own settled reading. In one original run a horizontal cart moved through packed X values 496, 514 and 532. The horizontal targets and their passengers crossed the chunk boundary without steering. Both parked targets rose one block, rested on the extended plate and returned to the floor.

Before the change Kousaka extended the head through the stationary cart. The regression checks two occupied crossings, dismounts, both lifts, a late viewer and a fresh observer after a clean Rust restart. All four vehicles retain their expected positions and kinds. The yard uses ordinary empty carts off track. Loaded freight, rail displacement, moving vehicles and graphical-client motion remain separate comparisons.
