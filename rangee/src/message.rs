//! Everything that can happen in the window, from a click or from a worker
//! thread, goes through one queue read by the main loop.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use async_channel::Sender;
use rangee_core::billing::Cost;
use rangee_core::choose::ToHold;
use rangee_core::drives::Folder;
use rangee_core::filter::Filter;
use rangee_core::glance::Glance;
use rangee_core::memories::{Memory, Subject};
use rangee_core::metadata::Thumbnail;
use rangee_core::music::Piece;
use rangee_core::other_library::{Emptying, OtherAlbum};
use rangee_core::scan::{SourceFile, Takes};
use rangee_core::tally::{Counts, Tally};
use rangee_core::xmp::SaidLens;

use crate::account_window::{Then, Typed};
use crate::accounts::Connected;
use crate::accounts_file::Carried;
use crate::memories::Today;
use crate::merge_window::{AfterMerge, Settled};
use crate::place::{Fold, Place, Section};
use crate::shared_places::RoomLeft;
use crate::slideshow;

/// What can be asked of all the boxes of a list at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    All,
    None,
    Invert,
}

impl Tick {
    /// Whether a box that is `ticked` is to be ticked afterwards.
    pub fn of(self, ticked: bool) -> bool {
        match self {
            Tick::All => true,
            Tick::None => false,
            Tick::Invert => !ticked,
        }
    }
}

/// What can be asked about what a job works out of photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkAsk {
    /// Work out what is missing.
    Do,
    /// Erase, then work out again.
    Redo,
    Erase,
}

/// What can be asked about an album that waits to be worked on, told by
/// its place on the drive.
#[derive(Debug, Clone)]
pub enum QueueAsk {
    Pause(Folder, bool),
    Remove(Folder),
    /// To a place among the albums that wait, 0 being the first.
    Move(Folder, usize),
}
use crate::albums_page::Summed;
use crate::asked_window::Reply;
use crate::local_copies::Seen;
use crate::online_backup::Checked;
use crate::restore_window::{Looked, Restored, Room};
use crate::settings::{Kinds, OpenWith, SharedPlace, ShownQuality, Storage};
use rangee_core::backup::{Day, NewerThere, StorageClass};

/// How much of the tree of folders of a device the Import page shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FolderView {
    Hidden,
    /// Its first lines, to be scrolled.
    #[default]
    Small,
    Whole,
}

/// What the user decides about the position photos could borrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Every photo of the list takes the position it is offered.
    AcceptAll,
    /// The selected photo takes it.
    Accept,
    /// The selected photo keeps no position and is not offered one again.
    Refuse,
}

/// The active working drive and another copy of its library, compared.
#[derive(Debug)]
pub struct Compared {
    pub differences: rangee_core::sync::Differences,
    /// When the two were last synced, if rangée knows.
    pub last_synced: Option<String>,
}

/// What a model wrote for a post: its text, and the descriptions of its
/// photos with their translation, none when they are in the right language.
#[derive(Default)]
pub struct PostTexts {
    pub text: String,
    pub translated: HashMap<String, String>,
}

/// The photos of the active drive that wait for a step of their throwing
/// away: how many are marked for it, how many are in the trash, of how many
/// albums, the room they take, and pictures of the first ones.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Waiting {
    pub marked: usize,
    pub trashed: usize,
    pub albums: usize,
    pub bytes: u64,
    pub pictures: Vec<Thumbnail>,
}

/// A backup to do: to which storage, of which drive, and of one album of it
/// or of all those that go there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToBackUp {
    pub storage: u32,
    pub drive: PathBuf,
    pub album: Option<String>,
    /// Also where the storage holds newer words, sent from another drive.
    pub anyway: bool,
}

impl ToBackUp {
    pub fn all_to(storage: u32, drive: PathBuf) -> ToBackUp {
        ToBackUp {
            storage,
            drive,
            album: None,
            anyway: false,
        }
    }
}

