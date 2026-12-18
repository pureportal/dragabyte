use super::{cleanup, scans::Scans};
use crate::{disk::compute_disk_usage, filesystem::path_string};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;
const MAX_PATH: usize = 4096;
const MAX_EXCLUDES: usize = 20;
const MAX_PATTERN: usize = 200;
const DEFAULT_DUPLICATE_SIZE: u64 = 1024 * 1024;

pub(super) struct ToolError {
    pub code: &'static str,
    pub message: String,
}

impl ToolError {
    fn with(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::with("invalid_input", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::with("not_found", message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::with("forbidden", message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::with("unavailable", message)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Read,
    Delete,
}

pub(super) struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    effect: Effect,
    input: fn() -> Value,
    output: fn() -> Value,
    run: fn(&mut Scans, Value) -> Result<Value, ToolError>,
}

impl Tool {
    pub fn confirmation(&self, arguments: &Value) -> Result<Option<String>, ToolError> {
        if self.effect != Effect::Delete {
            return Ok(None);
        }
        let arguments: PathArguments = parse(arguments.clone())?;
        let path = deletable_path(&arguments.path)?;
        Ok(Some(format!(
            "Move {} to the recycle bin?",
            path_string(&path)
        )))
    }

    pub fn run(&self, scans: &mut Scans, arguments: &Value) -> Result<Value, ToolError> {
        (self.run)(scans, arguments.clone())
    }

    fn definition(&self) -> Value {
        let delete = self.effect == Effect::Delete;
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": (self.input)(),
            "outputSchema": (self.output)(),
            "annotations": {
                "title": self.title,
                "readOnlyHint": !delete,
                "destructiveHint": delete,
                "idempotentHint": true,
                "openWorldHint": false,
            },
        })
    }
}

pub(super) fn definitions() -> Vec<Value> {
    TOOLS.iter().map(Tool::definition).collect()
}

pub(super) fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

const TOOLS: [Tool; 7] = [
    Tool {
        name: "list_drives",
        title: "List drives",
        description: "The drives of this computer with their total and free space.",
        effect: Effect::Read,
        input: no_arguments,
        output: drives_output,
        run: list_drives,
    },
    Tool {
        name: "scan_folder",
        title: "Scan a folder",
        description: "Scans a folder and everything in it, then returns its size, file and folder counts and its largest entries. The other tools reuse the scan; scan again after files change.",
        effect: Effect::Read,
        input: scan_input,
        output: scan_output,
        run: scan_folder,
    },
    Tool {
        name: "get_item",
        title: "Get a file or folder",
        description: "Size, modification time and, for a scanned folder, file and folder counts of one file or folder.",
        effect: Effect::Read,
        input: path_input,
        output: entry_schema,
        run: get_item,
    },
    Tool {
        name: "list_largest_items",
        title: "List the largest items",
        description: "The largest files or folders anywhere inside a folder, largest first. Scans the folder when no scan covers it.",
        effect: Effect::Read,
        input: largest_input,
        output: || list_output(entry_schema()),
        run: list_largest_items,
    },
    Tool {
        name: "find_duplicates",
        title: "Find duplicate files",
        description: "Groups of files inside a folder with identical content, the groups that free the most space first. Compares only files of at least minSizeBytes (1 MiB when omitted); lower it to find copies of small files such as documents. Scans the folder when no scan covers it.",
        effect: Effect::Read,
        input: duplicates_input,
        output: || list_output(duplicate_schema()),
        run: find_duplicates,
    },
    Tool {
        name: "suggest_cleanup",
        title: "Suggest what to clean up",
        description: "Caches, temporary files, build output, old large files and installers in Downloads inside a folder, largest first, each with the reason. Check each before deleting it. Scans the folder when no scan covers it.",
        effect: Effect::Read,
        input: cleanup_input,
        output: || list_output(suggestion_schema()),
        run: suggest_cleanup,
    },
    Tool {
        name: "delete_item",
        title: "Move to the recycle bin",
        description: "Moves a file or folder to the recycle bin (the Trash on macOS and Linux) after the user confirms. Nothing is deleted permanently.",
        effect: Effect::Delete,
        input: path_input,
        output: deleted_output,
        run: delete_item,
    },
];

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn no_arguments() -> Value {
    object(json!({}), &[])
}

fn path_property() -> Value {
    json!({ "type": "string", "minLength": 1, "maxLength": MAX_PATH, "description": "Absolute path of a folder or file." })
}

fn limit_property() -> Value {
    json!({ "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "description": "20 when omitted." })
}

fn cursor_property() -> Value {
    json!({ "type": "string", "maxLength": 20, "description": "nextCursor of the previous page." })
}

fn path_input() -> Value {
    object(json!({ "path": path_property() }), &["path"])
}

fn scan_input() -> Value {
    object(
        json!({
            "path": path_property(),
            "exclude": {
                "type": "array",
                "maxItems": MAX_EXCLUDES,
                "items": { "type": "string", "maxLength": MAX_PATTERN },
                "description": "Case-insensitive regular expressions of paths to leave out, with their contents.",
            },
        }),
        &["path"],
    )
}

fn largest_input() -> Value {
    object(
        json!({
            "path": path_property(),
            "kind": { "type": "string", "enum": ["files", "folders"], "description": "files when omitted." },
            "limit": limit_property(),
            "cursor": cursor_property(),
        }),
        &["path"],
    )
}

fn duplicates_input() -> Value {
    object(
        json!({
            "path": path_property(),
            "minSizeBytes": { "type": "integer", "minimum": 1, "description": "Smallest file size to compare; 1 MiB when omitted." },
            "limit": limit_property(),
            "cursor": cursor_property(),
        }),
        &["path"],
    )
}

fn cleanup_input() -> Value {
    object(
        json!({
            "path": path_property(),
            "limit": limit_property(),
            "cursor": cursor_property(),
        }),
        &["path"],
    )
}

fn list_output(item: Value) -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": { "type": "array", "items": item },
            "nextCursor": { "type": ["string", "null"] },
        },
        "required": ["items", "nextCursor"],
    })
}

