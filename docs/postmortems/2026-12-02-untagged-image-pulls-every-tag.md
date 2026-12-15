# Post-mortem: a deploy of an untagged image pulls every tag of the repository

| | |
|---|---|
| Date | 2026-12-02 |
| Issue | [#39](https://github.com/SengathitBannavong/Mini-PaaS/issues/39) |
| Related | [#40](https://github.com/SengathitBannavong/Mini-PaaS/issues/40): the progress log was lost on reload, which hid this bug |
| Component | `minipaas/src/control/docker.rs`, `pull` |
| Status | fixed |

## Summary

A deploy with `image: "postgres"` (no tag) made `docker::pull` ask the Docker Engine to pull **every tag** of the `postgres` repository. The Deployment stayed in `pulling` for 5 minutes until the 300 s pull limit failed it. During that time it held the global deploy lock, so every other deploy got `409`. Fixed by defaulting an image without tag or digest to `:latest` (`docker::with_tag`) before pulling.

## Symptom

From the admin UI: Host `testdb`, Image `postgres`, Replicas 1.

- `POST /apps/testdb/deploy` → `202` at 23:24:51.
- The progress card showed nothing after a reload (#40); the history row stayed in the UI's "running" state with no time.
- Two more deploys at 23:26:00 and 23:27:14 → `409 Conflict` ("another deploy is running").
- SQLite afterwards:

```text
1|testdb|postgres||failed|pull timed out after 300 s|2026-12-02T16:24:51.739Z|2026-12-02T16:29:51.752Z
```

- `docker images postgres` listed many tags (`10`, `10-alpine*`, `10-beta1`, `17`, `18`, …). Which of them this pull added cannot be told from the image list (it shows build dates, not pull dates).

## Root cause

`docker::pull` built the pull request from the user's string as is:

```rust
let opts = CreateImageOptionsBuilder::default().from_image(image).build();
docker.create_image(Some(opts), None, None)
```

This is `POST /images/create?fromImage=postgres` with no `tag`. The Engine API documents `tag` as: *"If empty when pulling an image, this causes all tags for the given image to be pulled."* The `docker pull` CLI hides this by adding `:latest` itself; the API does not.

So `postgres` meant "every tag of postgres": hundreds of images, gigabytes of layers.

## Why it produced the symptom

1. The pull stream does not end until every tag is pulled. `pull` wraps it in `tokio::time::timeout(300 s)`, so after 300 s it returned `pull timed out after 300 s`.
2. `deploy::start` holds `deploy_lock` for the whole Deployment (by design, [Deployments: deploy lock](../concepts/deployments.md)), so the stuck pull blocked every other deploy with `409`.
3. The UI only had live SSE events. After a reload there was no log to show (#40), so the only visible state was "running" for 5 minutes with no detail.

The 300 s limit is what ended it; without it the lock would have been held until the whole repository was downloaded.

## Fix

`docker::with_tag` (in `docker.rs`), called first in `pull`:

```rust
fn with_tag(image: &str) -> String {
    if image.contains('@') || repo_of(image) != image {
        image.to_string()             // has a digest or a tag: unchanged
    } else {
        format!("{image}:latest")     // "postgres" -> "postgres:latest"
    }
}
```

It reuses `repo_of`, which already tells a tag (`app:v1`) from a registry port (`localhost:5000/app`). Every later step (`inspect_image`, digest lookup, container create by digest) sees the same tagged name, so the Version recorded is the digest of `:latest`, exactly what `docker pull postgres` would give.

The fix is at the root: the request sent to the Engine now always names one image. The 300 s timeout stays as the guard for slow or stuck registries.

## How it was found

- The user reported a deploy that "runs forever, never deploys" and the server log (only `202`, then `409`s).
- The SQLite row gave the exact failure: `pull timed out after 300 s` for `image = postgres`, `digest = NULL`, so it never left the pull step.
- `docker images postgres` showed many tags of a repository the user asked for once. That pointed to the pull request, not the network.
- Reading `docker::pull` showed `from_image(image)` with no tag; the Engine API reference confirms the all-tags behaviour for an empty tag.

## Why it slipped through

Workload gap. Every image used so far carried a tag: tests (`traefik/whoami:latest`), the benchmark (`localhost:5000/testapp:v1`/`v2`), the README and the demo script. No test or doc case deployed an image name without a tag. The CLI habit (`docker pull postgres` means `:latest`) made the API's different default easy to miss.

## Validation

- Unit test `docker::tests::with_tag_adds_latest_only_when_no_tag_or_digest`: `postgres` → `postgres:latest`; `localhost:5000/app` → `:latest`; `postgres:17`, `localhost:5000/app:v1`, `…@sha256:…` unchanged.
- Real deploy of `traefik/whoami` (no tag) from the admin UI: pull finished in 2.5 s; `docker images traefik/whoami` showed only `latest` before and after.
- `cargo test`: all tests pass.
- Not retested with `postgres` itself (a full pull of `postgres:latest` was not needed to prove the request shape), nor with an untagged image from a private registry (covered only by the unit test).

## Action items

| What | Tracking |
|---|---|
| Fix + unit test | #39 |
| Keep each Deployment's progress log in SQLite so a long or stuck step is visible after a reload | #40 |
| Remove the extra `postgres` tags from the dev machine (`docker images postgres`, then `docker rmi …` for the unwanted ones) | manual, maintainer |
| Record in the limitations that only HTTP apps can be deployed: `postgres` would fail at `waiting_ready` anyway (no HTTP health check, and `POSTGRES_PASSWORD` cannot be set) | #35 |
