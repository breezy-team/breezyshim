use crate::branch::{GenericBranch, PyBranch};
use crate::controldir::PyControlDir;
use crate::debian::config::DebBuildConfig;
use crate::debian::error::Error;
use crate::debian::TarballKind;
use crate::debian::VersionKind;
use crate::tree::PyTree;
use crate::workingtree::PyWorkingTree;
use crate::RevisionId;
use debversion::Version;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Source for pristine tarballs.
///
/// This struct represents a source for pristine tarballs stored
/// in a pristine-tar branch.
pub struct PristineTarSource(Py<PyAny>);

impl From<Py<PyAny>> for PristineTarSource {
    fn from(obj: Py<PyAny>) -> Self {
        PristineTarSource(obj)
    }
}

impl<'py> IntoPyObject<'py> for PristineTarSource {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        Ok(self.0.clone_ref(py).into_bound(py))
    }
}

/// A source for upstream versions (uscan, debian/rules, etc).
pub struct UpstreamBranchSource(Py<PyAny>);

impl From<Py<PyAny>> for UpstreamBranchSource {
    fn from(obj: Py<PyAny>) -> Self {
        UpstreamBranchSource(obj)
    }
}

impl<'py> IntoPyObject<'py> for UpstreamBranchSource {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        Ok(self.0.clone_ref(py).into_bound(py))
    }
}

/// Information about a tarball file.
///
/// This struct contains metadata about a tarball file, including its
/// filename, component kind, and MD5 hash.
pub struct Tarball {
    /// The filename of the tarball.
    pub filename: String,
    /// The kind of component this tarball represents.
    pub component: TarballKind,
    /// The MD5 hash of the tarball.
    pub md5: String,
}

/// A collection of tarballs.
pub type Tarballs = Vec<Tarball>;

impl<'a, 'py> FromPyObject<'a, 'py> for Tarball {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok(Tarball {
            filename: ob.get_item(0)?.extract()?,
            component: ob.get_item(1)?.extract()?,
            md5: ob.get_item(2)?.extract()?,
        })
    }
}

impl<'py> IntoPyObject<'py> for Tarball {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        let tuple = (self.filename, self.component, self.md5);
        Ok(tuple.into_pyobject(py)?.into_any())
    }
}

/// Trait for Python-based upstream sources.
///
/// This trait is implemented by wrappers around Python upstream source objects.
pub trait PyUpstreamSource: std::any::Any + std::fmt::Debug {
    /// Get the underlying Py<PyAny>
    fn as_pyobject(&self) -> &Py<PyAny>;
}

/// Trait for upstream sources.
///
/// This trait defines the interface for working with upstream sources,
/// which provide access to upstream versions of packages.
pub trait UpstreamSource: std::fmt::Debug {
    /// Check what the latest upstream version is.
    ///
    /// # Arguments
    /// * `package` - Name of the package
    /// * `version` - The current upstream version of the package.
    ///
    /// # Returns
    /// A tuple of the latest upstream version and the mangled version.
    fn get_latest_version(
        &self,
        package: Option<&str>,
        current_version: Option<&str>,
    ) -> Result<Option<(String, String)>, Error>;

    /// Retrieve recent version strings.
    ///
    /// # Arguments
    /// * `package`: Name of the package
    /// * `version`: Last upstream version since which to retrieve versions
    fn get_recent_versions(
        &self,
        package: Option<&str>,
        since_version: Option<&str>,
    ) -> Box<dyn Iterator<Item = (String, String)>>;

    /// Lookup the revision ids for a particular version.
    ///
    /// # Arguments
    /// * `package` - Package name
    /// * `version` - Version string
    ///
    /// # Returns
    /// A dictionary mapping component names to revision ids
    fn version_as_revisions(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
    ) -> Result<HashMap<TarballKind, (RevisionId, PathBuf)>, Error>;

    /// Check whether this upstream source contains a particular package.
    ///
    /// # Arguments
    /// * `package` - Package name
    /// * `version` - Version string
    /// * `tarballs` - Tarballs list
    fn has_version(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
    ) -> Result<bool, Error>;

