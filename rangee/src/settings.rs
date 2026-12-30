//! Preferences kept on the computer. Nothing about the photos is stored here.

use crate::album_order::AlbumOrder;
use crate::bell::Kind;
use crate::button_face::FACES;
use crate::reminders::{DELAYS, USUAL_DELAY};
use crate::rights::{Asked, TYPED_PIXELS};
use crate::slideshow;
use rangee_core::commons::Licence;
use rangee_core::memories;
use rangee_core::photo_challenge;
use rangee_core::rights;
use std::path::{Path, PathBuf};

use gtk::glib;
use rangee_core::alike::{LOOSEST_DIFFERENCE, USUAL_DIFFERENCE};
use rangee_core::backup::{Albums, StorageClass};
use rangee_core::image_copy::{CopyAs, Metadata};
use rangee_core::places::DEFAULT_SERVICE;
use rangee_core::queue::Job;
use rangee_core::scan::Takes;
use rangee_core::web_space::Way;

const GROUP: &str = "rangee";
const DELETE_FROM_CARD_DEFAULT: &str = "delete-from-card-default";
const RECENT_DRIVES: &str = "recent-drives";
const RECENT_ALBUMS: &str = "recent-albums";
const MAX_RECENT_ALBUMS: usize = 5;
const HIDDEN_DRIVES: &str = "hidden-drives";
const INFO_FOLDED: &str = "info-folded";
const ACTIVE_DRIVE: &str = "active-drive";
const DRIVES_ELSEWHERE: &str = "drives-elsewhere";
const COPIES_ASIDE: &str = "copies-set-aside";
const COMPUTER: &str = "computer";
const MAX_RECENT_DRIVES: usize = 8;
const VERIFY_STARTED: &str = "verify-started";
const THEME: &str = "theme";
const LANGUAGE: &str = "language";
const MANUAL_LANGUAGE: &str = "manual-language";
const DEFAULT_ACTION: &str = "default-action";
const PLACE_SERVICE: &str = "place-service";
const IMPORT_BY_PLACE: &str = "import-by-place";
const IMPORT_PICTURES: &str = "import-pictures";
const IMPORT_RAWS: &str = "import-raws";
const IMPORT_FILMS: &str = "import-films";
const BORROW_POSITIONS: &str = "borrow-positions";
const BORROW_MINUTES: &str = "borrow-positions-minutes";
const THUMB_WIDTH: &str = "thumb-width";
const SLIDESHOW_MODE: &str = "slideshow-mode";
const MEMORIES_PLAY: &str = "memories-play";
const MEMORIES_PAGE: &str = "page";
const SLIDESHOW_SECONDS: &str = "slideshow-seconds";
const SIDEBAR_WIDTH: &str = "sidebar-width";
const INFO_WIDTH: &str = "info-width";
const INFO_SHOWN: &str = "info-shown";
const GROUP_ALIKE: &str = "group-alike";
const ALBUM_ORDER: &str = "album-order";
const SCRIPT_KEYS: &str = "script-keys";
const DATES_LATEST_FIRST: &str = "dates-latest-first";
const ALBUMS_AWAY: &str = "albums-away";
const SHOWN_KINDS: &str = "shown-kinds";
const SHOWN_QUALITY: &str = "shown-quality";
const ALIKE_DIFFERENCE: &str = "alike-difference";
const DESCRIBE_ADDRESS: &str = "describe-address";
const DESCRIBE_MODEL: &str = "describe-model";
const DESCRIBE_LANGUAGE: &str = "describe-language";
const DESCRIBE_BY_ITSELF: &str = "describe-by-itself";
const MEASURE_AT_IMPORT: &str = "measure-at-import";
const PEOPLE_AT_IMPORT: &str = "people-at-import";
const TEXT_AT_IMPORT: &str = "text-at-import";
const POST_MODEL: &str = "post-model";
const SCRIPT_MODEL: &str = "script-model";
const POST_LANGUAGE: &str = "post-language";
const LAST_ALBUM: &str = "last-album";
const COMMONS_ACCOUNT: &str = "commons-account";
const COMMONS_LIVE: &str = "commons-live";
const COMMONS_LICENCE: &str = "commons-licence";
const COMMONS_AT_IMPORT: &str = "commons-at-import";
const COMMONS_LANGUAGES: &str = "commons-languages";
const COMMONS_AUTHOR: &str = "commons-author";
const AUTHOR: &str = "author";
const WIKIPORTRAITS: &str = "wikiportraits";
const HIDDEN_ON_COMMONS: &str = "hidden-commons";
const PIXELFED_ADDRESS: &str = "pixelfed-address";
const PIXELFED_ACCOUNT: &str = "pixelfed-account";
const POST_SEEN_BY: &str = "post-seen-by";
const POST_CAMERA: &str = "post-camera";
const AI: &str = "ai";
const REWRITE_TEMPERATURE: &str = "rewrite-temperature";
const IMMICH_ADDRESS: &str = "immich-address";
const IMMICH_KEY_SAVED: &str = "immich-key-saved";
const BACKUP_ADDRESS: &str = "backup-address";
const BACKUP_BUCKET: &str = "backup-bucket";
const BACKUP_KEYS_SAVED: &str = "backup-keys-saved";
const BACKUP_PASSPHRASE_SAVED: &str = "backup-passphrase-saved";
const BACKUP_LIBRARY: &str = "backup-library";
const BACKUP_DONE: &str = "backup-done";
const STORAGE_RECEIVES: &str = "receives";
/// Before the number of a storage, the name of its group.
const STORAGE_GROUP: &str = "storage-";
const STORAGE_ADDRESS: &str = "address";
const STORAGE_BUCKET: &str = "bucket";
const STORAGE_KEYS_SAVED: &str = "keys-saved";
const STORAGE_PASSPHRASE_SAVED: &str = "passphrase-saved";
const STORAGE_LIBRARY: &str = "library";
/// Where messages are read, when not on the website of rangée; for trials.
const NEWS_ADDRESS: &str = "news-address";
const CHALLENGE_ADDRESS: &str = "challenge-address";
const ON_DESKTOP: &str = "tell-on-desktop";
const MEMORIES: &str = "memories";
const MEMORIES_WRITTEN: &str = "memories-written";
const ASK_IN_ADDRESS_BAR: &str = "ask-in-address-bar";
const LATE_AFTER: &str = "late-after-months";
const STORAGE_LACKING: &str = "lacking";
const STORAGE_UNFINISHED: &str = "unfinished";
const STORAGE_UNFINISHED_ALBUM: &str = "unfinished-album";
const INTERRUPTED: &str = "interrupted";
const FAILED: &str = "failed";
const STORAGE_ALL_ALBUMS: &str = "all-albums";
const STORAGE_ALBUMS_SENT: &str = "albums-sent";
const STORAGE_ALBUMS_NOT_SENT: &str = "albums-not-sent";
/// The photos filed by day, among the names of albums, none of which is so.
const FILED_BY_DAY: &str = "/";
const STORAGE_CLASS: &str = "class";
const STORAGE_PRICE: &str = "price";
const STORAGE_DONE: &str = "done";
const PUBLISH_WITH_RAW: &str = "publish-with-raw";

/// Before the number of a place for shared albums, the name of its group.
const SHARED_PLACE_GROUP: &str = "shared-place-";
const SHARED_WAY: &str = "way";
const SHARED_ADDRESS: &str = "address";
const SHARED_BUCKET: &str = "bucket";
const SHARED_SERVER: &str = "server";
const SHARED_USER: &str = "user";
const SHARED_FOLDER: &str = "folder";
const SHARED_SITE: &str = "site";
const SHARED_SERVER_KEY: &str = "server-key";
const SHARED_SECRET_SAVED: &str = "secret-saved";
const LARGEST_ON_A_PAGE: u32 = 2048;
const SHARED_ALBUMS_GO_TO: &str = "shared-albums-go-to";

fn shared_place_group(id: u32) -> String {
    format!("{SHARED_PLACE_GROUP}{id}")
}

fn storage_group(id: u32) -> String {
    format!("{STORAGE_GROUP}{id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyUnfinished {
    /// The user stopped it, or rangée did not run until its end.
    Interrupted,
    Failed,
}

/// A backup that did not go to its end: of one album, or of all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfinished {
    pub why: WhyUnfinished,
    pub album: Option<String>,
}

/// A storage the encrypted backup can go to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Storage {
    pub id: u32,
    /// Both empty until the user says.
    pub address: String,
    pub bucket: String,
    /// Whether the keyring held its keys, and its passphrase, when it was
    /// last asked.
    pub keys_saved: bool,
    pub passphrase_saved: bool,
    /// Which library was last backed up whole there from this computer, and
    /// when.
    pub last_backup: Option<(String, String)>,
    /// How many of the photos to send were not there when it was last looked
    /// at, if it was since the last backup.
    pub lacking: Option<usize>,
    /// The last backup, when it did not go to its end.
    pub unfinished: Option<Unfinished>,
    /// Whether the backups go there: not to one that another fills.
    pub receives: bool,
    pub sends: Albums,
    /// How the photos sent from now on are kept there.
    pub class: StorageClass,
    /// What a GiB costs there for a month, in euros, as typed; empty when
    /// nothing was.
    pub price: String,
}

impl Storage {
    pub fn is_named(&self) -> bool {
        !self.address.is_empty() && !self.bucket.is_empty()
    }

    /// Whether the albums have something to say of it: not when it is not
    /// ticked, as nothing is sent there.
    pub fn takes_albums(&self) -> bool {
        self.receives && self.is_named()
    }

    /// Whether everything needed to back up was given, as far as is known
    /// without asking the keyring.
    pub fn is_ready(&self) -> bool {
        self.is_named() && self.keys_saved && self.passphrase_saved
    }

    /// What tells it from the others, for what is remembered of it.
    pub fn name(&self) -> String {
        format!("{}/{}", self.address, self.bucket)
    }
}

/// A place albums shared by a link can go to, apart from the backup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedPlace {
    pub id: u32,
    /// How files go to the web space; `None` for an S3 container.
    pub way: Option<Way>,
    /// Those of an S3 container.
    pub address: String,
    pub bucket: String,
    /// Those of a web space: its server, the user there, the folder of the
    /// albums, and the address that shows that folder.
    pub server: String,
    pub user: String,
    pub folder: String,
    pub site: String,
    /// The key of the server the user accepted, for SFTP.
    pub server_key: Option<String>,
    /// Whether the keyring held its keys or its password when it was last
    /// asked.
    pub secret_saved: bool,
}

impl SharedPlace {
    pub fn is_named(&self) -> bool {
        match self.way {
            None => !self.address.is_empty() && !self.bucket.is_empty(),
            Some(_) => !self.server.is_empty() && !self.user.is_empty() && !self.site.is_empty(),
        }
    }
}

/// What rangée tells with a sound, for who is not looking at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// An import ended and every file is on the drive: the source drive
    /// can be changed for the next one.
    ImportDone,
    /// A task ended with something to look at.
    Error,
}

