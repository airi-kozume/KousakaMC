# Signs across a chunk boundary

Two protocol 29 clients placed and read four signs on an isolated original 1.2.5 server. The post at (15,4,9) supported a standing sign (63:8) and an east-facing sign (68:5). A further wall sign hung on the wall sign. The fourth was independent. The peers compared all four lines delivered by packet 0x82 on placement and after restart. Breaking the fence in Creative removed the three dependent signs and produced three separate sign items. After another restart only the fourth text remained.

The original server also passed the removal and restart trials on an export written by Rust. Each observer saw matching item entity IDs, positions and stacks. To repeat with fresh output paths, set JAR to your original server and run

```sh
out=$(mktemp -d)
python3 tests/reference_gameplay.py "$JAR" --signs write --export-signs "$out/java"
KOUSAKA_QA_SIGN_EXPORT="$out/rust" cargo test --locked interop_tests::signs::
for source in java rust; do
    python3 tests/reference_gameplay.py "$JAR" --signs remove --sign-world "$out/$source" --export-signs "$out/$source-removed"
    python3 tests/reference_gameplay.py "$JAR" --signs check --sign-world "$out/$source-removed"
done
```

The Rust test uses Survival, exercises rejected placement on a torch, checks consumption, mines the fence with a diamond axe, compares the three drops regardless of chunk order, and mines the independent sign after a second restart. The test inserts an unknown long tag on that sign between sessions and checks that Rust retained it following edits in the same chunk.

Separate original-server trials accepted standing and side signs on both fences, glass, panes, iron bars, bottom slabs, oak stairs, leaves, ice, glowstone, cobwebs, pressure plates and signs. Torches, track, flowers, saplings and snow layers failed placement. Breaking a standing sign in Survival produced item 323 after approximately 0.20 seconds with a diamond axe and 1.50 seconds with a diamond pickaxe or cobblestone in hand.

Coverage is limited to sampled supports and ordinary block changes. Piston detachment, all possible block combinations, preservation of custom fields through a Java save and genuine client rendering remain unverified.