    /// Fetch the source tarball for a particular version.
    ///
    /// # Arguments
    /// * `package` - Name of the package
    /// * `version` - Version string of the version to fetch
    /// * `target_dir` - Directory in which to store the tarball
    /// * `components` - List of component names to fetch; may be None,
    ///
    /// # Returns
    /// Paths of the fetched tarballs
    fn fetch_tarballs(
        &self,
        package: Option<&str>,
        version: &str,
        target_dir: &Path,
        components: Option<&[TarballKind]>,
    ) -> Result<Vec<PathBuf>, Error>;
}

impl<T: PyUpstreamSource> UpstreamSource for T {
    fn get_latest_version(
        &self,
        package: Option<&str>,
        current_version: Option<&str>,
    ) -> Result<Option<(String, String)>, Error> {
        Python::attach(|py| {
            let latest = self
                .as_pyobject()
                .call_method1(py, "get_latest_version", (package, current_version))?
                .extract::<Option<(Option<String>, Option<String>)>>(py)?;
            Ok(match latest {
                Some((Some(version), Some(mangled_version))) => Some((version, mangled_version)),
                _ => None,
            })
        })
    }

    fn get_recent_versions(
        &self,
        package: Option<&str>,
        since_version: Option<&str>,
    ) -> Box<dyn Iterator<Item = (String, String)>> {
        let mut ret = vec![];
        Python::attach(|py| -> PyResult<()> {
            let recent_versions = self.as_pyobject().call_method1(
                py,
                "get_recent_versions",
                (package, since_version),
            )?;

            for item in recent_versions.bind(py).try_iter()? {
                ret.push(item?.extract()?);
            }
            Ok(())
        })
        .unwrap();
        Box::new(ret.into_iter())
    }

    fn version_as_revisions(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
    ) -> Result<HashMap<TarballKind, (RevisionId, PathBuf)>, Error> {
        Python::attach(|py| {
            Ok(self
                .as_pyobject()
                .call_method1(py, "version_as_revisions", (package, version, tarballs))?
                .extract(py)?)
        })
    }

    fn has_version(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
    ) -> Result<bool, Error> {
        Python::attach(|py| {
            Ok(self
                .as_pyobject()
                .call_method1(py, "has_version", (package, version, tarballs))?
                .extract(py)?)
        })
    }

    fn fetch_tarballs(
        &self,
        package: Option<&str>,
        version: &str,
        target_dir: &Path,
        components: Option<&[TarballKind]>,
    ) -> Result<Vec<PathBuf>, Error> {
        Python::attach(|py| {
            Ok(self
                .as_pyobject()
                .call_method1(
                    py,
                    "fetch_tarballs",
                    (package, version, target_dir, components.map(|x| x.to_vec())),
                )?
                .extract(py)?)
        })
    }
}

/// A generic wrapper around any Python upstream source object.
///
/// This struct provides a way to interact with any upstream source
/// from Python code, regardless of its specific implementation.
pub struct GenericUpstreamSource(Py<PyAny>);

impl<'py> IntoPyObject<'py> for GenericUpstreamSource {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        Ok(self.0.into_pyobject(py)?.into_any())
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for GenericUpstreamSource {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok(GenericUpstreamSource(obj.to_owned().unbind()))
    }
}

impl PyUpstreamSource for GenericUpstreamSource {
    fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

impl GenericUpstreamSource {
    /// Create a new generic upstream source from a Python object.
    ///
    /// # Arguments
    /// * `obj` - The Python object representing an upstream source.
    pub fn new(obj: Py<PyAny>) -> Self {
        Self(obj)
    }
}

impl std::fmt::Debug for GenericUpstreamSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_fmt(format_args!("GenericUpstreamSource({:?})", self.0))
    }
}

impl PyUpstreamSource for UpstreamBranchSource {
    fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

impl std::fmt::Debug for UpstreamBranchSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        Python::attach(|py| write!(f, "{:?}", self.0.bind(py)))
    }
}

