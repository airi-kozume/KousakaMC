# Occupied vehicle removal

Use the original server JAR and an empty temporary directory.

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_VEHICLE_EXITS="$OUT" cargo test --locked dismount_and_removal
for course in "$OUT"/*; do
  python3 tests/reference_gameplay.py "$JAR" --vehicle-exit "$course"
done
```

Two independent Creative clients observe an occupied boat or passenger
cart supported by a single block at (2, 7, 2). The driver mounts, gets off
normally, then remounts. In six trials the rider breaks the support, dropping
the vehicle onto a hazard. In the two grass trials the observer destroys
the occupied vehicle in place.

On the original and Kousaka the rider receives 0x27 with mount -1 and a
0x0D correction before the vehicle disappears via 0x1D. Only the rider
receives 0x27. The observer sees the rider flag switch on and off. All
corrections below use the vehicle center X 2.5, Z 2.5.

| Exit | Boat feet Y | Passenger cart feet Y |
|---|---:|---:|
| Manual | 8.6 | 8.7 |
| Observer breaks vehicle | 8.6 | 8.7 |
| Fire | 4.6 | 4.7 |
| Lava | 4.07732315 | 3.7 |
| Cactus | 5.5375 | 5.6375 |

The regression failed on the earlier Rust server because destroy arrived
first. Its fallback position also retained a boat's horizontal seat offset.
The vehicle update now carries the final exit position through removal.
The tests compare each correction within 0.00001 blocks, check eye height
and see one removal per player. The observer's exact packet intervals, a
fall through the void and genuine-client camera behavior remain unverified.

## Portal contact while riding

```sh
OUT=$(mktemp -d)
KOUSAKA_QA_VEHICLE_PORTALS="$OUT" cargo test --locked occupied_mounts
for course in "$OUT"/*; do
  python3 tests/reference_gameplay.py "$JAR" --vehicle-portal "$course"
done
```

A boat or passenger cart starts inside a lit Nether frame or on two native
End portal tiles. A player boards, echoes an in-portal position, then sends
stationary vehicle inputs. The observer checks the rider flag. Neither
player changes dimension while the driver stays seated. The same driver
then dismounts inside the portal. The original server sent the dimension
change after these intervals.

| Vehicle | Seated inside Nether portal | Nether after dismount | End after dismount |
|---|---:|---:|---:|
| Boat | 5.2 s | 4.04 s | 0.05 s |
| Cart | 5.2 s | 4.05 s | 0.05 s |

The earlier Rust Nether timer counted seated contact and sent 0x09 before
the boat rider got off. Both vehicle cases now wait for a fresh interval
on foot. The End checks passed on the earlier Rust server too. Each Rust
scenario also rejoins the observer after restart and verifies the original
vehicle remains at its Overworld coordinates. These trials cover stationary
vehicles, without testing graphic effects or exact arrival orientation.