impl Sound {
    fn key(self) -> &'static str {
        match self {
            Sound::ImportDone => "sound-import-done",
            Sound::Error => "sound-on-error",
        }
    }

    /// The sound of the system's sound theme that says it.
    pub fn file(self) -> &'static str {
        match self {
            Sound::ImportDone => "/usr/share/sounds/freedesktop/stereo/complete.oga",
            Sound::Error => "/usr/share/sounds/freedesktop/stereo/dialog-error.oga",
        }
    }
}
/// How wide a photo may be shown in the grid, in pixels of the application.
/// The widest stands for one photo on each row, however wide the window is.
pub const THUMB_WIDTHS: std::ops::RangeInclusive<i32> = 120..=1284;
const USUAL_THUMB_WIDTH: i32 = 240;
/// How narrow the left panel may be made, and how wide it is at first.
pub const NARROWEST_SIDEBAR: i32 = 160;
const USUAL_SIDEBAR_WIDTH: i32 = 240;
/// The same for the panel about the selected photos.
pub const NARROWEST_INFO: i32 = 220;
const USUAL_INFO_WIDTH: i32 = 300;
/// How far apart in time, at most, two photos may be for one to take the
/// position of the other, until the user chooses.
const USUAL_BORROW_MINUTES: u32 = 60;
pub const MAX_BORROW_MINUTES: u32 = 24 * 60;

/// The first of each list is the default: follow the system.
pub const THEMES: [&str; 3] = ["auto", "dark", "light"];
pub const LANGUAGES: [&str; 7] = ["auto", "en", "fr", "de", "es", "it", "nl"];
/// The languages captions and posts may be in; "auto" is that of the captions,
/// for a post. The usual models were tried in 36 languages: in the others
/// they make words up, mix languages or break the grammar.
pub const TEXT_LANGUAGES: [&str; 16] = [
    "auto", "en", "fr", "de", "es", "it", "nl", "ca", "zh", "id", "ja", "pt", "ru", "sv", "th",
    "vi",
];
/// The English names of [`TEXT_LANGUAGES`], which models are told; "auto" has
/// none.
pub const IN_ENGLISH: [&str; TEXT_LANGUAGES.len()] = [
    "",
    "English",
    "French",
    "German",
    "Spanish",
    "Italian",
    "Dutch",
    "Catalan",
    "Chinese",
    "Indonesian",
    "Japanese",
    "Portuguese",
    "Russian",
    "Swedish",
    "Thai",
    "Vietnamese",
];

/// The languages of a post, chosen in the settings, and of the captions, by
/// its English name: the code of the language the post is in, and the
/// English name to translate the captions to when they are in another.
fn language_of_post(chosen: &str, captions: &str) -> (&'static str, Option<&'static str>) {
    let is_theirs = |name: &str| name.eq_ignore_ascii_case(captions.trim());
    let place = match TEXT_LANGUAGES.iter().position(|code| *code == chosen) {
        Some(at) if at > 0 => at,
        // As the captions; the keywords have no other language than these.
        _ => IN_ENGLISH
            .iter()
            .position(|name| !name.is_empty() && is_theirs(name))
            .unwrap_or(1),
    };
    let translated = chosen == TEXT_LANGUAGES[place] && !is_theirs(IN_ENGLISH[place]);
    (
        TEXT_LANGUAGES[place],
        translated.then_some(IN_ENGLISH[place]),
    )
}

/// The English name of the language of a code, which a model is told.
pub fn in_english(code: &str) -> &'static str {
    let place = TEXT_LANGUAGES.iter().position(|known| *known == code);
    IN_ENGLISH[place.filter(|place| *place > 0).unwrap_or(1)]
}

/// The language captions are in, by its English name. It could be typed once:
/// one that is not in the list is no longer asked for.
fn caption_language(saved: Option<&str>) -> &'static str {
    IN_ENGLISH[1..]
        .iter()
        .find(|name| saved.is_some_and(|saved| name.eq_ignore_ascii_case(saved.trim())))
        .unwrap_or(&IN_ENGLISH[1])
}

/// What is done with what the XMP file of other software, such as
/// darktable's, says of a photo: fill what the photo does not have, let
/// the latest file win, or only show it.
pub const OTHER_XMP_RULES: [&str; 3] = ["fill", "latest", "show"];
const BUTTON_FACE: &str = "buttons";
const OTHER_XMP: &str = "other-xmp";
const COPY_LONGEST: &str = "copy-longest";
const COPY_QUALITY: &str = "copy-quality";
const COPY_METADATA: &str = "copy-metadata";
/// The most pixels of the longer side of a copied image, at first.
const USUAL_COPY_SIZE: u32 = 2048;
const USUAL_COPY_QUALITY: u8 = 85;

/// What can be done with a photo in another program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenWith {
    /// Show it in rangée itself.
    Here,
    /// Develop its raw file.
    Raw,
    /// Edit it.
    Edit,
    /// Look at it.
    View,
}

impl OpenWith {
    /// The first is what a double click does until the user chooses.
    pub const ALL: [OpenWith; 4] = [
        OpenWith::Here,
        OpenWith::Raw,
        OpenWith::Edit,
        OpenWith::View,
    ];
    /// The actions done by another program, which the user chooses.
    pub const EXTERNAL: [OpenWith; 3] = [OpenWith::Raw, OpenWith::Edit, OpenWith::View];

    /// How it is written in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            OpenWith::Here => "here",
            OpenWith::Raw => "raw",
            OpenWith::Edit => "edit",
            OpenWith::View => "view",
        }
    }

    /// Part of the name of the program used until the user chooses one;
    /// none for what rangée does itself.
    pub fn usual_program(self) -> Option<&'static str> {
        match self {
            OpenWith::Here => None,
            OpenWith::Raw => Some("darktable"),
            OpenWith::Edit => Some("gimp"),
            OpenWith::View => Some("loupe"),
        }
    }
}

/// What is listed of the photos and the videos of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kinds {
    Both,
    Photos,
    Videos,
}

impl Kinds {
    pub const ALL: [Kinds; 3] = [Kinds::Both, Kinds::Photos, Kinds::Videos];

    fn as_str(self) -> &'static str {
        match self {
            Kinds::Both => "both",
            Kinds::Photos => "photos",
            Kinds::Videos => "videos",
        }
    }

    /// Whether a photo, or else a video, is listed.
    pub fn show(self, video: bool) -> bool {
        match self {
            Kinds::Both => true,
            Kinds::Photos => !video,
            Kinds::Videos => video,
        }
    }
}

/// How what was measured of a photo is drawn over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShownQuality {
    #[default]
    Nothing,
    Web,
    Bars,
}

impl ShownQuality {
    const ALL: [ShownQuality; 3] = [ShownQuality::Nothing, ShownQuality::Web, ShownQuality::Bars];

    /// What it changes to when its box, or its key, is pressed.
    pub fn next(self) -> ShownQuality {
        match self {
            ShownQuality::Nothing => ShownQuality::Web,
            ShownQuality::Web => ShownQuality::Bars,
            ShownQuality::Bars => ShownQuality::Nothing,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ShownQuality::Nothing => "nothing",
            ShownQuality::Web => "web",
            ShownQuality::Bars => "bars",
        }
    }
}

/// Which models rangée may ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ai {
    Off,
    /// Those it holds itself, which find faces.
    BuiltIn,
    /// Those of Ollama too, for all but writing texts: they find keywords and
    /// read what is typed in the address bar.
    NoTexts,
    /// Those of Ollama too, which write.
    #[default]
    All,
}

impl Ai {
    pub const ALL: [Ai; 4] = [Ai::Off, Ai::BuiltIn, Ai::NoTexts, Ai::All];

    fn as_str(self) -> &'static str {
        match self {
            Ai::Off => "off",
            Ai::BuiltIn => "built-in",
            Ai::NoTexts => "no-texts",
            Ai::All => "all",
        }
    }

    /// Whether a job can be done: measuring asks no model.
    pub fn does(self, job: Job) -> bool {
        match job {
            Job::Measure => true,
            Job::People | Job::Text => self != Ai::Off,
            Job::Describe => self.asks_llm(),
            Job::Commons => self.writes(),
        }
    }

    /// Whether the models of Ollama may be asked anything.
    pub fn asks_llm(self) -> bool {
        matches!(self, Ai::NoTexts | Ai::All)
    }

    /// Whether they may write captions, titles, posts and other texts.
    pub fn writes(self) -> bool {
        self == Ai::All
    }
}

/// The models asked until the user chooses others. The same one for both:
/// two do not fit together on a graphics card with 8 GB (see
/// `docs/models.md`).
pub const USUAL_DESCRIBE_MODEL: &str = "qwen3.5:4b";
pub const USUAL_POST_MODEL: &str = "qwen3.5:4b";
/// Tried on posts: under it texts come back nearly the same, well over it
/// they have mistakes.
pub const USUAL_REWRITE_TEMPERATURE: f64 = 1.0;
/// The highest Ollama models are of any use at.
pub const HIGHEST_TEMPERATURE: f64 = 2.0;

pub struct Settings {
    file: glib::KeyFile,
    path: PathBuf,
}

/// The languages a model may write the texts for Commons in: those of
/// rangée.
pub const ON_COMMONS: [&str; 6] = ["en", "fr", "de", "es", "it", "nl"];

fn at_import_key(job: Job) -> &'static str {
    match job {
        Job::Measure => MEASURE_AT_IMPORT,
        Job::People => PEOPLE_AT_IMPORT,
        Job::Text => TEXT_AT_IMPORT,
        Job::Describe => DESCRIBE_BY_ITSELF,
        Job::Commons => COMMONS_AT_IMPORT,
    }
}

fn memory_key(kind: memories::Kind) -> String {
    format!("memory-{}", kind.name())
}

fn tells_key(kind: Kind) -> String {
    format!("tell-{}", kind.name())
}

/// What an AI assistant of the user may do with their photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assistant {
    /// Look at all. The rest only counts with it.
    Look,
    SeePeople,
    SeePlaces,
    SeeText,
    SeePictures,
    /// Propose changes, which the user then agrees to or not.
    Propose,
}

impl Assistant {
    fn key(self) -> &'static str {
        match self {
            Assistant::Look => "assistant-looks",
            Assistant::SeePeople => "assistant-sees-people",
            Assistant::SeePlaces => "assistant-sees-places",
            Assistant::SeeText => "assistant-sees-text",
            Assistant::SeePictures => "assistant-sees-pictures",
            Assistant::Propose => "assistant-proposes",
        }
    }
}

/// What is said of the scripts of the user, each a list of their files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scripts {
    /// In use: in the menu of the photos.
    On,
    /// Run once photos are imported.
    AfterImport,
    /// Those that may run other programs.
    Programs,
}

impl Scripts {
    fn key(self) -> &'static str {
        match self {
            Scripts::On => "scripts-on",
            Scripts::AfterImport => "scripts-after-import",
            Scripts::Programs => "scripts-programs",
        }
    }
}

/// Where the largest size on a service is kept.
fn largest_key(service: &str) -> String {
    format!("largest-{service}")
}

/// Where the quality of the copies for a service is kept.
fn quality_key(service: &str) -> String {
    format!("quality-{service}")
}

/// Where the marks proposed on a service are kept.
fn marks_key(service: &str) -> String {
    format!("marks-{service}")
}

/// Where the licence proposed on a service is kept.
fn licence_key(service: &str) -> String {
    format!("licence-{service}")
}

impl Settings {
    pub fn load() -> Result<Settings, glib::Error> {
        let path = glib::user_config_dir().join("rangee").join("settings.ini");
        let file = glib::KeyFile::new();
        if path.exists() {
            file.load_from_file(&path, glib::KeyFileFlags::NONE)?;
        }
        let settings = Settings { file, path };
        settings.list_single_storage()?;
        Ok(settings)
    }

