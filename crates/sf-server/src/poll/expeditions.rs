use sf_domain::{PollSnapshot, Session};
use sf_protocol::wire::Response;
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, Clone, WireShape)]
pub struct ExpeditionEntry {
    pub target: i64,
    pub unknown_5: i64,
    pub unknown_6: i64,
    pub unknown_7: i64,
    pub location_1: i64,
    pub location_2: i64,
    pub duration: i64,
    pub special: i64,
}

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "expeditions")]
pub struct ExpeditionsSection {
    pub entries: Vec<ExpeditionEntry>,
}

impl ExpeditionsSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        Self {
            entries: snap
                .expeditions
                .iter()
                .map(|e| ExpeditionEntry {
                    target: e.target,
                    unknown_5: 71,
                    unknown_6: 32,
                    unknown_7: 91,
                    location_1: e.location_1,
                    location_2: e.location_2,
                    duration: e.alu_sec,
                    special: 1,
                })
                .collect(),
        }
    }
}

pub fn push_active_expedition(
    resp: &mut Response,
    snap: &PollSnapshot,
    _session: &Session,
    now: i64,
) {
    let Some(exp) = &snap.active_expedition else {
        return;
    };
    let values = vec![
        exp.current_floor.to_string(),
        "14".to_string(),
        exp.floor_stage.to_string(),
        exp.target.to_string(),
        "124".to_string(),
        "32".to_string(),
        "83".to_string(),
        exp.target_current.to_string(),
        exp.target_amount.to_string(),
        exp.item1.unwrap_or(0).to_string(),
        exp.item2.unwrap_or(0).to_string(),
        exp.item3.unwrap_or(0).to_string(),
        exp.item4.unwrap_or(0).to_string(),
        exp.heroism.to_string(),
        now.to_string(),
        (now + 60).to_string(),
        "0".to_string(),
        "5".to_string(),
        "-5".to_string(),
        "0".to_string(),
        "1".to_string(),
    ];
    resp.push_raw("expeditionstate", values.join("/"));
    let mut cross = Vec::new();
    for enc in [
        exp.encounter1, exp.encounter2, exp.encounter3, exp.encounter4,
    ] {
        if enc == 0 {
            break;
        }
        cross.push(enc.to_string());
        cross.push("10".to_string());
    }
    if !cross.is_empty() {
        resp.push_raw("expeditioncrossroad", cross.join("/"));
    }
    if exp.current_floor == 5 {
        if exp.floor_stage == 2 {
            resp.push_raw("expeditionmonster", format!("{}/", -exp.boss_id));
        } else if exp.floor_stage == 3 {
            let vals = [
                -exp.boss_id, exp.reward1_type, exp.reward1_amount,
                exp.reward2_type, exp.reward2_amount, exp.reward3_type,
                exp.reward3_amount,
            ];
            resp.push_raw(
                "expeditionhalftime",
                vals.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
}
