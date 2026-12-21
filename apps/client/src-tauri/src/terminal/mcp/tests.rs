use super::{Peer, Session};
use crate::filesystem::path_string;
use serde_json::{json, Value};
use std::{fs, path::Path};

struct Answering(Value);

impl Peer for Answering {
    fn ask(&mut self, method: &str, _: Value) -> Result<Value, String> {
        assert_eq!(method, "elicitation/create");
        Ok(self.0.clone())
    }
}

fn modern_meta(elicitation: bool) -> Value {
    let capabilities = if elicitation {
        json!({ "elicitation": {} })
    } else {
        json!({})
    };
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": capabilities,
    })
}

fn request(session: &mut Session, peer: &mut dyn Peer, method: &str, params: Value) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    session.handle(&line, peer).expect("an answer")
}

fn call(session: &mut Session, name: &str, arguments: Value) -> Value {
    request(
        session,
        &mut Answering(Value::Null),
        "tools/call",
        json!({ "name": name, "arguments": arguments, "_meta": modern_meta(true) }),
    )["result"]
        .clone()
}

fn canonical(path: &Path) -> String {
    path_string(&fs::canonicalize(path).unwrap())
}

#[test]
fn lists_tools_with_annotations_and_cache_hints() {
    let mut session = Session::default();
    let listed = request(
        &mut session,
        &mut Answering(Value::Null),
        "tools/list",
        json!({ "_meta": modern_meta(false) }),
    );
    let result = &listed["result"];
    assert_eq!(result["cacheScope"], "private");
    assert_eq!(result["resultType"], "complete");
    let tools = result["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 7);
    for tool in tools {
        assert!(tool["outputSchema"].is_object(), "{}", tool["name"]);
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
    let delete = tools
        .iter()
        .find(|tool| tool["name"] == "delete_item")
        .unwrap();
    assert_eq!(delete["annotations"]["destructiveHint"], true);
    assert_eq!(delete["annotations"]["readOnlyHint"], false);
}

#[test]
fn lists_the_tools_of_the_committed_snapshot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../openapi/dragabyte.tools.json");
    let committed: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut session = Session::default();
    let listed = request(
        &mut session,
        &mut Answering(Value::Null),
        "tools/list",
        json!({ "_meta": modern_meta(false) }),
    );
    assert_eq!(
        listed["result"]["tools"], committed["tools"],
        "tools/list differs from openapi/dragabyte.tools.json"
    );
}

#[test]
fn finds_large_items_duplicates_and_cleanup() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::create_dir_all(root.join("app/node_modules/pkg")).unwrap();
    fs::write(root.join("app/node_modules/pkg/index.js"), vec![1u8; 4096]).unwrap();
    fs::write(root.join("a.bin"), vec![7u8; 3000]).unwrap();
    fs::write(root.join("b.bin"), vec![7u8; 3000]).unwrap();
    fs::write(root.join("c.bin"), vec![8u8; 3000]).unwrap();
    let mut session = Session::default();
    let scanned = call(
        &mut session,
        "scan_folder",
        json!({ "path": canonical(root) }),
    );
    assert_eq!(scanned["structuredContent"]["fileCount"], 4);
    let largest = call(
        &mut session,
        "list_largest_items",
        json!({ "path": canonical(root), "limit": 1 }),
    );
    assert_eq!(largest["structuredContent"]["items"][0]["name"], "index.js");
    assert_eq!(largest["structuredContent"]["nextCursor"], "1");
    let duplicates = call(
        &mut session,
        "find_duplicates",
        json!({ "path": canonical(root), "minSizeBytes": 1 }),
    );
    let groups = duplicates["structuredContent"]["items"].as_array().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["reclaimableBytes"], 3000);
    let cleanup = call(
        &mut session,
        "suggest_cleanup",
        json!({ "path": canonical(root) }),
    );
    assert_eq!(
        cleanup["structuredContent"]["items"][0]["path"],
        canonical(&root.join("app/node_modules"))
    );
}

#[test]
fn reports_failures_with_a_shared_code() {
    let mut session = Session::default();
    let missing = std::env::temp_dir().join("dragabyte-folder-that-does-not-exist");
    let result = call(
        &mut session,
        "get_item",
        json!({ "path": missing.to_string_lossy() }),
    );
    assert_eq!(result["isError"], true);
    assert_eq!(result["_meta"]["io.pureportal/error"], "not_found");
    assert!(result.get("structuredContent").is_none());
    let relative = call(&mut session, "get_item", json!({ "path": "relative" }));
    assert_eq!(relative["_meta"]["io.pureportal/error"], "invalid_input");
    let unknown = call(&mut session, "list_drives", json!({ "extra": true }));
    assert_eq!(unknown["_meta"]["io.pureportal/error"], "invalid_input");
}

#[test]
fn deletion_waits_for_confirmation() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("old.log");
    fs::write(&file, "old").unwrap();
    let target = canonical(&file);
    let mut session = Session::default();
    let mut peer = Answering(Value::Null);
    let delete = |meta: Value, extra: Value| {
        let mut params =
            json!({ "name": "delete_item", "arguments": { "path": target }, "_meta": meta });
        for (key, value) in extra.as_object().unwrap() {
            params[key] = value.clone();
        }
        params
    };

    let blind = request(
        &mut session,
        &mut peer,
        "tools/call",
        delete(modern_meta(false), json!({})),
    );
    assert_eq!(blind["result"]["_meta"]["io.pureportal/error"], "forbidden");

    let asked = request(
        &mut session,
        &mut peer,
        "tools/call",
        delete(modern_meta(true), json!({})),
    );
    assert_eq!(asked["result"]["resultType"], "input_required");
    assert_eq!(
        asked["result"]["inputRequests"]["confirm"]["method"],
        "elicitation/create"
    );
    let declined = request(
        &mut session,
        &mut peer,
        "tools/call",
        delete(
            modern_meta(true),
            json!({ "requestState": asked["result"]["requestState"], "inputResponses": { "confirm": { "action": "decline" } } }),
        ),
    );
    assert_eq!(
        declined["result"]["_meta"]["io.pureportal/error"],
        "forbidden"
    );
    assert!(file.exists());

    let mut legacy = Session::default();
    request(
        &mut legacy,
        &mut peer,
        "initialize",
        json!({ "protocolVersion": "2025-11-25", "capabilities": { "elicitation": {} } }),
    );
    let mut declining = Answering(json!({ "action": "decline" }));
    let refused = request(
        &mut legacy,
        &mut declining,
        "tools/call",
        json!({ "name": "delete_item", "arguments": { "path": target } }),
    );
    assert_eq!(
        refused["result"]["_meta"]["io.pureportal/error"],
        "forbidden"
    );
    assert!(file.exists());

    let asked = request(
        &mut session,
        &mut peer,
        "tools/call",
        delete(modern_meta(true), json!({})),
    );
    let confirmed = request(
        &mut session,
        &mut peer,
        "tools/call",
        delete(
            modern_meta(true),
            json!({ "requestState": asked["result"]["requestState"], "inputResponses": { "confirm": { "action": "accept", "content": { "confirm": true } } } }),
        ),
    );
    assert_eq!(confirmed["result"]["structuredContent"]["id"], target);
    assert!(!file.exists());
}
