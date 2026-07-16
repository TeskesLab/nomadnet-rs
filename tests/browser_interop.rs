use nomadnet_rs::parse_url_fields;
use serde::Deserialize;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/browser/browser_url_fields.json"
);

#[derive(Deserialize)]
struct UrlFieldsCase {
    input: String,
    url: String,
    fields: Vec<(String, String)>,
}

#[test]
fn python_url_field_parsing_matches() {
    let fixture = std::fs::read_to_string(FIXTURE).unwrap();
    let cases: Vec<UrlFieldsCase> = serde_json::from_str(&fixture).unwrap();

    for case in cases {
        let parsed = parse_url_fields(&case.input);
        assert_eq!(parsed.url, case.url, "URL mismatch for {}", case.input);
        assert_eq!(
            parsed.fields, case.fields,
            "request fields mismatch for {}",
            case.input
        );
    }
}
