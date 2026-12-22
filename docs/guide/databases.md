---
order: 4
---

# Databases and other non-HTTP services

minipaas deploys **stateless HTTP apps** only. A database cannot be one of its Apps:

| What minipaas does | Why a database breaks |
|---|---|
| Routes by the HTTP `Host` header (`:3000`) | postgres, mysql, redis speak their own protocols; there is no `Host` to route by |
| A Replica is Ready only on HTTP `2xx` at the health path | a database never answers HTTP, so the deploy fails at `waiting_ready` |
| Containers have no volumes | data is lost with the container |
| Every deploy starts new containers and **removes the old ones** | the data goes with them; sharing one volume would let two database servers write the same files at once and corrupt them |

Real PaaS split it the same way: apps go through the deploy pipeline, databases are separate managed services.

## Run the database next to minipaas

```sh
docker volume create pgdata
docker run -d --name db --restart unless-stopped \
  -v pgdata:/var/lib/postgresql/data \
  -e POSTGRES_PASSWORD='change-me' \
  -p 172.17.0.1:5432:5432 \
  postgres:17
```

- The volume keeps the data across restarts and upgrades of the container.
- `-p 172.17.0.1:5432:5432` publishes the port only on the Docker bridge gateway: containers can reach it, the outside network cannot.
- `172.17.0.1` is the host's address on the default `bridge`; check yours with the command below.
- Do not give it a `minipaas.host` label: minipaas would treat it as an App and remove it at start-up.

```sh
docker network inspect bridge -f '{{(index .IPAM.Config 0).Gateway}}'
```

## Point the App at it

Deploy the App with the address as env. It is kept for later deploys ([ADR 0006](../adr/0006-app-env-kept-in-docker.md)):

```sh
curl -X POST "http://127.0.0.1:3001/apps/api.localhost/deploy" \
     -H "Authorization: Bearer $MINIPAAS_API_KEY" -H 'Content-Type: application/json' \
     -d '{"image":"myorg/api:1.4","env":{"DATABASE_URL":"postgres://postgres:change-me@172.17.0.1:5432/postgres"}}'
```

In the admin UI: open the deploy page and add `DATABASE_URL=postgres://…` as an environment variable.

## Schema changes

A blue-green switch runs the old and the new Version at the same time for up to 30 s (draining). A migration must keep the schema usable by both: add columns and tables first, remove them in a later deploy.
