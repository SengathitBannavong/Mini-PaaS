---
status: accepted
---

# An App's env is kept in Docker between deploys, not in SQLite

Images often need environment variables (`DATABASE_URL`, passwords, tokens). Typing them again on every deploy is error-prone: a forgotten variable makes the new Version fail its health check. minipaas must remember them, and they are usually secrets.

- `env` in the deploy request holds **changes**: `"value"` sets a variable, `null` removes it, every other variable is copied from the serving Version. Omitted = keep everything. The UI edits one variable at a time without ever reading values.
- Only the **names** are recorded by minipaas, in the container label `minipaas.env_keys`. The values exist only in the container config Docker already keeps (`docker inspect`).
- A deploy without `env` reads the names from the newest running container, copies exactly those variables from its config to green, and labels green the same way. The variables that came from the image (`PATH`, …) are not copied.

## Considered Options

- **Not remembered** (the first version, `d64c131`): nothing stored, but every deploy has to repeat every secret.
- **A table in SQLite**: survives the containers, but writes every secret a second time, in plain text, into `minipaas.db` (readable by the user who runs minipaas, copied by every backup of the project folder), and needs its own clean-up when an App is removed.
- **Encrypted in SQLite**: the key has to live next to the database, so it protects little and adds key management.

## Consequences

- No new copy of a secret: whoever could read it before (Docker access = root on the host) is still the only one who can.
- Follows [ADR 0003](./0003-docker-labels-are-the-source-of-truth.md): what runs is described by Docker labels, not by the database; a restart of minipaas changes nothing.
- The env lives and dies with the App's containers. `DELETE /apps/{host}`, or removing the containers by hand, forgets it; the next deploy of that host starts without env.
- Green gets the env before blue is removed, so it passes from Version to Version; a failed deploy does not touch blue.
- The API and the UI can show the names, never the values; a value can be replaced but not read back.
