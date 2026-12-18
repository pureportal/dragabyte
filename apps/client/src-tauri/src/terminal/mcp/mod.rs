mod cleanup;
mod confirm;
mod discovery;
mod scans;
mod tools;

#[cfg(test)]
mod tests;

pub(super) use discovery::{install, uninstall};

use confirm::Confirmations;
use scans::Scans;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
};
use tools::ToolError;

const SUPPORTED_VERSIONS: [&str; 3] = ["2026-07-28", "2025-11-25", "2025-06-18"];
const VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_META: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_META: &str = "io.modelcontextprotocol/serverInfo";
const INSTRUCTIONS: &str = "Analyses disk usage on this computer. Start with `list_drives` or `scan_folder`; the other tools reuse the scan of a folder or of one of its parents. `delete_item` moves a file or folder to the recycle bin once the user confirms.";
const TOOLS_TTL_MS: u64 = 300_000;
const DISCOVER_TTL_MS: u64 = 3_600_000;

const PARSE_ERROR: i64 = -32700;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

pub(super) fn serve() -> Result<u8, String> {
    let stdin = io::stdin();
    let mut channel = Stdio {
        lines: stdin.lock().lines(),
        queued: VecDeque::new(),
        next_id: 0,
    };
    let mut session = Session::default();
    while let Some(line) = channel.next_line()? {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = session.handle(&line, &mut channel) {
            write_message(&reply)?;
        }
    }
    Ok(0)
}

fn write_message(message: &Value) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{message}")
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("Cannot write to the client: {error}"))
}

trait Peer {
    fn ask(&mut self, method: &str, params: Value) -> Result<Value, String>;
}

struct Stdio<R> {
    lines: io::Lines<R>,
    queued: VecDeque<String>,
    next_id: u64,
}

impl<R: BufRead> Stdio<R> {
    fn next_line(&mut self) -> Result<Option<String>, String> {
        if let Some(line) = self.queued.pop_front() {
            return Ok(Some(line));
        }
        self.lines
            .next()
            .transpose()
            .map_err(|error| format!("Cannot read from the client: {error}"))
    }
}

impl<R: BufRead> Peer for Stdio<R> {
    fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next_id += 1;
        let id = json!(format!("dragabyte-{}", self.next_id));
        write_message(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let line = self
                .lines
                .next()
                .ok_or("The client closed the connection.")?
                .map_err(|error| format!("Cannot read from the client: {error}"))?;
            match serde_json::from_str::<Value>(&line) {
                Ok(message) if message.get("method").is_none() && message["id"] == id => {
                    return match message.get("error") {
                        Some(error) => Err(error["message"]
                            .as_str()
                            .unwrap_or("The client refused the request.")
                            .to_owned()),
                        None => Ok(message["result"].clone()),
                    };
                }
                _ => self.queued.push_back(line),
            }
        }
    }
}

