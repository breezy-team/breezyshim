//! Updating the packaging for changes in the upstream source.
use crate::debian::error::Error;
use crate::tree::PyTree;
use crate::workingtree::PyWorkingTree;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::path::Path;

/// Update the packaging to take in the changes between two upstream trees.
///
/// # Arguments
/// * `tree` - The current tree
/// * `old_tree` - The tree before the new upstream version was merged
/// * `subpath` - Path to the package in the tree
/// * `committer` - Optional committer identity
///
/// # Returns
/// Notes about changes that may need attention
pub fn update_packaging(
    tree: &dyn PyWorkingTree,
    old_tree: &dyn PyTree,
    subpath: &Path,
    committer: Option<&str>,
) -> Result<Vec<String>, Error> {
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.update_packaging").unwrap();
        let kwargs = PyDict::new(py);
        kwargs.set_item("subpath", subpath.to_string_lossy())?;
        kwargs.set_item("committer", committer)?;
        Ok(m.call_method(
            "update_packaging",
            (tree.to_object(py), old_tree.to_object(py)),
            Some(&kwargs),
        )?
        .extract()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch::Branch;
    use crate::debian::tests::setup;
    use crate::repository::Repository;
    use crate::tree::MutableTree;
    use crate::workingtree::WorkingTree;

    #[test]
    #[serial_test::serial]
    fn test_update_packaging() {
        let Some((env, wt)) = setup() else { return };
        let revid = wt
            .build_commit()
            .message("Initial")
            .allow_pointless(true)
            .commit()
            .unwrap();
        let old_tree = wt.branch().repository().revision_tree(&revid).unwrap();
        std::fs::write(env.working_dir.join("COPYING"), "license\n").unwrap();
        wt.add(&[Path::new("COPYING")]).unwrap();
        wt.build_commit().message("Add COPYING").commit().unwrap();

        assert_eq!(
            update_packaging(
                &wt,
                &old_tree,
                Path::new(""),
                Some("Joe Tester <joe@example.com>")
            )
            .unwrap(),
            vec!["License file COPYING has changed.".to_string()]
        );
        std::mem::drop(env);
    }
}
