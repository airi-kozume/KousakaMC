# Ladder attachment

Run `python3 tests/reference_gameplay.py "$JAR" --ladder-mount` on a local 1.2.5 dedicated server jar and `cargo test --locked -- ladder` on Rust.

Both Java observers saw metadata equal to each horizontal placement face. Glass and a bottom slab rejected support. Planks and stone accepted it. Clicking the floor beside a wall worked. In a four-wall shaft, removing the selected support after each placement gave faces 2, 3, 4 and 5 in order. Removing one stone post in Creative produced four single ladder items. Sending dig start and finish together gave observer removal delays of 0.623 s with an iron axe and 0.621 s by hand. The model uses 12 ticks for both. Exact packet timing for early finishes remains open.

Rust network players repeat the four-wall test and collect the spawn identities. In Survival five ladders cover one rejected floor click, two rejected supports and four successful walls crossing X=16. Both players verify wall data after restart. A second player mines one ladder and its backing post, giving both players four matching drop identities. A separate unit check covers break ticks.
