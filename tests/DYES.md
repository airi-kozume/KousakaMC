# Personal dye crafting

Run `python3 tests/reference_gameplay.py "$JAR" --dyes mix` and `--dyes wool` in separate trials against a local original 1.2.5 server. The runner stages exact ingredients in disposable inventories. A Survival player crafts in the personal grid with ingredients separated diagonally where possible. A second client watches each output in hand. The server confirms output predictions via accepted transactions.

* Sixteen separate white wool and dye pairs gave wool metadata 15 minus the dye value. Both players saw the placed blocks match each resulting color. Red wool and lapis gave no result.
* Twelve dye mixes gave one output dye per occupied ingredient cell. Two gray shades, light blue, cyan, purple, pink, orange, lime and magenta all worked. For example, red with lapis and pink gave three magenta dyes. Two red with bone meal and lapis gave four. The lapis and yellow control gave no result. Exact metadata and permutations are in `reference_dyes.py`.

Run `cargo test --locked interop_tests::dyes::` for equivalent two-player scenarios, including the two controls. The Rust players build their color samples across four chunks, then restart and check block metadata. The second scenario checks the counts and damage of crafted dyes after restart. The workbench uses the same recipe matcher but these trials exercise the personal grid. Genuine client testing remains open.
