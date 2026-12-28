use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn language_name(code: &str) -> String {
    if code.chars().any(|c| c.is_ascii_alphabetic()) {
        return code.to_string();
    }
    match code {
        "20" => "ru",
        "8" => "fi",
        "1" => "ar",
        "23" => "tr",
        "16" => "nl",
        "0" => "en",
        "14" => "ja",
        "13" => "it",
        "21" => "sk",
        "9" => "fr",
        "15" => "ko",
        "17" => "pl",
        "2" => "cs",
        "5" => "el",
        "3" => "da",
        "6" => "en",
        "10" => "hr",
        "4" => "de",
        "24" => "zh",
        "22" => "sv",
        "11" => "hu",
        "12" => "pt",
        "7" => "es",
        "18" => "pt-br",
        "19" => "ro",
        other => other,
    }
    .to_string()
}
