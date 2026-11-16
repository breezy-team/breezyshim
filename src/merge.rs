//! Tree merging.
use crate::branch::PyBranch;
use crate::graph::Graph;
use crate::hooks::HookDict;
use crate::transform::{Conflict, TreeTransform};
use crate::tree::PyTree;
use crate::RevisionId;
use pyo3::import_exception;
use pyo3::prelude::*;
use pyo3::types::PyDict;

import_exception!(breezy.errors, UnrelatedBranches);

/// Errors that can occur during merge operations.
#[derive(Debug)]
pub enum Error {
    /// Error indicating that the branches being merged are unrelated.
    ///
    /// This occurs when the branches have no common ancestor.
    UnrelatedBranches,
}

impl From<PyErr> for Error {
    fn from(e: PyErr) -> Self {
        Python::attach(|py| {
            if e.is_instance_of::<UnrelatedBranches>(py) {
                Error::UnrelatedBranches
            } else {
                panic!("unexpected error: {:?}", e)
            }
        })
    }
}

/// Represents a merge operation between two branches.
///
/// This struct provides methods to configure and perform merges between branches,
/// including finding the base revision, setting merge parameters, and executing the merge.
pub struct Merger(Py<PyAny>);

/// Types of merge algorithms that can be used.
pub enum MergeType {
    /// Three-way merge algorithm.
    ///
    /// This is the standard merge algorithm that uses a common base revision
    /// and the two branches to be merged.
    Merge3,
}

impl From<Py<PyAny>> for Merger {
    fn from(obj: Py<PyAny>) -> Self {
        Merger(obj)
    }
}

impl Merger {
    /// Create a new merger for merging into a tree.
    ///
    /// # Arguments
    ///
    /// * `branch` - The branch to merge from
    /// * `this_tree` - The tree to merge into
    /// * `revision_graph` - The graph of revisions to use for finding common ancestors
    ///
    /// # Returns
    ///
    /// A new Merger object
    pub fn new<T: PyTree>(branch: &dyn PyBranch, this_tree: &T, revision_graph: &Graph) -> Self {
        Python::attach(|py| {
            let m = py.import("breezy.merge").unwrap();
            let cls = m.getattr("Merger").unwrap();
            let kwargs = PyDict::new(py);
            kwargs
                .set_item("this_tree", this_tree.to_object(py))
                .unwrap();
            kwargs
                .set_item("revision_graph", revision_graph.as_pyobject())
                .unwrap();
            let merger = cls.call((branch.to_object(py),), Some(&kwargs)).unwrap();
            Merger(merger.into())
        })
    }

    /// Find the base revision for the merge.
    ///
    /// # Returns
    ///
    /// The base revision ID if found, or None if the branches are unrelated
    pub fn find_base(&self) -> Result<Option<RevisionId>, crate::error::Error> {
        Python::attach(|py| match self.0.call_method0(py, "find_base") {
            Ok(_py_obj) => Ok(self
                .0
                .getattr(py, "base_rev_id")
                .unwrap()
                .extract(py)
                .unwrap()),
            Err(err) => {
                if err.is_instance_of::<UnrelatedBranches>(py) {
                    Ok(None)
                } else {
                    Err(err)
                }
            }
        })
        .map_err(Into::into)
    }

    /// Set the other revision to merge.
    ///
    /// # Arguments
    ///
    /// * `other_revision` - The revision ID to merge
    /// * `other_branch` - The branch containing the revision
    ///
    /// # Returns
    ///
    /// Ok(()) on success, or an error if the operation fails
    pub fn set_other_revision(
        &mut self,
        other_revision: &RevisionId,
        other_branch: &dyn PyBranch,
    ) -> Result<(), crate::error::Error> {
        Python::attach(|py| {
            self.0.call_method1(
                py,
                "set_other_revision",
                (other_revision.clone(), other_branch.to_object(py)),
            )?;
            Ok(())
        })
    }

