---
order: 3
---

# Images and registries

Which images minipaas can deploy, and how to get your own image to it.

minipaas asks Docker to pull the image before every deploy and runs it by digest, so the image must be in a registry that Docker can pull from **without logging in**.

## What works

| Image | Works | Example |
|---|---|---|
| Public, Docker Hub | yes | `traefik/whoami:latest`, `nginx` (no tag means `:latest`) |
| Public, other registry | yes | `ghcr.io/<user>/app:v1`, `quay.io/<org>/app:v1`, `public.ecr.aws/<alias>/app:v1` |
| Your own registry | yes | `localhost:5000/app:v1` |
| Pinned by digest | yes | `ghcr.io/<user>/app@sha256:…` (what `minipaas rollback` deploys) |
| Private (needs `docker login`) | no | fails with `error from registry: denied` |
| Built on the host, never pushed | no | fails with `pull access denied for app, repository does not exist` |

minipaas sends no registry credentials, and `docker login` stores them for the `docker` command only: the daemon does not use them for minipaas's pulls.

## Push your image to GitHub's registry

```sh
docker build -t ghcr.io/<user>/app:v1 .
echo "$GITHUB_TOKEN" | docker login ghcr.io -u <user> --password-stdin   # token with write:packages
docker push ghcr.io/<user>/app:v1
```

A new package on ghcr.io is private. Make it public on GitHub (the package page → Package settings → Change visibility), then deploy it:

```sh
minipaas deploy app.example.com ghcr.io/<user>/app:v1
```

## Run a registry on the same host

For images you don't want to publish, run a registry next to minipaas and push to it.

```sh
docker run -d --name registry --restart unless-stopped -p 127.0.0.1:5000:5000 registry:2
docker tag app:v1 localhost:5000/app:v1
docker push localhost:5000/app:v1
minipaas deploy app.localhost localhost:5000/app:v1
```

Docker allows plain HTTP for `localhost` registries only. A registry on another host needs HTTPS, or an `insecure-registries` entry in `/etc/docker/daemon.json`.

## Limits

- No private registries. Supporting them means sending credentials with each pull, a new secret to store and keep out of logs.
- Docker Hub limits anonymous pulls per IP address; many deploys in a short time can hit it.
- The pull has 300 s to finish ([Constants](../reference/constants.md)).

## Next steps

- [Quick start](./quick-start.md): deploy a public image
- [API: Apps](../reference/api-apps.md): the `image` field of a deploy
