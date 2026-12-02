# Compatibility evidence

| Behavior | Status | Evidence |
| --- | --- | --- |
| Protocol 29 ping and login layouts | Reference verified | Official 1.2.5 server, loopback, isolated offline test world. FE returned FF and the string Reference§0§20. The peer received a 02 challenge and a 01 login followed by 06 spawn, CA abilities and 04 time. |
| Ely.by session lookup | Negative case verified | HTTPS request for an unjoined test challenge returned 200 and NO. |
| Genuine client and successful live Ely.by join | Unverified | Requires a configured client and its own valid session. |
| Player/world parity and administration | Planned | See the roadmap. |

Reference distribution SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336` matched the [official version metadata](https://piston-meta.mojang.com/v1/packages/5158765caf1ca14958cb6c45d52c8e09ed9b046c/1.2.5.json). The binary and generated world are outside this repository.
