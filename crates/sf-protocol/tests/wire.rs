use sf_protocol::wire::{
    Response, ValueWriter, WireCursor, WireValue, split_sections,
};
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, PartialEq, Eq, WireShape, WireSection)]
#[wire(key = "sample")]
struct Sample {
    a: u32,
    b: [u32; 2],
    c: String,
}

#[test]
fn roundtrip_shape_and_section() {
    let sample = Sample {
        a: 1,
        b: [2, 3],
        c: "hello".to_string(),
    };
    let mut writer = ValueWriter::new();
    sample.write(&mut writer);
    assert_eq!(writer.finish(), "1/2/3/hello");
    assert_eq!(sample.wire_len(), 4);

    let fields: Vec<&str> = "1/2/3/hello".split('/').collect();
    let mut cursor = WireCursor::new(&fields);
    let decoded = Sample::decode(&mut cursor).expect("decode");
    assert!(cursor.is_empty());
    assert_eq!(decoded, sample);
    assert_eq!(Sample::FIELD_NAMES, &["a", "b", "c"]);

    let mut response = Response::new();
    response.push(&sample);
    assert_eq!(response.finish(), "sample:1/2/3/hello");
}

#[test]
fn official_helpshift_fixture_has_expected_shape() {
    let fixture = include_str!("../../../fixtures/client-32.700/helpshift.txt");
    let sections = split_sections(fixture);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].0, "helpshiftauthtoken");
    assert!(!sections[0].1.is_empty());
}
