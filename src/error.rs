//! Error handling for the Breezy Python bindings
use crate::transform::RawConflict;
use pyo3::import_exception;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use pyo3::IntoPyObjectExt;
use pyo3::PyErr;
use pyo3::PyTypeInfo;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use url::Url;

/// Resolve an exception type by trying several modules in order.
///
/// Breezy 3.4 moved a number of exceptions out into the `dromedary` and
/// `bzrformats` distributions, so the same exception lives in different
/// modules depending on the version in use. The resolved type is cached.
fn versioned_exception(py: Python<'_>, candidates: &[(&str, &str)]) -> PyResult<Py<PyAny>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Py<PyAny>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    let key = candidates
        .iter()
        .map(|(m, n)| format!("{m}.{n}"))
        .collect::<Vec<_>>()
        .join("|");

    if let Some(ty) = cache.lock().unwrap().get(&key) {
        return Ok(ty.clone_ref(py));
    }

    for (module, name) in candidates {
        if let Ok(ty) = py.import(*module).and_then(|m| m.getattr(*name)) {
            let ty = ty.unbind();
            cache.lock().unwrap().insert(key, ty.clone_ref(py));
            return Ok(ty);
        }
    }

    Err(pyo3::exceptions::PyAttributeError::new_err(format!(
        "none of the candidate exceptions {key} are available in the loaded Breezy"
    )))
}

/// Declare a version-tolerant exception wrapper.
///
/// Generates a type with `new_err` and `matches` methods that resolve the
/// underlying Python exception lazily from the first available candidate
/// module, instead of panicking when the first one is missing.
macro_rules! versioned_exception {
    ($name:ident, $(($module:expr, $attr:expr)),+ $(,)?) => {
        #[allow(non_camel_case_types)]
        pub(crate) struct $name;

        impl $name {
            const CANDIDATES: &'static [(&'static str, &'static str)] =
                &[$(($module, $attr)),+];

            pub(crate) fn new_err<A>(args: A) -> PyErr
            where
                A: for<'py> IntoPyObject<'py> + Send + Sync + 'static,
            {
                Python::attach(|py| {
                    let ty = match versioned_exception(py, Self::CANDIDATES) {
                        Ok(ty) => ty,
                        Err(e) => return e,
                    };
                    let args: Bound<'_, PyAny> = match args.into_bound_py_any(py) {
                        Ok(a) => a,
                        Err(e) => return e,
                    };
                    let args = match args.extract::<Bound<'_, PyTuple>>() {
                        Ok(t) => t,
                        Err(_) => PyTuple::new(py, [args]).unwrap(),
                    };
                    match ty.bind(py).call1(args) {
                        Ok(inst) => PyErr::from_value(inst),
                        Err(e) => e,
                    }
                })
            }

            pub(crate) fn matches(err: &PyErr, py: Python<'_>) -> bool {
                match versioned_exception(py, Self::CANDIDATES) {
                    Ok(ty) => err.is_instance(py, ty.bind(py)),
                    Err(_) => false,
                }
            }
        }
    };
}

versioned_exception!(
    ObjectNotLocked,
    ("breezy.errors", "ObjectNotLocked"),
    ("bzrformats.errors", "ObjectNotLocked")
);
versioned_exception!(
    PermissionDenied,
    ("breezy.errors", "PermissionDenied"),
    ("dromedary.errors", "PermissionDenied")
);
versioned_exception!(
    UnsupportedProtocol,
    ("breezy.transport", "UnsupportedProtocol"),
    ("dromedary.errors", "UnsupportedProtocol")
);
versioned_exception!(
    UnusableRedirect,
    ("breezy.transport", "UnusableRedirect"),
    ("dromedary.errors", "UnusableRedirect")
);
versioned_exception!(
    UnexpectedHttpStatus,
    ("breezy.errors", "UnexpectedHttpStatus"),
    ("dromedary.errors", "UnexpectedHttpStatus")
);
versioned_exception!(
    BadHttpRequest,
    ("breezy.errors", "BadHttpRequest"),
    ("dromedary.errors", "BadHttpRequest")
);
versioned_exception!(
    TransportNotPossible,
    ("breezy.errors", "TransportNotPossible"),
    ("dromedary.errors", "TransportNotPossible")
);
versioned_exception!(
    RedirectRequested,
    ("breezy.errors", "RedirectRequested"),
    ("dromedary.errors", "RedirectRequested")
);
versioned_exception!(
    RevisionNotPresent,
    ("breezy.errors", "RevisionNotPresent"),
    ("bzrformats.errors", "RevisionNotPresent")
);
versioned_exception!(
    NoSuchFile,
    ("breezy.transport", "NoSuchFile"),
    ("dromedary.errors", "NoSuchFile")
);
versioned_exception!(
    FileExists,
    ("breezy.transport", "FileExists"),
    ("dromedary.errors", "FileExists")
);
versioned_exception!(HeadChanged, ("breezy.forge", "HeadChanged"));
versioned_exception!(BindingUnsupported, ("breezy.branch", "BindingUnsupported"));
versioned_exception!(
    FetchLimitUnsupported,
    ("breezy.errors", "FetchLimitUnsupported")
);
versioned_exception!(
    SharedRepositoriesUnsupported,
    ("breezy.errors", "SharedRepositoriesUnsupported")
);
versioned_exception!(
    InvalidHttpResponse,
    ("breezy.errors", "InvalidHttpResponse"),
    ("dromedary.errors", "InvalidHttpResponse")
);
versioned_exception!(
    FetchDepthUnsupported,
    ("breezy.errors", "FetchDepthUnsupported")
);
import_exception!(breezy.errors, UnknownFormatError);
import_exception!(breezy.errors, NotBranchError);
import_exception!(breezy.errors, ReadOnlyError);
import_exception!(breezy.controldir, NoColocatedBranchSupport);
import_exception!(breezy.errors, DependencyNotPresent);
import_exception!(breezy.urlutils, InvalidURL);
import_exception!(breezy.errors, TransportError);
import_exception!(breezy.errors, UnsupportedFormatError);
import_exception!(breezy.errors, UnsupportedVcs);
import_exception!(breezy.git.remote, RemoteGitError);
import_exception!(breezy.git.remote, ProtectedBranchHookDeclined);
import_exception!(http.client, IncompleteRead);
import_exception!(breezy.bzr, LineEndingError);
import_exception!(breezy.errors, AlreadyControlDirError);
import_exception!(breezy.errors, AlreadyBranchError);
import_exception!(breezy.errors, DivergedBranches);
import_exception!(breezy.workspace, WorkspaceDirty);
import_exception!(breezy.commit, PointlessCommit);
import_exception!(breezy.errors, NoWhoami);
import_exception!(breezy.errors, NoSuchTag);
import_exception!(breezy.errors, TagAlreadyExists);
import_exception!(breezy.forge, ForgeLoginRequired);
import_exception!(breezy.forge, UnsupportedForge);
import_exception!(breezy.forge, MergeProposalExists);
import_exception!(breezy.errors, UnsupportedOperation);
import_exception!(breezy.errors, NoRepositoryPresent);
import_exception!(breezy.errors, LockFailed);
import_exception!(breezy.errors, LockContention);
import_exception!(breezy.errors, NoSuchRevisionInTree);
import_exception!(breezy.tree, MissingNestedTree);
import_exception!(breezy.transform, ImmortalLimbo);
import_exception!(breezy.transform, MalformedTransform);
import_exception!(breezy.transform, TransformRenameFailed);
import_exception!(breezy.errors, IncompatibleFormat);
import_exception!(breezy.errors, NoSuchRevision);
import_exception!(breezy.forge, NoSuchProject);
import_exception!(breezy.plugins.gitlab.forge, ForkingDisabled);
import_exception!(breezy.plugins.gitlab.forge, GitLabConflict);
import_exception!(breezy.plugins.gitlab.forge, ProjectCreationTimeout);
import_exception!(breezy.forge, SourceNotDerivedFromTarget);
import_exception!(breezy.controldir, BranchReferenceLoop);
import_exception!(breezy.errors, ConflictsInTree);
import_exception!(breezy.errors, NoRoundtrippingSupport);
import_exception!(breezy.inter, NoCompatibleInter);

lazy_static::lazy_static! {
    /// Static reference to the BreezyConnectionError class, if it exists.
    ///
    /// This is only present in Breezy versions before 4.0.
    pub static ref BreezyConnectionError: Option<Py<PyAny>> = { Python::attach(|py| {
        let m = py.import("breezy.errors").unwrap();
        m.getattr("ConnectionError").ok().map(|x| x.unbind())
    })
};
}

