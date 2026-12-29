# Architecture

The workspace separates four concerns:

1. **Protocol** (`sf-protocol`, `sf-protocol-macros`)
   - `WireValue` defines `write`, `wire_len`, and `decode` for positional `/`-separated values.
   - `#[derive(WireShape)]` generates encode/decode/metadata from named fields in declaration order.
   - `#[derive(WireSection)]` assigns a static response key; dynamic keys (for example `dungeonlevel(27)`) use a small manual `ResponseSection` impl.
   - `Response` is an ordered list of `key:value` sections; `ResponseSection::value` produces the wire body.
   - Crypto (`sha1_hash`, AES-CBC decrypt/encrypt) and constants live here.
   - Fixture tests live in `fixtures/client-32.700` and are decoded/encoded by tests.

2. **Static data** (`sf-data`)
   - Pure catalog values: XP lookup table, portrait parser, class/race/gender validation, name validation, mount effectiveness, starting constants.
   - Item catalog (`items.rs`): level-tiered templates for every equipment slot and class variant across common/epic/legendary model bands, plus potions, gems, runes, enchantments, and item-set metadata. Shared helpers filter by level/class, resolve class-prefixed model ids, and generate concrete items.
   - No DB or HTTP dependencies.

3. **Domain** (`sf-domain`)
   - Typed `Session`, `PollSnapshot` read model, `GameError` protocol messages.
   - Pure helpers (`mount_cost`, `apply_experience`, SF string escaping, and catalog-to-instance conversion used by shops, quest previews, and rewards).
   - Session command allowlist.

4. **Persistence and server** (`sf-store`, `sf-server`)
   - `sf-store` owns the SQLite schema, embedded migrations, and all SQL. The snapshot read model is loaded in one joined query (`load_poll_snapshot`), including quests and JSON-aggregated expeditions.
   - `sf-server` owns config, HTTP routes, request/session resolution, command dispatch, feature handlers, and response rendering.
   - Poll rendering is split into pure section writers under `poll/`:
     - `header.rs`, `character.rs`, `resources.rs`, `tavern.rs`, `expeditions.rs` use typed `#[derive(WireShape, WireSection)]` structs.
     - `static_sections.rs` holds versioned protocol defaults for client 32.700 in one declaration-ordered table.
     - `items.rs` renders equipment, backpack and quest reward preview sections from `character_items` rows merged with the static item template catalog.
     - Quest rewards/rerolls live in `sf-store::finish_quest`: earned reward items are inserted into free bag slots and the three tavern quests are regenerated with fresh catalog offers.
   - `PollCache` keeps an in-memory per-session map of section value hashes. Login and full snapshot responses record every hash; `Poll` emits mandatory sections plus any section whose hash changed. On restart/missing cache, the next Poll returns a full snapshot and repopulates the cache.

## Request flow

```text
GET /cmd.php  -> query args (base64 URL-safe) -> resolve session by crypto_id -> dispatch
GET /req.php  -> split crypto_id + encrypted payload -> decrypt with session key ->
                 verify embedded session id -> parse command -> dispatch
dispatch      -> auth allowlist -> typed Command -> feature handler ->
                 HandlerOutput { response, new_session, PollMode, tracking }
              -> if PollMode::Full: compose_full + remember_full + append
              -> if PollMode::Delta: compose_full + filter_delta + append
              -> empty response becomes "Success:"; errors become "error:<message>"
```

## Database

Migrations are embedded with `sqlx::migrate!` and run on startup. WAL mode, foreign keys, and busy timeout are enabled in `Store::connect`. Child rows reference `characters(id)` directly with cascade deletes; no shared auto-increment `pid` trick is used. Player state is stored in SQLite; static data stays in Rust catalog code.
