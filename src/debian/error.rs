use crate::error::Error as BrzError;
use debversion::Version;
use pyo3::import_exception;
use pyo3::prelude::*;

pyo3::import_exception!(breezy.plugins.debian.builder, BuildFailedError);
import_exception!(breezy.plugins.debian.import_dsc, UpstreamAlreadyImported);
import_exception!(breezy.plugins.debian.upstream.branch, DistCommandFailed);
import_exception!(breezy.plugins.debian.upstream, PackageVersionNotPresent);
import_exception!(breezy.plugins.debian.upstream, MissingUpstreamTarball);
import_exception!(breezy.plugins.debian.changelog, UnreleasedChanges);
import_exception!(breezy.plugins.debian.import_dsc, VersionAlreadyImported);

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
                    Error::DistCommandFailed(v.getattr("error").unwrap().extract().unwrap())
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
}
