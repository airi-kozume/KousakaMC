# Fence gates and trapdoors

Run `python3 tests/reference_gameplay.py "$JAR" --gates` on the original dedicated server. The two protocol players observed the same metadata through four rotations, four side attachments and two redstone cycles. Gates placed at yaw 0, 90, 180 and 270 had directions 0 through 3. Opening from the opposite direction reversed their facing and set bit 4. Closing retained the reversed direction. Digging out the floor did not detach a gate.

Trapdoors mounted on faces 2 through 5 had metadata 0 through 3. Opening added four. A floor attachment failed. Removing the supporting post removed the trapdoors. A lever switched a gate from 1 to 5 and back and an adjacent trapdoor from 3 to 7 and back.

Run `cargo test --locked -- interop_tests::gates::`. Two players take turns opening and closing gates and revisit the undercut gates. In a second session they check both hinges under one lever, reopen the powered assembly and recover the trapdoor across a chunk seam when its post breaks. Support on unusual materials, power already applied during placement, exact collision and genuine-client sound remain open.
