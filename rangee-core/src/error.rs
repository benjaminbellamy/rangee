use std::io;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },

    #[error("database {path}: {source}")]
    Db {
        path: PathBuf,
        source: rusqlite::Error,
    },

    #[error("{path}: database version {found} is not supported (expected {expected})")]
    SchemaVersion {
        path: PathBuf,
        found: i64,
        expected: i64,
    },

    #[error("invalid album name {name:?}: {reason}")]
    InvalidAlbumName { name: String, reason: &'static str },

    #[error("cannot search {term:?}: {reason}")]
    InvalidSearch { term: String, reason: &'static str },

    #[error("album {name:?} differs only by case from the existing album {existing:?}")]
    AlbumNameCollision { name: String, existing: String },

    #[error(
        "album {album:?} holds photos of several days directly in its folder: it cannot be sorted into day folders"
    )]
    AlbumSpansDays { album: String },

    #[error("album {0:?} already exists")]
    AlbumExists(String),

    #[error("another album is already called {name:?} in the library {drive}")]
    AlbumNamedElsewhere { name: String, drive: PathBuf },

    #[error(
        "album {0:?} is at several places of the library: open the library again for it to be brought together"
    )]
    AlbumScattered(String),

    #[error("the library {0} is locked")]
    DriveLocked(PathBuf),

    #[error("album {0:?} is not in the library")]
    NoSuchAlbum(String),

    #[error("{0}: no photo to read")]
    NothingToRead(PathBuf),

    #[error("{0}: no DCIM folder")]
    NoDcim(PathBuf),

    #[error("{0}: file name is not valid Unicode")]
    NonUnicodeName(PathBuf),

    #[error("{file} is inside the library {drive}: its files are already there")]
    SourceInsideDrive { file: PathBuf, drive: PathBuf },

    #[error("not enough space in the library: {needed} bytes needed, {available} available")]
    DriveFull { needed: u64, available: u64 },

    #[error(
        "{drive}: {failures} copies in a row, read back, differ from their source: the disk is probably faulty"
    )]
    DriveFaulty { drive: PathBuf, failures: u32 },

    #[error("{path}: unknown value {value:?} in database")]
    BadValue { path: PathBuf, value: String },

    #[error("{path}: does not know the kind of change {kind:?}")]
    Changed { path: PathBuf, kind: String },

    #[error("{album}: no photo named {stem:?}")]
    NoSuchPhoto { album: PathBuf, stem: String },

    #[error("{path}: its picture cannot be read: {reason}")]
    Picture { path: PathBuf, reason: String },

    #[error("{path}: not a readable XMP file: {reason}")]
    Sidecar { path: PathBuf, reason: String },

    #[error("{0}: not the identity of a library as rangée writes it")]
    Identity(PathBuf),

    #[error("{0}: not a library of rangée")]
    NoIdentity(PathBuf),

    #[error("{here} and {there} do not hold the same library")]
    OtherLibrary { here: PathBuf, there: PathBuf },

    #[error("{here} and {there} are the same copy")]
    SameCopy { here: PathBuf, there: PathBuf },

    #[error("{here} and {there} are copies of one library: sync them instead")]
    SameLibrary { here: PathBuf, there: PathBuf },

    #[error("{0}: not an empty folder")]
    NotEmpty(PathBuf),

    #[error("{0}: inside the folder of another library")]
    InALibrary(PathBuf),

    #[error("describing photos: {0}")]
    Describing(String),

    /// The web space of the user could not be used for shared albums.
    #[error("{0}")]
    WebSpace(crate::web_space::Refusal),
    #[error("sharing photos: {0}")]
    Publishing(String),

    #[error("backing up: {0}")]
    Backup(String),

    #[error("this passphrase does not open the backup")]
    WrongPassphrase,

    #[error("cannot be decrypted: {0}")]
    Sealed(String),

    #[error("the online storage refused: {code}: {message}")]
    Storage { code: String, message: String },

    #[error("the online storage cannot be reached: {0}")]
    Unreachable(String),

    #[error("faces cannot be looked for: {0}")]
    Faces(String),

    #[error("place names: {0}")]
    PlaceService(String),

    #[error("reading what the storages cost: {0}")]
    Billing(String),

    #[error("messages from the website: {0}")]
    News(String),

    #[error("the detailed map: {0}")]
    Map(String),

    #[error("Ollama: {0}")]
    Ollama(String),

    #[error("the music: {0}")]
    Music(String),

    #[error("the device plugged by USB: {0}")]
    Device(String),
}

impl Error {
    pub(crate) fn io(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
        move |source| Error::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn db(path: &Path) -> impl FnOnce(rusqlite::Error) -> Error + '_ {
        move |source| {
            // The databases of a locked drive are opened to be read only.
            if source.sqlite_error_code() == Some(rusqlite::ErrorCode::ReadOnly)
                && let Some(drive) = crate::lock::drive_of(path)
            {
                return Error::DriveLocked(drive.to_path_buf());
            }
            Error::Db {
                path: path.to_path_buf(),
                source,
            }
        }
    }
}