type CreateDistFn =
    dyn Fn(&dyn PyTree, &str, &str, &Path, &Path) -> Result<Option<OsString>, Error> + Send + Sync;

/// Python callable that forwards `create_dist` calls to a Rust function.
#[pyclass]
struct PyCreateDist(Box<CreateDistFn>);

#[pymethods]
impl PyCreateDist {
    #[pyo3(signature = (tree, package, version, target_dir, subpath=None))]
    fn __call__(
        &self,
        tree: Py<PyAny>,
        package: &str,
        version: &str,
        target_dir: PathBuf,
        subpath: Option<PathBuf>,
    ) -> PyResult<Option<String>> {
        (self.0)(
            &crate::tree::RevisionTree(tree),
            package,
            version,
            &target_dir,
            &subpath.unwrap_or_default(),
        )
        .map(|x| x.map(|x| x.to_string_lossy().into_owned()))
        .map_err(|e| e.into())
    }
}

/// Options for creating an [`UpstreamBranchSource`].
pub struct UpstreamBranchSourceBuilder {
    branch: Py<PyAny>,
    version_kind: VersionKind,
    config: Option<Py<PyAny>>,
    local_dir: Option<Py<PyAny>>,
    create_dist: Option<PyCreateDist>,
    subpath: Option<PathBuf>,
}

impl UpstreamBranchSourceBuilder {
    /// Set the kind of version to look for.
    pub fn version_kind(mut self, version_kind: VersionKind) -> Self {
        self.version_kind = version_kind;
        self
    }

    /// Set the packaging configuration, which can say how to find the revision for a version.
    pub fn config(mut self, config: &DebBuildConfig) -> Self {
        self.config = Some(Python::attach(|py| config.as_pyobject().clone_ref(py)));
        self
    }

    /// Set the local control directory to fetch into if the branch doesn't support random access.
    pub fn local_dir(mut self, local_dir: &dyn PyControlDir) -> Self {
        self.local_dir = Some(Python::attach(|py| local_dir.to_object(py)));
        self
    }

    /// Like `local_dir`, but with the control directory of a working tree.
    pub fn local_tree(mut self, tree: &dyn PyWorkingTree) -> Result<Self, Error> {
        self.local_dir = Some(Python::attach(|py| {
            tree.to_object(py).getattr(py, "controldir")
        })?);
        Ok(self)
    }

    /// Set the function to create a tarball with.
    ///
    /// It is called with the upstream tree, the package name, the version, the
    /// directory to store the tarball in and the subpath in the tree. It
    /// returns the name of the tarball, or `None` to just export the tree.
    pub fn create_dist(
        mut self,
        create_dist: impl Fn(&dyn PyTree, &str, &str, &Path, &Path) -> Result<Option<OsString>, Error>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.create_dist = Some(PyCreateDist(Box::new(create_dist)));
        self
    }

    /// Set the path in the upstream branch that contains the package.
    pub fn subpath(mut self, subpath: &Path) -> Self {
        self.subpath = Some(subpath.to_path_buf());
        self
    }

    /// Create the source.
    pub fn build(self) -> Result<UpstreamBranchSource, Error> {
        Python::attach(|py| {
            let kwargs = PyDict::new(py);
            kwargs.set_item("version_kind", self.version_kind)?;
            kwargs.set_item("config", self.config)?;
            kwargs.set_item("local_dir", self.local_dir)?;
            if let Some(create_dist) = self.create_dist {
                kwargs.set_item("create_dist", create_dist)?;
            }
            if let Some(subpath) = self.subpath {
                kwargs.set_item("subpath", subpath.to_string_lossy())?;
            }
            let m = py.import("breezy.plugins.debian.upstream.branch")?;
            Ok(UpstreamBranchSource(
                m.getattr("UpstreamBranchSource")?
                    .call_method("from_branch", (self.branch,), Some(&kwargs))?
                    .into(),
            ))
        })
    }
}

