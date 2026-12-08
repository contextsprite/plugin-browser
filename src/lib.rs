//! Opens a web page the way a browser asks for it, and reads it. This
//! half turns a page into text and follows where a page sends you; it is
//! plain Rust and is tested natively. It does not run a page's scripts.

use serde_json::{Value, json};

#[cfg(target_arch = "wasm32")]
mod plugin;

/// The most text of a page that is given back, in characters.
pub const MOST: usize = 40_000;

/// What a browser sends with a request for a page.
pub fn headers(accept: &str) -> Vec<(String, String)> {
    let accept = if accept.is_empty() {
        "text/html,application/xhtml+xml,application/xml;q=0.9,application/json;q=0.8,*/*;q=0.7"
    } else {
        accept
    };
    vec![
        (
            "user-agent".into(),
            "Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
        ),
        ("accept".into(), accept.into()),
        ("accept-language".into(), "en,nl;q=0.8".into()),
    ]
}

/// The address asked for, if it is one a browser would open here.
pub fn address(text: &str, plain: bool) -> Result<String, String> {
    let text = text.trim();
    let rest = match text.split_once("://") {
        Some(("https", rest)) => rest,
        Some(("http", rest)) if plain => rest,
        Some(_) => return Err("give an https address".into()),
        None => return Err("give the page's whole address, starting with https://".into()),
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') || text.chars().any(|c| c.is_whitespace() || c.is_control()) || text.len() > 2000 {
        return Err("that is not a page's address".into());
    }
    Ok(text.to_string())
}

/// Where a `Location` header leads from the page that sent it.
pub fn follow(from: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.contains("://") {
        return Some(location.to_string());
    }
    let (scheme, rest) = from.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    if let Some(path) = location.strip_prefix("//") {
        return Some(format!("{scheme}://{path}"));
    }
    if location.starts_with('/') {
        return Some(format!("{scheme}://{host}{location}"));
    }
    // Beside the page it came from.
    let page = rest.split(['?', '#']).next()?;
    let folder = match page.rfind('/') {
        Some(at) => &page[..at],
        None => host,
    };
    Some(format!("{scheme}://{folder}/{location}"))
}

/// The cookies a reply sets, added to those carried so far: name=value pairs.
pub fn cookies(carried: &mut Vec<(String, String)>, set: &str) {
    let Some((name, value)) = set.split(';').next().and_then(|pair| pair.split_once('=')) else {
        return;
    };
    let (name, value) = (name.trim().to_string(), value.trim().to_string());
    if name.is_empty() || carried.len() >= 50 {
        return;
    }
    carried.retain(|(n, _)| *n != name);
    carried.push((name, value));
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "euro" => '€',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "copy" => '©',
        _ => {
            let code = name.strip_prefix('#')?;
            let number = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            char::from_u32(number)?
        }
    })
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(';').filter(|e| *e <= 10);
        match end.and_then(|e| entity(&rest[1..=e]).map(|c| (c, e))) {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 2..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A page's title and what it says, without its markup, scripts and styles.
pub fn read(html: &str) -> (String, String) {
    const SKIP: [&str; 7] = ["script", "style", "noscript", "svg", "template", "head", "title"];
    const BREAK: [&str; 22] = [
        "p",
        "div",
        "br",
        "li",
        "tr",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "section",
        "article",
        "header",
        "footer",
        "table",
        "ul",
        "ol",
        "dt",
        "dd",
        "blockquote",
        "pre",
    ];
    let lower = html.to_ascii_lowercase();
    let title = lower
        .find("<title")
        .and_then(|at| {
            let from = at + lower[at..].find('>')? + 1;
            let to = from + lower[from..].find("</title")?;
            Some(decode(html[from..to].trim()))
        })
        .unwrap_or_default();
    let mut out = String::new();
    let mut at = 0;
    while at < html.len() {
        let Some(open) = html[at..].find('<') else {
            out.push_str(&decode(&html[at..]));
            break;
        };
        out.push_str(&decode(&html[at..at + open]));
        at += open;
        if html[at..].starts_with("<!--") {
            at = html[at..].find("-->").map_or(html.len(), |e| at + e + 3);
            continue;
        }
        let Some(close) = html[at..].find('>') else { break };
        let tag = &lower[at + 1..at + close];
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        at += close + 1;
        if SKIP.contains(&name.as_str()) && !tag.starts_with('/') && !tag.ends_with('/') {
            let end = format!("</{name}>");
            at = lower[at..].find(&end).map_or(html.len(), |e| at + e);
            continue;
        }
        if BREAK.contains(&name.as_str()) {
            out.push('\n');
        } else if name == "td" || name == "th" {
            out.push_str("  ");
        }
    }
    // One space between words, one empty line at most between blocks.
    let mut text = String::new();
    let mut empty = 0;
    for line in out.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            empty += 1;
            continue;
        }
        if !text.is_empty() {
            text.push_str(if empty > 1 { "\n\n" } else { "\n" });
        }
        empty = 0;
        text.push_str(&line);
    }
    (title, text)
}

/// What is given back for a page that was opened.
pub fn page(url: &str, status: u16, kind: &str, body: &[u8]) -> Value {
    let mut out = json!({ "url": url, "status": status, "type": kind });
    let text = String::from_utf8_lossy(body);
    let cut = |text: &str| -> (String, bool) {
        match text.char_indices().nth(MOST) {
            Some((at, _)) => (text[..at].to_string(), true),
            None => (text.to_string(), false),
        }
    };
    if kind.contains("json") {
        match serde_json::from_str::<Value>(&text) {
            Ok(value) => out["json"] = value,
            Err(_) => out["text"] = json!(cut(&text).0),
        }
    } else if kind.contains("html") || text.trim_start().starts_with('<') {
        let (title, read) = read(&text);
        let (read, clipped) = cut(&read);
        out["title"] = json!(title);
        out["text"] = json!(read);
        if clipped {
            out["clipped"] = json!(true);
        }
    } else if kind.starts_with("text/") || kind.is_empty() {
        let (read, clipped) = cut(&text);
        out["text"] = json!(read);
        if clipped {
            out["clipped"] = json!(true);
        }
    } else {
        out["note"] = json!("This is not a page of text; nothing of it is given.");
    }
    out
}
