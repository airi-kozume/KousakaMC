# Lily pads on source water

Run `cargo test --locked interop_tests::lilies` and `python3 tests/reference_gameplay.py "$JAR" --lilies`. JAR is the operator's original Minecraft 1.2.5 server. Each uses independent network players. The Java probe starts a temporary flat world and builds the water feature with a bucket. Kousaka starts a disposable course across X=16.

Two full Java runs showed the following behavior.

* Aimed use over dry ground or shallow flowing water failed. Source water accepted the pad. An occupied space blocked another placement and a bucket aimed through the pad could not remove the supporting water. Survival spent one from a stack of three. Starting a dig broke the pad and yielded one item 111.
* Both players saw a pad drop even when a Creative player replaced its water with stone. A block click on ice failed.
* While the course lay inside protected spawn, the second player's direct click and aimed use both failed. Granting operator status to that player made the next aimed use succeed. The Java probe only runs this step if the course is within 16 blocks of spawn on both horizontal axes. Both recorded runs met this condition.
* A synthetic direct block click on settled water ID 9 with level 1 placed a pad. Adding stone above it removed the pad and yielded one item. The normal aimed interaction skipped this water. A separate timing trial immediately after pouring a bucket showed direct use rejected and aimed use accepted on ID 8 with level 0.

Rust tests also check the pad, its inventory cost and the supporting water after a clean restart. Existing lily pad collision tests cover the independent boat interaction. Natural placement during terrain generation, random revalidation of unsupported pads and graphical client behavior remain unverified.
