# SF-Server (local Shakes & Fidget server)

A clean-room local server for the official Shakes & Fidget web client (client build `32.700`, protocol `2026`). It targets localhost single-user operation with SQLite and only the working core feature set.

## Layout

```text
crates/
  sf-protocol/         wire encoding + macros + crypto + protocol constants
  sf-protocol-macros/  #[derive(WireShape)] / #[derive(WireSection)]
  sf-data/             static catalog values (XP table, portrait parsing, validation)
  sf-domain/           entities, errors, pure rules
  sf-store/            SQLite schema + migrations + repositories
  sf-server/           axum routes, auth/session, commands, poll, webclient
fixtures/client-32.700 official response captures used by contract tests
scripts/               dev cert + fixture extraction + headless smoke test
docs/                  architecture and protocol section notes
```

## Setup

Prerequisites: Rust (edition 2024 toolchain), `mkcert`, and Google Chrome for the browser smoke test.

```sh
scripts/dev-cert.sh        # generates certs/localhost.crt + localhost.key (ignored by git)
cargo run                  # builds and starts HTTPS on https://localhost:6768
```

Then open <https://localhost:6768/> in Chrome. The launcher uses the official Unity build from the CDN and provides only the small JS shims it needs.

## Configuration

`config.toml` is optional; defaults are in `crates/sf-server/src/config.rs`. Fields:

- `bind` (`127.0.0.1`), `http_port` (`6767`), `https_port` (`6768`)
- `database` (`data/sf.db`) — SQLite file, created and migrated automatically (embedded migrations include item instances and quest state)
- `tls_cert`, `tls_key` — PEM files from `scripts/dev-cert.sh`
- `redirect_http` — redirect HTTP to HTTPS on `http_port`
- `world_ident`, `world_name` — default seeded world
- `build_manifest_url`, `config_json_url` — upstream official metadata URLs

To reset everything, stop the server and delete `data/sf.db*` and regenerate certs if needed.

## Tests

```sh
cargo test --workspace
```

The test suite covers protocol wire encoding/decoding against official fixtures, the fresh SQLite schema and store flow, account create/login, delta Poll behavior, Hall of Fame, and encrypted `/req.php` session validation. It does not require network or a browser.

Optional browser smoke test (requires Chrome and a running server):

```sh
node scripts/smoke-client.mjs
```

## Feature scope

Implemented: account check/create/login/delete, settings, login snapshot + delta Poll, portrait/tutorial/description/mount/attribute purchases, tavern quests with generated offers/rerolls and item rewards, city guard work shifts, cup player shell-game gambling, character inventory/equipment rendering, item movement, buying/selling, shop refreshes, own and companion equipment, backed by SQLite + the static item catalog (`sf-data`), expeditions, arena battles with server-side combat simulation and opponent lookup, player/group Hall of Fame, scrapbook/Helpshift/Twitch stubs, pending reward stub.

Removed or stubbed: world boss, whisper cheat/debug commands, legacy equipment/shop mutation commands.
