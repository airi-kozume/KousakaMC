# Third-party materials

The Rust implementation is original. The wiki.vg archive supplied historical field descriptions. ViaLegacy (GPL-3.0-or-later) and Ely.by’s published server tests supplied interoperability evidence. Neither is linked or vendored. Valence and Pumpkin were reviewed for architectural ideas. Source links are in [protocol notes](PROTOCOL.md), [architecture](ARCHITECTURE.md) and [authentication](AUTHENTICATION.md).

Minecraft is proprietary software. The reference server was run separately for black-box testing. This project supplies no game binaries, textures or client licenses.

Retain applicable license texts and attribution when distributing compiled software.

## Dependency inventory

| Direct crate | Locked version | Declared license | Use |
| --- | --- | --- | --- |
| Tokio | 1.54.1 | MIT | TCP, tasks, time, signals |
| reqwest | 0.12.28 | MIT or Apache-2.0 | HTTPS session lookup, rustls backend |
| getrandom | 0.3.4 | MIT or Apache-2.0 | OS challenge entropy |
| serde | 1.0.229 | MIT or Apache-2.0 | Serialization |
| toml | 0.9.12+spec-1.1.0 | MIT or Apache-2.0 | Configuration |
| fastnbt | 2.6.3 | MIT or Apache-2.0 | NBT and typed arrays |
| fastanvil | 0.32.0 | MIT or Apache-2.0 | Region storage |
| flate2 | 1.1.11 | MIT or Apache-2.0 | gzip and zlib |
| tempfile | 3.27.0 | MIT or Apache-2.0 | Same-directory temporary files and test worlds |
| anyhow | 1.0.105 | MIT or Apache-2.0 | Error handling |

These versions and license expressions come from the package manifests in the locked dependency graph. Run `cargo metadata --locked --format-version 1` to inspect each transitive package, version, license and manifest path. Some packages apply additional terms. Examples include ring (Apache-2.0 AND ISC), Unicode data (Unicode-3.0) and the trust-anchor data in webpki-roots (CDLA-Permissive-2.0). Before a binary release, collect notices for the actual target and enabled feature set from those packages. This source milestone does not publish release archives.
