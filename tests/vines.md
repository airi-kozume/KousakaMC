# Vine attachments and harvesting

Run `python3 tests/reference_gameplay.py "$JAR" --vines` and `cargo test --locked -- vines_`.

The original server returned metadata 1, 4, 8 and 2 for clicks on faces 2 through 5. Another wall click replaced 4 with 8. Stone and leaves supported vines. Glass, bottom slabs and direct placement on floor or ceiling did not. Removing the lower backing left a face hanging from the matching face above. Cutting that upper vine released the hanging one. In Survival, shears yielded one vine and a bare hand yielded none. Both removals took about 0.30 seconds after immediate dig start and finish.

Rust protocol players exercise all four wall faces, a second click, support loss, harvesting, inventory and tool wear across restart. An imported two-face fixture at X=16 verifies a matching face overhead can carry a strand through reload, then one face falls away while the other remains attached. That exact imported combination still needs a Java comparison. Random growth and full support material coverage remain open.