struct Failure {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Failure {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    fn response(self, id: &Value) -> Value {
        let mut error = json!({ "code": self.code, "message": self.message });
        if let Some(data) = self.data {
            error["data"] = data;
        }
        json!({ "jsonrpc": "2.0", "id": id, "error": error })
    }
}

#[derive(Default)]
struct Session {
    negotiated: Option<&'static str>,
    legacy_capabilities: Value,
    scans: Scans,
    confirmations: Confirmations,
}

impl Session {
    fn handle(&mut self, line: &str, peer: &mut dyn Peer) -> Option<Value> {
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(error) => {
                return Some(
                    Failure::new(PARSE_ERROR, format!("Invalid JSON: {error}"))
                        .response(&Value::Null),
                )
            }
        };
        let method = message.get("method")?.as_str().unwrap_or_default();
        let id = message.get("id")?.clone();
        Some(match self.answer(method, &message["params"], peer) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(failure) => failure.response(&id),
        })
    }

    fn answer(
        &mut self,
        method: &str,
        params: &Value,
        peer: &mut dyn Peer,
    ) -> Result<Value, Failure> {
        if method == "initialize" {
            return Ok(self.initialize(params));
        }
        check_version(params)?;
        let modern = self.negotiated.is_none();
        let mut result = match method {
            "server/discover" => json!({
                "supportedVersions": SUPPORTED_VERSIONS,
                "capabilities": { "tools": {} },
                "instructions": INSTRUCTIONS,
                "ttlMs": DISCOVER_TTL_MS,
                "cacheScope": "public",
                "_meta": { SERVER_INFO_META: server_info() },
            }),
            "ping" => json!({}),
            "tools/list" if modern => json!({
                "tools": tools::definitions(),
                "ttlMs": TOOLS_TTL_MS,
                "cacheScope": "private",
            }),
            "tools/list" => json!({ "tools": tools::definitions() }),
            "tools/call" => self.call_tool(params, peer)?,
            other => {
                return Err(Failure::new(
                    METHOD_NOT_FOUND,
                    format!("Unknown method {other}."),
                ))
            }
        };
        if modern && result.get("resultType").is_none() {
            result["resultType"] = json!("complete");
        }
        Ok(result)
    }

    fn initialize(&mut self, params: &Value) -> Value {
        let requested = params["protocolVersion"].as_str().unwrap_or_default();
        let version = SUPPORTED_VERSIONS[1..]
            .iter()
            .find(|&&version| version == requested)
            .copied()
            .unwrap_or(SUPPORTED_VERSIONS[1]);
        self.negotiated = Some(version);
        self.legacy_capabilities = params["capabilities"].clone();
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": server_info(),
            "instructions": INSTRUCTIONS,
        })
    }

    fn call_tool(&mut self, params: &Value, peer: &mut dyn Peer) -> Result<Value, Failure> {
        let name = params["name"].as_str().unwrap_or_default();
        let tool = tools::find(name)
            .ok_or_else(|| Failure::new(INVALID_PARAMS, format!("Unknown tool {name}.")))?;
        let arguments = match &params["arguments"] {
            Value::Null => json!({}),
            arguments @ Value::Object(_) => arguments.clone(),
            _ => return Err(Failure::new(INVALID_PARAMS, "arguments must be an object.")),
        };
        let confirmation = match tool.confirmation(&arguments) {
            Ok(confirmation) => confirmation,
            Err(error) => return Ok(error.result()),
        };
        if let Some(message) = confirmation {
            let modern = self.negotiated.is_none();
            let capabilities = if modern {
                &params["_meta"][CAPABILITIES_META]
            } else {
                &self.legacy_capabilities
            };
            let can_ask = capabilities.get("elicitation").is_some();
            let asked = if modern {
                self.confirmations
                    .modern(name, &arguments, params, &message, can_ask)
            } else {
                confirm::legacy(peer, &message, can_ask)
            };
            match asked {
                Ok(None) => {}
                Ok(Some(input_required)) => return Ok(input_required),
                Err(error) => return Ok(error.result()),
            }
        }
        Ok(match tool.run(&mut self.scans, &arguments) {
            Ok(value) => json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default() }],
                "structuredContent": value,
                "isError": false,
            }),
            Err(error) => error.result(),
        })
    }
}

fn server_info() -> Value {
    json!({ "name": "dragabyte", "title": "Dragabyte", "version": env!("CARGO_PKG_VERSION") })
}

fn check_version(params: &Value) -> Result<(), Failure> {
    let Some(requested) = params["_meta"][VERSION_META].as_str() else {
        return Ok(());
    };
    if SUPPORTED_VERSIONS.contains(&requested) {
        return Ok(());
    }
    Err(Failure {
        code: UNSUPPORTED_VERSION,
        message: format!("Unsupported protocol version {requested}."),
        data: Some(json!({ "supported": SUPPORTED_VERSIONS, "requested": requested })),
    })
}

impl ToolError {
    fn result(&self) -> Value {
        json!({
            "content": [{ "type": "text", "text": self.message }],
            "isError": true,
            "_meta": { "io.pureportal/error": self.code },
        })
    }
}