    fn save(&self) -> Result<(), glib::Error> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| {
                glib::Error::new(
                    glib::FileError::Failed,
                    &format!("{}: {error}", dir.display()),
                )
            })?;
        }
        self.file.save_to_file(&self.path)
    }

    /// Whether a new import starts with "delete from the card" ticked.
    pub fn delete_from_card_default(&self) -> bool {
        // Absent until the user chooses: off.
        self.file
            .boolean(GROUP, DELETE_FROM_CARD_DEFAULT)
            .unwrap_or(false)
    }

    pub fn set_delete_from_card_default(&self, value: bool) -> Result<(), glib::Error> {
        self.file
            .set_boolean(GROUP, DELETE_FROM_CARD_DEFAULT, value);
        self.save()
    }

    /// The folders opened as drives, the latest first. Only their paths are
    /// kept here.
    pub fn recent_drives(&self) -> Vec<PathBuf> {
        self.paths(RECENT_DRIVES)
    }

    /// The working drives removed from the list: a plugged drive that holds
    /// photos filed by rangée is listed by itself, unless it is here.
    pub fn hidden_drives(&self) -> Vec<PathBuf> {
        self.paths(HIDDEN_DRIVES)
    }

    fn paths(&self, key: &str) -> Vec<PathBuf> {
        // Absent until a drive is opened or removed: none.
        match self.file.string(GROUP, key) {
            Ok(text) => text.lines().map(PathBuf::from).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn set_paths(&self, key: &str, paths: &[PathBuf]) {
        // One path per line; the key file escapes the line breaks.
        let text: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        self.file.set_string(GROUP, key, &text.join("\n"));
    }

    /// Opening a drive lists it first, and lists it again if it was removed.
    pub fn remember_drive(&self, drive: &Path) -> Result<(), glib::Error> {
        self.set_paths(ACTIVE_DRIVE, &[drive.to_path_buf()]);
        self.set_paths(
            RECENT_DRIVES,
            &with_most_recent(self.recent_drives(), drive),
        );
        self.set_paths(HIDDEN_DRIVES, &without(self.hidden_drives(), drive));
        self.save()
    }

    /// The names of the albums photos were moved to, the latest first,
    /// whatever drive they are on.
    pub fn recent_albums(&self) -> Vec<String> {
        // Absent until photos are moved: none.
        match self.file.string(GROUP, RECENT_ALBUMS) {
            Ok(text) => text.lines().map(str::to_string).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn remember_album(&self, name: &str) -> Result<(), glib::Error> {
        let mut albums = self.recent_albums();
        albums.retain(|known| known != name);
        albums.insert(0, name.to_string());
        albums.truncate(MAX_RECENT_ALBUMS);
        self.file
            .set_string(GROUP, RECENT_ALBUMS, &albums.join("\n"));
        self.save()
    }

    /// A copy just made is listed after the drives already there; the active
    /// drive stays the active one.
    pub fn remember_copy(&self, copy: &Path) -> Result<(), glib::Error> {
        let mut recents = without(self.recent_drives(), copy);
        recents.push(copy.to_path_buf());
        self.set_paths(RECENT_DRIVES, &recents);
        self.set_paths(HIDDEN_DRIVES, &without(self.hidden_drives(), copy));
        self.save()
    }

    /// What tells this computer, for this user of it, from the others on
    /// the drives it works on: drawn at random the first time, then kept.
    pub fn computer(&self) -> Result<String, glib::Error> {
        if let Ok(known) = self.file.string(GROUP, COMPUTER)
            && !known.is_empty()
        {
            return Ok(known.to_string());
        }
        let drawn = glib::uuid_string_random().to_string();
        self.file.set_string(GROUP, COMPUTER, &drawn);
        self.save()?;
        Ok(drawn)
    }

    /// The working drive that was active when rangée was last used, if one
    /// was: the one to use again at the next launch.
    pub fn active_drive(&self) -> Option<PathBuf> {
        self.paths(ACTIVE_DRIVE).into_iter().next()
    }

    /// Remembers that no working drive is active.
    pub fn no_active_drive(&self) -> Result<(), glib::Error> {
        self.set_paths(ACTIVE_DRIVE, &[]);
        self.save()
    }

    /// The album last looked at, as `Place::album_key` writes it.
    pub fn last_album(&self) -> String {
        text_or(self.file.string(GROUP, LAST_ALBUM).ok().as_deref(), "")
    }

    pub fn set_last_album(&self, album: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, LAST_ALBUM, album);
        self.save()
    }

    /// The drives kept somewhere else than the others, as the user said.
    pub fn drives_elsewhere(&self) -> Vec<PathBuf> {
        self.paths(DRIVES_ELSEWHERE)
    }

    /// Says that a drive is kept somewhere else, or no longer is.
    pub fn set_drive_elsewhere(&self, drive: &Path, elsewhere: bool) -> Result<(), glib::Error> {
        let mut drives = without(self.drives_elsewhere(), drive);
        if elsewhere {
            drives.push(drive.to_path_buf());
        }
        self.set_paths(DRIVES_ELSEWHERE, &drives);
        self.save()
    }

    /// The copies that are not synced with the others, nor shown with the
    /// albums.
    pub fn copies_aside(&self) -> Vec<PathBuf> {
        self.paths(COPIES_ASIDE)
    }

    pub fn set_copy_aside(&self, copy: &Path, aside: bool) -> Result<(), glib::Error> {
        let mut copies = without(self.copies_aside(), copy);
        if aside {
            copies.push(copy.to_path_buf());
        }
        self.set_paths(COPIES_ASIDE, &copies);
        self.save()
    }

    /// Removes a drive from the list. Nothing on the drive changes.
    pub fn forget_drive(&self, drive: &Path) -> Result<(), glib::Error> {
        if self.active_drive().as_deref() == Some(drive) {
            self.set_paths(ACTIVE_DRIVE, &[]);
        }
        self.set_paths(RECENT_DRIVES, &without(self.recent_drives(), drive));
        let mut hidden = without(self.hidden_drives(), drive);
        hidden.push(drive.to_path_buf());
        self.set_paths(HIDDEN_DRIVES, &hidden);
        self.set_paths(COPIES_ASIDE, &without(self.copies_aside(), drive));
        self.set_drive_elsewhere(drive, false)
    }

    /// One of [`THEMES`].
    pub fn theme(&self) -> &'static str {
        known(self.file.string(GROUP, THEME).ok().as_deref(), &THEMES)
    }

    pub fn set_theme(&self, theme: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, THEME, theme);
        self.save()
    }

    /// One of [`FACES`].
    pub fn button_face(&self) -> &'static str {
        known(self.file.string(GROUP, BUTTON_FACE).ok().as_deref(), &FACES)
    }

    pub fn set_button_face(&self, face: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, BUTTON_FACE, face);
        self.save()
    }

    /// One of [`OTHER_XMP_RULES`].
    pub fn other_xmp(&self) -> &'static str {
        known(
            self.file.string(GROUP, OTHER_XMP).ok().as_deref(),
            &OTHER_XMP_RULES,
        )
    }

    pub fn set_other_xmp(&self, rule: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, OTHER_XMP, rule);
        self.save()
    }

    /// The rule chosen, as the library takes it.
    pub fn other_sidecar_rule(&self) -> rangee_core::albums::OtherSidecarRule {
        use rangee_core::albums::OtherSidecarRule;
        match self.other_xmp() {
            "latest" => OtherSidecarRule::LatestWins,
            "show" => OtherSidecarRule::ShowOnly,
            _ => OtherSidecarRule::FillEmpty,
        }
    }

    /// One of [`LANGUAGES`].
    pub fn language(&self) -> &'static str {
        known(
            self.file.string(GROUP, LANGUAGE).ok().as_deref(),
            &LANGUAGES,
        )
    }

    pub fn set_language(&self, language: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, LANGUAGE, language);
        self.save()
    }

    /// The language of the documentation, one of [`LANGUAGES`]: that of the
    /// interface when it is "auto".
    pub fn manual_language(&self) -> &'static str {
        known(
            self.file.string(GROUP, MANUAL_LANGUAGE).ok().as_deref(),
            &LANGUAGES,
        )
    }

    pub fn set_manual_language(&self, language: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, MANUAL_LANGUAGE, language);
        self.save()
    }

    /// The desktop id of the program chosen for an action, if one was.
    pub fn program(&self, action: OpenWith) -> Option<String> {
        self.file
            .string(GROUP, &program_key(action))
            .ok()
            .map(|id| id.to_string())
    }

    pub fn set_program(&self, action: OpenWith, id: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, &program_key(action), id);
        self.save()
    }

    /// What a double click on a photo does.
    pub fn default_action(&self) -> OpenWith {
        action_named(self.file.string(GROUP, DEFAULT_ACTION).ok().as_deref())
    }

    pub fn set_default_action(&self, action: OpenWith) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, DEFAULT_ACTION, action.key());
        self.save()
    }

    /// Whether the Import page lists by place then date, rather than by date
    /// then place.
    pub fn import_by_place(&self) -> bool {
        // Absent until the user chooses: by date.
        self.file.boolean(GROUP, IMPORT_BY_PLACE).unwrap_or(false)
    }

    pub fn set_import_by_place(&self, by_place: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, IMPORT_BY_PLACE, by_place);
        self.save()
    }

    /// Which kinds of files an import takes: all until the user chooses.
    pub fn import_takes(&self) -> Takes {
        let taken = |key| self.file.boolean(GROUP, key).unwrap_or(true);
        Takes {
            pictures: taken(IMPORT_PICTURES),
            raws: taken(IMPORT_RAWS),
            films: taken(IMPORT_FILMS),
        }
    }

    pub fn set_import_takes(&self, takes: Takes) -> Result<(), glib::Error> {
        for (key, taken) in [
            (IMPORT_PICTURES, takes.pictures),
            (IMPORT_RAWS, takes.raws),
            (IMPORT_FILMS, takes.films),
        ] {
            self.file.set_boolean(GROUP, key, taken);
        }
        self.save()
    }

    /// The address of the service asked for place names. Empty: none is
    /// asked. Absent until the user changes it: the public OpenStreetMap one.
    pub fn place_service(&self) -> String {
        self.file
            .string(GROUP, PLACE_SERVICE)
            .map_or_else(|_| DEFAULT_SERVICE.to_string(), |text| text.to_string())
    }

    pub fn set_place_service(&self, service: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, PLACE_SERVICE, service);
        self.save()
    }

    /// Whether, when importing, a photo that does not say where it was taken
    /// takes the position of the photo nearest in time.
    pub fn borrow_positions(&self) -> bool {
        // Absent until the user chooses: on.
        self.file.boolean(GROUP, BORROW_POSITIONS).unwrap_or(true)
    }

    pub fn set_borrow_positions(&self, borrow: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, BORROW_POSITIONS, borrow);
        self.save()
    }

    /// Whether the panel that tells about the selected photo is shown.
    pub fn info_shown(&self) -> bool {
        // Absent until the user opens it: closed.
        self.file.boolean(GROUP, INFO_SHOWN).unwrap_or(false)
    }

    pub fn set_info_shown(&self, shown: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, INFO_SHOWN, shown);
        self.save()
    }

    /// The sections of the panel about photos that are folded, by their
    /// keys.
    pub fn folded_info_sections(&self) -> Vec<String> {
        // Absent until a section is folded or opened: all are open but the
        // long list of the fields that have no line of their own.
        match self.file.string(GROUP, INFO_FOLDED) {
            Ok(text) => text.lines().map(str::to_string).collect(),
            Err(_) => vec!["exif".to_string()],
        }
    }

    pub fn set_info_section_folded(&self, key: &str, folded: bool) -> Result<(), glib::Error> {
        let mut sections = self.folded_info_sections();
        sections.retain(|known| known != key);
        if folded {
            sections.push(key.to_string());
        }
        self.file
            .set_string(GROUP, INFO_FOLDED, &sections.join("\n"));
        self.save()
    }

    /// Whether the photos that look alike are shown side by side, framed.
    pub fn group_alike(&self) -> bool {
        // Absent until the user chooses: they are.
        self.file.boolean(GROUP, GROUP_ALIKE).unwrap_or(true)
    }

    pub fn set_group_alike(&self, group: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, GROUP_ALIKE, group);
        self.save()
    }

    /// The files of the scripts this is said of.
    pub fn scripts(&self, that: Scripts) -> Vec<String> {
        // Absent until the user chooses: none, not even the examples.
        let written = self.file.string(GROUP, that.key()).ok();
        let written = written.as_deref().unwrap_or_default();
        written.lines().map(str::to_string).collect()
    }

    pub fn switch_script(&self, that: Scripts, file: &str, on: bool) -> Result<(), glib::Error> {
        let mut files = self.scripts(that);
        files.retain(|known| known != file);
        if on {
            files.push(file.to_string());
        }
        self.file.set_string(GROUP, that.key(), &files.join("\n"));
        self.save()
    }

    /// The keys that run a script, each with its file.
    pub fn script_keys(&self) -> Vec<(String, String)> {
        let written = self.file.string(GROUP, SCRIPT_KEYS).ok();
        let written = written.as_deref().unwrap_or_default();
        let split = |line: &str| {
            let (key, file) = line.split_once(' ')?;
            Some((key.to_string(), file.to_string()))
        };
        written.lines().filter_map(split).collect()
    }

    /// Gives a script this key, which another one then loses, or none.
    pub fn set_script_key(&self, file: &str, key: Option<&str>) -> Result<(), glib::Error> {
        let mut keys = self.script_keys();
        keys.retain(|(known, of)| of != file && Some(known.as_str()) != key);
        keys.extend(key.map(|key| (key.to_string(), file.to_string())));
        let lines: Vec<String> = keys
            .iter()
            .map(|(key, file)| format!("{key} {file}"))
            .collect();
        self.file.set_string(GROUP, SCRIPT_KEYS, &lines.join("\n"));
        self.save()
    }

    /// The order of the albums in the left panel.
    pub fn album_order(&self) -> AlbumOrder {
        // Absent until the user chooses: by date, the latest first.
        let written = self.file.string(GROUP, ALBUM_ORDER).ok();
        written
            .as_deref()
            .and_then(AlbumOrder::from_text)
            .unwrap_or_default()
    }

    pub fn set_album_order(&self, order: AlbumOrder) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, ALBUM_ORDER, &order.to_text());
        self.save()
    }

    /// Whether the dates of the left panel are the latest first.
    pub fn dates_latest_first(&self) -> bool {
        // Absent until the user chooses: the oldest are.
        self.file
            .boolean(GROUP, DATES_LATEST_FIRST)
            .unwrap_or(false)
    }

    pub fn set_dates_latest_first(&self, latest: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, DATES_LATEST_FIRST, latest);
        self.save()
    }

    /// Whether the albums that are only on other drives are listed.
    pub fn shows_albums_away(&self) -> bool {
        // Absent until the user chooses: they are.
        self.file.boolean(GROUP, ALBUMS_AWAY).unwrap_or(true)
    }

    pub fn set_shows_albums_away(&self, shown: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, ALBUMS_AWAY, shown);
        self.save()
    }

    /// Whether photos, videos or both are listed.
    pub fn shown_kinds(&self) -> Kinds {
        // Absent until the user chooses: both are shown.
        let written = self.file.string(GROUP, SHOWN_KINDS).ok();
        Kinds::ALL
            .into_iter()
            .find(|kinds| Some(kinds.as_str()) == written.as_deref())
            .unwrap_or(Kinds::Both)
    }

    pub fn set_shown_kinds(&self, kinds: Kinds) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, SHOWN_KINDS, kinds.as_str());
        self.save()
    }

    /// How what was measured of a photo is drawn over it.
    pub fn shown_quality(&self) -> ShownQuality {
        // Absent until the user chooses: photos are shown bare.
        let written = self.file.string(GROUP, SHOWN_QUALITY).ok();
        ShownQuality::ALL
            .into_iter()
            .find(|shown| Some(shown.as_str()) == written.as_deref())
            .unwrap_or_default()
    }

    pub fn set_shown_quality(&self, shown: ShownQuality) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, SHOWN_QUALITY, shown.as_str());
        self.save()
    }

    /// How much two photos that look alike may differ, in percent.
    pub fn alike_difference(&self) -> u32 {
        // Absent, or written by hand as something else: the usual one.
        self.file
            .integer(GROUP, ALIKE_DIFFERENCE)
            .ok()
            .and_then(|difference| u32::try_from(difference).ok())
            .filter(|difference| *difference <= LOOSEST_DIFFERENCE)
            .unwrap_or(USUAL_DIFFERENCE)
    }

    pub fn set_alike_difference(&self, difference: u32) -> Result<(), glib::Error> {
        self.file
            .set_integer(GROUP, ALIKE_DIFFERENCE, difference as i32);
        self.save()
    }

    /// Where Ollama, which runs the models that describe photos, answers.
    pub fn describe_address(&self) -> String {
        text_or(
            self.file.string(GROUP, DESCRIBE_ADDRESS).ok().as_deref(),
            rangee_core::describe::USUAL_ADDRESS,
        )
    }

    pub fn set_describe_address(&self, address: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, DESCRIBE_ADDRESS, address);
        self.save()
    }

    pub fn ai(&self) -> Ai {
        // Absent until the user chooses: all of it, asked for by the user
        // each time.
        let written = self.file.string(GROUP, AI).ok();
        Ai::ALL
            .into_iter()
            .find(|ai| Some(ai.as_str()) == written.as_deref())
            .unwrap_or_default()
    }

    pub fn set_ai(&self, ai: Ai) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, AI, ai.as_str());
        self.save()
    }

    /// How freely a model writes a text again: the higher, the more the
    /// texts differ.
    pub fn rewrite_temperature(&self) -> f64 {
        self.file
            .double(GROUP, REWRITE_TEMPERATURE)
            .ok()
            .filter(|temperature| (0.0..=HIGHEST_TEMPERATURE).contains(temperature))
            .unwrap_or(USUAL_REWRITE_TEMPERATURE)
    }

    pub fn set_rewrite_temperature(&self, temperature: f64) -> Result<(), glib::Error> {
        self.file
            .set_double(GROUP, REWRITE_TEMPERATURE, temperature);
        self.save()
    }

    /// The model asked to describe photos.
    pub fn describe_model(&self) -> String {
        text_or(
            self.file.string(GROUP, DESCRIBE_MODEL).ok().as_deref(),
            USUAL_DESCRIBE_MODEL,
        )
    }

    pub fn set_describe_model(&self, model: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, DESCRIBE_MODEL, model);
        self.save()
    }

    /// The language captions are asked in, one of [`IN_ENGLISH`].
    pub fn describe_language(&self) -> &'static str {
        caption_language(self.file.string(GROUP, DESCRIBE_LANGUAGE).ok().as_deref())
    }

    pub fn set_describe_language(&self, language: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, DESCRIBE_LANGUAGE, language);
        self.save()
    }

    /// Whether the box of a job is ticked on the Import page when it
    /// opens: the photos imported are then worked on.
    pub fn at_import(&self, job: Job) -> bool {
        // Absent until the user chooses: what is quick is done, what a model
        // writes and reading text, which takes seconds for each photo, only
        // when they ask.
        self.file
            .boolean(GROUP, at_import_key(job))
            .unwrap_or(matches!(job, Job::Measure | Job::People))
    }

    pub fn set_at_import(&self, job: Job, ticked: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, at_import_key(job), ticked);
        self.save()
    }

    /// The name of the account on Commons that is connected, empty when there
    /// is none.
    pub fn commons_account(&self) -> String {
        text_or(self.file.string(GROUP, COMMONS_ACCOUNT).ok().as_deref(), "")
    }

    pub fn set_commons_account(&self, name: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, COMMONS_ACCOUNT, name);
        self.save()
    }

    /// Whether photos go to Commons: until the user says so, they go to the
    /// site made to try on.
    pub fn commons_live(&self) -> bool {
        self.file.boolean(GROUP, COMMONS_LIVE).unwrap_or(false)
    }

    pub fn set_commons_live(&self, live: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, COMMONS_LIVE, live);
        self.save()
    }

    /// Whether the user takes photos for WikiPortraits; not until they say so.
    pub fn for_wikiportraits(&self) -> bool {
        self.file.boolean(GROUP, WIKIPORTRAITS).unwrap_or(false)
    }

    pub fn set_for_wikiportraits(&self, on: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, WIKIPORTRAITS, on);
        self.save()
    }

    /// Whether a hidden code is proposed for photos on Commons; not at first.
    pub fn hidden_on_commons(&self) -> bool {
        self.file.boolean(GROUP, HIDDEN_ON_COMMONS).unwrap_or(false)
    }

    pub fn set_hidden_on_commons(&self, on: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, HIDDEN_ON_COMMONS, on);
        self.save()
    }

    /// The licence proposed for photos on Commons.
    pub fn commons_licence(&self) -> Licence {
        self.file
            .string(GROUP, COMMONS_LICENCE)
            .ok()
            .and_then(|code| Licence::parse(&code))
            .unwrap_or_default()
    }

    pub fn set_commons_licence(&self, licence: Licence) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, COMMONS_LICENCE, licence.code());
        self.save()
    }

    /// The languages a model writes the texts for Commons in, by their codes:
    /// at first English, that all of Commons reads, and that of the captions.
    pub fn commons_languages(&self) -> Vec<&'static str> {
        let captions = IN_ENGLISH
            .iter()
            .position(|name| *name == self.describe_language());
        let usual = ["en", captions.map_or("en", |at| TEXT_LANGUAGES[at])];
        let kept = self.file.string(GROUP, COMMONS_LANGUAGES).ok();
        ON_COMMONS
            .into_iter()
            .filter(|code| match &kept {
                Some(kept) => kept.split(' ').any(|one| one == *code),
                None => usual.contains(code),
            })
            .collect()
    }

    pub fn set_commons_languages(&self, languages: &[&str]) -> Result<(), glib::Error> {
        self.file
            .set_string(GROUP, COMMONS_LANGUAGES, &languages.join(" "));
        self.save()
    }

    /// The author named on Commons, as last typed there; at first the one
    /// the other shared photos name.
    pub fn commons_author(&self) -> String {
        let typed = self.file.string(GROUP, COMMONS_AUTHOR).ok();
        text_or(typed.as_deref(), &self.author())
    }

    pub fn set_commons_author(&self, author: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, COMMONS_AUTHOR, author);
        self.save()
    }

    /// The name the shared photos give as their author; empty at first.
    pub fn author(&self) -> String {
        text_or(self.file.string(GROUP, AUTHOR).ok().as_deref(), "")
    }

    pub fn set_author(&self, author: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, AUTHOR, author);
        self.save()
    }

    /// The licence proposed for the photos shared on this service; none at
    /// first.
    pub fn licence_on(&self, service: &str) -> Option<rights::Licence> {
        let code = self.file.string(GROUP, &licence_key(service)).ok()?;
        rights::Licence::parse(&code)
    }

    pub fn set_licence_on(
        &self,
        service: &str,
        licence: Option<rights::Licence>,
    ) -> Result<(), glib::Error> {
        let code = licence.map_or("none", rights::Licence::code);
        self.file.set_string(GROUP, &licence_key(service), code);
        self.save()
    }

    /// The most pixels of the longer side of the photos shared on this
    /// service; all they have at first, but
    /// on a page that is shared by a link.
    pub fn largest_on(&self, service: &str) -> Option<u32> {
        match self.file.integer(GROUP, &largest_key(service)) {
            Ok(kept) => u32::try_from(kept).ok().filter(|side| *side > 0),
            // A page is looked at on a screen, and what it holds is paid for.
            Err(_) => (service == rangee_core::link::NAME).then_some(LARGEST_ON_A_PAGE),
        }
    }

    pub fn set_largest_on(&self, service: &str, largest: Option<u32>) -> Result<(), glib::Error> {
        let kept = largest.map_or(0, |side| side as i32);
        self.file.set_integer(GROUP, &largest_key(service), kept);
        self.save()
    }

    /// The quality of the JPEG copies shared on this service, in percent.
    pub fn quality_on(&self, service: &str) -> u8 {
        let usual = match service {
            rangee_core::link::NAME => rangee_core::link::QUALITY,
            rangee_core::pixelfed::NAME => rangee_core::pixelfed::QUALITY,
            _ => rangee_core::immich::COPY_QUALITY,
        };
        self.quality_kept(&quality_key(service), usual)
    }

    pub fn set_quality_on(&self, service: &str, quality: u8) -> Result<(), glib::Error> {
        let kept = i32::from(quality);
        self.file.set_integer(GROUP, &quality_key(service), kept);
        self.save()
    }

    fn quality_kept(&self, key: &str, usual: u8) -> u8 {
        self.file
            .integer(GROUP, key)
            .ok()
            .and_then(|quality| u8::try_from(quality).ok())
            .filter(|quality| (1..=100).contains(quality))
            .unwrap_or(usual)
    }

    /// The marks proposed for the photos shared on this service; none at
    /// first.
    pub fn marks_on(&self, service: &str) -> Asked {
        let kept = self.file.string(GROUP, &marks_key(service)).ok();
        Asked::parse(kept.as_deref().unwrap_or_default())
    }

    pub fn set_marks_on(&self, service: &str, marks: Asked) -> Result<(), glib::Error> {
        self.file
            .set_string(GROUP, &marks_key(service), &marks.to_text());
        self.save()
    }

    /// The Pixelfed account that is connected: the address of its server
    /// and its name, both empty when there is none.
    pub fn pixelfed_account(&self) -> (String, String) {
        let kept = |key| text_or(self.file.string(GROUP, key).ok().as_deref(), "");
        (kept(PIXELFED_ADDRESS), kept(PIXELFED_ACCOUNT))
    }

    pub fn set_pixelfed_account(&self, address: &str, name: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, PIXELFED_ADDRESS, address);
        self.file.set_string(GROUP, PIXELFED_ACCOUNT, name);
        self.save()
    }

    /// Who sees a post, by its place in the list, and whether its copies
    /// tell the camera, as last chosen. At first the fewest people, the last
    /// of the list, and yes.
    pub fn post_choices(&self) -> (usize, bool) {
        let seen_by = self.file.integer(GROUP, POST_SEEN_BY).unwrap_or(2);
        (
            usize::try_from(seen_by).unwrap_or(2),
            self.file.boolean(GROUP, POST_CAMERA).unwrap_or(true),
        )
    }

    pub fn set_post_choices(&self, seen_by: usize, camera: bool) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, POST_SEEN_BY, seen_by as i32);
        self.file.set_boolean(GROUP, POST_CAMERA, camera);
        self.save()
    }

    /// The language of posts, one of [`TEXT_LANGUAGES`]: that of the captions
    /// when it is "auto".
    pub fn post_language(&self) -> &'static str {
        known(
            self.file.string(GROUP, POST_LANGUAGE).ok().as_deref(),
            &TEXT_LANGUAGES,
        )
    }

    pub fn set_post_language(&self, language: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, POST_LANGUAGE, language);
        self.save()
    }

    /// The model that writes: posts, translations, and where keywords go.
    pub fn post_model(&self) -> String {
        text_or(
            self.file.string(GROUP, POST_MODEL).ok().as_deref(),
            USUAL_POST_MODEL,
        )
    }

    pub fn set_post_model(&self, model: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, POST_MODEL, model);
        self.save()
    }

    /// The model that helps with scripts: the one that writes posts until
    /// another is chosen.
    pub fn script_model(&self) -> String {
        text_or(
            self.file.string(GROUP, SCRIPT_MODEL).ok().as_deref(),
            &self.post_model(),
        )
    }

    pub fn set_script_model(&self, model: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, SCRIPT_MODEL, model);
        self.save()
    }

    /// The code of the language a post is in, and the English name of the
    /// one to translate the captions to, if they are in another.
    pub fn language_of_post(&self) -> (&'static str, Option<&'static str>) {
        self.language_of_post_in(self.post_language())
    }

    /// The same for a post in another of [`TEXT_LANGUAGES`] than usual.
    pub fn language_of_post_in(&self, chosen: &str) -> (&'static str, Option<&'static str>) {
        language_of_post(chosen, self.describe_language())
    }

    /// Where the Immich server photos are published to answers; empty
    /// until the user says.
    pub fn immich_address(&self) -> String {
        text_or(self.file.string(GROUP, IMMICH_ADDRESS).ok().as_deref(), "")
    }

    pub fn set_immich_address(&self, address: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, IMMICH_ADDRESS, address);
        self.save()
    }

    /// Whether the keyring held a key of Immich when it was last asked:
    /// the settings show it without unlocking the keyring.
    pub fn immich_key_saved(&self) -> bool {
        self.file.boolean(GROUP, IMMICH_KEY_SAVED).unwrap_or(false)
    }

    pub fn set_immich_key_saved(&self, saved: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, IMMICH_KEY_SAVED, saved);
        self.save()
    }

    /// The places albums can be shared from, in the order they were added.
    pub fn shared_places(&self) -> Vec<SharedPlace> {
        let groups = self.file.groups();
        let ids = groups.iter().filter_map(|group| {
            group
                .as_str()
                .strip_prefix(SHARED_PLACE_GROUP)?
                .parse()
                .ok()
        });
        let mut ids: Vec<u32> = ids.collect();
        ids.sort_unstable();
        ids.into_iter()
            .map(|id| {
                let group = shared_place_group(id);
                let kept = |key| {
                    let kept = self.file.string(&group, key).ok();
                    kept.map(String::from).unwrap_or_default()
                };
                SharedPlace {
                    id,
                    way: Way::parse(&kept(SHARED_WAY)),
                    address: kept(SHARED_ADDRESS),
                    bucket: kept(SHARED_BUCKET),
                    server: kept(SHARED_SERVER),
                    user: kept(SHARED_USER),
                    folder: kept(SHARED_FOLDER),
                    site: kept(SHARED_SITE),
                    server_key: Some(kept(SHARED_SERVER_KEY)).filter(|key| !key.is_empty()),
                    secret_saved: self
                        .file
                        .boolean(&group, SHARED_SECRET_SAVED)
                        .unwrap_or(false),
                }
            })
            .collect()
    }

    pub fn shared_place(&self, id: u32) -> Option<SharedPlace> {
        let places = self.shared_places().into_iter();
        places.into_iter().find(|place| place.id == id)
    }

    pub fn add_shared_place(&self) -> Result<u32, glib::Error> {
        let id = self.shared_places().last().map_or(1, |last| last.id + 1);
        self.keep_shared_place(&SharedPlace {
            id,
            ..SharedPlace::default()
        })?;
        Ok(id)
    }

    pub fn keep_shared_place(&self, place: &SharedPlace) -> Result<(), glib::Error> {
        let group = shared_place_group(place.id);
        for (key, text) in [
            (SHARED_WAY, place.way.map_or("s3", Way::code)),
            (SHARED_ADDRESS, &place.address),
            (SHARED_BUCKET, &place.bucket),
            (SHARED_SERVER, &place.server),
            (SHARED_USER, &place.user),
            (SHARED_FOLDER, &place.folder),
            (SHARED_SITE, &place.site),
            (
                SHARED_SERVER_KEY,
                place.server_key.as_deref().unwrap_or_default(),
            ),
        ] {
            self.file.set_string(&group, key, text);
        }
        self.file
            .set_boolean(&group, SHARED_SECRET_SAVED, place.secret_saved);
        self.save()
    }

    /// Keeps what was typed of a place. What was true of the one before it is
    /// not of another: its server is to be accepted again, and keys are no
    /// password.
    pub fn retype_shared_place(&self, typed: SharedPlace) -> Result<(), glib::Error> {
        let Some(before) = self.shared_place(typed.id) else {
            return Ok(());
        };
        let same_server = (typed.way, &typed.server) == (before.way, &before.server);
        self.keep_shared_place(&SharedPlace {
            server_key: before.server_key.filter(|_| same_server),
            secret_saved: before.secret_saved && typed.way.is_some() == before.way.is_some(),
            ..typed
        })
    }

    /// Takes a place off the list. Its secret is to have left the keyring:
    /// its number may be given to another one.
    pub fn remove_shared_place(&self, id: u32) -> Result<(), glib::Error> {
        self.file.remove_group(&shared_place_group(id))?;
        self.save()
    }

    /// Whether this is a container the backup has: it holds nothing that
    /// others may see.
    pub fn is_backup(&self, place: &SharedPlace) -> bool {
        let same = |storage: &Storage| {
            storage.address.eq_ignore_ascii_case(&place.address) && storage.bucket == place.bucket
        };
        place.way.is_none() && place.is_named() && self.storages().iter().any(same)
    }

    /// Where the albums shared from now on go: the first place, until another
    /// one is chosen.
    pub fn shared_albums_go_to(&self) -> Option<SharedPlace> {
        let chosen = self.file.integer(GROUP, SHARED_ALBUMS_GO_TO).ok();
        let places = self.shared_places();
        let chosen = places.iter().find(|place| Some(place.id as i32) == chosen);
        chosen.or(places.first()).cloned()
    }

    pub fn set_shared_albums_go_to(&self, id: u32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, SHARED_ALBUMS_GO_TO, id as i32);
        self.save()
    }

    /// The storages the encrypted backup can go to, in the order they were
    /// added.
    pub fn storages(&self) -> Vec<Storage> {
        let mut ids: Vec<u32> = self
            .file
            .groups()
            .iter()
            .filter_map(|group| group.as_str().strip_prefix(STORAGE_GROUP)?.parse().ok())
            .collect();
        ids.sort_unstable();
        ids.into_iter()
            .map(|id| {
                let group = storage_group(id);
                let kept = |key| self.file.string(&group, key).ok().map(String::from);
                let saved = |key| self.file.boolean(&group, key).unwrap_or(false);
                Storage {
                    id,
                    address: text_or(kept(STORAGE_ADDRESS).as_deref(), ""),
                    bucket: text_or(kept(STORAGE_BUCKET).as_deref(), ""),
                    keys_saved: saved(STORAGE_KEYS_SAVED),
                    passphrase_saved: saved(STORAGE_PASSPHRASE_SAVED),
                    last_backup: kept(STORAGE_LIBRARY).zip(kept(STORAGE_DONE)),
                    lacking: kept(STORAGE_LACKING).and_then(|count| count.parse().ok()),
                    unfinished: match kept(STORAGE_UNFINISHED).as_deref() {
                        Some(INTERRUPTED) => Some(WhyUnfinished::Interrupted),
                        Some(FAILED) => Some(WhyUnfinished::Failed),
                        _ => None,
                    }
                    .map(|why| Unfinished {
                        why,
                        album: kept(STORAGE_UNFINISHED_ALBUM).filter(|album| !album.is_empty()),
                    }),
                    receives: self
                        .file
                        .boolean(&storage_group(id), STORAGE_RECEIVES)
                        .unwrap_or(true),
                    sends: Albums {
                        by_default: saved(STORAGE_ALL_ALBUMS),
                        said: [
                            (STORAGE_ALBUMS_SENT, true),
                            (STORAGE_ALBUMS_NOT_SENT, false),
                        ]
                        .into_iter()
                        .flat_map(|(key, send)| {
                            let names = kept(key).unwrap_or_default();
                            let names = names.lines().map(str::to_string);
                            names
                                .map(|name| ((name != FILED_BY_DAY).then_some(name), send))
                                .collect::<Vec<_>>()
                        })
                        .collect(),
                    },
                    price: text_or(kept(STORAGE_PRICE).as_deref(), ""),
                    class: StorageClass::ALL
                        .into_iter()
                        .find(|class| kept(STORAGE_CLASS).as_deref() == Some(class.code()))
                        .unwrap_or_default(),
                }
            })
            .collect()
    }

    pub fn storage(&self, id: u32) -> Option<Storage> {
        self.storages().into_iter().find(|storage| storage.id == id)
    }

    pub fn add_storage(&self) -> Result<u32, glib::Error> {
        let id = self.storages().last().map_or(1, |last| last.id + 1);
        self.keep_storage(&Storage {
            id,
            receives: true,
            ..Storage::default()
        })?;
        Ok(id)
    }

    /// The albums that should be in a storage: its own when the backups go
    /// there, or else those of the storages they go to, as one of these
    /// fills it.
    pub fn albums_expected_in(&self, storage: &Storage) -> Vec<Albums> {
        if storage.receives {
            return vec![storage.sends.clone()];
        }
        let storages = self.storages().into_iter();
        storages
            .filter(Storage::takes_albums)
            .map(|storage| storage.sends)
            .collect()
    }

    /// Adds a storage like this one but for its endpoint and its name, to be
    /// typed; its secrets are not in the keyring yet. `None` when there is no such storage.
    pub fn duplicate_storage(&self, id: u32) -> Result<Option<u32>, glib::Error> {
        let Some(first) = self.storage(id) else {
            return Ok(None);
        };
        let id = self.add_storage()?;
        self.keep_storage(&Storage {
            id,
            address: String::new(),
            bucket: String::new(),
            keys_saved: false,
            passphrase_saved: false,
            last_backup: None,
            lacking: None,
            unfinished: None,
            receives: false,
            ..first
        })?;
        Ok(Some(id))
    }

    pub fn keep_storage(&self, storage: &Storage) -> Result<(), glib::Error> {
        self.write_storage(storage);
        self.save()
    }

    fn write_storage(&self, storage: &Storage) {
        let group = storage_group(storage.id);
        self.file
            .set_string(&group, STORAGE_ADDRESS, &storage.address);
        self.file
            .set_string(&group, STORAGE_BUCKET, &storage.bucket);
        self.file
            .set_boolean(&group, STORAGE_KEYS_SAVED, storage.keys_saved);
        self.file
            .set_boolean(&group, STORAGE_PASSPHRASE_SAVED, storage.passphrase_saved);
        if let Some((library, when)) = &storage.last_backup {
            self.file.set_string(&group, STORAGE_LIBRARY, library);
            self.file.set_string(&group, STORAGE_DONE, when);
        }
        // Empty when it is not known.
        let lacking = storage.lacking.map(|count| count.to_string());
        self.file
            .set_string(&group, STORAGE_LACKING, &lacking.unwrap_or_default());
        let unfinished = storage.unfinished.as_ref();
        let why = unfinished.map(|unfinished| match unfinished.why {
            WhyUnfinished::Interrupted => INTERRUPTED,
            WhyUnfinished::Failed => FAILED,
        });
        let album = unfinished.and_then(|unfinished| unfinished.album.as_deref());
        self.file
            .set_string(&group, STORAGE_UNFINISHED, why.unwrap_or_default());
        self.file
            .set_string(&group, STORAGE_UNFINISHED_ALBUM, album.unwrap_or_default());
        self.file
            .set_boolean(&group, STORAGE_RECEIVES, storage.receives);
        self.file
            .set_boolean(&group, STORAGE_ALL_ALBUMS, storage.sends.by_default);
        for (key, sent) in [
            (STORAGE_ALBUMS_SENT, true),
            (STORAGE_ALBUMS_NOT_SENT, false),
        ] {
            let names: Vec<&str> = storage
                .sends
                .said
                .iter()
                .filter(|(_, send)| **send == sent)
                .map(|(name, _)| name.as_deref().unwrap_or(FILED_BY_DAY))
                .collect();
            self.file.set_string(&group, key, &names.join("\n"));
        }
        self.file
            .set_string(&group, STORAGE_CLASS, storage.class.code());
        self.file.set_string(&group, STORAGE_PRICE, &storage.price);
    }

    /// Follows an album that was given another name: the backups go on
    /// sending it, or leaving it out.
    pub fn rename_album_sent(&self, old: &str, new: &str) -> Result<(), glib::Error> {
        for mut storage in self.storages() {
            if let Some(send) = storage.sends.said.remove(&Some(old.to_string())) {
                storage.sends.say(Some(new), Some(send));
                self.write_storage(&storage);
            }
        }
        self.save()
    }

    /// Takes a storage off the list. Its secrets are to have left the
    /// keyring: its number may be given to another one.
    pub fn remove_storage(&self, id: u32) -> Result<(), glib::Error> {
        self.file.remove_group(&storage_group(id))?;
        self.save()
    }

    /// Makes the only storage there was before there could be several the
    /// first of the list.
    fn list_single_storage(&self) -> Result<(), glib::Error> {
        let kept = |key| self.file.string(GROUP, key).ok().map(String::from);
        let saved = |key| self.file.boolean(GROUP, key).unwrap_or(false);
        let Some((address, bucket)) = kept(BACKUP_ADDRESS).zip(kept(BACKUP_BUCKET)) else {
            return Ok(());
        };
        self.write_storage(&Storage {
            id: 1,
            address,
            bucket,
            receives: true,
            keys_saved: saved(BACKUP_KEYS_SAVED),
            passphrase_saved: saved(BACKUP_PASSPHRASE_SAVED),
            last_backup: kept(BACKUP_LIBRARY).zip(kept(BACKUP_DONE)),
            ..Storage::default()
        });
        for key in [
            BACKUP_ADDRESS,
            BACKUP_BUCKET,
            BACKUP_KEYS_SAVED,
            BACKUP_PASSPHRASE_SAVED,
            BACKUP_LIBRARY,
            BACKUP_DONE,
        ] {
            if self.file.has_key(GROUP, key)? {
                self.file.remove_key(GROUP, key)?;
            }
        }
        self.save()
    }

    /// Whether the raw file of a photo goes to Immich with its picture, until
    /// said otherwise when sharing.
    pub fn publish_with_raw(&self) -> bool {
        // Absent until the user chooses: the picture only.
        self.file.boolean(GROUP, PUBLISH_WITH_RAW).unwrap_or(false)
    }

    pub fn set_publish_with_raw(&self, with_raw: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, PUBLISH_WITH_RAW, with_raw);
        self.save()
    }

    /// Whether `sound` is played when what it tells happens.
    pub fn sound(&self, sound: Sound) -> bool {
        // Absent until the user chooses: on.
        self.file.boolean(GROUP, sound.key()).unwrap_or(true)
    }

    pub fn set_sound(&self, sound: Sound, played: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, sound.key(), played);
        self.save()
    }

    /// Whether the bell tells messages of this nature.
    pub fn tells(&self, kind: Kind) -> bool {
        // Absent until the user chooses: all are told.
        self.file.boolean(GROUP, &tells_key(kind)).unwrap_or(true)
    }

    pub fn set_tells(&self, kind: Kind, told: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, &tells_key(kind), told);
        self.save()
    }

    /// Where the messages of rangée are read.
    pub fn news_address(&self) -> String {
        let chosen = self.file.string(GROUP, NEWS_ADDRESS);
        chosen.map_or(crate::news::ADDRESS.to_string(), |address| address.into())
    }

    /// Where the photo challenge is read.
    pub fn challenge_address(&self) -> String {
        let chosen = self.file.string(GROUP, CHALLENGE_ADDRESS);
        chosen.map_or(photo_challenge::ADDRESS.to_string(), |address| {
            address.into()
        })
    }

    /// Whether old photos come back.
    pub fn memories(&self) -> bool {
        // Absent until the user chooses: they do.
        self.file.boolean(GROUP, MEMORIES).unwrap_or(true)
    }

    pub fn set_memories(&self, shown: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, MEMORIES, shown);
        self.save()
    }

    /// Whether the model that writes posts writes the small lines of the
    /// memories too.
    pub fn memories_written(&self) -> bool {
        // Absent until the user chooses: only when they ask for it.
        self.file.boolean(GROUP, MEMORIES_WRITTEN).unwrap_or(false)
    }

    pub fn set_memories_written(&self, written: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, MEMORIES_WRITTEN, written);
        self.save()
    }

    /// Whether an assistant may do this: nothing until the user says so.
    pub fn assistant_may(&self, what: Assistant) -> bool {
        self.file.boolean(GROUP, what.key()).unwrap_or(false)
    }

    pub fn let_assistant(&self, what: Assistant, may: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, what.key(), may);
        self.save()
    }

    /// Whether a model reads the sentences typed in the address bar.
    pub fn asks_in_address_bar(&self) -> bool {
        self.file.boolean(GROUP, ASK_IN_ADDRESS_BAR).unwrap_or(true)
    }

    pub fn set_asks_in_address_bar(&self, asks: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, ASK_IN_ADDRESS_BAR, asks);
        self.save()
    }

    /// Whether memories of this kind may be among them.
    pub fn remembers(&self, kind: memories::Kind) -> bool {
        self.file.boolean(GROUP, &memory_key(kind)).unwrap_or(true)
    }

    pub fn set_remembers(&self, kind: memories::Kind, shown: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, &memory_key(kind), shown);
        self.save()
    }

    /// Whether the end of long tasks, what goes wrong and what is important
    /// are told on the desktop too, while the user works elsewhere.
    pub fn on_desktop(&self) -> bool {
        // Absent until the user chooses: they are.
        self.file.boolean(GROUP, ON_DESKTOP).unwrap_or(true)
    }

    pub fn set_on_desktop(&self, told: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(GROUP, ON_DESKTOP, told);
        self.save()
    }

    /// After how many months a copy or a backup is late.
    pub fn late_after(&self) -> u32 {
        // Absent, or written by hand as something else: the usual delay.
        self.file
            .integer(GROUP, LATE_AFTER)
            .ok()
            .and_then(|months| u32::try_from(months).ok())
            .filter(|months| DELAYS.contains(months))
            .unwrap_or(USUAL_DELAY)
    }

    pub fn set_late_after(&self, months: u32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, LATE_AFTER, months as i32);
        self.save()
    }

    /// How many minutes apart, at most, those two photos may be.
    pub fn borrow_minutes(&self) -> u32 {
        // Absent, or written by hand as something else: the usual delay.
        self.file
            .integer(GROUP, BORROW_MINUTES)
            .ok()
            .and_then(|minutes| u32::try_from(minutes).ok())
            .filter(|minutes| (1..=MAX_BORROW_MINUTES).contains(minutes))
            .unwrap_or(USUAL_BORROW_MINUTES)
    }

    pub fn set_borrow_minutes(&self, minutes: u32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, BORROW_MINUTES, minutes as i32);
        self.save()
    }

    /// How an image is made for the clipboard.
    pub fn copy_as(&self) -> CopyAs {
        CopyAs {
            // 0 is the size of the photo. Absent, or written by hand as
            // something else: the usual size.
            longest: match self.file.integer(GROUP, COPY_LONGEST) {
                Ok(0) => None,
                Ok(size) => u32::try_from(size)
                    .ok()
                    .filter(|size| TYPED_PIXELS.contains(size))
                    .or(Some(USUAL_COPY_SIZE)),
                Err(_) => Some(USUAL_COPY_SIZE),
            },
            quality: self.quality_kept(COPY_QUALITY, USUAL_COPY_QUALITY),
            // Nothing goes out with an image unless the user says so.
            metadata: self
                .file
                .string(GROUP, COPY_METADATA)
                .ok()
                .and_then(|kept| Metadata::parse(&kept))
                .unwrap_or(Metadata::None),
        }
    }

    pub fn set_copy_as(&self, copy: &CopyAs) -> Result<(), glib::Error> {
        self.file
            .set_integer(GROUP, COPY_LONGEST, copy.longest.unwrap_or(0) as i32);
        self.file
            .set_integer(GROUP, COPY_QUALITY, i32::from(copy.quality));
        self.file
            .set_string(GROUP, COPY_METADATA, copy.metadata.as_str());
        self.save()
    }

    /// How wide the left panel is.
    pub fn sidebar_width(&self) -> i32 {
        // Absent, or written by hand as something too narrow: the usual
        // width.
        self.file
            .integer(GROUP, SIDEBAR_WIDTH)
            .ok()
            .filter(|width| *width >= NARROWEST_SIDEBAR)
            .unwrap_or(USUAL_SIDEBAR_WIDTH)
    }

    pub fn set_sidebar_width(&self, width: i32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, SIDEBAR_WIDTH, width);
        self.save()
    }

    /// How wide the panel about the selected photos is.
    pub fn info_width(&self) -> i32 {
        self.file
            .integer(GROUP, INFO_WIDTH)
            .ok()
            .filter(|width| *width >= NARROWEST_INFO)
            .unwrap_or(USUAL_INFO_WIDTH)
    }

    pub fn set_info_width(&self, width: i32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, INFO_WIDTH, width);
        self.save()
    }

    /// How wide a photo is shown in the grid.
    pub fn thumb_width(&self) -> i32 {
        // Absent, or written by hand as something else: the usual width.
        self.file
            .integer(GROUP, THUMB_WIDTH)
            .ok()
            .filter(|width| THUMB_WIDTHS.contains(width))
            .unwrap_or(USUAL_THUMB_WIDTH)
    }

    pub fn set_thumb_width(&self, width: i32) -> Result<(), glib::Error> {
        self.file.set_integer(GROUP, THUMB_WIDTH, width);
        self.save()
    }

    /// How the photos were last played on the whole screen.
    pub fn slideshow_mode(&self) -> slideshow::Mode {
        self.file
            .string(GROUP, SLIDESHOW_MODE)
            .ok()
            .and_then(|key| slideshow::Mode::of(&key))
            .unwrap_or_default()
    }

    pub fn set_slideshow_mode(&self, mode: slideshow::Mode) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, SLIDESHOW_MODE, mode.key());
        self.save()
    }

    /// How a memory plays when it is opened; `None` when only its page is
    /// shown.
    pub fn memories_play(&self) -> Option<slideshow::Mode> {
        match self.file.string(GROUP, MEMORIES_PLAY) {
            Ok(key) if key == MEMORIES_PAGE => None,
            // Absent until the user chooses.
            chosen => {
                let mode = chosen.ok().and_then(|key| slideshow::Mode::of(&key));
                Some(mode.unwrap_or(slideshow::Mode::Mosaic))
            }
        }
    }

    pub fn set_memories_play(&self, mode: Option<slideshow::Mode>) -> Result<(), glib::Error> {
        let key = mode.map_or(MEMORIES_PAGE, slideshow::Mode::key);
        self.file.set_string(GROUP, MEMORIES_PLAY, key);
        self.save()
    }

    /// How long each photo of a slideshow stays.
    pub fn slideshow_seconds(&self) -> u32 {
        self.file
            .integer(GROUP, SLIDESHOW_SECONDS)
            .ok()
            .and_then(|seconds| u32::try_from(seconds).ok())
            .filter(|seconds| slideshow::SECONDS.contains(seconds))
            .unwrap_or(slideshow::USUAL_SECONDS)
    }

    pub fn set_slideshow_seconds(&self, seconds: u32) -> Result<(), glib::Error> {
        self.file
            .set_integer(GROUP, SLIDESHOW_SECONDS, seconds as i32);
        self.save()
    }

    /// When the check that "resume" continues was started.
    pub fn verify_started(&self) -> Option<String> {
        self.file
            .string(GROUP, VERIFY_STARTED)
            .ok()
            .map(|text| text.to_string())
    }

    pub fn set_verify_started(&self, when: &str) -> Result<(), glib::Error> {
        self.file.set_string(GROUP, VERIFY_STARTED, when);
        self.save()
    }
}