/// Error type for the Breezy Rust wrapper.
///
/// This enum represents the various errors that can occur when using the Breezy
/// API through this Rust wrapper. Each variant corresponds to a specific error
/// condition, with many mapping directly to Python exceptions from the Breezy
/// library.
#[derive(Debug)]
pub enum Error {
    /// A Python error that doesn't map to a specific variant.
    Other(PyErr),
    /// An unknown format was encountered.
    UnknownFormat(String),
    /// The specified path is not a branch.
    NotBranchError(String, Option<String>),
    /// The repository format doesn't support colocated branches.
    NoColocatedBranchSupport,
    /// A required dependency is not present.
    DependencyNotPresent(String, String),
    /// Permission was denied when accessing a path.
    PermissionDenied(std::path::PathBuf, Option<String>),
    /// The specified protocol is not supported.
    UnsupportedProtocol(String, Option<String>),
    /// A redirect could not be followed.
    UnusableRedirect(String, String, String),
    /// A connection error occurred.
    ConnectionError(String),
    /// The specified URL is invalid.
    InvalidURL(String, Option<String>),
    /// An error occurred during transport.
    TransportError(String),
    /// The specified format is not supported.
    UnsupportedFormat(String),
    /// The specified version control system is not supported.
    UnsupportedVcs(String),
    /// An error occurred when interacting with a remote Git repository.
    RemoteGitError(String),
    /// A read operation did not complete (partial read).
    IncompleteRead(Vec<u8>, Option<usize>),
    /// An error occurred with line endings in a file.
    LineEndingError(String),
    /// An invalid HTTP response was received.
    InvalidHttpResponse(
        String,
        String,
        Option<String>,
        std::collections::HashMap<String, String>,
    ),
    /// A control directory already exists at the specified path.
    AlreadyControlDir(std::path::PathBuf),
    /// A branch already exists at the specified path.
    AlreadyBranch(std::path::PathBuf),
    /// The branches have diverged.
    DivergedBranches,
    /// The workspace has uncommitted changes.
    WorkspaceDirty(std::path::PathBuf),
    /// The specified file does not exist.
    NoSuchFile(std::path::PathBuf),
    /// The commit would not change anything.
    PointlessCommit,
    /// No user identity has been configured.
    NoWhoami,
    /// The specified tag does not exist.
    NoSuchTag(String),
    /// The specified tag already exists.
    TagAlreadyExists(String),
    /// A socket error occurred, with an optional detail string.
    Socket(std::io::Error, Option<String>),
    /// Login to the forge is required.
    ForgeLoginRequired,
    /// The specified forge is not supported.
    UnsupportedForge(url::Url),
    /// A project already exists on the forge.
    ForgeProjectExists(String),
    /// A merge proposal already exists.
    MergeProposalExists(url::Url, Option<url::Url>),
    /// The operation is not supported.
    UnsupportedOperation(String, String),
    /// Fetching with a depth limit is not supported by the named type.
    FetchDepthUnsupported(String),
    /// A protected branch hook declined the push.
    ProtectedBranchHookDeclined(String),
    /// The branch at this URL does not support binding.
    BindingUnsupported(url::Url),
    /// Fetching with a revision limit is not supported by the named type.
    FetchLimitUnsupported(String),
    /// Shared repositories are not supported by the named format.
    SharedRepositoriesUnsupported(String),
    /// No repository is present at the specified location.
    NoRepositoryPresent,
    /// Failed to acquire a lock.
    LockFailed(String),
    /// A file already exists at the specified path.
    FileExists(std::path::PathBuf, Option<String>),
    /// Lock contention occurred.
    LockContention(String, String),
    /// The requested operation is not implemented.
    NotImplemented,
    /// The specified revision is not in the tree.
    NoSuchRevisionInTree(crate::RevisionId),
    /// A nested tree is missing at the specified path.
    MissingNestedTree(std::path::PathBuf),
    /// Failed to delete transform temporary directory.
    ImmortalLimbo(std::path::PathBuf),
    /// The transform is malformed.
    MalformedTransform(Vec<RawConflict>),
    /// Failed to rename a file during a transform operation.
    TransformRenameFailed(
        std::path::PathBuf,
        std::path::PathBuf,
        String,
        std::io::Error,
    ),
    /// An unexpected HTTP status code was received.
    UnexpectedHttpStatus {
        /// The URL that was requested.
        url: url::Url,
        /// The HTTP status code that was received.
        code: u16,
        /// Additional information about the error.
        extra: Option<String>,
        /// The HTTP headers that were received.
        headers: std::collections::HashMap<String, String>,
    },
    /// A timeout occurred.
    Timeout,
    /// A bad HTTP request was made.
    BadHttpRequest(Url, String),
    /// The transport is not possible.
    TransportNotPossible(String),
    /// The format is not compatible.
    IncompatibleFormat(String, String),
    /// The specified revision does not exist.
    NoSuchRevision(crate::RevisionId),
    /// The specified revision is not present in the repository.
    RevisionNotPresent(crate::RevisionId),
    /// The specified project does not exist.
    NoSuchProject(String),
    /// Forking is disabled for the specified project.
    ForkingDisabled(String),
    /// The project creation timed out.
    ProjectCreationTimeout(String, chrono::Duration),
    /// A conflict occurred in GitLab.
    GitLabConflict(String),
    /// The head of a merge proposal is not the expected revision. Holds the
    /// expected revision and the actual one, if the forge reported it.
    HeadChanged(crate::RevisionId, Option<crate::RevisionId>),
    /// The source branch is not derived from the target branch.
    SourceNotDerivedFromTarget,
    /// A loop was detected in branch references.
    BranchReferenceLoop,
    /// A redirect was requested.
    RedirectRequested {
        /// The source URL.
        source: url::Url,
        /// The target URL.
        target: url::Url,
        /// Whether the redirect is permanent.
        is_permanent: bool,
    },
    /// There are conflicts in the tree.
    ConflictsInTree,
    /// The operation does not support roundtripping.
    NoRoundtrippingSupport,
    /// No compatible inter-repository implementation was found.
    NoCompatibleInter,
    /// The resource is read-only.
    ReadOnly,
    /// An object that needs to be locked is not locked.
    ObjectNotLocked(String),
}

