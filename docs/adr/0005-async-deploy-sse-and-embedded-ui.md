---
status: accepted
---

# Deploys answer at once and report progress over SSE; the UI is embedded in the binary

A Deployment takes from under a second to minutes (pull up to 300 s, Ready up to 60 s, draining up to 30 s). The admin UI must show each step as it happens.

- `POST /apps/{host}/deploy` starts the Deployment in its own task and answers `202 {"id"}` at once. A second one while it runs gets `409`.
- Progress goes out as Server-Sent Events on `GET /events` from one `tokio::sync::broadcast` channel.
- `?wait=true` keeps the old behaviour (answer with the result) for `bench.sh` and CI.
- The UI (Vite + React) is built to `ui/dist` and copied into the release binary with `rust-embed`; debug builds read it from disk.

## Considered Options

- **Keep the blocking call and poll `/deployments`**: simpler server, but a slow page, and a held-open HTTP request for minutes.
- **WebSocket**: two-way, but the data only flows server → browser; SSE is plain HTTP, reconnects by itself, and needs no extra crate on either side.
- **Queue deploys instead of 409**: hides the conflict from the user and needs a queue; one admin can just retry.
- **Serve the UI from a separate web server or a Docker container**: two things to deploy and version; the embedded UI always matches the API it was built with, and the product stays one file.

## Consequences

- The deploy lock belongs to the task, not the request: a disconnected client cannot let a second deploy start.
- SSE listeners only see events after they connect; past results come from `GET /deployments`.
- `npm run build` must run before `cargo build --release`; `build.rs` makes cargo notice a new `ui/dist`.
- Scripts that expect the result must add `?wait=true`.