/// The choice as written in the list, or the list's first entry when the
/// setting is absent or was written by hand as something else.
fn known(value: Option<&str>, choices: &[&'static str]) -> &'static str {
    choices
        .iter()
        .find(|choice| Some(**choice) == value)
        .copied()
        .unwrap_or(choices[0])
}

fn program_key(action: OpenWith) -> String {
    format!("program-{}", action.key())
}

/// The action written that way, or the first one when the setting is absent
/// or was written by hand as something else.
fn action_named(value: Option<&str>) -> OpenWith {
    OpenWith::ALL
        .into_iter()
        .find(|action| Some(action.key()) == value)
        .unwrap_or(OpenWith::ALL[0])
}

fn without(mut drives: Vec<PathBuf>, drive: &Path) -> Vec<PathBuf> {
    drives.retain(|known| known != drive);
    drives
}

/// The language to ask place names in: the first the system lists, without
/// its country and encoding. The neutral "C" locale has none: English.
pub fn language_code(system_languages: &[String]) -> String {
    system_languages
        .first()
        .and_then(|name| name.split(['_', '.', '@']).next())
        .filter(|code| !code.is_empty() && *code != "C" && *code != "POSIX")
        .unwrap_or("en")
        .to_string()
}

/// `drive` first, then the others in their order, each once.
fn with_most_recent(mut drives: Vec<PathBuf>, drive: &Path) -> Vec<PathBuf> {
    drives.retain(|known| known != drive);
    drives.insert(0, drive.to_path_buf());
    drives.truncate(MAX_RECENT_DRIVES);
    drives
}

/// What the settings file holds, or `usual` when it holds nothing there
/// or only spaces.
fn text_or(held: Option<&str>, usual: &str) -> String {
    match held.map(str::trim) {
        Some(held) if !held.is_empty() => held.to_string(),
        _ => usual.to_string(),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn a_post_is_translated_only_when_its_language_is_not_that_of_the_captions() {
        assert_eq!(language_of_post("auto", "English"), ("en", None));
        assert_eq!(language_of_post("auto", "french "), ("fr", None));
        assert_eq!(language_of_post("auto", "Portuguese"), ("pt", None));
        assert_eq!(language_of_post("fr", "French"), ("fr", None));
        assert_eq!(language_of_post("fr", "English"), ("fr", Some("French")));
        assert_eq!(
            language_of_post("en", "Portuguese"),
            ("en", Some("English"))
        );
    }

    #[test]
    fn a_language_the_models_do_not_know_well_is_not_asked_for() {
        assert_eq!(caption_language(None), "English");
        assert_eq!(caption_language(Some("french ")), "French");
        assert_eq!(caption_language(Some("Breton")), "English");
        assert_eq!(caption_language(Some("")), "English");
    }

    #[test]
    fn without_ai_photos_are_still_measured() {
        let done = |ai: Ai| Job::ALL.map(|job| ai.does(job));
        // Measuring, finding people, reading text, describing, the fields of
        // Commons.
        assert_eq!(done(Ai::Off), [true, false, false, false, false]);
        assert_eq!(done(Ai::BuiltIn), [true, true, true, false, false]);
        assert_eq!(done(Ai::NoTexts), [true, true, true, true, false]);
        assert_eq!(done(Ai::All), [true, true, true, true, true]);
        assert!(!Ai::BuiltIn.writes() && Ai::All.writes());
        assert!(Ai::NoTexts.asks_llm() && !Ai::NoTexts.writes());
    }

    #[test]
    fn texts_for_commons_are_in_english_and_as_the_captions_until_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        assert_eq!(settings.commons_languages(), ["en"]);
        assert!(!settings.at_import(Job::Commons));
        settings.set_describe_language("French").unwrap();
        assert_eq!(settings.commons_languages(), ["en", "fr"]);
        settings.set_commons_languages(&["nl", "de"]).unwrap();
        assert_eq!(settings.commons_languages(), ["de", "nl"]);
    }

    #[test]
    fn a_setting_left_empty_means_its_usual_value() {
        assert_eq!(text_or(None, "English"), "English");
        assert_eq!(text_or(Some("  "), "English"), "English");
        assert_eq!(text_or(Some(" French "), "English"), "French");
    }

    pub fn settings_with(text: &str, dir: &Path) -> Settings {
        let file = glib::KeyFile::new();
        file.load_from_data(text, glib::KeyFileFlags::NONE).unwrap();
        Settings {
            file,
            path: dir.join("settings.ini"),
        }
    }

    #[test]
    fn the_only_storage_there_was_is_the_first_of_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with(
            &format!(
                "[{GROUP}]\nbackup-address=https://s3.example\nbackup-bucket=photos\n\
                 backup-keys-saved=true\nbackup-library=one\nbackup-done=2026-12-27T10:00:00Z\n"
            ),
            dir.path(),
        );
        settings.list_single_storage().unwrap();
        let first = Storage {
            id: 1,
            address: "https://s3.example".to_string(),
            bucket: "photos".to_string(),
            keys_saved: true,
            passphrase_saved: false,
            last_backup: Some(("one".to_string(), "2026-12-27T10:00:00Z".to_string())),
            receives: true,
            ..Storage::default()
        };
        assert_eq!(settings.storages(), [first]);
        // Once only: what is changed or removed later stays so.
        settings.remove_storage(1).unwrap();
        settings.list_single_storage().unwrap();
        assert_eq!(settings.storages(), []);
    }

    #[test]
    fn a_duplicate_is_a_storage_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let first = Storage {
            id: settings.add_storage().unwrap(),
            address: "https://s3.rbx.example".to_string(),
            bucket: "photos".to_string(),
            keys_saved: true,
            passphrase_saved: true,
            last_backup: Some(("one".to_string(), "2026-12-27T10:00:00Z".to_string())),
            lacking: Some(3),
            unfinished: Some(Unfinished {
                why: WhyUnfinished::Failed,
                album: Some("Lunch".to_string()),
            }),
            receives: true,
            sends: Albums::all(),
            class: StorageClass::InfrequentAccess,
            price: "0,02".to_string(),
        };
        settings.keep_storage(&first).unwrap();
        assert_eq!(settings.storage(first.id), Some(first.clone()));
        let id = settings.duplicate_storage(first.id).unwrap().unwrap();
        assert_ne!(id, first.id);
        // The keyring does not hold its secrets yet, and nothing was seen
        // of what it holds.
        let second = settings.storage(id).unwrap();
        assert!(!second.keys_saved && !second.passphrase_saved);
        assert_eq!((&second.last_backup, second.lacking), (&None, None));
        assert_eq!(second.unfinished, None);
        assert!(second.address.is_empty() && second.bucket.is_empty());
        assert_eq!((&second.sends, second.class), (&first.sends, first.class));
        // The other one fills it: nothing is sent there twice.
        assert!(!second.receives);
        settings
            .keep_storage(&Storage {
                address: "https://s3.de.example".to_string(),
                ..second
            })
            .unwrap();
        assert_eq!(settings.storage(first.id), Some(first.clone()));
        assert_eq!(settings.duplicate_storage(99).unwrap(), None);
    }

    #[test]
    fn a_storage_another_one_fills_should_hold_the_albums_of_that_one() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let first = Storage {
            id: settings.add_storage().unwrap(),
            address: "https://s3.rbx.example".to_string(),
            bucket: "photos".to_string(),
            receives: true,
            ..Storage::default()
        };
        settings.keep_storage(&first).unwrap();
        let id = settings.duplicate_storage(first.id).unwrap().unwrap();
        // Chosen once the duplicate was made.
        let sends = Albums::only("Lunch");
        settings
            .keep_storage(&Storage {
                sends: sends.clone(),
                ..first
            })
            .unwrap();
        let second = settings.storage(id).unwrap();
        assert_eq!(second.sends, Albums::default());
        assert_eq!(settings.albums_expected_in(&second), [sends]);
        // Once the backups go there, its own choices count.
        let ticked = Storage {
            receives: true,
            ..second
        };
        assert_eq!(settings.albums_expected_in(&ticked), [Albums::default()]);
    }

    #[test]
    fn the_albums_sent_are_kept_and_follow_their_names() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let id = settings.add_storage().unwrap();
        // Nothing leaves before the user says so.
        assert_eq!(settings.storage(id).unwrap().sends, Albums::default());
        let mut sends = Albums::all();
        sends.say(Some("Été; à la mer"), Some(false));
        sends.say(Some("Lunch"), Some(true));
        sends.say(None, Some(false));
        settings
            .keep_storage(&Storage {
                id,
                sends: sends.clone(),
                ..Storage::default()
            })
            .unwrap();
        assert_eq!(settings.storage(id).unwrap().sends, sends);
        settings.rename_album_sent("Été; à la mer", "Mer").unwrap();
        settings.rename_album_sent("Unknown", "Other").unwrap();
        let renamed = settings.storage(id).unwrap().sends;
        assert_eq!(renamed.said_of(Some("Mer")), Some(false));
        assert_eq!(renamed.said_of(Some("Été; à la mer")), None);
        assert_eq!(renamed.said_of(Some("Other")), None);
        assert_eq!(renamed.said.len(), 3);
    }

    #[test]
    fn the_albums_do_not_tell_of_a_storage_that_is_not_ticked() {
        let ticked = Storage {
            address: "https://s3.example".to_string(),
            bucket: "photos".to_string(),
            receives: true,
            ..Storage::default()
        };
        assert!(ticked.takes_albums());
        let unticked = Storage {
            receives: false,
            ..ticked
        };
        assert!(!unticked.takes_albums());
        // Nor of one whose place is still to be typed.
        let begun = Storage {
            receives: true,
            ..Storage::default()
        };
        assert!(!begun.takes_albums());
    }

    #[test]
    fn a_storage_receives_the_backups_until_told_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        // As it was written before each storage said so.
        let settings = settings_with("[storage-1]\naddress=a\nbucket=b\n", dir.path());
        let second = settings.add_storage().unwrap();
        let receiving = || {
            let storages = settings.storages().into_iter();
            let receiving = storages.filter(|storage| storage.receives);
            receiving.map(|storage| storage.id).collect::<Vec<_>>()
        };
        assert_eq!(receiving(), [1, second]);
        let first = settings.storage(1).unwrap();
        settings
            .keep_storage(&Storage {
                receives: false,
                ..first
            })
            .unwrap();
        assert_eq!(receiving(), [second]);
    }

    #[test]
    fn a_page_shows_photos_no_larger_than_a_screen_until_told_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        assert_eq!(settings.largest_on("immich"), None);
        assert_eq!(settings.largest_on("link"), Some(2048));
        settings.set_largest_on("link", None).unwrap();
        let on = |service| settings.quality_on(service);
        assert_eq!((on("immich"), on("pixelfed"), on("link")), (95, 90, 88));
        settings.set_quality_on("link", 60).unwrap();
        assert_eq!((on("pixelfed"), on("link")), (90, 60));
        assert_eq!(settings.largest_on("link"), None);
    }

    fn web_place(settings: &Settings) -> SharedPlace {
        let place = SharedPlace {
            id: settings.add_shared_place().unwrap(),
            way: Some(Way::Sftp),
            server: "ftp.example.org".to_string(),
            user: "me".to_string(),
            folder: "www/photos".to_string(),
            site: "https://photos.example.org".to_string(),
            server_key: Some("SHA256:one".to_string()),
            secret_saved: true,
            ..SharedPlace::default()
        };
        settings.keep_shared_place(&place).unwrap();
        place
    }

    #[test]
    fn a_place_for_shared_albums_is_kept_apart_from_the_backup() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let place = web_place(&settings);
        assert_eq!(settings.shared_places(), [place]);
        assert_eq!(settings.storages(), []);
        settings.add_storage().unwrap();
        settings.remove_shared_place(1).unwrap();
        assert_eq!(settings.shared_places(), []);
        assert_eq!(settings.storages().len(), 1);
    }

    #[test]
    fn another_server_is_to_be_accepted_again_and_keys_are_no_password() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let place = web_place(&settings);
        let retyped = |change: &dyn Fn(&mut SharedPlace)| {
            settings.keep_shared_place(&place).unwrap();
            let mut typed = SharedPlace {
                server_key: None,
                secret_saved: false,
                ..place.clone()
            };
            change(&mut typed);
            settings.retype_shared_place(typed).unwrap();
            let kept = settings.shared_place(place.id).unwrap();
            (kept.server_key.is_some(), kept.secret_saved)
        };
        assert_eq!(retyped(&|typed| typed.folder.clear()), (true, true));
        let other = |typed: &mut SharedPlace| typed.server = "other.example.org".to_string();
        assert_eq!(retyped(&other), (false, true));
        assert_eq!(retyped(&|typed| typed.way = Some(Way::Ftps)), (false, true));
        assert_eq!(retyped(&|typed| typed.way = None), (false, false));
    }

    #[test]
    fn the_container_of_the_backup_takes_no_shared_album() {
        let dir = tempfile::tempdir().unwrap();
        let backup = "[storage-1]\naddress=https://s3.example\nbucket=photos\n";
        let settings = settings_with(backup, dir.path());
        let mut place = SharedPlace {
            address: "https://S3.example".to_string(),
            bucket: "photos".to_string(),
            ..SharedPlace::default()
        };
        assert!(settings.is_backup(&place));
        place.bucket = "shared".to_string();
        assert!(!settings.is_backup(&place));
        assert!(!settings.is_backup(&SharedPlace::default()));
    }

    #[test]
    fn shared_albums_go_to_the_first_place_until_another_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        assert_eq!(settings.shared_albums_go_to(), None);
        let first = settings.add_shared_place().unwrap();
        let second = settings.add_shared_place().unwrap();
        let used = || settings.shared_albums_go_to().map(|place| place.id);
        assert_eq!(used(), Some(first));
        settings.set_shared_albums_go_to(second).unwrap();
        assert_eq!(used(), Some(second));
        settings.remove_shared_place(second).unwrap();
        assert_eq!(used(), Some(first));
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn every_action_survives_the_settings_file_and_nonsense_means_the_first() {
        for action in OpenWith::ALL {
            assert_eq!(action_named(Some(action.key())), action);
        }
        assert_eq!(action_named(None), OpenWith::Here);
        assert_eq!(action_named(Some("print")), OpenWith::Here);
    }

    #[test]
    fn a_removed_drive_leaves_the_list_and_the_others_stay_in_order() {
        let drives = without(paths(&["/a", "/b", "/c"]), Path::new("/b"));
        assert_eq!(drives, paths(&["/a", "/c"]));
        assert_eq!(
            without(paths(&["/a"]), Path::new("/absent")),
            paths(&["/a"])
        );
    }

    #[test]
    fn place_names_are_asked_in_the_language_of_the_system() {
        let system = |names: &[&str]| {
            names
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(language_code(&system(&["fr_FR.UTF-8", "fr", "C"])), "fr");
        assert_eq!(language_code(&system(&["nl"])), "nl");
        assert_eq!(language_code(&system(&["C"])), "en");
        assert_eq!(language_code(&[]), "en");
    }

    #[test]
    fn the_drive_just_opened_comes_first_and_only_once() {
        let drives = with_most_recent(paths(&["/a", "/b", "/c"]), Path::new("/b"));
        assert_eq!(drives, paths(&["/b", "/a", "/c"]));
        let drives = with_most_recent(drives, Path::new("/d"));
        assert_eq!(drives, paths(&["/d", "/b", "/a", "/c"]));
    }

    #[test]
    fn an_absent_or_unknown_choice_means_follow_the_system() {
        assert_eq!(known(Some("dark"), &THEMES), "dark");
        assert_eq!(known(None, &THEMES), "auto");
        assert_eq!(known(Some("purple"), &THEMES), "auto");
        assert_eq!(known(Some("nl"), &LANGUAGES), "nl");
    }

    #[test]
    fn the_oldest_drives_fall_off_the_list() {
        let mut drives = Vec::new();
        for number in 0..MAX_RECENT_DRIVES + 3 {
            drives = with_most_recent(drives, Path::new(&format!("/drive{number}")));
        }
        assert_eq!(drives.len(), MAX_RECENT_DRIVES);
        assert_eq!(
            drives[0],
            PathBuf::from(format!("/drive{}", MAX_RECENT_DRIVES + 2))
        );
        assert!(!drives.contains(&PathBuf::from("/drive0")));
    }

    #[test]
    fn scripts_are_helped_by_the_model_of_posts_until_another_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("[rangee]\npost-model=a\n", dir.path());
        assert_eq!(settings.script_model(), "a");
        settings.set_script_model("b").unwrap();
        settings.set_post_model("c").unwrap();
        assert_eq!(settings.script_model(), "b");
    }
}
