---
order: 6
---

# Public URL with Cloudflare Tunnel

Put your Apps on a public HTTPS address without opening a port, with `cloudflared` in front of the Router.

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

## The admin UI

Keep port 3001 off the tunnel and reach it locally or with `ssh -L 3001:127.0.0.1:3001 <host>`. If you add a hostname for it, put [Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/applications/) in front, so the admin password is not the only gate.

## Limits

- TLS ends at Cloudflare: Cloudflare sees the decrypted traffic. The hop from `cloudflared` to minipaas is plain HTTP on localhost.
- The session cookie has no `Secure` flag yet ([security](../concepts/security.md)).
- Apps are reachable only while Cloudflare and `cloudflared` are up.

## Next steps

- [Security](../concepts/security.md): what the API key and the admin password protect
- [Releasing](./releasing.md): publish a binary for other hosts