impl From<url::ParseError> for Error {
    fn from(e: url::ParseError) -> Self {
        Error::InvalidURL(e.to_string(), None)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Other(e) => write!(f, "Error::Other({})", e),
            Self::UnknownFormat(s) => write!(f, "Unknown format: {}", s),
            Self::NotBranchError(path, detail) => {
                if let Some(detail) = detail {
                    write!(f, "Not a branch: {}: {}", path, detail)
                } else {
                    write!(f, "Not a branch: {}", path)
                }
            }
            Self::NoColocatedBranchSupport => write!(f, "No colocated branch support"),
            Self::DependencyNotPresent(d, r) => write!(f, "Dependency {} not present: {}", d, r),
            Self::PermissionDenied(p, r) => {
                if let Some(r) = r {
                    write!(f, "Permission denied: {}: {}", p.display(), r)
                } else {
                    write!(f, "Permission denied: {}", p.display())
                }
            }
            Self::UnsupportedProtocol(p, r) => {
                if let Some(r) = r {
                    write!(f, "Unsupported protocol: {}: {}", p, r)
                } else {
                    write!(f, "Unsupported protocol: {}", p)
                }
            }
            Self::UnusableRedirect(p, r, u) => {
                write!(f, "Unusable redirect: {}: {} -> {}", p, r, u)
            }
            Self::ConnectionError(e) => write!(f, "Connection error: {}", e),
            Self::InvalidURL(p, r) => {
                if let Some(r) = r {
                    write!(f, "Invalid URL: {}: {}", p, r)
                } else {
                    write!(f, "Invalid URL: {}", p)
                }
            }
            Self::TransportError(e) => write!(f, "Transport error: {}", e),
            Self::UnsupportedFormat(s) => write!(f, "Unsupported format: {}", s),
            Self::UnsupportedVcs(s) => write!(f, "Unsupported VCS: {}", s),
            Self::RemoteGitError(e) => write!(f, "Remote Git error: {}", e),
            Self::IncompleteRead(partial, expected) => {
                write!(f, "Incomplete read: {:?} {:?}", partial, expected)
            }
            Self::LineEndingError(e) => write!(f, "Line ending error: {}", e),
            Self::InvalidHttpResponse(s, c, b, _hs) => {
                if let Some(b) = b {
                    write!(f, "Invalid HTTP response: {} {}: {}", s, c, b)
                } else {
                    write!(f, "Invalid HTTP response: {} {}", s, c)
                }
            }
            Self::AlreadyControlDir(p) => write!(f, "Already exists: {}", p.display()),
            Self::AlreadyBranch(p) => write!(f, "Already a branch: {}", p.display()),
            Self::DivergedBranches => write!(f, "Diverged branches"),
            Self::WorkspaceDirty(p) => write!(f, "Workspace dirty at {}", p.display()),
            Self::NoSuchFile(p) => write!(f, "No such file: {}", p.to_string_lossy()),
            Self::PointlessCommit => write!(f, "Pointless commit"),
            Self::NoWhoami => write!(f, "No whoami"),

            Self::NoSuchTag(tag) => write!(f, "No such tag: {}", tag),
            Self::TagAlreadyExists(tag) => write!(f, "Tag already exists: {}", tag),
            Self::Socket(e, Some(detail)) => write!(f, "socket error: {} ({})", e, detail),
            Self::Socket(e, None) => write!(f, "socket error: {}", e),
            Self::ForgeLoginRequired => write!(f, "Forge login required"),
            Self::UnsupportedForge(url) => write!(f, "Unsupported forge: {}", url),
            Self::ForgeProjectExists(p) => write!(f, "Forge project exists: {}", p),
            Self::MergeProposalExists(p, r) => {
                if let Some(r) = r {
                    write!(f, "Merge proposal exists: {} -> {}", p, r)
                } else {
                    write!(f, "Merge proposal exists: {}", p)
                }
            }
            Self::UnsupportedOperation(a, b) => write!(f, "Unsupported operation: {} on {}", a, b),
            Self::FetchDepthUnsupported(t) => write!(f, "Fetch depth not supported by {}", t),
            Self::ProtectedBranchHookDeclined(e) => {
                write!(f, "Protected branch hook declined: {}", e)
            }
            Self::BindingUnsupported(url) => {
                write!(f, "Binding not supported by branch at {}", url)
            }
            Self::FetchLimitUnsupported(t) => write!(f, "Fetch limit not supported by {}", t),
            Self::SharedRepositoriesUnsupported(t) => {
                write!(f, "Shared repositories not supported by {}", t)
            }
            Self::NoRepositoryPresent => write!(f, "No repository present"),
            Self::LockFailed(w) => write!(f, "Lock failed: {}", w),
            Self::FileExists(p, r) => {
                if let Some(r) = r {
                    write!(f, "File exists: {}: {}", p.display(), r)
                } else {
                    write!(f, "File exists: {}", p.display())
                }
            }
            Self::LockContention(a, b) => write!(f, "Lock contention: {} {}", a, b),
            Self::NotImplemented => write!(f, "Not implemented"),
            Self::NoSuchRevisionInTree(rev) => write!(f, "No such revision in tree: {}", rev),
            Self::MissingNestedTree(p) => write!(f, "Missing nested tree: {}", p.display()),
            Self::ImmortalLimbo(p) => write!(
                f,
                "Failed to delete transform temporary directory: {}",
                p.display()
            ),
            Self::MalformedTransform(e) => write!(f, "Malformed transform: {:?}", e),
            Self::TransformRenameFailed(a, b, c, d) => write!(
                f,
                "Transform rename failed: {} -> {}: {}: {}",
                a.display(),
                b.display(),
                c,
                d
            ),
            Self::UnexpectedHttpStatus {
                url,
                code,
                extra,
                headers: _,
            } => {
                if let Some(extra) = extra {
                    write!(f, "Unexpected HTTP status: {} {}: {}", url, code, extra)
                } else {
                    write!(f, "Unexpected HTTP status: {} {}", url, code)
                }
            }
            Self::Timeout => write!(f, "Timeout"),
            Self::BadHttpRequest(url, msg) => write!(f, "Bad HTTP request: {} {}", url, msg),
            Self::TransportNotPossible(e) => write!(f, "Transport not possible: {}", e),
            Self::IncompatibleFormat(a, b) => {
                write!(f, "Incompatible format: {} is not compatible with {}", a, b)
            }
            Self::NoSuchRevision(rev) => write!(f, "No such revision: {}", rev),
            Self::RevisionNotPresent(rev) => write!(f, "Revision not present: {}", rev),
            Self::NoSuchProject(p) => write!(f, "No such project: {}", p),
            Self::ForkingDisabled(p) => write!(f, "Forking disabled: {}", p),
            Self::ProjectCreationTimeout(p, t) => {
                write!(
                    f,
                    "Project creation timeout: {} after {} seconds",
                    p,
                    t.num_seconds()
                )
            }
            Self::GitLabConflict(p) => write!(f, "GitLab conflict: {}", p),
            Self::HeadChanged(expected, Some(actual)) => {
                write!(f, "Head changed: expected {}, found {}", expected, actual)
            }
            Self::HeadChanged(expected, None) => write!(f, "Head changed: expected {}", expected),
            Self::ConflictsInTree => write!(f, "Conflicts in tree"),
            Self::SourceNotDerivedFromTarget => write!(f, "Source not derived from target"),
            Self::BranchReferenceLoop => write!(f, "Branch reference loop"),
            Self::NoRoundtrippingSupport => write!(f, "No roundtripping support"),
            Self::NoCompatibleInter => write!(f, "No compatible inter"),
            Self::ReadOnly => write!(f, "Read-only"),
            Self::ObjectNotLocked(msg) => write!(f, "Object not locked: {}", msg),
            Self::RedirectRequested {
                source,
                target,
                is_permanent,
            } => {
                write!(
                    f,
                    "Redirect requested: {} -> {} (permanent: {})",
                    source, target, is_permanent
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// Convert a Python headers object (dict or HTTPMessage) to a HashMap<String, String>
fn extract_headers(headers_obj: &Bound<PyAny>) -> std::collections::HashMap<String, String> {
    // Try to extract as a dict first
    if let Ok(headers) = headers_obj.extract::<std::collections::HashMap<String, String>>() {
        return headers;
    }

    // Otherwise, try to get items() method (works for HTTPMessage and other dict-like objects)
    let mut headers = std::collections::HashMap::new();
    if let Ok(items) = headers_obj.call_method0("items") {
        if let Ok(items_list) = items.extract::<Vec<(String, String)>>() {
            for (key, value) in items_list {
                headers.insert(key, value);
            }
        }
    }
    headers
}

/// The attribute as a string, or the name of its type when it is not a string.
fn get_type_name_attr(value: &Bound<PyAny>, attr: &str) -> PyResult<String> {
    let obj = value.getattr(attr)?;
    obj.extract::<String>()
        .or_else(|_| Ok(obj.get_type().name()?.to_string()))
}

fn get_exception_msg(value: &Bound<PyAny>) -> String {
    value
        .getattr("msg")
        .ok()
        .and_then(|m| m.extract().ok())
        .unwrap_or_else(|| value.str().unwrap().to_string())
}

impl From<PyErr> for Error {
    fn from(err: PyErr) -> Self {
        pyo3::import_exception!(socket, error);
        pyo3::Python::attach(|py| {
            let value = err.value(py);
            if err.is_instance_of::<UnknownFormatError>(py) {
                Error::UnknownFormat(value.getattr("format").unwrap().extract().unwrap())
            } else if err.is_instance_of::<NotBranchError>(py) {
                Error::NotBranchError(
                    value.getattr("path").unwrap().extract().unwrap(),
                    value.getattr("detail").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<NoColocatedBranchSupport>(py) {
                Error::NoColocatedBranchSupport
            } else if err.is_instance_of::<DependencyNotPresent>(py) {
                // The error is often the exception that the import raised
                Error::DependencyNotPresent(
                    value.getattr("library").unwrap().extract().unwrap(),
                    value.getattr("error").unwrap().str().unwrap().to_string(),
                )
            } else if PermissionDenied::matches(&err, py) {
                Error::PermissionDenied(
                    value.getattr("path").unwrap().extract().unwrap(),
                    value.getattr("extra").unwrap().extract().unwrap(),
                )
            } else if UnsupportedProtocol::matches(&err, py) {
                Error::UnsupportedProtocol(
                    value.getattr("path").unwrap().extract().unwrap(),
                    value.getattr("extra").unwrap().extract().unwrap(),
                )
            } else if UnusableRedirect::matches(&err, py) {
                Error::UnusableRedirect(
                    value.getattr("source").unwrap().extract().unwrap(),
                    value.getattr("target").unwrap().extract().unwrap(),
                    value.getattr("reason").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<InvalidURL>(py) {
                Error::InvalidURL(
                    value.getattr("path").unwrap().extract().unwrap(),
                    value.getattr("extra").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<pyo3::exceptions::PyConnectionError>(py) {
                Error::ConnectionError(err.to_string())
            } else if err.is_instance_of::<UnsupportedVcs>(py) {
                // Sorted above UnsupportedFormatError, which it subclasses
                Error::UnsupportedVcs(value.getattr("vcs").unwrap().extract().unwrap())
            } else if err.is_instance_of::<UnsupportedFormatError>(py) {
                Error::UnsupportedFormat(
                    value.getattr("format").unwrap().str().unwrap().to_string(),
                )
            } else if err.is_instance_of::<RemoteGitError>(py) {
                Error::RemoteGitError(get_exception_msg(value))
            } else if err.is_instance_of::<IncompleteRead>(py) {
                Error::IncompleteRead(
                    value.getattr("partial").unwrap().extract().unwrap(),
                    value.getattr("expected").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<LineEndingError>(py) {
                Error::LineEndingError(value.getattr("file").unwrap().extract().unwrap())
            } else if err.is_instance_of::<AlreadyControlDirError>(py) {
                Error::AlreadyControlDir(value.getattr("path").unwrap().extract().unwrap())
            } else if err.is_instance_of::<AlreadyBranchError>(py) {
                Error::AlreadyBranch(value.getattr("path").unwrap().extract().unwrap())
            } else if err.is_instance_of::<DivergedBranches>(py) {
                Error::DivergedBranches
            } else if err.is_instance_of::<WorkspaceDirty>(py) {
                let value = err.into_value(py);
                let tree = value.getattr(py, "tree").unwrap();
                let path = value.getattr(py, "path").unwrap();
                let path = tree
                    .call_method1(py, "abspath", (path,))
                    .unwrap()
                    .extract::<String>(py)
                    .unwrap();
                Error::WorkspaceDirty(std::path::PathBuf::from(path))
            } else if NoSuchFile::matches(&err, py) {
                Error::NoSuchFile(std::path::PathBuf::from(
                    value.getattr("path").unwrap().extract::<String>().unwrap(),
                ))
            } else if err.is_instance_of::<PointlessCommit>(py) {
                Error::PointlessCommit
            } else if err.is_instance_of::<NoWhoami>(py) {
                Error::NoWhoami
            } else if err.is_instance_of::<NoSuchTag>(py) {
                Error::NoSuchTag(value.getattr("tag_name").unwrap().extract().unwrap())
            } else if err.is_instance_of::<TagAlreadyExists>(py) {
                Error::TagAlreadyExists(value.getattr("tag_name").unwrap().extract().unwrap())
            } else if err.is_instance_of::<pyo3::exceptions::PyTimeoutError>(py) {
                // TimeoutError is an OSError, so it has to come first
                Error::Timeout
            } else if err.is_instance_of::<error>(py) {
                let msg = get_exception_msg(value);
                let errno = value
                    .getattr("errno")
                    .ok()
                    .and_then(|errno| errno.extract::<i32>().ok());
                Error::Socket(
                    match errno {
                        Some(errno) => std::io::Error::from_raw_os_error(errno),
                        None => std::io::Error::other(msg.clone()),
                    },
                    Some(msg),
                )
            } else if err.is_instance_of::<ForgeLoginRequired>(py) {
                Error::ForgeLoginRequired
            } else if err.is_instance_of::<UnsupportedForge>(py) {
                let branch = value.getattr("branch").unwrap();

                if let Ok(url) = branch.getattr("user_url") {
                    Error::UnsupportedForge(url.extract::<String>().unwrap().parse().unwrap())
                } else {
                    Error::UnsupportedForge(branch.extract::<String>().unwrap().parse().unwrap())
                }
            } else if BindingUnsupported::matches(&err, py) {
                // Subclasses of UnsupportedOperation that set neither mname nor tname.
                match value
                    .getattr("url")
                    .and_then(|u| u.extract::<String>())
                    .map(|u| u.parse())
                {
                    Ok(Ok(url)) => Error::BindingUnsupported(url),
                    _ => Error::Other(err),
                }
            } else if FetchLimitUnsupported::matches(&err, py) {
                match get_type_name_attr(value, "interbranch") {
                    Ok(tname) => Error::FetchLimitUnsupported(tname),
                    Err(_) => Error::Other(err),
                }
            } else if SharedRepositoriesUnsupported::matches(&err, py) {
                match get_type_name_attr(value, "format") {
                    Ok(tname) => Error::SharedRepositoriesUnsupported(tname),
                    Err(_) => Error::Other(err),
                }
            } else if err.is_instance_of::<MergeProposalExists>(py) {
                let source_url: String = value.getattr("url").unwrap().extract().unwrap();
                let existing_proposal = value.getattr("existing_proposal").unwrap();
                let target_url: Option<String> = if existing_proposal.is_none() {
                    None
                } else {
                    Some(existing_proposal.getattr("url").unwrap().extract().unwrap())
                };
                Error::MergeProposalExists(
                    source_url.parse().unwrap(),
                    target_url.map(|u| u.parse().unwrap()),
                )
            } else if FetchDepthUnsupported::matches(&err, py) {
                // A subclass of UnsupportedOperation that sets neither mname nor tname.
                match get_type_name_attr(value, "interbranch") {
                    Ok(tname) => Error::FetchDepthUnsupported(tname),
                    Err(_) => Error::Other(err),
                }
            } else if err.is_instance_of::<UnsupportedOperation>(py) {
                Error::UnsupportedOperation(
                    value.getattr("mname").unwrap().extract().unwrap(),
                    value.getattr("tname").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<ProtectedBranchHookDeclined>(py) {
                Error::ProtectedBranchHookDeclined(get_exception_msg(value))
            } else if err.is_instance_of::<NoRepositoryPresent>(py) {
                Error::NoRepositoryPresent
            } else if err.is_instance_of::<LockFailed>(py) {
                let why = value.getattr("why").unwrap();
                if why.is_none() {
                    Error::LockFailed("".to_string())
                } else {
                    let why = why.call_method0("__str__").unwrap();
                    Error::LockFailed(why.extract().unwrap())
                }
            } else if FileExists::matches(&err, py) {
                Error::FileExists(
                    std::path::PathBuf::from(
                        value.getattr("path").unwrap().extract::<String>().unwrap(),
                    ),
                    value.getattr("extra").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<LockContention>(py) {
                Error::LockContention(
                    value
                        .getattr("lock")
                        .unwrap()
                        .call_method0("__str__")
                        .unwrap()
                        .extract()
                        .unwrap(),
                    value
                        .getattr("msg")
                        .ok()
                        .and_then(|m| m.call_method0("__str__").ok())
                        .and_then(|m| m.extract().ok())
                        .unwrap_or_else(|| "".to_string()),
                )
            } else if err.is_instance_of::<pyo3::exceptions::PyNotImplementedError>(py) {
                Error::NotImplemented
            } else if err.is_instance_of::<NoSuchRevisionInTree>(py) {
                Error::NoSuchRevisionInTree(
                    value.getattr("revision_id").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<MissingNestedTree>(py) {
                Error::MissingNestedTree(std::path::PathBuf::from(
                    value.getattr("path").unwrap().extract::<String>().unwrap(),
                ))
            } else if err.is_instance_of::<ImmortalLimbo>(py) {
                Error::ImmortalLimbo(std::path::PathBuf::from(
                    value
                        .getattr("limbo_dir")
                        .unwrap()
                        .extract::<String>()
                        .unwrap(),
                ))
            } else if err.is_instance_of::<MalformedTransform>(py) {
                Error::MalformedTransform(value.getattr("conflicts").unwrap().extract().unwrap())
            } else if err.is_instance_of::<TransformRenameFailed>(py) {
                Error::TransformRenameFailed(
                    std::path::PathBuf::from(
                        value
                            .getattr("from_path")
                            .unwrap()
                            .extract::<String>()
                            .unwrap(),
                    ),
                    std::path::PathBuf::from(
                        value
                            .getattr("to_path")
                            .unwrap()
                            .extract::<String>()
                            .unwrap(),
                    ),
                    value.getattr("why").unwrap().extract().unwrap(),
                    std::io::Error::from_raw_os_error(
                        value.getattr("errno").unwrap().extract::<i32>().unwrap(),
                    ),
                )
            } else if BadHttpRequest::matches(&err, py) {
                Error::BadHttpRequest(
                    value
                        .getattr("path")
                        .unwrap()
                        .extract::<String>()
                        .unwrap()
                        .parse()
                        .unwrap(),
                    value.getattr("reason").unwrap().extract().unwrap(),
                )
            } else if UnexpectedHttpStatus::matches(&err, py) {
                let headers_obj = value.getattr("headers").unwrap();
                Error::UnexpectedHttpStatus {
                    url: value
                        .getattr("path")
                        .unwrap()
                        .extract::<String>()
                        .unwrap()
                        .parse()
                        .unwrap(),
                    code: value.getattr("code").unwrap().extract().unwrap(),
                    extra: value.getattr("extra").unwrap().extract().unwrap(),
                    headers: extract_headers(&headers_obj),
                }
            } else if TransportNotPossible::matches(&err, py) {
                Error::TransportNotPossible(get_exception_msg(value))
            } else if err.is_instance_of::<IncompatibleFormat>(py) {
                let format = value.getattr("format").unwrap();
                let controldir = value.getattr("controldir").unwrap();
                Error::IncompatibleFormat(
                    if let Ok(format) = format.extract::<String>() {
                        format
                    } else {
                        format
                            .call_method0(intern!(py, "get_format_string"))
                            .unwrap()
                            .extract()
                            .unwrap()
                    },
                    if let Ok(controldir) = controldir.extract::<String>() {
                        controldir
                    } else {
                        controldir
                            .call_method0(intern!(py, "get_format_string"))
                            .unwrap()
                            .extract()
                            .unwrap()
                    },
                )
            } else if err.is_instance_of::<NoSuchRevision>(py) {
                Error::NoSuchRevision(value.getattr("revision").unwrap().extract().unwrap())
            } else if RevisionNotPresent::matches(&err, py) {
                Error::RevisionNotPresent(value.getattr("revision_id").unwrap().extract().unwrap())
            } else if err.is_instance_of::<NoSuchProject>(py) {
                Error::NoSuchProject(value.getattr("project").unwrap().extract().unwrap())
            } else if err.is_instance_of::<ForkingDisabled>(py) {
                Error::ForkingDisabled(value.getattr("project").unwrap().extract().unwrap())
            } else if err.is_instance_of::<ProjectCreationTimeout>(py) {
                Error::ProjectCreationTimeout(
                    value.getattr("project").unwrap().extract().unwrap(),
                    value.getattr("timeout").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<GitLabConflict>(py) {
                Error::GitLabConflict(value.getattr("reason").unwrap().extract().unwrap())
            } else if HeadChanged::matches(&err, py) {
                Error::HeadChanged(
                    value.getattr("expected").unwrap().extract().unwrap(),
                    value.getattr("actual").unwrap().extract().unwrap(),
                )
            } else if err.is_instance_of::<ConflictsInTree>(py) {
                Error::ConflictsInTree
            } else if err.is_instance_of::<SourceNotDerivedFromTarget>(py) {
                Error::SourceNotDerivedFromTarget
            } else if BreezyConnectionError
                .as_ref()
                .and_then(|cls| {
                    Python::attach(|py| {
                        Some(
                            err.is_instance_of::<PyAny>(py)
                                && err.value(py).is_instance(cls.bind(py)).unwrap(),
                        )
                    })
                })
                .unwrap_or(false)
            {
                Error::ConnectionError(err.to_string())
            } else if err.is_instance_of::<ReadOnlyError>(py) {
                Error::ReadOnly
            } else if RedirectRequested::matches(&err, py) {
                let url = |attr| {
                    value
                        .getattr(attr)
                        .ok()
                        .and_then(|value| value.extract::<String>().ok())
                        .and_then(|value| value.parse::<url::Url>().ok())
                };
                // The flag is kept as the message fragment it prints
                let is_permanent = value
                    .getattr("permanently")
                    .ok()
                    .and_then(|permanently| permanently.extract::<String>().ok())
                    .is_some_and(|permanently| !permanently.is_empty());
                match (url("source"), url("target")) {
                    (Some(source), Some(target)) => Error::RedirectRequested {
                        source,
                        target,
                        is_permanent,
                    },
                    _ => Error::Other(err),
                }
            } else if err.is_instance_of::<NoRoundtrippingSupport>(py) {
                Error::NoRoundtrippingSupport
            } else if err.is_instance_of::<NoCompatibleInter>(py) {
                Error::NoCompatibleInter
            // Intentionally sorted below the more specific errors
            } else if InvalidHttpResponse::matches(&err, py) {
                let headers_obj = value.getattr("headers").unwrap();
                Error::InvalidHttpResponse(
                    value.getattr("path").unwrap().extract().unwrap(),
                    get_exception_msg(value),
                    value.getattr("orig_error").unwrap().extract().unwrap(),
                    extract_headers(&headers_obj),
                )
            } else if err.is_instance_of::<TransportError>(py) {
                Error::TransportError(get_exception_msg(value))
            } else if err.is_instance_of::<BranchReferenceLoop>(py) {
                Error::BranchReferenceLoop
            } else if ObjectNotLocked::matches(&err, py) {
                Error::ObjectNotLocked(err.to_string())
            } else {
                if std::env::var("BRZ_ERROR").is_ok() {
                    // Print backtrace
                    err.print(py);
                }
                Self::Other(err)
            }
        })
    }
}

impl From<Error> for PyErr {
    fn from(e: Error) -> Self {
        match e {
            Error::Other(e) => e,
            Error::UnknownFormat(s) => UnknownFormatError::new_err((s,)),
            Error::NotBranchError(path, details) => NotBranchError::new_err((path, details)),
            Error::NoColocatedBranchSupport => {
                Python::attach(|py| NoColocatedBranchSupport::new_err((py.None(),)))
            }
            Error::DependencyNotPresent(library, error) => {
                DependencyNotPresent::new_err((library, error))
            }
            Error::PermissionDenied(path, reason) => PermissionDenied::new_err((path, reason)),
            Error::UnsupportedProtocol(url, error) => UnsupportedProtocol::new_err((url, error)),
            Error::UnusableRedirect(source, target, reason) => {
                UnusableRedirect::new_err((source, target, reason))
            }
            Error::ConnectionError(e) => pyo3::exceptions::PyConnectionError::new_err((e,)),
            Error::InvalidURL(path, reason) => InvalidURL::new_err((path, reason)),
            Error::TransportError(e) => TransportError::new_err((e,)),
            Error::UnsupportedFormat(s) => UnsupportedFormatError::new_err((s,)),
            Error::UnsupportedVcs(vcs) => Python::attach(|py| {
                // `BzrError.__init__` takes a positional argument as `msg`, so
                // `vcs` has to go in as a keyword
                let kwargs = pyo3::types::PyDict::new(py);
                kwargs.set_item("vcs", vcs).unwrap();
                match UnsupportedVcs::type_object(py).call((), Some(&kwargs)) {
                    Ok(inst) => PyErr::from_value(inst),
                    Err(e) => e,
                }
            }),
            Error::RemoteGitError(e) => RemoteGitError::new_err((e,)),
            Error::IncompleteRead(partial, expected) => Python::attach(|py| {
                let bytes = pyo3::types::PyBytes::new(py, partial.as_slice());
                IncompleteRead::new_err((bytes.unbind(), expected))
            }),
            Error::LineEndingError(e) => LineEndingError::new_err((e,)),
            Error::InvalidHttpResponse(status, msg, orig_error, headers) => {
                InvalidHttpResponse::new_err((status, msg, orig_error, headers))
            }
            Error::AlreadyControlDir(path) => {
                AlreadyControlDirError::new_err((path.to_string_lossy().to_string(),))
            }
            Error::AlreadyBranch(path) => {
                AlreadyBranchError::new_err((path.to_string_lossy().to_string(),))
            }
            Error::DivergedBranches => {
                Python::attach(|py| DivergedBranches::new_err((py.None(), py.None())))
            }
            Error::WorkspaceDirty(p) => WorkspaceDirty::new_err((p.to_string_lossy().to_string(),)),
            Error::NoSuchFile(p) => NoSuchFile::new_err(p.to_string_lossy().to_string()),
            Error::PointlessCommit => PointlessCommit::new_err(()),
            Error::NoWhoami => NoWhoami::new_err(()),
            Error::NoSuchTag(tag) => NoSuchTag::new_err((tag,)),
            Error::TagAlreadyExists(tag) => TagAlreadyExists::new_err((tag,)),
            Error::Socket(e, detail) => {
                pyo3::import_exception!(socket, error);
                match e.raw_os_error() {
                    Some(errno) => error::new_err((errno,)),
                    None => error::new_err((detail.unwrap_or_else(|| e.to_string()),)),
                }
            }
            Error::ForgeLoginRequired => {
                Python::attach(|py| ForgeLoginRequired::new_err((py.None(),)))
            }
            Error::UnsupportedForge(url) => UnsupportedForge::new_err((url.to_string(),)),
            Error::ForgeProjectExists(name) => AlreadyControlDirError::new_err((name.to_string(),)),
            Error::MergeProposalExists(source, _target) => {
                Python::attach(|py| MergeProposalExists::new_err((source.to_string(), py.None())))
            }
            Error::UnsupportedOperation(mname, tname) => {
                UnsupportedOperation::new_err((mname, tname))
            }
            Error::FetchDepthUnsupported(t) => FetchDepthUnsupported::new_err((t,)),
            Error::ProtectedBranchHookDeclined(msg) => ProtectedBranchHookDeclined::new_err((msg,)),
            Error::BindingUnsupported(url) => Python::attach(|py| {
                // BindingUnsupported reads user_url from the branch it is given.
                let kwargs = pyo3::types::PyDict::new(py);
                kwargs.set_item("user_url", url.to_string())?;
                let branch = py
                    .import("types")?
                    .getattr("SimpleNamespace")?
                    .call((), Some(&kwargs))?;
                Ok::<_, PyErr>(BindingUnsupported::new_err((branch.unbind(),)))
            })
            .unwrap_or_else(|e| e),
            Error::FetchLimitUnsupported(t) => FetchLimitUnsupported::new_err((t,)),
            Error::SharedRepositoriesUnsupported(t) => SharedRepositoriesUnsupported::new_err((t,)),
            Error::NoRepositoryPresent => {
                Python::attach(|py| NoRepositoryPresent::new_err((py.None(),)))
            }
            Error::LockFailed(why) => Python::attach(|py| LockFailed::new_err((py.None(), why))),
            Error::FileExists(p, extra) => {
                FileExists::new_err((p.to_string_lossy().to_string(), extra))
            }
            Error::LockContention(_lock, msg) => {
                Python::attach(|py| LockContention::new_err((py.None(), msg)))
            }
            Error::NotImplemented => pyo3::exceptions::PyNotImplementedError::new_err(()),
            Error::NoSuchRevisionInTree(rev) => {
                Python::attach(|py| NoSuchRevisionInTree::new_err((py.None(), rev.to_string())))
            }
            Error::MissingNestedTree(p) => {
                MissingNestedTree::new_err((p.to_string_lossy().to_string(),))
            }
            Error::ImmortalLimbo(p) => ImmortalLimbo::new_err((p.to_string_lossy().to_string(),)),
            Error::MalformedTransform(conflicts) => {
                MalformedTransform::new_err((Python::attach(|py| {
                    conflicts.into_pyobject(py).unwrap().unbind()
                }),))
            }
            Error::TransformRenameFailed(from_path, to_path, why, error) => {
                TransformRenameFailed::new_err((
                    from_path.to_string_lossy().to_string(),
                    to_path.to_string_lossy().to_string(),
                    why,
                    PyErr::from(error),
                ))
            }
            Error::UnexpectedHttpStatus {
                url,
                code,
                extra,
                headers,
            } => UnexpectedHttpStatus::new_err((url.to_string(), code, extra, headers)),
            Error::Timeout => pyo3::exceptions::PyTimeoutError::new_err(()),
            Error::BadHttpRequest(url, reason) => {
                BadHttpRequest::new_err((url.to_string(), reason))
            }
            Error::TransportNotPossible(e) => TransportNotPossible::new_err((e,)),
            Error::IncompatibleFormat(a, b) => IncompatibleFormat::new_err((a, b)),
            Error::NoSuchRevision(rev) => {
                Python::attach(|py| NoSuchRevision::new_err((py.None(), rev.to_string())))
            }
            Error::RevisionNotPresent(rev) => RevisionNotPresent::new_err((rev.to_string(),)),
            Error::NoSuchProject(p) => NoSuchProject::new_err((p,)),
            Error::ForkingDisabled(p) => ForkingDisabled::new_err((p,)),
            Error::ProjectCreationTimeout(p, t) => ProjectCreationTimeout::new_err((p, t)),
            Error::GitLabConflict(p) => GitLabConflict::new_err((p,)),
            Error::HeadChanged(expected, actual) => HeadChanged::new_err((expected, actual)),
            Error::ConflictsInTree => ConflictsInTree::new_err(()),
            Error::SourceNotDerivedFromTarget => SourceNotDerivedFromTarget::new_err(()),
            Error::BranchReferenceLoop => BranchReferenceLoop::new_err(()),
            Error::ReadOnly => Python::attach(|py| ReadOnlyError::new_err((py.None(),))),
            Error::ObjectNotLocked(msg) => ObjectNotLocked::new_err((msg,)),
            Error::RedirectRequested {
                source,
                target,
                is_permanent,
            } => RedirectRequested::new_err((source.to_string(), target.to_string(), is_permanent)),
            Error::NoRoundtrippingSupport => {
                Python::attach(|py| NoRoundtrippingSupport::new_err((py.None(), py.None())))
            }
            Error::NoCompatibleInter => {
                Python::attach(|py| NoCompatibleInter::new_err((py.None(), py.None())))
            }
        }
    }
}

#[test]
fn test_error_unknownformat() {
    let e = Error::UnknownFormat("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnknownFormatError
    Python::attach(|py| {
        assert!(p.is_instance_of::<UnknownFormatError>(py));
    });
}

#[test]
fn test_error_notbrancherror() {
    let e = Error::NotBranchError("foo".to_string(), Some("bar".to_string()));
    let p: PyErr = e.into();
    // Verify that p is an instance of NotBranchError
    Python::attach(|py| {
        assert!(p.is_instance_of::<NotBranchError>(py));
    });
}

#[test]
fn test_error_nocolocatedbranchsupport() {
    let e = Error::NoColocatedBranchSupport;
    let p: PyErr = e.into();
    // Verify that p is an instance of NoColocatedBranchSupport
    Python::attach(|py| {
        assert!(p.is_instance_of::<NoColocatedBranchSupport>(py), "{}", p);
    });
}

#[test]
fn test_error_dependencynotpresent() {
    let e = Error::DependencyNotPresent("foo".to_string(), "bar".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of DependencyNotPresent
    Python::attach(|py| {
        assert!(p.is_instance_of::<DependencyNotPresent>(py));
    });
}

#[test]
fn test_error_dependencynotpresent_with_exception() {
    Python::attach(|py| {
        let cls = py
            .import("breezy.errors")
            .unwrap()
            .getattr("DependencyNotPresent")
            .unwrap();
        let cause = pyo3::exceptions::PyModuleNotFoundError::new_err("No module named 'foo'");
        let err_obj = cls.call1(("foo", cause.into_value(py))).unwrap();

        let error: Error = PyErr::from_value(err_obj).into();
        match error {
            Error::DependencyNotPresent(library, error) => {
                assert_eq!(library, "foo");
                assert_eq!(error, "No module named 'foo'");
            }
            _ => panic!("Expected DependencyNotPresent, got {:?}", error),
        }
    });
}

#[test]
fn test_error_permissiondenied() {
    let e = Error::PermissionDenied(std::path::PathBuf::from("foo"), Some("bar".to_string()));
    let p: PyErr = e.into();
    // Verify that p is an instance of PermissionDenied
    Python::attach(|py| {
        assert!(PermissionDenied::matches(&p, py));
    });
}

#[test]
fn test_error_unsupportedprotocol() {
    let e = Error::UnsupportedProtocol("foo".to_string(), Some("bar".to_string()));
    let p: PyErr = e.into();
    // Verify that p is an instance of UnsupportedProtocol
    Python::attach(|py| {
        assert!(UnsupportedProtocol::matches(&p, py));
    });
}

#[test]
fn test_error_unsupportedprotocol_from_python() {
    Python::attach(|py| {
        let err = py
            .import("breezy.transport")
            .unwrap()
            .call_method1("get_transport", ("nosuch://x/y",))
            .unwrap_err();
        assert!(UnsupportedProtocol::matches(&err, py), "{}", err);

        let error: Error = err.into();
        match error {
            Error::UnsupportedProtocol(url, extra) => {
                assert_eq!(url, "nosuch://x/y");
                assert_eq!(extra.as_deref(), Some(""));
            }
            _ => panic!("Expected UnsupportedProtocol, got {:?}", error),
        }
    });
}

#[test]
fn test_error_unusableredirect() {
    let e = Error::UnusableRedirect("foo".to_string(), "bar".to_string(), "baz".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnusableRedirect
    Python::attach(|py| {
        assert!(UnusableRedirect::matches(&p, py));
    });
}

#[test]
fn test_error_connectionerror() {
    let e = Error::ConnectionError("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of PyConnectionError
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyConnectionError>(py));
    });
}

#[test]
fn test_error_invalidurl() {
    let e = Error::InvalidURL("foo".to_string(), Some("bar".to_string()));
    let p: PyErr = e.into();
    // Verify that p is an instance of InvalidURL
    Python::attach(|py| {
        assert!(p.is_instance_of::<InvalidURL>(py));
    });
}

#[test]
fn test_error_transporterror() {
    let e = Error::TransportError("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of TransportError
    Python::attach(|py| {
        assert!(p.is_instance_of::<TransportError>(py));
    });
}

#[test]
fn test_error_unsupportedformat() {
    let e = Error::UnsupportedFormat("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnsupportedFormatError
    Python::attach(|py| {
        assert!(p.is_instance_of::<UnsupportedFormatError>(py));
    });
}

#[test]
fn test_error_unsupportedvcs() {
    let e = Error::UnsupportedVcs("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnsupportedVcs
    Python::attach(|py| {
        assert!(p.is_instance_of::<UnsupportedVcs>(py));
    });
}

#[cfg(test)]
const UNSUPPORTED_FAKES: &std::ffi::CStr = cr#"
from breezy.errors import UnsupportedVcs

class FakeUnsupportedError(UnsupportedVcs):
    vcs = "svn"

class FakeFormat:
    def __str__(self):
        return "Subversion working directory"
"#;

#[cfg(test)]
fn unsupported_fake<'py>(py: Python<'py>, name: &str) -> Bound<'py, PyAny> {
    PyModule::from_code(
        py,
        UNSUPPORTED_FAKES,
        c"breezyshim_error_fakes.py",
        c"breezyshim_error_fakes",
    )
    .unwrap()
    .getattr(name)
    .unwrap()
}

#[test]
fn test_unsupported_vcs_from_python() {
    Python::attach(|py| {
        let cls = unsupported_fake(py, "FakeUnsupportedError");

        // The plugins raise it with no arguments at all
        let error: Error = PyErr::from_value(cls.call0().unwrap()).into();
        match error {
            Error::UnsupportedVcs(vcs) => assert_eq!(vcs, "svn"),
            other => panic!("Expected UnsupportedVcs, got {:?}", other),
        }

        // And with the format object
        let format = unsupported_fake(py, "FakeFormat").call0().unwrap();
        let kwargs = pyo3::types::PyDict::new(py);
        kwargs.set_item("format", format).unwrap();
        let error: Error = PyErr::from_value(cls.call((), Some(&kwargs)).unwrap()).into();
        match error {
            Error::UnsupportedVcs(vcs) => assert_eq!(vcs, "svn"),
            other => panic!("Expected UnsupportedVcs, got {:?}", other),
        }
    });
}

#[test]
fn test_unsupported_format_with_format_object() {
    Python::attach(|py| {
        let format = unsupported_fake(py, "FakeFormat").call0().unwrap();
        let kwargs = pyo3::types::PyDict::new(py);
        kwargs.set_item("format", format).unwrap();
        let cls = py
            .import("breezy.errors")
            .unwrap()
            .getattr("UnsupportedFormatError")
            .unwrap();
        let error: Error = PyErr::from_value(cls.call((), Some(&kwargs)).unwrap()).into();
        match error {
            Error::UnsupportedFormat(format) => {
                assert_eq!(format, "Subversion working directory")
            }
            other => panic!("Expected UnsupportedFormat, got {:?}", other),
        }
    });
}

#[test]
fn test_unsupported_vcs_roundtrip() {
    let p: PyErr = Error::UnsupportedVcs("svn".to_string()).into();
    Python::attach(|py| {
        assert_eq!(
            p.value(py).str().unwrap().to_string(),
            "Unsupported version control system: svn"
        );
    });
    match Error::from(p) {
        Error::UnsupportedVcs(vcs) => assert_eq!(vcs, "svn"),
        other => panic!("Expected UnsupportedVcs, got {:?}", other),
    }
}

#[test]
fn test_error_remotegiterror() {
    let e = Error::RemoteGitError("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of RemoteGitError
    Python::attach(|py| {
        assert!(p.is_instance_of::<RemoteGitError>(py));
    });
}

#[test]
fn test_error_remotegiterror_no_msg() {
    Python::attach(|py| {
        let breezy_git_remote = py.import("breezy.git.remote").unwrap();
        let remote_git_error_cls = breezy_git_remote.getattr("RemoteGitError").unwrap();
        let err_obj = remote_git_error_cls.call1(("some error",)).unwrap();

        let py_err = PyErr::from_value(err_obj);

        let error: Error = py_err.into();
        match error {
            Error::RemoteGitError(msg) => assert_eq!(msg, "some error"),
            _ => panic!("Expected RemoteGitError, got {:?}", error),
        }
    });
}

#[test]
fn test_error_incompleteread() {
    let e = Error::IncompleteRead(vec![1, 2, 3], Some(4));
    let p: PyErr = e.into();
    // Verify that p is an instance of IncompleteRead
    Python::attach(|py| {
        assert!(p.is_instance_of::<IncompleteRead>(py), "{}", p);
    });
}

#[test]
fn test_error_lineendingerror() {
    let e = Error::LineEndingError("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of LineEndingError
    Python::attach(|py| {
        assert!(p.is_instance_of::<LineEndingError>(py));
    });
}

#[test]
fn test_error_invalidhttpresponse() {
    let e = Error::InvalidHttpResponse(
        "foo".to_string(),
        "bar".to_string(),
        Some("baz".to_string()),
        std::collections::HashMap::new(),
    );
    let p: PyErr = e.into();
    // Verify that p is an instance of InvalidHttpResponse
    Python::attach(|py| {
        assert!(InvalidHttpResponse::matches(&p, py));
    });
}

#[test]
fn test_error_alreadyexists() {
    let e = Error::AlreadyControlDir(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of AlreadyControlDirError
    Python::attach(|py| {
        assert!(p.is_instance_of::<AlreadyControlDirError>(py), "{}", p);
    });
}

#[test]
fn test_error_divergedbranches() {
    let e = Error::DivergedBranches;
    let p: PyErr = e.into();
    // Verify that p is an instance of DivergedBranches
    Python::attach(|py| {
        assert!(p.is_instance_of::<DivergedBranches>(py), "{}", p);
    });
}

#[test]
#[ignore] // WorkspaceDirty takes a tree argument, which is not implemented
fn test_error_workspacedirty() {
    let e = Error::WorkspaceDirty(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of WorkspaceDirty
    Python::attach(|py| {
        assert!(p.is_instance_of::<WorkspaceDirty>(py), "{}", p);
    });
}

#[test]
fn test_error_nosuchfile() {
    let e = Error::NoSuchFile(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of NoSuchFile
    Python::attach(|py| {
        assert!(NoSuchFile::matches(&p, py));
    });
}

#[test]
fn test_error_pointlesscommit() {
    let e = Error::PointlessCommit;
    let p: PyErr = e.into();
    // Verify that p is an instance of PointlessCommit
    Python::attach(|py| {
        assert!(p.is_instance_of::<PointlessCommit>(py));
    });
}

#[test]
fn test_error_nowhoami() {
    let e = Error::NoWhoami;
    let p: PyErr = e.into();
    // Verify that p is an instance of NoWhoami
    Python::attach(|py| {
        assert!(p.is_instance_of::<NoWhoami>(py), "{}", p);
    });
}

#[test]
fn test_error_nosuchtag() {
    let e = Error::NoSuchTag("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of NoSuchTag
    Python::attach(|py| {
        assert!(p.is_instance_of::<NoSuchTag>(py));
    });
}

#[test]
fn test_error_tagalreadyexists() {
    let e = Error::TagAlreadyExists("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of TagAlreadyExists
    Python::attach(|py| {
        assert!(p.is_instance_of::<TagAlreadyExists>(py));
    });
}

#[test]
fn test_timeout_from_python() {
    // TimeoutError is an OSError, so the socket arm used to claim it
    let err = pyo3::exceptions::PyTimeoutError::new_err("timed out");
    match Error::from(err) {
        Error::Timeout => {}
        other => panic!("Expected Timeout, got {:?}", other),
    }
}

#[test]
fn test_socket_error_without_errno() {
    Python::attach(|py| {
        let err = PyErr::from_value(
            py.import("socket")
                .unwrap()
                .getattr("gaierror")
                .unwrap()
                .call1(("Name or service not known",))
                .unwrap(),
        );
        match Error::from(err) {
            Error::Socket(e, detail) => {
                assert!(e.raw_os_error().is_none());
                assert_eq!(detail.as_deref(), Some("Name or service not known"));
            }
            other => panic!("Expected Socket, got {:?}", other),
        }
    });
}

#[test]
fn test_socket_error_without_errno_to_pyerr() {
    let e = Error::Socket(std::io::Error::other("boom"), Some("boom".to_string()));
    let p: PyErr = e.into();
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyOSError>(py), "{}", p);
        assert_eq!(p.value(py).str().unwrap().to_string(), "boom");
    });
}

#[test]
fn test_error_socket() {
    let e = Error::Socket(std::io::Error::from_raw_os_error(0), None);
    let p: PyErr = e.into();
    // Verify that p is an instance of error
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyOSError>(py));
    });
}

#[test]
fn test_error_socket_display_includes_detail() {
    let e = Error::Socket(
        std::io::Error::from_raw_os_error(2),
        Some("[Errno 2] No such file or directory: '/tmp/example.sock'".to_string()),
    );
    assert!(format!("{}", e).contains("/tmp/example.sock"));
}

#[test]
fn test_error_other() {
    let e = Error::Other(PyErr::new::<UnknownFormatError, _>((("foo",),)));
    let p: PyErr = e.into();
    // Verify that p is an instance of error
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyException>(py));
    });
}

#[test]
fn test_error_forge_login_required() {
    let e = Error::ForgeLoginRequired;
    let p: PyErr = e.into();
    // Verify that p is an instance of ForgeLoginRequired
    Python::attach(|py| {
        assert!(p.is_instance_of::<ForgeLoginRequired>(py));
    });
}

#[test]
fn test_error_unsupported_forge() {
    let e = Error::UnsupportedForge("http://example.com".parse().unwrap());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnsupportedForge
    Python::attach(|py| {
        assert!(p.is_instance_of::<UnsupportedForge>(py));
    });
}

#[test]
fn test_error_forge_project_exists() {
    let e = Error::ForgeProjectExists("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of AlreadyControlDirError
    Python::attach(|py| {
        assert!(p.is_instance_of::<AlreadyControlDirError>(py), "{}", p);
    });
}

#[test]
fn test_error_merge_proposal_exists() {
    let e = Error::MergeProposalExists(
        "http://source.com".parse().unwrap(),
        Some("http://target.com".parse().unwrap()),
    );
    let p: PyErr = e.into();
    // Verify that p is an instance of MergeProposalExists
    Python::attach(|py| {
        assert!(p.is_instance_of::<MergeProposalExists>(py), "{}", p);
    });
}

#[test]
#[ignore] // UnsupportedOperation takes two arguments, which is not implemented
fn test_error_unsupported_operation() {
    let e = Error::UnsupportedOperation("foo".to_string(), "bar".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of UnsupportedOperation
    Python::attach(|py| {
        assert!(p.is_instance_of::<UnsupportedOperation>(py), "{}", p);
    });
}

#[test]
fn test_error_protected_branch_hook_declined() {
    let e = Error::ProtectedBranchHookDeclined("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of ProtectedBranchHookDeclined
    Python::attach(|py| {
        assert!(p.is_instance_of::<ProtectedBranchHookDeclined>(py), "{}", p);
    });
}

#[test]
// Ignored on Windows due to dulwich permission errors when creating .git directories in CI
#[cfg_attr(target_os = "windows", ignore)]
fn test_binding_unsupported_from_bind() {
    use crate::branch::Branch;
    let td = tempfile::tempdir().unwrap();
    let url = |name: &str| Url::from_directory_path(td.path().join(name)).unwrap();
    let local = crate::controldir::create_branch_convenience_as_generic(&url("local"), None, "git")
        .unwrap();
    let master =
        crate::controldir::create_branch_convenience_as_generic(&url("master"), None, "git")
            .unwrap();
    match local.bind(&master) {
        Err(Error::BindingUnsupported(u)) => assert_eq!(u, local.get_user_url()),
        other => panic!("Expected BindingUnsupported, got {:?}", other),
    }
}

#[test]
fn test_binding_unsupported_roundtrip() {
    let url: Url = "file:///probe/".parse().unwrap();
    let p: PyErr = Error::BindingUnsupported(url.clone()).into();
    Python::attach(|py| {
        assert!(BindingUnsupported::matches(&p, py), "{}", p);
        assert!(p.is_instance_of::<UnsupportedOperation>(py), "{}", p);
    });
    match Error::from(p) {
        Error::BindingUnsupported(u) => assert_eq!(u, url),
        other => panic!("Expected BindingUnsupported, got {:?}", other),
    }
}

#[test]
fn test_fetch_limit_unsupported_from_python() {
    Python::attach(|py| {
        let interbranch = py
            .eval(c"type('InterProbe', (), {})()", None, None)
            .unwrap();
        let err = FetchLimitUnsupported::new_err((interbranch.unbind(),));
        match Error::from(err) {
            Error::FetchLimitUnsupported(tname) => assert_eq!(tname, "InterProbe"),
            other => panic!("Expected FetchLimitUnsupported, got {:?}", other),
        }
    });
}

#[test]
fn test_fetch_limit_unsupported_roundtrip() {
    let p: PyErr = Error::FetchLimitUnsupported("InterProbe".to_string()).into();
    Python::attach(|py| {
        assert!(FetchLimitUnsupported::matches(&p, py), "{}", p);
        assert!(p.is_instance_of::<UnsupportedOperation>(py), "{}", p);
    });
    match Error::from(p) {
        Error::FetchLimitUnsupported(tname) => assert_eq!(tname, "InterProbe"),
        other => panic!("Expected FetchLimitUnsupported, got {:?}", other),
    }
}

#[test]
fn test_shared_repositories_unsupported_from_python() {
    Python::attach(|py| {
        let format = py
            .eval(c"type('FormatProbe', (), {})()", None, None)
            .unwrap();
        let err = SharedRepositoriesUnsupported::new_err((format.unbind(),));
        match Error::from(err) {
            Error::SharedRepositoriesUnsupported(tname) => assert_eq!(tname, "FormatProbe"),
            other => panic!("Expected SharedRepositoriesUnsupported, got {:?}", other),
        }
    });
}

#[test]
fn test_shared_repositories_unsupported_roundtrip() {
    let p: PyErr = Error::SharedRepositoriesUnsupported("FormatProbe".to_string()).into();
    Python::attach(|py| {
        assert!(SharedRepositoriesUnsupported::matches(&p, py), "{}", p);
        assert!(p.is_instance_of::<UnsupportedOperation>(py), "{}", p);
    });
    match Error::from(p) {
        Error::SharedRepositoriesUnsupported(tname) => assert_eq!(tname, "FormatProbe"),
        other => panic!("Expected SharedRepositoriesUnsupported, got {:?}", other),
    }
}

#[test]
#[ignore] // NoRepositoryPresent takes an argument, which is not implemented
fn test_error_no_repository_present() {
    let e = Error::NoRepositoryPresent;
    let p: PyErr = e.into();
    // Verify that p is an instance of NoRepositoryPresent
    Python::attach(|py| {
        assert!(p.is_instance_of::<NoRepositoryPresent>(py), "{}", p);
    });
}

#[test]
#[ignore] // LockFailed takes a lockfile argument, which is not implemented
fn test_error_lock_failed() {
    let e = Error::LockFailed("bar".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of LockFailed
    Python::attach(|py| {
        assert!(p.is_instance_of::<LockFailed>(py), "{}", p);
    });
}

#[test]
fn test_error_file_exists() {
    let e = Error::FileExists(std::path::PathBuf::from("foo"), Some("bar".to_string()));
    let p: PyErr = e.into();
    // Verify that p is an instance of FileExists
    Python::attach(|py| {
        assert!(FileExists::matches(&p, py), "{}", p);
    });
}

#[test]
fn test_error_lock_contention() {
    let e = Error::LockContention("foo".to_string(), "bar".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of LockContention
    Python::attach(|py| {
        assert!(p.is_instance_of::<LockContention>(py), "{}", p);
    });
}

#[test]
fn test_error_notimplementederror() {
    let e = Error::NotImplemented;
    let p: PyErr = e.into();
    // Verify that p is an instance of PyNotImplementedError
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyNotImplementedError>(py));
    });
}

#[test]
fn test_missing_nested_tree() {
    let e = Error::MissingNestedTree(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of MissingNestedTree
    Python::attach(|py| {
        assert!(p.is_instance_of::<MissingNestedTree>(py), "{}", p);
    });
}

#[test]
fn test_immortal_limbo() {
    let e = Error::ImmortalLimbo(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of ImmortalLimbo
    Python::attach(|py| {
        assert!(p.is_instance_of::<ImmortalLimbo>(py), "{}", p);
    });
}

#[test]
fn test_malformed_transform() {
    let e = Error::MalformedTransform(vec![]);

    let p: PyErr = e.into();
    // Verify that p is an instance of MalformedTransform
    Python::attach(|py| {
        assert!(p.is_instance_of::<MalformedTransform>(py), "{}", p);
    });
}

#[test]
fn test_transform_rename_failed() {
    let e = Error::TransformRenameFailed(
        std::path::PathBuf::from("foo"),
        std::path::PathBuf::from("bar"),
        "baz".to_string(),
        std::io::Error::new(std::io::ErrorKind::NotFound, "foo"),
    );
    let p: PyErr = e.into();
    // Verify that p is an instance of TransformRenameFailed
    Python::attach(|py| {
        assert!(p.is_instance_of::<TransformRenameFailed>(py), "{}", p,);
    });
}

#[test]
fn test_unexpected_http_status() {
    let e = Error::UnexpectedHttpStatus {
        url: url::Url::parse("http://example.com").unwrap(),
        code: 404,
        extra: Some("bar".to_string()),
        headers: std::collections::HashMap::new(),
    };
    let p: PyErr = e.into();
    // Verify that p is an instance of UnexpectedHttpStatus
    Python::attach(|py| {
        assert!(UnexpectedHttpStatus::matches(&p, py), "{}", p);
    });
}

#[test]
fn test_unexpected_http_status_with_httpmessage() {
    // Test that we can convert UnexpectedHttpStatus with HTTPMessage headers
    Python::attach(|py| {
        // Create a mock HTTPMessage by using email.message.Message (HTTPMessage inherits from it)
        let email_module = py.import("email.message").unwrap();
        let message_class = email_module.getattr("Message").unwrap();
        let headers = message_class.call0().unwrap();

        // Add some headers using the standard interface
        let _ = headers.call_method1("__setitem__", ("Content-Type", "text/html"));
        let _ = headers.call_method1("__setitem__", ("Server", "TestServer"));

        // Create an UnexpectedHttpStatus error with HTTPMessage headers
        let err = UnexpectedHttpStatus::new_err((
            "http://example.com",
            404,
            Some("Not Found"),
            headers.unbind(),
        ));

        // Convert to Rust Error - this should not panic
        let rust_err: Error = err.into();

        // Verify we got the right error type
        match rust_err {
            Error::UnexpectedHttpStatus {
                url,
                code,
                extra,
                headers,
            } => {
                assert_eq!(url.to_string(), "http://example.com/");
                assert_eq!(code, 404);
                assert_eq!(extra, Some("Not Found".to_string()));
                // Verify headers were extracted (at least the ones we set)
                assert_eq!(headers.get("Content-Type"), Some(&"text/html".to_string()));
                assert_eq!(headers.get("Server"), Some(&"TestServer".to_string()));
            }
            _ => panic!("Expected UnexpectedHttpStatus error, got {:?}", rust_err),
        }
    });
}

#[test]
fn test_invalid_http_response_with_httpmessage() {
    // Test that we can convert InvalidHttpResponse with HTTPMessage headers
    Python::attach(|py| {
        // Create a mock HTTPMessage
        let email_module = py.import("email.message").unwrap();
        let message_class = email_module.getattr("Message").unwrap();
        let headers = message_class.call0().unwrap();

        // Add some headers
        let _ = headers.call_method1("__setitem__", ("X-Custom", "value"));

        // Create an InvalidHttpResponse error with HTTPMessage headers
        let err = InvalidHttpResponse::new_err((
            "http://example.com",
            "Invalid response",
            py.None(),
            headers.unbind(),
        ));

        // Convert to Rust Error - this should not panic (that's the bug we're fixing)
        let rust_err: Error = err.into();

        // Verify we got the right error type
        match rust_err {
            Error::InvalidHttpResponse(path, msg, _orig_error, headers) => {
                assert_eq!(path, "http://example.com");
                assert_eq!(msg, "Invalid response");
                // The key test: verify HTTPMessage headers were properly extracted without panicking
                assert_eq!(headers.get("X-Custom"), Some(&"value".to_string()));
            }
            _ => panic!("Expected InvalidHttpResponse error, got {:?}", rust_err),
        }
    });
}

#[test]
fn test_timeout() {
    let e = Error::Timeout;
    let p: PyErr = e.into();
    // Verify that p is an instance of PyTimeoutError
    Python::attach(|py| {
        assert!(p.is_instance_of::<pyo3::exceptions::PyTimeoutError>(py));
    });
}

#[test]
fn test_bad_http_request() {
    let e = Error::BadHttpRequest("http://example.com".parse().unwrap(), "foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of BadHttpRequest
    Python::attach(|py| {
        assert!(BadHttpRequest::matches(&p, py), "{}", p);
    });
    match Error::from(p) {
        Error::BadHttpRequest(url, reason) => {
            assert_eq!(url.as_str(), "http://example.com/");
            assert_eq!(reason, "foo");
        }
        e => panic!("Expected BadHttpRequest error, got {:?}", e),
    }
}

#[test]
fn test_transport_not_possible() {
    let e = Error::TransportNotPossible("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of TransportNotPossible
    Python::attach(|py| {
        assert!(TransportNotPossible::matches(&p, py), "{}", p);
    });
}

#[test]
fn test_incompatible_format() {
    let e = Error::IncompatibleFormat("foo".to_string(), "bar".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of IncompatibleFormat
    Python::attach(|py| {
        assert!(p.is_instance_of::<IncompatibleFormat>(py), "{}", p);
    });
}

#[test]
fn test_no_such_project() {
    let e = Error::NoSuchProject("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of NoSuchProject
    Python::attach(|py| {
        assert!(p.is_instance_of::<NoSuchProject>(py), "{}", p);
    });
}

#[test]
fn test_forking_disabled() {
    let e = Error::ForkingDisabled("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of ForkingDisabled
    Python::attach(|py| {
        assert!(p.is_instance_of::<ForkingDisabled>(py), "{}", p);
    });
}

#[test]
fn test_gitlab_conflict() {
    let e = Error::GitLabConflict("foo".to_string());
    let p: PyErr = e.into();
    // Verify that p is an instance of GitLabConflict
    Python::attach(|py| {
        assert!(p.is_instance_of::<GitLabConflict>(py), "{}", p);
    });
}

#[test]
fn test_head_changed() {
    // Older versions of Breezy lack HeadChanged.
    if Python::attach(|py| versioned_exception(py, HeadChanged::CANDIDATES).is_err()) {
        return;
    }
    let e = Error::HeadChanged(
        crate::RevisionId::from(b"git-v1:a".to_vec()),
        Some(crate::RevisionId::from(b"git-v1:b".to_vec())),
    );
    let p: PyErr = e.into();
    Python::attach(|py| {
        assert!(HeadChanged::matches(&p, py), "{}", p);
    });
    assert!(matches!(
        Error::from(p),
        Error::HeadChanged(expected, Some(actual))
            if expected.as_bytes() == b"git-v1:a" && actual.as_bytes() == b"git-v1:b"
    ));
}

#[test]
fn test_conflicts_in_tree() {
    let e = Error::ConflictsInTree;
    let p: PyErr = e.into();
    // Verify that p is an instance of ConflictsInTree
    Python::attach(|py| {
        assert!(p.is_instance_of::<ConflictsInTree>(py), "{}", p);
    });
}

#[test]
fn test_project_creation_timeout() {
    let e = Error::ProjectCreationTimeout("foo".to_string(), chrono::Duration::seconds(0));
    let p: PyErr = e.into();
    // Verify that p is an instance of ProjectCreationTimeout
    Python::attach(|py| {
        assert!(p.is_instance_of::<ProjectCreationTimeout>(py), "{}", p);
    });
}

#[test]
fn test_project_creation_timeout_from_python() {
    Python::attach(|py| {
        let timeout = chrono::Duration::seconds(50).into_pyobject(py).unwrap();
        let err = ProjectCreationTimeout::new_err(("myproject", timeout.unbind()));
        match Error::from(err) {
            Error::ProjectCreationTimeout(project, timeout) => {
                assert_eq!(project, "myproject");
                assert_eq!(timeout, chrono::Duration::seconds(50));
            }
            other => panic!("Expected ProjectCreationTimeout, got {:?}", other),
        }
    });
}

#[test]
fn test_project_creation_timeout_display() {
    let e = Error::ProjectCreationTimeout("myproject".to_string(), chrono::Duration::seconds(50));
    assert_eq!(
        e.to_string(),
        "Project creation timeout: myproject after 50 seconds"
    );
}

#[test]
fn test_already_branch() {
    let e = Error::AlreadyBranch(std::path::PathBuf::from("foo"));
    let p: PyErr = e.into();
    // Verify that p is an instance of AlreadyBranchError
    Python::attach(|py| {
        assert!(p.is_instance_of::<AlreadyBranchError>(py), "{}", p);
    });
}

#[test]
fn test_redirect_requested_from_python() {
    Python::attach(|py| {
        let cls = versioned_exception(py, RedirectRequested::CANDIDATES)
            .unwrap()
            .into_bound(py);

        let err = PyErr::from_value(
            cls.call1(("http://example.com/a", "http://example.com/b", true))
                .unwrap(),
        );
        match Error::from(err) {
            Error::RedirectRequested {
                source,
                target,
                is_permanent,
            } => {
                assert_eq!(source.as_str(), "http://example.com/a");
                assert_eq!(target.as_str(), "http://example.com/b");
                assert!(is_permanent);
            }
            other => panic!("Expected RedirectRequested, got {:?}", other),
        }

        let err = PyErr::from_value(
            cls.call1(("http://example.com/a", "http://example.com/b"))
                .unwrap(),
        );
        match Error::from(err) {
            Error::RedirectRequested { is_permanent, .. } => assert!(!is_permanent),
            other => panic!("Expected RedirectRequested, got {:?}", other),
        }
    });
}

#[test]
fn test_redirect_requested_roundtrip() {
    let e = Error::RedirectRequested {
        source: "http://example.com/a".parse().unwrap(),
        target: "http://example.com/b".parse().unwrap(),
        is_permanent: true,
    };
    let p: PyErr = e.into();
    Python::attach(|py| {
        assert!(RedirectRequested::matches(&p, py), "{}", p);
        assert_eq!(
            p.value(py).str().unwrap().to_string(),
            "http://example.com/a is permanently redirected to http://example.com/b"
        );
    });
    match Error::from(p) {
        Error::RedirectRequested { is_permanent, .. } => assert!(is_permanent),
        other => panic!("Expected RedirectRequested, got {:?}", other),
    }
}

#[test]
fn test_redirect_requested() {
    let e = Error::RedirectRequested {
        source: "http://example.com".parse().unwrap(),
        target: "http://example.com".parse().unwrap(),
        is_permanent: true,
    };
    let p: PyErr = e.into();
    // Verify that p is an instance of RedirectRequested
    Python::attach(|py| {
        assert!(RedirectRequested::matches(&p, py), "{}", p);
    });
}

#[test]
fn test_fetch_depth_unsupported_from_python() {
    Python::attach(|py| {
        // Breezy 3.3 has no FetchDepthUnsupported.
        let errors = py.import("breezy.errors").unwrap();
        let Ok(cls) = errors.getattr("FetchDepthUnsupported") else {
            return;
        };
        let interbranch = py
            .eval(c"type('InterProbe', (), {})()", None, None)
            .unwrap();
        let err = PyErr::from_value(cls.call1((interbranch,)).unwrap());
        match Error::from(err) {
            Error::FetchDepthUnsupported(tname) => assert_eq!(tname, "InterProbe"),
            other => panic!("Expected FetchDepthUnsupported, got {:?}", other),
        }
    });
}

#[test]
fn test_fetch_depth_unsupported_roundtrip() {
    Python::attach(|py| {
        // Breezy 3.3 has no FetchDepthUnsupported.
        let errors = py.import("breezy.errors").unwrap();
        if errors.getattr("FetchDepthUnsupported").is_err() {
            return;
        }
        let p: PyErr = Error::FetchDepthUnsupported("InterProbe".to_string()).into();
        assert!(FetchDepthUnsupported::matches(&p, py), "{}", p);
        assert!(p.is_instance_of::<UnsupportedOperation>(py), "{}", p);
        match Error::from(p) {
            Error::FetchDepthUnsupported(tname) => assert_eq!(tname, "InterProbe"),
            other => panic!("Expected FetchDepthUnsupported, got {:?}", other),
        }
    });
}
