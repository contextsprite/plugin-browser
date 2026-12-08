wit_bindgen::generate!({ path: "wit", world: "connector" });

use serde_json::Value;
use sprite::host::{http, secrets};

use crate::{address, cookies, follow, headers, page};

struct Connector;

export!(Connector);

impl Guest for Connector {
    /// Nothing to bring in: this plugin only answers when asked.
    async fn run() -> Result<(), String> {
        Ok(())
    }

    async fn act(name: String, input: String) -> Result<String, String> {
        if name != "open" {
            return Err(format!("Browser has no action called {name}"));
        }
        let input: Value = serde_json::from_str(&input).map_err(|_| "the request is not JSON".to_string())?;
        // Tests open a stand-in without TLS; the box allows that only for them.
        let plain = secrets::get("plain").is_some_and(|p| p == "yes");
        let mut url = address(input["url"].as_str().unwrap_or(""), plain)?;
        let accept = input["accept"].as_str().unwrap_or("");
        let mut carried: Vec<(String, String)> = Vec::new();
        for _ in 0..6 {
            let mut sent = headers(accept);
            if !carried.is_empty() {
                let all: Vec<String> = carried.iter().map(|(n, v)| format!("{n}={v}")).collect();
                sent.push(("cookie".into(), all.join("; ")));
            }
            let answer = http::fetch(http::Request {
                method: "GET".into(),
                url: url.clone(),
                headers: sent,
                body: None,
            })
            .await?;
            let header = |name: &str| answer.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
            for (_, set) in answer.headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie")) {
                cookies(&mut carried, set);
            }
            if matches!(answer.status, 301 | 302 | 303 | 307 | 308) {
                let next = header("location").and_then(|l| follow(&url, &l)).ok_or("the page sent us on to nowhere")?;
                url = address(&next, plain)?;
                continue;
            }
            let kind = header("content-type").unwrap_or_default().to_ascii_lowercase();
            return Ok(page(&url, answer.status, kind.split(';').next().unwrap_or("").trim(), &answer.body).to_string());
        }
        Err("the page kept sending us on to another".into())
    }
}
