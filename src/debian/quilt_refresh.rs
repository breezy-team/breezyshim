//! Refreshing the quilt patches of a package.
use crate::debian::error::Error;
use crate::workingtree::PyWorkingTree;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::path::Path;

/// Refresh the quilt patches in a tree, and commit the result.
///
/// Patches that are already present upstream are dropped.
///
/// # Arguments
/// * `tree` - The packaging tree, which has to contain the upstream source
/// * `committer` - Optional committer identity
/// * `subpath` - Path to the package in the tree
pub fn refresh_quilt_patches(
    tree: &dyn PyWorkingTree,
    committer: Option<&str>,
    subpath: &Path,
) -> Result<(), Error> {
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.quilt_refresh").unwrap();
        let kwargs = PyDict::new(py);
        kwargs.set_item("committer", committer)?;
        kwargs.set_item("subpath", subpath.to_string_lossy())?;
        m.call_method(
            "refresh_quilt_patches",
            (tree.to_object(py),),
            Some(&kwargs),
        )?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debian::tests::{setup, CHANGELOG};
    use crate::tree::{MutableTree, Tree};
    use crate::workingtree::WorkingTree;

    const PATCH: &str = "--- a/README\n+++ b/README\n@@ -1 +1 @@\n-old\n+new\n";

    #[test]
    #[serial_test::serial]
    fn test_refresh_quilt_patches() {
        let Some((env, wt)) = setup() else { return };
        if Python::attach(|py| py.import("breezy.plugins.debian.quilt_refresh").is_err()) {
            return;
        }
        if Python::attach(|py| {
            py.import("shutil")
                .unwrap()
                .call_method1("which", ("quilt",))
                .unwrap()
                .is_none()
        }) {
            return;
        }
        let write = |path: &str, contents: &str| {
            std::fs::write(env.working_dir.join(path), contents).unwrap()
        };
        std::fs::create_dir_all(env.working_dir.join("debian/patches")).unwrap();
        write("debian/changelog", CHANGELOG);
        write("debian/patches/series", "fix.patch\n");
        write("debian/patches/fix.patch", PATCH);
        write("README", "unrelated\n");
        wt.add(
            &[
                "README",
                "debian",
                "debian/changelog",
                "debian/patches",
                "debian/patches/series",
                "debian/patches/fix.patch",
            ]
            .map(Path::new),
        )
        .unwrap();
        wt.build_commit().message("Initial").commit().unwrap();

        match refresh_quilt_patches(&wt, None, Path::new("")) {
            Err(Error::QuiltPatchDoesNotApply(patch)) => assert_eq!(patch, "fix.patch"),
            other => panic!("unexpected result: {:?}", other),
        }

        write("README", "old\n");
        wt.build_commit().message("Update").commit().unwrap();
        refresh_quilt_patches(&wt, None, Path::new("")).unwrap();
        assert!(wt.has_filename(Path::new("debian/patches/fix.patch")));
        assert_eq!(wt.get_file_text(Path::new("README")).unwrap(), b"old\n");
    }
}
