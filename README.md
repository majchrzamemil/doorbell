# doorbell

## doorbell (Raspberry Pi server)

Checks IR breakbeam sensor on GPIO 23 and sends a message on a WebSocket.

Endpoints:
- `/doorbell` — WebSocket endpoint for clients.
- `/health` — JSON health/status:
  ```json
  {"ws_clients": 1, "last_ring": "2026-12-26T13:00:00+01:00"}
  ```
  `last_ring` is Warsaw local time (RFC 3339) or `null` before the first ring.

Build for the 64-bit Raspberry Pi:
```bash
rustup target add aarch64-unknown-linux-musl
make build-doorbell
```

On NixOS (local build):
```bash
nix-shell --run 'cargo build --workspace'
```

Deploy the binary + systemd unit to the Pi (SSH alias `doorbell`, user `emil`):
```bash
make deploy-doorbell
# overrides:
# make deploy-doorbell IP=<pi-ip> PI_USER=emil
```
The service runs as `emil` with supplementary group `gpio`; verify the user can
access `/dev/gpiochip*`.

## client (Linux Mint x86_64)

Connects to the server and plays a sound on a ring. Reconnects forever with
capped exponential backoff.

Environment variables:
- `DOORBELL_URL` — WebSocket URL; put the real value in
  `~/.config/doorbell-client.env` (not committed), e.g.
  `DOORBELL_URL=ws://<pi-ip>:3000/doorbell`; code default is
  `ws://doorbell.local:3000/doorbell`
- `DOORBELL_SOUND` — MP3 path, default `./client/doorbell-223669.mp3`

Build and install as a systemd user service on the Mint machine:
```bash
make install-client
```
This installs:
- `~/.local/bin/doorbell-client`
- `~/.local/share/doorbell-client/doorbell-223669.mp3`
- `~/.config/systemd/user/doorbell-client.service`

The user service starts when the Mint user session starts, so it has access to
the audio session. Enable auto-login if the client machine must start without
someone logging in.
