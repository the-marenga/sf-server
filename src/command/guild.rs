use std::fmt::Write;

use sqlx::Sqlite;

use super::CommandArguments;
use crate::{ResponseBuilder, ServerError, ServerResponse, request::Session};

pub(crate) async fn group_get_hof(
    session: Session,
    db: &sqlx::Pool<Sqlite>,
    args: CommandArguments<'_>,
) -> Result<ServerResponse, ServerError> {
    let rank = args.get_int(0, "rank").unwrap_or_default();
    let pre = args.get_int(2, "pre").unwrap_or_default();
    let post = args.get_int(3, "post").unwrap_or_default();
    let _name = args.get_str(1, "name or rank");

    let rank = if rank >= 1 { rank } else { 1 };

    let offset = if pre < 0 { 0 } else { (rank - pre - 1).max(0) };
    let limit = if pre < 0 {
        post.max(1)
    } else {
        (pre + post).max(1)
    }
    .min(31);

    let maxrank = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM guild WHERE world_id = $1",
        session.world_id
    )
    .fetch_one(db)
    .await?;

    let res = sqlx::query!(
        "SELECT
            g.name,
            c.name as leader,
            g.honor,
            (SELECT count(*) AS membercount FROM guild_member as gm WHERE \
         gm.guild_id = g.id) as `membercount!: i64`,
            g.attacking
            FROM guild as g
            JOIN guild_member as gm on gm.guild_id = g.id
            NATURAL JOIN character as c
            WHERE g.world_id = $3 AND RANK = 3
            ORDER BY g.honor desc, g.id asc
            LIMIT $2 OFFSET $1",
        offset,
        limit,
        session.world_id
    )
    .fetch_all(db)
    .await?;

    let mut guilds = String::new();
    for (entry_idx, guild) in res.into_iter().enumerate() {
        guilds
            .write_fmt(format_args!(
                "{},{},{},{},{},{};",
                offset + entry_idx as i64 + 1,
                guild.name,
                guild.leader,
                guild.membercount,
                guild.honor,
                guild.attacking.map_or(0, |_| 1),
            ))
            .unwrap();
    }

    ResponseBuilder::default()
        .start_section("maxrankgroup")
        .add_val(maxrank)
        .start_section("ranklistgroup.r")
        .add_str(&guilds)
        .build()
}
