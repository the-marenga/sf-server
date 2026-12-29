use sf_domain::PortraitData;

pub(crate) struct FighterBody<'a> {
    pub id: i64,
    pub name: &'a str,
    pub level: i64,
    pub health: i64,
    pub attributes: [i64; 5],
    pub portrait: &'a PortraitData,
    pub race: i64,
    pub gender: i64,
    pub class: i64,
}

pub(crate) fn push_fighter_body(out: &mut Vec<String>, body: &FighterBody<'_>) {
    out.push(body.id.to_string());
    out.push(body.name.to_string());
    out.push(body.level.to_string());
    out.push(body.health.to_string());
    out.push(body.health.to_string());
    for attr in body.attributes {
        out.push(attr.to_string());
    }
    for value in [
        body.portrait.mouth, body.portrait.hair, body.portrait.brows,
        body.portrait.eyes, body.portrait.beards, body.portrait.nose,
        body.portrait.ears, body.portrait.extra, body.portrait.horns,
    ] {
        out.push(i64::from(value).to_string());
    }
    out.push(body.portrait.influencer.to_string());
    out.push(body.race.to_string());
    out.push(body.gender.to_string());
    out.push(body.class.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fighter_body_has_expected_field_count() {
        let portrait = PortraitData {
            mouth: 1,
            hair: 2,
            brows: 3,
            eyes: 4,
            beards: 5,
            nose: 6,
            ears: 7,
            extra: 8,
            horns: 9,
            influencer: 0,
        };
        let mut out = Vec::new();
        push_fighter_body(
            &mut out,
            &FighterBody {
                id: 1,
                name: "Hero",
                level: 10,
                health: 100,
                attributes: [1, 2, 3, 4, 5],
                portrait: &portrait,
                race: 1,
                gender: 1,
                class: 1,
            },
        );
        assert_eq!(out.len(), 23);
        assert_eq!(out[0], "1");
        assert_eq!(out[1], "Hero");
    }
}