    /// Set the base revision for the merge.
    ///
    /// # Arguments
    ///
    /// * `base_revision` - The base revision ID to use
    /// * `base_branch` - The branch containing the base revision
    ///
    /// # Returns
    ///
    /// Ok(()) on success, or an error if the operation fails
    pub fn set_base_revision(
        &mut self,
        base_revision: &RevisionId,
        base_branch: &dyn PyBranch,
    ) -> Result<(), crate::error::Error> {
        Python::attach(|py| {
            self.0.call_method1(
                py,
                "set_base_revision",
                (base_revision.clone(), base_branch.to_object(py)),
            )?;
            Ok(())
        })
    }

    /// Set the merge algorithm to use.
    ///
    /// # Arguments
    ///
    /// * `merge_type` - The merge algorithm to use
    pub fn set_merge_type(&mut self, merge_type: MergeType) {
        Python::attach(|py| {
            let m = py.import("breezy.merge").unwrap();
            let merge_type = match merge_type {
                MergeType::Merge3 => m.getattr("Merge3Merger").unwrap(),
            };
            self.0.setattr(py, "merge_type", merge_type).unwrap();
        })
    }

    /// Set whether the merge runs the merge hooks (`Error::NotImplemented` if Breezy lacks it).
    pub fn set_run_hooks(&mut self, run_hooks: bool) -> Result<(), crate::error::Error> {
        Python::attach(|py| {
            let merger = self.0.bind(py);
            if !merger.hasattr("run_hooks")? {
                return Err(crate::error::Error::NotImplemented);
            }
            merger.setattr("run_hooks", run_hooks)?;
            Ok(())
        })
    }

    /// Create a submerger to execute the merge.
    ///
    /// # Returns
    ///
    /// A Submerger object that can perform the actual merge
    pub fn make_merger(&self) -> Result<Submerger, crate::error::Error> {
        Python::attach(|py| {
            let merger = self.0.call_method0(py, "make_merger")?;
            Ok(Submerger(merger))
        })
    }

    /// Create a merger from specific revision IDs.
    ///
    /// # Arguments
    ///
    /// * `other_tree` - The tree to merge from
    /// * `other_branch` - The branch containing the revision to merge
    /// * `other` - The revision ID to merge
    /// * `tree_branch` - The branch containing the tree to merge into
    ///
    /// # Returns
    ///
    /// A new Merger object, or an error if the operation fails
    pub fn from_revision_ids<T: PyTree>(
        other_tree: &T,
        other_branch: &dyn PyBranch,
        other: &RevisionId,
        tree_branch: &dyn PyBranch,
    ) -> Result<Self, Error> {
        Python::attach(|py| {
            let m = py.import("breezy.merge").unwrap();
            let cls = m.getattr("Merger").unwrap();
            let kwargs = PyDict::new(py);
            kwargs
                .set_item("other_branch", other_branch.to_object(py))
                .unwrap();
            kwargs.set_item("other", other.clone()).unwrap();
            kwargs
                .set_item("tree_branch", tree_branch.to_object(py))
                .unwrap();
            let merger = cls.call_method(
                "from_revision_ids",
                (other_tree.to_object(py),),
                Some(&kwargs),
            )?;
            Ok(Merger(merger.into()))
        })
    }
}

/// Performs the actual merge operation.
///
/// This struct is created by the Merger.make_merger() method and provides
/// methods to execute the merge and create transformations.
pub struct Submerger(Py<PyAny>);

impl Submerger {
    /// Create a preview transformation of the merge.
    ///
    /// This allows inspecting the changes that would be made by the merge
    /// without actually applying them to the working tree.
    ///
    /// # Returns
    ///
    /// A TreeTransform object representing the merge changes
    pub fn make_preview_transform(&self) -> Result<TreeTransform, crate::error::Error> {
        Python::attach(|py| {
            let transform = self.0.call_method0(py, "make_preview_transform")?;
            Ok(TreeTransform::from(transform))
        })
    }

