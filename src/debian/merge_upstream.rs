use crate::branch::PyBranch;
use crate::debian::error::Error;
use crate::debian::upstream::{PristineTarSource, PyUpstreamSource};
use crate::debian::TarballKind;
use crate::error::Error as BrzError;
use crate::tree::{Conflict, PyTree};
use crate::workingtree::PyWorkingTree;
use crate::RevisionId;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// An upstream version to import, with the tarballs for it.
pub struct UpstreamImport<'a> {
    /// Paths of the tarballs.
    pub tarball_filenames: &'a [&'a Path],
    /// Name of the source package.
    pub package: &'a str,
    /// Upstream version to import.
    pub version: &'a str,
    /// Upstream version currently in the tree.
    pub current_version: Option<&'a str>,
    /// Upstream branch to merge from.
    pub upstream_branch: Option<&'a dyn PyBranch>,
    /// Upstream revisions for the version.
    pub upstream_revisions: Option<&'a HashMap<TarballKind, (RevisionId, PathBuf)>>,
    /// Merge type to use.
    pub merge_type: Option<&'a str>,
    /// Whether to merge even if the upstream branch has already been merged.
    pub force: bool,
    /// Whether to create a pristine-tar branch if there is none.
    pub force_pristine_tar: bool,
    /// Committer identity to use.
    pub committer: Option<&'a str>,
    /// Patterns for files to leave out.
    pub files_excluded: Option<&'a [&'a Path]>,
}

/// An imported upstream component: (component, tag, revid, pristine_tar_imported, subpath)
pub type ImportedRevision = (TarballKind, String, RevisionId, Option<bool>, PathBuf);

impl<'a> UpstreamImport<'a> {
    /// Create an `UpstreamImport` for the required fields, with optional fields unset.
    pub fn new(tarball_filenames: &'a [&'a Path], package: &'a str, version: &'a str) -> Self {
        Self {
            tarball_filenames,
            package,
            version,
            current_version: None,
            upstream_branch: None,
            upstream_revisions: None,
            merge_type: None,
            force: false,
            force_pristine_tar: false,
            committer: None,
            files_excluded: None,
        }
    }

    fn to_kwargs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        fn to_strings(paths: &[&Path]) -> Vec<String> {
            paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        }

        let kwargs = PyDict::new(py);
        kwargs.set_item("tarball_filenames", to_strings(self.tarball_filenames))?;
        kwargs.set_item("package", self.package)?;
        kwargs.set_item("version", self.version)?;
        kwargs.set_item("current_version", self.current_version)?;
        kwargs.set_item(
            "upstream_branch",
            self.upstream_branch.map(|b| b.to_object(py)),
        )?;
        let upstream_revisions = self.upstream_revisions.map(|revisions| {
            revisions
                .iter()
                .map(|(k, (r, p))| (k.clone(), (r.clone(), p.to_string_lossy().to_string())))
                .collect::<HashMap<_, _>>()
        });
        kwargs.set_item("upstream_revisions", upstream_revisions)?;
        kwargs.set_item("merge_type", self.merge_type)?;
        kwargs.set_item("force", self.force)?;
        kwargs.set_item("force_pristine_tar", self.force_pristine_tar)?;
        kwargs.set_item("committer", self.committer)?;
        kwargs.set_item("files_excluded", self.files_excluded.map(to_strings))?;
        Ok(kwargs)
    }

    /// Import the tarballs, without merging them into the packaging branch.
    pub fn import(
        &self,
        tree: &dyn PyWorkingTree,
        subpath: &Path,
    ) -> Result<Vec<ImportedRevision>, Error> {
        Python::attach(|py| {
            let m = py.import("breezy.plugins.debian.merge_upstream")?;
            let kwargs = self.to_kwargs(py)?;
            kwargs.set_item("tree", tree.to_object(py))?;
            kwargs.set_item("subpath", subpath.to_string_lossy().to_string())?;
            Ok(m.call_method("do_import", (), Some(&kwargs))?.extract()?)
        })
    }

    /// Import the tarballs and merge them into the packaging branch.
    ///
    /// The merge is left uncommitted in the working tree.
    ///
    /// # Returns
    /// The conflicts from the merge, and the imported revisions
    pub fn merge(
        &self,
        tree: &dyn PyWorkingTree,
    ) -> Result<(Vec<Conflict>, Vec<ImportedRevision>), Error> {
        Python::attach(|py| {
            let m = py.import("breezy.plugins.debian.merge_upstream")?;
            let kwargs = self.to_kwargs(py)?;
            kwargs.set_item("tree", tree.to_object(py))?;
            Ok(m.call_method("do_merge", (), Some(&kwargs))?.extract()?)
        })
    }
}

