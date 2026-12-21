---
order: 6
---

# Public URL and HTTPS

Put your Apps on a public HTTPS address with Cloudflare Tunnel (no open port) or with Caddy (your own public IP) in front of the Router.

```text
Browser --HTTPS--> Cloudflare --tunnel (outbound)--> cloudflared --HTTP--> 127.0.0.1:3000 (Router)
```

Cloudflare holds the certificate, so minipaas needs no TLS of its own. `cloudflared` dials out to Cloudflare, so the host needs no public IP and no open port.

## Prerequisites

- `minipaas` running, see [Installation](./installation.md).
- `cloudflared` installed ([downloads](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/)).
- For a named tunnel: a domain whose DNS is on Cloudflare.

## Try it with a quick tunnel

No account needed. You get one random hostname, so this serves one App.

```sh
cloudflared tunnel --url http://127.0.0.1:3000
# prints https://<random-words>.trycloudflare.com
minipaas deploy <random-words>.trycloudflare.com traefik/whoami:latest --port 80
curl https://<random-words>.trycloudflare.com/
```

`traefik/whoami` echoes the request: its `Host:` line must be the public hostname, because the Router picks the Route by `Host`. Cloudflare documents that quick tunnels do not support Server-Sent Events, so use a named tunnel for the admin UI.

## Serve many Apps with a named tunnel

```sh
cloudflared tunnel login
cloudflared tunnel create minipaas        # writes ~/.cloudflared/<UUID>.json: a secret, never commit it
cloudflared tunnel route dns minipaas '*.example.com'
```

```yaml [~/.cloudflared/config.yml]
tunnel: minipaas
credentials-file: /home/<you>/.cloudflared/<UUID>.json
ingress:
  - hostname: "*.example.com"
    service: http://127.0.0.1:3000
  - service: http_status:404
```

```sh
cloudflared tunnel ingress validate
cloudflared tunnel run minipaas
minipaas deploy whoami.example.com traefik/whoami:latest --port 80
```

Do not set `httpHostHeader` in the ingress rules: it rewrites `Host` on every request and the Router then finds no Route. To keep the tunnel up after a reboot, run `sudo cloudflared service install`.

## Or use Caddy on a public IP

When the host has a public IP and ports 80 and 443 open, [Caddy](https://caddyserver.com/docs/install) can terminate TLS itself. It gets and renews a Let's Encrypt certificate for each hostname and passes `Host` through unchanged.

```text [/etc/caddy/Caddyfile]
whoami.example.com, shop.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

```sh
sudo systemctl reload caddy
minipaas deploy whoami.example.com traefik/whoami:latest --port 80
```

- Point each hostname's DNS `A` record at the host first: Let's Encrypt checks it before it issues the certificate.
- Every new App needs its hostname in the Caddyfile and a reload. A wildcard (`*.example.com`) needs a DNS challenge, which needs a Caddy build with your DNS provider's plugin.
- TLS ends at Caddy on the same host, so no third party sees the traffic. Ports 80 and 443 are open to the internet.

## The admin UI

Keep port 3001 off the tunnel and reach it locally or with `ssh -L 3001:127.0.0.1:3001 <host>`. If you add a hostname for it, put [Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/applications/) in front, so the admin password is not the only gate.

## Limits

- With the tunnel, TLS ends at Cloudflare: Cloudflare sees the decrypted traffic. The hop from `cloudflared` to minipaas is plain HTTP on localhost.
- The session cookie has no `Secure` flag yet ([security](../concepts/security.md)).
- Apps are reachable only while Cloudflare and `cloudflared` are up.

## Next steps

- [Security](../concepts/security.md): what the API key and the admin password protect
- [Releasing](./releasing.md): publish a binary for other hosts
