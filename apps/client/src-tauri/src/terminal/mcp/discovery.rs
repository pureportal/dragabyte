use crate::filesystem::path_string;
use pureportal_discovery::{
    discovery_file_path, register_local_server, unregister_local_server, LocalServer,
};

const SLUG: &str = "dragabyte";

pub(in crate::terminal) fn install() -> Result<u8, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let path = discovery_file_path().map_err(|error| error.to_string())?;
    register_local_server(
        &path,
        SLUG,
        &LocalServer::Command {
            name: "Dragabyte".to_owned(),
            command: path_string(&executable),
            args: vec!["mcp".to_owned()],
        },
    )
    .map_err(|error| error.to_string())?;
    println!("Added Dragabyte to {}", path.display());
    Ok(0)
}

pub(in crate::terminal) fn uninstall() -> Result<u8, String> {
    let path = discovery_file_path().map_err(|error| error.to_string())?;
    unregister_local_server(&path, SLUG).map_err(|error| error.to_string())?;
    println!("Removed Dragabyte from {}", path.display());
    Ok(0)
}
