use sls_server::{Directory, Failure, ProjectDirectory};
use std::path::{Path, PathBuf};

/// Project-root resolution contract consumed by project-scoped commands.
pub trait Resolution {
    /// Resolve the canonical project root or fail with the discovery error.
    fn root(&self) -> Result<PathBuf, Failure>;
}

/// The nearest project root found by walking up from a starting directory.
pub struct NearestProject<'a> {
    start: &'a Path,
}

impl<'a> NearestProject<'a> {
    /// Bind the starting directory without touching the filesystem.
    pub fn new(start: &'a Path) -> Self {
        Self { start }
    }
}

impl Resolution for NearestProject<'_> {
    fn root(&self) -> Result<PathBuf, Failure> {
        let mut current = Some(self.start.canonicalize()?);
        while let Some(directory) = current {
            if directory.join(".sls").is_dir() {
                return Ok(directory);
            }
            current = directory.parent().map(Path::to_path_buf);
        }
        Err("not a system level simulator project (or any parent directory): .sls/".into())
    }
}

/// Project resolution honoring an explicit override before walking up.
pub struct ProjectSelection<'a> {
    root: Option<&'a Path>,
    start: &'a Path,
}

impl<'a> ProjectSelection<'a> {
    /// Bind the optional override and the discovery start without resolving them.
    pub fn new(root: Option<&'a Path>, start: &'a Path) -> Self {
        Self { root, start }
    }
}

impl Resolution for ProjectSelection<'_> {
    fn root(&self) -> Result<PathBuf, Failure> {
        match self.root {
            Some(root) => {
                let root = ProjectDirectory::new(root).canonical()?;
                if !root.join(".sls").is_dir() {
                    return Err(
                        "the selected project has no .sls/ store; run `aestra project init` first"
                            .into(),
                    );
                }
                Ok(root)
            }
            None => NearestProject::new(self.start).root(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NearestProject, ProjectSelection, Resolution};
    use sls_server::Failure;
    use std::path::PathBuf;

    trait Evidence<T> {
        fn observed(&self) -> Result<T, Failure>;
    }

    struct Tree {
        directory: tempfile::TempDir,
        start: PathBuf,
    }
    impl Tree {
        fn base(&self) -> Result<PathBuf, Failure> {
            Ok(self.directory.path().canonicalize()?)
        }
    }
    struct MarkedTree;
    impl MarkedTree {
        fn compose(&self) -> Result<Tree, Failure> {
            let directory = tempfile::tempdir()?;
            let root = directory.path().canonicalize()?.join("project");
            let start = root.join("a/b");
            std::fs::create_dir_all(&start)?;
            std::fs::create_dir(root.join(".sls"))?;
            Ok(Tree { directory, start })
        }
    }
    struct Refusal {
        resolution: Result<PathBuf, Failure>,
    }
    impl Refusal {
        fn new(resolution: Result<PathBuf, Failure>) -> Self {
            Self { resolution }
        }
        fn report(&self) -> Result<String, Failure> {
            match &self.resolution {
                Ok(root) => Ok(format!("resolved {}", root.display())),
                Err(refusal) => Ok(refusal.to_string()),
            }
        }
    }

    struct NestedDiscovery;
    impl Evidence<PathBuf> for NestedDiscovery {
        fn observed(&self) -> Result<PathBuf, Failure> {
            let tree = MarkedTree.compose()?;
            Ok(NearestProject::new(&tree.start)
                .root()?
                .strip_prefix(tree.base()?)?
                .to_path_buf())
        }
    }
    struct NearestStore;
    impl Evidence<PathBuf> for NearestStore {
        fn observed(&self) -> Result<PathBuf, Failure> {
            let tree = MarkedTree.compose()?;
            let inner = tree.start.parent().ok_or("nested start directory")?;
            std::fs::create_dir(inner.join(".sls"))?;
            Ok(NearestProject::new(&tree.start)
                .root()?
                .strip_prefix(tree.base()?)?
                .to_path_buf())
        }
    }
    struct BareRefusal;
    impl Evidence<String> for BareRefusal {
        fn observed(&self) -> Result<String, Failure> {
            let directory = tempfile::tempdir()?;
            let bare = directory.path().join("bare");
            std::fs::create_dir(&bare)?;
            Refusal::new(NearestProject::new(&bare).root()).report()
        }
    }
    struct OverrideSelection;
    impl Evidence<PathBuf> for OverrideSelection {
        fn observed(&self) -> Result<PathBuf, Failure> {
            let tree = MarkedTree.compose()?;
            let other = tree.base()?.join("other");
            std::fs::create_dir_all(other.join(".sls"))?;
            Ok(ProjectSelection::new(Some(&other), &tree.start)
                .root()?
                .strip_prefix(tree.base()?)?
                .to_path_buf())
        }
    }
    struct BareOverrideRefusal;
    impl Evidence<String> for BareOverrideRefusal {
        fn observed(&self) -> Result<String, Failure> {
            let tree = MarkedTree.compose()?;
            let bare = tree.base()?.join("bare");
            std::fs::create_dir(&bare)?;
            Refusal::new(ProjectSelection::new(Some(&bare), &tree.start).root()).report()
        }
    }
    struct DiscoveredSelection;
    impl Evidence<PathBuf> for DiscoveredSelection {
        fn observed(&self) -> Result<PathBuf, Failure> {
            let tree = MarkedTree.compose()?;
            Ok(ProjectSelection::new(None, &tree.start)
                .root()?
                .strip_prefix(tree.base()?)?
                .to_path_buf())
        }
    }

    #[test]
    fn discovers_the_project_above_a_nested_directory() {
        assert_eq!(
            NestedDiscovery.observed().expect("walk up"),
            PathBuf::from("project"),
            "discovery must find the .sls/ store of an ancestor directory"
        );
    }
    #[test]
    fn reports_the_nearest_project_when_several_exist() {
        assert_eq!(
            NearestStore.observed().expect("walk up"),
            PathBuf::from("project/a"),
            "discovery must stop at the closest .sls/ store"
        );
    }
    #[test]
    fn explains_the_missing_project_in_a_bare_directory() {
        assert_eq!(
            BareRefusal.observed().expect("walk up"),
            "not a system level simulator project (or any parent directory): .sls/",
            "a bare directory must fail with the contracted git-style message"
        );
    }
    #[test]
    fn honors_an_initialized_project_override() {
        assert_eq!(
            OverrideSelection.observed().expect("resolve the override"),
            PathBuf::from("other"),
            "an initialized explicit project must win over discovery"
        );
    }
    #[test]
    fn refuses_an_override_without_a_project_store() {
        assert_eq!(
            BareOverrideRefusal
                .observed()
                .expect("resolve the override"),
            "the selected project has no .sls/ store; run `aestra project init` first",
            "an uninitialized override must fail rather than become a silent project"
        );
    }
    #[test]
    fn falls_back_to_discovery_without_an_override() {
        assert_eq!(
            DiscoveredSelection
                .observed()
                .expect("resolve by discovery"),
            PathBuf::from("project"),
            "resolution without an override must discover the nearest project"
        );
    }
}
