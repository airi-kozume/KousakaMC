# Leaf harvest and decay flags

Run paired clients against a disposable original 1.2.5 server and against Rust.

```sh
python3 tests/reference_gameplay.py "$JAR" --leaves harvest
python3 tests/reference_gameplay.py "$JAR" --leaves decay
cargo test --locked -- interop_tests::leaves:: interop_tests::environment::harvest_sow
```

In all eight harvests both Java clients agreed on the item, count, damage, position and entity ID. The builder placed oak, spruce, birch and jungle leaves. Each block carried the player-placed flag 4. Shears returned item 18 with damage 0 through 3. A diamond pickaxe with Silk Touch returned damage 4 through 7. This confirms the existing harvest distinction. Rust Survival players now compare all eight drops and retain the expected inventory and tool wear on restart.

In a separate Java trial a log was removed at (1032,4,1034). The resident watcher saw no immediate leaf metadata changes. New clients saw natural leaves at offsets -4 through 4 gain flag 8, persistent leaves turn from 4 to 12, and leaves supported by other logs go from 2 to 10. Offsets ±5 remained unchanged. Breaking a single leaf marked a diagonally adjacent persistent leaf, leaving one two blocks away untouched. On a later visit supported leaves had begun reverting to 2. Some unsupported flagged leaves disappeared, including ones imported with flag 8. All 15 isolated unmarked leaves and all 15 persistent controls remained. The timing depends on random ticks.

Rust now marks the saved leaf data in the transaction for the log or leaf removal. The test looks across a chunk seam before and after restart and replays seeds 12529 through 12668. It checks three-dimensional corner distances, the persistent flag, four connected leaves on another log, a disconnected marked leaf and an unmarked isolated control. The farm regression now expects flag 12 on the placed leaf near the cut trunk. The pane course's earlier unmarked leaf loss described in [PANES.md](PANES.md) predates this fix.

Checks that encounter unloaded neighbors defer decay. Marking only visits loaded columns. Very large simultaneous edits at the edge of loaded terrain, all light refresh timing, exact Java tick order and genuine client visuals remain unverified.
