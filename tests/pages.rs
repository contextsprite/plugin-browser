use serde_json::json;
use sprite_connector_browser::*;

#[test]
fn a_page_is_read_as_its_title_and_text() {
    let html = "<!doctype html><html><head><title>Parcels &amp; more</title><style>p{color:red}</style></head>\
        <body><!-- hidden --><script>var x = '<p>no</p>';</script><h1>Your parcel</h1>\
        <p>It is <b>on its way</b>&nbsp;&mdash; expected   Friday.</p><ul><li>Sorted</li><li>Out for delivery &#8364;0</li></ul>\
        <table><tr><td>A</td><td>B</td></tr></table></body></html>";
    let (title, text) = read(html);
    assert_eq!(title, "Parcels & more");
    assert_eq!(text, "Your parcel\nIt is on its way — expected Friday.\n\nSorted\nOut for delivery €0\n\nA B");
}

#[test]
fn what_comes_back_depends_on_what_it_is() {
    let data = page("https://example.org/a", 200, "application/json", br#"{"ok":true}"#);
    assert_eq!(data["json"], json!({ "ok": true }));
    let html = page("https://example.org/a", 404, "text/html", b"<title>Gone</title><p>Not here</p>");
    assert_eq!(
        (html["status"].as_u64(), html["title"].as_str(), html["text"].as_str()),
        (Some(404), Some("Gone"), Some("Not here"))
    );
    let picture = page("https://example.org/a.png", 200, "image/png", &[0x89, 0x50]);
    assert!(picture.get("text").is_none() && picture["note"].is_string());
    let long = page("https://example.org/long", 200, "text/plain", "é".repeat(MOST + 10).as_bytes());
    assert_eq!(long["text"].as_str().unwrap().chars().count(), MOST);
    assert_eq!(long["clipped"], true);
}

#[test]
fn addresses_are_public_pages_only_by_their_shape() {
    assert!(address("https://example.org/a?b=1", false).is_ok());
    assert!(address("http://example.org/", false).is_err());
    assert!(address("http://127.0.0.1:8080/", true).is_ok());
    assert!(address("file:///etc/passwd", true).is_err());
    assert!(address("https://user@example.org/", false).is_err());
    assert!(address("example.org", false).is_err());
    assert!(address("https://example.org/a b", false).is_err());
}

#[test]
fn a_page_that_sends_you_on_is_followed() {
    assert_eq!(follow("https://a.example/x/y?z=1", "/login").unwrap(), "https://a.example/login");
    assert_eq!(follow("https://a.example/x/y", "z").unwrap(), "https://a.example/x/z");
    assert_eq!(follow("https://a.example", "z").unwrap(), "https://a.example/z");
    assert_eq!(follow("https://a.example/x", "https://b.example/").unwrap(), "https://b.example/");
    assert_eq!(follow("https://a.example/x", "//c.example/p").unwrap(), "https://c.example/p");
}

#[test]
fn cookies_are_carried_and_replaced() {
    let mut carried = Vec::new();
    cookies(&mut carried, "session=abc; Path=/; HttpOnly");
    cookies(&mut carried, "lang=en");
    cookies(&mut carried, "session=def; Secure");
    cookies(&mut carried, "nonsense");
    assert_eq!(carried, [("lang".to_string(), "en".to_string()), ("session".to_string(), "def".to_string())]);
}
