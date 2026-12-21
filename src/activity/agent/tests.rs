//! B157. Only canonical program labels accompany the automation classification.
use super::*;

fn classify(text: &str) -> Client {
    client(Some(&HeaderValue::from_str(text).unwrap()))
}

#[test]
fn b157_every_named_marker_wins_over_browser_and_generic_tokens() {
    for &(marker, name) in NAMED {
        let ua = format!(
            "Mozilla/5.0 (compatible; {} 26.999; +https://hidden.example/trace) Chrome/2",
            marker.to_ascii_uppercase()
        );
        let result = classify(&ua);
        assert_eq!(result, Client::Automated(Some(name)), "{ua}");
        assert_eq!(result.program(), Some(name));
        assert_eq!(result.key(), "bot");
    }
}

#[test]
fn b157_specificity_ignores_case_order_and_bogus_substrings() {
    for (text, product) in [
        (
            "Mozilla/5.0 bot/2 Googlebot-Image/1",
            Some("Googlebot-Image"),
        ),
        (
            "Mozilla/5.0 HeadlessChrome/111.2 Chrome-Lighthouse",
            Some("Lighthouse"),
        ),
        (
            "Mozilla/5.0 (compatible; gPTbot/2.2; +https://example.org)",
            Some("GPTBot"),
        ),
        (
            "Mozilla/5.0 (compatible; kakaotalk-scrap/1.0; +https://example.org)",
            Some("카카오톡 미리보기"),
        ),
        ("Python-Requests/1.0 (x)", Some("Python Requests")),
        ("CustomGooglebot/123", None),
        ("UnknownCrawler/2 (+https://example.org/Googlebot/1)", None),
        ("Mozilla/5.0 CustomBoT", None),
    ] {
        assert_eq!(classify(text), Client::Automated(product), "{text}");
    }
    for &marker in GENERIC {
        assert_eq!(
            classify(&format!("Mozilla/5.0 Any{marker}1")),
            Client::Automated(None)
        );
    }
    for ua in [
        "Mozilla/5.0 (GPTBotX) Safari/1",
        "Chrome/18",
        "Mozilla/5.0 (KAKAOTALK 10.2)",
    ] {
        assert_eq!(classify(ua), Client::Browser);
    }
    assert_eq!(classify("CustomApp/3"), Client::Other);
}

#[test]
fn b157_missing_empty_non_text_and_oversized_values_are_unknown() {
    assert_eq!(client(None), Client::Unknown);
    assert_eq!(classify(""), Client::Unknown);
    assert_eq!(
        client(Some(&HeaderValue::from_bytes(b"curl/\xff").unwrap())),
        Client::Unknown
    );
    assert_eq!(classify(&format!("curl/{}", "a".repeat(2043))).key(), "bot");
    assert_eq!(
        classify(&format!("curl/{}", "a".repeat(2044))),
        Client::Unknown
    );
}
