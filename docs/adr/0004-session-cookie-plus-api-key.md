---
status: accepted
---

# Browser session cookie for the admin, API key for scripts; no JWT

The control plane can run any image on the host, so every call needs auth. Two kinds of clients call it: the admin UI in a browser, and scripts (curl, CI, `bench.sh`).

- **Scripts** send `Authorization: Bearer <MINIPAAS_API_KEY>`. The key is at least 32 characters and compared in constant time.
- **The browser** logs in once with the admin password (argon2id hash in `MINIPAAS_ADMIN_HASH`) and gets a random session token in an `HttpOnly; SameSite=Strict` cookie, valid 8 h. Sessions are a map in memory.
- `require_auth` accepts either.

The API key must not go into the browser: anything in page JavaScript can be read by any script on the page. A cookie the page cannot read, which the browser only sends to our own origin, avoids both XSS token theft and CSRF without extra code.

## Considered Options

- **API key only, typed into the UI**: the key would live in `localStorage`, readable by any injected script, and one secret would serve both people and machines.
- **JWT**: stateless, but logout and expiry before the end need a deny-list anyway, it adds a signing secret and a crate, and there is one server, so there is nothing to share state with.
- **Sessions in SQLite**: survive a restart, but cost a table and cleanup for one admin who can simply log in again.

## Consequences

- A restart logs the admin out (`ponytail:` comment in `auth.rs` names the upgrade: persist sessions in SQLite).
- Several sessions may exist at once; logout ends only its own.
- Without `MINIPAAS_ADMIN_HASH` the UI cannot log in; scripts still work.
- The cookie has no `Secure` flag until there is TLS.