/// Import new tarballs, without merging them into the packaging branch.
///
/// See the fields of [`UpstreamImport`] for the meaning of the arguments.
#[deprecated(since = "0.8.4", note = "Use `UpstreamImport::import` instead")]
#[allow(clippy::too_many_arguments)]
pub fn do_import(
    tree: &dyn PyWorkingTree,
    subpath: &Path,
    tarball_filenames: &[&Path],
    package: &str,
    version: &str,
    current_version: Option<&str>,
    upstream_branch: &dyn PyBranch,
    upstream_revisions: HashMap<TarballKind, (RevisionId, PathBuf)>,
    merge_type: Option<&str>,
    force: bool,
    force_pristine_tar: bool,
    committer: Option<&str>,
    files_excluded: Option<&[&Path]>,
) -> Result<Vec<ImportedRevision>, Error> {
    UpstreamImport {
        tarball_filenames,
        package,
        version,
        current_version,
        upstream_branch: Some(upstream_branch),
        upstream_revisions: Some(&upstream_revisions),
        merge_type,
        force,
        force_pristine_tar,
        committer,
        files_excluded,
    }
    .import(tree, subpath)
}

/// Merge an upstream version that has already been imported.
///
/// The merge is left uncommitted in the working tree.
///
/// # Arguments
/// * `tree` - Working tree to merge into
/// * `upstream_source` - Source with the imported upstream version
/// * `revision` - Imported revision to merge, or `None` for the last one
///
/// # Returns
/// The conflicts from the merge
pub fn merge_imported_upstream(
    tree: &dyn PyWorkingTree,
    upstream_source: &PristineTarSource,
    revision: Option<&RevisionId>,
) -> Result<Vec<Conflict>, Error> {
    Python::attach(|py| {
        let merge_from = |branch: Py<PyAny>| -> Result<Vec<Conflict>, Error> {
            let kwargs = PyDict::new(py);
            kwargs.set_item("to_revision", revision.cloned())?;
            let conflicts = tree.to_object(py).call_method(
                py,
                "merge_from_branch",
                (branch,),
                Some(&kwargs),
            )?;
            // Older versions of Breezy return the number of conflicts
            if conflicts.bind(py).is_instance_of::<PyList>() {
                Ok(conflicts.extract(py)?)
            } else {
                Ok(tree.conflicts()?)
            }
        };
        match merge_from(upstream_source.branch_py(py)?) {
            // The upstream branch has no commits of its own, but the
            // imported revisions may still be reachable from the packaging
            // branch (typical for merge-mode packages without a separate
            // upstream branch).
            Err(Error::BrzError(BrzError::NoCommits)) => merge_from(tree.branch().to_object(py)),
            result => result,
        }
    })
}