impl UpstreamBranchSource {
    /// Start creating an upstream branch source for a branch.
    pub fn builder(upstream_branch: &dyn PyBranch) -> UpstreamBranchSourceBuilder {
        UpstreamBranchSourceBuilder {
            branch: Python::attach(|py| upstream_branch.to_object(py)),
            version_kind: VersionKind::default(),
            config: None,
            local_dir: None,
            create_dist: None,
            subpath: None,
        }
    }

    /// Fetch the tarballs for a version from known upstream revisions.
    ///
    /// # Arguments
    /// * `package` - Name of the package
    /// * `version` - Version string of the version to fetch
    /// * `target_dir` - Directory in which to store the tarball
    /// * `revisions` - Upstream revisions, as returned by `version_as_revisions`
    ///
    /// # Returns
    /// Paths of the fetched tarballs
    pub fn fetch_tarballs_from_revisions(
        &self,
        package: Option<&str>,
        version: &str,
        target_dir: &Path,
        revisions: &HashMap<TarballKind, (RevisionId, PathBuf)>,
    ) -> Result<Vec<PathBuf>, Error> {
        Python::attach(|py| {
            let kwargs = PyDict::new(py);
            let revisions = revisions
                .iter()
                .map(|(k, (r, p))| (k.clone(), (r.clone(), p.to_string_lossy().to_string())))
                .collect::<HashMap<_, _>>();
            kwargs.set_item("revisions", revisions)?;
            Ok(self
                .as_pyobject()
                .call_method(
                    py,
                    "fetch_tarballs",
                    (package, version, target_dir),
                    Some(&kwargs),
                )?
                .extract(py)?)
        })
    }

    /// Get the upstream branch associated with this source.
    ///
    /// # Returns
    /// A branch object representing the upstream branch.
    pub fn upstream_branch(&self) -> Box<dyn PyBranch> {
        let o = Python::attach(|py| self.as_pyobject().getattr(py, "upstream_branch").unwrap());
        Box::new(crate::branch::GenericBranch::from(o))
    }

    /// Get a revision tree for a specific upstream version.
    ///
    /// # Arguments
    /// * `source_name` - Optional name of the source package
    /// * `mangled_upstream_version` - The mangled version string of the upstream version
    ///
    /// # Returns
    /// A tuple containing the revision tree and subpath, or an error
    pub fn revision_tree(
        &self,
        source_name: Option<&str>,
        mangled_upstream_version: &str,
    ) -> Result<(crate::tree::RevisionTree, PathBuf), Error> {
        Python::attach(|py| {
            let (tree, subpath) = self
                .as_pyobject()
                .call_method1(py, "revision_tree", (source_name, mangled_upstream_version))?
                .extract::<(Py<PyAny>, PathBuf)>(py)?;
            Ok((crate::tree::RevisionTree(tree), subpath))
        })
    }

    /// Get the revision ID for a specific upstream version.
    ///
    /// # Arguments
    /// * `package` - Optional name of the source package
    /// * `version` - Version string of the upstream version
    /// * `tarballs` - Optional list of tarballs
    ///
    /// # Returns
    /// A tuple containing the revision ID and path, or an error
    pub fn version_as_revision(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
    ) -> Result<(RevisionId, PathBuf), Error> {
        Python::attach(|py| {
            Ok(self
                .as_pyobject()
                .call_method1(py, "version_as_revision", (package, version, tarballs))?
                .extract(py)?)
        })
    }

    /// Create an upstream branch source from a branch.
    ///
    /// # Arguments
    /// * `upstream_branch` - The upstream branch to use
    /// * `version_kind` - Optional kind of version to use
    /// * `local_dir` - The local control directory
    /// * `create_dist` - Optional function to create a distribution
    ///
    /// # Returns
    /// A new upstream branch source or an error
    pub fn from_branch(
        upstream_branch: &dyn PyBranch,
        version_kind: Option<VersionKind>,
        local_dir: &dyn PyControlDir,
        create_dist: Option<
            impl Fn(&dyn PyTree, &str, &str, &Path, &Path) -> Result<OsString, Error>
                + Send
                + Sync
                + 'static,
        >,
    ) -> Result<Self, Error> {
        let mut builder = Self::builder(upstream_branch)
            .version_kind(version_kind.unwrap_or_default())
            .local_dir(local_dir);
        if let Some(create_dist) = create_dist {
            builder = builder.create_dist(move |tree, package, version, target_dir, subpath| {
                create_dist(tree, package, version, target_dir, subpath).map(Some)
            });
        }
        builder.build()
    }
}

