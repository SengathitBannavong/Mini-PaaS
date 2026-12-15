# Mini PaaS documentation

Start with the [project README](../README.md) (what it is, how to run it), then [ARCHITECTURE.md](../ARCHITECTURE.md) (how it fits together).

| Document | For |
|---|---|
| [modules.md](modules.md) | which file does what |
| [algorithms.md](algorithms.md) | routing, load balancing, health checks, deploy, draining, SSE |
| [api.md](api.md) | every endpoint, body and status code |
| [cli.md](cli.md) | the `minipaas` command line |
| [security.md](security.md) | API key, password, sessions, app secrets, known gaps |
| [configuration.md](configuration.md) | environment variables, ports, files |
| [development.md](development.md) | setup, tests, conventions, commits |
| [benchmarking.md](benchmarking.md) | load tests and the Version-switch experiment |
| [databases.md](databases.md) | using a database with an App |
| [CONTEXT.md](CONTEXT.md) | the project's words (App, Version, Replica, …) |
| [proposal.md](proposal.md) | goals, scope, evaluation plan ([Vietnamese original](proposal.vi.md)) |

## Decisions (ADR)

| ADR | Decision |
|---|---|
| [0001](adr/0001-router-and-control-plane-in-one-process.md) | Router and control plane in one process |
| [0002](adr/0002-route-to-container-ip-on-bridge.md) | Route to the container IP on Docker's `bridge` network |
| [0003](adr/0003-docker-labels-are-the-source-of-truth.md) | Docker labels are the source of truth; SQLite keeps history |
| [0004](adr/0004-session-cookie-plus-api-key.md) | Browser session cookie + API key, no JWT |
| [0005](adr/0005-async-deploy-sse-and-embedded-ui.md) | Async deploy with SSE progress; UI embedded in the binary |
| [0006](adr/0006-app-env-kept-in-docker.md) | App env kept in Docker between deploys, not in SQLite |

## Post-mortems

Engineering record of bugs that were found and fixed: cause, fix, how it slipped through.

| Date | Bug |
|---|---|
| 2026-12-02 | [A deploy of an untagged image pulls every tag of the repository](postmortems/2026-12-02-untagged-image-pulls-every-tag.md) (#39) |

## Keeping docs true

A behaviour change updates its doc in the same commit; numbers are copied from the code ([Constants](algorithms.md#constants)); a new design decision gets the next ADR.
