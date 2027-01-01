//! gray-session — bookmarks and sharing for sessions.
//!
//! `bookmark` and `share` live in `mods/` with their own files, tool and
//! commands. Naming, summarizing and continuing a chat are Gray's own now, so
//! the parts that did those are gone.
//!
//! bookmark asks the host questions (`host/ask`), so a reader thread hands the
//! host's answers (string id, no method) to whoever is waiting.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

mod parts;

#[allow(dead_code)]
#[path = "mods/bookmark.rs"]
mod bookmark;
#[allow(dead_code)]
#[path = "mods/share.rs"]
mod share;

#[cfg(test)]
static HOME_LOCK: Mutex<()> = Mutex::new(());

/// Internal cap on `host/ask` waits, under the host's 330s outer TTL.
const ASK_TTL: Duration = Duration::from_secs(300);

type Pending = Arc<Mutex<HashMap<String, mpsc::Sender<Value>>>>;

const PARTS: &[parts::Part] = &[
    parts::Part {
        name: "bookmark",
        default: true,
        description: "named session markers plus the bookmark tool",
    },
    parts::Part {
        name: "share",
        default: true,
        description: "export a transcript to a self-contained HTML page",
    },
];

fn manifest(parts: &parts::Parts) -> Value {
    let mut tools: Vec<Value> = Vec::new();
    let mut commands: Vec<&str> = Vec::new();
    let mut descriptions = serde_json::Map::new();
    let mut capabilities: Vec<&str> = Vec::new();
    let mut offer = |m: Value| tools.extend(m["tools"].as_array().into_iter().flatten().cloned());
    if parts.on("bookmark") {
        offer(bookmark::manifest_bookmark());
        commands.extend(["/bookmark", "/bookmarks"]);
        descriptions.insert("/bookmark".into(), json!("mark this point in the session"));
        descriptions.insert("/bookmarks".into(), json!("list session bookmarks"));
        capabilities.push("host.ask");
    }
    if parts.on("share") {
        offer(share::manifest_share());
        commands.push("/share");
        descriptions.insert("/share".into(), json!("export a session to an HTML file"));
    }
    json!({
        "name": "session",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": "2.0",
        "tools": tools,
        "commands": commands,
        "command_descriptions": descriptions,
        "hooks": [],
        "capabilities": capabilities,
        "parts": parts.manifest(PARTS),
    })
}

/// Host-side channels shared by every module that calls back into the host.
struct Host {
    out: Arc<Mutex<std::io::Stdout>>,
    pending: Pending,
    counter: Arc<Mutex<u64>>,
}

impl Host {
    /// `host/ask` round-trip; returns the reply's `result` (Null if absent),
    /// or None on timeout — exactly what the original modules' askers did.
    fn ask(&self, params: Value) -> Option<Value> {
        let id = {
            let mut n = self.counter.lock().expect("id counter");
            *n += 1;
            format!("q{n}")
        };
        let (tx, rx) = mpsc::channel::<Value>();
        self.pending.lock().expect("pending").insert(id.clone(), tx);
        {
            let req = json!({"id": id, "method": "host/ask", "params": params});
            let mut o = self.out.lock().expect("stdout");
            let _ = writeln!(o, "{req}");
            let _ = o.flush();
        }
        let reply = rx.recv_timeout(ASK_TTL).ok();
        self.pending.lock().expect("pending").remove(&id);
        reply.map(|v| v.get("result").cloned().unwrap_or(Value::Null))
    }
}

fn call_bookmark(req: &Value, host: &Host) -> (Option<Value>, bool) {
    let mut ask = |params: &Value| host.ask(params.clone());
    bookmark::handle_bookmark(req, &mut ask)
}

fn handle(req: &Value, host: &Host, parts: &parts::Parts) -> (Option<Value>, bool) {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let Some(id) = id else {
        return (None, method == "plugin/shutdown");
    };
    let result = match method {
        "plugin/manifest" => manifest(parts),
        "tool/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            match name {
                "bookmark" if parts.on("bookmark") => {
                    let (reply, _) = call_bookmark(req, host);
                    return (reply, false);
                }
                "share" if parts.on("share") => {
                    let (reply, _) = share::handle_share(req);
                    return (reply, false);
                }
                _ => json!({ "content": format!("unknown tool {name}"), "is_error": true }),
            }
        }
        "command/run" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let (reply, _) = match name {
                "/bookmark" | "/bookmarks" if parts.on("bookmark") => call_bookmark(req, host),
                "/share" if parts.on("share") => share::handle_share(req),
                _ => {
                    let text = format!("unknown command {name}");
                    return (Some(json!({ "id": id, "result": { "text": text } })), false);
                }
            };
            return (reply, false);
        }
        "plugin/shutdown" => return (Some(json!({ "id": id, "result": {} })), true),
        _ => {
            let error = json!({ "code": -32601, "message": "method not found" });
            return (Some(json!({ "id": id, "error": error })), false);
        }
    };
    (Some(json!({ "id": id, "result": result })), false)
}

fn main() -> std::io::Result<()> {
    let parts = parts::Parts::load("session", PARTS);
    if std::env::args().nth(1).as_deref() == Some("manifest") {
        println!("{}", manifest(&parts));
        return Ok(());
    }
    let host = Host {
        out: Arc::new(Mutex::new(std::io::stdout())),
        pending: Arc::new(Mutex::new(HashMap::new())),
        counter: Arc::new(Mutex::new(0u64)),
    };

    // Reader thread: host answers (string id, no method, known pending id)
    // go to `pending` as the full message; everything else goes to the work
    // loop (`handle` drops id-less notifications).
    let (work_tx, work_rx) = mpsc::channel::<Value>();
    let reader_pending = host.pending.clone();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if let Some(id) = v.get("id").and_then(Value::as_str)
                && v.get("method").is_none()
                && let Some(tx) = reader_pending.lock().expect("pending").remove(id)
            {
                let _ = tx.send(v);
                continue;
            }
            if work_tx.send(v).is_err() {
                break;
            }
        }
    });

    for req in work_rx {
        let (reply, exit) = handle(&req, &host, &parts);
        if let Some(reply) = reply {
            let mut o = host.out.lock().expect("stdout");
            writeln!(o, "{reply}")?;
            o.flush()?;
        }
        if exit {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(on: &[&'static str], method: &str, params: Value) -> Value {
        let host = Host {
            out: Arc::new(Mutex::new(std::io::stdout())),
            pending: Arc::new(Mutex::new(HashMap::new())),
            counter: Arc::new(Mutex::new(0)),
        };
        handle(
            &json!({ "id": 1, "method": method, "params": params }),
            &host,
            &parts::Parts::with(on),
        )
        .0
        .unwrap()["result"]
            .clone()
    }

    #[test]
    fn bookmarks_and_sharing_are_what_is_left() {
        let m = call(&["bookmark", "share"], "plugin/manifest", Value::Null);
        assert_eq!(m["commands"], json!(["/bookmark", "/bookmarks", "/share"]));
        assert_eq!(m["tools"][0]["name"], "bookmark");
        assert_eq!(m["tools"][1]["name"], "share");
        assert_eq!(m["hooks"], json!([]), "it no longer reads the conversation");
        assert_eq!(m["capabilities"], json!(["host.ask"]));
        let m = call(&["share"], "plugin/manifest", Value::Null);
        assert_eq!(m["commands"], json!(["/share"]));
        assert_eq!(m["capabilities"], json!([]));
    }
}