/// Upstream source that uses the `debian/watch` file.
pub struct UScanSource(Py<PyAny>);

impl PyUpstreamSource for UScanSource {
    fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

impl std::fmt::Debug for UScanSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        Python::attach(|py| write!(f, "{:?}", self.0.bind(py)))
    }
}

impl UScanSource {
    /// Create a source for the watch file in a tree.
    ///
    /// # Arguments
    /// * `tree` - The packaging tree
    /// * `subpath` - Path to the package in the tree
    /// * `top_level` - Whether the packaging is in the root, rather than in `debian/`
    /// * `auto_fix` - Whether to fix known problems in the watch file before using it
    /// * `skip_signatures` - Whether to skip verifying signatures
    ///
    /// # Returns
    /// The source, or `Error::NoWatchFile` if there is no watch file
    pub fn from_tree(
        tree: &dyn PyTree,
        subpath: &Path,
        top_level: bool,
        auto_fix: bool,
        skip_signatures: bool,
    ) -> Result<Self, Error> {
        Python::attach(|py| {
            let m = py.import("breezy.plugins.debian.upstream.uscan")?;
            Ok(Self(
                m.getattr("UScanSource")?
                    .call_method1(
                        "from_tree",
                        (
                            tree.to_object(py),
                            subpath.to_string_lossy(),
                            top_level,
                            auto_fix,
                            skip_signatures,
                        ),
                    )?
                    .into(),
            ))
        })
    }
}

/// Upstream source for a single tarball.
pub struct TarfileSource(Py<PyAny>);

impl PyUpstreamSource for TarfileSource {
    fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

impl std::fmt::Debug for TarfileSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        Python::attach(|py| write!(f, "{:?}", self.0.bind(py)))
    }
}

impl TarfileSource {
    /// Create a source for a tarball.
    ///
    /// # Arguments
    /// * `path` - Path of the tarball
    /// * `version` - Upstream version, or `None` to take it from the name of the tarball
    pub fn new(path: &Path, version: Option<&str>) -> Result<Self, Error> {
        Python::attach(|py| {
            let m = py.import("breezy.plugins.debian.upstream")?;
            Ok(Self(
                m.call_method1("TarfileSource", (path.to_string_lossy(), version))?
                    .into(),
            ))
        })
    }
}

impl PyUpstreamSource for PristineTarSource {
    fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

impl std::fmt::Debug for PristineTarSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_fmt(format_args!("PristineTarSource({:?})", self.0))
    }
}

impl PristineTarSource {
    /// Get the branch that the upstream versions are imported on.
    pub fn branch(&self) -> GenericBranch {
        Python::attach(|py| self.branch_py(py))
            .expect("PristineTarSource has a branch attribute")
            .into()
    }

    /// Like [`branch`](Self::branch), but for use when the GIL is already held.
    pub(crate) fn branch_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.0.getattr(py, "branch")
    }

    /// Check whether this upstream source contains a particular package.
    ///
    /// # Arguments
    /// * `package` - Package name
    /// * `version` - Version string
    /// * `tarballs` - Tarballs list
    pub fn has_version(
        &self,
        package: Option<&str>,
        version: &str,
        tarballs: Option<Tarballs>,
        try_hard: bool,
    ) -> Result<bool, Error> {
        Python::attach(|py| {
            Ok(self
                .as_pyobject()
                .call_method1(py, "has_version", (package, version, tarballs, try_hard))?
                .extract(py)?)
        })
    }
}

