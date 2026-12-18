use super::tools::ToolError;
use crate::{
    filesystem::path_string,
    terminal::{
        args::ExploreArgs,
        explorer::Explorer,
        index::{RowId, ScanIndex},
        worker::ScanWorker,
    },
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
};

const SUMMARY_ENTRIES: usize = 10;

pub(super) struct Scan {
    root: PathBuf,
    pub index: ScanIndex,
}

#[derive(Default)]
pub(super) struct Scans {
    scans: Vec<Scan>,
}

impl Scans {
    pub fn scan(&mut self, root: PathBuf, exclude: &[String]) -> Result<&Scan, ToolError> {
        let options = ExploreArgs {
            path: root.clone(),
            exclude: exclude.to_vec(),
            threads: None,
            ascii: true,
            no_color: true,
        };
        let config = options.config().map_err(ToolError::invalid_input)?;
        let worker = ScanWorker::start(root.clone(), config, Arc::new(AtomicBool::new(false)));
        let mut explorer = Explorer::default();
        if let Some(receiver) = worker.receiver.as_ref() {
            for event in receiver {
                explorer.apply(event);
            }
        }
        if let Some(failure) = explorer.failure {
            return Err(ToolError::unavailable(failure));
        }
        self.scans.retain(|scan| !scan.root.starts_with(&root));
        self.scans.push(Scan {
            root,
            index: explorer.index,
        });
        Ok(self.scans.last().expect("just added"))
    }

    pub fn folder(&mut self, path: PathBuf) -> Result<(&Scan, usize), ToolError> {
        let text = path_string(&path);
        let found = self.scans.iter().enumerate().find_map(|(position, scan)| {
            path.starts_with(&scan.root)
                .then(|| {
                    scan.index
                        .folders
                        .iter()
                        .position(|folder| folder.data.path == text)
                })
                .flatten()
                .map(|folder| (position, folder))
        });
        match found {
            Some((position, folder)) => Ok((&self.scans[position], folder)),
            None => Ok((self.scan(path, &[])?, 0)),
        }
    }

    pub fn entry(&self, path: &Path) -> Option<Value> {
        let text = path_string(path);
        self.scans
            .iter()
            .filter(|scan| path.starts_with(&scan.root))
            .find_map(|scan| {
                let index = &scan.index;
                let row = index
                    .folders
                    .iter()
                    .position(|folder| folder.data.path == text)
                    .map(RowId::Folder)
                    .or_else(|| {
                        index
                            .files
                            .iter()
                            .position(|file| file.data.path == text)
                            .map(RowId::File)
                    })?;
                Some(scan.describe(row))
            })
    }

    pub fn forget(&mut self, path: &Path) {
        self.scans
            .retain(|scan| !path.starts_with(&scan.root) && !scan.root.starts_with(path));
    }
}

impl Scan {
    pub fn subtree(&self, folder: usize) -> Vec<bool> {
        let mut inside = vec![false; self.index.folders.len()];
        for (id, entry) in self.index.folders.iter().enumerate() {
            inside[id] = id == folder || entry.data.parent_id.is_some_and(|parent| inside[parent]);
        }
        inside
    }

    pub fn describe(&self, row: RowId) -> Value {
        match row {
            RowId::Folder(id) => {
                let folder = &self.index.folders[id].data;
                json!({
                    "path": folder.path,
                    "name": folder.name,
                    "kind": "folder",
                    "sizeBytes": folder.size_bytes,
                    "modified": null,
                    "fileCount": folder.file_count,
                    "folderCount": folder.dir_count,
                })
            }
            RowId::File(id) => {
                let file = &self.index.files[id].data;
                json!({
                    "path": file.path,
                    "name": file.name,
                    "kind": "file",
                    "sizeBytes": file.size_bytes,
                    "modified": file.modified,
                })
            }
        }
    }

    pub fn largest_files(&self, folder: usize) -> Vec<Value> {
        let inside = self.subtree(folder);
        let mut files: Vec<usize> = (0..self.index.files.len())
            .filter(|&id| inside[self.index.files[id].parent_id])
            .collect();
        files.sort_by(|&left, &right| {
            let (left, right) = (&self.index.files[left].data, &self.index.files[right].data);
            right
                .size_bytes
                .cmp(&left.size_bytes)
                .then_with(|| left.path.cmp(&right.path))
        });
        files
            .into_iter()
            .map(|id| self.describe(RowId::File(id)))
            .collect()
    }

    pub fn largest_folders(&self, folder: usize) -> Vec<Value> {
        let inside = self.subtree(folder);
        let mut folders: Vec<usize> = (0..self.index.folders.len())
            .filter(|&id| id != folder && inside[id])
            .collect();
        folders.sort_by(|&left, &right| {
            let (left, right) = (
                &self.index.folders[left].data,
                &self.index.folders[right].data,
            );
            right
                .size_bytes
                .cmp(&left.size_bytes)
                .then_with(|| left.path.cmp(&right.path))
        });
        folders
            .into_iter()
            .map(|id| self.describe(RowId::Folder(id)))
            .collect()
    }

    pub fn summary(&self) -> Value {
        let mut largest = self.largest_folders(0);
        largest.extend(self.largest_files(0));
        largest.sort_by(|left, right| right["sizeBytes"].as_u64().cmp(&left["sizeBytes"].as_u64()));
        largest.truncate(SUMMARY_ENTRIES);
        json!({
            "path": path_string(&self.root),
            "totalBytes": self.index.total_bytes,
            "fileCount": self.index.file_count,
            "folderCount": self.index.dir_count,
            "skippedEntries": self.index.skipped_entries,
            "durationMs": self.index.duration_ms as u64,
            "largest": largest,
        })
    }
}
