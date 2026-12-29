# Protocol sections (client 32.700 / protocol 2026)

Positional values use `/` separators inside a `key:value` section. Sections are joined with `&`. Section order does not matter to the client, but declaration order in `WireShape` structs is the wire field order.

## Dynamic sections

| Section | Renderer | Notes |
|---|---|---|
| `serverversion`, `preregister`, `login count`, `sessionid`, `cryptoid`, `cryptokey`, `tracking.s` | `poll/header.rs` | `serverversion=2026`; preregister window is fixed to past official values |
| `ownplayersavecharacter` | `poll/character.rs::CharacterSaveSection` | 70 fields; field names are generated via `FIELD_NAMES` |
| `characterstatus` | `poll/character.rs::CharacterStatusSection` | 33 fields; current action, action timestamp, tavern thirst |
| `resources` | `poll/resources.rs::ResourcesSection` | 18 fields: player id, mushrooms, silver, quicksand, fruits, etc. |
| `ownplayersavepotions` | `poll/resources.rs::PotionsSection` | 10 fields |
| `usersettings` | `poll/resources.rs::UserSettingsSection` | 8 fields: language, quest preference |
| `adventure` | `poll/tavern.rs::AdventureSection` | 2 header fields + 3 quests × 7 fields |
| `expeditions` | `poll/expeditions.rs::ExpeditionsSection` | `Vec` of 8-field expedition entries |
| `arena` | `poll/arena.rs::ArenaSection` | next free fight, fights for XP, 3 enemy ids, 2 trailing flags |
| `ownplayersaveequipment`, `backpack`, `questofferitems` | `poll/items.rs` | 19-field `ItemWire` per slot (10 equipment, 5 bag, 3 quest previews) + trailing slash; backed by `character_items` and `sf-data::ITEM_TEMPLATES` |
| `storeitemsshakes`, `storeitemsfidget`, `itemlevelshop` | `poll/shops.rs` | 6 shop items each + trailing slash, dynamic per character |
| `companionequipment` | `poll/shops.rs` | 3 companion equipment sets (10 items each) + trailing slash |
| `expeditionstate` / `expeditioncrossroad` / `expeditionmonster` / `expeditionhalftime` | `poll/expeditions.rs::push_active_expedition` | emitted only while an expedition is active |
| `ownplayername.r`, `owndescription.s`, `maxrank`, `timestamp`, `events`, `wagesperhour` | `poll/mod.rs::compose_full` | dynamic header/meta fields; `wagesperhour` is the level-based city-guard hourly wage in silver |
| `fortressunits` | static defaults | official empty-unit payload |

## Static defaults

All other protocol defaults come from `poll/static_sections.rs::STATIC_SECTIONS`, generated from the official capture:
`messagelist.r`, `combatloglist.s`, `friendlist.r`, `languagecodelist.r`, `calenderinfo`, `attbonus*`, dungeon progress/level/enemy sections, `achievement(284)`, `scrapbook.r`, `dailytasklist`, `eventtasklist`, reward previews, `newslist.r`, shops, settings/witch/wheel sections, etc.

The test `composed_login_contains_official_key_set` compares the composed login response key set against `fixtures/client-32.700/account_login.txt`, and `dynamic_sections_decode_official_fixture` decodes every dynamic section from that fixture and asserts wire lengths.

## Fight responses

Arena fights use `crates/sf-server/src/commands/arena.rs`. Responses contain `fightheader.fighters` (two 47-field fighter records plus five trailing values), `fight.r` (version 2, 9-field action records), `winnerid`, `fightversion`, and `fightresult.battlereward` (28 fields including pre/post ranks and an empty 19-field item slot). `PlayerLookAt` returns the opponent profile used by the arena screen.

## Delta Poll

Official `Poll` sends mandatory baseline sections plus changed sections. Our `PollCache` records hashes per session on login/full responses, then `Poll` emits:

- every key in `poll::MANDATORY_KEYS` (events, resources, tasks, timestamp, character save, potions, shop level, etc.)
- any other section whose value hash differs from the session cache.

See `poll/mod.rs` tests `delta_filter_emits_mandatory_and_changed_sections`.
