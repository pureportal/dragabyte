use super::scans::Scan;
use serde_json::{json, Value};
use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    fs::File,
    hash::Hasher,
    io::{self, Read},
    path::Path,
};

const MIB: u64 = 1024 * 1024;
const OLD_FILE_BYTES: u64 = 100 * MIB;
const OLD_FILE_AGE_MS: u64 = 365 * 24 * 60 * 60 * 1000;
const DOWNLOAD_BYTES: u64 = 10 * MIB;
const DOWNLOAD_EXTENSIONS: [&str; 9] = [
    "7z", "dmg", "exe", "iso", "msi", "pkg", "rar", "zip", "msix",
];

fn content_hash(path: &Path) -> io::Result<u64> {
    let mut file = File::open(path)?;
    let mut hasher = DefaultHasher::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hasher.finish());
        }
        hasher.write(&buffer[..read]);
    }
}

pub(super) fn duplicates(scan: &Scan, folder: usize, min_size: u64) -> Vec<Value> {
    let inside = scan.subtree(folder);
    let mut by_size: HashMap<u64, Vec<&str>> = HashMap::new();
    for file in &scan.index.files {
        if inside[file.parent_id] && file.data.size_bytes >= min_size {
            by_size
                .entry(file.data.size_bytes)
                .or_default()
                .push(&file.data.path);
        }
    }
    let mut groups: Vec<(u64, Vec<&str>)> = Vec::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<u64, Vec<&str>> = HashMap::new();
        for path in paths {
            if let Ok(hash) = content_hash(Path::new(path)) {
                by_hash.entry(hash).or_default().push(path);
            }
        }
        groups.extend(
            by_hash
                .into_values()
                .filter(|same| same.len() > 1)
                .map(|mut same| {
                    same.sort_unstable();
                    (size, same)
                }),
        );
    }
    groups.sort_by(|(left_size, left), (right_size, right)| {
        let reclaimable = |size: u64, paths: &[&str]| size * (paths.len() as u64 - 1);
        reclaimable(*right_size, right)
            .cmp(&reclaimable(*left_size, left))
            .then_with(|| left.cmp(right))
    });
    groups
        .into_iter()
        .map(|(size, paths)| {
            json!({
                "sizeBytes": size,
                "reclaimableBytes": size * (paths.len() as u64 - 1),
                "paths": paths,
            })
        })
        .collect()
}

fn folder_reason(name: &str, path: &str) -> Option<&'static str> {
    match name {
        "node_modules" => Some("Installed JavaScript packages; the package manager restores them."),
        "__pycache__" => Some("Python bytecode cache."),
        ".gradle" => Some("Gradle cache."),
        "Temp" | "temp" | "tmp" => Some("Temporary files."),
        ".cache" | "Cache" | "cache" | "Caches" => Some("Application cache."),
        "target" if Path::new(path).with_file_name("Cargo.toml").is_file() => {
            Some("Rust build output; cargo rebuilds it.")
        }
        _ => None,
    }
}

fn file_reason(path: &str, size: u64, modified: Option<u64>, now_ms: u64) -> Option<&'static str> {
    if size >= OLD_FILE_BYTES
        && modified.is_some_and(|modified| now_ms.saturating_sub(modified) > OLD_FILE_AGE_MS)
    {
        return Some("Large file not changed for over a year.");
    }
    let path = Path::new(path);
    let installer = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            DOWNLOAD_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        });
    let in_downloads = path
        .components()
        .any(|component| component.as_os_str().eq_ignore_ascii_case("Downloads"));
    (installer && in_downloads && size >= DOWNLOAD_BYTES)
        .then_some("Installer or archive in Downloads.")
}

pub(super) fn suggestions(scan: &Scan, folder: usize, now_ms: u64) -> Vec<Value> {
    let inside = scan.subtree(folder);
    let folders = &scan.index.folders;
    let mut covered = vec![false; folders.len()];
    let mut found: Vec<(u64, Value)> = Vec::new();
    for (id, entry) in folders.iter().enumerate() {
        if !inside[id] {
            continue;
        }
        if entry
            .data
            .parent_id
            .is_some_and(|parent| covered[parent] && inside[parent])
        {
            covered[id] = true;
            continue;
        }
        if id == folder || entry.data.size_bytes == 0 {
            continue;
        }
        if let Some(reason) = folder_reason(&entry.data.name, &entry.data.path) {
            covered[id] = true;
            found.push((
                entry.data.size_bytes,
                json!({ "path": entry.data.path, "kind": "folder", "reason": reason, "sizeBytes": entry.data.size_bytes }),
            ));
        }
    }
    for file in &scan.index.files {
        if !inside[file.parent_id] || covered[file.parent_id] {
            continue;
        }
        let data = &file.data;
        if let Some(reason) = file_reason(&data.path, data.size_bytes, data.modified, now_ms) {
            found.push((
                data.size_bytes,
                json!({ "path": data.path, "kind": "file", "reason": reason, "sizeBytes": data.size_bytes }),
            ));
        }
    }
    found.sort_by(|(left, left_item), (right, right_item)| {
        right
            .cmp(left)
            .then_with(|| left_item["path"].as_str().cmp(&right_item["path"].as_str()))
    });
    found.into_iter().map(|(_, item)| item).collect()
}