/// Update the revision in a upstream version string.
///
/// # Arguments
/// * `branch` - Branch in which the revision can be found
/// * `version_string` - Original version string
/// * `revid` - Revision id of the revision
/// * `sep` - Separator to use when adding snapshot
pub fn upstream_version_add_revision(
    upstream_branch: &dyn PyBranch,
    version_string: &str,
    revid: &RevisionId,
    sep: Option<&str>,
) -> Result<String, Error> {
    let sep = sep.unwrap_or("+");
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.upstream.branch").unwrap();
        let upstream_version_add_revision = m.getattr("upstream_version_add_revision").unwrap();
        Ok(upstream_version_add_revision
            .call1((
                upstream_branch.to_object(py),
                version_string,
                revid.clone(),
                sep,
            ))?
            .extract()?)
    })
}

/// Get a pristine-tar source for a packaging branch.
///
/// # Arguments
/// * `packaging_tree` - The packaging tree
/// * `packaging_branch` - The packaging branch
///
/// # Returns
/// A pristine-tar source or an error
pub fn get_pristine_tar_source(
    packaging_tree: &dyn PyTree,
    packaging_branch: &dyn PyBranch,
) -> Result<PristineTarSource, Error> {
    Python::attach(|py| {
        let m = py
            .import("breezy.plugins.debian.upstream.pristinetar")
            .unwrap();
        let cls = m.getattr("get_pristine_tar_source").unwrap();
        Ok(PristineTarSource(
            cls.call1((packaging_tree.to_object(py), packaging_branch.to_object(py)))?
                .into(),
        ))
    })
}

