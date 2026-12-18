use dragabyte::filesystem::path_string;
use serde::Serialize;
use std::env::consts::EXE_SUFFIX;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

const LINK_SCHEMES: [&str; 3] = ["machdoch://", "vscode:", "cursor://"];

#[derive(Debug, Serialize)]
pub struct AgentServer {
    command: String,
    args: Vec<String>,
}

#[tauri::command]
pub fn agent_server() -> Result<AgentServer, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let directory = executable
        .parent()
        .ok_or("Dragabyte could not find its install folder.")?;
    Ok(AgentServer {
        command: path_string(&directory.join(format!("dragabyte-cli{EXE_SUFFIX}"))),
        args: vec!["mcp".to_owned()],
    })
}

#[tauri::command]
pub fn open_agent_link<R: Runtime>(app: AppHandle<R>, href: String) -> Result<(), String> {
    if !LINK_SCHEMES.iter().any(|scheme| href.starts_with(scheme)) {
        return Err(format!("{href} is not an agent link."));
    }
    app.opener()
        .open_url(href, None::<&str>)
        .map_err(|error| error.to_string())
}