/// Find tarballs for a specific package and version.
///
/// # Arguments
/// * `orig_dir` - Directory containing orig tarballs
/// * `tree` - The working tree
/// * `package` - Package name
/// * `version` - Version string
/// * `locations` - List of additional locations to search for tarballs
///
/// # Returns
/// A list of paths to found tarballs, or an error
pub fn get_tarballs(
    orig_dir: &Path,
    tree: &dyn PyTree,
    package: &str,
    version: &str,
    locations: &[&Path],
) -> Result<Vec<PathBuf>, Error> {
    Python::attach(|py| {
        let m = PyModule::import(py, "breezy.plugins.debian.merge_upstream").unwrap();
        let get_tarballs = m.getattr("get_tarballs").unwrap();
        let locations: Vec<String> = locations
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        Ok(get_tarballs
            .call1((orig_dir, tree.to_object(py), package, version, locations))?
            .extract()?)
    })
}

/// Get revision IDs for already imported upstream versions.
///
/// # Arguments
/// * `upstream_source` - The upstream source to check
/// * `package` - Package name
/// * `new_upstream_version` - The new upstream version being imported
///
/// # Returns
/// A list of imported components
pub fn get_existing_imported_upstream_revids<T: PyUpstreamSource>(
    upstream_source: &T,
    package: &str,
    new_upstream_version: &str,
) -> Result<Vec<ImportedRevision>, Error> {
    Python::attach(|py| {
        let m = PyModule::import(py, "breezy.plugins.debian.merge_upstream").unwrap();
        let get_existing_imported_upstream_revids =
            m.getattr("get_existing_imported_upstream_revids").unwrap();
        Ok(get_existing_imported_upstream_revids
            .call1((upstream_source.as_pyobject(), package, new_upstream_version))?
            .extract()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch::Branch;
    use crate::debian::tests::{setup_format, CHANGELOG};
    use crate::debian::upstream::get_pristine_tar_source;
    use crate::tree::MutableTree;
    use crate::workingtree::{GenericWorkingTree, WorkingTree};

    fn make_tarball(directory: &Path, version: &str, contents: &str) -> PathBuf {
        let name = format!("foo-{}", version);
        std::fs::create_dir(directory.join(&name)).unwrap();
        std::fs::write(directory.join(&name).join("README"), contents).unwrap();
        let path = directory.join(format!("foo_{}.orig.tar.gz", version));
        let status = std::process::Command::new("tar")
            .arg("czf")
            .arg(&path)
            .arg("-C")
            .arg(directory)
            .arg(&name)
            .status()
            .unwrap();
        assert!(status.success());
        path
    }

    fn add_packaging(basedir: &Path, wt: &GenericWorkingTree) {
        std::fs::create_dir(basedir.join("debian")).unwrap();
        std::fs::write(
            basedir.join("debian/changelog"),
            CHANGELOG.replace("1.0", "1.0-1"),
        )
        .unwrap();
        wt.add(&[Path::new("debian"), Path::new("debian/changelog")])
            .unwrap();
        wt.build_commit().message("Add packaging").commit().unwrap();
    }

    fn merge_tarball(
        wt: &GenericWorkingTree,
        tarball: &Path,
        version: &str,
        current_version: Option<&str>,
    ) -> Result<(Vec<Conflict>, Vec<ImportedRevision>), Error> {
        UpstreamImport {
            current_version,
            ..UpstreamImport::new(&[tarball], "foo", version)
        }
        .merge(wt)
    }

    #[test]
    #[serial_test::serial]
    fn test_merge() {
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        let old = make_tarball(env.temp_dir.path(), "1.0", "one\n");
        let new = make_tarball(env.temp_dir.path(), "1.1", "two\n");

        let (conflicts, imported) = merge_tarball(&wt, &old, "1.0", None).unwrap();
        assert!(conflicts.is_empty());
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].0, TarballKind::Orig);
        add_packaging(&env.working_dir, &wt);

        let (conflicts, _) = merge_tarball(&wt, &new, "1.1", Some("1.0")).unwrap();
        assert!(conflicts.is_empty());
        assert_eq!(
            std::fs::read_to_string(env.working_dir.join("README")).unwrap(),
            "two\n"
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_already_imported() {
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        let tarball = make_tarball(env.temp_dir.path(), "1.0", "one\n");
        merge_tarball(&wt, &tarball, "1.0", None).unwrap();
        add_packaging(&env.working_dir, &wt);
        wt.build_commit().message("Merge 1.0").commit().unwrap();

        assert!(matches!(
            merge_tarball(&wt, &tarball, "1.0", Some("1.0")),
            Err(Error::UpstreamAlreadyImported(version)) if version == "1.0"
        ));
    }

    #[test]
    #[serial_test::serial]
    fn test_merge_imported_upstream() {
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        let old = make_tarball(env.temp_dir.path(), "1.0", "one\n");
        let newer = make_tarball(env.temp_dir.path(), "1.1", "two\n");
        merge_tarball(&wt, &old, "1.0", None).unwrap();
        add_packaging(&env.working_dir, &wt);
        let (_, imported) = merge_tarball(&wt, &newer, "1.1", Some("1.0")).unwrap();
        wt.build_commit().message("Merge 1.1").commit().unwrap();

        let source = get_pristine_tar_source(&wt, &wt.branch()).unwrap();
        assert_eq!(source.branch().last_revision(), imported[0].2);
        assert!(matches!(
            merge_imported_upstream(&wt, &source, Some(&imported[0].2)),
            Err(Error::BrzError(BrzError::PointlessMerge))
        ));

        std::fs::write(env.working_dir.join("README"), "local\n").unwrap();
        assert!(matches!(
            merge_tarball(
                &wt,
                &make_tarball(env.temp_dir.path(), "1.2", "three\n"),
                "1.2",
                Some("1.1"),
            ),
            Err(Error::BrzError(BrzError::UncommittedChanges(_)))
        ));
        wt.build_commit().message("Local change").commit().unwrap();
        let conflicts = merge_imported_upstream(&wt, &source, None).unwrap();
        assert_eq!(
            conflicts
                .iter()
                .map(|c| (c.path.as_path(), c.conflict_type.as_str()))
                .collect::<Vec<_>>(),
            vec![(Path::new("README"), "text conflict")]
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_merge_imported_upstream_fallback_to_packaging_branch() {
        // When the pristine-tar source's upstream branch is empty, the
        // merge falls back to looking for the revision on the packaging
        // branch.
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        add_packaging(&env.working_dir, &wt);
        let tip = wt.branch().last_revision();
        let source = get_pristine_tar_source(&wt, &wt.branch()).unwrap();
        assert_eq!(source.branch().last_revision(), RevisionId::null());
        assert!(matches!(
            merge_imported_upstream(&wt, &source, Some(&tip)),
            Err(Error::BrzError(BrzError::PointlessMerge))
        ));
    }

    #[test]
    #[serial_test::serial]
    fn test_import_without_upstream_branch() {
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        let tarball = make_tarball(env.temp_dir.path(), "1.0", "one\n");
        let imported = UpstreamImport::new(&[&tarball], "foo", "1.0")
            .import(&wt, Path::new(""))
            .unwrap();
        assert_eq!(imported.len(), 1);
        assert!(!env.working_dir.join("README").exists());
    }

    #[test]
    #[serial_test::serial]
    #[allow(deprecated)]
    fn test_do_import() {
        let Some((env, wt)) = setup_format("git") else {
            return;
        };
        add_packaging(&env.working_dir, &wt);
        let branch = wt.branch();
        let revid = branch.last_revision();
        let tarball = make_tarball(env.temp_dir.path(), "1.0", "one\n");
        let imported = do_import(
            &wt,
            Path::new(""),
            &[&tarball],
            "foo",
            "1.0",
            None,
            &branch,
            HashMap::from([(TarballKind::Orig, (revid, PathBuf::new()))]),
            None,
            false,
            false,
            None,
            None,
        )
        .unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].0, TarballKind::Orig);
        assert!(!env.working_dir.join("README").exists());
    }
}
