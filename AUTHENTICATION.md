# Legacy Ely.by sessions

1. The client sends its username and destination in the handshake. The server replies with a fresh hexadecimal challenge for that connection.
2. The Ely.by-configured client calls HTTPS GET `https://authserver.ely.by/session/legacy/join` with `user`, `sessionId` and `serverId`. Ely.by returns plain `OK` on success. The launcher session stays with the client.
3. The client sends protocol 29 login. The server checks the version and the exact handshake spelling, then calls HTTPS GET `https://authserver.ely.by/session/legacy/hasJoined` with `user` and the same `serverId`. Only HTTP 200 and the plain body `YES` prove the join. A plain `NO` denies it. Network and service failures close the login.
4. Local bans, whitelist, name occupancy and capacity govern admission. Provider verification alone conveys no operator privileges.

The legacy success body contains no UUID. The local identity key is the provider plus the ASCII case-folded verified name. Renames and reassigned names need operator review, especially before reusing permissions. There is no automatic cross-provider identity migration.

Ely.by’s guide includes an older HTTP patching example. The production verifier uses the documented HTTPS authority. The April 2012 game socket itself carries plaintext. [Provider documentation](https://docs.ely.by/en/minecraft-auth.html) · [Legacy controller](https://github.com/elyby/accounts/blob/8a4245fbbd3f23c04ac1526ac16254b11a6934e9/api/modules/session/controllers/SessionController.php) · [Provider contract tests](https://github.com/elyby/accounts/blob/8a4245fbbd3f23c04ac1526ac16254b11a6934e9/api/tests/functional/sessionserver/HasJoinedLegacyCest.php)

## Provider interface

`auth::Provider::verify(name, challenge)` returns an asynchronous `Result<bool>`. True verifies that exact session, false denies it, and a provider error terminates login with a service-unavailable message. The production entry point constructs the Ely.by provider and enforces HTTPS, a request deadline, disabled redirects and an exact bounded response. Test providers exist only in test builds. A future provider must select its own player-record namespace before using persistent identities.

The challenge is a signed 64-bit value from the OS random source in the format observed on the 1.2.5 reference server. During a live Windows client test, Ely.by verified the session and the server admitted the player. [Wire-format observations](PROTOCOL.md) · [Test evidence](COMPATIBILITY.md)