    /// Get the conflicts found by `make_preview_transform`; empty until it has run.
    pub fn cooked_conflicts(&self) -> Result<Vec<Conflict>, crate::error::Error> {
        Python::attach(|py| {
            let conflicts = self.0.getattr(py, "cooked_conflicts")?;
            Ok(conflicts
                .bind(py)
                .try_iter()?
                .map(|c| c.map(|c| Conflict(c.unbind())))
                .collect::<PyResult<Vec<_>>>()?)
        })
    }
}

lazy_static::lazy_static! {
    /// Hooks that are called during merge operations.
    pub static ref MERGE_HOOKS: HookDict = HookDict::new("breezy.merge", "Merger", "hooks");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch::Branch;
    use crate::controldir::{create_standalone_workingtree, ControlDirFormat};
    use crate::tree::MutableTree;
    use crate::workingtree::WorkingTree;
    use serial_test::serial;

    #[test]
    #[serial]
    fn test_cooked_conflicts() {
        let env = crate::testing::TestEnv::new();
        let this = create_standalone_workingtree(
            std::path::Path::new("this"),
            &ControlDirFormat::default(),
        )
        .unwrap();
        std::fs::write("this/a", "a\n").unwrap();
        this.add(&[std::path::Path::new("a")]).unwrap();
        this.build_commit().message("add a").commit().unwrap();
        let other = this
            .controldir()
            .sprout(
                url::Url::from_file_path(env.working_dir.join("other")).unwrap(),
                None,
                None,
                None,
                None,
            )
            .unwrap()
            .open_workingtree()
            .unwrap();
        std::fs::write("other/a", "other\n").unwrap();
        other.build_commit().message("change a").commit().unwrap();
        std::fs::write("this/a", "this\n").unwrap();
        this.build_commit().message("change a").commit().unwrap();

        let _this_lock = this.lock_write().unwrap();
        let _other_lock = other.branch().lock_read().unwrap();
        let Ok(mut merger) = Merger::from_revision_ids(
            &this,
            &other.branch(),
            &other.last_revision().unwrap(),
            &this.branch(),
        ) else {
            panic!("merger");
        };
        merger.set_merge_type(MergeType::Merge3);
        let submerger = merger.make_merger().unwrap();
        let _tt = submerger.make_preview_transform().unwrap();
        let conflicts = submerger
            .cooked_conflicts()
            .unwrap()
            .iter()
            .map(|c| c.describe().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(vec!["Text conflict in a".to_string()], conflicts);
        std::mem::drop(env);
    }

    #[test]
    #[serial]
    fn test_set_run_hooks() {
        let _env = crate::testing::TestEnv::new();
        let tree = create_standalone_workingtree(
            std::path::Path::new("tree"),
            &ControlDirFormat::default(),
        )
        .unwrap();
        let revid = tree
            .build_commit()
            .message("empty")
            .allow_pointless(true)
            .commit()
            .unwrap();
        let lock = tree.lock_write().unwrap();
        let mut merger = Merger::from_revision_ids(&tree, &tree.branch(), &revid, &tree.branch())
            .expect("merger");
        let (major, minor, ..): (u32, u32, u32, String, u32) = Python::attach(|py| {
            let breezy = py.import("breezy").unwrap();
            breezy.getattr("version_info").unwrap().extract().unwrap()
        });
        match merger.set_run_hooks(false) {
            Ok(()) => Python::attach(|py| {
                assert!((major, minor) >= (3, 4));
                let run_hooks = merger.0.bind(py).getattr("run_hooks").unwrap();
                assert!(!run_hooks.extract::<bool>().unwrap());
            }),
            // Breezy before 3.4 lacks Merger.run_hooks.
            Err(crate::error::Error::NotImplemented) => assert!((major, minor) < (3, 4)),
            Err(e) => panic!("{e}"),
        }
        std::mem::drop(lock);
    }
}
