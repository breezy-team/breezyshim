use crate::error::Error as BrzError;
use debversion::Version;
use pyo3::exceptions::PyValueError;
use pyo3::import_exception;
use pyo3::prelude::*;
use pyo3::types::PyDict;

pyo3::import_exception!(breezy.plugins.debian.builder, BuildFailedError);
import_exception!(breezy.plugins.debian.import_dsc, UpstreamAlreadyImported);
import_exception!(breezy.plugins.debian.upstream.branch, DistCommandFailed);
import_exception!(breezy.plugins.debian.upstream, PackageVersionNotPresent);
import_exception!(breezy.plugins.debian.upstream, MissingUpstreamTarball);
import_exception!(breezy.plugins.debian.changelog, UnreleasedChanges);
import_exception!(breezy.plugins.debian.import_dsc, VersionAlreadyImported);
import_exception!(
    breezy.plugins.debian.import_dsc,
    UpstreamBranchAlreadyMerged
);
import_exception!(breezy.plugins.debian.import_dsc, CorruptUpstreamSourceFile);
import_exception!(
    breezy.plugins.debian.upstream.branch,
    PreviousVersionTagMissing
);
import_exception!(breezy.plugins.debian.upstream.pristinetar, PristineTarError);
import_exception!(breezy.plugins.debian.upstream.uscan, UScanError);
import_exception!(breezy.plugins.debian.upstream.uscan, NoWatchFile);
import_exception!(
    breezy.plugins.debian.upstream.uscan,
    WatchLineWithoutMatches
);
import_exception!(
    breezy.plugins.debian.repack_tarball,
    UnsupportedRepackFormat
);
import_exception!(breezy.plugins.debian.util, InconsistentSourceFormatError);
import_exception!(debmutate.watch, WatchSyntaxError);
import_exception!(breezy.plugins.quilt.quilt, QuiltError);
import_exception!(breezy.plugins.debian.quilt_refresh, QuiltPatchPushFailure);
import_exception!(breezy.plugins.debian.quilt_refresh, QuiltPatchDoesNotApply);