fn drives_output() -> Value {
    list_output(json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "totalBytes": { "type": "integer" },
            "freeBytes": { "type": "integer" },
        },
        "required": ["path", "totalBytes", "freeBytes"],
    }))
}

fn entry_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "name": { "type": "string" },
            "kind": { "type": "string", "enum": ["file", "folder"] },
            "sizeBytes": { "type": ["integer", "null"], "description": "null for a folder no scan covers." },
            "modified": { "type": ["integer", "null"], "description": "Milliseconds since the Unix epoch." },
            "fileCount": { "type": ["integer", "null"] },
            "folderCount": { "type": ["integer", "null"] },
        },
        "required": ["path", "name", "kind", "sizeBytes"],
    })
}

fn scan_output() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "totalBytes": { "type": "integer" },
            "fileCount": { "type": "integer" },
            "folderCount": { "type": "integer" },
            "skippedEntries": { "type": "integer", "description": "Entries that could not be read; totals leave them out." },
            "durationMs": { "type": "integer" },
            "largest": { "type": "array", "items": entry_schema() },
        },
        "required": ["path", "totalBytes", "fileCount", "folderCount", "skippedEntries", "durationMs", "largest"],
    })
}

fn duplicate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "sizeBytes": { "type": "integer" },
            "reclaimableBytes": { "type": "integer", "description": "Space freed by keeping one copy." },
            "paths": { "type": "array", "items": { "type": "string" } },
        },
        "required": ["sizeBytes", "reclaimableBytes", "paths"],
    })
}

fn suggestion_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "kind": { "type": "string", "enum": ["file", "folder"] },
            "reason": { "type": "string" },
            "sizeBytes": { "type": "integer" },
        },
        "required": ["path", "kind", "reason", "sizeBytes"],
    })
}

