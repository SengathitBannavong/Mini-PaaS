---
order: 7
---

# Releasing

Publish a new version: a git tag makes GitHub Actions build the binary and attach it to a GitHub Release.

## Publish a version

```sh
git tag v0.2.0
git push origin v0.2.0
```

`.github/workflows/release.yml` then runs on `ubuntu-22.04`:

1. builds the admin UI (`npm ci && npm run build` in `minipaas/ui`);
2. builds `minipaas` with `cargo build --release --locked`, which embeds the UI;
3. packs `minipaas`, `minipaas.service` and `LICENSE` into `minipaas-<tag>-linux-x86_64.tar.gz` and writes `SHA256SUMS`;
4. creates the Release with generated notes.

Watch it with `gh run watch`. Users install it as in [Installation](./installation.md).

## Why ubuntu-22.04

A binary needs the glibc it was built against or newer. Building on the oldest supported runner lets the binary run on more distros (glibc 2.34+).

## Docker image

`minipaas/Dockerfile.release` builds the same binary into an image, for hosts that prefer Docker. The workflow does not publish it; build it locally:

```sh
cd minipaas && docker build -f Dockerfile.release -t minipaas:0.2.0 .
```

## Next steps

- [Installation](./installation.md): install a release with systemd
- [Public URL](./public-url.md): serve Apps over HTTPS
