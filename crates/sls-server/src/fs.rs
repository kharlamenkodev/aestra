//! Read-only directory listing for the project picker.

use std::path::Path;

use serde::Serialize;

use crate::Failure;

/// One entry of a listed directory.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
}

/// The listing document for one directory.
#[derive(Debug, Serialize)]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
}

/// Lists directories on the server machine, never following symlinks.
pub trait DirectoryListing {
    fn listing(&self, requested: &str) -> Result<Listing, Failure>;
}

/// A lister bound to the user's home directory.
pub struct LocalLister<'a> {
    home: &'a Path,
}

impl<'a> LocalLister<'a> {
    pub fn new(home: &'a Path) -> Self {
        Self { home }
    }
}

impl DirectoryListing for LocalLister<'_> {
    fn listing(&self, requested: &str) -> Result<Listing, Failure> {
        let (selected, refuse_symlinks) = if requested.is_empty() {
            (self.home.to_path_buf(), false)
        } else {
            let candidate = Path::new(requested);
            if !candidate.is_absolute() {
                return Err("the listing path must be absolute".into());
            }
            if candidate
                .components()
                .any(|component| component.as_os_str() == "..")
            {
                return Err("the listing path must not contain ..".into());
            }
            (candidate.to_path_buf(), true)
        };
        let canonical = selected.canonicalize().map_err(|error| -> Failure {
            format!("cannot access {selected:?}: {error}").into()
        })?;
        if refuse_symlinks && canonical != selected {
            return Err("the listing path must not traverse symlinks".into());
        }
        if !canonical.is_dir() {
            return Err("the listing path is not a directory".into());
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&canonical)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type()?.is_dir();
            entries.push(Entry { name, is_dir });
        }
        entries.sort_by(|left, right| {
            right
                .is_dir
                .cmp(&left.is_dir)
                .then_with(|| left.name.cmp(&right.name))
        });
        let parent = canonical
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_string_lossy().into_owned());
        Ok(Listing {
            path: canonical.to_string_lossy().into_owned(),
            parent,
            entries,
        })
    }
}