fn deleted_output() -> Value {
    json!({
        "type": "object",
        "properties": { "id": { "type": "string", "description": "Path of the item moved to the recycle bin." } },
        "required": ["id"],
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathArguments {
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScanArguments {
    path: String,
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ItemKind {
    #[default]
    Files,
    Folders,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LargestArguments {
    path: String,
    #[serde(default)]
    kind: ItemKind,
    limit: Option<usize>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DuplicateArguments {
    path: String,
    min_size_bytes: Option<u64>,
    limit: Option<usize>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CleanupArguments {
    path: String,
    limit: Option<usize>,
    cursor: Option<String>,
}

fn parse<T: DeserializeOwned>(arguments: Value) -> Result<T, ToolError> {
    serde_json::from_value(arguments)
        .map_err(|error| ToolError::invalid_input(format!("Invalid input: {error}.")))
}

fn existing_path(path: &str) -> Result<PathBuf, ToolError> {
    if path.is_empty() || path.len() > MAX_PATH {
        return Err(ToolError::invalid_input(format!(
            "path must have 1 to {MAX_PATH} characters."
        )));
    }
    if !Path::new(path).is_absolute() {
        return Err(ToolError::invalid_input(format!(
            "{path} is not an absolute path."
        )));
    }
    fs::canonicalize(path)
        .map(|canonical| PathBuf::from(path_string(&canonical)))
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => ToolError::not_found(format!("{path} does not exist.")),
            io::ErrorKind::PermissionDenied => {
                ToolError::forbidden(format!("{path} cannot be read."))
            }
            _ => ToolError::invalid_input(format!("{path} cannot be opened: {error}.")),
        })
}

fn deletable_path(path: &str) -> Result<PathBuf, ToolError> {
    let path = existing_path(path)?;
    if path.parent().is_none() {
        return Err(ToolError::forbidden(
            "Drives cannot be moved to the recycle bin.",
        ));
    }
    Ok(path)
}

fn folder_path(path: &str) -> Result<PathBuf, ToolError> {
    let path = existing_path(path)?;
    if !path.is_dir() {
        return Err(ToolError::invalid_input(format!(
            "{} is a file; choose a folder.",
            path_string(&path)
        )));
    }
    Ok(path)
}

fn limit(limit: Option<usize>) -> Result<usize, ToolError> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT);
    if (1..=MAX_LIMIT).contains(&limit) {
        Ok(limit)
    } else {
        Err(ToolError::invalid_input(format!(
            "limit must be between 1 and {MAX_LIMIT}."
        )))
    }
}

fn offset(cursor: Option<String>) -> Result<usize, ToolError> {
    cursor.map_or(Ok(0), |cursor| {
        cursor
            .parse()
            .map_err(|_| ToolError::invalid_input("cursor is not a cursor this server returned."))
    })
}

fn page(items: Vec<Value>, offset: usize, limit: usize) -> Value {
    let next = (offset + limit < items.len()).then(|| (offset + limit).to_string());
    let items: Vec<Value> = items.into_iter().skip(offset).take(limit).collect();
    json!({ "items": items, "nextCursor": next })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn list_drives(_: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    parse::<NoArguments>(arguments)?;
    let roots: Vec<PathBuf> = if cfg!(windows) {
        ('C'..='Z')
            .map(|letter| PathBuf::from(format!("{letter}:\\")))
            .filter(|root| root.exists())
            .collect()
    } else {
        vec![PathBuf::from("/")]
    };
    let items: Vec<Value> = roots
        .iter()
        .filter_map(|root| compute_disk_usage(root).ok())
        .map(|usage| {
            json!({ "path": usage.path, "totalBytes": usage.total_bytes, "freeBytes": usage.free_bytes })
        })
        .collect();
    Ok(json!({ "items": items, "nextCursor": null }))
}

fn scan_folder(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: ScanArguments = parse(arguments)?;
    if arguments.exclude.len() > MAX_EXCLUDES
        || arguments
            .exclude
            .iter()
            .any(|pattern| pattern.len() > MAX_PATTERN)
    {
        return Err(ToolError::invalid_input(format!(
            "exclude takes at most {MAX_EXCLUDES} patterns of {MAX_PATTERN} characters."
        )));
    }
    let root = folder_path(&arguments.path)?;
    Ok(scans.scan(root, &arguments.exclude)?.summary())
}

fn get_item(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: PathArguments = parse(arguments)?;
    let path = existing_path(&arguments.path)?;
    if let Some(entry) = scans.entry(&path) {
        return Ok(entry);
    }
    let metadata = fs::metadata(&path).map_err(|error| {
        ToolError::forbidden(format!("{} cannot be read: {error}.", path_string(&path)))
    })?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as u64);
    Ok(json!({
        "path": path_string(&path),
        "name": path.file_name().map_or_else(|| path_string(&path), |name| name.to_string_lossy().into_owned()),
        "kind": if metadata.is_dir() { "folder" } else { "file" },
        "sizeBytes": (!metadata.is_dir()).then_some(metadata.len()),
        "modified": modified,
    }))
}

fn list_largest_items(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: LargestArguments = parse(arguments)?;
    let limit = limit(arguments.limit)?;
    let offset = offset(arguments.cursor)?;
    let (scan, folder) = scans.folder(folder_path(&arguments.path)?)?;
    let items = match arguments.kind {
        ItemKind::Files => scan.largest_files(folder),
        ItemKind::Folders => scan.largest_folders(folder),
    };
    Ok(page(items, offset, limit))
}

fn find_duplicates(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: DuplicateArguments = parse(arguments)?;
    let limit = limit(arguments.limit)?;
    let offset = offset(arguments.cursor)?;
    let min_size = arguments
        .min_size_bytes
        .unwrap_or(DEFAULT_DUPLICATE_SIZE)
        .max(1);
    let (scan, folder) = scans.folder(folder_path(&arguments.path)?)?;
    Ok(page(
        cleanup::duplicates(scan, folder, min_size),
        offset,
        limit,
    ))
}

fn suggest_cleanup(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: CleanupArguments = parse(arguments)?;
    let limit = limit(arguments.limit)?;
    let offset = offset(arguments.cursor)?;
    let (scan, folder) = scans.folder(folder_path(&arguments.path)?)?;
    Ok(page(
        cleanup::suggestions(scan, folder, now_ms()),
        offset,
        limit,
    ))
}

fn delete_item(scans: &mut Scans, arguments: Value) -> Result<Value, ToolError> {
    let arguments: PathArguments = parse(arguments)?;
    let path = deletable_path(&arguments.path)?;
    trash::delete(&path).map_err(|error| {
        ToolError::forbidden(format!(
            "{} could not be moved to the recycle bin: {error}.",
            path_string(&path)
        ))
    })?;
    scans.forget(&path);
    Ok(json!({ "id": path_string(&path) }))
}