/// Run a distribution command to create a source tarball.
///
/// # Arguments
/// * `revtree` - The revision tree to run the command in
/// * `package` - Optional name of the package
/// * `version` - Version of the package
/// * `target_dir` - Directory to store the result in
/// * `dist_command` - Command to run to create the distribution
/// * `include_controldir` - Whether to include the control directory
/// * `subpath` - Subpath within the tree
///
/// # Returns
/// The name of the tarball created in `target_dir`, `None` if the command is
/// not implemented, or an error
pub fn run_dist_command(
    revtree: &dyn PyTree,
    package: Option<&str>,
    version: &Version,
    target_dir: &Path,
    dist_command: &str,
    include_controldir: bool,
    subpath: &Path,
) -> Result<Option<OsString>, Error> {
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.upstream.branch").unwrap();
        let run_dist_command = m.getattr("run_dist_command").unwrap();
        let kwargs = PyDict::new(py);
        kwargs.set_item("rev_tree", revtree.to_object(py))?;
        kwargs.set_item("package", package)?;
        kwargs.set_item("version", version.to_string())?;
        kwargs.set_item("target_dir", target_dir.to_string_lossy().to_string())?;
        kwargs.set_item("dist_command", dist_command)?;
        kwargs.set_item("include_controldir", include_controldir)?;
        kwargs.set_item("subpath", subpath.to_string_lossy().to_string())?;

        Ok(run_dist_command.call((), Some(&kwargs))?.extract()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch::Branch;
    use crate::controldir::GenericControlDir;
    use crate::debian::tests::setup;
    use crate::tree::MutableTree;
    use crate::workingtree::{GenericWorkingTree, WorkingTree};
    use std::sync::{Arc, Mutex};

    fn commit_with_tag(wt: &GenericWorkingTree, tag: &str) -> RevisionId {
        let revid = wt
            .build_commit()
            .message("one")
            .allow_pointless(true)
            .commit()
            .unwrap();
        wt.branch().tags().unwrap().set_tag(tag, &revid).unwrap();
        revid
    }

    fn local_dir(wt: &GenericWorkingTree) -> GenericControlDir {
        Python::attach(|py| {
            GenericControlDir::new(wt.to_object(py).getattr(py, "controldir").unwrap())
        })
    }

    fn branch_source(wt: &GenericWorkingTree) -> UpstreamBranchSource {
        UpstreamBranchSource::from_branch(
            &wt.branch(),
            None,
            &local_dir(wt),
            None::<fn(&dyn PyTree, &str, &str, &Path, &Path) -> Result<OsString, Error>>,
        )
        .unwrap()
    }

    #[test]
    #[serial_test::serial]
    fn test_uscan_source() {
        let Some((env, wt)) = setup() else { return };
        let from_tree = || UScanSource::from_tree(&wt, Path::new(""), false, false, false);
        assert!(matches!(
            from_tree(),
            Err(Error::NoWatchFile(path)) if path == "debian/watch"
        ));

        std::fs::create_dir(env.working_dir.join("debian")).unwrap();
        std::fs::write(env.working_dir.join("debian/watch"), "version=4\n").unwrap();
        wt.add(&[Path::new("debian"), Path::new("debian/watch")])
            .unwrap();
        from_tree().unwrap();
    }

    #[test]
    #[serial_test::serial]
    fn test_tarfile_source() {
        let Some((env, _wt)) = setup() else { return };
        let path = env.temp_dir.path().join("foo-1.0.tar.gz");
        std::fs::write(&path, "").unwrap();
        let source = TarfileSource::new(&path, None).unwrap();
        assert_eq!(
            source.get_latest_version(Some("foo"), None).unwrap(),
            Some(("1.0".to_string(), "1.0".to_string()))
        );
        assert!(matches!(
            source.fetch_tarballs(Some("foo"), "2.0", env.temp_dir.path(), None),
            Err(Error::PackageVersionNotPresent { version, .. }) if version == "2.0"
        ));
    }

    #[test]
    #[serial_test::serial]
    fn test_upstream_version_add_revision() {
        let Some((env, wt)) = setup() else { return };
        wt.build_commit()
            .message("one")
            .allow_pointless(true)
            .commit()
            .unwrap();
        let revid = wt
            .build_commit()
            .message("two")
            .allow_pointless(true)
            .commit()
            .unwrap();

        assert_eq!(
            upstream_version_add_revision(&wt.branch(), "1.0", &revid, None).unwrap(),
            "1.0+bzr2"
        );
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_get_pristine_tar_source() {
        let Some((env, wt)) = setup() else { return };
        let source = get_pristine_tar_source(&wt, &wt.branch()).unwrap();
        assert!(!source.has_version(Some("foo"), "1.0", None, false).unwrap());
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_run_dist_command() {
        let Some((env, wt)) = setup() else { return };
        std::fs::write(env.working_dir.join("README"), "content").unwrap();
        wt.add(&[Path::new("README")]).unwrap();
        wt.build_commit().message("one").commit().unwrap();

        let target = tempfile::tempdir().unwrap();
        let run = |dist_command: &str| {
            run_dist_command(
                &wt.basis_tree().unwrap(),
                Some("foo"),
                &"1.0".parse().unwrap(),
                target.path(),
                dist_command,
                false,
                Path::new(""),
            )
            .unwrap()
        };
        let tarball = run("touch foo-1.0.tar.gz");
        assert_eq!(tarball, Some(OsString::from("foo-1.0.tar.gz")));
        assert!(target.path().join("foo-1.0.tar.gz").exists());

        // Exit code 2 means the dist command is not implemented.
        let tarball = run("exit 2");
        assert_eq!(tarball, None);
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_revision_tree() {
        let Some((env, wt)) = setup() else { return };
        let revid = commit_with_tag(&wt, "1.0");
        let source = branch_source(&wt);

        let (tree, subpath) = source.revision_tree(Some("foo"), "1.0").unwrap();
        assert_eq!(tree.get_revision_id(), revid);
        assert_eq!(subpath, PathBuf::from(""));
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_get_latest_version_none() {
        let Some((env, wt)) = setup() else { return };
        let source = branch_source(&wt);

        assert_eq!(source.get_latest_version(Some("foo"), None).unwrap(), None);
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_get_recent_versions() {
        let Some((env, wt)) = setup() else { return };
        commit_with_tag(&wt, "1.0");
        let source = branch_source(&wt);

        assert_eq!(
            source
                .get_recent_versions(Some("foo"), None)
                .collect::<Vec<_>>(),
            vec![("1.0".to_string(), "1.0".to_string())]
        );
        assert_eq!(
            source.get_latest_version(Some("foo"), None).unwrap(),
            Some(("1.0".to_string(), "1.0".to_string()))
        );
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_from_branch_create_dist() {
        let Some((env, wt)) = setup() else { return };
        commit_with_tag(&wt, "1.0");

        let calls = Arc::new(Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let source = UpstreamBranchSource::from_branch(
            &wt.branch(),
            None,
            &local_dir(&wt),
            Some(
                move |_tree: &dyn PyTree,
                      package: &str,
                      version: &str,
                      target_dir: &Path,
                      subpath: &Path|
                      -> Result<OsString, Error> {
                    recorded.lock().unwrap().push((
                        package.to_string(),
                        version.to_string(),
                        subpath.to_path_buf(),
                    ));
                    std::fs::write(target_dir.join("foo-1.0.tar.gz"), "tarball").unwrap();
                    Ok(OsString::from("foo-1.0.tar.gz"))
                },
            ),
        )
        .unwrap();
        // from_branch does not take a subpath, so set it on the source.
        Python::attach(|py| source.0.setattr(py, "subpath", "sub").unwrap());

        let target = tempfile::tempdir().unwrap();
        let paths = source
            .fetch_tarballs(Some("foo"), "1.0", target.path(), None)
            .unwrap();
        // The arguments may also all come by name.
        let other = tempfile::tempdir().unwrap();
        let name = Python::attach(|py| {
            let kwargs = PyDict::new(py);
            kwargs.set_item("tree", py.None()).unwrap();
            kwargs.set_item("package", "bar").unwrap();
            kwargs.set_item("version", "2.0").unwrap();
            kwargs.set_item("target_dir", other.path()).unwrap();
            kwargs.set_item("subpath", "other").unwrap();
            let create_dist = source.0.getattr(py, "create_dist").unwrap();
            create_dist
                .call(py, (), Some(&kwargs))
                .unwrap()
                .extract::<String>(py)
                .unwrap()
        });

        assert_eq!(
            *calls.lock().unwrap(),
            vec![
                ("foo".to_string(), "1.0".to_string(), PathBuf::from("sub")),
                ("bar".to_string(), "2.0".to_string(), PathBuf::from("other")),
            ]
        );
        assert_eq!(name, "foo-1.0.tar.gz");
        assert_eq!(paths, vec![target.path().join("foo_1.0.orig.tar.gz")]);
        assert_eq!(std::fs::read_to_string(&paths[0]).unwrap(), "tarball");
        std::mem::drop(env);
    }

    #[test]
    #[serial_test::serial]
    fn test_builder_without_dist() {
        let Some((env, wt)) = setup() else { return };
        std::fs::write(env.working_dir.join("README"), "content").unwrap();
        wt.add(&[Path::new("README")]).unwrap();
        commit_with_tag(&wt, "1.0");
        let config = DebBuildConfig::from_tree(&wt, Path::new("")).unwrap();
        let source = UpstreamBranchSource::builder(&wt.branch())
            .version_kind(VersionKind::Release)
            .config(&config)
            .local_tree(&wt)
            .unwrap()
            .create_dist(|_tree, _package, _version, _target_dir, _subpath| Ok(None))
            .build()
            .unwrap();

        let revisions = source
            .version_as_revisions(Some("foo"), "1.0", None)
            .unwrap();
        // Without a tarball from the dist function, the tree is exported.
        let target = tempfile::tempdir().unwrap();
        let paths = source
            .fetch_tarballs_from_revisions(Some("foo"), "1.0", target.path(), &revisions)
            .unwrap();
        assert_eq!(paths, vec![target.path().join("foo_1.0.orig.tar.gz")]);
        assert!(paths[0].exists());
        std::mem::drop(env);
    }
}