/// Errors that can occur in Debian-specific operations.
#[derive(Debug)]
pub enum Error {
    /// An error from the underlying Breezy library.
    BrzError(BrzError),
    /// A package build failed.
    BuildFailed,
    /// An upstream version has already been imported.
    UpstreamAlreadyImported(String),
    /// A specific version of a package has already been imported.
    VersionAlreadyImported {
        /// The name of the package.
        package: String,
        /// The version that was already imported.
        version: Version,
        /// The tag name that was used for the import.
        tag_name: String,
    },
    /// A distribution command failed.
    DistCommandFailed(String),
    /// A distribution command failed, and reported what kind of failure it was.
    DistCommandFailedWithKind {
        /// Description of the failure.
        error: String,
        /// The kind of failure, e.g. "missing-python-module".
        kind: String,
        /// What the failure is about, e.g. the name of the missing module.
        details: Option<serde_json::Value>,
    },
    /// A package version wasn't found in the repository.
    PackageVersionNotPresent {
        /// The name of the package.
        package: String,
        /// The version that wasn't found.
        version: String,
    },
    /// An upstream tarball is missing.
    MissingUpstreamTarball {
        /// The name of the package.
        package: String,
        /// The version of the missing tarball.
        version: String,
    },
    /// There are unreleased changes in the package.
    UnreleasedChanges,
    /// An error occurred when parsing the changelog.
    ChangeLogError(debian_changelog::Error),
    /// The revision of the upstream branch has already been merged.
    UpstreamBranchAlreadyMerged,
    /// An upstream source file is corrupt.
    CorruptUpstreamSourceFile {
        /// Path to the file.
        filename: String,
        /// Why the file could not be read.
        reason: String,
    },
    /// There is no tag for the previous upstream version in the upstream branch.
    PreviousVersionTagMissing {
        /// The previous upstream version.
        version: String,
        /// Name of the missing tag, or of the package if the tag name isn't known.
        tag_name: String,
    },
    /// pristine-tar failed.
    PristineTarError(String),
    /// uscan failed.
    UScanError(String),
    /// The tree does not have a watch file at the given path.
    NoWatchFile(String),
    /// uscan found no files that match a line in the watch file.
    WatchLineWithoutMatches(String),
    /// The watch file could not be parsed.
    WatchSyntaxError(String),
    /// The file at the given location can not be repacked.
    UnsupportedRepackFormat(String),
    /// The source format and the version disagree about whether a package is native.
    InconsistentSourceFormat(String),
    /// Running quilt failed.
    QuiltError {
        /// Exit code of quilt.
        retcode: i32,
        /// What quilt wrote to standard error.
        stderr: String,
        /// Any further output of quilt.
        extra: String,
    },
    /// The quilt patch with the given name could not be pushed.
    QuiltPatchPushFailure(String),
    /// The quilt patch with the given name does not apply.
    QuiltPatchDoesNotApply(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::BrzError(err) => write!(f, "{}", err),
            Error::BuildFailed => write!(f, "Build failed"),
            Error::UpstreamAlreadyImported(version) => {
                write!(f, "Upstream version {} already imported", version)
            }
            Error::DistCommandFailed(err) => write!(f, "Dist command failed: {}", err),
            Error::PackageVersionNotPresent { package, version } => {
                write!(f, "Package {} version {} not present", package, version)
            }
            Error::MissingUpstreamTarball { package, version } => {
                write!(
                    f,
                    "Missing upstream tarball for {} version {}",
                    package, version
                )
            }
            Error::UnreleasedChanges => write!(f, "Unreleased changes"),
            Error::DistCommandFailedWithKind { error, kind, .. } => {
                write!(f, "Dist command failed: {} ({})", error, kind)
            }
            Error::UpstreamBranchAlreadyMerged => write!(
                f,
                "That revision of the upstream branch has already been merged"
            ),
            Error::CorruptUpstreamSourceFile { filename, reason } => {
                write!(f, "Corrupt upstream source file {}: {}", filename, reason)
            }
            Error::PreviousVersionTagMissing { version, tag_name } => write!(
                f,
                "Unable to find the tag for the previous upstream version ({}) \
                 in the upstream branch: {}",
                version, tag_name
            ),
            Error::PristineTarError(err) => {
                write!(f, "There was an error using pristine-tar: {}", err)
            }
            Error::UScanError(err) => write!(f, "UScan failed to run: {}", err),
            Error::NoWatchFile(path) => write!(f, "No watch file {}", path),
            Error::WatchLineWithoutMatches(line) => {
                write!(f, "No matching files for watch line {}", line)
            }
            Error::WatchSyntaxError(err) => write!(f, "{}", err),
            Error::UnsupportedRepackFormat(location) => {
                write!(f, "Unable to repack {}: unsupported format", location)
            }
            Error::InconsistentSourceFormat(err) => write!(f, "{}", err),
            Error::QuiltError {
                retcode,
                stderr,
                extra,
            } => write!(
                f,
                "An error ({}) occurred running quilt: {}{}",
                retcode, stderr, extra
            ),
            Error::QuiltPatchPushFailure(name) => {
                write!(f, "An error occurred pushing quilt patch {}", name)
            }
            Error::QuiltPatchDoesNotApply(name) => {
                write!(f, "Quilt patch {} does not apply", name)
            }
            Error::ChangeLogError(err) => write!(f, "{}", err),
            Error::VersionAlreadyImported {
                package,
                version,
                tag_name,
            } => {
                write!(
                    f,
                    "Version {} of package {} already imported with tag {}",
                    version, package, tag_name
                )
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<BrzError> for Error {
    fn from(err: BrzError) -> Error {
        Error::BrzError(err)
    }
}

impl From<debian_changelog::Error> for Error {
    fn from(err: debian_changelog::Error) -> Error {
        Error::ChangeLogError(err)
    }
}

/// Get the string form of an attribute, which may be an object such as a version or an exception.
fn str_attr(value: &Bound<PyAny>, name: &str) -> String {
    value.getattr(name).unwrap().str().unwrap().to_string()
}

/// Get the details of a DistCommandFailed, which older versions of brz-debian don't have.
fn dist_failure_details(err: &Bound<PyAny>) -> PyResult<Option<serde_json::Value>> {
    let Some(details) = err.getattr_opt("details")?.filter(|d| !d.is_none()) else {
        return Ok(None);
    };
    let json: String = err
        .py()
        .import("json")?
        .call_method1("dumps", (details,))?
        .extract()?;
    serde_json::from_str(&json)
        .map(Some)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

impl From<PyErr> for Error {
    fn from(err: PyErr) -> Error {
        Python::attach(|py| {
            let brz_error: BrzError = err.into();
            if let BrzError::Other(ref err) = brz_error {
                if err.is_instance_of::<UpstreamAlreadyImported>(py) {
                    let v = err.value(py);
                    Error::UpstreamAlreadyImported(v.getattr("version").unwrap().extract().unwrap())
                } else if err.is_instance_of::<VersionAlreadyImported>(py) {
                    let v = err.value(py);
                    Error::VersionAlreadyImported {
                        package: v.getattr("package").unwrap().extract().unwrap(),
                        version: v.getattr("version").unwrap().extract().unwrap(),
                        tag_name: v.getattr("tag_name").unwrap().extract().unwrap(),
                    }
                } else if err.is_instance_of::<DistCommandFailed>(py) {
                    let v = err.value(py);
                    let error = v.getattr("error").unwrap().extract().unwrap();
                    match v.getattr("kind").unwrap().extract().unwrap() {
                        Some(kind) => Error::DistCommandFailedWithKind {
                            error,
                            kind,
                            details: dist_failure_details(v).unwrap(),
                        },
                        None => Error::DistCommandFailed(error),
                    }
                } else if err.is_instance_of::<PackageVersionNotPresent>(py) {
                    let v = err.value(py);
                    Error::PackageVersionNotPresent {
                        package: v.getattr("package").unwrap().extract().unwrap(),
                        version: v.getattr("version").unwrap().extract().unwrap(),
                    }
                } else if err.is_instance_of::<MissingUpstreamTarball>(py) {
                    let v = err.value(py);
                    Error::MissingUpstreamTarball {
                        package: v.getattr("package").unwrap().extract().unwrap(),
                        version: v.getattr("version").unwrap().extract().unwrap(),
                    }
                } else if err.is_instance_of::<BuildFailedError>(py) {
                    Error::BuildFailed
                } else if err.is_instance_of::<UnreleasedChanges>(py) {
                    Error::UnreleasedChanges
                } else if err.is_instance_of::<UpstreamBranchAlreadyMerged>(py) {
                    Error::UpstreamBranchAlreadyMerged
                } else if err.is_instance_of::<CorruptUpstreamSourceFile>(py) {
                    let v = err.value(py);
                    Error::CorruptUpstreamSourceFile {
                        filename: str_attr(v, "filename"),
                        reason: str_attr(v, "reason"),
                    }
                } else if err.is_instance_of::<PreviousVersionTagMissing>(py) {
                    let v = err.value(py);
                    Error::PreviousVersionTagMissing {
                        version: str_attr(v, "version"),
                        tag_name: str_attr(v, "tag_name"),
                    }
                } else if err.is_instance_of::<PristineTarError>(py) {
                    Error::PristineTarError(str_attr(err.value(py), "error"))
                } else if err.is_instance_of::<UScanError>(py) {
                    Error::UScanError(str_attr(err.value(py), "errors"))
                } else if err.is_instance_of::<NoWatchFile>(py) {
                    Error::NoWatchFile(str_attr(err.value(py), "path"))
                } else if err.is_instance_of::<WatchLineWithoutMatches>(py) {
                    Error::WatchLineWithoutMatches(str_attr(err.value(py), "line"))
                } else if err.is_instance_of::<WatchSyntaxError>(py) {
                    Error::WatchSyntaxError(err.value(py).to_string())
                } else if err.is_instance_of::<UnsupportedRepackFormat>(py) {
                    Error::UnsupportedRepackFormat(str_attr(err.value(py), "location"))
                } else if err.is_instance_of::<InconsistentSourceFormatError>(py) {
                    Error::InconsistentSourceFormat(err.value(py).to_string())
                } else if err.is_instance_of::<QuiltError>(py) {
                    let v = err.value(py);
                    Error::QuiltError {
                        retcode: v.getattr("retcode").unwrap().extract().unwrap(),
                        stderr: str_attr(v, "stderr"),
                        extra: str_attr(v, "extra"),
                    }
                } else if err.is_instance_of::<QuiltPatchPushFailure>(py) {
                    Error::QuiltPatchPushFailure(str_attr(err.value(py), "patch_name"))
                } else if err.is_instance_of::<QuiltPatchDoesNotApply>(py) {
                    Error::QuiltPatchDoesNotApply(str_attr(err.value(py), "patch_name"))
                } else {
                    Error::BrzError(brz_error)
                }
            } else {
                Error::BrzError(brz_error)
            }
        })
    }
}

impl From<Error> for PyErr {
    fn from(err: Error) -> PyErr {
        match err {
            Error::BrzError(err) => err.into(),
            Error::BuildFailed => BuildFailedError::new_err(("Build failed",)),
            Error::UpstreamAlreadyImported(version) => UpstreamAlreadyImported::new_err((version,)),
            Error::DistCommandFailed(err) => DistCommandFailed::new_err((err,)),
            Error::PackageVersionNotPresent { package, version } => Python::attach(|py| {
                PackageVersionNotPresent::new_err((package, version, py.None()))
            }),
            Error::MissingUpstreamTarball { package, version } => {
                MissingUpstreamTarball::new_err((package, version))
            }
            Error::UnreleasedChanges => UnreleasedChanges::new_err(()),
            Error::ChangeLogError(_err) => todo!(),
            Error::VersionAlreadyImported {
                package,
                version,
                tag_name,
            } => VersionAlreadyImported::new_err((package, version, tag_name)),
            Error::DistCommandFailedWithKind {
                error,
                kind,
                details: None,
            } => DistCommandFailed::new_err((error, kind)),
            Error::DistCommandFailedWithKind {
                error,
                kind,
                details: Some(details),
            } => Python::attach(|py| {
                let details = py
                    .import("json")?
                    .call_method1("loads", (details.to_string(),))?;
                Ok(DistCommandFailed::new_err((error, kind, details.unbind())))
            })
            .unwrap_or_else(|e: PyErr| e),
            Error::UpstreamBranchAlreadyMerged => UpstreamBranchAlreadyMerged::new_err(()),
            Error::CorruptUpstreamSourceFile { filename, reason } => Python::attach(|py| {
                let kwargs = PyDict::new(py);
                kwargs.set_item("filename", filename)?;
                kwargs.set_item("reason", reason)?;
                let cls = py.get_type::<CorruptUpstreamSourceFile>();
                Ok(PyErr::from_value(cls.call((), Some(&kwargs))?))
            })
            .unwrap_or_else(|e: PyErr| e),
            Error::PreviousVersionTagMissing { version, tag_name } => {
                PreviousVersionTagMissing::new_err((version, tag_name))
            }
            Error::PristineTarError(err) => PristineTarError::new_err((err,)),
            Error::UScanError(err) => UScanError::new_err((err,)),
            Error::NoWatchFile(path) => {
                Python::attach(|py| NoWatchFile::new_err((py.None(), path)))
            }
            Error::WatchLineWithoutMatches(line) => WatchLineWithoutMatches::new_err((line,)),
            Error::WatchSyntaxError(err) => WatchSyntaxError::new_err((err,)),
            Error::UnsupportedRepackFormat(location) => {
                UnsupportedRepackFormat::new_err((location,))
            }
            Error::InconsistentSourceFormat(err) => PyValueError::new_err((err,)),
            Error::QuiltError {
                retcode,
                stderr,
                extra,
            } => {
                // The exception puts the blank line before its output back
                let stdout = extra.strip_prefix("\n\n").map(|s| s.to_string());
                QuiltError::new_err((retcode, stdout, stderr))
            }
            Error::QuiltPatchPushFailure(name) => {
                Python::attach(|py| QuiltPatchPushFailure::new_err((name, py.None())))
            }
            Error::QuiltPatchDoesNotApply(name) => {
                Python::attach(|py| QuiltPatchDoesNotApply::new_err((name, py.None())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dist_command_failed_from_pyerr() {
        crate::init();
        Python::attach(|py| {
            let module = match py.import("breezy.plugins.debian.upstream.branch") {
                Ok(module) => module,
                // Skip test if brz-debian plugin is not installed
                Err(_) => return,
            };
            let cls = module.getattr("DistCommandFailed").unwrap();
            let exc = cls.call1(("boom",)).unwrap();
            let pyerr = PyErr::from_value(exc);
            let err: Error = pyerr.into();
            match err {
                Error::DistCommandFailed(msg) => assert_eq!(msg, "boom"),
                other => panic!("expected DistCommandFailed, got {:?}", other),
            }
        });
    }

    #[test]
    fn test_package_version_not_present_roundtrip() {
        crate::init();
        if Python::attach(|py| py.import("breezy.plugins.debian").is_err()) {
            return;
        }
        let err = PyErr::from(Error::PackageVersionNotPresent {
            package: "foo".to_string(),
            version: "1.0".to_string(),
        });
        assert_eq!(
            format!("{:?}", Error::from(err)),
            "PackageVersionNotPresent { package: \"foo\", version: \"1.0\" }"
        );
    }

    #[test]
    fn test_roundtrip() {
        crate::init();
        if Python::attach(|py| {
            py.import("breezy.plugins.debian").is_err()
                || py.import("breezy.plugins.debian.quilt_refresh").is_err()
        }) {
            return;
        }
        let s = |s: &str| s.to_string();
        for err in [
            Error::DistCommandFailedWithKind {
                error: s("boom"),
                kind: s("missing-command"),
                details: None,
            },
            Error::UpstreamBranchAlreadyMerged,
            Error::CorruptUpstreamSourceFile {
                filename: s("foo.tar.gz"),
                reason: s("truncated"),
            },
            Error::PreviousVersionTagMissing {
                version: s("1.0"),
                tag_name: s("v1.0"),
            },
            Error::PristineTarError(s("no delta")),
            Error::UScanError(s("no such host")),
            Error::NoWatchFile(s("debian/watch")),
            Error::WatchLineWithoutMatches(s("https://example.com/ foo")),
            Error::WatchSyntaxError(s("line 1")),
            Error::UnsupportedRepackFormat(s("foo.rar")),
            Error::QuiltError {
                retcode: 1,
                stderr: s("err"),
                extra: s("\n\nout"),
            },
            Error::QuiltPatchPushFailure(s("fix.patch")),
            Error::QuiltPatchDoesNotApply(s("fix.patch")),
        ] {
            let expected = format!("{:?}", err);
            assert_eq!(format!("{:?}", Error::from(PyErr::from(err))), expected);
        }
    }

    #[test]
    fn test_dist_failure_details_roundtrip() {
        crate::init();
        let supported = Python::attach(|py| {
            let module = py.import("breezy.plugins.debian.upstream.branch").ok()?;
            let cls = module.getattr("DistCommandFailed").ok()?;
            cls.call1(("boom", "kind", py.None())).ok().map(|_| ())
        });
        if supported.is_none() {
            return;
        }
        let details = serde_json::json!({"package": "treeio", "minimum_version": null});
        let err = Error::DistCommandFailedWithKind {
            error: "boom".to_string(),
            kind: "missing-r-package".to_string(),
            details: Some(details.clone()),
        };
        match Error::from(PyErr::from(err)) {
            Error::DistCommandFailedWithKind {
                error,
                kind,
                details: actual,
            } => assert_eq!(
                ("boom", "missing-r-package", Some(details)),
                (error.as_str(), kind.as_str(), actual)
            ),
            other => panic!("unexpected error: {:?}", other),
        }
    }
}
