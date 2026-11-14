use crate::Failure;
use std::path::{Path, PathBuf};

/// Canonical project selection behavior.
pub trait Directory {
    /// Resolve an existing absolute directory, rejecting files and relative inputs.
    fn canonical(&self) -> Result<PathBuf, Failure>;
}

/// A project directory selected by a client, independent of the server's working directory.
pub struct ProjectDirectory<'a> {
    root: &'a Path,
}

impl<'a> ProjectDirectory<'a> {
    /// Bind the selected path without touching the filesystem.
    pub fn new(root: &'a Path) -> Self {
        Self { root }
    }
}

impl Directory for ProjectDirectory<'_> {
    fn canonical(&self) -> Result<PathBuf, Failure> {
        if !self.root.is_absolute() {
            return Err("project root must be absolute".into());
        }
        let root = self.root.canonicalize()?;
        if !root.is_dir() {
            return Err("project root must be a directory".into());
        }
        Ok(root)
    }
}

#[cfg(test)]
mod tests {
    use super::{Directory, ProjectDirectory};
    use crate::Failure;
    use std::path::Path;

    trait Observation {
        fn agrees(&self) -> Result<bool, Failure>;
    }
    struct SelectedRoot<'a> {
        scenario: &'a str,
    }
    impl<'a> SelectedRoot<'a> {
        fn new(scenario: &'a str) -> Self {
            Self { scenario }
        }
    }
    impl Observation for SelectedRoot<'_> {
        fn agrees(&self) -> Result<bool, Failure> {
            let directory = tempfile::tempdir()?;
            match self.scenario {
                "relative" => Ok(ProjectDirectory::new(Path::new("relative"))
                    .canonical()
                    .is_err()),
                "missing" => Ok(ProjectDirectory::new(&directory.path().join("absent"))
                    .canonical()
                    .is_err()),
                "file" => {
                    let path = directory.path().join("file");
                    std::fs::write(&path, "not a directory")?;
                    Ok(ProjectDirectory::new(&path).canonical().is_err())
                }
                _ => {
                    let alias = directory.path().join("alias");
                    let root = directory.path().join("project");
                    std::fs::create_dir(&root)?;
                    std::os::unix::fs::symlink(&root, &alias)?;
                    Ok(ProjectDirectory::new(&alias).canonical()? == root.canonicalize()?)
                }
            }
        }
    }

    #[test]
    fn resolves_symlink_aliases_to_the_same_project_root() {
        assert!(
            SelectedRoot::new("alias")
                .agrees()
                .expect("resolve owned directory aliases"),
            "symlink aliases must share one canonical project identity"
        );
    }
    #[test]
    fn rejects_relative_selection() {
        assert!(
            SelectedRoot::new("relative")
                .agrees()
                .expect("reject relative input"),
            "a selected project must be absolute"
        );
    }
    #[test]
    fn rejects_missing_directories() {
        assert!(
            SelectedRoot::new("missing")
                .agrees()
                .expect("reject missing input"),
            "project selection must not invent directories"
        );
    }
    #[test]
    fn rejects_file_roots() {
        assert!(
            SelectedRoot::new("file").agrees().expect("reject a file"),
            "a project root must represent a directory"
        );
    }
}
