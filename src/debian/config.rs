//! The brz-debian configuration of a package.
use crate::debian::error::Error;
use crate::tree::PyTree;
use debversion::Version;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::path::Path;

/// How the source package is built from a packaging branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, std::hash::Hash)]
pub enum BuildType {
    /// The branch contains both the packaging and the upstream source.
    Normal,
    /// The package is native.
    Native,
    /// The branch only contains the packaging.
    Merge,
    /// The upstream tarball is created from the branch.
    Split,
}

impl std::fmt::Display for BuildType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            BuildType::Normal => "normal",
            BuildType::Native => "native",
            BuildType::Merge => "merge",
            BuildType::Split => "split",
        })
    }
}

impl std::str::FromStr for BuildType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "normal" => Ok(BuildType::Normal),
            "native" => Ok(BuildType::Native),
            "merge" => Ok(BuildType::Merge),
            "split" => Ok(BuildType::Split),
            _ => Err(format!("Invalid build type: {}", s)),
        }
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for BuildType {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        ob.extract::<String>()?
            .parse()
            .map_err(|e: String| PyValueError::new_err((e,)))
    }
}

/// The brz-debian configuration for a tree.
pub struct DebBuildConfig(Py<PyAny>);

impl DebBuildConfig {
    /// Read the configuration that applies to a package in a tree.
    pub fn from_tree(tree: &dyn PyTree, subpath: &Path) -> Result<Self, Error> {
        Python::attach(|py| {
            let m = py.import("breezy.plugins.debian.util")?;
            Ok(Self(
                m.call_method1(
                    "debuild_config",
                    (tree.to_object(py), subpath.to_string_lossy()),
                )?
                .unbind(),
            ))
        })
    }

    /// The configured build type, if there is one.
    pub fn build_type(&self) -> Result<Option<BuildType>, Error> {
        Python::attach(|py| Ok(self.0.getattr(py, "build_type")?.extract(py)?))
    }

    /// The location of the upstream branch, if it is configured.
    ///
    /// This includes the repository set in `debian/upstream/metadata`.
    pub fn upstream_branch(&self) -> Result<Option<String>, Error> {
        Python::attach(|py| Ok(self.0.getattr(py, "upstream_branch")?.extract(py)?))
    }

    pub(crate) fn as_pyobject(&self) -> &Py<PyAny> {
        &self.0
    }
}

/// Guess the build type from the contents of a tree.
///
/// # Arguments
/// * `tree` - The packaging tree
/// * `version` - Version of the package
/// * `subpath` - Path to the package in the tree
/// * `contains_upstream_source` - Whether the tree contains the upstream source, if known
pub fn guess_build_type(
    tree: &dyn PyTree,
    version: &Version,
    subpath: &Path,
    contains_upstream_source: Option<bool>,
) -> Result<BuildType, Error> {
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.util")?;
        Ok(m.call_method1(
            "guess_build_type",
            (
                tree.to_object(py),
                version.clone(),
                subpath.to_string_lossy(),
                contains_upstream_source,
            ),
        )?
        .extract()?)
    })
}

/// Guess whether a tree contains the upstream source.
///
/// Returns `None` if the tree is empty.
pub fn tree_contains_upstream_source(
    tree: &dyn PyTree,
    subpath: &Path,
) -> Result<Option<bool>, Error> {
    Python::attach(|py| {
        let m = py.import("breezy.plugins.debian.util")?;
        Ok(m.call_method1(
            "tree_contains_upstream_source",
            (tree.to_object(py), subpath.to_string_lossy()),
        )?
        .extract()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debian::tests::setup;
    use crate::tree::MutableTree;

    #[test]
    #[serial_test::serial]
    fn test_config() {
        let Some((env, wt)) = setup() else { return };
        let config = DebBuildConfig::from_tree(&wt, Path::new("")).unwrap();
        assert_eq!(config.build_type().unwrap(), None);
        assert_eq!(config.upstream_branch().unwrap(), None);

        std::fs::create_dir_all(env.working_dir.join("debian/upstream")).unwrap();
        std::fs::write(
            env.working_dir.join("debian/bzr-builddeb.conf"),
            "[BUILDDEB]\nmerge = True\n",
        )
        .unwrap();
        std::fs::write(
            env.working_dir.join("debian/upstream/metadata"),
            "Repository: https://example.com/foo\n",
        )
        .unwrap();
        wt.add(&[
            Path::new("debian"),
            Path::new("debian/bzr-builddeb.conf"),
            Path::new("debian/upstream"),
            Path::new("debian/upstream/metadata"),
        ])
        .unwrap();
        let config = DebBuildConfig::from_tree(&wt, Path::new("")).unwrap();
        assert_eq!(config.build_type().unwrap(), Some(BuildType::Merge));
        assert_eq!(
            config.upstream_branch().unwrap().as_deref(),
            Some("https://example.com/foo")
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_guess_build_type() {
        let Some((env, wt)) = setup() else { return };
        let subpath = Path::new("");
        let guess = |version: &str, contains_upstream_source| {
            guess_build_type(
                &wt,
                &version.parse().unwrap(),
                subpath,
                contains_upstream_source,
            )
        };
        assert_eq!(tree_contains_upstream_source(&wt, subpath).unwrap(), None);
        assert_eq!(guess("1.0-1", Some(true)).unwrap(), BuildType::Normal);
        assert_eq!(guess("1.0-1", Some(false)).unwrap(), BuildType::Merge);
        assert_eq!(guess("1.0", Some(true)).unwrap(), BuildType::Native);

        std::fs::create_dir_all(env.working_dir.join("debian/source")).unwrap();
        std::fs::write(
            env.working_dir.join("debian/source/format"),
            "3.0 (quilt)\n",
        )
        .unwrap();
        wt.add(&[
            Path::new("debian"),
            Path::new("debian/source"),
            Path::new("debian/source/format"),
        ])
        .unwrap();
        assert_eq!(
            tree_contains_upstream_source(&wt, subpath).unwrap(),
            Some(false)
        );
        assert!(matches!(
            guess("1.0", Some(false)),
            Err(Error::InconsistentSourceFormat(_))
        ));
    }
}