pub enum Message {
    Go(Place),
    /// Goes to a keyword or a group of them, and shows it in the left panel
    /// with what it hangs from unfolded.
    GoToKeyword(Place),
    /// The memories of the day of the library at `root`.
    Remembered {
        root: PathBuf,
        result: Result<Today, String>,
    },
    /// Never show this memory again, or do.
    HideMemory(Subject, bool),
    /// How a memory opens; its page alone when no mode is given.
    MemoriesPlayChosen(Option<slideshow::Mode>),
    /// The model wrote lines of the memories, or gave up.
    MemoriesWritten,
    /// Whether it does.
    MemoriesWrittenChosen(bool),
    /// Whether old photos come back, and those of this kind.
    MemoriesChosen(bool),
    MemoryKindChosen(rangee_core::memories::Kind, bool),
    /// The memory a page was asked for, when it is not one of the day;
    /// `None` when too few of its photos are left.
    Recalled {
        root: PathBuf,
        subject: Subject,
        result: Result<Option<Memory>, String>,
    },
    Back,
    Forward,
    ToggleSidebar,
    ToggleBookmark,
    /// The list of the bell was opened, by a click or by its key.
    BellOpened,
    ToggleBell,
    /// A message of the bell was clicked, told by its place in the list.
    OpenTold(usize),
    /// A message was clicked on the desktop, told by its number.
    OpenNotified(u64),
    /// A message is to be marked as read or not, told by its number.
    MarkTold {
        id: u64,
        seen: bool,
    },
    ReadAllTold,
    /// A message is to be deleted, told by its number.
    RemoveTold(u64),
    RemoveAllTold,
    /// Opens the drawer on the named tab, or closes it if it shows that tab.
    Drawer(&'static str),
    FocusPrompt,
    /// The cursor has just been put in the location field.
    PromptEntered,
    PromptChanged,
    PromptActivated,
    /// Moves the selection in the suggestions: +1 down, -1 up.
    PromptMove(i32),
    PromptClosed,
    MountsChanged,
    /// Asks which folder to open as a drive.
    ChooseDrive,
    /// A folder was picked: opens it, after asking if it holds no library yet.
    DriveChosen(PathBuf),
    /// Asks which empty folder the new photos go to from now on.
    StartDrive,
    NewDriveChosen(PathBuf),
    /// Whether a new drive can be started in a folder: the room there, or
    /// why not.
    NewDriveSeen(PathBuf, Result<u64, String>),
    OpenLibrary(PathBuf),
    /// Opens a drive that another computer marked as in use: the user was
    /// asked, and takes it.
    OpenLibraryAnyway(PathBuf),
    /// Drops a drive from the recent ones. Nothing on the drive changes.
    /// Makes the active working drive not active any more.
    CloseDrive(PathBuf),
    /// Has the drive at this root receive the imports, once it is open.
    ImportTo(PathBuf),
    /// Removes a working drive from the list of the home page.
    RemoveDrive(PathBuf),
    /// A network drive that is not connected was clicked: connect it.
    ConnectDrive(PathBuf),
    /// The system answered about connecting a network drive.
    DriveConnected(PathBuf, Result<(), String>),
    /// Ejects a source drive so that it can be unplugged safely.
    EjectSource(PathBuf),
    /// Asks which folder to import from.
    ChooseSource,
    SourceChosen(PathBuf),
    /// Opens the Import page on the given card.
    ImportFrom(PathBuf),
    SourceSelected,
    /// A line of the Import page was ticked or unticked.
    DaysChanged,
    StartImport,
    /// The import was asked for again after the warning about an album name
    /// that no line was given.
    StartImportAsItIs,
    StartVerify,
    /// Opens the selected photo in the program chosen for this action.
    OpenPhoto(OpenWith),
    /// A photo was double-clicked: does what the settings say.
    ActivatePhoto,
    /// The program for an action was chosen, by its desktop id.
    ProgramChosen(OpenWith, String),
    DefaultActionChosen(OpenWith),
    /// Another photo of the list was selected.
    PhotoSelected,
    /// What to do about the position photos of the list could borrow.
    DecidePosition(Decision),
    /// Asks where the selected photo was taken.
    AskPosition,
    /// The user typed where a photo was taken: coordinates or a place name.
    PositionTyped {
        album: rangee_core::drives::Folder,
        stem: String,
        text: String,
    },
    /// The service answered where the place typed for a photo is; `None`
    /// when it knows no such place.
    PlaceFound {
        album: rangee_core::drives::Folder,
        stem: String,
        text: String,
        result: Result<Option<(f64, f64)>, String>,
    },
    /// In the viewer: to the photo that many lines further in the list.
    ViewerMove(i32),
    CloseViewer,
    /// F11: shows the photo on the whole screen, or in the window again.
    ToggleFullScreen,
    /// Plays the photos of the page on the whole screen, in the mode given
    /// or in the last one.
    PlaySlideshow(Option<slideshow::Mode>),
    /// Shows the photos of the page together in one picture.
    OpenMosaic,
    /// Save a mosaic in an album.
    SaveMosaic(Box<crate::mosaic_window::ToSave>),
    /// The mode was changed while the photos play.
    SlideshowMode(slideshow::Mode),
    SlideshowSeconds(u32),
    /// The window now takes the whole screen, or no longer does.
    FullScreenChanged,
    /// Asks which lens to add to the table of anamorphic lenses.
    AddLens,
    /// By how much a lens squeezes, as typed in the settings; nothing for a
    /// lens taken out of the table.
    LensRatioTyped {
        lens: String,
        ratio: String,
    },
    /// Show, in the viewer, the next version of the photo: its exported
    /// copies, then what the camera made.
    ViewerVersion,
    /// Render with darktable the photo the viewer shows.
    RenderWithDarktable,
    /// darktable has rendered a photo, or could not.
    Rendered {
        /// The album and the stem of the photo.
        photo: rangee_core::drives::PhotoKey,
        /// The place of the copy in the album.
        result: Result<String, String>,
    },
    /// The menu of a photo: show its files in the file manager.
    ShowPhotoFiles,
    /// Delete was pressed: the selected photos are marked to be moved to
    /// the trash, or lose their mark when they all have it.
    ToggleMark,
    /// Move the marked photos of the list to the trash of their album.
    TrashMarked,
    /// Leave no photo of the list selected.
    SelectNone,
    /// Change what is said of these photos, each told by the relative path
    /// of its folder and its name.
    Annotate {
        photos: Vec<rangee_core::drives::PhotoKey>,
        change: rangee_core::albums::Change,
    },
    /// Keywords of photos were written to the drive: the list of the
    /// keywords in use may have changed.
    KeywordsWritten,
    /// Keywords moved in their tree.
    KeywordTreeChanged,
    /// Asks where in the tree this keyword goes.
    MoveKeyword(String),
    /// A keyword goes to a branch, and to a group of it unless empty.
    KeywordMoved {
        word: String,
        branch: rangee_core::keyword_tree::Branch,
        group: String,
    },
    /// The sorting of keywords ended; `again` tells whether keywords that
    /// came meanwhile are to be sorted too.
    KeywordsSorted {
        again: bool,
    },
    /// Give the selected photos this many stars.
    SetStars(u8),
    /// Give the selected photos this colour label, or take it away when
    /// they all have it.
    ToggleLabel(rangee_core::xmp::Label),
    /// Take the mark away from every marked photo of the list.
    UnmarkAll,
    /// Show the trash of an album; without one, of the album being shown.
    ShowTrash(Option<rangee_core::library_db::AlbumTarget>),
    /// The trash window: put these photos back, each told by the folder
    /// whose trash it is in and its name.
    RestoreTrashed(Vec<rangee_core::drives::PhotoKey>),
    /// The trash window: delete for good what it lists, once confirmed.
    EmptyTrash,
    EmptyTrashConfirmed,
    /// The home page: the same for all the albums of the active drive.
    TrashAllMarked,
    UnmarkAllMarked,
    RestoreAllTrashed,
    /// Shows the photos in the trashes of all the albums together.
    ShowAllTrashes,
    EmptyAllTrashes,
    EmptyAllTrashesConfirmed,
    /// The menu of an album: show its folder in the file manager.
    OpenAlbumFolder(rangee_core::library_db::AlbumTarget),
    /// The menu of the album tree: make a new album.
    NewAlbum,
    /// The name of the new album was typed.
    NewAlbumNamed(String),
    /// The menu of an album: give it another name.
    RenameAlbum(rangee_core::library_db::AlbumTarget),
    AlbumRenamed {
        album: rangee_core::library_db::AlbumTarget,
        name: String,
    },
    /// The menu of an album: delete it, once confirmed.
    DeleteAlbum(rangee_core::library_db::AlbumTarget),
    AlbumDeletionConfirmed(rangee_core::library_db::AlbumTarget),
    /// Goes to the photo at that place of the page, and selects it alone.
    GoToPhoto(u32),
    /// Asks which album the selected photos move to.
    MoveToAlbum,
    /// That album was chosen: its name, or none for the folders by day.
    AlbumChosen {
        album: Option<String>,
        photos: Vec<rangee_core::drives::PhotoKey>,
    },
    /// Photos moved to an album, and can be put back: those of each drive.
    PhotosMoved(Vec<crate::tasks::Moved>),
    /// Puts back the photos moved last, or takes back what a script did.
    Undo,
    /// Runs this script, told by its file, on the selected photos.
    RunScript(String),
    /// What a script would change, for the user to agree or not.
    ScriptRan(crate::tasks::Proposal),
    /// The user agreed.
    ScriptAgreed(crate::tasks::Proposal),
    /// It is done, and can be taken back.
    ScriptDone {
        root: PathBuf,
        name: String,
        done: rangee_core::script::Done,
    },
    /// The user did not agree. The assistant that proposed it is told.
    ScriptDeclined(Option<String>),
    /// An AI assistant proposes this, or what is wrong with it: by the name
    /// of its proposal.
    AssistantProposes {
        id: String,
        root: std::path::PathBuf,
        changes: Result<Vec<rangee_core::script::Agreed>, String>,
    },
    /// The programs a script asked for were run: what is left to do.
    ProgramsRan {
        task: u64,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        proposal: crate::tasks::Proposal,
    },
    /// Something is said of a script, or no longer: that it is in use, run
    /// after each import, allowed to run programs.
    ScriptSwitched {
        that: crate::settings::Scripts,
        file: String,
        on: bool,
    },
    /// The key that runs this script, or none.
    ScriptKeyChosen {
        file: String,
        key: Option<String>,
    },
    /// Opens this script, told by its file, in the editor of rangée.
    EditScript(String),
    /// Opens it in the text editor of the computer.
    OpenScriptElsewhere(String),
    /// The editor of this script asks for the selected photos, to try it.
    TryScript(String),
    /// Asks a model about the script of this file, being written.
    AskAboutScript(String, rangee_core::script_help::Wanted),
    EditorClosed(String),
    NewScript,
    OpenScripts,
    /// The scripts may have changed: the list and the menu are read again.
    ReadScripts,
    /// Photos of the grid were dropped on a folder of the left panel: each
    /// is told by the path of its album and its name.
    PhotosDropped {
        onto: rangee_core::library_db::AlbumTarget,
        photos: Vec<rangee_core::drives::PhotoKey>,
    },
    /// Files were dropped on an album of the left panel.
    FilesDropped {
        album: rangee_core::library_db::AlbumTarget,
        files: Vec<PathBuf>,
    },
    /// Files were dropped on the photos of the place being shown.
    FilesDroppedHere(Vec<PathBuf>),
    /// The dropped files have been looked at and can be imported.
    DroppedRead {
        root: PathBuf,
        result: Result<Vec<rangee_core::import::Batch>, String>,
    },
    /// Puts the image of the selected photo on the clipboard, as the settings
    /// say.
    CopyImage,
    /// Puts the files of the selected photos on the clipboard, as they are.
    CopyFiles,
    /// How images are copied was changed in the settings.
    CopyAsChosen(rangee_core::image_copy::CopyAs),
    /// What images copied that way weigh: the mean, in bytes, and of how many
    /// photos. `round` tells which choice it is of.
    CopyWeighed {
        round: u64,
        mean: Option<(u64, usize)>,
    },
    /// The photo to copy has been decoded.
    ImageToCopy {
        path: PathBuf,
        /// A JPEG; none when the file holds no picture.
        result: Result<Option<Vec<u8>>, String>,
    },
    /// A photo was decoded for the viewer.
    PhotoLoaded {
        path: PathBuf,
        result: Result<gtk::gdk::Texture, String>,
    },
    RebuildMaster,
    AskReset,
    /// Asked twice: all that rangée keeps on this computer goes.
    Reset,
    KeysForgotten(Result<(), String>),
    About,
    /// Asked to quit: confirmed first when a task is still running.
    Quit,
    /// Stops the running tasks, then quits; `resume` keeps those that can
    /// start again for the next launch.
    QuitStopping {
        resume: bool,
    },
    /// Quits, whatever is running.
    QuitNow,
    /// How many photos each row of the grid is to hold.
    ColumnsChosen(i32),
    /// A frame of a film was made its small picture, and kept on the drive.
    FilmPicture {
        album: rangee_core::drives::Folder,
        stem: String,
        jpeg: Vec<u8>,
    },
    /// Plays the film of the viewer, or stops it where it is.
    PlayOrPause,
    /// The grid shows a photo of an album whose small pictures are not in
    /// memory.
    PicturesWanted(rangee_core::drives::Folder),
    /// The small pictures of an album have been read for the `round`-th
    /// filling of the photo grid: each with the stem of its photo.
    SmallPictures {
        round: u64,
        album: rangee_core::drives::Folder,
        pictures: Vec<(String, Vec<u8>)>,
    },
    /// A photo of the grid has been read from its file, `edge` pixels wide
    /// or high at most, to be shown larger than its small picture allows.
    SharpPicture {
        photo: rangee_core::drives::PhotoKey,
        edge: i32,
        result: Result<gtk::gdk::Texture, String>,
    },
    /// Albums of a drive lack small pictures: `photos` of them in all.
    ThumbnailsWanted {
        root: PathBuf,
        albums: Vec<PathBuf>,
        photos: usize,
    },
    /// Albums of a drive were never asked what took their photos.
    CamerasWanted {
        root: PathBuf,
        albums: Vec<String>,
    },
    /// Albums whose faces were looked for before they told of the lenses.
    LensLooksWanted {
        root: PathBuf,
        albums: Vec<String>,
    },
    /// The lens of some photos of an album was said, and their small pictures
    /// made again.
    LensesSaid(rangee_core::drives::Folder),
    /// Asks for the name of a lens these photos were taken with, which no
    /// photo names yet.
    NewLens(Vec<rangee_core::drives::PhotoKey>),
    /// These photos were taken with this lens; `None` for the one the camera
    /// wrote in each.
    SayLens {
        photos: Vec<rangee_core::drives::PhotoKey>,
        lens: Option<SaidLens>,
    },
    /// How far the job of the queue that runs is.
    JobProgress {
        done: usize,
        total: usize,
    },
    /// The job of the queue that ran ended: `Ok(true)` when it went to its
    /// end, `Ok(false)` when it was stopped.
    JobEnded {
        album: Folder,
        job: rangee_core::queue::Job,
        result: Result<bool, String>,
    },
    /// Asked from the menu of an album, about these jobs.
    AlbumWork(
        rangee_core::library_db::AlbumTarget,
        Vec<rangee_core::queue::Job>,
        WorkAsk,
    ),
    /// Asked from the menu of photos about those selected, about these jobs.
    PhotosWork(Vec<rangee_core::queue::Job>, WorkAsk),
    /// What a job had worked out was erased in these folders of a drive;
    /// with `redo` they are to be worked on again.
    Erased {
        folders: Vec<Folder>,
        jobs: Vec<rangee_core::queue::Job>,
        redo: bool,
        result: Result<(), String>,
    },
    /// Asked from the line of an album that waits in the Tasks.
    Queue(QueueAsk),
    /// What is left of an import stopped by quitting has been read again
    /// from its origin.
    ResumeImport {
        root: PathBuf,
        source: PathBuf,
        card: bool,
        moving: bool,
        batches: Vec<rangee_core::import::Batch>,
    },
    /// Whether imports from a card, a phone or a camera start as moves.
    MoveDefaultChanged(bool),
    /// Copy or Move was chosen on the Import page.
    MovingChosen,
    /// The entry chosen in the list of themes, or of languages.
    /// Removes the finished tasks from the drawer.
    ClearTasks,
    /// Empties the log.
    ClearLog,
    ThemeChosen(u32),
    AccentChosen(u32),
    ButtonFaceChosen(u32),
    /// The desktop changed its main colour, or went dark or light.
    ColoursChanged,
    LanguageChosen(u32),
    /// The language of the documentation, by its place in the list.
    ManualLanguageChosen(u32),
    /// A rule of [`crate::settings::OTHER_XMP_RULES`] was chosen, by its
    /// position.
    OtherXmpChosen(u32),
    /// Shows the album last looked at, or the Timeline when it is gone.
    OpenLastAlbum(PathBuf),
    /// Opens a web page in the browser.
    OpenLink(String),

    // From worker threads and dialogs.
    Log(String),
    /// Why something the user asked for was not done.
    NotDone(String),
    /// A line for the status strip as well as the log.
    Notice(String),
    Progress {
        task: u64,
        fraction: f64,
        text: String,
    },
    Finished {
        task: u64,
        summary: String,
        /// Something went wrong that the user should look at.
        failed: bool,
    },
    /// How far the reading of the files of a source is.
    Scanning {
        source: PathBuf,
        done: usize,
        total: usize,
    },
    Scanned {
        source: PathBuf,
        result: Result<Vec<SourceFile>, String>,
    },
    /// The phones and cameras plugged by USB have been looked for.
    Plugged(Result<Vec<rangee_core::device::Plugged>, String>),
    /// One of them was opened and asked what it is.
    DeviceOpened {
        plugged: rangee_core::device::Plugged,
        result: Result<crate::tasks::Opened, String>,
    },
    /// Its picture folders have been listed.
    DeviceListed {
        plugged: rangee_core::device::Plugged,
        result: Result<crate::tasks::Listed, String>,
    },
    /// A folder of the device was ticked or unticked on the Import page.
    DeviceFoldersChanged,
    /// All the folders of the device are to be ticked, unticked or turned
    /// over on the Import page.
    TickFolders(Tick),
    /// The same for the lines to import.
    TickLines(Tick),
    /// How much of the tree of its folders shows was chosen.
    FolderViewChosen(FolderView),
    /// The arrow of a folder of that tree, by its path in the storage, was
    /// pressed: what is under it is hidden, or shown again.
    FolderFolded(String),
    /// How far the reading of when and where its files were taken is.
    DeviceReading {
        round: u64,
        done: usize,
        total: usize,
    },
    /// That reading ended, or was given up for a later one: what it read,
    /// and what stopped it if something did.
    DeviceRead {
        plugged: rangee_core::device::Plugged,
        round: u64,
        read: Vec<SourceFile>,
        error: Option<String>,
    },
    /// The previews of a line of the Import page have been read, each with
    /// the file it comes from, and none for a film; `round` tells which scan
    /// they belong to.
    Previews {
        round: u64,
        line: usize,
        previews: Vec<(std::path::PathBuf, Option<gtk::gdk::Texture>)>,
    },
    /// The camera preview of a photo alone in its circle on the map, asked
    /// when the circles were made for the `round`-th time.
    MapPicture {
        round: u64,
        photo: usize,
        preview: rangee_core::metadata::Thumbnail,
    },
    /// The task that names the places of the drive's photos has ended;
    /// `gave_up` when the service could not be reached.
    PlacesNamed {
        gave_up: bool,
    },
    /// The place of a line of the Import page has a name.
    PlaceNamed {
        round: u64,
        line: usize,
        name: String,
    },
    PlaceServiceChanged(String),
    OnlinePlacesChosen(bool),
    /// A category of the left panel, or a line with lines under it, is to
    /// be folded or unfolded.
    ToggleFold(Fold),
    /// Whether a sound is played, chosen in the settings.
    SoundChosen(crate::settings::Sound, bool),
    /// Whether the bell tells messages of this nature, and after how many
    /// months a copy or a backup is late.
    ToldChosen(crate::bell::Kind, bool),
    LateAfterChosen(u32),
    /// The messages of the website were read, or could not be.
    News(rangee_core::Result<Vec<rangee_core::news::News>>),
    /// The photo challenge was read, or could not be.
    Challenge(rangee_core::Result<rangee_core::photo_challenge::Challenge>),
    /// Whether messages are shown on the desktop too.
    OnDesktopChosen(bool),
    /// The panel about the selected photos was dragged to this width.
    InfoWidthChosen(i32),
    /// The left panel was dragged to this width.
    SidebarWidthChosen(i32),
    /// The thermometer of a working drive: show its health reports.
    ShowDriveHealth(PathBuf),
    /// The thermometer of a memory card: show its health reports.
    ShowCardHealth(PathBuf),
    /// Read every file of a memory card, to tell which cannot be read.
    CheckCardFiles(PathBuf),
    /// Read a whole memory card, which asks for the administrator password.
    CheckWholeCard(PathBuf),
    /// Measure how fast this drive writes and reads.
    TestSpeed(PathBuf),
    /// Measure how fast a memory card is read, or with `writes`, once the
    /// user agreed, also how fast it is written to.
    TestCardSpeed {
        card: PathBuf,
        writes: bool,
    },
    /// Ask whether a test may write on this card.
    AskCardWriting(PathBuf),
    /// It was stopped or it failed, in words.
    SpeedNotTested(PathBuf, String),
    /// A health report of the drive or card `of` was kept in `path`.
    HealthReportSaved {
        of: PathBuf,
        path: PathBuf,
    },
    /// Make a new full health report of a drive.
    HealthReport(PathBuf),
    HealthReportRead {
        root: PathBuf,
        result: Result<String, crate::health::NoReport>,
    },
    /// Time to ask the working drive how it is.
    CheckHealth,
    /// What the working drive says of its health, and what in it is worth
    /// a warning; nothing when the drive does not tell.
    Health {
        root: PathBuf,
        result:
            Result<Option<(rangee_core::health::Health, Vec<rangee_core::health::Worry>)>, String>,
    },
    /// Shows the selected photos side by side.
    Compare,
    /// Asks for the name of a person, or of a group of faces nobody named.
    NamePeople(rangee_core::library_db::FaceSet),
    /// Asks which person the faces of a set are to be merged with.
    MergePeople(rangee_core::library_db::FaceSet),
    /// The name asked for was typed, or the person to merge with chosen.
    PeopleNamed {
        set: rangee_core::library_db::FaceSet,
        name: String,
    },
    /// Sets all the faces of a set aside, or takes them back.
    PeopleAside(rangee_core::library_db::FaceSet, bool),
    /// Gives the name typed on the page of faces to its faces.
    FacesName,
    /// Shows the photos of the person whose faces are shown.
    FacesPhotos,
    /// The faces that may be of the person shown are theirs.
    FacesConfirm,
    /// The selected faces are not of the person shown.
    FacesRefuse,
    /// Sets the selected faces aside, or takes them back.
    FacesAside(bool),
    /// Asks whose faces the selected ones are.
    FacesAskName,
    /// The name asked for these faces was typed.
    FacesNamed {
        faces: Vec<rangee_core::drives::FaceKey>,
        name: String,
    },
    /// The user says a face is not the person it was proposed for.
    FaceRefused {
        face: rangee_core::drives::FaceKey,
        name: String,
    },
    /// Shows the photo of the face the menu was opened on.
    FacesShowPhoto,
    /// Marks the photos of the selected faces to be moved to the trash.
    FacesMarkPhotos,
    /// Small pictures of faces were read, for the `round`-th showing of a
    /// page of faces, or with none for the panel beside the photos.
    FacePicturesLoaded {
        round: Option<u64>,
        pictures: Vec<(
            rangee_core::drives::FaceKey,
            Result<gtk::gdk::Texture, String>,
        )>,
    },
    /// What is said of faces changed on the drive; `go` is where to go
    /// when the page shown is of faces that are no longer together.
    PeopleChanged {
        go: Option<Place>,
    },
    /// Works out all that is missing of the selected photos, or of all
    /// those shown when none is selected.
    Process,
    /// The same for one photo, told by its album and its name.
    ProcessPhoto(rangee_core::drives::Folder, String),
    /// Gives stars to one photo, told by its album and its name, whatever is
    /// selected.
    RatePhoto(rangee_core::drives::Folder, String, u8),
    /// The task that works on chosen photos ended, by itself or stopped.
    Processed {
        stopped: bool,
    },
    /// Asks how to publish the selected photos with this account.
    Publish(u32),
    /// The menu of an album: asks how to publish its photos.
    PublishAlbum(rangee_core::library_db::AlbumTarget, u32),
    /// Asks how to share the selected photos by a link from this account, or
    /// the photos of an album, or how to bring up to date an album shared
    /// already.
    ShareByLink(u32),
    ShareAlbumByLink(rangee_core::library_db::AlbumTarget, u32),
    UpdateSharedAlbum(String),
    ShareByLinkConfirmed(Box<crate::link_window::ToShare>),
    /// An album is shared by its link for the first time.
    AlbumShared(rangee_core::link::SharedAlbum),
    /// Asks what is to change of this one, then what it is to become.
    EditSharedAlbum(String),
    SharedAlbumEdited(Box<crate::edit_window::Edited>),
    /// Asks whether to stop sharing this one.
    StopSharingAlbum(String),
    StopSharingAgreed(Box<(PathBuf, SharedPlace, rangee_core::link::SharedAlbum)>),
    /// The albums that were shared by a link, those of the open drives with
    /// the drive that knows each.
    SharedAlbumsRead {
        open: Vec<PathBuf>,
        albums: Vec<(PathBuf, rangee_core::link::SharedAlbum)>,
        /// Those of other libraries, with where this computer remembers them.
        others: Vec<(PathBuf, rangee_core::link::SharedAlbum)>,
    },
    /// How to publish photos was said: each by its album and its name,
    /// the album of the service they go into, if any, and whether
    /// their raw files go too.
    PublishConfirmed {
        account: u32,
        photos: Vec<rangee_core::drives::PhotoKey>,
        into: Option<rangee_core::publish::Destination>,
        with_raw: bool,
        rights: Option<rangee_core::rights::Rights>,
        marks: Option<rangee_core::marks::Marks>,
        largest: Option<u32>,
        quality: u8,
    },
    /// The publishing of photos ended.
    Published,
    /// Asks what the pages of the selected photos on Commons are to say.
    AskCommons(u32),
    /// What is known of these photos for their pages.
    CommonsTaken(u32, Result<Vec<crate::commons::Known>, String>),
    /// Searches Wikidata or the categories of Commons.
    SearchCommons(crate::commons::Sought, String),
    CommonsFound {
        sought: crate::commons::Sought,
        text: String,
        found: Result<Vec<rangee_core::commons::Found>, String>,
    },
    /// Asks whether the page of this subject on Wikidata shows a picture.
    AskPictured(String),
    Pictured {
        id: String,
        pictured: bool,
    },
    /// Creates a subject in Wikidata for this photo.
    CreateSubject {
        /// The account that creates it.
        account: u32,
        folder: Folder,
        stem: String,
        new: rangee_core::commons::NewSubject,
    },
    SubjectCreated {
        folder: Folder,
        stem: String,
        created: Result<rangee_core::commons::Found, String>,
    },
    /// Asks whether nobody uses these titles on Commons yet.
    CheckCommonsTitles(Vec<String>),
    CommonsTitle {
        title: String,
        free: Result<bool, String>,
    },
    ShareOnCommons {
        account: u32,
        pages: Vec<rangee_core::commons::Page>,
    },
    /// The window is closed, with the pages something was typed in.
    CommonsClosed(Vec<rangee_core::commons::Page>),
    /// The photo of this page is on Commons.
    OnCommons {
        folder: Folder,
        stem: String,
    },
    ConnectCommons,
    /// The page where the user is to say yes, or why there is none.
    CommonsAsks(Result<String, String>),
    /// The account, or nothing when the user said no there.
    CommonsConnected(Result<Option<Connected>, String>),
    /// Whether photos go to Commons, and not to its test site.
    CommonsLive(bool),
    CommonsLicence(rangee_core::commons::Licence),
    /// The name the shared photos give as their author.
    AuthorTyped(String),
    /// Photos are not shared: why nothing can be written on them.
    NotMarked(String),
    /// The name photos were just shared with.
    AuthorUsed(String),
    /// The largest size proposed on a service, by its name.
    LargestOn(&'static str, Option<u32>),
    /// The quality of the copies shared on a service, by its name.
    QualityOn(&'static str, u8),
    /// The marks proposed on a service, by its name.
    MarksOn(&'static str, crate::rights::Asked),
    /// The licence proposed on a service, by its name.
    LicenceOn(&'static str, Option<rangee_core::rights::Licence>),
    /// Whether the user takes photos for WikiPortraits.
    ForWikiPortraits(bool),
    /// The languages a model writes the texts for Commons in, by their codes.
    CommonsLanguages(Vec<&'static str>),
    /// Whether a model proposes the fields of Commons for the photos of this
    /// album.
    AlbumForCommons {
        album: String,
        said: bool,
    },
    /// Asks what to post of the selected photos on Pixelfed.
    AskPost(u32),
    /// What the server of an account takes.
    PostLimits {
        account: u32,
        limits: Result<rangee_core::pixelfed::Limits, String>,
    },
    /// The language posts are to be in, one of `settings::TEXT_LANGUAGES`.
    PostLanguage(&'static str),
    /// The model that writes: posts, translations, and where keywords go.
    PostModelChosen(String),
    ScriptModelChosen(String),
    /// The user does not wait for the model that writes a post any longer.
    StopWritingPost,
    /// The model is to write another text of the post.
    WritePostAgain,
    /// The post of the window is to be in this language, one of
    /// `settings::TEXT_LANGUAGES`.
    PostWrittenIn(&'static str),
    /// What took a photo of the window that asks what to post.
    PostCamera {
        folder: Folder,
        stem: String,
        camera: rangee_core::pixelfed::Camera,
    },
    /// The user looks for a place to show with the post.
    FindPostPlace(String),
    /// The places the server of an account found, with where the photos were
    /// taken when it is not the user who looked for it.
    PostPlaces {
        account: u32,
        found: Result<Vec<rangee_core::pixelfed::Spot>, String>,
        taken_at: Option<rangee_core::places::PlaceName>,
    },
    /// What the model wrote for the window that asks what to post.
    PostWritten(Result<PostTexts, String>),
    /// What to post, or nothing when the window was closed.
    PostDecided(Option<Box<rangee_core::pixelfed::Post>>),
    /// The server of this address is to know the user's account.
    ConnectPixelfed(String),
    /// The page of the server where the user is to say yes, or why there is
    /// none.
    PixelfedAsks(Result<String, String>),
    /// The account, or nothing when the user said no there.
    PixelfedConnected(Result<Option<Connected>, String>),
    /// The user no longer waits for a server where they were to say yes.
    StopConnecting,
    /// The window that asks about an account to add, of this kind when it is
    /// known already, or about one to change.
    AddAccount(Then),
    EditAccount(u32),
    /// What was typed there, to be kept.
    AccountTyped(Box<Typed>),
    /// The keyring holds its keys or its password; not `saved` for an SSH key
    /// that nothing protects.
    AccountSecretSaved {
        id: u32,
        saved: bool,
    },
    /// Why it does not.
    AccountNotKept(String),
    /// Opens the window that writes all accounts in a file.
    ExportAccounts,
    /// Asks for such a file, then opens the window that reads it.
    ImportAccounts,
    /// Adds these accounts, or puts them in place of those they double.
    TakeAccounts(Vec<Carried>),
    /// Takes an account off the list, which is asked first.
    RemoveAccount(u32),
    /// The keyring holds nothing more of it.
    AccountForgotten(u32),
    /// Goes to an account in its list.
    ShowAccount(u32),
    /// Tells again what uses each account.
    ReadAccounts,
    /// Opens the window of the music of the slideshows.
    ShowMusic,
    /// Downloads these pieces, whose licences were accepted.
    DownloadMusic(Vec<Piece>),
    /// That is over, whatever came of it.
    MusicDownloaded,
    /// Goes that many steps further in “Getting started”, or back.
    MoveGettingStarted(i32),
    LookAtOllama,
    /// What was seen of Ollama at `address`.
    OllamaSeen {
        address: String,
        seen: crate::ollama_steps::Seen,
    },
    InstallOllama,
    StartOllama,
    /// That is over, whatever came of it.
    OllamaReadied,
    /// Downloads this model, or uses it when it is there.
    ModelPressed(String),
    /// Its download is over; `whole` when the model is there.
    ModelDownloaded {
        model: String,
        whole: bool,
    },
    /// Downloads the detailed map, in place of the rough one.
    DownloadDetailedMap,
    /// That is over, whatever came of it.
    DetailedMapDownloaded,
    DeleteDetailedMap,
    /// Opens the window of what the storages cost.
    ShowCosts,
    /// Asks the companies what the storages cost.
    ReadCosts,
    /// What they told, or why one did not.
    CostsRead(Result<Vec<Cost>, String>),
    /// Opens the window that adds a backup.
    AddBackup,
    /// The same, for this account: its passphrase is asked.
    BackUpTo(u32),
    /// The backups go to this account too from now on, locked with this
    /// passphrase.
    AddStorage {
        account: u32,
        /// Of a server.
        folder: String,
        passphrase: String,
    },
    /// The storages of the settings: one more like this one, whether the
    /// backups go there, and one to take off, which is asked first.
    DuplicateStorage(u32),
    /// Whether another container fills the storage the fields are about.
    FilledByAnother(bool),
    RemoveStorage(u32),
    /// The keyring holds nothing more of this storage.
    StorageForgotten(u32),
    /// The passphrase typed in the settings is to open the backup, or begin
    /// it.
    BackupPassphraseTyped(String),
    /// Whether the keyring holds the passphrase, as just learnt from it.
    BackupPassphraseSaved(u32, bool),
    /// Looks at which photos a storage holds, and up to `again` times more
    /// later until it holds them all.
    CheckStorage {
        id: u32,
        again: u8,
    },
    StorageChecked {
        storage: Storage,
        held: Checked,
        /// What is left there of the room the user said there is.
        left: Option<RoomLeft>,
        again: u8,
    },
    /// What to say in the settings of the passphrase.
    BackupPassphraseSaid(u32, String),
    /// Removes the passphrase from the keyring, once asked.
    ForgetBackup,
    /// How the storage the settings show keeps the photos.
    StorageClassChosen(StorageClass),
    /// The folder of the server that is to hold the backup, as typed.
    StorageFolder(String),
    /// What a GiB costs for a month in the storage of the fields, as typed.
    StoragePrice(String),
    /// Sends what is new to a storage, or to all those that receive the
    /// backups.
    BackUp(Option<u32>),
    /// These backups were not done, for the storage as it was before: it
    /// holds newer words of albums, sent from another drive.
    BackupWaits {
        storage: Storage,
        backup: ToBackUp,
        newer: Vec<NewerThere>,
    },
    /// Syncs with the drive at `there`, then does backups.
    SyncThenBackUp {
        there: PathBuf,
        backups: Vec<ToBackUp>,
    },
    /// Does backups, those that waited for an answer or a sync.
    BackUpThese(Vec<ToBackUp>),
    /// The same, although they do not all fit.
    BackUpAnyway(Vec<ToBackUp>),
    /// Sends one album to a storage now, and from now on.
    BackUpAlbum {
        storage: u32,
        album: String,
    },
    /// Whether an album goes to a storage; `None` for as the others do there.
    /// Without a name, the photos filed by day.
    AlbumBackup {
        storage: u32,
        album: Option<String>,
        send: Option<bool>,
    },
    /// Whether the albums nothing is said of go to the storage of the fields.
    AlbumsByDefault(bool),
    /// The settings of a storage are to be shown.
    ShowStorage(u32),
    /// Pictures of the albums shared from this connection.
    SharedCovers(u32, Result<Vec<Thumbnail>, String>),
    /// The albums of the `open` drives, for their page.
    AlbumsSummed {
        open: Vec<PathBuf>,
        albums: Result<Summed, String>,
    },
    /// A copy of the drive at `main` was read again.
    CopySeen {
        main: PathBuf,
        copy: PathBuf,
        seen: Result<Seen, String>,
    },
    /// The sync of a copy is over, whatever came of it.
    CopyAtRest(PathBuf),
    /// Whether an album is to be on a copy; `None` for as the others there.
    /// Without a name, the photos filed by day.
    AlbumCopy {
        copy: PathBuf,
        album: Option<String>,
        said: Option<bool>,
    },
    /// The same, once it was agreed that it is deleted from there.
    AlbumCopyAgreed {
        copy: PathBuf,
        album: Option<String>,
        said: Option<bool>,
    },
    /// Nothing was changed of an album after all: what is chosen is to be
    /// shown again.
    AlbumAsBefore(Option<String>),
    /// The settings, at this tab, section or page.
    ShowSettings(&'static str),
    /// The documentation, at this heading.
    ShowManual(String),
    AskInAddressBarChosen(bool),
    /// An AI assistant of the user may do this, or no longer.
    AssistantMay(crate::settings::Assistant, bool),
    /// What a model made of the sentence typed in the address bar.
    Asked(Result<Reply, String>),
    /// Opens the window that tells where a copy of a photo comes from, by
    /// its watermark.
    AskCopy,
    /// Asks which file is the copy.
    ChooseCopy,
    /// Looks for the photo of this copy. `None` when what was dropped or
    /// pasted is no picture.
    CopyGiven(Option<crate::copy_window::Copy>),
    /// What was found in the library for this copy.
    CopyTraced {
        root: PathBuf,
        told: Result<rangee_core::traced::Search, String>,
    },
    /// Goes to the album of a photo, and selects the photo there.
    ShowInAlbum {
        folder: String,
        stem: String,
    },
    /// Whether photos shared on Wikimedia Commons are to hide a code.
    HiddenOnCommons(bool),
    /// Opens the window that shows the photos of a backup.
    BrowseBackup(u32),
    BrowserClosed(u32),
    /// Puts photos of a backup back in their albums: their names, by folder
    /// of the backup.
    BringBack {
        storage: u32,
        look: std::sync::Arc<rangee_core::backup::look::Look>,
        photos: std::collections::BTreeMap<String, Vec<String>>,
    },
    /// Bringing photos back from this storage ended, with what is said of it.
    BackInAlbums(u32, String),
    /// Asks what to restore from a storage, and where to.
    Restore(u32),
    /// Looks at a backup a storage holds: the one of this list, or the last.
    LookAtList(u32, Option<Day>),
    ListLookedAt(u32, Result<Looked, String>),
    ChooseRestoreFolder,
    RestoreFolderChosen(PathBuf),
    RestoreFolderSeen(PathBuf, Result<Room, String>),
    RestoreChosen {
        storage: u32,
        list: Day,
        /// `None` for the whole backup.
        folders: Option<BTreeSet<String>>,
        to: PathBuf,
    },
    /// A restore ended; `None` when it did not reach its end.
    Restored(Option<Restored>),
    /// The pictures of the photos each storage holds, by its name.
    OnlineCovers(Vec<(String, Vec<Thumbnail>)>),
    /// A backup to a storage ended.
    BackedUp {
        storage: Storage,
        /// Of which library, and when, if all that was to go there went.
        whole: Option<(String, String)>,
        /// The user stopped it.
        stopped: bool,
        /// All of it, or some files, could not be sent.
        failed: bool,
    },
    /// Asks for the albums of this account of Immich.
    AskImmichAlbums(u32),
    /// The albums an account of Immich holds, or why it did not tell.
    ImmichAlbums {
        account: u32,
        albums: Result<Vec<rangee_core::immich::HeldAlbum>, String>,
    },
    /// What an account of Immich holds, for the home page, or why it did not
    /// tell.
    ImmichGlanced {
        account: u32,
        held: Result<rangee_core::immich::Held, String>,
    },
    /// Where Ollama answers, as typed in the settings.
    DescribeAddressChanged(String),
    /// Asks Ollama again which models it holds.
    ListDescribeModels,
    /// The models that can describe photos held by Ollama at `address`,
    /// or why they could not be listed.
    DescribeModelsListed {
        address: String,
        result: Result<rangee_core::describe::Installed, String>,
    },
    DescribeModelChosen(String),
    /// Which models rangée may ask, from now on.
    AiChosen(crate::settings::Ai),
    /// Whether raw files go to Immich with their pictures, unless said
    /// otherwise when sharing.
    RawToImmichChosen(bool),
    /// How freely a model writes a text again.
    RewriteTemperature(f64),
    /// The language captions are written in, one of `settings::IN_ENGLISH`.
    DescribeLanguageChosen(&'static str),
    /// Whether photos are described without being asked after an import.
    AtImportChosen(rangee_core::queue::Job, bool),
    /// A photo of those compared was decoded, for the `round`-th showing.
    CompareLoaded {
        round: u64,
        path: PathBuf,
        result: Result<gtk::gdk::Texture, String>,
    },
    /// Makes one of the photos compared, told by its place, the one the
    /// keys act on.
    CompareChoose(usize),
    /// Shows one of the photos compared, told by its place, alone on the
    /// whole screen; leaving it comes back to the comparison.
    CompareAlone(usize),
    /// Goes back from the photos compared to the list.
    CloseCompare,
    /// Whether the photos that look alike are shown side by side, framed.
    GroupAlikeChosen(bool),
    /// The albums of the left panel are to be in this order.
    AlbumOrderChosen(crate::album_order::AlbumOrder),
    /// The dates, in the left panel and on the timeline, are to be the latest
    /// first, or the oldest.
    DatesOrderChosen(bool),
    /// Whether the albums that are only on other drives are to be listed.
    ShowAlbumsAway(bool),
    /// The albums of a connected drive were remembered on this computer.
    AlbumsRemembered,
    /// What the drives that are not the active one hold.
    FilesElsewhere(rangee_core::elsewhere::FilesElsewhere),
    /// Where the drives were that a connected one told of.
    DrivesLearnt(Vec<PathBuf>),
    /// What a search, as it was typed, found on the other drives.
    FoundElsewhere {
        text: String,
        found: Vec<rangee_core::elsewhere::FoundElsewhere>,
    },
    /// The albums the active drive, at `root`, does not hold, and how far
    /// those it holds follow the 3-2-1 rule.
    AlbumsAway {
        root: Option<PathBuf>,
        away: Vec<rangee_core::album_memory::AlbumAway>,
        safety: HashMap<String, rangee_core::tally::Safety>,
        reaches: crate::album_places::Reaches,
    },
    /// An album of an open drive is to be on this copy of it too, or one of
    /// this copy on the open drive: both are synced.
    CopyAlbumWith {
        drive: PathBuf,
        album: String,
    },
    /// The user agreed: the album leaves the active drive only, once each
    /// photo was read again on `drive`, which holds it too.
    DeleteAlbumHere {
        drive: PathBuf,
        album: String,
    },
    /// These drives are to be forgotten as holding an album; `leaves` when it
    /// is then no longer listed.
    ForgetAlbum {
        album: String,
        holders: Vec<rangee_core::album_memory::Holder>,
        leaves: bool,
    },
    ForgetAgreed(Vec<rangee_core::album_memory::Holder>),
    /// The drive at `root` is to be worked on, and its album to be opened.
    OpenAlbumOn {
        root: PathBuf,
        album: String,
    },
    /// The timeline is to show the photos taken around then.
    GoToTime(chrono::NaiveDateTime),
    /// Whether photos, videos or both are listed.
    KindsChosen(Kinds),
    /// Which photos of the page are shown.
    FilterChosen(Filter),
    /// How what was measured of a photo is drawn over it.
    ShownQualityChosen(ShownQuality),
    /// How much photos that look alike may differ, in percent.
    AlikeDifferenceChosen(u32),
    /// Selects the photos of the page that are of a group of photos that
    /// look alike, told by its first photo.
    SelectAlike(rangee_core::drives::PhotoKey),
    /// An import ended with every file on the drive, in these albums,
    /// told by their place on it.
    ImportDone {
        task: u64,
        albums: Vec<String>,
        /// The photos that came, each by its album and its name.
        photos: Vec<rangee_core::drives::PhotoKey>,
    },
    /// Whether photos without a position borrow one when importing.
    BorrowPositionsChosen(bool),
    /// How many minutes apart, at most, a photo may borrow a position.
    BorrowMinutesChosen(u32),
    /// The cross of the album tag of a line of the Import page was clicked.
    UnassignAlbum(usize),
    /// The pointer, button held and brush idle, is this far down the table
    /// of lines of the Import page; `begins_at` is how far across it was
    /// pressed, when this is the press.
    SelectStroke {
        begins_at: Option<f64>,
        down: f64,
    },
    /// The column of the previews on the Import page is this wide.
    PreviewRoom(i32),
    /// Ctrl+I: shows the panel about the selected photo, or hides it.
    ToggleInfo,
    /// The button of that panel was pressed in or out.
    ShowInfo(bool),
    /// What the camera wrote in the file at `path` has been read.
    PhotoInfo {
        /// Which filling of the panel asked for it.
        round: u64,
        /// One for each selected photo.
        result: Result<Vec<rangee_core::metadata::Details>, String>,
        /// When a single photo is selected: every field of its EXIF
        /// block, by name.
        fields: Vec<(String, String)>,
    },
    /// How wide the photo grid is.
    GridRoom(i32),
    /// The photo grid was scrolled.
    GridScrolled,
    /// The album name of the Import page's brush was edited.
    AlbumNameTyped,
    /// The album brush passed over the Import page's lines, this far down
    /// their table.
    PaintAlbum(f64),
    /// A second has passed: the times of the running tasks are due.
    TaskClock,
    /// The kinds of files to import were chosen.
    ImportTakes(Takes),
    /// The order of the Import page's lines was chosen: by place, or by date.
    ImportOrderChosen {
        by_place: bool,
    },
    /// What the home page shows of a drive or a card has been read.
    Glanced {
        root: PathBuf,
        /// Which round of reading this answers; older rounds are stale.
        round: u64,
        result: Result<Glance, String>,
    },
    /// A section of the panel about photos was folded or opened.
    InfoSectionFolded(&'static str, bool),
    /// What all the drives hold was counted, in answer to the question of
    /// this number, and what the open ones hold.
    Tallied {
        question: u64,
        tally: Tally,
        counts: Option<Counts>,
        /// How many photos of the open drives each storage lacks, by its
        /// number, of those something was sent to from this computer.
        to_back_up: HashMap<u32, usize>,
    },
    /// The photos that wait to be thrown away, for the numbers just told;
    /// `None` when they could not be read.
    WaitingSeen {
        question: u64,
        waiting: Option<Waiting>,
    },
    /// Opens the left panel on one of its categories.
    ShowSection(Section),
    /// Tells how the photos follow the 3-2-1 rule.
    ShowRule,
    /// Tells what takes the room of the drives.
    ShowRoom,
    /// Says that a drive is kept somewhere else than the others, or no
    /// longer is.
    KeptElsewhere(PathBuf),
    /// Locks a drive, or unlocks it.
    LockDrive(PathBuf),
    /// A copy is to be made of an open drive: asks which one, if there are
    /// several.
    MakeCopy,
    /// Asks which empty folder becomes a copy of this drive.
    MakeCopyOf(PathBuf),
    /// An empty folder was picked for the copy: asks what goes there.
    CopyFolderChosen {
        here: PathBuf,
        there: PathBuf,
    },
    /// What the copy to be made at `there` can hold.
    AlbumsToHold {
        here: PathBuf,
        there: PathBuf,
        result: Result<ToHold, String>,
    },
    /// Makes the copy, and fills it with `everything`; else the albums are to
    /// be chosen first.
    CopyAgreed {
        here: PathBuf,
        there: PathBuf,
        everything: bool,
    },
    /// The settings of a copy are to be shown, on their page or from anywhere.
    ShowCopy(PathBuf),
    /// Whether the albums nothing is said of are to be on a copy.
    CopyByDefault(PathBuf, bool),
    /// The same, once it is known whether those it holds are kept.
    CopyByDefaultAgreed {
        copy: PathBuf,
        by_default: bool,
        keep: bool,
    },
    /// The settings of the copies are to be shown as they are.
    CopiesAsBefore,
    /// Whether an open drive is to keep all the albums.
    KeepAll {
        drive: PathBuf,
        all: bool,
    },
    /// That was written on it, or could not be.
    KeepsAllSaid,
    /// Syncs every copy that is ticked and connected, one after the other,
    /// then sends what is new to every storage that is ticked.
    BackUpEverything,
    /// Tells what was to leave a drive and stays there, with why.
    StaysOnDrive {
        drive: PathBuf,
        stays: Vec<String>,
    },
    /// Syncs the active working drive with another copy of its library.
    SyncCopy(PathBuf),
    /// Reads every photo of a copy again.
    CheckCopy(PathBuf),
    /// That is over, whatever was found.
    CopyChecked(PathBuf),
    /// Syncs with a copy, then works on that copy.
    SyncThenSwitch(PathBuf),
    /// Works on another drive, whatever differs from the one worked on.
    SwitchNow(PathBuf),
    /// The active drive stays the one it is.
    SwitchDeclined,
    /// The sync that was to come before the switch went to its end.
    SyncedToSwitch {
        from: PathBuf,
        to: PathBuf,
    },
    /// Looks at the albums of another library, to bring its photos to the
    /// active working drive.
    BringFrom(PathBuf),
    /// What a library holds that the active working drive lacks.
    OtherLookedAt {
        here: PathBuf,
        there: PathBuf,
        result: Result<Vec<OtherAlbum>, String>,
    },
    /// The albums to bring were chosen.
    BringChosen {
        here: PathBuf,
        there: PathBuf,
        albums: Vec<OtherAlbum>,
    },
    /// No album to bring has the name of another one any more, but those to
    /// merge.
    NamesSettled {
        here: PathBuf,
        there: PathBuf,
        settled: Settled,
    },
    /// Albums were merged on the drive `here`: what becomes of those of the
    /// drive `there` is asked, and answered through `answer`.
    AskAfterMerge {
        here: PathBuf,
        there: PathBuf,
        albums: Vec<String>,
        answer: std::sync::mpsc::Sender<AfterMerge>,
    },
    /// Photos of another drive are all on the active one: whether to move
    /// them to the trash there is asked, and answered through `answer`. The
    /// task that brought them waits for it.
    AskTrashThere {
        photos: usize,
        there: PathBuf,
        answer: std::sync::mpsc::Sender<bool>,
    },
    /// How many photos of another library are to bring to the active working
    /// drive, for its card.
    CountedToBring {
        root: PathBuf,
        /// Which round of reading this answers; older rounds are stale.
        round: u64,
        result: Result<(usize, usize), String>,
    },
    /// Looks at the trashes of another library, to empty it for the next
    /// trip.
    EmptyForTrip(PathBuf),
    /// What emptying them would delete, and how many photos are not in a
    /// trash there.
    TrashesLookedAt {
        here: PathBuf,
        there: PathBuf,
        result: Result<(Emptying, usize), String>,
    },
    /// The user asked to empty them, with what was thrown away or not.
    EmptyChosen {
        here: PathBuf,
        there: PathBuf,
        thrown_away: bool,
        bytes: u64,
    },
    /// What differs between the active working drive and another copy.
    Compared {
        root: PathBuf,
        /// Which round of reading this answers; older rounds are stale.
        round: u64,
        result: Result<Compared, String>,
    },
    LibraryChanged,
    /// Files may have left the origin: an import with deletion has ended.
    SourceChanged,
    /// An import has ended and left every file at the origin: only what the
    /// drive holds of them has changed.
    SourceImported,
}

pub fn post(sender: &Sender<Message>, message: Message) {
    // The queue is unbounded, so this never waits. It only fails once the
    // window is gone, when there is nobody left to tell.
    let _ = sender.send_blocking(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_are_all_ticked_all_unticked_or_turned_over() {
        assert_eq!([Tick::All.of(false), Tick::All.of(true)], [true, true]);
        assert_eq!([Tick::None.of(false), Tick::None.of(true)], [false, false]);
        assert_eq!(
            [Tick::Invert.of(false), Tick::Invert.of(true)],
            [true, false]
        );
    }
}
