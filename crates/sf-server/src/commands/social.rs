use sf_domain::{GameError, Session, to_sf_string};
use sf_protocol::command::CommandArguments;
use sf_protocol::wire::{Response, ResponseSection};

use super::{ArgsExt, HandlerOutput, map_store_error};
use crate::poll::character::CharacterSaveSection;
use crate::poll::items::EquipmentSection;
use crate::poll::resources::PotionsSection;
use crate::state::AppState;

pub async fn player_look_at(
    state: &AppState,
    session: &Session,
    args: &CommandArguments<'_>,
) -> Result<HandlerOutput, GameError> {
    let ident = args.s(0, "player ident")?;
    let Some(target_id) = state
        .store
        .character_id_by_ident(session.world_id, ident)
        .await
        .map_err(map_store_error)?
    else {
        return Err(GameError::BadRequest);
    };
    let snapshot = state
        .store
        .load_poll_snapshot(target_id)
        .await
        .map_err(map_store_error)?;

    let mut resp = Response::new();
    let target_id = snapshot.character.id;
    resp.push_raw(
        "otherplayersavecharacter",
        CharacterSaveSection::from_snapshot(&snapshot).value(),
    );
    resp.push_raw("otherplayerfortressinfo", "0/0/0/0/0/0");
    resp.push_raw(
        "otherplayersavepotions",
        PotionsSection::from_snapshot(&snapshot).value(),
    );
    resp.push_raw(
        "deedsandtitlesplayersave",
        std::iter::once(target_id.to_string())
            .chain(std::iter::repeat_n("0".to_string(), 21))
            .collect::<Vec<_>>()
            .join("/"),
    );
    resp.push_raw("otherplayergroupname.r", "");
    resp.push_raw(
        "otherplayersaveequipment",
        EquipmentSection::from_snapshot(&snapshot).value_without_trailing(),
    );
    resp.push_raw(
        "otherdescription.s",
        to_sf_string(&snapshot.character.description),
    );
    resp.push_raw("otherplayername.r", snapshot.character.name.clone());
    resp.push_raw("otherplayerfriendstatus", "0");
    resp.push_raw("otherplayerfortressrank", "0");
    resp.push_raw(
        "otherplayerpetbonus.petbonus",
        format!("{target_id}/0/0/0/0/0"),
    );
    resp.push_raw("soldieradvice", "0");
    resp.push_raw("otherequipmentaveragelevel", "0");
    resp.push_raw("otherplayerunitlevel(4)", "0/0/0/0/");
    resp.push_raw("vipstatus", "0");
    Ok(HandlerOutput::simple(resp))
}
