# Attachments on piston payloads

All scenarios here use the original 1.2.5 server as a black box and paired protocol 29 clients in disposable worlds. The piston at (15,4,8) faces east, crossing the chunk boundary. A wall mount faces north. The ordinary extension pushes a wool block east. In a separate sticky trial the players mount an item on the extended payload, then retract the piston.

```sh
for mode in mounted pull-mounted; do
    for pair in 323-2 50-1 69-2 77-2 65-2 96-2 331-1 356-1 323-1 69-1 76-2 50-2; do
        python3 tests/reference_gameplay.py "$JAR" --at 15 4 8 --piston "$mode" \
            --piston-load "${pair%-*}" --piston-load-meta "${pair#*-}"
    done
done
for meta in 0 2; do
    python3 tests/reference_gameplay.py "$JAR" --at 15 4 8 --piston load --piston-load 323 --piston-load-meta "$meta"
done
cargo test --locked interop_tests::piston_mounts::
```

Both Java observers saw ordinary torches and levers on top and on the wall, plus a wall button, ladder, trapdoor, redstone wall torch, dust and repeater, detach with one matching item apiece on either push or pull. Standing and wall signs stayed attached during extension and dropped when retraction left air underneath or behind them. Signs directly in the way blocked extension. There was no piston block action and no sign drop. A third client still saw the sign.

The Rust clients also check two simultaneous fittings, independent drop positions and entity IDs, and a sign chain. A written sign first blocks the piston. The builders remove the sign and replace it with wool supporting a standing sign and two wall signs. Both peers read the text on all three before extending, restart, verify the head and text, then retract and count three individual sign items. Another restart checks the empty tile list as observed by a returning client.

These are horizontal single-payload tests. Exact packet timing, interrupted motion, vertical pushes, other plant and rail attachments, and genuine client visuals are outside the comparison.
