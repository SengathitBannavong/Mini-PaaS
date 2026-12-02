# Mini PaaS documentation

Start with the [project README](../README.md) (what it is, how to run it), then [ARCHITECTURE.md](../ARCHITECTURE.md) (how it fits together).

## For developers

| Document | Read it to … |
|---|---|
| [ARCHITECTURE.md](../ARCHITECTURE.md) | understand the parts, the request path, the deploy flow and the invariants |
| [modules.md](modules.md) | find which file does what: every module, its types and functions |
| [algorithms.md](algorithms.md) | see how load balancing, health checks, draining, the deploy lock and SSE work |
| [api.md](api.md) | call the control plane: every endpoint, request, response and status code |
| [security.md](security.md) | understand the API key, password hashing, sessions and what is not protected |
| [configuration.md](configuration.md) | set environment variables, ports, files and the `.env` file |
| [development.md](development.md) | set up, run in dev mode, test, change the UI, follow the conventions |
| [benchmarking.md](benchmarking.md) | run the load tests and the Version-switch experiment |

## Background

| Document | Read it to … |
|---|---|
| [CONTEXT.md](CONTEXT.md) | use the project's words (App, Version, Replica, Route, Draining, …) exactly |
| [adr/](adr/) | see why key decisions were made |
| [proposal.md](proposal.md) | read the goals, scope and evaluation plan ([Vietnamese original](proposal.vi.md)) |

## Decisions (ADR)

| ADR | Decision |
|---|---|
| [0001](adr/0001-router-and-control-plane-in-one-process.md) | Router and control plane in one process |
| [0002](adr/0002-route-to-container-ip-on-bridge.md) | Route to the container IP on Docker's `bridge` network |
| [0003](adr/0003-docker-labels-are-the-source-of-truth.md) | Docker labels are the source of truth; SQLite keeps history |
| [0004](adr/0004-session-cookie-plus-api-key.md) | Browser session cookie + API key, no JWT |
| [0005](adr/0005-async-deploy-sse-and-embedded-ui.md) | Async deploy with SSE progress; UI embedded in the binary |

## Post-mortems

Engineering record of bugs that were found and fixed: cause, fix, how it slipped through.

| Date | Bug |
|---|---|
| 2026-12-02 | [A deploy of an untagged image pulls every tag of the repository](postmortems/2026-12-02-untagged-image-pulls-every-tag.md) (#39) |

## Keeping docs true

- A change to behaviour updates the matching doc in the same commit.
- Numbers (timeouts, intervals, limits) are copied from the code; [algorithms.md](algorithms.md#constants) lists where each one lives.
- A new design decision gets an ADR: copy the format of an existing one, next number.
