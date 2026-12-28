//! The window: a header shaped like a browser's, a left panel, the page of
//! the current place, and a drawer for tasks and the log.

use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, gdk_pixbuf, gio, glib};
use rangee_core::device::{
    DeviceFile, PictureFolder, Plugged, Usb, Who, described, is_screenshots,
};
use rangee_core::disk::DiskKind;
use rangee_core::filter::{Filter, Told, one_case};
use rangee_core::folder_db::{FolderDb, PositionOrigin, SaidOfFace};
use rangee_core::glance::Glance;
use rangee_core::groups::{ShootingGroup, borrow_positions, group_by_event};
use rangee_core::health::{Health, Worry};
use rangee_core::identity::Identity;
use rangee_core::image_copy::{CopyAs, Metadata};
use rangee_core::import::Batch;
use rangee_core::kept_albums::KeptAlbums;
use rangee_core::keyword_tree::{self, Branch, KeywordTree};
use rangee_core::lens_check::{Doubt, KnownLens, Reason};
use rangee_core::library_db::{
    AlbumInfo, AlbumTarget, FaceKey, FaceSet, Library, People, PhotoRow, PositionChoice,
    Whereabouts,
};
use rangee_core::metadata::{Details, Thumbnail};
use rangee_core::names::validate_album_name;
use rangee_core::places::{ATTRIBUTION, PlaceKey, parse_position};
use rangee_core::publish::{Destination, Files, Published};
use rangee_core::queue::{self, Job, Queue};
use rangee_core::scan::{DCIM, Kind, SourceFile};
use rangee_core::search::{Search, Term};
use rangee_core::tally::Tally;
use rangee_core::thumbs::{make_thumbnail, thumbnail_of_pixels};
use rangee_core::xmp::{Annotations, Label, MOST_STARS, SaidLens};

use crate::albums_page::{self, AlbumsPage, Keeper, Summed};
use crate::backup_status::{self, Running, Standing, Underway};
use crate::bell::{self, Bell};
use crate::best_pictures::{BestPhoto, best_pictures, small_texture};
use crate::bring_window;
use crate::button_face::{self, FACES};
use crate::copies_setup;
use crate::cost;
use crate::dashboard::{self, Dashboard};
use crate::empty_window;
use crate::face_fields::FaceFields;
use crate::filter_panel::{Branching, FilterPanel, Offered};
use crate::hold_window;
use crate::immich_window::ImmichWindow;
use crate::kept;
use crate::keyword_cloud::{self, KeywordCloud};
use crate::keywords;
use crate::level_icons;
use crate::local_copies::{Copies, LocalCopy};
use crate::manual::ManualWindow;
use crate::map::MapPage;
use crate::memories::{self, MemoriesPage, Remembered};
use crate::message::{
    Compared, Decision, FolderView, Message, QueueAsk, Tick, Waiting, WorkAsk, post,
};
use crate::navigation::History;
use crate::online_backup::{self, Checked};
use crate::opening::{self, Opening};
use crate::page_info::{Candidate, Page, Shown, best};
use crate::pixelfed;
use crate::place::{Fold, Place, Section, branch_name, country_label, group_name};
use crate::rating::{self, Giver};
use crate::read_ahead::ReadAhead;
use crate::reminders::{self, DELAYS};
use crate::reset;
use crate::restore_window::{self, RestoreWindow};
use crate::resume::{self, Unfinished};
use crate::settings::{
    self, Ai, COPY_SIZES, IN_ENGLISH, Kinds, LANGUAGES, MAX_BORROW_MINUTES, OpenWith, Settings,
    ShownQuality, Sound, Storage, TEXT_LANGUAGES, THEMES, THUMB_WIDTHS, WhyUnfinished,
    language_code,
};
use crate::tasks::{self, SaidToCopy};
use rangee_core::memories::{Memory, Subject};

const BOOKMARKS_FILE: &str = "bookmarks";
/// What is folded in the left panel, kept on each drive.
const PANEL_FILE: &str = "panel";
const MAX_SUGGESTIONS: usize = 12;
/// Built into the program so that it needs no installation.
const LOGO: &[u8] = include_bytes!("../../rangee.svg");
/// The same logo with photos dropping into its folder, shown once when the
/// home page first opens. It ends as the still logo.
const LOGO_ANIMATED: &[u8] = include_bytes!("../data/rangee-animated.svg");
/// The background colour the logo is drawn with in its file.
const LOGO_BACKGROUND: &str = "#c83771";
const LOGO_SIZE: i32 = 96;
const HOME_WIDTH: i32 = 1720;
/// Between the cards of the home page.
const CARD_GAP: u32 = 20;
/// Above the numbers of the home page, and above its cards.
const HOME_PART_MARGIN: i32 = 10;
/// Side of one of the four previews of a drive or a card, in pixels.
const TILE_SIZE: i32 = 112;
const TILE_GAP: i32 = 4;
/// Size of the icon that tells what kind of drive a home page item is.
const DRIVE_ICON_SIZE: i32 = 46;
/// On the Import page: how many photos stand for a line at most, and their size.
const PREVIEWS: usize = 16;
/// How many of those can be films.
const MAX_FILM_PREVIEWS: usize = 4;

/// From how many photos annotated at once the tasks show the writing.
const ANNOTATING_SHOWN_FROM: usize = 20;
const MAX_ALBUM_CHOICES: usize = 8;
const PREVIEW_SIZE: i32 = 64;
/// The room kept for the previews of a line however narrow the window.
const MIN_PREVIEWS: i32 = 3;
const CARD_PADDING: i32 = 10;
/// Longest line of text under the previews, so that a long path does not
/// widen its card.
const CARD_TEXT_WIDTH: i32 = 26;
const MAX_CARDS_PER_ROW: u32 = 5;
/// Side of the pie that shows how full a drive is.
const PIE_SIZE: i32 = 14;
const SOURCE_CODE: &str = "https://github.com/benjaminbellamy/rangee";
const LICENCE: &str = "https://www.gnu.org/licenses/gpl-3.0.html#license-text";
/// Rows of pixels dropped where a preview meets its black bars: the bars
/// bleed into the picture there.
const BAR_BLEED: i32 = 2;

/// What the stock style does not provide.
/// The style giving a photo its room in the grid: `width` pixels of the
/// application, and the height of a picture three wide for two high.
/// The space between two photos of the grid: each cell leaves it on its
/// right and below.
const CELL_GAP: i32 = 1;
/// The most photos a row of the grid holds.
const MAX_COLUMNS: i32 = 24;
/// How wide the window opens.
const OPENING_WIDTH: i32 = 1600;

/// How many photos a row of the grid holds.
fn grid_columns(room: i32, wanted: i32) -> i32 {
    if wanted >= *THUMB_WIDTHS.end() {
        return 1;
    }
    (room / (wanted + CELL_GAP)).clamp(1, MAX_COLUMNS)
}

/// The photo the top row of the grid starts with, when the grid is
/// scrolled `scrolled` down out of `height`, both in pixels.
fn first_shown(scrolled: f64, height: f64, photos: u32, columns: u32) -> u32 {
    if photos == 0 || height <= 0.0 {
        return 0;
    }
    let rows = photos.div_ceil(columns);
    let row = (scrolled / height * f64::from(rows)) as u32;
    (row * columns).min(photos - 1)
}

/// The day a photo was taken, as `2026-06-22`.
fn day_of(photo: &PhotoRow) -> &str {
    photo.taken_at.get(..10).unwrap_or(&photo.taken_at)
}

/// The photos of the timeline: the first of each day is told its day.
fn with_days(photos: Vec<PhotoRow>) -> Vec<ListedPhoto> {
    let mut listed: Vec<ListedPhoto> = photos
        .into_iter()
        .map(|photo| ListedPhoto {
            photo,
            offer: None,
            day: None,
            alike: None,
        })
        .collect();
    tell_days(&mut listed);
    listed
}

/// Tells the first photo of each day its day, and the others nothing.
fn tell_days(listed: &mut [ListedPhoto]) {
    let mut before: Option<String> = None;
    for photo in listed {
        let day = day_of(&photo.photo).to_string();
        let new_day = before.as_ref() != Some(&day);
        photo.day = new_day.then(|| day.clone());
        before = Some(day);
    }
}

/// How wide photos are shown in a grid `room` wide when `wanted` is asked
/// for: as many columns as fit at that width, then a little wider so that
/// they fill the row and leave no gap but their padding.
fn fitted_thumb_width(room: i32, wanted: i32) -> i32 {
    let columns = grid_columns(room, wanted);
    // Before the grid is laid out, its width is not known.
    if room <= 0 {
        return wanted;
    }
    (room / columns - CELL_GAP).max(1)
}

/// The size of the photos of the grid: three wide for two high, but no
/// higher than the `tall` pixels the grid shows at once.
fn thumb_rules(width: i32, tall: i32) -> String {
    format!(
        ".thumb {{ min-width: {width}px; min-height: {}px; }}",
        (width * 2 / 3).min(tall)
    )
}

/// How much wider each step of the slider makes the photos of the grid.
const THUMB_STEP: f64 = 1.2;

/// How far along the slider the width of a photo is, in steps.
fn thumb_steps(width: i32) -> f64 {
    (f64::from(width) / f64::from(*THUMB_WIDTHS.start())).log(THUMB_STEP)
}

/// How wide photos are asked to be, `steps` along the slider.
fn thumb_width_at(steps: f64) -> i32 {
    let width = f64::from(*THUMB_WIDTHS.start()) * THUMB_STEP.powf(steps);
    (width.round() as i32).clamp(*THUMB_WIDTHS.start(), *THUMB_WIDTHS.end())
}

/// The longer side the photos of the grid are read at from their files, to
/// be shown `width` pixels of the screen wide; `None` when their small
/// pictures do. In large steps: the window being resized does not have
/// them read over and over.
fn sharp_edge(width: f64) -> Option<i32> {
    let small = f64::from(rangee_core::thumbs::EDGE);
    (width > small * 1.5).then(|| ((width / small).ceil() * small) as i32)
}

/// The places of the grid in view, then those of the row after and of the
/// row before. The grid shows `page` pixels of its `height`, from
/// `scrolled` down.
fn places_in_view(scrolled: f64, page: f64, height: f64, places: u32, columns: u32) -> Vec<u32> {
    if places == 0 || height <= 0.0 {
        return Vec::new();
    }
    let rows = places.div_ceil(columns);
    let row = height / f64::from(rows);
    let first = ((scrolled / row) as u32).min(rows - 1);
    let end = (((scrolled + page) / row).ceil() as u32).clamp(first + 1, rows);
    (first..end)
        .chain((end < rows).then_some(end))
        .chain(first.checked_sub(1))
        .flat_map(|row| row * columns..((row + 1) * columns).min(places))
        .collect()
}

/// Whether what is listed as a photo is a video.
fn is_video(photo: &PhotoRow) -> bool {
    photo
        .formats
        .split('+')
        .any(|format| rangee_core::film::FILM_EXTENSIONS.contains(&format))
}

/// How many photos and videos are listed, in words: videos are only told
/// when there are some, and photos when there are some or nothing else.
/// Those left out of the list are told as hidden.
fn listed_contents(photos: u32, videos: u32, shown: Kinds) -> String {
    let mut parts = Vec::new();
    if photos > 0 || videos == 0 {
        parts.push(format!(
            "{photos} {}",
            if photos == 0 || shown.show(false) {
                ngettext("photo", "photos", photos)
            } else {
                ngettext("photo hidden", "photos hidden", photos)
            }
        ));
    }
    if videos > 0 {
        parts.push(format!(
            "{videos} {}",
            if shown.show(true) {
                ngettext("video", "videos", videos)
            } else {
                ngettext("video hidden", "videos hidden", videos)
            }
        ));
    }
    parts.join(", ")
}

/// What a day of the Import page holds, in words: its videos are only
/// told when it has some.
fn day_contents(photos: u32, films: u32, others: u32) -> String {
    let mut parts = vec![format!("{photos} {}", ngettext("photo", "photos", photos))];
    if films > 0 {
        parts.push(format!("{films} {}", ngettext("video", "videos", films)));
    }
    parts.push(format!(
        "{others} {}",
        ngettext("other file", "other files", others)
    ));
    parts.join(", ")
}

/// What a colour label is called.
fn label_name(label: Label) -> String {
    match label {
        Label::Red => tr("Red"),
        Label::Yellow => tr("Yellow"),
        Label::Green => tr("Green"),
        Label::Blue => tr("Blue"),
        Label::Purple => tr("Purple"),
    }
}

/// The text several photos share; `None` when they do not all have the same.
fn shared_text(mut texts: impl Iterator<Item = String>) -> Option<String> {
    let first = texts.next()?;
    texts.all(|text| text == first).then_some(first)
}

/// The keywords every one of these photos has, in the order of the first.
fn shared_keywords(said: &[Annotations]) -> Vec<String> {
    let Some((first, others)) = said.split_first() else {
        return Vec::new();
    };
    let has = |said: &Annotations, word: &str| {
        said.keywords
            .iter()
            .any(|known| known.to_lowercase() == word.to_lowercase())
    };
    first
        .keywords
        .iter()
        .filter(|word| others.iter().all(|said| has(said, word)))
        .cloned()
        .collect()
}

/// What a key asks about the selected photos: 0 to 5 gives them that many
/// stars, and F1 to F5 a colour label, as in darktable.
fn annotation_key(key: gdk::Key) -> Option<Message> {
    // The digit of the top row, the one of the number pad, and what the
    // key of that digit gives without Shift on a French keyboard.
    let stars = [
        [gdk::Key::_0, gdk::Key::KP_0, gdk::Key::agrave],
        [gdk::Key::_1, gdk::Key::KP_1, gdk::Key::ampersand],
        [gdk::Key::_2, gdk::Key::KP_2, gdk::Key::eacute],
        [gdk::Key::_3, gdk::Key::KP_3, gdk::Key::quotedbl],
        [gdk::Key::_4, gdk::Key::KP_4, gdk::Key::apostrophe],
        [gdk::Key::_5, gdk::Key::KP_5, gdk::Key::parenleft],
    ];
    debug_assert_eq!(stars.len(), usize::from(MOST_STARS) + 1);
    if let Some(count) = stars.iter().position(|keys| keys.contains(&key)) {
        return Some(Message::SetStars(count as u8));
    }
    let labels = [
        gdk::Key::F1,
        gdk::Key::F2,
        gdk::Key::F3,
        gdk::Key::F4,
        gdk::Key::F5,
    ];
    labels
        .iter()
        .position(|label| key == *label)
        .map(|index| Message::ToggleLabel(Label::ALL[index]))
}

/// The label photos have once a label key is pressed: none when they all
/// had that one, which the key then takes away.
fn label_after_toggle(said: &[Annotations], label: Label) -> Option<Label> {
    let all_have_it = said.iter().all(|said| said.label == Some(label));
    (!all_have_it).then_some(label)
}

/// Whether the viewer plays a file rather than shows it, by its name.
fn is_film(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(rangee_core::film::is_film)
}

const STYLE: &str = "
.home-wall > flowboxchild { padding: 0; }
.home-tile { border-radius: 10px; }
button.card-press { padding: 0; background: none; }
button.card-press:hover { background-color: alpha(currentColor, 0.04); }
.card-buttons button.faced, .card-buttons menubutton > button { padding: 3px 6px; }
.imported-preview { opacity: 0.35; }
.task-done progressbar > trough > progress { background-color: alpha(currentColor, 0.3); }
.task-failed .task-status { color: @accent_color; }
.card.working { border-top: 6px solid @accent_bg_color; }
.card.source { border-top: 6px solid @blue_3; }
.card.away { border-top: 6px solid alpha(currentColor, 0.15); }
.card.publishing { border-top: 6px solid @green_4; }
.card.online-backup { border-top: 6px solid @purple_3; }
.card.trash { border-top: 6px solid @dark_2; }
columnview.albums header button { padding: 10px 14px; }
columnview.albums listview > row > cell { padding: 12px 14px; }
/* As a photo marked for the trash is shown among the others. */
.card.trash .home-tile:not(.empty) { outline: 3px dashed @error_bg_color; outline-offset: -3px; }
.card.trash .home-tile:not(.empty) > picture { opacity: 0.45; }
.home-tile.missing { background-color: alpha(currentColor, 0.04); }
/* A drive that is away is faded, but not what it is nor what to do. */
.card.away button.card-press:disabled, .card.away button.card-press:disabled label:not(.dim-label) { filter: none; color: inherit; opacity: 1; }
.card.away .home-tile > * { opacity: 0.45; }
.card.away .home-tile.missing > * { opacity: 1; }
.home-tile.empty { background-color: alpha(currentColor, 0.06); }
.navigation-sidebar row.current { background-color: alpha(currentColor, 0.1); }
.navigation-sidebar > row { min-height: 28px; padding-top: 0; padding-bottom: 0; }
.navigation-sidebar button.fold, .folder-tree button.fold { min-width: 16px; min-height: 0; padding: 0; }
.tip { background-color: alpha(currentColor, 0.07); border-radius: 12px; padding: 12px 16px; }
.bottom-bar { background-color: alpha(currentColor, 0.09); }
button.tree-arrow { padding: 0; min-height: 20px; min-width: 20px; }
button.tree-arrow:checked:not(:hover) { background: none; }
button.best-photo { padding: 0; min-height: 0; min-width: 0; border-radius: 4px; }
button.importing, button.working image { color: @accent_color; }
.progress-ring { color: @accent_bg_color; }
.sidebar-pane { background-color: @sidebar_bg_color; }
.logo { color: @accent_bg_color; }
.album-tag { background-color: @accent_bg_color; color: @accent_fg_color; font-weight: bold; border-radius: 999px; padding: 1px 2px 1px 10px; }
.map-circle { min-width: 40px; min-height: 40px; padding: 0; border-radius: 999px; background-color: @accent_bg_color; color: @accent_fg_color; font-weight: bold; box-shadow: 0 1px 4px alpha(black, 0.45); }
.map-circle.photo { border: 3px solid @accent_bg_color; }
.map-pin { color: @accent_bg_color; -gtk-icon-size: 28px; -gtk-icon-shadow: 0 1px 2px alpha(black, 0.6); }
.album-tag button { min-width: 22px; min-height: 22px; padding: 0; }
.home-action image { -gtk-icon-size: 22px; }
.tight { border-spacing: 0; }
.tight > button.flat, .tight > overlay > button.flat, .tight > menubutton.flat > button { min-width: 26px; padding-left: 2px; padding-right: 2px; }
.photo-cell { padding: 0 1px 1px 0; }
gridview.photos > child { padding: 0; border-radius: 0; }
gridview.photos > child:selected { background-color: transparent; }
gridview.photos > child:selected .thumb-frame { outline: 3px solid @accent_bg_color; outline-offset: -3px; }
gridview.photos > child:selected .photo-name { font-weight: bold; }
/* Beside the tick that selects the photo, not under it. */
.badge.verified-mark { margin-right: 36px; }
.photo-tick { margin: 2px; }
.reading { padding: 16px; border-radius: 12px; background-color: alpha(white, 0.8); }
/* A text that grows with its lines, dressed as the fields of one line. */
scrolledwindow.field { background-color: alpha(currentColor, 0.1); border-radius: 9px; padding: 7px 9px; outline: 2px solid transparent; outline-offset: -2px; }
scrolledwindow.field textview, scrolledwindow.field text { background: none; }
/* Never needed there, and would keep the frame from being one line high. */
scrolledwindow.field scrollbar, scrolledwindow.field scrollbar * { min-height: 0; min-width: 0; margin: 0; padding: 0; border: none; opacity: 0; }
.field-height { padding: 7px 9px; opacity: 0; }
scrolledwindow.field:focus-within { outline-color: alpha(@accent_color, 0.5); }
checkbutton.photo-tick check { background-color: alpha(black, 0.6); box-shadow: inset 0 0 0 2px white; color: white; }
checkbutton.photo-tick check:checked { background-color: @accent_bg_color; }
.badge.stars { border-radius: 10px; padding: 2px 7px; }
.badge.stars image { -gtk-icon-size: 11px; }
.sparkles { color: @accent_bg_color; }
.sparkles.to-process { color: #9a9996; }
/* On the colour of a label, which may be the accent colour. */
.badge.label-red .sparkles, .badge.label-yellow .sparkles, .badge.label-green .sparkles, .badge.label-blue .sparkles, .badge.label-purple .sparkles { background-color: alpha(black, 0.75); border-radius: 6px; padding: 1px 3px; }
button.badge.alike, button.badge.whole-screen { min-height: 0; min-width: 0; }
.alike-frame.framed { border: 4px solid #1c71d8; }
.alike-frame.framed.second { border-color: #9141ac; }
.badge.alike.framed { background-color: #1c71d8; color: white; }
.badge.alike.framed.second { background-color: #9141ac; }
.badge.stars .hearts { opacity: 0.95; }
.rating-editor button, .label-picker button { min-width: 0; min-height: 0; padding: 5px 3px; }
.label-colour { min-width: 14px; min-height: 14px; border-radius: 999px; }
.label-picker button.chosen .label-colour { box-shadow: 0 0 0 2px @view_bg_color, 0 0 0 4px currentColor; }
.label-colour.label-red { background-color: #c01c28; }
.label-colour.label-yellow { background-color: #e5a50a; }
.label-colour.label-green { background-color: #26a269; }
.label-colour.label-blue { background-color: #1c71d8; }
.label-colour.label-purple { background-color: #9141ac; }
/* Words on buttons are to be read, not to stand out: one weight for all. */
button { font-weight: normal; }
.bar-check { background-color: alpha(currentColor, 0.08); border-radius: 9px; padding: 3px 9px; min-height: 22px; border-spacing: 5px; }
.bar-check check { min-width: 10px; min-height: 10px; padding: 1px; border-radius: 4px; -gtk-icon-size: 10px; }
.bar-check.quality check { padding: 3px; }
.bar-check.web check:checked { -gtk-icon-source: -gtk-icontheme('rangee-quality-web-symbolic'); }
.bar-check.bars check:checked { -gtk-icon-source: -gtk-icontheme('rangee-quality-bars-symbolic'); }
.bar-check:hover { background-color: alpha(currentColor, 0.13); }
button.text-button, button.faced, dropdown > button, menubutton > button { padding: 3px 9px; min-height: 22px; }
.photo-actions { background-color: alpha(currentColor, 0.05); border-radius: 9px; padding: 4px 8px; }
.badge.viewer-stars { padding: 6px 14px; }
.badge.viewer-stars image { -gtk-icon-size: 18px; }
.badge.label-red { background-color: #c01c28; }
.badge.label-yellow { background-color: #e5a50a; color: black; }
.badge.label-green { background-color: #26a269; }
.badge.label-blue { background-color: #1c71d8; }
.badge.label-purple { background-color: #9141ac; }
.badge.day-mark { background-color: @accent_bg_color; color: @accent_fg_color; font-weight: bold; }
.folder-heading { padding: 2px 2px 2px 10px; border-bottom: 1px solid alpha(currentColor, 0.15); }
.folder-tree { padding: 4px 8px; }
.maybe-mark { background-color: @accent_bg_color; color: @accent_fg_color; border-radius: 999px; min-width: 30px; min-height: 30px; margin: 6px; font-size: 20px; font-weight: bold; }
.badge.lens-question { border-radius: 10px; padding: 4px 6px; }
.lens-question button { min-height: 0; min-width: 0; padding: 1px 6px; color: white; background-color: alpha(white, 0.25); }
.lens-question button.suggested-action { background-color: @accent_bg_color; color: @accent_fg_color; }
.lens-question popover button { color: inherit; background-color: transparent; padding: 4px 9px; }
.lens-question popover button:hover { background-color: alpha(currentColor, 0.1); }
.trash-mark { opacity: 0; background-color: @error_bg_color; color: @error_fg_color; border-radius: 999px; padding: 10px; -gtk-icon-size: 28px; }
.thumb-frame.marked .trash-mark { opacity: 1; }
.compare-pane { background-color: black; }
.compare-pane.chosen { outline: 3px solid @accent_bg_color; outline-offset: -3px; }
.thumb-frame.marked, gridview.photos > child:selected .thumb-frame.marked { outline: 4px dashed @error_bg_color; outline-offset: -4px; }
/* Selected as well: seen between the dashes. */
gridview.photos > child:selected .thumb-frame.marked .alike-frame { border: 4px solid @accent_bg_color; }
.thumb-frame.marked picture { opacity: 0.5; }
.thumb-frame.marked .photo-name, .viewer-mark { background-color: @error_bg_color; color: @error_fg_color; }
.viewer-mark { border-radius: 999px; padding: 4px 14px; font-weight: bold; }
.thumb { background-color: alpha(currentColor, 0.08); }
.no-picture { -gtk-icon-size: 48px; opacity: 0.45; }
.film-mark { -gtk-icon-size: 24px; padding: 8px; border-radius: 9999px; color: white; background-color: alpha(black, 0.5); }
.badge { background-color: alpha(black, 0.6); color: white; border-radius: 999px; padding: 1px 7px; margin: 5px; font-size: smaller; }
image.badge { padding: 3px; -gtk-icon-size: 12px; }
box.badge image { -gtk-icon-size: 12px; }
.viewer { background-color: black; }
.viewer-quality { margin: 12px; }
.viewer-quality label { background-color: alpha(black, 0.6); color: white; padding: 4px 10px; }
/* The photo alone. */
.viewer.alone > .badge, .viewer.alone > button { opacity: 0; }
.viewer.alone.rated > .badge.viewer-stars { opacity: 1; }
.corner { min-width: 16px; min-height: 16px; padding: 0; }
.corner image { -gtk-icon-size: 10px; }
.tip-bulb { color: alpha(currentColor, 0.65); }
.corner-switch { transform: scale(0.7); transform-origin: top right; }
.source-link { padding: 0; min-height: 0; min-width: 0; font-weight: normal; }
";

fn apply_theme(theme: &str) {
    adw::StyleManager::default().set_color_scheme(match theme {
        "dark" => adw::ColorScheme::ForceDark,
        "light" => adw::ColorScheme::ForceLight,
        _ => adw::ColorScheme::Default,
    });
}

/// A setting chosen in a list: its title, the names shown, the values
/// stored, the current value, and the message that carries a new choice.
/// The order the jobs are offered in: describing beside the quality and
/// look-alikes it needs, which is not the order they are done in.
const SHOWN_JOBS: [Job; 3] = [Job::Measure, Job::Describe, Job::People];

type SettingChoice<'a> = (
    String,
    String,
    &'a [String],
    &'a [&'a str],
    &'a str,
    fn(u32) -> Message,
);

/// An entry of the menu: its label, the name of its action, what it does.
type MenuEntry = (String, &'static str, MessageMaker);

/// Where an import reads from.
#[derive(Clone, PartialEq)]
struct Source {
    /// For a phone or a camera plugged by USB, its name: it has no path.
    path: PathBuf,
    /// A camera card: only its `DCIM` folder is read.
    card: bool,
    device: Option<Plugged>,
}

/// A phone or a camera plugged by USB that answered.
struct Phone {
    plugged: Plugged,
    device: Arc<Usb>,
    who: Who,
    /// Its picture folders once listed, each with the box that says
    /// whether the Import page reads it.
    folders: Option<Vec<(PictureFolder, gtk::CheckButton)>>,
    /// The folders that only hold other folders, such as `DCIM`, by their
    /// path in the storage: the box of each ticks all that is under it.
    groups: Vec<(String, gtk::CheckButton)>,
    /// Set while the boxes of the groups are made to say what is ticked
    /// under them, which must not tick anything in turn.
    syncing: Rc<Cell<bool>>,
    /// The folders whose inside is not shown, by their path in the storage.
    folded: HashSet<String>,
    /// Whether its folders are being listed.
    listing: bool,
    /// Previews of its latest photos, for the home page.
    covers: Vec<Thumbnail>,
    /// What was read of its files so far, by where they are on it: each
    /// is read once, however the boxes are ticked afterwards.
    read: HashMap<PathBuf, SourceFile>,
}

impl Phone {
    fn source(&self) -> Source {
        Source {
            path: PathBuf::from(&self.who.name),
            card: false,
            device: Some(self.plugged.clone()),
        }
    }

    /// Makes the box of each group say what is ticked under it: all, none,
    /// or some.
    fn sync_groups(&self) {
        let Some(folders) = &self.folders else {
            return;
        };
        self.syncing.set(true);
        for (group, check) in &self.groups {
            let under = format!("{group}/");
            let (mut ticked, mut all) = (0, 0);
            for (folder, inner) in folders {
                if folder_in_storage(&folder.path).starts_with(&under) {
                    all += 1;
                    ticked += usize::from(inner.is_active());
                }
            }
            check.set_inconsistent(ticked > 0 && ticked < all);
            check.set_active(ticked == all);
        }
        self.syncing.set(false);
    }

    /// The ticked folders in a few words, for when the tree is folded.
    fn ticked_said(&self) -> String {
        let ticked: Vec<&str> = self
            .folders
            .iter()
            .flatten()
            .filter(|(_, check)| check.is_active())
            .map(|(folder, _)| folder_in_storage(&folder.path))
            .collect();
        if ticked.is_empty() {
            tr("Picture folders read: none is ticked")
        } else {
            format!("{} {}", tr("Picture folders read:"), ticked.join(", "))
        }
    }
}

/// What shows how far the reading of a source is: a bar, under the spinner
/// and a line that says it in numbers.
struct ReadingBar {
    bar: gtk::ProgressBar,
    said: gtk::Label,
}

impl ReadingBar {
    /// The bar and its line, and the box that shows them.
    fn new(text: &str) -> (gtk::Box, ReadingBar) {
        let said = left_label(text, Some("dim-label"));
        let bar = gtk::ProgressBar::new();
        let saying = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        saying.append(&block_spinner(24));
        saying.append(&said);
        let shown = gtk::Box::new(gtk::Orientation::Vertical, 6);
        shown.append(&saying);
        shown.append(&bar);
        (shown, ReadingBar { bar, said })
    }

    fn tell(&self, text: &str, done: usize, total: usize) {
        self.said.set_text(&format!("{text} {done} / {total}"));
        self.bar.set_fraction(done as f64 / total.max(1) as f64);
    }
}

/// The class of the spinner that stands in a line of the Import page until
/// its previews are there.
const WAITING_PREVIEWS: &str = "waiting-previews";

/// How many lines of the tree of folders of a device show before it is
/// asked for whole: a phone has many folders.
const FOLDER_LINES_SHOWN: usize = 6;

/// A line of the tree of the picture folders of a device.
#[derive(Debug, PartialEq)]
struct FolderNode {
    /// Its path in the storage, as in `DCIM/Camera`.
    path: String,
    depth: usize,
    /// Which of the folders it is, or none when it only holds folders.
    folder: Option<usize>,
}

/// The picture folders of a device as the lines of a tree, each under the
/// folder it is in, with a line for the folders that hold no file themselves.
fn folder_tree(folders: &[&str]) -> Vec<FolderNode> {
    let mut order: Vec<usize> = (0..folders.len()).collect();
    // By the names along the path, not by the path: a folder then stays
    // right above what it holds, whatever signs the names next to it bear.
    order.sort_by_cached_key(|&index| folders[index].split('/').collect::<Vec<_>>());
    let mut nodes: Vec<FolderNode> = Vec::new();
    for index in order {
        let parts: Vec<&str> = folders[index].split('/').collect();
        for depth in 0..parts.len() {
            let path = parts[..=depth].join("/");
            if !nodes.iter().any(|node| node.path == path) {
                nodes.push(FolderNode {
                    path,
                    depth,
                    folder: (depth + 1 == parts.len()).then_some(index),
                });
            }
        }
    }
    nodes
}

/// Whether a picture folder of a device starts ticked: the camera folder
/// of a phone, or all that a camera made when the device has none.
/// Screenshots are never ticked.
fn ticked_at_first(folder: &str, folders: &[PictureFolder]) -> bool {
    let is_camera = |path: &str| path.ends_with("/DCIM/Camera");
    if folders.iter().any(|folder| is_camera(&folder.path)) {
        is_camera(folder)
    } else {
        folder.contains("/DCIM/") && !is_screenshots(folder)
    }
}

/// A folder of a device without the storage it is in, as in `DCIM/Camera`.
fn folder_in_storage(folder: &str) -> &str {
    let inside = folder.trim_start_matches('/');
    inside.split_once('/').map_or(inside, |(_, rest)| rest)
}

fn tips() -> Vec<String> {
    vec![
        tr(
            "Ctrl+L puts the cursor in the location field: type an album name, a date such as 2026-08, or a command such as “import”.",
        ),
        tr(
            "An album can be checked without rangée: in its hidden .rangee folder, run “sha256sum -c SHA256SUMS”.",
        ),
        tr("A raw file and its JPEG are one photo: the list shows it once, with its formats."),
        tr(
            "Importing the same card twice is harmless: files already on the drive are recognised and skipped.",
        ),
        tr(
            "The checkbox that deletes files from the origin can be ticked or unticked until the import ends.",
        ),
        tr(
            "Verify the drive now and then: every file is read again and compared with its checksum.",
        ),
    ]
}

fn remote_warning() -> String {
    tr(
        "This is a network folder: it is slower, and its databases can be damaged if the connection drops while rangée writes.",
    )
}

/// What kind of drive a working drive is, connected or not: one that is away
/// is told by what was kept of it, or by where the system puts such drives.
fn drive_kind(root: &Path) -> DiskKind {
    if network_address(root).is_some() {
        return DiskKind::Network;
    }
    if let Ok(disk) = rangee_core::disk::disk_of(root) {
        return disk.kind;
    }
    if ["/run/media", "/media"]
        .iter()
        .any(|of| root.starts_with(of))
    {
        return DiskKind::External;
    }
    match kept::drive(&kept::drives_folder(), &root.display().to_string()) {
        Ok(Some(seen)) => seen.disk.kind,
        // Nothing tells: a folder like any other.
        _ => DiskKind::Internal,
    }
}

fn drive_icon(kind: DiskKind) -> &'static str {
    match kind {
        DiskKind::Internal => "computer-symbolic",
        DiskKind::External => "drive-harddisk-symbolic",
        DiskKind::Network => "rangee-network-drive-symbolic",
        DiskKind::Online => "rangee-online-backup-symbolic",
    }
}

/// What a drive is, as the title of its card.
fn drive_title(kind: DiskKind) -> String {
    match kind {
        DiskKind::Internal => tr("This computer"),
        DiskKind::External => tr("External disk"),
        DiskKind::Network => tr("NAS"),
        DiskKind::Online => tr("Online backup"),
    }
}

/// What to do to see the photos of a drive that is away.
fn away_hint(kind: DiskKind) -> String {
    match kind {
        DiskKind::Internal => tr("This folder is not there any more."),
        DiskKind::External => tr("Plug in this disk to see its photos."),
        DiskKind::Network => tr("Connect this NAS to see its photos."),
        DiskKind::Online => tr("Its photos can be seen once they are restored."),
    }
}

/// Whether `folder` is reached through the network.
fn is_remote(folder: &Path) -> bool {
    let file = gio::File::for_path(folder);
    if !file.is_native() {
        return true;
    }
    // A folder that cannot be queried is reported when it is opened.
    file.query_filesystem_info("filesystem::remote", gio::Cancellable::NONE)
        .is_ok_and(|info| info.boolean("filesystem::remote"))
}

/// The pixels of a decoded picture as something GTK draws.
pub(crate) fn texture_of(picture: &gdk_pixbuf::Pixbuf) -> gdk::Texture {
    let format = if picture.has_alpha() {
        gdk::MemoryFormat::R8g8b8a8
    } else {
        gdk::MemoryFormat::R8g8b8
    };
    gdk::MemoryTexture::new(
        picture.width(),
        picture.height(),
        format,
        &picture.read_pixel_bytes(),
        picture.rowstride() as usize,
    )
    .upcast()
}

/// A drawing of the logo with its background in the theme's main colour.
fn recoloured(drawing: &[u8], accent: &gdk::RGBA) -> glib::Bytes {
    let channel = |value: f32| (value * 255.0).round() as u8;
    let background = format!(
        "#{:02x}{:02x}{:02x}",
        channel(accent.red()),
        channel(accent.green()),
        channel(accent.blue())
    );
    let drawing = String::from_utf8_lossy(drawing).replace(LOGO_BACKGROUND, &background);
    glib::Bytes::from_owned(drawing.into_bytes())
}

/// The logo drawn for `size` pixels on a screen of the given scale. It is a
/// vector image, so it is drawn at the size it is shown.
fn logo(size: i32, scale: i32, accent: &gdk::RGBA) -> Result<gdk::Texture, glib::Error> {
    let stream = gio::MemoryInputStream::from_bytes(&recoloured(LOGO, accent));
    let pixels = size * scale;
    let drawn = gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        pixels,
        pixels,
        true,
        gio::Cancellable::NONE,
    )?;
    Ok(texture_of(&drawn))
}

/// A camera preview as a square picture, upright and without the black bars
/// that pad it to the preview's fixed shape.
pub(crate) fn cover(thumbnail: &Thumbnail) -> Result<gdk::Texture, glib::Error> {
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(&thumbnail.jpeg[..]));
    let preview = gdk_pixbuf::Pixbuf::from_stream(&stream, gio::Cancellable::NONE)?;
    let (width, height) = (preview.width(), preview.height());
    let (mut photo_width, mut photo_height) = (width, height);
    if let Some((full_width, full_height)) = thumbnail.photo_size
        && full_width > 0
        && full_height > 0
    {
        let scale = f64::min(
            f64::from(width) / f64::from(full_width),
            f64::from(height) / f64::from(full_height),
        );
        photo_width = ((f64::from(full_width) * scale) as i32).clamp(1, width);
        photo_height = ((f64::from(full_height) * scale) as i32).clamp(1, height);
    }
    if photo_width < width {
        photo_width = (photo_width - 2 * BAR_BLEED).max(1);
    }
    if photo_height < height {
        photo_height = (photo_height - 2 * BAR_BLEED).max(1);
    }
    let side = photo_width.min(photo_height);
    let square = preview.new_subpixbuf((width - side) / 2, (height - side) / 2, side, side);
    // EXIF orientations 3, 6 and 8 are the turns; the others are upright or
    // mirrored, which cameras do not write.
    let turn = match thumbnail.orientation {
        3 => Some(gdk_pixbuf::PixbufRotation::Upsidedown),
        6 => Some(gdk_pixbuf::PixbufRotation::Clockwise),
        8 => Some(gdk_pixbuf::PixbufRotation::Counterclockwise),
        _ => None,
    };
    let upright = turn
        .and_then(|turn| square.rotate_simple(turn))
        .unwrap_or(square);
    Ok(texture_of(&upright))
}

/// How long the blocks of a spinner take to pulse once round, in
/// microseconds.
const SPINNER_ROUND: i64 = 1_200_000;

/// How big a block of a spinner is, from 0.3 to 1, when `round` of a round
/// is done (0 to 1) and the block starts `delay` of a round late: it
/// shrinks, grows back, then rests for half the round.
fn block_scale(round: f64, delay: f64) -> f64 {
    let phase = (round - delay).rem_euclid(1.0);
    if phase < 0.25 {
        1.0 - 0.7 * (phase / 0.25)
    } else if phase < 0.5 {
        0.3 + 0.7 * ((phase - 0.25) / 0.25)
    } else {
        1.0
    }
}

/// Something is being waited for: nine blocks in a square, pulsing one
/// after the other from a corner to the opposite one.
pub fn block_spinner(side: i32) -> gtk::DrawingArea {
    // How late each block starts, row after row.
    const DELAYS: [f64; 9] = [0.0, 0.1, 0.1, 0.2, 0.2, 0.2, 0.3, 0.3, 0.4];
    let spinner = gtk::DrawingArea::new();
    spinner.set_content_width(side);
    spinner.set_content_height(side);
    spinner.set_valign(gtk::Align::Center);
    spinner.set_draw_func(|spinner, context, width, height| {
        let now = spinner.frame_clock().map_or(0, |clock| clock.frame_time());
        let round = (now % SPINNER_ROUND) as f64 / SPINNER_ROUND as f64;
        let cell = f64::from(width.min(height)) / 3.0;
        for (index, delay) in DELAYS.iter().enumerate() {
            let scale = block_scale(round, *delay);
            let size = cell * 0.8 * scale;
            let across = (index % 3) as f64 * cell + (cell - size) / 2.0;
            let down = (index / 3) as f64 * cell + (cell - size) / 2.0;
            context.set_source_rgba(
                113.0 / 255.0,
                113.0 / 255.0,
                122.0 / 255.0,
                (80.0 + 175.0 * scale) / 255.0,
            );
            context.rectangle(across, down, size, size);
            // Drawing into a widget only fails once the widget is gone.
            let _ = context.fill();
        }
    });
    spinner.add_tick_callback(|spinner, _| {
        spinner.queue_draw();
        glib::ControlFlow::Continue
    });
    spinner
}

/// Longer side of the picture shown when the pointer rests on a preview of
/// the Import page, in pixels of the application.
const ENLARGED_SIDE: f64 = 420.0;

/// Where the picture shown bigger over a preview comes from.
#[derive(Clone)]
enum Enlarged {
    /// A photo, read from its file.
    Photo(PathBuf),
    /// A frame of a film, already read.
    Frame(Vec<u8>),
}

/// Shows the picture of `source` bigger, above `tile`, while the pointer is
/// on it. The picture is read the first time only.
fn enlarge_on_hover(tile: &gtk::Image, source: Enlarged, sender: &Sender<Message>) {
    let picture = gtk::Picture::new();
    picture.set_can_shrink(true);
    let bubble = gtk::Popover::new();
    bubble.set_child(Some(&picture));
    bubble.set_parent(tile);
    bubble.set_position(gtk::PositionType::Top);
    // It must not take the pointer from the preview under it, nor close
    // what else is open.
    bubble.set_autohide(false);
    bubble.set_can_target(false);
    let hovered = Rc::new(Cell::new(false));
    // Whether the picture was asked for, so that it is read once.
    let asked = Rc::new(Cell::new(false));

    let motion = gtk::EventControllerMotion::new();
    let (shown, over, sender) = (bubble.clone(), hovered.clone(), sender.clone());
    motion.connect_enter(move |_, _, _| {
        over.set(true);
        if picture.paintable().is_some() {
            shown.popup();
        }
        if asked.replace(true) {
            return;
        }
        let (source, picture, shown, over, sender) = (
            source.clone(),
            picture.clone(),
            shown.clone(),
            over.clone(),
            sender.clone(),
        );
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || {
                let jpeg = match source {
                    Enlarged::Photo(file) => {
                        make_thumbnail(&file).map_err(|error| error.to_string())?
                    }
                    Enlarged::Frame(jpeg) => Some(jpeg),
                };
                jpeg.map(|jpeg| {
                    gdk::Texture::from_bytes(&glib::Bytes::from_owned(jpeg))
                        .map_err(|error| error.to_string())
                })
                .transpose()
            })
            .await;
            match read {
                Ok(Ok(Some(texture))) => {
                    let (width, height) = (f64::from(texture.width()), f64::from(texture.height()));
                    let scale = ENLARGED_SIDE / width.max(height);
                    picture.set_size_request((width * scale) as i32, (height * scale) as i32);
                    picture.set_paintable(Some(&texture));
                    if over.get() {
                        shown.popup();
                    }
                }
                // A file without a picture has nothing bigger to show.
                Ok(Ok(None)) => {}
                Ok(Err(error)) => post(&sender, Message::Log(error)),
                Err(_) => post(&sender, Message::Log(tr("Could not read a picture"))),
            }
        });
    });
    let (shown, over) = (bubble.clone(), hovered);
    motion.connect_leave(move |_| {
        over.set(false);
        shown.popdown();
    });
    tile.add_controller(motion);
    // A popover is not a child like the others: it leaves with its preview.
    tile.connect_destroy(move |_| bubble.unparent());
}

/// One line of text of a drive's or a card's card.
fn card_line(text: &str, css_class: Option<&str>) -> gtk::Label {
    let label = left_label(text, css_class);
    label.set_wrap(false);
    label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    label.set_max_width_chars(CARD_TEXT_WIDTH);
    // Inside a button every label is bold; only the name should be.
    if css_class != Some("heading") {
        let weight = gtk::pango::AttrList::new();
        weight.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Normal));
        label.set_attributes(Some(&weight));
    }
    label
}

/// A button made of an icon and a label.
fn labelled_button(
    sender: &Sender<Message>,
    icon: &str,
    label: String,
    tooltip: String,
    message: impl Fn() -> Message + 'static,
) -> gtk::Button {
    let button = gtk::Button::new();
    button_face::dress(&button, icon, &label);
    button.set_tooltip_text(Some(&tooltip));
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    button
}

/// A button of the bar at the bottom, which shows its icon and its words
/// whatever the user chose for the others; and its icon.
fn strip_button(
    sender: &Sender<Message>,
    icon: &str,
    words: &str,
    tooltip: &str,
    message: fn() -> Message,
) -> (gtk::Button, gtk::Image) {
    let button = gtk::Button::new();
    let picture = button_face::dress_in_full(&button, icon, words);
    button.set_tooltip_text(Some(tooltip));
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    (button, picture)
}

/// What sits in the corner of an item of the home page.
enum Corner {
    /// A switch on a working drive: on for the active one.
    Active(bool),
    /// The same switch, off, on a drive that was never used as a working
    /// drive: turning it on asks before making it one.
    Unused,
    /// Nothing, on what photos come from.
    Source,
}

/// What can be done with the item of a card. The first entries of the menu
/// are buttons too, each with its icon and its tooltip.
struct CardOffer {
    menu: Vec<ItemAction>,
    buttons: Vec<(&'static str, String)>,
    /// Whether it is kept somewhere else, when that can be said of it.
    elsewhere: Option<bool>,
    planned: Vec<String>,
}

/// What the home page shows of one drive or card.
/// An item shown on the home page: its folder, its place in the wall, and
/// the card that can slide to that place.
struct HomeCard {
    root: PathBuf,
    slot: gtk::Box,
    card: gtk::Overlay,
}

/// Where an item of the home page was last seen, in the page's own
/// coordinates: its place in the wall, and its card, which may be on its way.
struct HomePlace {
    root: PathBuf,
    slot: (f32, f32),
    card: (f32, f32),
}

/// An entry of the menu of a home page item: its label, and what it does
/// to the item's folder.
type ItemAction = (String, fn(PathBuf) -> Message);

/// The number of a storage, as the actions of its card are given it.
fn storage_in(id: &Path) -> u32 {
    id.to_str()
        .and_then(|id| id.parse().ok())
        .expect("the card of a storage is given its number")
}

struct HomeItem<'a> {
    root: &'a Path,
    icon: &'static str,
    /// What it is, whether it is connected or not.
    title: String,
    /// Its state, under the title.
    status: String,
    /// What to do to see its photos, when they cannot be.
    hint: Option<String>,
    /// Whether its previews, dates and room are to be read.
    glanced: bool,
    connected: bool,
    /// Whether it is another copy of the library of the active drive.
    synced: bool,
    /// A drive of another library than the active one.
    other_library: bool,
    /// Whether it is said to be kept somewhere else, for a drive that can
    /// be.
    elsewhere: Option<bool>,
    /// The control in the item's corner, if it has one.
    corner: Option<Corner>,
    pressed: Message,
    /// What can be done with it, all of it in a menu.
    menu: Vec<ItemAction>,
    /// The icons and tooltips of the first of them, which have a button of their own.
    buttons: Vec<(&'static str, String)>,
    /// What is planned and not built yet, greyed at the end of the menu.
    planned: Vec<String>,
}

/// The entry that brings the photos of another drive; it opens a window.
fn bring_label() -> String {
    format!("{}…", tr("Bring its photos to the active drive"))
}

/// The entry that empties a drive whose photos were brought; it opens a
/// window.
fn empty_label() -> String {
    format!("{}…", tr("Empty this drive for the next trip"))
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Builds the message a button or a shortcut sends each time it is used.
type MessageMaker = fn() -> Message;

/// Folders given on the command line, treated like plugged-in volumes.
#[derive(Clone, Default)]
pub struct ExtraVolumes {
    pub cards: Vec<PathBuf>,
    pub libraries: Vec<PathBuf>,
}

/// What the command line asked for.
#[derive(Clone, Default)]
pub struct Options {
    pub extra: ExtraVolumes,
    /// The place to show first, instead of Home.
    pub start: Option<Place>,
}

/// One line of a list of places. A line without a place is the heading of
/// a category, which a click folds or unfolds.
#[derive(Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) label: String,
    pub(crate) place: Option<Place>,
    indent: i32,
    /// For a heading or a line with lines under it: what a click on its
    /// arrow folds, and whether it is folded.
    fold: Option<(Fold, bool)>,
    /// How many photos it leads to, written after the label, in grey.
    pub(crate) photos: Option<u64>,
    /// The folder of photos that what is dropped on the line goes to, and
    /// whose album its menu is about: its own, or for an album that keeps
    /// its photos in several folders one of those, which stands for it.
    album: Option<AlbumTarget>,
}

impl Line {
    fn heading(label: String, section: Section, folded: bool) -> Line {
        Line {
            label,
            place: None,
            indent: 0,
            fold: Some((Fold::Category(section), folded)),
            photos: None,
            album: None,
        }
    }

    fn to(label: String, place: Place, indent: i32) -> Line {
        let album = match &place {
            Place::Album(album) => Some(album.clone()),
            _ => None,
        };
        Line {
            label,
            place: Some(place),
            indent,
            fold: None,
            photos: None,
            album,
        }
    }

    pub(crate) fn counted(label: String, photos: u64, place: Place, indent: i32) -> Line {
        Line {
            photos: Some(photos),
            ..Line::to(label, place, indent)
        }
    }
}

/// The lines that lead to a folder of photos in a tree, from the top: each
/// with its label and the page it opens.
type Trail = Vec<(String, Place)>;

/// A folder of photos under its album: the album, then the years and
/// months it keeps its days in, if it does, then the day. A folder that is
/// all of its album, or is in none, is one line.
fn album_branch(target: &AlbumTarget) -> Trail {
    let leaf = Place::Album(target.clone());
    let (Some(name), Some(root)) = (target.name(), target.album_root()) else {
        return vec![(target.label(), leaf)];
    };
    let path = target.relative_path();
    let below: Vec<&str> = path[root.len()..]
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some((day, folders)) = below.split_last() else {
        return vec![(name.to_string(), leaf)];
    };
    let mut at = root;
    let mut branch = vec![(name.to_string(), Place::AlbumFolder(at.clone()))];
    for folder in folders {
        at = format!("{at}/{folder}");
        branch.push((folder.to_string(), Place::AlbumFolder(at.clone())));
    }
    branch.push((day.to_string(), leaf));
    branch
}

/// A folder of photos where it is on the drive: under its year and its
/// month, or for an album over several months or years, where the album is.
fn folder_branch(target: &AlbumTarget) -> Trail {
    let (year, month) = (target.year(), target.month());
    let year_line = (format!("{year:04}"), Place::Year(year));
    let mut branch = match target {
        AlbumTarget::AlbumYearDay { .. } => Vec::new(),
        AlbumTarget::AlbumMonthDay { .. } => vec![year_line],
        AlbumTarget::Day(_) | AlbumTarget::Album { .. } | AlbumTarget::AlbumDay { .. } => {
            vec![
                year_line,
                (month_label(year, month), Place::Month(year, month)),
            ]
        }
    };
    branch.extend(album_branch(target));
    branch
}

/// The folders of photos as a tree, sorted by name at each level: a line
/// that several branches share comes once, with all their photos.
fn tree_lines(albums: &[AlbumInfo], branch_of: fn(&AlbumTarget) -> Trail) -> Vec<Line> {
    let mut branches: Vec<(Trail, &AlbumInfo)> = albums
        .iter()
        .map(|album| (branch_of(&album.target), album))
        .collect();
    branches.sort_by_cached_key(|(branch, _)| {
        branch
            .iter()
            .map(|(label, _)| label.to_lowercase())
            .collect::<Vec<_>>()
    });
    let mut lines: Vec<Line> = Vec::new();
    // The lines the branch being read hangs from: each with its place.
    let mut open: Vec<(Place, usize)> = Vec::new();
    for (branch, album) in branches {
        let shared = open
            .iter()
            .zip(&branch)
            .take_while(|((place, _), (_, other))| place == other)
            .count();
        open.truncate(shared);
        for (label, place) in branch.into_iter().skip(shared) {
            let mut line = Line::to(label, place.clone(), open.len() as i32);
            line.photos = Some(0);
            // A day of an album stands for the album.
            line.album = Some(album.target.clone());
            open.push((place, lines.len()));
            lines.push(line);
        }
        for (_, line) in &open {
            if let Some(photos) = &mut lines[*line].photos {
                *photos += album.photos;
            }
        }
    }
    lines
}

/// The folders of photos under a folder of an album, told by its path.
fn folders_under(albums: &[AlbumInfo], folder: &str) -> Vec<AlbumTarget> {
    let inside = format!("{folder}/");
    albums
        .iter()
        .map(|album| &album.target)
        .filter(|target| target.relative_path().starts_with(&inside))
        .cloned()
        .collect()
}

/// The line that offers what is typed as a search of the photos, and
/// whether it asks for stars or a label; `None` when nothing is typed. A
/// search that cannot be made is told why, on a line that leads nowhere.
fn search_line(typed: &str) -> Option<(Line, bool)> {
    if typed.is_empty() {
        return None;
    }
    Some(match Search::parse(typed) {
        Ok(search) => (
            Line::to(
                format!("{}  {typed}", tr("Search")),
                Place::Search(typed.to_string()),
                0,
            ),
            search
                .terms
                .iter()
                .any(|term| !matches!(term, Term::Word(_))),
        ),
        Err(error) => (
            Line {
                label: error.to_string(),
                place: None,
                indent: 0,
                fold: None,
                photos: None,
                album: None,
            },
            true,
        ),
    })
}

/// The folders of photos under a year or a month of the tree of the
/// folders, sorted by where they are on the drive.
fn folders_in(albums: &[AlbumInfo], place: &Place) -> Vec<AlbumTarget> {
    let mut inside: Vec<AlbumTarget> = albums
        .iter()
        .map(|album| &album.target)
        .filter(|target| folder_branch(target).iter().any(|(_, at)| at == place))
        .cloned()
        .collect();
    inside.sort_by_key(AlbumTarget::relative_path);
    inside
}

/// The dates photos were taken on as a tree: years, their months, their
/// days. Each list is sorted by date.
fn date_lines(
    years: &[(i32, u64)],
    months: &[(i32, u32, u64)],
    days: &[(chrono::NaiveDate, u64)],
) -> Vec<Line> {
    use chrono::Datelike;
    let mut lines = Vec::new();
    for &(year, photos) in years {
        lines.push(Line::counted(
            format!("{year:04}"),
            photos,
            Place::TakenInYear(year),
            0,
        ));
        for &(_, month, photos) in months.iter().filter(|(of, ..)| *of == year) {
            lines.push(Line::counted(
                month_label(year, month),
                photos,
                Place::TakenIn(year, month),
                1,
            ));
            for &(day, photos) in days
                .iter()
                .filter(|(day, _)| (day.year(), day.month()) == (year, month))
            {
                lines.push(Line::counted(
                    day.format("%Y-%m-%d").to_string(),
                    photos,
                    Place::TakenOn(day),
                    2,
                ));
            }
        }
    }
    lines
}

/// The lines of the left panel: each category's heading, then its lines
/// unless it is folded. A line followed by deeper ones can be folded too,
/// which hides them.
fn panel_lines(categories: Vec<(Section, String, Vec<Line>)>, folded: &[Fold]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (section, label, content) in categories {
        let is_folded = folded.contains(&Fold::Category(section));
        lines.push(Line::heading(label, section, is_folded));
        if is_folded {
            continue;
        }
        // The indent of the folded line whose deeper lines are being hidden.
        let mut hidden_under: Option<i32> = None;
        let mut content = content.into_iter().peekable();
        while let Some(mut line) = content.next() {
            if hidden_under.is_some_and(|indent| line.indent > indent) {
                continue;
            }
            hidden_under = None;
            let has_lines_under = content.peek().is_some_and(|next| next.indent > line.indent);
            if has_lines_under && let Some(place) = &line.place {
                let fold = Fold::Under(place.clone());
                // Keywords are many: their branches are folded until asked
                // for, and what is kept of them is that they are open.
                let is_folded = folded.contains(&fold) != matches!(place, Place::KeywordGroup(..));
                if is_folded {
                    hidden_under = Some(line.indent);
                }
                line.fold = Some((fold, is_folded));
            }
            lines.push(line);
        }
    }
    lines
}

/// The working drive to make active when none is: the one named on the
/// command line, else the one that was active last if it is there. No other
/// drive takes its place: which drive photos go to is the user's choice.
fn drive_to_open(
    named: Option<&PathBuf>,
    last_active: Option<PathBuf>,
    is_there: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    named
        .cloned()
        .or_else(|| last_active.filter(|root| is_there(root)))
}

/// Why there is no full health report, in words.
pub fn no_report_text(reason: &crate::health::NoReport) -> String {
    use crate::health::NoReport;
    match reason {
        NoReport::NoDisk => tr("this folder is not on a disk of this computer"),
        NoReport::NoSmartctl => {
            tr("smartmontools is not installed. To install it: sudo apt install smartmontools")
        }
        NoReport::NotAllowed => tr("the administrator password was not given"),
        NoReport::Failed(why) => why.clone(),
    }
}

/// What the window that confirms the deletion of an album says: what
/// happens to the photos it holds.
fn deletion_warning(photos: u64) -> String {
    if photos == 0 {
        tr("The album is empty. Its folder is moved to the trash of the drive.")
    } else {
        format!(
            "{} {photos} {}. {}",
            tr("Warning: this album holds"),
            ngettext("photo", "photos", photos as u32),
            tr(
                "They will be deleted with it: they leave rangée and go to the trash of the drive (the hidden folder .rangee/trash), from where they can only be taken back by hand."
            )
        )
    }
}

/// What is said once photos were dragged to a folder.
pub fn moved_summary(moved: usize, kept: &[String], onto: &str) -> String {
    let mut summary = format!(
        "{moved} {} {onto}",
        ngettext("photo moved to", "photos moved to", moved as u32)
    );
    if !kept.is_empty() {
        summary = format!(
            "{summary}. {} {}",
            tr("Left where they were, a photo of that name being there already:"),
            kept.join(", ")
        );
    }
    summary
}

/// What is said once photos were put back where they were.
pub fn put_back_summary(back: usize, kept: &[String]) -> String {
    with_those_left(
        ngettext("{} photo put back", "{} photos put back", back as u32)
            .replace("{}", &back.to_string()),
        tr("Left where they were, a photo of that name being there already:"),
        kept,
    )
}

/// The photos that stayed where they were, a name being taken: told after
/// what was done to the others.
fn with_those_left(summary: String, why: String, kept: &[String]) -> String {
    if kept.is_empty() {
        summary
    } else {
        format!("{summary}. {why} {}", kept.join(", "))
    }
}

/// What is said once marked photos were moved to the trash of their album.
pub fn trashed_summary(moved: usize, kept: &[String]) -> String {
    with_those_left(
        format!(
            "{moved} {}",
            ngettext(
                "photo moved to the trash of its album",
                "photos moved to the trash of their album",
                moved as u32
            )
        ),
        tr("Left in the album, the trash holding a photo of that name already:"),
        kept,
    )
}

/// What is said once photos were put back from the trash.
pub fn restored_summary(moved: usize, kept: &[String]) -> String {
    with_those_left(
        format!(
            "{moved} {}",
            ngettext(
                "photo put back from the trash",
                "photos put back from the trash",
                moved as u32
            )
        ),
        tr("Left in the trash, the album holding a photo of that name again:"),
        kept,
    )
}

/// What is said once a trash was emptied; `size` is that of the files
/// deleted.
pub fn emptied_summary(photos: usize, size: &str) -> String {
    format!(
        "{photos} {} ({size})",
        ngettext(
            "photo deleted from the trash",
            "photos deleted from the trash",
            photos as u32
        )
    )
}

/// What is asked before a trash is emptied.
fn emptying_warning(photos: usize, size: &str) -> String {
    format!(
        "{photos} {} ({size}). {}",
        ngettext(
            "photo will be deleted from the drive",
            "photos will be deleted from the drive",
            photos as u32
        ),
        ngettext(
            "It cannot be taken back afterwards.",
            "They cannot be taken back afterwards.",
            photos as u32
        )
    )
}

/// Shows on the cell of a photo, told by its picture, whether the photo is
/// marked to be moved to the trash.
fn show_mark(picture: &gtk::Picture, marked: bool) {
    if let Some(frame) = picture.parent() {
        if marked {
            frame.add_css_class("marked");
        } else {
            frame.remove_css_class("marked");
        }
    }
}

/// The name of a named album; `None` for a folder of photos filed by day
/// only, which is no album.
fn named_album(album: &AlbumTarget) -> Option<&str> {
    album.name()
}

/// The album, told by its name, that holds files of a line of the Import
/// page: the one all the folders they are in belong to. `None` when they
/// are filed by day, or in several albums.
fn album_holding(folders: &[AlbumTarget]) -> Option<&str> {
    let first = named_album(folders.first()?)?;
    folders
        .iter()
        .all(|folder| named_album(folder) == Some(first))
        .then_some(first)
}

/// The photos being dragged from the grid: for each, the path of its album
/// and its name.
struct DraggedPhotos(Vec<(String, String)>);

/// Lets photos dragged from the grid be dropped on a line of the left
/// panel that leads to a folder of photos.
fn photos_drop(sender: &Sender<Message>, onto: &AlbumTarget) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gdk::DragAction::MOVE);
    let (sender, onto) = (sender.clone(), onto.clone());
    target.connect_drop(move |_, value, _, _| {
        let Ok(dragged) = value.get::<glib::BoxedAnyObject>() else {
            return false;
        };
        let Ok(dragged) = dragged.try_borrow::<DraggedPhotos>() else {
            return false;
        };
        post(
            &sender,
            Message::PhotosDropped {
                onto: onto.clone(),
                photos: dragged.0.clone(),
            },
        );
        true
    });
    target
}

/// The keyword being dragged from its line of the left panel.
struct DraggedKeyword(String);

/// Lets the keywords of a list be dragged. It is the list that is dragged
/// from, and not each line: the lines are made anew whenever the list is
/// filled, which would end a drag.
fn keyword_drag(list: &gtk::ListBox, places: &Rc<RefCell<Vec<Option<Place>>>>) -> gtk::DragSource {
    let source = gtk::DragSource::new();
    source.set_actions(gdk::DragAction::MOVE);
    let (list, places) = (list.downgrade(), places.clone());
    source.connect_prepare(move |_, _, down| {
        let row = list.upgrade()?.row_at_y(down as i32)?;
        match places.borrow().get(row.index() as usize)? {
            Some(Place::Keyword(word)) => {
                let payload = glib::BoxedAnyObject::new(DraggedKeyword(word.clone()));
                Some(gdk::ContentProvider::for_value(&payload.to_value()))
            }
            _ => None,
        }
    });
    source
}

/// Lets a keyword be dropped on a branch of the tree, or on a group.
fn keyword_drop(sender: &Sender<Message>, branch: Branch, group: &str) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gdk::DragAction::MOVE);
    let (sender, group) = (sender.clone(), group.to_string());
    target.connect_drop(move |_, value, _, _| {
        let Ok(dragged) = value.get::<glib::BoxedAnyObject>() else {
            return false;
        };
        let Ok(dragged) = dragged.try_borrow::<DraggedKeyword>() else {
            return false;
        };
        post(
            &sender,
            Message::KeywordMoved {
                word: dragged.0.clone(),
                branch,
                group: group.clone(),
            },
        );
        true
    });
    target
}

/// Lets files dragged from elsewhere be dropped on a widget: `dropped` makes
/// the message that says so. Files that are not on this machine are left
/// out.
fn files_drop(
    sender: &Sender<Message>,
    dropped: impl Fn(Vec<PathBuf>) -> Message + 'static,
) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let sender = sender.clone();
    target.connect_drop(move |_, value, _, _| {
        let Ok(list) = value.get::<gdk::FileList>() else {
            return false;
        };
        let files: Vec<PathBuf> = list.files().iter().filter_map(|file| file.path()).collect();
        if files.is_empty() {
            return false;
        }
        post(&sender, dropped(files));
        true
    });
    target
}

/// How far right each level of a list of places starts from the one above,
/// which is also the room an arrow takes.
const TREE_STEP: i32 = 16;

/// How deep a line is: 0 for what stands on its own, 1 for the lines right
/// under a heading.
fn line_depth(line: &Line) -> usize {
    if line.place.is_none()
        || matches!(
            line.place,
            Some(
                Place::Map
                    | Place::Timeline
                    | Place::People
                    | Place::Albums
                    | Place::Memories
                    | Place::Keywords
            )
        )
    {
        0
    } else {
        line.indent as usize + 1
    }
}

/// For each line, and for each level above it, whether the tree line of
/// that level goes on below this line: it does when a later line hangs from
/// the same parent.
fn tree_guides(depths: &[usize]) -> Vec<Vec<bool>> {
    (0..depths.len())
        .map(|index| {
            (0..depths[index])
                .map(|level| {
                    depths[index + 1..]
                        .iter()
                        .find(|depth| **depth <= level + 1)
                        .is_some_and(|depth| *depth == level + 1)
                })
                .collect()
        })
        .collect()
}

/// The room left of a line, `width` wide, with its tree lines when
/// `continues` tells which ones go on below: dotted, in grey.
fn tree_guide(width: i32, continues: Option<Vec<bool>>) -> gtk::DrawingArea {
    let guide = gtk::DrawingArea::new();
    guide.set_content_width(width);
    let Some(continues) = continues else {
        return guide;
    };
    guide.set_draw_func(move |guide, context, width, height| {
        let colour = guide.color();
        context.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.45,
        );
        context.set_line_width(1.0);
        context.set_dash(&[1.0, 2.0], 0.0);
        let (bottom, middle) = (f64::from(height), (f64::from(height) / 2.0).floor() + 0.5);
        for (level, goes_on) in continues.iter().enumerate() {
            // Under the middle of the arrow of the line it hangs from.
            let across = f64::from(TREE_STEP) * (level as f64 + 0.5) + 0.5;
            let own = level + 1 == continues.len();
            if own {
                context.move_to(across, 0.0);
                context.line_to(across, if *goes_on { bottom } else { middle });
                context.move_to(across, middle);
                context.line_to(f64::from(width), middle);
            } else if *goes_on {
                context.move_to(across, 0.0);
                context.line_to(across, bottom);
            }
        }
        // Drawing into a widget only fails once the widget is gone.
        let _ = context.stroke();
    });
    guide
}

/// The arrow of a line that folds: a filled triangle, pointing right when
/// folded and down when not.
fn fold_arrow(folded: bool) -> gtk::DrawingArea {
    let arrow = gtk::DrawingArea::new();
    arrow.set_content_width(TREE_STEP);
    arrow.set_content_height(TREE_STEP);
    arrow.set_valign(gtk::Align::Center);
    arrow.set_draw_func(move |arrow, context, width, height| {
        let colour = arrow.color();
        context.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.7,
        );
        let (across, down) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        if folded {
            context.move_to(across - 2.0, down - 4.5);
            context.line_to(across - 2.0, down + 4.5);
            context.line_to(across + 3.0, down);
        } else {
            context.move_to(across - 4.5, down - 2.0);
            context.line_to(across + 4.5, down - 2.0);
            context.line_to(across, down + 3.0);
        }
        context.close_path();
        // Drawing into a widget only fails once the widget is gone.
        let _ = context.fill();
    });
    arrow
}

/// Fills the menu that says of an album whether it is on each copy.
fn offer_copies(
    menu: &gio::Menu,
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    copies: &[LocalCopy],
    album: &str,
) {
    menu.remove_all();
    for (index, copy) in copies.iter().enumerate() {
        let Some(seen) = &copy.seen else {
            continue;
        };
        let choice = format!("copy-{index}");
        let keeper = Keeper::Copy(copy.root.clone());
        let action = said_action(&choice, copy.said_of(Some(album)), sender, keeper, album);
        action.set_enabled(copy.answers());
        actions.add_action(&action);
        let choices = said_menu(&choice, &albums_page::copy_choices(&seen.choice.albums));
        menu.append_submenu(Some(&copy.called()), &choices);
    }
    if menu.n_items() == 0 {
        let make = gio::SimpleAction::new("make-copy", None);
        let to = sender.clone();
        make.connect_activate(move |_, _| post(&to, Message::MakeCopy));
        actions.add_action(&make);
        menu.append(Some(&tr("Make a synced copy…")), Some("album.make-copy"));
    }
}

/// The action of a menu that says of an album whether it goes to `keeper`.
fn said_action(
    name: &str,
    said: Option<bool>,
    sender: &Sender<Message>,
    keeper: Keeper,
    album: &str,
) -> gio::SimpleAction {
    let at = albums_page::SAID.iter().position(|one| *one == said);
    let action = gio::SimpleAction::new_stateful(
        name,
        Some(glib::VariantTy::INT32),
        &(at.unwrap_or(0) as i32).to_variant(),
    );
    let (to, about) = (sender.clone(), album.to_string());
    action.connect_activate(move |_, chosen| {
        let chosen = chosen.and_then(|chosen| chosen.get::<i32>());
        if let Some(said) = chosen.and_then(|at| albums_page::SAID.get(at as usize)) {
            post(&to, keeper.told(Some(about.clone()), *said));
        }
    });
    action
}

/// The lines of that menu.
fn said_menu(action: &str, choices: &[String; 3]) -> gio::Menu {
    let menu = gio::Menu::new();
    for (at, label) in choices.iter().enumerate() {
        let item = gio::MenuItem::new(Some(label), None);
        let target = (at as i32).to_variant();
        item.set_action_and_target_value(Some(&format!("album.{action}")), Some(&target));
        menu.append_item(&item);
    }
    menu
}

/// Fills the menu that says of an album whether it goes to each storage, and
/// sends it there now.
fn offer_backups(
    menu: &gio::Menu,
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    storages: &[Storage],
    album: &str,
) {
    menu.remove_all();
    for storage in storages.iter().filter(|one| one.takes_albums()) {
        let id = storage.id;
        let said = storage.sends.said_of(Some(album));
        let choice = format!("backup-{id}");
        let action = said_action(&choice, said, sender, Keeper::Storage(id), album);
        actions.add_action(&action);
        let choices = said_menu(&choice, &albums_page::choices(&storage.sends));
        let now = format!("backup-now-{id}");
        let action = gio::SimpleAction::new(&now, None);
        action.set_enabled(storage.is_ready());
        let (to, about) = (sender.clone(), album.to_string());
        action.connect_activate(move |_, _| {
            let album = about.clone();
            post(&to, Message::BackUpAlbum { storage: id, album });
        });
        actions.add_action(&action);
        let send = gio::Menu::new();
        send.append(
            Some(&tr("Back up this album now")),
            Some(&format!("album.{now}")),
        );
        choices.append_section(None, &send);
        menu.append_submenu(Some(&online_backup::called(storage)), &choices);
    }
    if menu.n_items() == 0 {
        let set_up = gio::SimpleAction::new("backup-settings", None);
        let to = sender.clone();
        set_up.connect_activate(move |_, _| post(&to, Message::ShowBackupSettings));
        actions.add_action(&set_up);
        menu.append(Some(&tr("Set up…")), Some("album.backup-settings"));
    }
}

/// A list whose rows lead to places: the left panel, the history, the
/// bookmarks, the suggestions under the location field.
struct PlaceList {
    /// Whether dotted lines tie each line to the one it hangs from.
    tree: bool,
    list: gtk::ListBox,
    places: Rc<RefCell<Vec<Option<Place>>>>,
    /// For each row, the folder of photos that stands for it (see `Line`).
    albums: Rc<RefCell<Vec<Option<AlbumTarget>>>>,
    /// For each row that is a heading, what a click on it folds.
    headings: Rc<RefCell<Vec<Option<Fold>>>>,
    /// The right-click menu of the album tree, on the line it was last
    /// opened for.
    album_menu: Option<gtk::PopoverMenu>,
    /// The actions of that menu that are grey while the AI they need is
    /// turned off.
    actions_need_ai: Vec<(Job, gio::SimpleAction)>,
    sender: Sender<Message>,
}

impl PlaceList {
    fn new(sender: &Sender<Message>, selection: gtk::SelectionMode) -> PlaceList {
        let list = gtk::ListBox::new();
        list.set_selection_mode(selection);
        let places: Rc<RefCell<Vec<Option<Place>>>> = Rc::default();
        let headings: Rc<RefCell<Vec<Option<Fold>>>> = Rc::default();
        let (to, known, folds) = (sender.clone(), places.clone(), headings.clone());
        list.connect_row_activated(move |_, row| {
            let index = row.index() as usize;
            if let Some(Some(place)) = known.borrow().get(index) {
                post(&to, Message::Go(place.clone()));
            } else if let Some(Some(fold)) = folds.borrow().get(index) {
                post(&to, Message::ToggleFold(fold.clone()));
            }
        });
        PlaceList {
            tree: false,
            list,
            places,
            albums: Rc::default(),
            headings,
            album_menu: None,
            actions_need_ai: Vec::new(),
            sender: sender.clone(),
        }
    }

    /// Gives the list the right-click menu of the album tree: making an
    /// album and, on the line of an album, opening its folder, renaming and
    /// deleting it; and the one of people: their photos, naming them,
    /// setting them aside. One menu serves every line.
    fn add_album_menu(&mut self, storages: Rc<RefCell<Vec<Storage>>>, copies: Rc<Copies>) {
        let chosen_people: Rc<RefCell<Option<FaceSet>>> = Rc::default();
        let people_actions = gio::SimpleActionGroup::new();
        let about_people = |name: &str, message: fn(FaceSet) -> Message| {
            let action = gio::SimpleAction::new(name, None);
            let (sender, chosen) = (self.sender.clone(), chosen_people.clone());
            action.connect_activate(move |_, _| {
                if let Some(set) = chosen.borrow().clone() {
                    post(&sender, message(set));
                }
            });
            people_actions.add_action(&action);
        };
        about_people("photos", |set| match set {
            FaceSet::Person(name) => Message::Go(person_photos(&name)),
            other => Message::Go(Place::Faces(other)),
        });
        about_people("name", Message::NamePeople);
        about_people("merge", Message::MergePeople);
        about_people("aside", |set| Message::PeopleAside(set, true));
        about_people("back", |set| Message::PeopleAside(set, false));
        self.list
            .insert_action_group("people", Some(&people_actions));
        let for_person = gio::Menu::new();
        for_person.append(Some(&tr("Photos")), Some("people.photos"));
        for_person.append(Some(&tr("Rename…")), Some("people.name"));
        for_person.append(Some(&tr("Merge with…")), Some("people.merge"));
        let for_group = gio::Menu::new();
        for_group.append(Some(&tr("Name…")), Some("people.name"));
        for_group.append(Some(&tr("Merge with…")), Some("people.merge"));
        for_group.append(Some(&tr("Set aside")), Some("people.aside"));
        let for_alone = gio::Menu::new();
        for_alone.append(Some(&tr("Set aside")), Some("people.aside"));
        let for_aside = gio::Menu::new();
        for_aside.append(Some(&tr("Take back")), Some("people.back"));
        let chosen_word: Rc<RefCell<Option<String>>> = Rc::default();
        let keyword_actions = gio::SimpleActionGroup::new();
        let move_word = gio::SimpleAction::new("move", None);
        let (sender, word) = (self.sender.clone(), chosen_word.clone());
        move_word.connect_activate(move |_, _| {
            if let Some(word) = word.borrow().clone() {
                post(&sender, Message::MoveKeyword(word));
            }
        });
        keyword_actions.add_action(&move_word);
        self.list
            .insert_action_group("keywords", Some(&keyword_actions));
        let for_keyword = gio::Menu::new();
        for_keyword.append(Some(&tr("Move to…")), Some("keywords.move"));
        let places = self.places.clone();

        let chosen: Rc<RefCell<Option<AlbumTarget>>> = Rc::default();
        let actions = gio::SimpleActionGroup::new();
        let about_album = |name: &str, message: fn(AlbumTarget) -> Message| {
            let action = gio::SimpleAction::new(name, None);
            let (sender, chosen) = (self.sender.clone(), chosen.clone());
            action.connect_activate(move |_, _| {
                if let Some(album) = chosen.borrow().clone() {
                    post(&sender, message(album));
                }
            });
            actions.add_action(&action);
        };
        about_album("open-folder", Message::OpenAlbumFolder);
        about_album("rename", Message::RenameAlbum);
        about_album("publish", Message::PublishAlbum);
        about_album("delete", Message::DeleteAlbum);
        about_album("trash", |album| Message::ShowTrash(Some(album)));
        about_album("analyse", Message::AnalyseAlbum);
        for ask in [WorkAsk::Redo, WorkAsk::Erase] {
            for job in Job::ALL {
                let action = gio::SimpleAction::new(&work_action(ask, job), None);
                let (sender, chosen) = (self.sender.clone(), chosen.clone());
                action.connect_activate(move |_, _| {
                    if let Some(album) = chosen.borrow().clone() {
                        post(&sender, Message::AlbumWork(album, job, ask));
                    }
                });
                actions.add_action(&action);
                if ask == WorkAsk::Redo {
                    self.actions_need_ai.push((job, action));
                }
            }
        }
        let new = gio::SimpleAction::new("new", None);
        let sender = self.sender.clone();
        new.connect_activate(move |_, _| post(&sender, Message::NewAlbum));
        actions.add_action(&new);
        self.list.insert_action_group("album", Some(&actions));

        let for_heading = gio::Menu::new();
        for_heading.append(Some(&tr("New album…")), Some("album.new"));
        let for_album = gio::Menu::new();
        for_album.append(Some(&tr("Open folder")), Some("album.open-folder"));
        for_album.append(Some(&tr("New album…")), Some("album.new"));
        for_album.append(Some(&tr("Rename…")), Some("album.rename"));
        for_album.append(Some(&tr("Share…")), Some("album.publish"));
        for_album.append_submenu(Some(&tr("Analyse")), &analysis_menu("album"));
        let local = gio::Menu::new();
        for_album.append_submenu(Some(&tr("Local copies")), &local);
        let online = gio::Menu::new();
        for_album.append_submenu(Some(&tr("Online backup")), &online);
        for_album.append(Some(&tr("Trash…")), Some("album.trash"));
        for_album.append(Some(&tr("Delete…")), Some("album.delete"));

        let menu = gtk::PopoverMenu::from_model(Some(&for_album));
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);
        let right_click = gtk::GestureClick::new();
        right_click.set_button(gdk::BUTTON_SECONDARY);
        let (albums, headings, shown) = (self.albums.clone(), self.headings.clone(), menu.clone());
        let sender = self.sender.clone();
        right_click.connect_pressed(move |gesture, _, x, y| {
            let Some(list) = gesture.widget().and_downcast::<gtk::ListBox>() else {
                return;
            };
            let Some(row) = list.row_at_y(y as i32) else {
                return;
            };
            let index = row.index() as usize;
            let people = match places.borrow().get(index) {
                Some(Some(Place::Faces(set))) => Some(set.clone()),
                _ => None,
            };
            let album = albums
                .borrow()
                .get(index)
                .cloned()
                .flatten()
                .filter(|album| album.name().is_some());
            let heading = matches!(
                headings.borrow().get(index),
                Some(Some(Fold::Category(Section::Albums)))
            );
            let word = match places.borrow().get(index) {
                Some(Some(Place::Keyword(word))) => Some(word.clone()),
                _ => None,
            };
            if people.is_none() && album.is_none() && word.is_none() && !heading {
                return;
            }
            shown.set_menu_model(Some(match &people {
                None if word.is_some() => &for_keyword,
                Some(FaceSet::Person(_)) => &for_person,
                Some(FaceSet::Group(_)) => &for_group,
                Some(FaceSet::Alone) => &for_alone,
                Some(FaceSet::SetAside) => &for_aside,
                None if album.is_some() => &for_album,
                None => &for_heading,
            }));
            chosen_people.replace(people);
            chosen_word.replace(word);
            if let Some(name) = album.as_ref().and_then(AlbumTarget::name) {
                offer_copies(&local, &actions, &sender, &copies.used(), name);
                offer_backups(&online, &actions, &sender, &storages.borrow(), name);
            }
            chosen.replace(album);
            // The menu hangs from the line it is about.
            if shown.parent().is_some() {
                shown.unparent();
            }
            shown.set_parent(&row);
            let click = gtk::graphene::Point::new(x as f32, y as f32);
            let at = list.compute_point(&row, &click).unwrap_or(click);
            shown.set_pointing_to(Some(&gdk::Rectangle::new(
                at.x() as i32,
                at.y() as i32,
                1,
                1,
            )));
            shown.popup();
        });
        self.list.add_controller(right_click);
        self.list
            .add_controller(keyword_drag(&self.list, &self.places));
        self.album_menu = Some(menu);
    }

    fn fill(&self, lines: Vec<Line>) {
        // The line the menu hangs from is about to go.
        if let Some(menu) = self
            .album_menu
            .as_ref()
            .filter(|menu| menu.parent().is_some())
        {
            menu.unparent();
        }
        self.list.remove_all();
        let mut places = Vec::new();
        let mut albums = Vec::new();
        let mut headings = Vec::new();
        let depths: Vec<usize> = lines.iter().map(line_depth).collect();
        let mut guides = self.tree.then(|| tree_guides(&depths).into_iter());
        for line in lines {
            let label = gtk::Label::new(None);
            label.set_markup(&match line.photos {
                Some(photos) => format!(
                    "{} <span alpha=\"38%\">({photos})</span>",
                    label_markup(&line.label)
                ),
                None => label_markup(&line.label),
            });
            label.set_xalign(0.0);
            label.set_margin_start(4);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let row = gtk::ListBoxRow::new();
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            let depth = line_depth(&line) as i32;
            let continues = guides.as_mut().and_then(Iterator::next);
            if depth > 0 {
                // A line without an arrow has its tree line run through
                // where the arrow would be.
                let arrow_room = if line.fold.is_some() { 0 } else { TREE_STEP };
                content.append(&tree_guide(TREE_STEP * depth + arrow_room, continues));
            }
            let mut icon_after_arrow = None;
            match (&line.fold, &line.place) {
                (Some((fold, folded)), None) => {
                    content.set_margin_top(6);
                    content.append(&fold_arrow(*folded));
                    if let Fold::Category(section) = fold {
                        content.append(&gtk::Image::from_icon_name(section.icon()));
                    }
                }
                (Some((fold, folded)), Some(_)) => {
                    // A category that has a page of its own.
                    if let Fold::Category(section) = fold {
                        content.set_margin_top(6);
                        label.add_css_class("heading");
                        icon_after_arrow = Some(section.icon());
                    }
                    // The line itself leads to its place: only its arrow
                    // folds.
                    let button = gtk::Button::new();
                    button.set_child(Some(&fold_arrow(*folded)));
                    button.add_css_class("flat");
                    button.add_css_class("fold");
                    button.set_can_focus(false);
                    button.set_tooltip_text(Some(&if *folded {
                        tr("Show what is under this line")
                    } else {
                        tr("Hide what is under this line")
                    }));
                    let (sender, fold) = (self.sender.clone(), fold.clone());
                    button
                        .connect_clicked(move |_| post(&sender, Message::ToggleFold(fold.clone())));
                    content.append(&button);
                }
                (None, Some(Place::Map)) => {
                    // The map is not a place among the others: it shows
                    // them all.
                    content.append(&gtk::Image::from_icon_name("mark-location-symbolic"));
                    label.add_css_class("heading");
                }
                (None, Some(Place::Timeline)) => {
                    // Nor is the timeline a date among the others.
                    content.append(&gtk::Image::from_icon_name("view-continuous-symbolic"));
                    label.add_css_class("heading");
                }
                (None, _) => {}
            }
            if let Some(icon) = icon_after_arrow {
                content.append(&gtk::Image::from_icon_name(icon));
            }
            content.append(&label);
            row.set_child(Some(&content));
            if let (true, Some(album)) = (self.tree, &line.album) {
                if named_album(album).is_some() {
                    let onto = album.clone();
                    row.add_controller(files_drop(&self.sender, move |files| {
                        Message::FilesDropped {
                            album: onto.clone(),
                            files,
                        }
                    }));
                }
                // Photos of the grid can be dropped on any folder of photos.
                row.add_controller(photos_drop(&self.sender, album));
            }
            if let (true, Some(Place::KeywordGroup(branch, group))) = (self.tree, &line.place) {
                row.add_controller(keyword_drop(&self.sender, *branch, group));
            }
            // Keyboard focus stays where it is, so that typing in the
            // location field is not interrupted by its own suggestions.
            row.set_can_focus(false);
            if matches!(
                line.place,
                Some(Place::NoPosition | Place::CanBorrow | Place::BorrowingRefused)
            ) {
                label.add_css_class("dim-label");
            }
            if line.place.is_none() {
                label.add_css_class("heading");
                row.set_selectable(false);
            }
            self.list.append(&row);
            headings.push(match line.place {
                None => line.fold.map(|(fold, _)| fold),
                Some(_) => None,
            });
            places.push(line.place);
            albums.push(line.album);
        }
        *self.places.borrow_mut() = places;
        *self.albums.borrow_mut() = albums;
        *self.headings.borrow_mut() = headings;
    }

    /// Shows the rows that lead to `current` as the place being shown. There
    /// may be several: an album is both among the folders and the albums.
    fn mark_current(&self, current: &Place) {
        for (index, place) in self.places.borrow().iter().enumerate() {
            if place.as_ref() == Some(current)
                && let Some(row) = self.list.row_at_index(index as i32)
            {
                row.add_css_class("current");
            }
        }
    }

    fn place_at(&self, index: i32) -> Option<Place> {
        self.places.borrow().get(index as usize).cloned().flatten()
    }

    fn len(&self) -> i32 {
        self.places.borrow().len() as i32
    }
}

struct TaskWidgets {
    title: String,
    row: gtk::Box,
    finished: bool,
    bar: gtk::ProgressBar,
    status: gtk::Label,
    /// Time elapsed, time left and when it should end.
    times: gtk::Label,
    started: Instant,
    cancel: gtk::Button,
    /// Set to stop the task.
    stop: Arc<AtomicBool>,
    delete_check: Option<gtk::CheckButton>,
    /// Whether rangée started it by itself: its end is then not told.
    by_itself: bool,
    /// The page the message about its end opens.
    about: Place,
    /// What to start again if quitting stops it, for the tasks that can.
    plan: Option<Plan>,
}

/// The job of the queue that runs, and the widgets of its line in the
/// Tasks once it is shown there.
struct RunningJob {
    root: PathBuf,
    album: String,
    job: Job,
    /// Set to stop it; it then stays in the queue.
    stop: Arc<AtomicBool>,
    started: Instant,
    done: usize,
    total: usize,
    shown: Option<JobWidgets>,
}

struct JobWidgets {
    bar: gtk::ProgressBar,
    status: gtk::Label,
    times: gtk::Label,
}

impl RunningJob {
    fn fraction(&self) -> f64 {
        self.done as f64 / self.total.max(1) as f64
    }

    fn show(&self) {
        if let Some(shown) = &self.shown {
            shown.bar.set_fraction(self.fraction());
            if self.total > 0 {
                shown
                    .status
                    .set_text(&format!("{} / {}", self.done, self.total));
            }
        }
    }
}

/// How a job is called where it is asked for at import.
fn at_import_name(job: Job) -> String {
    match job {
        Job::Measure => tr("Quality and look-alikes"),
        Job::People => tr("Find people"),
        Job::Describe => tr("Describe photos"),
    }
}

/// How what a job works out is called where it is erased.
fn worked_out_name(job: Job) -> String {
    match job {
        Job::Measure => tr("Quality and look-alikes"),
        Job::People => tr("People found"),
        Job::Describe => tr("Descriptions"),
    }
}

/// Gives a line of the panel about photos a right-click menu that asks for
/// its album to be worked on before the others that wait.
fn first_on_right_click(line: &gtk::Box, album: &str, sender: &Sender<Message>) {
    let first = gtk::Button::with_label(&tr("Analyse this album first"));
    first.add_css_class("flat");
    first.set_tooltip_text(Some(&tr(
        "This album is worked on before the others that wait",
    )));
    let menu = gtk::Popover::new();
    menu.set_child(Some(&first));
    menu.set_parent(line);
    menu.set_has_arrow(false);
    let (sender, album, shown) = (sender.clone(), album.to_string(), menu.clone());
    first.connect_clicked(move |_| {
        shown.popdown();
        post(&sender, Message::Queue(QueueAsk::Move(album.clone(), 0)));
    });
    let right_click = gtk::GestureClick::new();
    right_click.set_button(gdk::BUTTON_SECONDARY);
    right_click.connect_pressed(move |_, _, _, _| menu.popup());
    line.add_controller(right_click);
}

/// What can be asked of the analysis of photos: what is missing, by the
/// action `<prefix>.analyse`, then each job again, or its results erased, by
/// `<prefix>.<redo|erase>-<job>`.
fn analysis_menu(prefix: &str) -> gio::Menu {
    let menu = gio::Menu::new();
    let missing = gio::Menu::new();
    missing.append_item(&with_key(
        &tr("What is missing"),
        &format!("{prefix}.analyse"),
        (prefix == "photo").then_some("a"),
    ));
    menu.append_section(None, &missing);
    let again = gio::Menu::new();
    for (ask, title) in [
        (WorkAsk::Redo, tr("All again")),
        (WorkAsk::Erase, tr("Erase the results")),
    ] {
        let jobs = gio::Menu::new();
        for job in Job::ALL {
            jobs.append(
                Some(&worked_out_name(job)),
                Some(&format!("{prefix}.{}", work_action(ask, job))),
            );
        }
        again.append_submenu(Some(&title), &jobs);
    }
    menu.append_section(None, &again);
    menu
}

/// A line of a menu that also tells the key that does the same.
fn with_key(label: &str, action: &str, key: Option<&str>) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(label), Some(action));
    if let Some(key) = key {
        item.set_attribute_value("accel", Some(&key.to_variant()));
    }
    item
}

/// A line of a menu for what is planned and not built yet: grey, since no
/// action has its name.
fn planned(label: &str) -> gio::MenuItem {
    let label = format!("{label} — {}", tr("later"));
    gio::MenuItem::new(Some(&label), Some("planned.nothing"))
}

/// A button for what is planned and not built yet.
fn later_button(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(&format!("{label} — {}", tr("later")));
    button.set_sensitive(false);
    button.set_tooltip_text(Some(&tr("Planned, not built yet")));
    button.set_halign(gtk::Align::Start);
    button.set_valign(gtk::Align::Center);
    button
}

/// Where the selected photos can be shared.
fn share_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some(&tr("On Immich…")), Some("photo.publish"));
    menu.append_item(&planned(&tr("On Wikimedia Commons")));
    menu.append(Some(&tr("On Pixelfed…")), Some("photo.post"));
    menu.append_item(&planned(&tr("Album by a link")));
    menu
}

fn copy_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some(&tr("Image to clipboard")), Some("photo.copy-image"));
    menu.append(Some(&tr("Files to clipboard")), Some("photo.copy-files"));
    menu
}

/// The other software a photo can be opened with.
fn open_with_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    for (action, name) in [
        (OpenWith::Raw, "raw"),
        (OpenWith::Edit, "edit"),
        (OpenWith::View, "view"),
    ] {
        let key = (action == OpenWith::Raw).then_some("<Control>d");
        menu.append_item(&with_key(
            &action_name(action),
            &format!("photo.{name}"),
            key,
        ));
    }
    menu.append(Some(&tr("Show files in folder")), Some("photo.show-files"));
    menu
}

fn work_action(ask: WorkAsk, job: Job) -> String {
    let ask = match ask {
        WorkAsk::Do => "do",
        WorkAsk::Redo => "redo",
        WorkAsk::Erase => "erase",
    };
    format!("{ask}-{}", job.as_str())
}

/// How a job of the queue is called in the Tasks.
fn job_name(job: Job) -> String {
    match job {
        Job::Measure => tr("Quality and look-alikes"),
        Job::People => tr("People"),
        Job::Describe => tr("Describing"),
    }
}

/// What a running task does, and on which drive: enough to start it again.
struct Plan {
    root: PathBuf,
    work: Work,
}

enum Work {
    Import {
        source: Source,
        batches: Vec<resume::Part>,
        delete_after: Arc<AtomicBool>,
    },
    Verify {
        albums: Vec<String>,
    },
    Bring {
        from: PathBuf,
        albums: Vec<Option<String>>,
    },
}

/// Whether an album is to go to each copy and storage, as was said.
type SaidOfKeepers = BTreeMap<Keeper, Option<bool>>;

struct ImportPage {
    page: gtk::Box,
    sources: gtk::DropDown,
    /// The picture folders of a phone or a camera, each with its box.
    folders: gtk::Box,
    lines: gtk::Box,
    /// The album brush: once its name field is left, the lines clicked or
    /// dragged over in one stroke get the album named there.
    brush_name: gtk::Entry,
    brush_armed: Rc<Cell<bool>>,
    brush_hint: gtk::Label,
    /// The title, the caption and the keywords typed for each album named,
    /// as typed: its photos are given them when they are imported.
    said: Rc<RefCell<HashMap<String, [String; 3]>>>,
    /// Whether the new album named goes to each copy and storage, and what was said
    /// of it for each album named.
    backups: gtk::Box,
    backed_up: Rc<RefCell<HashMap<String, SaidOfKeepers>>>,
    album_choices: gtk::Box,
    album_popover: gtk::Popover,
    destination: gtk::Label,
    /// The room left on the working drive, or how much it lacks.
    room: gtk::Label,
    /// What is worked out of the photos once imported, as [`Job::ALL`].
    after: [gtk::CheckButton; 3],
    start: gtk::Button,
    status: gtk::Label,
}

/// A line of the Import page: the photos of one day at one place.
struct ImportLine {
    files: Vec<SourceFile>,
    check: gtk::CheckButton,
    /// The album the line goes to; empty: none.
    album: gtk::Label,
    /// The album's name and the cross that takes the line out of it.
    album_tag: gtk::Box,
    previews: gtk::Box,
    /// The files whose preview is shown light: those the drive already
    /// holds.
    light_previews: HashSet<PathBuf>,
    /// What the previews sit in: it takes the room there is, and no more.
    preview_cell: gtk::ScrolledWindow,
    /// When, and where: coordinates, until the place has a name.
    day: gtk::Label,
    place: gtk::Label,
    /// What the lines are sorted by.
    order: LineOrder,
    /// The cell of the line that the two labels are in.
    words: gtk::Box,
}

/// What the working drive holds already of the files of a line.
struct Held {
    files: HashSet<PathBuf>,
    /// The size of the files that are still to copy.
    to_copy: u64,
    /// When the latest of those it holds was imported.
    last: Option<String>,
    /// The folders that hold them.
    folders: Vec<AlbumTarget>,
}

/// Says in the words of a line of the Import page, under its day, its place
/// and what it contains, how much of its `total` files is left to copy.
fn say_held(words: &gtk::Box, held: &Held, total: usize, speed: u64) {
    let contents = words
        .first_child()
        .and_then(|first| first.next_sibling())
        .and_then(|second| second.next_sibling());
    while let Some(said) = contents
        .as_ref()
        .and_then(|contents| contents.next_sibling())
    {
        words.remove(&said);
    }
    if held.to_copy > 0 {
        let estimate = left_label(
            &format!(
                "{} — {}",
                glib::format_size(held.to_copy),
                how_long(held.to_copy / speed)
            ),
            Some("dim-label"),
        );
        estimate.set_tooltip_text(Some(&tr(
            "How long importing this line should take, from the speed of the last import onto this working drive, or from a usual speed before any.",
        )));
        words.append(&estimate);
    }
    let known = held.files.len();
    if known == total {
        words.append(&left_label(
            &format!("{}{}", tr("Already imported"), on_day(held.last.as_deref())),
            None,
        ));
        // A line the drive already holds is greyed and left out; it can
        // still be ticked, and the import then skips what is identical.
        words.add_css_class("dim-label");
    } else if known > 0 {
        words.append(&left_label(
            &format!(
                "{known} / {total} {}{}",
                tr("files already imported"),
                on_day(held.last.as_deref())
            ),
            None,
        ));
    }
}

/// What a line of the Import page is sorted by: its day, its place, and
/// whether the drive already holds all of it.
type LineOrder = (chrono::NaiveDate, Option<PlaceKey>, bool);

struct VerifyPage {
    page: gtk::Box,
    scope: gtk::DropDown,
    resume: gtk::CheckButton,
    status: gtk::Label,
}

struct State {
    history: History<Place>,
    /// Whether the task that names the places of the drive's photos is
    /// running, and whether it failed: it is not started again then, or it
    /// would be at every change while the network is down.
    naming_places: bool,
    /// The drive whose albums were looked at for missing small pictures:
    /// once per drive opened.
    thumbnails_checked: Option<PathBuf>,
    /// The job of the queue that runs, one at a time.
    job: Option<RunningJob>,
    /// Whether chosen photos are being processed: one task at a time.
    processing: bool,
    /// Whether a model is sorting keywords.
    sorting_keywords: bool,
    /// Whether it failed or was stopped: it is not asked again by itself
    /// until it has described photos or a drive is opened.
    sorting_gave_up: bool,
    /// The photos asked for meanwhile, each by its album and its name.
    to_process: Vec<(String, String)>,
    /// Whether photos are being published: one task at a time.
    publishing: bool,
    /// Which photos are shown of the page at `filtered`; another page
    /// shows all of its own.
    filter: Filter,
    /// The photos moved to an album last.
    moved: Option<tasks::Moved>,
    filtered: Option<Place>,
    /// The photos shown since the filter was chosen: one that is rated or
    /// labelled stays there, even when it no longer matches.
    let_through: HashSet<(String, String)>,
    naming_gave_up: bool,
    /// The photo the viewer shows, or is about to.
    viewing: Option<PathBuf>,
    /// Which version of the photo the viewer shows: its exported copies
    /// are counted from zero, and what the camera made comes after them.
    version: usize,
    /// Whether the animated logo has been started, and the logo itself while
    /// it is the one shown.
    logo_played: bool,
    logo_playing: Rc<RefCell<Option<gtk::Svg>>>,
    library: Option<Library>,
    /// What the working drive last said of its health, and what in it is
    /// worth a warning.
    health: Option<(PathBuf, Health, Vec<Worry>)>,
    cards: Vec<PathBuf>,
    libraries: Vec<PathBuf>,
    other_drives: Vec<PathBuf>,
    /// The phones and cameras plugged by USB that answered, and those
    /// being asked.
    phones: Vec<Phone>,
    opening: Vec<Plugged>,
    /// What says how far the files of one of them are read.
    reading: ReadingBar,
    folder_view: FolderView,
    /// The line that says which folders of a device are ticked.
    folder_summary: gtk::Label,
    /// The folders chosen to import from since the window opened.
    import_folders: Vec<PathBuf>,
    /// What the Import page offers, in the order of its list.
    sources: Vec<Source>,
    /// Where the last scan looked, what it found as lines of the Import
    /// page, and its number: previews read for an older scan are dropped.
    scanned: Option<Source>,
    import_lines: Vec<ImportLine>,
    import_table: gtk::Grid,
    /// While lines are dragged over without the brush: whether the stroke
    /// ticks them or unticks them.
    stroke_ticks: Option<bool>,
    /// The width there is for the previews of a line.
    preview_room: i32,
    /// The width of the photo grid.
    grid_room: i32,
    scan_round: u64,
    /// The albums the Verify page offers, in the order of its list.
    verify_albums: Vec<AlbumTarget>,
    tasks: HashMap<u64, TaskWidgets>,
    next_task: u64,
    /// Quitting was decided: the window closes once the tasks have stopped.
    stopping: bool,
    /// The albums the queue went through since it was last empty, and the
    /// time it worked on them.
    analysed: (Vec<String>, Duration),
    /// Closes the window that says so, when the tasks have stopped.
    stopping_said: gio::Cancellable,
    /// What has been read of the drives and cards of the home page, what is
    /// being read, and the round of reading: it changes whenever their
    /// content may have, so that answers to older rounds are dropped.
    glances: HashMap<PathBuf, Result<Glance, String>>,
    glancing: HashSet<PathBuf>,
    glance_round: u64,
    /// What differs between the active working drive and each other copy
    /// of its library that is connected, read with the glances.
    differences: HashMap<PathBuf, Result<Compared, String>>,
    comparing: HashSet<PathBuf>,
    /// How many photos of each other library that is connected are not on
    /// the active working drive, and how many it lacks something of.
    to_bring: HashMap<PathBuf, Result<(usize, usize), String>>,
    /// Where each photo stands among its look-alikes, by album and name:
    /// worked out when first asked, and again once the library changed.
    alike_ranks: Option<HashMap<(String, String), rangee_core::library_db::Ranked>>,
}

pub struct Ui {
    /// Greyed while positions are not borrowed.
    borrow_minutes: gtk::SpinButton,
    window: adw::ApplicationWindow,
    /// Set once quitting was decided: the window then closes for good.
    quitting: Rc<Cell<bool>>,
    /// Set once the window was in use: before that it is being opened.
    used: Rc<Cell<bool>>,
    /// Whether all that is kept on this computer goes when the window closes.
    resetting: Cell<bool>,
    sender: Sender<Message>,
    settings: Settings,
    extra: ExtraVolumes,
    /// The advice of the home page, the same for as long as the window lives.
    tip: String,
    // Kept alive: it stops reporting when dropped.
    volumes: gio::VolumeMonitor,
    /// The number of the latest reading asked of a phone or a camera: an
    /// older one stops when it sees another number.
    device_round: Arc<AtomicU64>,
    /// The previews read from the device shown on the Import page.
    device_previews: tasks::DevicePreviews,

    back: gtk::Button,
    forward: gtk::Button,
    prompt: gtk::Entry,
    suggestions: PlaceList,
    suggestions_popover: gtk::Popover,
    history: PlaceList,
    bookmark: gtk::Button,
    bookmarks: PlaceList,

    /// The messages, just left of the menu.
    bell: Bell,
    sidebar_scroller: gtk::ScrolledWindow,
    /// The button of the header that leads to the Import page: coloured
    /// while an import runs.
    import_button: gtk::Button,
    import_ring: gtk::DrawingArea,
    /// How far what the Import page is at has gone, while it is at something.
    import_done: Rc<Cell<Option<f64>>>,
    tasks_button: gtk::Button,
    tasks_ring: gtk::DrawingArea,
    /// How far the running tasks have gone, or none when none runs.
    tasks_done: Rc<Cell<Option<f64>>>,
    sidebar: PlaceList,
    stack: gtk::Stack,
    home: gtk::Box,
    home_cards: RefCell<Vec<HomeCard>>,
    /// What the card of the active drive says when it was taken while the
    /// copy worked on before was away: in short, then in full.
    not_compared: RefCell<Option<(String, String)>>,
    home_places: RefCell<Vec<HomePlace>>,
    /// What Immich said it holds, once it was asked, and whether it was
    /// asked: once, and again when its settings or what was sent there
    /// change.
    immich_held: RefCell<Option<Result<rangee_core::immich::Held, String>>>,
    immich_asked: Cell<bool>,
    /// The pictures kept on this computer for the cards of the home page,
    /// by drive or by address, once read.
    kept_covers: RefCell<HashMap<String, Vec<Thumbnail>>>,
    /// The numbers at the top of the home page, and what they tell. Asked
    /// again when what a drive holds may have changed: the number of the
    /// last question, and whether it is still to be asked.
    dashboard: Dashboard,
    tally: RefCell<Option<Tally>>,
    tally_question: Cell<u64>,
    /// The drive the last question was about, that of the last answer, and
    /// that of the albums last counted.
    tally_asked_of: RefCell<Option<PathBuf>>,
    /// The memories shown, of which drive, and for which one and on which
    /// day they were last asked for.
    memories: RefCell<Option<(PathBuf, Vec<Remembered>)>>,
    memories_asked: RefCell<Option<(PathBuf, chrono::NaiveDate)>>,
    /// The last memory asked for that is not one of the day; without a
    /// memory when it is no more.
    recalled: RefCell<Option<(PathBuf, Subject, Option<Memory>)>>,
    tallied: RefCell<Option<PathBuf>>,
    summed: RefCell<Option<PathBuf>>,
    tally_wanted: Cell<bool>,
    /// The photos that wait to be thrown away, as last seen.
    /// `None` until they are counted, and within when they could not be read.
    waiting: RefCell<Option<Option<Waiting>>>,
    slide_style: gtk::CssProvider,
    /// The items falling into place, and when the home page was first shown.
    opening: RefCell<Opening>,
    home_shown_at: Rc<Cell<Option<Instant>>>,
    /// The sound being played: it stops if it is let go of.
    sound: RefCell<Option<gtk::MediaFile>>,
    /// The window of the documentation, once it was opened.
    manual: OnceCell<ManualWindow>,
    /// The window of health reports, while one is open.
    health_window: RefCell<Option<Rc<crate::health_window::HealthWindow>>>,
    /// The window of the trash of an album, while one is open.
    trash_window: RefCell<Option<Rc<crate::trash_window::TrashWindow>>>,
    /// Where what is to be done about the trash is asked.
    trash_jobs: std::sync::mpsc::Sender<tasks::TrashJob>,
    picture_wishes: std::sync::mpsc::Sender<tasks::PicturesWanted>,
    /// The photos of the viewer.
    read_ahead: ReadAhead,
    film_frames: Rc<crate::film_frames::FilmFrames>,
    /// Moves the marked photos of the list to the trash.
    trash_marked_button: gtk::Button,
    unmark_button: gtk::Button,
    /// Opens the trash of the album being shown.
    trash_button: gtk::Button,
    /// Says over the photo of the viewer that it is marked.
    viewer_mark: gtk::Label,
    /// Holds what was measured of the photo of the viewer.
    viewer_quality: gtk::Box,
    viewer_stars: gtk::Box,
    said: Said,
    own_stars: OwnStars,
    grid_quality: Rc<RefCell<GridQuality>>,
    with_face: WithFace,
    /// What is known of the photos whose camera knew nothing of the lens.
    lens_check: Rc<RefCell<LensCheck>>,
    /// The photos whose caption or keywords are still as a model wrote
    /// them, with the name of that model, under the same keys.
    described_by: RefCell<HashMap<(String, String), String>>,
    /// Where the photos of the drive were published, under the same keys.
    published: RefCell<HashMap<(String, String), Vec<Published>>>,
    /// The Pixelfed account in the settings, what stops waiting for the
    /// user to say yes on its server, and the window that asks what to post.
    pixelfed: pixelfed::Account,
    connecting: RefCell<Arc<AtomicBool>>,
    settings_tabs: gtk::Stack,
    immich_window: RefCell<std::rc::Weak<ImmichWindow>>,
    post_window: RefCell<Option<Rc<pixelfed::PostWindow>>>,
    to_post: RefCell<Option<ToPost>>,
    /// Stops the model that writes the texts of that window.
    writing: RefCell<Arc<AtomicBool>>,
    /// What the settings say of the key of Immich.
    immich_note: gtk::Label,
    /// Where a key of Immich is typed in the settings.
    immich_key: gtk::PasswordEntry,
    backup: online_backup::Setup,
    /// The backup that runs, and what is left to send.
    underway: Rc<Underway>,
    copies: Rc<Copies>,
    copies_setup: copies_setup::Setup,
    copies_to_sync: RefCell<VecDeque<PathBuf>>,
    /// Whether what the copies hold is to be read again.
    copies_wanted: Cell<bool>,
    /// The backups to run after it: to which storage, and of which album
    /// when it is of one only.
    backups_to_do: RefCell<VecDeque<(u32, Option<String>)>>,
    restore_window: RefCell<Weak<RestoreWindow>>,
    /// Whether photos are being brought back from a storage.
    restoring: Cell<bool>,
    /// The storages, as they are now, for the menu of the albums and their
    /// page.
    storages: Rc<RefCell<Vec<Storage>>>,
    albums_page: AlbumsPage,
    memories_page: MemoriesPage,
    keyword_cloud: KeywordCloud,
    forget_immich_key: gtk::Button,
    faces_page: crate::faces_page::FacesPage,
    people_page: crate::faces_page::PeoplePage,
    /// Which showing of the page of faces its pictures are read for.
    faces_round: Cell<u64>,
    /// The choice of the models that look at photos and that write, in the
    /// settings: their lists, what says which are missing, and what is set
    /// while rangée itself changes the lists, when the choice is not the
    /// user's.
    describe_models: gtk::DropDown,
    describe_model_names: gtk::StringList,
    post_models: gtk::DropDown,
    post_model_names: gtk::StringList,
    models_note: gtk::Label,
    filling_models: Rc<Cell<bool>>,
    /// What is grey while the AI it needs is turned off.
    needs_ai: Vec<(Job, gtk::Widget)>,
    actions_need_ai: Vec<(Job, gio::SimpleAction)>,
    /// The XMP files other software keeps for the photos of the drive, by
    /// their names in the album, under the same keys.
    other_sidecars: RefCell<HashMap<(String, String), Vec<String>>>,
    /// The copies of the photos of the drive that other software exported
    /// and the viewer can show, by their place in the album, under the
    /// same keys.
    exports: RefCell<HashMap<(String, String), Vec<String>>>,
    /// Says over the photo of the viewer which version of it is shown.
    viewer_version: gtk::Label,
    /// Turns while the photo of the viewer is read.
    viewer_reading: gtk::DrawingArea,
    /// Over the photo of the viewer, when darktable keeps edit steps for
    /// it and no copy of it was exported.
    render_button: gtk::Button,
    /// How darktable's command line is started here, looked for the first
    /// time it is needed; `None` inside when it cannot be.
    darktable: std::cell::OnceCell<Option<Vec<String>>>,
    /// The size of the pictures in the photo grid.
    thumb_style: gtk::CssProvider,
    photos: gio::ListStore,
    pictures: Rc<RefCell<GridPictures>>,
    /// Counts the fillings of the photo grid, so that small pictures read
    /// for an earlier one are dropped.
    photo_round: Arc<AtomicU64>,
    /// Which filling of the panel about the selected photos is the latest:
    /// a worker reading for an earlier one stops.
    info_round: Arc<AtomicU64>,
    photo_selection: gtk::MultiSelection,
    photos_title: gtk::Label,
    filter_panel: FilterPanel,
    /// The page of photos, for the panel to tell of when none is selected.
    page: RefCell<Page>,
    /// Beside what is said at the bottom, while photos can be put back.
    undo_button: gtk::Button,
    /// How many photos are selected, when several are.
    selected_count: gtk::Label,
    /// The buttons above the photos that need some selected, and the one
    /// that needs several.
    on_selection: Vec<gtk::Widget>,
    compare_button: gtk::Button,
    /// Sharing on Pixelfed, which needs photos selected.
    post_action: gio::SimpleAction,
    mark_button: gtk::Button,
    /// Where the photos selected are rated and labelled: above them, and in
    /// their menu.
    ratings: [rating::Editor; 2],
    labels: [rating::LabelPicker; 2],
    unselect_button: gtk::Button,
    /// On the timeline, the day the grid is scrolled to.
    day_shown: gtk::Label,
    grid_scroller: gtk::ScrolledWindow,
    photo_grid: gtk::GridView,
    /// What can be done about the positions the listed photos could borrow.
    position_bar: gtk::Box,
    /// The part of it about the positions offered, shown where they are.
    borrow_buttons: gtk::Box,
    photo_stack: gtk::Stack,
    /// Pressed in while the panel about the selected photo is shown.
    info_button: gtk::ToggleButton,
    info_panel: gtk::Box,
    /// All that is hidden for a photo to take the whole screen.
    around_photo: Vec<gtk::Widget>,
    /// Those of them hidden now, to be shown again.
    hidden_around: RefCell<Vec<gtk::Widget>>,
    /// The photo on the whole screen is one of those compared, shown again
    /// once it is left.
    from_comparison: Cell<bool>,
    /// The table of the lenses in the settings.
    lens_lines: gtk::Box,
    /// What a copied image weighs, in the settings, and which choice is being
    /// weighed.
    copy_weight: gtk::Label,
    weighing: Arc<AtomicU64>,
    /// The lines of that panel.
    info_lines: gtk::Box,
    /// In them, how the album shown is backed up.
    info_backups: gtk::Box,
    /// The small map of that panel; `None` when no map can be built.
    info_map: Option<crate::map::SmallMap>,
    /// The sections of the panel as it is filled now, by their keys: what
    /// folds, and what holds their lines.
    info_sections: RefCell<HashMap<&'static str, (gtk::Expander, gtk::Box)>>,
    /// The faces of the photo the panel is about.
    face_fields: RefCell<Option<FaceFields>>,
    viewer: gtk::Overlay,
    /// How much the photo of the viewer is enlarged.
    zoom: Rc<crate::zoom::Zoom>,
    /// The selected photos side by side, in place of the list.
    compare: Rc<crate::compare::Compare>,
    /// Counts the showings of photos side by side: a photo decoded for an
    /// earlier one is not shown.
    compare_round: Cell<u64>,
    picture: gtk::Picture,
    /// Holds the photo of the viewer, or the film when it shows one.
    viewer_stack: gtk::Stack,
    film: gtk::Video,
    import: ImportPage,
    verify: VerifyPage,
    /// `None` when the map could not be built.
    map: Option<MapPage>,

    drawer: gtk::Revealer,
    drawer_stack: gtk::Stack,
    tasks: gtk::Box,
    /// The albums that wait to be worked on, above the other tasks.
    queue: gtk::Box,
    log: gtk::TextBuffer,
    status: gtk::Label,

    state: RefCell<State>,
}

/// A key, the widget it is the key of, and what pressing it does.
type KeyOf = (gdk::Key, gtk::Widget, Box<dyn Fn()>);

/// A choice of the line above the photos that is on or off: a box to tick
/// tells it by itself.
fn bar_check(name: &str, tooltip: &str, key: &str, on: bool) -> gtk::CheckButton {
    let check = gtk::CheckButton::with_label(name);
    check.add_css_class("bar-check");
    check.set_active(on);
    check.set_tooltip_text(Some(&button_face::tooltip_with_key(tooltip, key)));
    check
}

/// A box that `key` ticks, or unticks.
fn ticked_by(key: gdk::Key, check: gtk::CheckButton) -> KeyOf {
    let ticked = check.clone();
    (
        key,
        check.upcast(),
        Box::new(move || ticked.set_active(!ticked.is_active())),
    )
}

/// The keys of the buttons that choose which photos are shown, whatever has
/// the focus but a field being typed in. A button that is not on the screen
/// has no key.
fn filter_keys(
    pressed_by: Vec<KeyOf>,
    filter: gtk::MenuButton,
    clear: gtk::Button,
) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |keys, key, _, held| {
        let window = keys.widget().and_downcast::<adw::ApplicationWindow>();
        let busy = window.is_none_or(|window| {
            window.visible_dialog().is_some()
                || gtk::prelude::GtkWindowExt::focus(&window)
                    .is_some_and(|focus| focus.is::<gtk::Editable>() || focus.is::<gtk::TextView>())
        });
        if busy || held.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            return glib::Propagation::Proceed;
        }
        let key = key.to_lower();
        if key == gdk::Key::f && filter.is_mapped() {
            if !held.contains(gdk::ModifierType::SHIFT_MASK) {
                filter.set_active(!filter.is_active());
            } else if clear.is_mapped() {
                clear.emit_clicked();
            }
            return glib::Propagation::Stop;
        }
        let pressed = pressed_by.iter().find(|(letter, _, _)| *letter == key);
        let Some((_, _, press)) = pressed.filter(|(_, widget, _)| widget.is_mapped()) else {
            return glib::Propagation::Proceed;
        };
        press();
        glib::Propagation::Stop
    });
    keys
}

/// Has Escape close a window opened beside the main one.
pub fn close_on_escape(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|keys, key, _, _| {
        let window = keys.widget().and_downcast::<gtk::Window>();
        match window.filter(|_| key == gdk::Key::Escape) {
            Some(window) => {
                window.close();
                glib::Propagation::Stop
            }
            None => glib::Propagation::Proceed,
        }
    });
    window.add_controller(keys);
}

fn icon_button(
    sender: &Sender<Message>,
    icon: &str,
    tooltip: String,
    message: fn() -> Message,
) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_tooltip_text(Some(&tooltip));
    button.add_css_class("flat");
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    button
}

/// How far what the Import page is at has gone, or none when it is at
/// nothing: the import that runs, else the reading of the files of the
/// origin, else that of the previews, `waiting` of the `lines` being without.
fn import_page_done(
    importing: Option<f64>,
    reading: Option<f64>,
    waiting: usize,
    lines: usize,
) -> Option<f64> {
    importing
        .or(reading)
        .or_else(|| (waiting > 0).then(|| 1.0 - waiting as f64 / lines as f64))
}

/// The circle just goes round the icon, inside the button.
const RING_RADIUS: f64 = 13.0;
const RING_THICKNESS: f64 = 1.5;

/// A circle drawn around an icon while what it stands for is at something:
/// in the accent colour, which grey replaces clockwise from the top as it
/// goes. To be laid over the button of the icon, `around` being the widget
/// it has at its centre.
fn progress_ring(done: &Rc<Cell<Option<f64>>>, around: &impl IsA<gtk::Widget>) -> gtk::DrawingArea {
    let ring = gtk::DrawingArea::new();
    ring.set_can_target(false);
    ring.add_css_class("progress-ring");
    let (done, around) = (done.clone(), around.clone());
    ring.set_draw_func(move |ring, context, width, height| {
        let Some(done) = done.get() else {
            return;
        };
        // None until it has its place, and it is then drawn again.
        let Some(place) = around.compute_bounds(ring) else {
            return;
        };
        let (across, down) = (
            f64::from(place.x() + place.width() / 2.0),
            f64::from(place.y() + place.height() / 2.0),
        );
        let room = [
            across,
            f64::from(width) - across,
            down,
            f64::from(height) - down,
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min);
        let radius = RING_RADIUS.min(room - RING_THICKNESS / 2.0);
        let top = -std::f64::consts::FRAC_PI_2;
        let reached = top + std::f64::consts::TAU * done.clamp(0.0, 1.0);
        context.set_line_width(RING_THICKNESS);
        // Drawing into a widget only fails once the widget is gone.
        context.set_source_rgba(0.5, 0.5, 0.5, 0.5);
        context.arc(across, down, radius, top, reached);
        let _ = context.stroke();
        let accent = ring.color();
        context.set_source_rgb(
            accent.red().into(),
            accent.green().into(),
            accent.blue().into(),
        );
        context.arc(across, down, radius, reached, top + std::f64::consts::TAU);
        let _ = context.stroke();
    });
    ring
}

/// Shows in the settings whether a key of Immich is saved: dots in the
/// empty field, and the button that forgets it.
fn show_immich_key(field: &gtk::PasswordEntry, forget: &gtk::Button, saved: bool) {
    field.set_placeholder_text(saved.then_some("••••••••"));
    forget.set_visible(saved);
}

/// The day of a line of the Import page, or its first and last days when it
/// runs past midnight.
fn days_said(group: &ShootingGroup) -> String {
    match group.files.last().map(|file| file.taken_at.date()) {
        Some(last) if last != group.day => format!("{} – {last}", group.day),
        _ => group.day.to_string(),
    }
}

/// How long the window may be held by one message before it is told.
const HELD_TOO_LONG: Duration = Duration::from_millis(300);

/// How far the tick buttons of the Import page stand from the right edge.
const TICKS_FROM_THE_EDGE: i32 = 6;

/// The buttons that tick all the boxes of a list, none of them, or the
/// others.
fn tick_buttons(sender: &Sender<Message>, asked: fn(Tick) -> Message) -> gtk::Box {
    // Joined, as one control with three parts.
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    buttons.add_css_class("linked");
    buttons.set_valign(gtk::Align::Center);
    for (tick, icon, tooltip) in [
        (
            Tick::All,
            "rangee-tick-all-symbolic",
            tr("Tick every box of this list"),
        ),
        (
            Tick::None,
            "rangee-tick-none-symbolic",
            tr("Untick every box of this list"),
        ),
        (
            Tick::Invert,
            "rangee-tick-invert-symbolic",
            tr("Tick the boxes that are not ticked, and untick the others"),
        ),
    ] {
        let button = gtk::Button::from_icon_name(icon);
        button.set_tooltip_text(Some(&tooltip));
        let sender = sender.clone();
        button.connect_clicked(move |_| post(&sender, asked(tick)));
        buttons.append(&button);
    }
    buttons
}

fn text_button(
    sender: &Sender<Message>,
    label: String,
    message: impl Fn() -> Message + 'static,
) -> gtk::Button {
    let button = gtk::Button::with_label(&label);
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    button
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(child));
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller
}

/// A field for a text over several lines, as high as what it holds. The
/// field itself tells its height too late, at times none or that of the
/// whole panel: an unseen label under it, with the same text, gives the
/// height, and the field is in a frame that asks for none.
pub fn as_high_as_its_text(entry: &gtk::TextView) -> gtk::Overlay {
    let height = gtk::Label::new(None);
    height.add_css_class("field-height");
    height.set_wrap(true);
    height.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    height.set_xalign(0.0);
    // A last empty line has no height of its own in a label.
    let text_in = |buffer: &gtk::TextBuffer| {
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        format!("{text}\u{200b}")
    };
    height.set_text(&text_in(&entry.buffer()));
    let grown = height.downgrade();
    entry.buffer().connect_changed(move |buffer| {
        if let Some(height) = grown.upgrade() {
            height.set_text(&text_in(buffer));
        }
    });
    let field = gtk::Overlay::new();
    field.set_child(Some(&height));
    let frame = scrolled(entry);
    frame.set_vexpand(false);
    frame.add_css_class("field");
    field.add_overlay(&frame);
    field
}

fn page_box() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page
}

fn left_label(text: &str, css_class: Option<&str>) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    if let Some(css_class) = css_class {
        label.add_css_class(css_class);
    }
    label
}

/// The dots of the two grips of the window, the one that moves it and the
/// one that resizes it: how far apart, how big, and how strong their ink is.
const GRIP_STEP: f64 = 5.0;
const GRIP_DOT_RADIUS: f64 = 1.6;
const GRIP_INK: f64 = 0.35;

/// The room to move the window by, at the start of its header: six dots,
/// two across and three down, as those of the grip that resizes it.
fn move_grip() -> gtk::DrawingArea {
    const COLUMNS: i32 = 2;
    const ROWS: i32 = 3;
    let grip = gtk::DrawingArea::new();
    grip.set_content_width((f64::from(COLUMNS) * GRIP_STEP) as i32);
    grip.set_content_height((f64::from(ROWS) * GRIP_STEP) as i32);
    grip.set_valign(gtk::Align::Center);
    grip.set_tooltip_text(Some(&tr("Drag here to move the window")));
    grip.set_draw_func(|grip, context, _, _| {
        let ink = grip.color();
        context.set_source_rgba(
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
            GRIP_INK,
        );
        for row in 0..ROWS {
            for column in 0..COLUMNS {
                let x = (f64::from(column) + 0.5) * GRIP_STEP;
                let y = (f64::from(row) + 0.5) * GRIP_STEP;
                context.arc(x, y, GRIP_DOT_RADIUS, 0.0, std::f64::consts::TAU);
                // Drawing into a widget only fails once the widget is gone.
                let _ = context.fill();
            }
        }
    });
    grip
}

/// The corner to pull the window bigger by: six dots in a triangle, three
/// along the bottom, then two, then one. The window's edges resize it too,
/// but a grip is the one that can be seen.
fn resize_grip(window: &adw::ApplicationWindow) -> gtk::DrawingArea {
    const ROWS: i32 = 3;
    const STEP: f64 = GRIP_STEP;
    const DOT_RADIUS: f64 = GRIP_DOT_RADIUS;
    // Clear of the widget's own edge, so no dot is half a dot.
    const INSET: f64 = 2.0;
    let side = INSET + f64::from(ROWS) * STEP;

    let grip = gtk::DrawingArea::new();
    grip.set_content_width(side as i32);
    grip.set_content_height(side as i32);
    grip.set_halign(gtk::Align::End);
    grip.set_valign(gtk::Align::End);
    grip.set_cursor_from_name(Some("se-resize"));
    grip.set_tooltip_text(Some(&tr("Drag to resize the window")));

    let lit = Rc::new(Cell::new(false));
    let shown = lit.clone();
    grip.set_draw_func(move |grip, context, _, _| {
        // A handle, not a thing to read: fainter than text, a step up under
        // the pointer.
        let ink = grip.color();
        let strength = if shown.get() { 0.7 } else { GRIP_INK };
        context.set_source_rgba(
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
            strength,
        );
        for row in 0..ROWS {
            for column in 0..ROWS - row {
                let x = side - STEP / 2.0 - f64::from(column) * STEP;
                let y = side - STEP / 2.0 - f64::from(row) * STEP;
                context.arc(x, y, DOT_RADIUS, 0.0, std::f64::consts::TAU);
                // Drawing into a widget only fails once the widget is gone.
                let _ = context.fill();
            }
        }
    });
    let pointer = gtk::EventControllerMotion::new();
    let (entered, entered_grip) = (lit.clone(), grip.clone());
    pointer.connect_enter(move |_, _, _| {
        entered.set(true);
        entered_grip.queue_draw();
    });
    let (left, left_grip) = (lit, grip.clone());
    pointer.connect_leave(move |_| {
        left.set(false);
        left_grip.queue_draw();
    });
    grip.add_controller(pointer);

    // The resizing itself is the desktop's: it is only told where it starts.
    let press = gtk::GestureClick::new();
    let (window, pressed_grip) = (window.clone(), grip.clone());
    press.connect_pressed(move |press, _, x, y| {
        let Some(toplevel) = window.surface().and_downcast::<gdk::Toplevel>() else {
            return;
        };
        let Some(place) =
            pressed_grip.compute_point(&window, &gtk::graphene::Point::new(x as f32, y as f32))
        else {
            return;
        };
        let (offset_x, offset_y) = window.surface_transform();
        toplevel.begin_resize(
            gdk::SurfaceEdge::SouthEast,
            press.device().as_ref(),
            press.current_button() as i32,
            f64::from(place.x()) + offset_x,
            f64::from(place.y()) + offset_y,
            press.current_event_time(),
        );
    });
    grip.add_controller(press);
    grip
}

/// A tab of the settings: its lines in groups, each group a card under
/// its heading, as the settings of GNOME are laid out.
struct SettingRows {
    column: gtk::Box,
    /// The card lines are being added to, until a heading or a note.
    card: RefCell<Option<gtk::ListBox>>,
}

impl SettingRows {
    fn new() -> SettingRows {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_margin_bottom(18);
        SettingRows {
            column,
            card: RefCell::default(),
        }
    }

    /// Starts a group of lines under a heading.
    fn heading(&self, text: &str) {
        let heading = left_label(text, Some("heading"));
        heading.set_margin_top(18);
        self.column.append(&heading);
        self.card.replace(None);
    }
}

/// A list of the models of Ollama, and the names it holds. A choice is told
/// unless rangée itself is `filling` the list.
fn model_list(
    sender: &Sender<Message>,
    filling: &Rc<Cell<bool>>,
    tooltip: &str,
    chosen: fn(String) -> Message,
) -> (gtk::DropDown, gtk::StringList) {
    let names = gtk::StringList::new(&[]);
    let list = gtk::DropDown::new(Some(names.clone()), gtk::Expression::NONE);
    list.set_tooltip_text(Some(tooltip));
    let (sender, filling) = (sender.clone(), filling.clone());
    list.connect_selected_notify(move |list| {
        let model = list
            .selected_item()
            .and_downcast::<gtk::StringObject>()
            .filter(|_| !filling.get());
        if let Some(model) = model {
            post(&sender, chosen(model.string().to_string()));
        }
    });
    (list, names)
}

/// Adds a line to the settings: what is set, then its control.
fn setting_line(
    table: &SettingRows,
    name: &impl IsA<gtk::Widget>,
    control: &impl IsA<gtk::Widget>,
) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line.set_margin_start(12);
    line.set_margin_end(12);
    name.set_hexpand(true);
    line.append(name);
    line.append(control);
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_child(Some(&line));
    let mut card = table.card.borrow_mut();
    card.get_or_insert_with(|| {
        let card = gtk::ListBox::new();
        card.set_selection_mode(gtk::SelectionMode::None);
        card.add_css_class("boxed-list");
        table.column.append(&card);
        card
    })
    .append(&row);
}

/// Adds something as wide as the settings, under the lines before it: a
/// note about them, or what does not fit a line.
fn setting_span(table: &SettingRows, widget: &impl IsA<gtk::Widget>) {
    table.column.append(widget);
    table.card.replace(None);
}

fn setting_note(text: &str) -> gtk::Label {
    let note = left_label(text, Some("dim-label"));
    note.set_wrap(true);
    note.set_max_width_chars(80);
    note
}

/// A list of choices of the settings table, as wide as the others.
fn setting_list(lists: &gtk::SizeGroup, names: &[&str]) -> gtk::DropDown {
    let list = gtk::DropDown::from_strings(names);
    list.set_halign(gtk::Align::Start);
    list.set_valign(gtk::Align::Center);
    lists.add_widget(&list);
    list
}

/// The local day and time of a UTC timestamp written by rangée, as
/// `2026-12-17 15:40`.
pub fn local_time(utc: &str) -> Option<String> {
    let time = chrono::NaiveDateTime::parse_from_str(utc, "%Y-%m-%dT%H:%M:%SZ").ok()?;
    Some(
        time.and_utc()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    )
}

/// What follows "already imported" to say when: nothing when it is unknown.
fn on_day(imported_at: Option<&str>) -> String {
    match imported_at.and_then(local_time) {
        Some(when) => format!(" {} {when}", tr("on")),
        None => String::new(),
    }
}

/// How much of a drive is used, from 0 to 1.
fn used_share(total: u64, free: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    total.saturating_sub(free) as f64 / total as f64
}

/// A small pie beside the room of a drive: the filled part is what is used.
fn space_pie(used: f64) -> gtk::DrawingArea {
    let pie = gtk::DrawingArea::new();
    pie.set_content_width(PIE_SIZE);
    pie.set_content_height(PIE_SIZE);
    pie.set_valign(gtk::Align::Center);
    pie.set_draw_func(move |pie, context, width, height| {
        let colour = pie.color();
        let (red, green, blue) = (
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
        );
        let (across, down) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        let radius = across.min(down) - 0.5;
        let top = -std::f64::consts::FRAC_PI_2;
        // What is free is a faint disc; what is used, a full slice from the
        // top, clockwise.
        context.set_source_rgba(red, green, blue, 0.2);
        context.arc(across, down, radius, 0.0, std::f64::consts::TAU);
        // Drawing into a widget only fails once the widget is gone.
        let _ = context.fill();
        context.set_source_rgba(red, green, blue, 0.75);
        context.move_to(across, down);
        context.arc(
            across,
            down,
            radius,
            top,
            top + used * std::f64::consts::TAU,
        );
        context.close_path();
        let _ = context.fill();
    });
    pie
}

/// What the bar of the photos says of the selection: how many photos it
/// holds, when it holds several.
fn selected_text(selected: u64) -> Option<String> {
    (selected > 1).then(|| format!("{selected} {}", tr("selected")))
}

/// What the task that records what is said of faces is called: of that
/// many faces, or of all those of a person when they are renamed.
fn people_task_title(faces: Option<usize>) -> String {
    match faces {
        Some(faces) => format!("{} — {faces} {}", tr("Recording faces"), tr("faces")),
        None => tr("Renaming a person"),
    }
}

/// The page of the photos of a person: a search by their name.
fn person_photos(name: &str) -> Place {
    Place::Search(format!("person:\"{name}\""))
}

/// The lines of the people of a drive in the left panel: those named,
/// with their faces counted and a "?" when more may be theirs, then the
/// groups of faces nobody named that hold several, the faces like no
/// other together, and those set aside.
/// The lines of the cameras in the left panel: each camera with the photos
/// it took, and under it its lenses, then its photos that say no lens.
/// Last come the photos and films that do not say what took them. No line
/// at all while no photo says what took it.
fn camera_lines(
    cameras: &[(String, u64)],
    lenses: &[(String, Option<String>, u64)],
    silent: u64,
) -> Vec<Line> {
    let mut lines = Vec::new();
    for (camera, photos) in cameras {
        // The whole name: an X-T3 is not an X-T30.
        let taken_with = format!("camera:=\"{camera}\"");
        let search = Place::Search(taken_with.clone());
        lines.push(Line::counted(camera.clone(), *photos, search, 0));
        for (_, lens, photos) in lenses.iter().filter(|(of, ..)| of == camera) {
            let (label, search) = match lens {
                Some(lens) => (lens.clone(), format!("{taken_with} lens:=\"{lens}\"")),
                None => (tr("Unknown lens"), format!("{taken_with} lens:none")),
            };
            lines.push(Line::counted(label, *photos, Place::Search(search), 1));
        }
    }
    if !lines.is_empty() && silent > 0 {
        lines.push(Line::counted(
            tr("Unknown camera"),
            silent,
            Place::Search("camera:none".to_string()),
            0,
        ));
    }
    lines
}

/// A keyword with how many photos have it, under the name shown.
type Named<'a> = (String, &'a (String, u64));

/// The keywords of a drive as a tree: branches, their groups, then the
/// keywords, each with how many photos. `under` counts those of a branch, or
/// of a group. The unsorted ones come last.
fn keyword_lines(
    keywords: &[(String, u64)],
    tree: &KeywordTree,
    under: &HashMap<(Branch, String), u64>,
    language: &str,
) -> Vec<Line> {
    let mut lines = Vec::new();
    let words: Vec<&str> = keywords.iter().map(|(word, _)| word.as_str()).collect();
    // Each under the name shown, sorted by it.
    let mut named: Vec<Named> = keywords::told_apart(&words, language)
        .into_iter()
        .zip(keywords)
        .collect();
    named.sort_by_key(|(name, _)| name.to_lowercase());
    for branch in Branch::ALL {
        let mut groups: BTreeMap<(String, &str), Vec<&Named>> = BTreeMap::new();
        for keyword in &named {
            let (of, group) = tree.place(&keyword.1.0);
            if of == branch {
                // Sorted by the name shown; no group sorts first.
                let shown = match group {
                    "" => String::new(),
                    _ => group_name(group).to_lowercase(),
                };
                groups.entry((shown, group)).or_default().push(keyword);
            }
        }
        if groups.is_empty() {
            continue;
        }
        let line_of = |group: &str, name: String, indent: i32| {
            let key = (branch, group.to_string());
            let photos = under.get(&key).copied().unwrap_or(0);
            Line::counted(name, photos, Place::KeywordGroup(branch, key.1), indent)
        };
        lines.push(line_of("", branch_name(branch), 0));
        // The groups first: the keywords right under the branch would
        // otherwise be read as those of its last group.
        let alone = groups.remove(&(String::new(), ""));
        for ((_, group), keywords) in groups {
            lines.push(line_of(group, group_name(group), 1));
            lines.extend(keywords.into_iter().map(|(name, (word, photos))| {
                Line::counted(name.clone(), *photos, Place::Keyword(word.clone()), 2)
            }));
        }
        lines.extend(alone.into_iter().flatten().map(|(name, (word, photos))| {
            Line::counted(name.clone(), *photos, Place::Keyword(word.clone()), 1)
        }));
    }
    lines
}

/// The keywords of photos as the tree the filter offers.
fn keywords_offered<'a>(
    said: impl Iterator<Item = &'a Annotations>,
    tree: &KeywordTree,
) -> Vec<Branching> {
    let words: BTreeMap<String, &String> = said
        .flat_map(|said| &said.keywords)
        .map(|word| (one_case(word), word))
        .collect();
    let words: Vec<(String, u64)> = words.into_values().map(|word| (word.clone(), 0)).collect();
    branching(
        &keyword_lines(&words, tree, &HashMap::new(), keywords::language()),
        0,
    )
}

/// The lines of a tree that are `level` deep, each with those under it.
fn branching(lines: &[Line], level: i32) -> Vec<Branching> {
    lines
        .chunk_by(|_, next| next.indent > level)
        .map(|chunk| {
            let under = branching(&chunk[1..], level + 1);
            let words = match &chunk[0].place {
                Some(Place::Keyword(word)) => BTreeSet::from([one_case(word)]),
                _ => under.iter().flat_map(|line| line.words.clone()).collect(),
            };
            Branching {
                name: chunk[0].label.clone(),
                words,
                under,
            }
        })
        .collect()
}

/// The name and the count in a label that `people_lines` wrote for
/// someone with faces that may be theirs, as in `Sarah (+2 ?)`.
fn waiting_faces(label: &str) -> Option<(&str, &str)> {
    let (name, rest) = label.rsplit_once(" (+")?;
    let count = rest.strip_suffix(" ?)")?;
    (!count.is_empty() && count.chars().all(|c| c.is_ascii_digit())).then_some((name, count))
}

/// The label of a line as markup. The faces that may be someone's stand
/// out: they are waiting for a yes or a no.
fn label_markup(label: &str) -> String {
    let Some((name, count)) = waiting_faces(label) else {
        return glib::markup_escape_text(label).to_string();
    };
    let accent = adw::StyleManager::default().accent_color_rgba();
    let part = |value: f32| (value * 255.0).round() as u8;
    format!(
        "{} <span foreground=\"#{:02x}{:02x}{:02x}\">+{count} ?</span>",
        glib::markup_escape_text(name),
        part(accent.red()),
        part(accent.green()),
        part(accent.blue()),
    )
}

fn people_lines(people: &People) -> Vec<Line> {
    let face_line = |label: String, faces: usize, set: FaceSet| {
        Line::counted(label, faces as u64, Place::Faces(set), 0)
    };
    let mut lines: Vec<Line> = people
        .named
        .iter()
        .map(|person| {
            let label = match person.maybe {
                0 => person.name.clone(),
                maybe => format!("{} (+{maybe} ?)", person.name),
            };
            face_line(label, person.faces, FaceSet::Person(person.name.clone()))
        })
        .collect();
    let mut alone = 0;
    for (group, faces) in &people.groups {
        if *faces == 1 {
            alone += 1;
        } else {
            let set = FaceSet::Group(*group);
            lines.push(face_line(crate::place::face_set_label(&set), *faces, set));
        }
    }
    for (set, faces) in [
        (FaceSet::Alone, alone),
        (FaceSet::SetAside, people.set_aside),
    ] {
        if faces > 0 {
            lines.push(face_line(crate::place::face_set_label(&set), faces, set));
        }
    }
    lines
}

/// The lines of the left panel's Places: each country, its cities and their
/// districts, with their photos counted, then the photos at places without
/// a name, then those without a position: the ones that have nothing to
/// borrow, the `can_borrow` ones and the `refused` ones, the last two being
/// counted among `counts` as without a position.
/// Each line is its name, its number of photos, where it leads and how far
/// it is indented.
fn place_lines(
    counts: &[(Whereabouts, u64)],
    can_borrow: u64,
    refused: u64,
) -> Vec<(String, u64, Place, i32)> {
    let mut named: Vec<(&rangee_core::places::PlaceName, u64)> = counts
        .iter()
        .filter_map(|(whereabouts, photos)| match whereabouts {
            Whereabouts::Named(name) => Some((name, *photos)),
            Whereabouts::Unnamed | Whereabouts::NoPosition => None,
        })
        .collect();
    named.sort_by_key(|(name, _)| {
        (
            name.country.to_lowercase(),
            name.city.to_lowercase(),
            name.district.to_lowercase(),
        )
    });
    let total = |matches: &dyn Fn(&rangee_core::places::PlaceName) -> bool| -> u64 {
        named
            .iter()
            .filter(|(name, _)| matches(name))
            .map(|(_, photos)| photos)
            .sum()
    };
    let mut lines: Vec<(String, u64, Place, i32)> = Vec::new();
    let (mut country, mut city) = (None, None);
    for (name, photos) in &named {
        if country != Some(&name.country) {
            country = Some(&name.country);
            city = None;
            lines.push((
                country_label(&name.country),
                total(&|other| other.country == name.country),
                Place::TakenAt {
                    country: name.country.clone(),
                    city: None,
                    district: None,
                },
                0,
            ));
        }
        // Photos of a country that tell no town are in its count only.
        if name.city.is_empty() {
            continue;
        }
        if city != Some(&name.city) {
            city = Some(&name.city);
            lines.push((
                name.city.clone(),
                total(&|other| other.country == name.country && other.city == name.city),
                Place::TakenAt {
                    country: name.country.clone(),
                    city: Some(name.city.clone()),
                    district: None,
                },
                1,
            ));
        }
        if !name.district.is_empty() {
            lines.push((
                name.district.clone(),
                *photos,
                Place::TakenAt {
                    country: name.country.clone(),
                    city: Some(name.city.clone()),
                    district: Some(name.district.clone()),
                },
                2,
            ));
        }
    }
    let count = |whereabouts: Whereabouts| {
        counts
            .iter()
            .find(|(known, _)| *known == whereabouts)
            .map_or(0, |(_, photos)| *photos)
    };
    let nothing_to_borrow = count(Whereabouts::NoPosition).saturating_sub(can_borrow + refused);
    for (label, photos, place) in [
        (
            tr("Not named yet"),
            count(Whereabouts::Unnamed),
            Place::UnnamedPlaces,
        ),
        (tr("No position"), nothing_to_borrow, Place::NoPosition),
        // Short names: the panel is narrow, and the page says the rest.
        (tr("Can borrow"), can_borrow, Place::CanBorrow),
        (tr("Refused"), refused, Place::BorrowingRefused),
    ] {
        if photos > 0 {
            lines.push((label, photos, place, 0));
        }
    }
    lines
}

/// The album name typed on the Import page when none of the lines to import
/// was given it: most likely, assigning it was forgotten.
fn forgotten_album(typed: &str, assigned: &[&str]) -> Option<String> {
    let typed = typed.trim();
    let given = assigned
        .iter()
        .any(|album| album.to_lowercase() == typed.to_lowercase());
    (!typed.is_empty() && !given).then(|| typed.to_string())
}

/// The albums given to lines of the Import page that are not selected, each
/// once: most likely, ticking those lines was forgotten. Each line is whether
/// it is selected, its album, empty when it has none, and whether the drive
/// already holds all of it: such a line is left unticked on purpose, and
/// nothing was forgotten there.
fn albums_left_out(lines: &[(bool, String, bool)]) -> Vec<String> {
    let mut albums: Vec<String> = Vec::new();
    for (selected, album, imported) in lines {
        let album = album.trim();
        if !selected && !imported && !album.is_empty() && !albums.iter().any(|known| known == album)
        {
            albums.push(album.to_string());
        }
    }
    albums
}

/// How many selected photos, at most, have their files read to tell what
/// the camera wrote in them.
const INFO_FILES_AT_MOST: usize = 50;

/// How often the working drive is asked how it is, in seconds: every hour.
const HEALTH_CHECK_EVERY: u32 = 3600;

/// What is wrong with a drive, in words.
fn worry_text(worry: &Worry) -> String {
    match worry {
        Worry::Failing => tr("the drive says it is failing"),
        Worry::MoreBadSectors { before, now } => format!(
            "{} ({before} → {now})",
            tr("more damaged areas than at the last check")
        ),
        Worry::AttributesFailing(count) => {
            format!("{count} {}", tr("of its measures are beyond their limit"))
        }
        Worry::SelfTestFailed(result) => {
            format!("{} ({result})", tr("its last self-test found a fault"))
        }
    }
}

/// The line about its health on the card of a drive.
fn health_summary(health: &Health, worries: &[Worry]) -> String {
    let state = if worries.is_empty() {
        tr("Health: good")
    } else {
        tr("Health: problem reported")
    };
    match health.temperature {
        Some(degrees) => format!("{state} — {degrees:.0} °C"),
        None => state,
    }
}

/// Everything the drive says of its health, for the tooltip of that line.
fn health_details(health: &Health, worries: &[Worry]) -> String {
    let mut lines: Vec<String> = worries.iter().map(worry_text).collect();
    lines.push(format!("{}: {}", tr("Damaged areas"), health.bad_sectors));
    lines.push(format!(
        "{}: {}",
        tr("Measures beyond their limit, now / in the past"),
        format_args!(
            "{} / {}",
            health.failing_attributes, health.failed_in_the_past
        )
    ));
    lines.push(format!("{}: {}", tr("Last self-test"), health.self_test));
    lines.push(format!(
        "{}: {} h",
        tr("Powered on"),
        health.powered_on_hours
    ));
    lines.join("\n")
}

/// A length of time in words, rounded: it is an estimate.
fn how_long(seconds: u64) -> String {
    let minutes = (seconds + 30) / 60;
    if seconds < 60 {
        tr("less than a minute")
    } else if minutes < 60 {
        format!("{} {minutes} min", tr("about"))
    } else {
        format!("{} {} h {:02} min", tr("about"), minutes / 60, minutes % 60)
    }
}

/// What a card shows when it has no pictures: a large icon of what the drive
/// is, and what to do to see its photos. As large as the four pictures.
fn away_tiles(icon: &str, hint: &str) -> gtk::Grid {
    let picture = gtk::Image::from_icon_name(icon);
    picture.set_pixel_size(TILE_SIZE * 3 / 4);
    picture.add_css_class("dim-label");
    let words = gtk::Label::new(Some(hint));
    words.set_wrap(true);
    // A long hint takes a second line rather than widen every card.
    words.set_max_width_chars(CARD_TEXT_WIDTH);
    words.set_justify(gtk::Justification::Center);
    let both = gtk::Box::new(gtk::Orientation::Vertical, 12);
    both.set_valign(gtk::Align::Center);
    both.set_margin_start(CARD_PADDING);
    both.set_margin_end(CARD_PADDING);
    both.append(&picture);
    both.append(&words);
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
    whole.add_css_class("home-tile");
    whole.add_css_class("missing");
    whole.set_size_request(2 * TILE_SIZE + TILE_GAP, 2 * TILE_SIZE + TILE_GAP);
    both.set_vexpand(true);
    whole.append(&both);
    whole.set_hexpand(true);
    // Said, or it would take what its content asks for: the room left below.
    whole.set_vexpand(false);
    let tiles = gtk::Grid::new();
    tiles.attach(&whole, 0, 0, 1, 1);
    tiles
}

/// The network address of a folder the system reaches through a Windows
/// share, read from its path: the system names such a folder after the
/// server and the share, and cannot tell the address itself while the share
/// is not connected. `None` for any other folder.
fn network_address(path: &Path) -> Option<String> {
    let named = path
        .iter()
        .filter_map(|part| part.to_str())
        .find_map(|part| part.strip_prefix("smb-share:"))?;
    let value = |key: &str| {
        named
            .split(',')
            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
    };
    Some(format!("smb://{}/{}", value("server")?, value("share")?))
}

/// Of the plugged-in drives that hold no library, those rangée knows: the
/// ones used before. Any other disk or key plugged into the computer is none
/// of its business, and is not shown.
fn known_drives(without_library: Vec<PathBuf>, recents: &[PathBuf]) -> Vec<PathBuf> {
    without_library
        .into_iter()
        .filter(|root| recents.contains(root))
        .collect()
}

/// The drives the home page shows as working drives, connected or not:
/// those used before, latest first, then the others that are plugged in. A
/// drive used before that is plugged in but no longer holds a library (it
/// was emptied) is left out: it is shown once, as not being a working drive
/// yet.
fn working_drives<'a>(
    recents: &'a [PathBuf],
    libraries: &'a [PathBuf],
    emptied_or_new: &[PathBuf],
) -> Vec<&'a PathBuf> {
    recents
        .iter()
        .filter(|root| !emptied_or_new.contains(root))
        .chain(libraries.iter().filter(|root| !recents.contains(root)))
        .collect()
}

/// What an import says of the photos of an album, from the title, the
/// caption and the keywords typed for it: a field left empty says nothing.
fn said_at_import(typed: &[String; 3]) -> rangee_core::albums::Change {
    let [title, caption, words] = typed;
    let text = |typed: &String| Some(typed.trim().to_string()).filter(|text| !text.is_empty());
    rangee_core::albums::Change {
        title: text(title),
        caption: text(caption),
        add_keywords: keywords::change(&[], words, keywords::language()).0,
        ..Default::default()
    }
}

/// Whether a drive that another computer marked as in use may be taken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taking {
    /// Opened by rangée itself, as at launch: such a drive is left alone.
    Never,
    /// Opened by the user, who is asked.
    Asked,
    /// The user was asked, and takes it.
    Decided,
}

/// Which computer marked a drive as in use, and since when, for the user
/// to recognise it. A mark may say neither.
fn in_use_by(mark: &rangee_core::in_use::InUse) -> String {
    let name = if mark.name.is_empty() {
        tr("A computer that does not say its name")
    } else {
        mark.name.clone()
    };
    match local_time(&mark.since) {
        Some(since) => format!("{name}, {} {since}", tr("since")),
        None => name,
    }
}

/// How much a place photos are published to holds.
fn holds_summary(count: u64) -> String {
    format!(
        "{count} {}",
        ngettext(
            "photo or film there",
            "photos and films there",
            count as u32
        )
    )
}

/// How many photos of the active drive were sent to a place.
fn sent_summary(count: usize) -> String {
    format!("{count} {}", tr("sent from the active drive"))
}

/// What the home page says a working drive is. One that holds the same
/// library as the active drive is a synced one, whether or not they hold
/// the same photos today.
/// What each level of a photo is called, in the order of
/// `rangee_core::quality::levels`.
fn level_names() -> [String; rangee_core::quality::LEVELS] {
    [
        tr("Sharpness"),
        tr("Sharpest area"),
        tr("Eyes sharpness"),
        tr("Smile"),
        tr("Eyes open"),
        tr("Highlights kept"),
        tr("Shadows kept"),
        tr("Exposure"),
        tr("Contrast"),
        tr("Little grain"),
        tr("Straight"),
    ]
}

/// What was measured for each level, as written beside its bar; a dash
/// where the photo has no face, or where nothing is known.
fn level_values(
    measures: &rangee_core::quality::Measures,
) -> [String; rangee_core::quality::LEVELS] {
    let or_dash = |value: Option<String>| value.unwrap_or_else(|| "—".to_string());
    let of_face = |value: fn(&rangee_core::faces::FaceMeasures) -> String| {
        or_dash(measures.face.as_ref().map(value))
    };
    [
        format!("{:.0}", measures.sharpness),
        format!("{:.0}", measures.sharpest_areas),
        of_face(|face| format!("{:.0}", face.eyes_sharpness)),
        of_face(|face| format!("{:.2}", face.smile)),
        of_face(|face| format!("{:.2}", face.eyes_open)),
        format!("{:.1} %", 100.0 - measures.blown),
        format!("{:.1} %", 100.0 - measures.crushed),
        format!("{:.0}", measures.brightness),
        format!("{:.0}", measures.contrast),
        or_dash(measures.grain.map(|grain| format!("{grain:.1}"))),
        or_dash(measures.leans.map(|leans| format!("{leans:.1}°"))),
    ]
}

/// One level of a photo: its icon, its name, what was measured, and a bar
/// that tells where it stands in its album.
fn level_line(index: usize, name: &str, value: &str, level: Option<f64>) -> gtk::Box {
    let words = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let name = left_label(name, Some("caption"));
    name.set_hexpand(true);
    words.append(&level_icons::picture(index));
    words.append(&name);
    words.append(&left_label(value, Some("caption")));
    let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
    line.append(&words);
    let bar = gtk::DrawingArea::new();
    bar.set_content_height(PANEL_BAR);
    bar.set_draw_func(move |bar, context, width, height| {
        let ink = bar.color();
        let ink = (ink.red().into(), ink.green().into(), ink.blue().into());
        let size = (f64::from(width), f64::from(height));
        draw_bar(context, level, (0.0, 0.0), size, ink);
    });
    line.append(&bar);
    line
}

/// How thick a bar of the right panel is.
const PANEL_BAR: i32 = 8;
const WEB_WIDTH: i32 = 260;
const WEB_HEIGHT: i32 = 170;
/// How far aside a spoke points, of 1, for its name to be written on that
/// side; the gap between a name and what is beside it; and the smallest web drawn
/// when the names are long.
const WEB_SIDE: f64 = 0.2;
const WEB_GAP: f64 = 4.0;
const WEB_SMALLEST: f64 = 30.0;
/// The least from a name to the web, for the dotted line to be seen.
const WEB_POINTER: f64 = 8.0;
const WEB_FONT: f64 = 10.0;
/// The least from one name to the next.
const WEB_LINE: f64 = 13.0;
/// The icon of a level before its name around a web, and the gap between.
const WEB_ICON: f64 = 10.0;
const ICON_GAP: f64 = 3.0;
/// An icon around a web without names, and the room left free around it.
const LONE_ICON: f64 = 14.0;
const ICON_MARGIN: f64 = 5.0;
/// Smaller, an icon says nothing.
const SMALLEST_ICON: f64 = 7.0;
/// The green of what is good, as on the labels.
const WEB_INK: Ink = (0.149, 0.635, 0.412);

/// The colour of the rings and spokes of a spider web, or of its names.
type Ink = (f64, f64, f64);

/// Draws a spider web of the levels of a photo around a centre: one spoke
/// for each, the further from the centre the better. A level the photo
/// lacks stays at the centre.
fn draw_web(
    context: &gtk::cairo::Context,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    (across, down): (f64, f64),
    radius: f64,
    ink: Ink,
) {
    let spoke = |index: usize, reach: f64| {
        let angle = web_angle(index);
        (
            across + radius * reach * angle.cos(),
            down + radius * reach * angle.sin(),
        )
    };
    // Drawing into a widget only fails once the widget is gone.
    context.set_line_width(1.0);
    context.set_source_rgba(ink.0, ink.1, ink.2, 0.25);
    for ring in [1.0 / 3.0, 2.0 / 3.0, 1.0] {
        context.new_sub_path();
        context.arc(across, down, radius * ring, 0.0, std::f64::consts::TAU);
        let _ = context.stroke();
    }
    for index in 0..levels.len() {
        let (x, y) = spoke(index, 1.0);
        context.move_to(across, down);
        context.line_to(x, y);
    }
    let _ = context.stroke();
    for (index, level) in levels.iter().enumerate() {
        let (x, y) = spoke(index, level.unwrap_or(0.0));
        if index == 0 {
            context.move_to(x, y);
        } else {
            context.line_to(x, y);
        }
    }
    context.close_path();
    context.set_source_rgba(WEB_INK.0, WEB_INK.1, WEB_INK.2, 0.45);
    let _ = context.fill_preserve();
    context.set_source_rgba(WEB_INK.0, WEB_INK.1, WEB_INK.2, 1.0);
    let _ = context.stroke();
}

/// Where the spoke of a level points: the first one up, the others
/// clockwise.
fn web_angle(index: usize) -> f64 {
    std::f64::consts::TAU * index as f64 / rangee_core::quality::LEVELS as f64
        - std::f64::consts::FRAC_PI_2
}

/// The levels of a photo as a spider web with the name of each level.
fn spider_web(levels: [Option<f64>; rangee_core::quality::LEVELS]) -> gtk::DrawingArea {
    let web = gtk::DrawingArea::new();
    web.set_content_width(WEB_WIDTH);
    web.set_content_height(WEB_HEIGHT);
    web.set_draw_func(move |web, context, width, height| {
        let colour = web.color();
        let ink = (
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
        );
        let (width, height) = (f64::from(width), f64::from(height));
        let centre = (width / 2.0, height / 2.0);
        draw_fitting_web(context, &levels, centre, (width, height), WEB_SMALLEST, ink);
    });
    web
}

/// How wide the name of each level is around a web, with its icon.
fn web_name_wides(context: &gtk::cairo::Context) -> [f64; rangee_core::quality::LEVELS] {
    context.set_font_size(WEB_FONT);
    level_names().map(|name| {
        // Measuring only fails once the widget is gone.
        let name = context.text_extents(&name);
        WEB_ICON + ICON_GAP + name.map_or(0.0, |size| size.x_advance())
    })
}

/// How far from the centre of a web of this radius its two columns of names
/// must be for each name to stand clear of the web and of its spoke.
fn web_column(wides: &[f64; rangee_core::quality::LEVELS], radius: f64) -> f64 {
    let heights = web_name_heights(radius);
    (1..wides.len())
        .map(|index| {
            let spoke = radius * web_angle(index).cos().abs();
            let web = (radius.powi(2) - heights[index].powi(2)).max(0.0).sqrt();
            wides[index] + WEB_POINTER + spoke.max(web)
        })
        .fold(0.0, f64::max)
}

/// The largest web that fits with its names in a room of this size, none
/// when it would be smaller than `smallest`.
fn named_web_radius(
    wides: &[f64; rangee_core::quality::LEVELS],
    (width, height): (f64, f64),
    smallest: f64,
) -> Option<f64> {
    let mut radius = height / 2.0 - WEB_GAP - WEB_LINE;
    while radius >= smallest {
        if web_column(wides, radius) <= width / 2.0 {
            return Some(radius);
        }
        radius -= 1.0;
    }
    None
}

/// How far below the centre of a web the name of each level is. Those of
/// each side are equally spaced, the first and the last as high as the end
/// of their spokes.
fn web_name_heights(radius: f64) -> [f64; rangee_core::quality::LEVELS] {
    let end = |index: usize| radius * web_angle(index).sin();
    let half = rangee_core::quality::LEVELS / 2;
    let step = (end(half) - end(1)) / (half - 1) as f64;
    std::array::from_fn(|index| match index {
        0 => end(0) - WEB_GAP - WEB_LINE / 2.0,
        // Down the right side, then up the left one.
        _ if index <= half => end(1) + step * (index - 1) as f64,
        _ => end(1) + step * (rangee_core::quality::LEVELS - 1 - index) as f64,
    })
}

/// Draws a web in a room of this size around a centre: with the names of
/// its levels when it is then no smaller than `smallest`, else with their icons alone, else bare.
fn draw_fitting_web(
    context: &gtk::cairo::Context,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    centre: (f64, f64),
    (width, height): (f64, f64),
    smallest: f64,
    ink: Ink,
) {
    let wides = web_name_wides(context);
    let column = width / 2.0;
    if let Some(radius) = named_web_radius(&wides, (width, height), smallest) {
        draw_named_web(context, levels, centre, radius, (column, &wides), ink);
        return;
    }
    // Alone, the icons are larger, unless the web would then be too small.
    let half = height.min(width) / 2.0;
    let alone = [LONE_ICON, WEB_ICON]
        .map(|icon| (icon, half - icon - 2.0 * ICON_MARGIN))
        .into_iter()
        .find(|(_, radius)| *radius >= WEB_SMALLEST);
    let Some((icon, radius)) = alone else {
        draw_web(context, levels, centre, (half - 2.0).max(1.0), ink);
        return;
    };
    draw_web(context, levels, centre, radius, ink);
    context.set_source_rgba(ink.0, ink.1, ink.2, 0.8);
    for index in 0..levels.len() {
        let (down, across) = web_angle(index).sin_cos();
        let away = radius + ICON_MARGIN + icon / 2.0;
        let corner = (
            centre.0 + away * across - icon / 2.0,
            centre.1 + away * down - icon / 2.0,
        );
        level_icons::draw(context, index, corner, icon);
    }
}

/// Draws a web with the icon and the name of each level: that of the first
/// above it, the others in two columns this far from its centre, each with
/// a dotted line to its spoke. The icons are on the outside.
fn draw_named_web(
    context: &gtk::cairo::Context,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    (across, down): (f64, f64),
    radius: f64,
    (column, wides): (f64, &[f64; rangee_core::quality::LEVELS]),
    ink: Ink,
) {
    draw_web(context, levels, (across, down), radius, ink);
    let heights = web_name_heights(radius);
    // Letters are about three quarters as high as their font.
    let half_letter = WEB_FONT * 0.36;
    for (index, (name, height)) in level_names().iter().zip(heights).enumerate() {
        let wide = wides[index] - WEB_ICON - ICON_GAP;
        let (tip_down, tip_across) = web_angle(index).sin_cos();
        let tip = (across + radius * tip_across, down + radius * tip_down);
        let middle = down + height;
        // Where the icon and the name start, and where the name ends on the
        // side of the web.
        let (icon, text, inner) = if tip_across > WEB_SIDE {
            let icon = across + column - WEB_ICON;
            let text = icon - ICON_GAP - wide;
            (icon, text, Some(text - WEB_GAP))
        } else if tip_across < -WEB_SIDE {
            let icon = across - column;
            let text = icon + WEB_ICON + ICON_GAP;
            (icon, text, Some(text + wide + WEB_GAP))
        } else {
            let icon = across - (WEB_ICON + ICON_GAP + wide) / 2.0;
            (icon, icon + WEB_ICON + ICON_GAP, None)
        };
        // Drawing into a widget only fails once the widget is gone.
        if let Some(inner) = inner {
            let _ = context.save();
            context.set_source_rgba(ink.0, ink.1, ink.2, 0.5);
            context.set_line_width(1.0);
            context.set_dash(&[1.0, 2.0], 0.0);
            context.move_to(inner, middle);
            context.line_to(tip.0, tip.1);
            let _ = context.stroke();
            let _ = context.restore();
        }
        context.set_source_rgba(ink.0, ink.1, ink.2, 0.8);
        level_icons::draw(context, index, (icon, middle - WEB_ICON / 2.0), WEB_ICON);
        context.move_to(text, middle + half_letter);
        let _ = context.show_text(name);
    }
}

const HISTOGRAM_HEIGHT: i32 = 70;

/// How many pixels of a picture have each value of red, green and blue,
/// each with the colour it is drawn in, and the scale they are drawn to.
struct Curves {
    curves: [([u32; 256], Ink); 3],
    highest: u32,
}

impl Curves {
    fn of(picture: &gdk::Texture) -> Curves {
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let mut pixels = vec![0u8; width * height * 4];
        picture.download(&mut pixels, width * 4);
        // The texture gives blue first, then green, then red.
        let counted = rangee_core::quality::histogram(&pixels, 4);
        let curves = [
            (counted.blue, (0.878, 0.106, 0.141)),
            (counted.green, (0.149, 0.635, 0.412)),
            (counted.red, (0.110, 0.443, 0.847)),
        ];
        // The two ends hold what is burnt and blocked, often far more than
        // any other value: the curves are drawn to the scale of the rest.
        let highest = curves
            .iter()
            .flat_map(|(curve, _)| curve[1..255].iter().copied())
            .max()
            .unwrap_or(0)
            .max(1);
        Curves { curves, highest }
    }

    /// Draws the three curves, from dark on the left to bright on the
    /// right, in the frame that starts at (`left`, `top`).
    fn draw(
        &self,
        context: &gtk::cairo::Context,
        (left, top): (f64, f64),
        width: f64,
        height: f64,
    ) {
        for (curve, (red, green, blue)) in &self.curves {
            context.move_to(left, top + height);
            for (value, count) in curve.iter().enumerate() {
                let share = (f64::from(*count) / f64::from(self.highest)).min(1.0);
                context.line_to(
                    left + width * value as f64 / 255.0,
                    top + height * (1.0 - share),
                );
            }
            context.line_to(left + width, top + height);
            context.close_path();
            context.set_source_rgba(*red, *green, *blue, 0.5);
            // Drawing into a widget only fails once the widget is gone.
            let _ = context.fill();
        }
    }
}

/// The colours of a picture as three curves.
fn histogram_picture(picture: &gdk::Texture) -> gtk::DrawingArea {
    let curves = Curves::of(picture);
    let drawn = gtk::DrawingArea::new();
    drawn.set_content_width(WEB_WIDTH);
    drawn.set_content_height(HISTOGRAM_HEIGHT);
    drawn.set_draw_func(move |_, context, width, height| {
        curves.draw(context, (0.0, 0.0), f64::from(width), f64::from(height));
    });
    drawn
}

/// What the grid lays over its photos when asked: where the measures of
/// each stand in its album, its place among its look-alikes, and the
/// colours of its small picture once it has been drawn.
#[derive(Default)]
struct GridQuality {
    shown: ShownQuality,
    levels: HashMap<(String, String), [Option<f64>; rangee_core::quality::LEVELS]>,
    ranks: HashMap<(String, String), rangee_core::library_db::Ranked>,
    curves: HashMap<(String, String), Rc<Curves>>,
}

/// The room left free above and below what is drawn of the quality of a
/// photo.
type Margins = (f64, f64);
/// In a cell, that of its badges, which are on two rows below.
const CELL_MARGINS: Margins = (24.0, 46.0);
/// Over the photo of the viewer, under the score, and how large it is drawn
/// there.
const VIEWER_MARGINS: Margins = (28.0, 6.0);
const VIEWER_QUALITY: (i32, i32) = (330, 294);
/// The most a large photo of the grid has of it hidden by its quality.
const LARGEST_QUALITY: (f64, f64) = (360.0, 310.0);
/// The narrowest room that names the bars, and the lowest that still shows
/// the colours.
const NAMED_BARS: f64 = 130.0;
const WITH_COLOURS: f64 = 100.0;
/// The smallest web that shows the names of its levels over a photo: rather
/// than a smaller one, a larger one with their icons alone.
const NAMED_WEB: f64 = 40.0;
/// The room left free at the right of the bars.
const BARS_RIGHT: f64 = 16.0;
/// The colours of a bar: the worst of the album, half way, and the best.
const WORST_INK: Ink = (0.878, 0.106, 0.141);
const MIDDLE_INK: Ink = (0.965, 0.827, 0.176);
const BEST_INK: Ink = WEB_INK;

/// How high the score is written over a photo; and the lowest room that also
/// shows the web or the bars.
const SCORE_FONT: f64 = 22.0;
const WITH_LEVELS: f64 = 40.0;

/// The average of the levels of a photo, as a percentage: what its sparkles
/// are given from.
fn score_text(levels: &[Option<f64>; rangee_core::quality::LEVELS]) -> String {
    format!("{:.0} %", rangee_core::quality::score(levels) * 100.0)
}

/// Writes the score of a photo at the right of a room this wide, on a dark
/// ground of its own.
fn draw_score(
    context: &gtk::cairo::Context,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    (width, above): (f64, f64),
) {
    let text = score_text(levels);
    let font = (width / 8.0).clamp(12.0, SCORE_FONT);
    context.set_font_size(font);
    let Ok(size) = context.text_extents(&text) else {
        return;
    };
    let left = width - 8.0 - font / 2.0 - size.x_advance();
    // Digits are about three quarters as high as their font.
    let base = above + font * 0.9;
    let middle = base - font * 0.36;
    // Drawing into a widget only fails once the widget is gone.
    context.set_source_rgba(0.0, 0.0, 0.0, 0.6);
    context.set_line_width(font * 1.1);
    context.set_line_cap(gtk::cairo::LineCap::Round);
    context.move_to(left, middle);
    context.line_to(left + size.x_advance(), middle);
    let _ = context.stroke();
    context.set_line_cap(gtk::cairo::LineCap::Butt);
    context.set_source_rgb(1.0, 1.0, 1.0);
    context.move_to(left, base);
    let _ = context.show_text(&text);
}

/// Draws the quality of a photo of the list over its left half at most: the
/// other half stays to be seen, but for the score at its right.
fn draw_cell_quality(
    context: &gtk::cairo::Context,
    shown: ShownQuality,
    (width, height): (f64, f64),
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    curves: Option<&Curves>,
) {
    // Over a large photo, only its corner, away from the badges below.
    let large = width / 2.0 > LARGEST_QUALITY.0 && height > LARGEST_QUALITY.1;
    let (size, margins) = match large {
        true => (LARGEST_QUALITY, (CELL_MARGINS.0, VIEWER_MARGINS.1)),
        false => ((width / 2.0, height), CELL_MARGINS),
    };
    draw_quality(context, shown, size, margins, levels, curves);
    draw_score(context, levels, (width, CELL_MARGINS.0));
}

/// Draws the levels of a photo, as a web or as bars, and its colours under
/// them, on a dark ground.
fn draw_quality(
    context: &gtk::cairo::Context,
    shown: ShownQuality,
    (width, height): (f64, f64),
    (above, below): Margins,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    curves: Option<&Curves>,
) {
    let room = height - above - below;
    if room < WITH_LEVELS {
        return;
    }
    // Drawing into a widget only fails once the widget is gone.
    // The bars and their names are thin: less of the photo shows behind.
    let dark = match shown {
        ShownQuality::Bars => 0.78,
        _ => 0.6,
    };
    context.set_source_rgba(0.0, 0.0, 0.0, dark);
    context.rectangle(0.0, 0.0, width, height);
    let _ = context.fill();
    let colours = match curves {
        Some(_) if room >= WITH_COLOURS => room / 4.0,
        _ => 0.0,
    };
    let upper = room - colours;
    match shown {
        ShownQuality::Nothing => {}
        ShownQuality::Web => {
            let centre = (width / 2.0, above + upper / 2.0);
            let white = (1.0, 1.0, 1.0);
            let size = (width - 16.0, upper);
            draw_fitting_web(context, levels, centre, size, NAMED_WEB, white);
        }
        ShownQuality::Bars => draw_bars(context, levels, above, (width, upper)),
    }
    if let Some(curves) = curves
        && colours > 0.0
    {
        let right = match shown {
            ShownQuality::Bars => BARS_RIGHT,
            _ => 8.0,
        };
        curves.draw(context, (8.0, above + upper), width - 8.0 - right, colours);
    }
}

/// Traces a bar with round ends.
fn round_bar(context: &gtk::cairo::Context, (left, top): (f64, f64), (wide, thick): (f64, f64)) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let radius = wide.min(thick) / 2.0;
    let (right, bottom) = (left + wide - radius, top + thick - radius);
    let (left, top) = (left + radius, top + radius);
    context.new_sub_path();
    context.arc(left, top, radius, PI, PI + FRAC_PI_2);
    context.arc(right, top, radius, -FRAC_PI_2, 0.0);
    context.arc(right, bottom, radius, 0.0, FRAC_PI_2);
    context.arc(left, bottom, radius, FRAC_PI_2, PI);
    context.close_path();
}

/// The colour of a level: red for the worst of the album, through yellow, to
/// green for the best.
fn level_ink(level: f64) -> Ink {
    let (from, to, share) = match level < 0.5 {
        true => (WORST_INK, MIDDLE_INK, level * 2.0),
        false => (MIDDLE_INK, BEST_INK, level * 2.0 - 1.0),
    };
    let mix = |from: f64, to: f64| from * (1.0 - share) + to * share;
    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

/// Draws the bar of a level, in its colour, over all the room it could
/// fill. A photo without this level has that room alone.
fn draw_bar(
    context: &gtk::cairo::Context,
    level: Option<f64>,
    at: (f64, f64),
    (wide, thick): (f64, f64),
    ground: Ink,
) {
    // Drawing into a widget only fails once the widget is gone.
    context.set_source_rgba(ground.0, ground.1, ground.2, 0.25);
    round_bar(context, at, (wide, thick));
    let _ = context.fill();
    if let Some(level) = level {
        let ink = level_ink(level);
        context.set_source_rgb(ink.0, ink.1, ink.2);
        // The worst keeps a dot, for its red to be seen.
        round_bar(context, at, ((wide * level).max(thick), thick));
        let _ = context.fill();
    }
}

/// Draws each level as a bar, from `above` down: beside its icon and its
/// name, or its icon alone where there is no room for names. Very low rows
/// have neither.
fn draw_bars(
    context: &gtk::cairo::Context,
    levels: &[Option<f64>; rangee_core::quality::LEVELS],
    above: f64,
    (width, height): (f64, f64),
) {
    let row = height / levels.len() as f64;
    let wide = width - 8.0 - BARS_RIGHT;
    let names = level_names();
    context.set_font_size((row * 0.8).clamp(6.0, 13.0));
    // The bars start together, after the longest name.
    let name_wide = match width >= NAMED_BARS {
        true => names
            .iter()
            .filter_map(|name| Some(context.text_extents(name).ok()?.x_advance()))
            .fold(0.0, f64::max)
            .min(wide * 0.5),
        false => 0.0,
    };
    let icon = (row * 0.85).min(12.0);
    let with_icons = icon >= SMALLEST_ICON;
    let name_left = match with_icons {
        true => 8.0 + icon + 4.0,
        false => 8.0,
    };
    let bar_left = match name_wide > 0.0 {
        true => name_left + name_wide + 8.0,
        false => name_left,
    };
    let bar_wide = width - BARS_RIGHT - bar_left;
    let thick = (row * 0.5).max(2.0);
    for ((index, level), name) in levels.iter().enumerate().zip(names) {
        let top = above + row * index as f64;
        context.set_source_rgb(1.0, 1.0, 1.0);
        if with_icons {
            level_icons::draw(context, index, (8.0, top + (row - icon) / 2.0), icon);
        }
        if name_wide > 0.0 {
            // A name too long for its room is cut, not written on the bar.
            let _ = context.save();
            context.rectangle(name_left, top, name_wide, row);
            context.clip();
            context.move_to(name_left, top + row * 0.78);
            let _ = context.show_text(&name);
            let _ = context.restore();
        }
        let bar_top = top + (row - thick) / 2.0;
        let white = (1.0, 1.0, 1.0);
        draw_bar(
            context,
            *level,
            (bar_left, bar_top),
            (bar_wide, thick),
            white,
        );
    }
}

/// What the settings say images copied to the clipboard weigh.
fn copy_weight_text(mean: u64, photos: usize) -> String {
    ngettext(
        "An image weighs about {weight}, from {} photo of the drive.",
        "An image weighs about {weight} on average, from {} photos of the drive.",
        photos as u32,
    )
    .replace("{weight}", &glib::format_size(mean))
    .replace("{}", &photos.to_string())
}

/// The ratio typed for a lens, with a comma or a point; 1 when nothing is
/// typed, and none for what cannot be a ratio.
fn typed_ratio(typed: &str) -> Option<f64> {
    use rangee_core::lens_ratio::{LARGEST, SMALLEST};
    match typed.trim() {
        "" => Some(SMALLEST),
        typed => typed
            .replace(',', ".")
            .parse()
            .ok()
            .filter(|ratio| (SMALLEST..=LARGEST).contains(ratio)),
    }
}

/// What the Import page says of the room left on the working drive, and
/// whether it is too little for what is to be copied.
fn room_said(free: u64, to_copy: u64) -> (String, bool) {
    let left = format!("{} {}", glib::format_size(free), tr("free"));
    match to_copy.checked_sub(free) {
        Some(lacking) if lacking > 0 => (
            format!(
                "{left}\n{} {}",
                tr("Not enough room, this much more is needed:"),
                glib::format_size(lacking)
            ),
            true,
        ),
        _ => (left, false),
    }
}

/// The latest pictures of Immich, as the server made them: upright, and of
/// the shape of the photo.
fn immich_covers(held: &rangee_core::immich::Held) -> Vec<Thumbnail> {
    held.latest
        .iter()
        .map(|jpeg| Thumbnail {
            jpeg: jpeg.clone(),
            orientation: 1,
            photo_size: None,
        })
        .collect()
}

/// Puts the four pictures of a card side by side, as tall as two rows were:
/// a card as wide as the page would make thin strips of them.
fn in_a_row(tiles: &gtk::Grid) {
    let all: Vec<gtk::Widget> = (0..4)
        .filter_map(|index| tiles.child_at(index % 2, index / 2))
        .collect();
    for (column, tile) in (0..).zip(&all) {
        tiles.remove(tile);
        tile.set_size_request(TILE_SIZE, 2 * TILE_SIZE + TILE_GAP);
        tiles.attach(tile, column, 0, 1, 1);
    }
}

/// What a sync of two copies would do, in one line.
fn differences_summary(differences: &rangee_core::sync::Differences) -> String {
    differences_told(differences).join(", ")
}

/// The same, one thing at a time.
fn differences_told(differences: &rangee_core::sync::Differences) -> Vec<String> {
    if differences.is_empty() {
        return vec![match (differences.albums_there, differences.albums_here) {
            (Some(some), _) if some.held == 0 => tr("No album chosen yet"),
            (Some(_), _) => tr("Up to date for the albums it holds"),
            (None, Some(_)) => tr("Up to date for the albums the active drive holds"),
            (None, None) => tr("Same as the active working drive"),
        }];
    }
    let leaving: usize = [differences.albums_there, differences.albums_here]
        .iter()
        .flatten()
        .map(|some| some.leaving)
        .sum();
    let mut parts = Vec::new();
    for (count, what) in [
        (
            differences.moves_here.albums() + differences.moves_there.albums(),
            tr("albums to rename or move"),
        ),
        (
            differences.to_here.len() + differences.to_there.len(),
            tr("files to bring"),
        ),
        (
            differences.left_here.len() + differences.left_there.len(),
            tr("files to move to the trash"),
        ),
        (
            differences.said_here.len() + differences.said_there.len(),
            tr("things said of photos to carry"),
        ),
        (
            differences.differ.len(),
            tr("files that differ and are left alone"),
        ),
        (
            leaving,
            ngettext(
                "album to delete from the copy",
                "albums to delete from the copy",
                leaving as u32,
            ),
        ),
    ] {
        if count > 0 {
            parts.push(format!("{count} {what}"));
        }
    }
    parts
}

/// When two copies were last synced, in a sentence.
fn last_synced(when: Option<&str>) -> String {
    match when.and_then(local_time) {
        Some(when) => format!("{} {when}.", tr("Last synced:")),
        None => tr("When they were last synced is not known."),
    }
}

/// How many photos these files are of: a raw file goes with its photo.
fn photos_among(files: &[rangee_core::sync::FileAt]) -> usize {
    let photos: HashSet<(&str, String)> = files
        .iter()
        .map(|file| {
            let name = rangee_core::names::file_part(&file.name);
            let stem = rangee_core::names::split_extension(name).0;
            (file.folder.as_str(), stem.to_lowercase())
        })
        .collect();
    photos.len()
}

/// What is told before leaving the drive called `from` for the copy called
/// `to`: how the two differ, and what each answer does.
fn before_switching(from: &str, to: &str, compared: Option<&Result<Compared, String>>) -> String {
    let answers = [
        tr(
            "“Sync, then switch” first copies what is new from one to the other. This can take a while.",
        ),
        tr(
            "“Switch now” works on “{to}” as it is. Nothing is lost: what is new on “{from}” stays there until you sync.",
        ),
    ];
    format!(
        "{}\n\n{}",
        how_they_differ(from, to, compared),
        answers.join("\n\n")
    )
    .replace("{from}", from)
    .replace("{to}", to)
}

fn how_they_differ(from: &str, to: &str, compared: Option<&Result<Compared, String>>) -> String {
    let found = match compared {
        None => {
            return tr(
                "“{from}” and “{to}” are two copies of the same library. rangée has not compared them yet: one may lack what is new on the other.",
            );
        }
        Some(Err(error)) => {
            return format!(
                "{} {error}",
                tr("“{from}” and “{to}” could not be compared:")
            );
        }
        Some(Ok(found)) => found,
    };
    let lacks = |files: &[rangee_core::sync::FileAt], lacking: &str, holding: &str| {
        let count = photos_among(files);
        (count > 0).then(|| {
            ngettext(
                "“{lacking}” lacks {} photo of “{holding}”.",
                "“{lacking}” lacks {} photos of “{holding}”.",
                count as u32,
            )
            .replace("{}", &count.to_string())
            .replace("{lacking}", lacking)
            .replace("{holding}", holding)
        })
    };
    let differences = &found.differences;
    let lines: Vec<String> = [
        lacks(&differences.to_there, to, from),
        lacks(&differences.to_here, from, to),
        Some(format!(
            "{} {}.",
            tr("A sync would do this:"),
            differences_summary(differences)
        )),
        Some(last_synced(found.last_synced.as_deref())),
    ]
    .into_iter()
    .flatten()
    .collect();
    lines.join("\n\n")
}

/// What the card of a copy says of the albums it holds, when it does not
/// hold them all.
fn albums_held(some: rangee_core::choose::HoldsSome) -> String {
    ngettext(
        "Holds {held} of {} album",
        "Holds {held} of {} albums",
        some.all as u32,
    )
    .replace("{held}", &some.held.to_string())
    .replace("{}", &some.all.to_string())
}

/// What the card of a drive of another library says of what is to bring to
/// the active one, a line each: photos it lacks, and photos it holds without
/// all that is known of them there. Short, for the width of a card.
fn to_bring_lines(new: usize, changed: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if new > 0 {
        lines.push(
            ngettext("{} photo to bring", "{} photos to bring", new as u32)
                .replace("{}", &new.to_string()),
        );
    }
    if changed > 0 {
        lines.push(
            ngettext(
                "{} photo to complete",
                "{} photos to complete",
                changed as u32,
            )
            .replace("{}", &changed.to_string()),
        );
    }
    if lines.is_empty() {
        lines.push(tr("Nothing to bring"));
    }
    lines
}

/// How often the storages that did not receive a backup are looked at after
/// it, one storage being able to copy itself to another, and how many times
/// more: an hour in all.
const STORAGES_LOOKED_AT_EVERY: Duration = Duration::from_secs(300);
const STORAGES_LOOKS: u8 = 12;

/// How the online backup stands, under its title; `part` when it is made of
/// some of the albums only.
fn backup_state(ready: bool, standing: Standing, part: bool, lacking: Option<usize>) -> String {
    match lacking {
        _ if !ready => tr("Not set up yet"),
        _ if matches!(
            standing,
            Standing::Ongoing | Standing::Interrupted | Standing::Failed
        ) =>
        {
            standing.told()
        }
        None => tr("Nothing sent yet"),
        Some(0) if part => tr("Holds all the albums you chose"),
        Some(0) => tr("Holds all your photos"),
        Some(count) => ngettext("{} photo to send", "{} photos to send", count as u32)
            .replace("{}", &count.to_string()),
    }
}

/// The state of a drive, under its title.
fn drive_status(kind: DiskKind, active: bool, connected: bool, synced: bool) -> String {
    if active {
        tr("Active")
    } else if !connected {
        match kind {
            DiskKind::Internal => tr("Not found"),
            DiskKind::External => tr("Not plugged in"),
            DiskKind::Network | DiskKind::Online => tr("Not connected"),
        }
    } else if synced {
        tr("Synced copy")
    } else {
        tr("Working drive")
    }
}

/// What is said beside the album field: how it works, or, once the brush is
/// armed with a name, what the next click does.
fn brush_hint_for(armed_with: &str) -> String {
    if armed_with.is_empty() {
        tr("Type an album name, then click the lines that go in it, or drag over them.")
    } else {
        format!(
            "{} “{armed_with}”.",
            tr("Now click a line, or drag over several, to put them in")
        )
    }
}

/// The line of the Import page that is this far down the table of lines.
fn line_at(state: &State, down: f64) -> Option<&ImportLine> {
    state.import_lines.iter().find(|line| {
        [
            line.check.upcast_ref::<gtk::Widget>(),
            line.words.upcast_ref(),
            line.album_tag.upcast_ref(),
            line.preview_cell.upcast_ref(),
        ]
        .into_iter()
        .filter_map(|cell| cell.compute_bounds(&state.import_table))
        .any(|bounds| {
            let top = f64::from(bounds.y());
            (top..top + f64::from(bounds.height())).contains(&down)
        })
    })
}

/// Which of the previews a line has are shown in a room this wide: as many
/// as fit, one at least, spread over all of them.
fn shown_previews(have: usize, room: i32) -> Vec<usize> {
    let fit = ((room + TILE_GAP) / (PREVIEW_SIZE + TILE_GAP)).max(1) as usize;
    let shown = have.min(fit);
    (0..shown).map(|index| index * have / shown).collect()
}

/// The same for a line whose first `new` previews are still to import and
/// whose `known` others are on the drive already: the new ones take the
/// room first, and the others only what is left.
fn shown_new_first(new: usize, known: usize, room: i32) -> Vec<usize> {
    if new == 0 {
        return shown_previews(known, room);
    }
    let mut shown = shown_previews(new, room);
    let left = room - shown.len() as i32 * (PREVIEW_SIZE + TILE_GAP);
    if left >= PREVIEW_SIZE {
        shown.extend(
            shown_previews(known, left)
                .into_iter()
                .map(|index| new + index),
        );
    }
    shown
}

/// The album names to offer for what is typed: those that hold it, whatever
/// the case, a few at most. Nothing typed, or a name typed in full, offers
/// nothing.
pub fn names_holding(names: &[String], typed: &str) -> Vec<String> {
    if typed.is_empty() {
        return Vec::new();
    }
    names
        .iter()
        .filter(|name| {
            let name = name.to_lowercase();
            name.contains(typed) && name != typed
        })
        .take(MAX_ALBUM_CHOICES)
        .cloned()
        .collect()
}

/// Hours, minutes and seconds, as 1:02:03.
fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// What the reminder of the backups to a storage is known by.
fn reminder_of_storage(storage: &Storage) -> String {
    format!("backup {}", storage.name())
}

/// The day in a time as `local_time` writes it.
fn day_in(time: &str) -> Option<chrono::NaiveDate> {
    time.split(' ').next()?.parse().ok()
}

/// How many photos wait, then when that was last done, if it is known.
fn late_told(waiting: String, count: usize, last: Option<String>) -> String {
    let waiting = waiting.replace("{}", &count.to_string());
    [Some(waiting), last]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// The page of these albums: that of the album when there is only one.
fn page_of(albums: &[String]) -> Place {
    match albums {
        [album] => AlbumTarget::from_relative_path(album).map(Place::Album),
        _ => None,
    }
    .unwrap_or(Place::Albums)
}

/// How long is left of a task that did `fraction` of its work in `elapsed`,
/// at the pace it went so far. Nothing can be told at the very start.
fn time_left(elapsed: Duration, fraction: f64) -> Option<Duration> {
    (elapsed >= Duration::from_secs(3) && fraction > 0.0 && fraction < 1.0)
        .then(|| elapsed.mul_f64((1.0 - fraction) / fraction))
}

/// The times shown under a task: for a running one (it has a fraction done)
/// how long it has run, about how long is left and when it should end; for
/// an ended one, how long it took.
fn task_times(elapsed: Duration, fraction: Option<f64>, now: chrono::NaiveDateTime) -> String {
    let Some(fraction) = fraction else {
        return format!("{} {}", tr("Took"), clock(elapsed));
    };
    let ran = format!("{} {}", tr("Elapsed"), clock(elapsed));
    let Some(left) = time_left(elapsed, fraction) else {
        return ran;
    };
    let end = now + left;
    // The day is told only when it is not today.
    let end = if end.date() == now.date() {
        end.format("%H:%M").to_string()
    } else {
        end.format("%Y-%m-%d %H:%M").to_string()
    };
    format!(
        "{ran} — {} {} {} {end}",
        tr("about"),
        // What is left is a guess: seconds would be noise.
        clock(Duration::from_secs(left.as_secs().div_ceil(60) * 60)),
        tr("left, ends about"),
    )
}

/// The order to show the lines of the Import page in, as indexes: by day
/// then place, or by place then day, the newest day first. Places come in
/// the order of their last day, and lines without a position come last
/// among places. Lines already
/// imported come after all the others, in the same order among themselves.
fn line_order(lines: &[LineOrder], by_place: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    if by_place {
        let last_day = |place: Option<PlaceKey>| {
            lines
                .iter()
                .filter(|(_, other, _)| *other == place)
                .map(|(day, _, _)| *day)
                .max()
        };
        order.sort_by_key(|index| {
            let (day, place, imported) = lines[*index];
            (
                imported,
                place.is_none(),
                Reverse(last_day(place)),
                Reverse(day),
            )
        });
    } else {
        order.sort_by_key(|index| (lines[*index].2, Reverse(lines[*index].0)));
    }
    order
}

/// The files whose previews stand for a line of the Import page: a few,
/// spread over its photos. The JPEG of a photo is preferred to its raw file.
/// Its films come first, a few of them, so that none of a line with few
/// films goes unseen among many photos.
fn preview_files(files: &[SourceFile]) -> Vec<PathBuf> {
    let spread = |from: Vec<&SourceFile>, most: usize| -> Vec<PathBuf> {
        let count = from.len().min(most);
        (0..count)
            .map(|index| from[index * from.len() / count].path.clone())
            .collect()
    };
    let of_kind = |kind| -> Vec<&SourceFile> { files.iter().filter(|f| f.kind == kind).collect() };
    let mut pictures = of_kind(Kind::Jpeg);
    for kind in [Kind::Heif, Kind::Raw] {
        if pictures.is_empty() {
            pictures = of_kind(kind);
        }
    }
    let films = files
        .iter()
        .filter(|file| rangee_core::film::is_film(&file.name))
        .collect();
    let mut chosen = spread(films, MAX_FILM_PREVIEWS);
    let room = PREVIEWS - chosen.len();
    chosen.extend(spread(pictures, room));
    chosen
}

/// The tile that stands for a film among the previews of a line of the
/// Import page, light when the drive holds the film already.
fn film_tile(file: &Path, imported: bool) -> gtk::Image {
    let tile = gtk::Image::from_icon_name("video-x-generic-symbolic");
    tile.set_pixel_size(PREVIEW_SIZE / 2);
    tile.set_size_request(PREVIEW_SIZE, PREVIEW_SIZE);
    tile.add_css_class("home-tile");
    tile.add_css_class("empty");
    if imported {
        tile.add_css_class("imported-preview");
    }
    tile.set_tooltip_text(file.file_name().and_then(|name| name.to_str()));
    tile
}

/// The previews of a line some of whose files the drive already holds: those
/// still to import come first, and the others only fill the room left.
/// How many files of a folder of a device are left to take, and how many
/// were taken already.
fn files_left(left: usize, taken: usize) -> String {
    let left_said = format!(
        "{left} {}",
        ngettext("file to take", "files to take", left as u32)
    );
    if taken == 0 {
        left_said
    } else {
        format!("{left_said}, {taken} {}", tr("already imported"))
    }
}

fn previews_new_first(files: &[SourceFile], imported: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let (known, new): (Vec<SourceFile>, Vec<SourceFile>) = files
        .iter()
        .cloned()
        .partition(|file| imported.contains(&file.path));
    let mut chosen = preview_files(&new);
    let room = PREVIEWS - chosen.len();
    chosen.extend(preview_files(&known).into_iter().take(room));
    chosen
}

/// The icon of an action on a photo and what its button says.
fn action_icon(action: OpenWith) -> &'static str {
    match action {
        OpenWith::Here => "view-reveal-symbolic",
        OpenWith::Raw => "rangee-develop-symbolic",
        OpenWith::Edit => "rangee-edit-symbolic",
        OpenWith::View => "image-x-generic-symbolic",
    }
}

fn action_name(action: OpenWith) -> String {
    match action {
        OpenWith::Here => tr("Show in rangée"),
        OpenWith::Raw => tr("Develop the raw file"),
        OpenWith::Edit => tr("Edit the photo"),
        OpenWith::View => tr("Open in the image viewer"),
    }
}

/// The installed programs that say they read the files of an action: raw
/// files for developing, JPEG for the two others.
fn programs_for(action: OpenWith) -> Vec<gio::AppInfo> {
    let kind = match action {
        // rangée shows the photo itself.
        OpenWith::Here => return Vec::new(),
        OpenWith::Raw => "image/x-fuji-raf",
        OpenWith::Edit | OpenWith::View => "image/jpeg",
    };
    gio::AppInfo::all_for_type(kind)
}

/// The program an action uses: the one chosen in the settings if it is still
/// installed, else the usual one for that action, else the first there is.
fn chosen_program(settings: &Settings, action: OpenWith) -> Option<gio::AppInfo> {
    let programs = programs_for(action);
    let id_of = |program: &gio::AppInfo| program.id().map(|id| id.to_lowercase());
    let chosen = settings.program(action).map(|id| id.to_lowercase());
    programs
        .iter()
        .find(|program| chosen.is_some() && id_of(program) == chosen)
        .or_else(|| {
            programs.iter().find(|program| {
                action
                    .usual_program()
                    .is_some_and(|usual| id_of(program).is_some_and(|id| id.contains(usual)))
            })
        })
        .or(programs.first())
        .cloned()
}

fn popover_with(list: &gtk::ListBox) -> gtk::Popover {
    let popover = gtk::Popover::new();
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(list));
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(400);
    scroller.set_min_content_width(360);
    popover.set_child(Some(&scroller));
    // Choosing a row goes somewhere; the list has done its job.
    let closing = popover.clone();
    list.connect_row_activated(move |_, _| closing.popdown());
    popover
}

/// A photo as a line of the photo list.
struct ListedPhoto {
    photo: PhotoRow,
    /// On the page of the photos that can borrow a position: the one this
    /// photo would take, and what that place is called.
    offer: Option<((f64, f64), String)>,
    /// On the timeline, for the first photo of a day: that day.
    day: Option<String>,
    /// The group of photos that look alike it is part of, if any.
    alike: Option<Alike>,
}

/// A group of photos of a page that look alike, as told on each of them.
#[derive(Debug, Clone, PartialEq)]
struct Alike {
    /// What tells the group: the album and the lowercase stem of its best
    /// photo.
    group: (String, String),
    /// How many photos of the page it holds.
    count: usize,
    /// How the photo stands in the frame of its group, when groups are
    /// framed.
    frame: Option<Framed>,
}

/// A photo in the frame around a group of photos.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Framed {
    first: bool,
    last: bool,
    /// Of two frames that follow each other, one is and one is not: they
    /// have different colours.
    second_colour: bool,
}

/// Tells the photos of a list that look alike. `groups` are those of the
/// drive, the best photo of each first; a group counts for the photos of
/// the list only. With `together`, the photos of a group stand where the
/// first of them was, in one frame, the best first; those of another day
/// stay under their day.
fn tell_alike(
    photos: Vec<ListedPhoto>,
    groups: &[Vec<(String, String)>],
    together: bool,
) -> Vec<ListedPhoto> {
    // Its group, and its place in it.
    let mut group_of: HashMap<(String, String), (usize, usize)> = HashMap::new();
    for (group, members) in groups.iter().enumerate() {
        for (place, (album, stem)) in members.iter().enumerate() {
            group_of.insert((album.clone(), stem.to_lowercase()), (group, place));
        }
    }
    let mut listed: HashMap<usize, usize> = HashMap::new();
    for photo in &photos {
        if let Some((group, _)) = group_of.get(&picture_key(&photo.photo)) {
            *listed.entry(*group).or_default() += 1;
        }
    }
    // What is shown together: a frame, or a photo alone.
    let mut blocks: Vec<Vec<ListedPhoto>> = Vec::new();
    let mut block_of: HashMap<usize, usize> = HashMap::new();
    for mut photo in photos {
        if photo.day.is_some() {
            block_of.clear();
        }
        let group = group_of.get(&picture_key(&photo.photo));
        let Some((group, count)) = group
            .map(|(group, _)| (*group, listed[group]))
            .filter(|(_, count)| *count > 1)
        else {
            blocks.push(vec![photo]);
            continue;
        };
        let (album, stem) = &groups[group][0];
        photo.alike = Some(Alike {
            group: (album.clone(), stem.to_lowercase()),
            count,
            frame: None,
        });
        match block_of.get(&group).filter(|_| together) {
            Some(block) => blocks[*block].push(photo),
            None => {
                block_of.insert(group, blocks.len());
                blocks.push(vec![photo]);
            }
        }
    }
    if together {
        let mut second_colour = false;
        for block in &mut blocks {
            // The day is told on the first photo, whichever it becomes.
            let day = block[0].day.take();
            block.sort_by_key(|photo| group_of.get(&picture_key(&photo.photo)).copied());
            block[0].day = day;
            let last = block.len() - 1;
            for (index, photo) in block.iter_mut().enumerate() {
                if let Some(alike) = &mut photo.alike {
                    alike.frame = Some(Framed {
                        first: index == 0,
                        last: index == last,
                        second_colour,
                    });
                }
            }
            second_colour ^= block[0].alike.is_some();
        }
    }
    blocks.into_iter().flatten().collect()
}

/// The places of a grid of so many `columns`: each holds a photo, by its
/// index, or nothing. The photos of a frame have their rows for themselves.
fn places(frames: &[Option<Framed>], columns: usize) -> Vec<Option<usize>> {
    let mut places: Vec<Option<usize>> = Vec::new();
    let fill_row = |places: &mut Vec<Option<usize>>| {
        places.resize(places.len().next_multiple_of(columns), None);
    };
    let mut after_a_group = false;
    for (index, frame) in frames.iter().enumerate() {
        // The only photo of its group under its day stands among the others.
        let group = frame.filter(|frame| !(frame.first && frame.last));
        if after_a_group || group.is_some_and(|frame| frame.first) {
            fill_row(&mut places);
        }
        places.push(Some(index));
        after_a_group = group.is_some_and(|frame| frame.last);
    }
    places
}

/// Where a key leads in a grid whose selected photos go `from` a first place
/// to a last one. Page Up and Page Down go to the photo before and after. Up
/// and Down are left to the grid itself, but where the place they lead to is
/// empty: it would stay where it is.
fn led_to(
    key: gdk::Key,
    from: Option<(u32, u32)>,
    columns: u32,
    count: u32,
    holds_photo: &dyn Fn(u32) -> bool,
) -> Option<u32> {
    let before = |place: u32| (0..place).rev().find(|place| holds_photo(*place));
    let after = |place: u32| (place..count).find(|place| holds_photo(*place));
    match (key, from) {
        (gdk::Key::Page_Up | gdk::Key::KP_Page_Up, Some((first, _))) => {
            // At the very first, it stays, and does not page away.
            before(first).or(Some(first))
        }
        (gdk::Key::Page_Down | gdk::Key::KP_Page_Down, Some((_, last))) => {
            after(last + 1).or(Some(last))
        }
        (
            gdk::Key::Page_Up | gdk::Key::KP_Page_Up | gdk::Key::Page_Down | gdk::Key::KP_Page_Down,
            None,
        ) => after(0),
        (gdk::Key::Up, Some((first, _))) => {
            let above = first.checked_sub(columns)?;
            // A row starts with a photo: the last one of that row.
            (!holds_photo(above)).then(|| before(above))?
        }
        (gdk::Key::Down, Some((_, last))) => {
            let below = last + columns;
            (below < count && !holds_photo(below)).then(|| before(below))?
        }
        _ => None,
    }
}

/// The menu of what can be done with a photo, opened by a right click.
#[derive(Clone)]
struct PhotoMenu {
    popover: gtk::PopoverMenu,
    selection: gtk::MultiSelection,
}

impl PhotoMenu {
    /// Opens the menu at a point of `widget`.
    fn open_at(&self, widget: &gtk::Widget, x: f64, y: f64) {
        popup_at(&self.popover, widget, x, y);
    }
}

/// Opens a menu at a point of `widget`.
pub fn popup_at(menu: &gtk::PopoverMenu, widget: &gtk::Widget, x: f64, y: f64) {
    let Some(parent) = menu.parent() else {
        return;
    };
    let Some(point) = widget.compute_point(&parent, &gtk::graphene::Point::new(x as f32, y as f32))
    else {
        return;
    };
    menu.set_pointing_to(Some(&gdk::Rectangle::new(
        point.x() as i32,
        point.y() as i32,
        1,
        1,
    )));
    menu.popup();
}

/// The small pictures of the photos listed, and the cells showing photos
/// now: a picture read after its cell was drawn finds the cell there.
#[derive(Default)]
struct GridPictures {
    /// As JPEGs, by album then stem; empty for a photo that has none.
    jpegs: HashMap<String, HashMap<String, glib::Bytes>>,
    /// The albums whose pictures were asked for, read or not yet.
    asked: HashSet<String>,
    /// The albums read, the one read the longest ago first, each with the
    /// size of its pictures.
    read: VecDeque<(String, usize)>,
    shown: HashMap<(String, String), glib::WeakRef<gtk::Picture>>,
    /// The photos in view, when they are shown larger than their small
    /// pictures allow, with the file each is read from.
    sharp_wanted: Vec<((String, String), PathBuf)>,
    /// Those of them read so far; `None` for one that could not be.
    sharp: HashMap<(String, String), Option<gdk::Texture>>,
    /// The longer side they are read at.
    sharp_edge: i32,
    reading_sharp: bool,
}

/// How many bytes of small pictures are kept in memory: a page of all the
/// photos of a drive would otherwise hold gigabytes of them.
const PICTURES_KEPT: usize = 256 << 20;

/// Which of the albums read are to be forgotten, the one read the longest
/// ago first, for the pictures kept to fit in `room` bytes. An album with a
/// photo on screen is never forgotten.
fn albums_to_forget(
    read: &VecDeque<(String, usize)>,
    room: usize,
    on_screen: &HashSet<&str>,
) -> Vec<String> {
    let mut held: usize = read.iter().map(|(_, size)| size).sum();
    let mut forgotten = Vec::new();
    for (album, size) in read {
        if held <= room {
            break;
        }
        if !on_screen.contains(album.as_str()) {
            held -= size;
            forgotten.push(album.clone());
        }
    }
    forgotten
}

impl GridPictures {
    /// Forgets every picture: the grid is filled anew.
    fn clear(&mut self) {
        self.jpegs.clear();
        self.asked.clear();
        self.read.clear();
        self.sharp_wanted.clear();
        self.sharp.clear();
    }

    /// Keeps the pictures just read of an album, and forgets those of
    /// albums no longer on screen when there are too many.
    fn keep(&mut self, album: &str, pictures: Vec<(String, Vec<u8>)>) {
        let size = pictures.iter().map(|(_, jpeg)| jpeg.len()).sum();
        let pictures = pictures
            .into_iter()
            .map(|(stem, jpeg)| (stem.to_lowercase(), glib::Bytes::from_owned(jpeg)))
            .collect();
        self.jpegs.insert(album.to_string(), pictures);
        self.read.retain(|(known, _)| known != album);
        self.read.push_back((album.to_string(), size));
        let on_screen: HashSet<&str> = self.shown.keys().map(|(of, _)| of.as_str()).collect();
        for forgotten in albums_to_forget(&self.read, PICTURES_KEPT, &on_screen) {
            self.jpegs.remove(&forgotten);
            self.asked.remove(&forgotten);
            self.read.retain(|(known, _)| *known != forgotten);
        }
    }
}

/// What is said of the photos of the drive that have an XMP file, each
/// under the key `picture_key` gives its photo.
type Said = Rc<RefCell<HashMap<(String, String), Annotations>>>;
/// The stars rangée gives by itself to the measured photos, by album and
/// lowercase stem.
type OwnStars = Rc<RefCell<HashMap<(String, String), u8>>>;
/// The measured photos a face was found in, by album and lowercase stem.
type WithFace = Rc<RefCell<HashSet<(String, String)>>>;

/// What is known of the photos whose camera knew nothing of the lens, by
/// album and lowercase stem.
#[derive(Default)]
struct LensCheck {
    /// The lens the file of each names, if any.
    written: HashMap<(String, String), Option<String>>,
    doubts: HashMap<(String, String), Doubt>,
    /// The lenses they may have been taken with.
    known: Vec<KnownLens>,
}

/// Why a photo probably names the wrong lens, for the panel about it.
fn doubt_text(reason: Reason) -> String {
    match reason {
        Reason::Squeezed => tr("The faces are squeezed, which this lens does not do"),
        Reason::NotSqueezed => tr("The faces are not squeezed, which this lens does"),
        Reason::TooNear => {
            tr("With this lens, the photo would have been taken too close to the face")
        }
        Reason::Neighbours => tr("Photos taken just before or after were with another lens"),
    }
}

/// The lens proposed for all these photos: the only one there is a doubt for.
fn same_suggestion<'a>(doubts: impl Iterator<Item = &'a Doubt>) -> Option<SaidLens> {
    let mut suggested: Vec<&Option<SaidLens>> = doubts.map(|doubt| &doubt.suggested).collect();
    suggested.dedup();
    match suggested.as_slice() {
        [lens] => (*lens).clone(),
        _ => None,
    }
}

/// What the texts of a post are written from.
struct ToPost {
    said: Vec<Annotations>,
    /// The same as a model is told it, for each photo that says something.
    told: Vec<String>,
    album: Option<String>,
    /// One of `settings::LANGUAGES`.
    language: Cell<&'static str>,
}

/// The text proposed for a post: the titles of its photos, then their
/// captions, each said once.
fn proposed_text(said: &[Annotations]) -> String {
    let titles = said.iter().map(|said| said.title.as_str());
    let mut parts: Vec<&str> = Vec::new();
    for text in titles.chain(said.iter().map(|said| said.caption.as_str())) {
        if !text.is_empty() && !parts.contains(&text) {
            parts.push(text);
        }
    }
    parts.join("\n\n")
}

/// The hashtags proposed for a post: the keywords of its photos, in the
/// language of this code, without the names of the people.
fn proposed_hashtags(said: &[Annotations], language: &str) -> Vec<String> {
    let people: HashSet<String> = said
        .iter()
        .flat_map(|said| &said.people)
        .map(|name| name.to_lowercase())
        .collect();
    let mut hashtags: Vec<String> = Vec::new();
    for word in said.iter().flat_map(|said| &said.keywords) {
        if people.contains(&word.to_lowercase()) {
            continue;
        }
        if let Some(hashtag) =
            rangee_core::pixelfed::hashtag(rangee_core::keyword_list::shown(word, language))
            && !hashtags.contains(&hashtag)
        {
            hashtags.push(hashtag);
        }
    }
    hashtags
}

/// The formats of a photo as its label writes them, with a word for the
/// XMP files there are for it, whatever wrote them, one for the copies
/// of it other software exported, and an arrow when it was published.
fn formats_label(formats: &str, has_xmp: bool, has_export: bool, published: bool) -> String {
    let mut label = formats.to_string();
    if has_xmp {
        label.push_str("+xmp");
    }
    if has_export {
        label.push_str("+edit");
    }
    if published {
        label.push_str(" ↑");
    }
    label
}

/// Photos, each by its folder and its name, as the names of the photos of
/// each folder: the photos of a page may come from several.
fn by_folder(photos: Vec<(String, String)>) -> Vec<(String, Vec<String>)> {
    let mut by_folder: Vec<(String, Vec<String>)> = Vec::new();
    for (folder, stem) in photos {
        match by_folder.iter_mut().find(|(known, _)| *known == folder) {
            Some((_, stems)) => stems.push(stem),
            None => by_folder.push((folder, vec![stem])),
        }
    }
    by_folder
}

/// Sets apart the folders all of whose photos are given, `held` telling how
/// many each holds, from those of which only some are.
fn whole_albums(
    photos: Vec<(String, Vec<String>)>,
    held: impl Fn(&str) -> Option<u64>,
) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let (whole, some): (Vec<_>, Vec<_>) = photos
        .into_iter()
        // One photo clicked is wanted now, even alone in its album.
        .partition(|(folder, stems)| stems.len() > 1 && held(folder) == Some(stems.len() as u64));
    (whole.into_iter().map(|(folder, _)| folder).collect(), some)
}

/// The album of a service proposed for photos, each by its folder and its
/// name: the album they are all of, nothing when they are of several or
/// of none.
fn proposed_album(photos: &[(String, String)]) -> String {
    let mut names = photos.iter().map(|(folder, _)| {
        AlbumTarget::from_relative_path(folder).and_then(|target| target.name().map(str::to_string))
    });
    match names.next().flatten() {
        Some(first) if names.all(|name| name.as_deref() == Some(&first)) => first,
        _ => String::new(),
    }
}

/// The photos that are not among those `marked`.
fn left_unmarked(
    photos: Vec<(String, String)>,
    marked: &[(String, String)],
) -> Vec<(String, String)> {
    let marked: HashSet<_> = marked.iter().collect();
    photos
        .into_iter()
        .filter(|photo| !marked.contains(photo))
        .collect()
}

/// What the panel says of where a photo was published: the service with
/// its first letter large, and the day.
fn published_text(published: &Published) -> String {
    let mut service = published.service.clone();
    if let Some(first) = service.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    format!(
        "{service} — {}",
        published.at.get(..10).unwrap_or(&published.at)
    )
}

/// What the viewer says of the version it shows of a photo that has
/// exported copies: they come first, then what the camera made.
fn version_text(shown: usize, exports: &[String]) -> Option<String> {
    if exports.is_empty() {
        return None;
    }
    let what = match exports.get(shown) {
        Some(export) => format!("{} {export}", tr("Exported copy:")),
        None => tr("The camera's photo"),
    };
    Some(format!(
        "{what} — {} {} {} — {}",
        shown + 1,
        tr("of"),
        exports.len() + 1,
        tr("E for the next version")
    ))
}

/// What the XMP file other software keeps for a file says, as the lines of
/// the panel: only what the file tells.
fn other_sidecar_lines(found: &rangee_core::xmp::OtherSidecar) -> Vec<(String, String)> {
    let said = &found.annotations;
    [
        (tr("Written by"), found.software.clone()),
        (
            tr("Stars"),
            match said.stars {
                0 => String::new(),
                stars => "★".repeat(stars.into()),
            },
        ),
        (
            tr("Colour label"),
            said.label.map(label_name).unwrap_or_default(),
        ),
        (tr("Title"), said.title.clone()),
        (tr("Caption"), said.caption.clone()),
        (tr("Keywords"), said.keywords.join(", ")),
        (tr("Author"), found.creators.join(", ")),
        (tr("Rights"), found.rights.clone()),
        (tr("Edit steps"), found.edit_steps.join(", ")),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .collect()
}

/// The stars photos share, if they all have as many.
fn same_stars(mut stars: impl Iterator<Item = u8>) -> Option<u8> {
    let first = stars.next()?;
    stars.all(|other| other == first).then_some(first)
}

/// The colour label photos share, if they all have the same.
fn same_label(said: &[Annotations]) -> Option<Label> {
    let first = said.first()?.label?;
    said.iter()
        .all(|said| said.label == Some(first))
        .then_some(first)
}

/// Shows over a photo of the list what was measured of it, with its place
/// among its look-alikes, or hides them.
fn show_cell_quality(picture: &gtk::Picture, measured: &GridQuality, key: &(String, String)) {
    if let Some(quality) = over_picture::<gtk::DrawingArea>(picture, "quality") {
        quality.set_visible(measured.levels.contains_key(key));
        quality.queue_draw();
    }
    let Some(group) = over_picture::<gtk::Box>(picture, "alike-group") else {
        return;
    };
    // Just above the name while quality is shown, off its bars.
    let (across, down, under) = if measured.shown != ShownQuality::Nothing {
        (gtk::Align::Start, gtk::Align::End, 21)
    } else {
        (gtk::Align::End, gtk::Align::Center, 0)
    };
    group.set_halign(across);
    group.set_valign(down);
    group.set_margin_bottom(under);
    if let Some(rank) = group.first_child().and_downcast::<gtk::Label>() {
        show_rank(&rank, measured.ranks.get(key));
    }
}

/// Says the place of a photo among its look-alikes, when it has some.
fn show_rank(label: &gtk::Label, ranked: Option<&rangee_core::library_db::Ranked>) {
    label.set_visible(ranked.is_some());
    if let Some(ranked) = ranked {
        label.set_text(&format!(
            "#{}/{} · {:.0} %",
            ranked.rank,
            ranked.of,
            ranked.score * 100.0
        ));
    }
}

/// What lies over the picture of a photo in its cell and has this class.
fn over_picture<W: IsA<gtk::Widget>>(picture: &gtk::Picture, class: &str) -> Option<W> {
    std::iter::successors(picture.next_sibling(), |widget| widget.next_sibling())
        .find(|widget| widget.has_css_class(class))
        .and_downcast()
}

/// Asks over a photo which lens took it, when it probably names the wrong
/// one: to leave it so, to take the lens proposed, or another.
fn show_lens_question(
    question: &gtk::Box,
    check: &LensCheck,
    key: &(String, String),
    sender: &Sender<Message>,
) {
    clear(question);
    let doubt = check.doubts.get(key);
    question.set_visible(doubt.is_some());
    let Some(doubt) = doubt else {
        return;
    };
    let written = check
        .written
        .get(key)
        .cloned()
        .flatten()
        .unwrap_or_default();
    let asked = format!("{} ({written})", tr("Wrong lens?"));
    let words = shortened(&asked);
    words.set_tooltip_text(Some(&format!("{asked}\n{}", doubt_text(doubt.reason))));
    question.append(&words);
    // On two lines over a small photo, for the lens proposed to be read.
    let answers = lens_answers(check, &[(doubt.album.clone(), doubt.stem.clone())], sender);
    answers.set_align(0.5);
    question.append(&answers);
}

/// A word that gives way when there is no room.
fn shortened(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label
}

/// What can be said of the lens of photos whose camera knew nothing of it,
/// over a photo as in the panel: when some probably name the wrong one, to
/// leave it so or to take the one proposed, for these; and another, for all.
fn lens_answers(
    check: &LensCheck,
    photos: &[(String, String)],
    sender: &Sender<Message>,
) -> adw::WrapBox {
    let key = |photo: &(String, String)| (photo.0.clone(), photo.1.to_lowercase());
    let doubted: Vec<(String, String)> = photos
        .iter()
        .filter(|photo| check.doubts.contains_key(&key(photo)))
        .cloned()
        .collect();
    let suggested = same_suggestion(doubted.iter().map(|photo| &check.doubts[&key(photo)]));
    let say = |photos: &[(String, String)], lens: Option<SaidLens>| {
        let (photos, sender) = (photos.to_vec(), sender.clone());
        move || {
            let (photos, lens) = (photos.clone(), lens.clone());
            post(&sender, Message::SayLens { photos, lens });
        }
    };
    let answers = adw::WrapBox::new();
    answers.set_child_spacing(3);
    answers.set_line_spacing(3);
    answers.set_wrap_policy(adw::WrapPolicy::Natural);
    if !doubted.is_empty() {
        let ignore = gtk::Button::with_label(&tr("Ignore"));
        ignore.set_tooltip_text(Some(&tr("The camera is right: do not ask again")));
        let said = say(&doubted, None);
        ignore.connect_clicked(move |_| said());
        answers.append(&ignore);
    }
    if let Some(lens) = &suggested {
        let accept = gtk::Button::new();
        accept.set_child(Some(&shortened(&lens.name)));
        accept.add_css_class("suggested-action");
        accept.set_tooltip_text(Some(&format!("{} {}", tr("It was"), lens.name)));
        let said = say(&doubted, Some(lens.clone()));
        accept.connect_clicked(move |_| said());
        answers.append(&accept);
    }

    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let popover = gtk::Popover::new();
    let offer = |label: &str, tooltip: Option<String>, chosen: Box<dyn Fn()>| {
        let choice = gtk::Button::with_label(label);
        choice.add_css_class("flat");
        choice.set_tooltip_text(tooltip.as_deref());
        let popover = popover.downgrade();
        choice.connect_clicked(move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            chosen();
        });
        list.append(&choice);
    };
    // The lens they all name is what is doubted; without a doubt it is the
    // way back to what the camera says.
    let mut written = doubted.iter().map(|photo| check.written.get(&key(photo)));
    let named = written.next().flatten().cloned().flatten();
    let named = named.filter(|named| written.all(|other| other == Some(&Some(named.clone()))));
    for lens in other_lenses(
        &check.known,
        named.as_deref().unwrap_or_default(),
        suggested.as_ref(),
    ) {
        offer(&lens.name, None, Box::new(say(photos, Some(lens.clone()))));
    }
    offer(
        &tr("No lens"),
        Some(tr("No lens is to be named for these photos")),
        Box::new(say(photos, Some(SaidLens::no_lens()))),
    );
    let (added, asked) = (photos.to_vec(), sender.clone());
    offer(
        &tr("Add a new one…"),
        Some(tr("Name a lens that no photo names yet")),
        Box::new(move || post(&asked, Message::NewLens(added.clone()))),
    );
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(300);
    scroller.set_child(Some(&list));
    popover.set_child(Some(&scroller));
    let other = gtk::MenuButton::new();
    other.set_label(&if doubted.is_empty() {
        tr("Choose the lens")
    } else {
        tr("Other")
    });
    other.set_tooltip_text(Some(&tr("Choose another lens without contacts")));
    other.set_popover(Some(&popover));
    answers.append(&other);
    answers
}

/// The lens typed in two fields: a name, and a focal length in millimetres
/// that may be left out. `None` while that is not what they say.
fn typed_lens(name: &str, focal: &str) -> Option<SaidLens> {
    let name = name.trim();
    let focal = focal.trim().trim_end_matches("mm").trim_end();
    let focal = match focal {
        "" => None,
        // Longer than any lens there is.
        focal => Some(
            focal
                .replace(',', ".")
                .parse()
                .ok()
                .filter(|focal| (1.0..=5000.0).contains(focal))?,
        ),
    };
    (!name.is_empty()).then(|| SaidLens::new(name, focal))
}

/// The lenses a photo may have been taken with, but the one it names and the
/// one proposed, which are offered apart.
fn other_lenses<'a>(
    known: &'a [KnownLens],
    written: &str,
    suggested: Option<&SaidLens>,
) -> Vec<&'a SaidLens> {
    known
        .iter()
        .map(|known| &known.lens)
        .filter(|lens| lens.name != written && Some(*lens) != suggested)
        .collect()
}

fn picture_key(photo: &PhotoRow) -> (String, String) {
    (photo.album.clone(), photo.stem.to_lowercase())
}

/// Shows the small picture of a photo in its cell, if both are there, or
/// the larger one read from its file. The small one is decoded away from the
/// main loop, so that scrolling stays smooth.
fn show_small_picture(
    pictures: &Rc<RefCell<GridPictures>>,
    sender: &Sender<Message>,
    key: (String, String),
) {
    let jpeg = {
        let pictures = pictures.borrow();
        let Some(cell) = pictures.shown.get(&key) else {
            return;
        };
        if let Some(Some(sharp)) = pictures.sharp.get(&key) {
            if let Some(cell) = cell.upgrade() {
                cell.set_paintable(Some(sharp));
            }
            return;
        }
        match pictures
            .jpegs
            .get(&key.0)
            .and_then(|album| album.get(&key.1))
        {
            Some(jpeg) if !jpeg.is_empty() => jpeg.clone(),
            // Known to have no picture: the icon lying under it says so.
            Some(_) => {
                let icon = pictures.shown[&key]
                    .upgrade()
                    .and_then(|picture| picture.prev_sibling());
                if let Some(icon) = icon {
                    icon.set_visible(true);
                }
                return;
            }
            None => return,
        }
    };
    let (pictures, sender) = (pictures.clone(), sender.clone());
    glib::spawn_future_local(async move {
        let decoded = gio::spawn_blocking(move || gdk::Texture::from_bytes(&jpeg)).await;
        // The cell may show another photo by now.
        let cell = pictures
            .borrow()
            .shown
            .get(&key)
            .and_then(glib::WeakRef::upgrade);
        match (decoded, cell) {
            // The larger one may have come first.
            (Ok(Ok(texture)), Some(cell)) => {
                if !matches!(pictures.borrow().sharp.get(&key), Some(Some(_))) {
                    cell.set_paintable(Some(&texture));
                }
            }
            (Ok(Err(error)), _) => post(&sender, Message::Log(format!("{}: {error}", key.1))),
            (Err(_), _) => post(
                &sender,
                Message::Log(format!(
                    "{}: {}",
                    key.1,
                    tr("its small picture was not decoded")
                )),
            ),
            (Ok(Ok(_)), None) => {}
        }
    });
}

/// What the tooltip of a photo says: what the grid has no room for.
fn photo_details(listed: &ListedPhoto) -> String {
    let photo = &listed.photo;
    let taken = photo.taken_at.replace('T', " ");
    let mut lines = vec![
        format!(
            "{} — {}, {}",
            photo.stem,
            photo.formats,
            glib::format_size(photo.size)
        ),
        if photo.dated {
            taken
        } else {
            format!("{taken} ({})", tr("file date"))
        },
        photo.album.clone(),
        // Every file is verified when it is imported; this tells when it
        // was last read again and found intact.
        match photo.verified_at.as_deref().and_then(local_time) {
            Some(when) => format!("{} {when}", tr("Verified")),
            None => tr("Not verified since import"),
        },
    ];
    match photo.position_origin {
        PositionOrigin::Borrowed => lines.push(tr("Position borrowed")),
        PositionOrigin::ByHand => lines.push(tr("Position set by hand")),
        PositionOrigin::Photo | PositionOrigin::Refused => {}
    }
    lines.join("\n")
}

/// What rangée recorded of a photo, for the panel about it: each a name and
/// a value.
fn record_lines(listed: &ListedPhoto) -> Vec<(String, String)> {
    let photo = &listed.photo;
    let taken = photo.taken_at.replace('T', " ");
    let mut lines = vec![
        (tr("Name"), photo.stem.clone()),
        (tr("Formats"), photo.formats.clone()),
        (
            tr("Size on the drive"),
            glib::format_size(photo.size).to_string(),
        ),
        (
            tr("Taken"),
            if photo.dated {
                taken
            } else {
                format!("{taken} ({})", tr("file date"))
            },
        ),
        (tr("Album"), photo.album.clone()),
        (
            tr("Imported"),
            local_time(&photo.imported_at).unwrap_or_else(|| photo.imported_at.clone()),
        ),
        (
            tr("Verified"),
            // Every file is verified when it is imported; this tells when
            // it was last read again and found intact.
            match photo.verified_at.as_deref().and_then(local_time) {
                Some(when) => when,
                None => tr("Not since import"),
            },
        ),
    ];
    let origin = match photo.position_origin {
        PositionOrigin::Borrowed => Some(tr("Borrowed from the photo nearest in time")),
        PositionOrigin::ByHand => Some(tr("Set by hand")),
        PositionOrigin::Refused => Some(tr("Refused")),
        PositionOrigin::Photo => None,
    };
    lines.extend(origin.map(|origin| (tr("Position"), origin)));
    lines
}

/// What the camera wrote of a photo, for the panel about it; what it did
/// not write is left out.
fn detail_lines(details: &Details) -> Vec<(String, String)> {
    let flash = details
        .flash_fired
        .map(|fired| if fired { tr("Fired") } else { tr("Not fired") });
    [
        (tr("Camera"), details.camera.clone()),
        (tr("Lens"), details.lens.clone()),
        (tr("Focal length"), details.focal_length.clone()),
        (tr("Aperture"), details.aperture.clone()),
        (tr("Exposure time"), details.exposure_time.clone()),
        (tr("ISO"), details.sensitivity.clone()),
        (tr("Exposure correction"), details.exposure_bias.clone()),
        (tr("Flash"), flash),
        (
            tr("Picture size"),
            details
                .size
                .map(|(width, height)| format!("{width} × {height}")),
        ),
        (
            tr("Position in the file"),
            details
                .position
                .map(|(latitude, longitude)| format!("{latitude:.5}, {longitude:.5}")),
        ),
    ]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect()
}

/// What a value counts for, when it is a number or a date: `23 mm`,
/// `f/2.8`, `1/250 s`, `-0.33 EV`, `2026-06-22 10:00`. `None` for a name,
/// and for what holds several numbers.
fn amount(value: &str) -> Option<f64> {
    for (format, length) in [("%Y-%m-%d %H:%M:%S", 19), ("%Y-%m-%d %H:%M", 16)] {
        if let Some(date) = value.get(..length)
            && let Ok(date) = chrono::NaiveDateTime::parse_from_str(date, format)
        {
            return Some(date.and_utc().timestamp() as f64);
        }
    }
    let mut words = value.strip_prefix("f/").unwrap_or(value).split(' ');
    let number = words.next()?;
    // After the number, a unit at most.
    if words
        .next()
        .is_some_and(|unit| unit.contains(|c: char| c.is_ascii_digit()))
        || words.next().is_some()
    {
        return None;
    }
    match number.split_once('/') {
        Some((above, below)) => {
            let below = below.parse::<f64>().ok().filter(|below| *below != 0.0)?;
            Some(above.parse::<f64>().ok()? / below)
        }
        None => number.parse().ok(),
    }
}

/// Two values as the ends of what lies between them.
fn interval(least: &str, most: &str) -> String {
    format!("{least} – {most}")
}

/// What several photos say on one line.
#[derive(Debug, PartialEq)]
enum Shared {
    /// All the same value.
    Same(String),
    /// Numbers or dates that differ: from the least to the most.
    Between(String),
    /// They differ otherwise, or some photo does not say.
    Differ,
}

/// The lines of several photos as those of one: each name once, in the
/// order they first come. Its value is the one every photo has; when they
/// differ and are all numbers or dates, the least and the most; nothing
/// when they differ otherwise, or when some photo lacks it.
fn shared_lines(per_photo: &[Vec<(String, String)>]) -> Vec<(String, Shared)> {
    let mut shared: Vec<(String, Shared)> = Vec::new();
    for (name, value) in per_photo.iter().flatten() {
        if shared.iter().any(|(known, _)| known == name) {
            continue;
        }
        let values: Option<Vec<&String>> = per_photo
            .iter()
            .map(|lines| lines.iter().find(|(n, _)| n == name).map(|(_, v)| v))
            .collect();
        let told = values.and_then(|values| {
            if values.iter().all(|other| *other == value) {
                return Some(Shared::Same(value.clone()));
            }
            let amounts: Vec<(f64, &String)> = values
                .into_iter()
                .map(|value| Some((amount(value)?, value)))
                .collect::<Option<_>>()?;
            let least = amounts.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
            let most = amounts.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some(Shared::Between(interval(least.1, most.1)))
        });
        shared.push((name.clone(), told.unwrap_or(Shared::Differ)));
    }
    shared
}

/// The rows of the selected photos, in the order they are listed.
fn selected_rows(selection: &gtk::MultiSelection) -> Vec<glib::BoxedAnyObject> {
    let chosen = selection.selection();
    (0..chosen.size() as u32)
        .filter_map(|nth| selection.item(chosen.nth(nth)).and_downcast())
        .collect()
}

/// Whether there is a photo at this place of the grid, and not a place left
/// empty for a group to have its rows for itself.
fn holds_photo(grid: &impl IsA<gio::ListModel>, place: u32) -> bool {
    grid.item(place)
        .and_downcast::<glib::BoxedAnyObject>()
        .is_some()
}

/// Where the first of the selected photos is in the list.
fn first_selected(selection: &gtk::MultiSelection) -> Option<u32> {
    let chosen = selection.selection();
    (0..chosen.size() as u32)
        .map(|nth| chosen.nth(nth))
        .find(|place| holds_photo(selection, *place))
}

/// One line of the panel about a photo: what it tells, in grey, then the
/// value, which can be selected and copied.
///
/// Without a value, the selected photos do not agree on it: it says so, in
/// grey.
fn info_line(name: &str, value: &Shared) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Vertical, 0);
    line.append(&left_label(name, Some("caption")));
    line.first_child()
        .expect("just appended")
        .add_css_class("dim-label");
    // In grey, what is not the value of every photo.
    let value = match value {
        Shared::Differ => {
            line.append(&left_label(&tr("Different values"), Some("dim-label")));
            return line;
        }
        Shared::Between(ends) => left_label(ends, Some("dim-label")),
        Shared::Same(value) => left_label(value, None),
    };
    value.set_selectable(true);
    value.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    line.append(&value);
    line
}

/// The size of a photo in words: that of its file, or, when it has
/// several, their total and then the size of each, a format being named
/// once for all its files: `40 MB (jpg: 10 MB + 10 MB + raw: 20 MB)`.
fn size_text(files: &[(String, u64)]) -> String {
    let total = glib::format_size(files.iter().map(|(_, size)| size).sum()).to_string();
    if files.len() < 2 {
        return total;
    }
    let mut named: Option<&str> = None;
    let each: Vec<String> = files
        .iter()
        .map(|(format, size)| {
            let size = glib::format_size(*size);
            if named.replace(format) == Some(format) {
                size.to_string()
            } else {
                format!("{format}: {size}")
            }
        })
        .collect();
    format!("{total} ({})", each.join(" + "))
}

/// The EXIF fields the panel tells in lines of its own, by their names in
/// the standard.
const FIELDS_SHOWN: [&str; 14] = [
    "Make",
    "Model",
    "LensModel",
    "FocalLength",
    "FNumber",
    "ExposureTime",
    "PhotographicSensitivity",
    "ExposureBiasValue",
    "Flash",
    "PixelXDimension",
    "PixelYDimension",
    "DateTimeOriginal",
    "Artist",
    "Copyright",
];

/// The EXIF fields of a photo that the panel does not tell already. The
/// fields of the position all start with `GPS`.
fn other_fields(fields: Vec<(String, String)>) -> Vec<(String, String)> {
    fields
        .into_iter()
        .filter(|(name, _)| !FIELDS_SHOWN.contains(&name.as_str()) && !name.starts_with("GPS"))
        .collect()
}

/// Who made a photo and under which terms, as its EXIF block tells, out of
/// all its fields.
fn credit_lines(fields: &[(String, String)]) -> Vec<(String, String)> {
    [("Artist", tr("Author")), ("Copyright", tr("Rights"))]
        .into_iter()
        .filter_map(|(field, name)| {
            let (_, value) = fields.iter().find(|(known, _)| known == field)?;
            // Written between quotes, as a text of the file.
            let value = value.trim_matches('"').trim();
            (!value.is_empty()).then(|| (name, value.to_string()))
        })
        .collect()
}

/// A part of the panel that folds, set apart from what is above it by a
/// line and from the edge by a margin, with its title in bold.
fn info_part(title: &str, lines: &[(String, String)]) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(6);
    content.set_margin_start(12);
    for (name, value) in lines {
        content.append(&info_line(name, &Shared::Same(value.clone())));
    }
    let heading = left_label(title, Some("heading"));
    heading.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    let expander = gtk::Expander::new(None);
    expander.set_label_widget(Some(&heading));
    expander.set_child(Some(&content));
    let part = gtk::Box::new(gtk::Orientation::Vertical, 6);
    part.set_margin_top(6);
    part.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    part.append(&expander);
    part
}

/// The cells of the photo grid: a picture, the name of the photo and, on
/// the page that offers positions, the place offered.
fn photo_cells(
    menu: &PhotoMenu,
    pictures: &Rc<RefCell<GridPictures>>,
    said: &Said,
    own_stars: &OwnStars,
    lens_check: &Rc<RefCell<LensCheck>>,
    quality: &Rc<RefCell<GridQuality>>,
    sender: &Sender<Message>,
) -> gtk::SignalListItemFactory {
    /// What a cell is made of, in the order it is built.
    struct Parts {
        cell: gtk::Widget,
        /// Shown in place of the picture of a photo that has none.
        no_picture: gtk::Image,
        picture: gtk::Picture,
        /// A play mark over the picture of a video.
        film: gtk::Image,
        /// The frame of a photo of a group that look alike.
        alike_frame: gtk::Box,
        formats: gtk::Label,
        /// A pin and a word: where the position comes from.
        position: gtk::Box,
        verified: gtk::Image,
        name: gtk::Label,
        /// The day, on the first photo of a day of the timeline.
        day: gtk::Label,
        /// Its stars, in the colour of its label.
        stars: gtk::Box,
        /// How many photos look like it, on a photo of such a group.
        alike: gtk::Button,
        note: gtk::Label,
    }
    fn parts(item: &glib::Object) -> (gtk::ListItem, Parts) {
        fn next<T: IsA<gtk::Widget>>(after: &impl IsA<gtk::Widget>) -> T {
            after
                .next_sibling()
                .and_downcast()
                .expect("setup built the cell in this order")
        }
        let item = item
            .downcast_ref::<gtk::ListItem>()
            .expect("the factory makes list items")
            .clone();
        let cell = item.child().expect("setup put a cell there");
        let frame: gtk::Overlay = cell
            .first_child()
            .and_downcast()
            .expect("a cell starts with its picture");
        let space = frame.first_child().expect("the frame has its room");
        let no_picture: gtk::Image = next(&space);
        let picture: gtk::Picture = next(&no_picture);
        let film: gtk::Image = next(&picture);
        let quality: gtk::DrawingArea = next(&film);
        let alike_frame: gtk::Box = next(&quality);
        let formats: gtk::Label = next(&alike_frame);
        let corner: gtk::Box = next(&formats);
        let position: gtk::Box = corner
            .first_child()
            .and_downcast()
            .expect("setup built the corner in this order");
        let verified: gtk::Image = next(&corner);
        let name: gtk::Label = next(&verified);
        let day: gtk::Label = next(&name);
        let stars: gtk::Box = next(&day);
        let group: gtk::Box = next(&stars);
        let rank: gtk::Label = group
            .first_child()
            .and_downcast()
            .expect("setup built the group in this order");
        let alike: gtk::Button = next(&rank);
        let note: gtk::Label = next(&frame);
        (
            item,
            Parts {
                cell,
                no_picture,
                picture,
                film,
                alike_frame,
                formats,
                position,
                verified,
                name,
                day,
                stars,
                alike,
                note,
            },
        )
    }

    let factory = gtk::SignalListItemFactory::new();
    let (menu, opened) = (menu.clone(), sender.clone());
    let measured = quality.clone();
    factory.connect_setup(move |_, item| {
        let item = item
            .downcast_ref::<gtk::ListItem>()
            .expect("the factory makes list items");
        // The picture lies over a frame of fixed size, so that a cell keeps
        // its size whatever the size of its picture.
        let space = gtk::Box::new(gtk::Orientation::Vertical, 0);
        space.add_css_class("thumb");
        let no_picture = gtk::Image::new();
        no_picture.add_css_class("no-picture");
        let picture = gtk::Picture::new();
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        let badge = |halign, valign| {
            let label = gtk::Label::new(None);
            label.add_css_class("badge");
            label.set_halign(halign);
            label.set_valign(valign);
            label
        };
        let formats = badge(gtk::Align::Start, gtk::Align::Start);
        let position = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        position.add_css_class("badge");
        // The pin of the map: the word is about where the photo was taken.
        position.append(&gtk::Image::from_icon_name("mark-location-symbolic"));
        position.append(&gtk::Label::new(None));
        let whole_screen = gtk::Button::from_icon_name("view-fullscreen-symbolic");
        whole_screen.add_css_class("badge");
        whole_screen.add_css_class("whole-screen");
        whole_screen.set_tooltip_text(Some(&tr("Full screen (F11)")));
        let (clicked, selection, asked) =
            (item.downgrade(), menu.selection.clone(), opened.clone());
        whole_screen.connect_clicked(move |_| {
            if let Some(line) = clicked.upgrade() {
                selection.select_item(line.position(), true);
                post(&asked, Message::ToggleFullScreen);
            }
        });
        // The button keeps the very corner, beside the word on the position.
        let corner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        corner.set_halign(gtk::Align::End);
        corner.set_valign(gtk::Align::Start);
        corner.append(&position);
        corner.append(&whole_screen);
        let verified = gtk::Image::from_icon_name("object-select-symbolic");
        verified.add_css_class("badge");
        verified.add_css_class("verified-mark");
        verified.set_halign(gtk::Align::End);
        verified.set_valign(gtk::Align::End);
        let frame = gtk::Overlay::new();
        frame.set_halign(gtk::Align::Center);
        frame.add_css_class("thumb-frame");
        frame.set_child(Some(&space));
        frame.add_overlay(&no_picture);
        frame.add_overlay(&picture);
        let film = gtk::Image::from_icon_name("media-playback-start-symbolic");
        film.add_css_class("film-mark");
        film.set_halign(gtk::Align::Center);
        film.set_valign(gtk::Align::Center);
        film.set_can_target(false);
        frame.add_overlay(&film);
        // Under the badges, so that they stay readable.
        let quality = gtk::DrawingArea::new();
        quality.add_css_class("quality");
        quality.set_can_target(false);
        let (drawn, small, measured) = (item.downgrade(), picture.downgrade(), measured.clone());
        quality.set_draw_func(move |_, context, width, height| {
            let Some(row) = drawn
                .upgrade()
                .and_then(|line| line.item())
                .and_downcast::<glib::BoxedAnyObject>()
            else {
                return;
            };
            let key = picture_key(&row.borrow::<ListedPhoto>().photo);
            let mut measured = measured.borrow_mut();
            // The colours are counted once the small picture is there.
            if !measured.curves.contains_key(&key)
                && let Some(texture) = small
                    .upgrade()
                    .and_then(|picture| picture.paintable())
                    .and_downcast::<gdk::Texture>()
            {
                measured
                    .curves
                    .insert(key.clone(), Rc::new(Curves::of(&texture)));
            }
            if let Some(levels) = measured.levels.get(&key) {
                draw_cell_quality(
                    context,
                    measured.shown,
                    (f64::from(width), f64::from(height)),
                    levels,
                    measured.curves.get(&key).map(Rc::as_ref),
                );
            }
        });
        let redrawn = quality.downgrade();
        picture.connect_paintable_notify(move |_| {
            if let Some(quality) = redrawn.upgrade() {
                quality.queue_draw();
            }
        });
        frame.add_overlay(&quality);
        let alike_frame = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        alike_frame.add_css_class("alike-frame");
        alike_frame.set_can_target(false);
        frame.add_overlay(&alike_frame);
        frame.add_overlay(&formats);
        frame.add_overlay(&corner);
        frame.add_overlay(&verified);
        // The name lies over the picture, so that rows of photos touch.
        let name = badge(gtk::Align::Start, gtk::Align::End);
        name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        name.add_css_class("photo-name");
        frame.add_overlay(&name);
        let day = badge(gtk::Align::Center, gtk::Align::Start);
        day.add_css_class("day-mark");
        frame.add_overlay(&day);
        let (clicked, asked) = (item.downgrade(), opened.clone());
        let photo_clicked = move || {
            let row = clicked
                .upgrade()
                .and_then(|line| line.item())
                .and_downcast::<glib::BoxedAnyObject>()?;
            let photo = &row.borrow::<ListedPhoto>().photo;
            Some((photo.album.clone(), photo.stem.clone()))
        };
        let (rated, photo_rated) = (opened.clone(), photo_clicked.clone());
        let stars = rating::badge(
            move || {
                if let Some((album, stem)) = photo_clicked() {
                    post(&asked, Message::ProcessPhoto(album, stem));
                }
            },
            move |stars| {
                if let Some((album, stem)) = photo_rated() {
                    post(&rated, Message::RatePhoto(album, stem, stars));
                }
            },
        );
        stars.set_halign(gtk::Align::Center);
        stars.set_valign(gtk::Align::End);
        frame.add_overlay(&stars);
        // On a photo of a group of photos that look alike: how many they
        // are. Clicking it selects them all.
        let alike = gtk::Button::new();
        alike.add_css_class("badge");
        alike.add_css_class("alike");
        let (clicked, asked) = (item.downgrade(), opened.clone());
        alike.connect_clicked(move |_| {
            let group = clicked
                .upgrade()
                .and_then(|line| line.item())
                .and_downcast::<glib::BoxedAnyObject>()
                .and_then(|row| row.borrow::<ListedPhoto>().alike.clone());
            if let Some(alike) = group {
                post(&asked, Message::SelectAlike(alike.group));
            }
        });
        let rank = badge(gtk::Align::Start, gtk::Align::Center);
        let group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        group.add_css_class("alike-group");
        group.append(&rank);
        group.append(&alike);
        frame.add_overlay(&group);
        // Over a photo marked to be moved to the trash: the style shows it
        // on a marked frame only.
        let trash_mark = gtk::Image::from_icon_name("user-trash-symbolic");
        trash_mark.add_css_class("trash-mark");
        trash_mark.set_halign(gtk::Align::Center);
        trash_mark.set_valign(gtk::Align::Center);
        trash_mark.set_can_target(false);
        frame.add_overlay(&trash_mark);
        let question = gtk::Box::new(gtk::Orientation::Vertical, 3);
        question.add_css_class("badge");
        question.add_css_class("lens-question");
        question.set_halign(gtk::Align::Center);
        // Just above the ratings, where it hides the fewest faces.
        question.set_valign(gtk::Align::End);
        question.set_margin_bottom(36);
        frame.add_overlay(&question);
        // Ticking a photo selects it along with those already selected,
        // which a plain click does not.
        let tick = gtk::CheckButton::new();
        tick.add_css_class("photo-tick");
        tick.set_tooltip_text(Some(&tr(
            "Select this photo along with those already selected",
        )));
        tick.set_halign(gtk::Align::End);
        tick.set_valign(gtk::Align::End);
        item.bind_property("selected", &tick, "active")
            .sync_create()
            .build();
        let (ticked, selection) = (item.downgrade(), menu.selection.clone());
        tick.connect_toggled(move |tick| {
            let Some(line) = ticked.upgrade() else {
                return;
            };
            // Nothing to do when the tick only follows the selection.
            if tick.is_active() == line.is_selected() {
                return;
            }
            if tick.is_active() {
                selection.select_item(line.position(), false);
            } else {
                selection.unselect_item(line.position());
            }
        });
        frame.add_overlay(&tick);
        // Seen only on the photo under the pointer.
        crate::compare::show_under_pointer(&frame, &whole_screen);
        let note = gtk::Label::new(None);
        note.set_ellipsize(gtk::pango::EllipsizeMode::End);
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 4);
        cell.add_css_class("photo-cell");
        cell.append(&frame);
        cell.append(&note);

        // A photo can be dragged to a folder of the left panel; one of
        // several selected photos takes the others along.
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        let (dragged, selection) = (item.downgrade(), menu.selection.clone());
        drag.connect_prepare(move |_, _, _| {
            let line = dragged.upgrade()?;
            let rows = if selection.is_selected(line.position()) {
                selected_rows(&selection)
            } else {
                line.item().and_downcast().into_iter().collect()
            };
            let photos: Vec<(String, String)> = rows
                .iter()
                .map(|row| {
                    let photo = &row.borrow::<ListedPhoto>().photo;
                    (photo.album.clone(), photo.stem.clone())
                })
                .collect();
            let payload = glib::BoxedAnyObject::new(DraggedPhotos(photos));
            Some(gdk::ContentProvider::for_value(&payload.to_value()))
        });
        cell.add_controller(drag);

        // While several photos are selected, a plain click on one adds it
        // to them or takes it away, and does not leave it alone selected.
        // Done when the button is let go, where the grid would select:
        // a drag and a double click go their usual way.
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        let (clicked, selection) = (item.downgrade(), menu.selection.clone());
        let opening = opened.clone();
        // Whether the click before this one was taken here.
        let taken = Cell::new(false);
        click.connect_released(move |gesture, presses, _, _| {
            let Some(line) = clicked.upgrade() else {
                return;
            };
            // The second click of a double click: the first one was taken
            // here, so the grid does not know of the pair. The photo is
            // opened as the grid would, alone selected.
            if presses == 2 && taken.replace(false) {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                selection.select_item(line.position(), true);
                post(&opening, Message::ActivatePhoto);
                return;
            }
            taken.set(false);
            let with_a_key = gesture
                .current_event_state()
                .intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK);
            if with_a_key || selected_rows(&selection).len() < 2 {
                return;
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            taken.set(true);
            if line.is_selected() {
                selection.unselect_item(line.position());
            } else {
                selection.select_item(line.position(), false);
            }
        });
        cell.add_controller(click);

        let right_click = gtk::GestureClick::new();
        right_click.set_button(gdk::BUTTON_SECONDARY);
        let menu = menu.clone();
        let line = item.downgrade();
        right_click.connect_pressed(move |gesture, _, x, y| {
            let (Some(line), Some(widget)) = (line.upgrade(), gesture.widget()) else {
                return;
            };
            // The menu is about the photo under the pointer.
            // Unless it is one of several selected: the menu is then about
            // them all.
            if !menu.selection.is_selected(line.position()) {
                menu.selection.select_item(line.position(), true);
            }
            menu.open_at(&widget, x, y);
        });
        cell.add_controller(right_click);
        item.set_child(Some(&cell));
    });
    let (shared, loading, said) = (pictures.clone(), sender.clone(), said.clone());
    let (own_stars, lens_check) = (own_stars.clone(), lens_check.clone());
    let measured = quality.clone();
    factory.connect_bind(move |_, item| {
        let (item, parts) = parts(item);
        let row = item.item().and_downcast::<glib::BoxedAnyObject>();
        parts.cell.set_visible(row.is_some());
        item.set_selectable(row.is_some());
        item.set_activatable(row.is_some());
        item.set_focusable(row.is_some());
        // A place left empty.
        let Some(row) = row else {
            return;
        };
        let listed = row.borrow::<ListedPhoto>();
        let photo = &listed.photo;
        parts.name.set_text(&photo.stem);
        parts
            .day
            .set_text(listed.day.as_deref().unwrap_or_default());
        parts.day.set_visible(listed.day.is_some());
        parts
            .note
            .set_text(listed.offer.as_ref().map_or("", |(_, place)| place));
        parts.note.set_visible(listed.offer.is_some());
        parts.cell.set_tooltip_text(Some(&photo_details(&listed)));
        let framed = listed.alike.as_ref().and_then(|alike| alike.frame);
        let marks: [(&gtk::Widget, &str, bool); 4] = [
            (parts.alike_frame.upcast_ref(), "framed", framed.is_some()),
            (
                parts.alike_frame.upcast_ref(),
                "second",
                framed.is_some_and(|frame| frame.second_colour),
            ),
            (parts.alike.upcast_ref(), "framed", framed.is_some()),
            (
                parts.alike.upcast_ref(),
                "second",
                framed.is_some_and(|frame| frame.second_colour),
            ),
        ];
        for (widget, class, on) in marks {
            if on {
                widget.add_css_class(class);
            } else {
                widget.remove_css_class(class);
            }
        }
        // A group is named once, on its first photo.
        parts
            .alike
            .set_visible(listed.alike.is_some() && framed.is_none_or(|frame| frame.first));
        if let Some(alike) = &listed.alike {
            parts.alike.set_label(&match framed {
                Some(_) => tr("{} look-alikes").replace("{}", &alike.count.to_string()),
                None => format!("≈ {}", alike.count),
            });
            parts.alike.set_tooltip_text(Some(&tr(
                "Photos that look alike. Click to select them all, then C compares them",
            )));
        }
        show_cell_quality(&parts.picture, &measured.borrow(), &picture_key(photo));
        parts.formats.set_text(&photo.formats);
        let origin = match photo.position_origin {
            PositionOrigin::Borrowed => Some(tr("borrowed")),
            PositionOrigin::ByHand => Some(tr("by hand")),
            PositionOrigin::Photo | PositionOrigin::Refused => None,
        };
        let word: gtk::Label = parts
            .position
            .last_child()
            .and_downcast()
            .expect("setup put a word after the pin");
        word.set_text(origin.as_deref().unwrap_or_default());
        parts.position.set_visible(origin.is_some());
        // Every photo was verified when imported: the mark is for those
        // read again since and found intact.
        parts.verified.set_visible(photo.verified_at.is_some());
        let film = is_video(photo);
        parts.film.set_visible(film);
        parts.no_picture.set_icon_name(Some(if film {
            "video-x-generic-symbolic"
        } else {
            "image-missing-symbolic"
        }));
        parts.no_picture.set_visible(false);
        let picture = parts.picture;
        show_mark(&picture, photo.marked);
        let key = picture_key(photo);
        rating::show(
            &parts.stars,
            said.borrow().get(&key),
            own_stars.borrow().get(&key).copied(),
        );
        if let Some(question) = over_picture(&picture, "lens-question") {
            show_lens_question(&question, &lens_check.borrow(), &key, &loading);
        }
        let unasked = {
            let mut shared = shared.borrow_mut();
            shared.shown.insert(key.clone(), picture.downgrade());
            shared.asked.insert(key.0.clone())
        };
        if unasked {
            post(&loading, Message::PicturesWanted(key.0.clone()));
        }
        show_small_picture(&shared, &loading, key);
    });
    let shared = pictures.clone();
    factory.connect_unbind(move |_, item| {
        let (_, Parts { picture, .. }) = parts(item);
        picture.set_paintable(gdk::Paintable::NONE);
        shared
            .borrow_mut()
            .shown
            .retain(|_, cell| cell.upgrade().is_some_and(|cell| cell != picture));
    });
    factory
}

/// The code of the language of the interface.
fn interface_language() -> String {
    language_code(
        &glib::language_names()
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>(),
    )
}

pub fn build(app: &adw::Application, options: Options) -> Result<(), glib::Error> {
    let Options { extra, start } = options;
    let settings = Settings::load()?;
    keywords::show_in(interface_language());
    let (sender, receiver) = async_channel::unbounded::<Message>();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("rangée")
        .default_width(OPENING_WIDTH)
        .default_height(1000)
        .build();
    button_face::choose(settings.button_face(), &window);

    // Header: the ways through the work on the left, where you are in the
    // middle, what belongs to the application on the right.
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.add_css_class("toolbar");
    header.add_css_class("tight");
    // The header is full of buttons: this is the room to grab the window by.
    let grip = move_grip();
    grip.set_margin_start(8);
    grip.set_margin_end(8);
    header.append(&grip);
    let sidebar_button = icon_button(
        &sender,
        "sidebar-show-symbolic",
        tr("Show or hide the left panel"),
        || Message::ToggleSidebar,
    );
    header.append(&sidebar_button);
    let tooltip = button_face::tooltip_with_key(&tr("Back"), "<Alt>Left");
    let back = icon_button(&sender, "go-previous-symbolic", tooltip, || Message::Back);
    let tooltip = button_face::tooltip_with_key(&tr("Forward"), "<Alt>Right");
    let forward = icon_button(&sender, "go-next-symbolic", tooltip, || Message::Forward);
    header.append(&back);
    header.append(&forward);
    header.append(&icon_button(
        &sender,
        "go-home-symbolic",
        tr("Home"),
        || Message::Go(Place::Home),
    ));
    let history = PlaceList::new(&sender, gtk::SelectionMode::None);
    let history_button = gtk::MenuButton::new();
    history_button.set_icon_name("document-open-recent-symbolic");
    history_button.set_tooltip_text(Some(&tr("Places you have been")));
    history_button.add_css_class("flat");
    history_button.set_popover(Some(&popover_with(&history.list)));
    header.append(&history_button);

    let prompt = gtk::Entry::new();
    prompt.set_hexpand(true);
    prompt.set_margin_start(6);
    prompt.set_margin_end(6);
    prompt.set_placeholder_text(Some(&tr("Search an album or a date, or type a command")));
    let how =
        tr("Type part of an album name or a date to go there, or a command, then press Enter");
    prompt.set_tooltip_text(Some(&button_face::tooltip_with_key(&how, "<Control>l")));
    header.append(&prompt);
    let suggestions = PlaceList::new(&sender, gtk::SelectionMode::Single);
    let suggestions_popover = popover_with(&suggestions.list);
    suggestions_popover.set_parent(&prompt);
    suggestions_popover.set_autohide(false);
    suggestions_popover.set_has_arrow(false);
    suggestions_popover.set_can_focus(false);
    suggestions_popover.set_position(gtk::PositionType::Bottom);
    suggestions_popover.set_halign(gtk::Align::Start);

    let import_button = icon_button(
        &sender,
        "rangee-import-card-symbolic",
        tr("Import to working drive"),
        || Message::Go(Place::Import),
    );
    let import_done = Rc::new(Cell::new(None));
    let import_ring = progress_ring(&import_done, &import_button);
    let ringed = gtk::Overlay::new();
    ringed.set_child(Some(&import_button));
    ringed.add_overlay(&import_ring);
    let bookmark = text_button(&sender, tr("Bookmark this place"), || {
        Message::ToggleBookmark
    });
    bookmark.set_tooltip_text(Some(&tr(
        "Keep the page shown in the bookmarks, or take it out of them",
    )));
    let bookmarks = PlaceList::new(&sender, gtk::SelectionMode::None);
    let no_bookmark = gtk::Label::new(Some(&tr("No bookmark")));
    no_bookmark.add_css_class("dim-label");
    no_bookmark.set_margin_top(12);
    no_bookmark.set_margin_bottom(12);
    bookmarks.list.set_placeholder(Some(&no_bookmark));
    let bookmarks_button = gtk::MenuButton::new();
    bookmarks_button.set_icon_name("user-bookmarks-symbolic");
    bookmarks_button.set_tooltip_text(Some(&tr("Bookmarks")));
    bookmarks_button.add_css_class("flat");
    let kept = popover_with(&bookmarks.list);
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 6);
    if let Some(list) = kept.child() {
        kept.set_child(gtk::Widget::NONE);
        inside.append(&bookmark);
        inside.append(&list);
    }
    kept.set_child(Some(&inside));
    bookmarks_button.set_popover(Some(&kept));
    header.append(&bookmarks_button);
    header.append(&ringed);
    header.append(&icon_button(
        &sender,
        "rangee-settings-symbolic",
        tr("Settings"),
        || Message::Go(Place::Settings),
    ));

    let menu_sections: [Vec<MenuEntry>; 2] = [
        vec![
            (tr("Select the working drive"), "working-drive", || {
                Message::ChooseDrive
            }),
            (tr("Verify the drive"), "verify", || {
                Message::Go(Place::Verify)
            }),
        ],
        vec![
            (tr("Documentation"), "help", || Message::Go(Place::Help)),
            (tr("About rangée"), "about", || Message::About),
            (tr("Quit"), "quit", || Message::Quit),
        ],
    ];
    let menu = gio::Menu::new();
    let menu_actions = gio::SimpleActionGroup::new();
    for entries in menu_sections {
        let section = gio::Menu::new();
        for (label, name, message) in entries {
            let action = gio::SimpleAction::new(name, None);
            let sender = sender.clone();
            action.connect_activate(move |_, _| post(&sender, message()));
            menu_actions.add_action(&action);
            section.append(Some(&label), Some(&format!("menu.{name}")));
        }
        menu.append_section(None, &section);
    }
    window.insert_action_group("menu", Some(&menu_actions));
    let menu_button = gtk::MenuButton::new();
    menu_button.set_icon_name("open-menu-symbolic");
    menu_button.set_tooltip_text(Some(&tr("Verify the drive, documentation, quit")));
    menu_button.add_css_class("flat");
    menu_button.set_menu_model(Some(&menu));
    // F10 opens it, as in other applications.
    menu_button.set_primary(true);
    let bell = Bell::new(app.upcast_ref(), &sender);
    header.append(&bell.button);
    header.append(&menu_button);
    header.append(&gtk::WindowControls::new(gtk::PackType::End));

    // There is no title bar: dragging the header moves the window.
    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(&header));

    // Left panel.
    let mut sidebar = PlaceList::new(&sender, gtk::SelectionMode::None);
    sidebar.tree = true;
    let storages = Rc::new(RefCell::new(settings.storages()));
    let underway = Rc::new(Underway::default());
    let copies = Rc::new(Copies::default());
    sidebar.add_album_menu(storages.clone(), copies.clone());
    sidebar.list.add_css_class("navigation-sidebar");
    let sidebar_scroller = scrolled(&sidebar.list);
    sidebar_scroller.set_hexpand(false);
    sidebar_scroller.add_css_class("sidebar-pane");
    sidebar_scroller.set_width_request(crate::settings::NARROWEST_SIDEBAR);

    // Pages.
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let home = page_box();
    home.set_spacing(18);
    let home_column = adw::Clamp::new();
    home_column.set_maximum_size(HOME_WIDTH);
    // All of the window is used up to that width: a row holds more cards.
    home_column.set_tightening_threshold(HOME_WIDTH);
    home_column.set_child(Some(&home));
    stack.add_named(&scrolled(&home_column), Some("home"));

    // Boxed photo rows, and plain objects for the places left empty.
    let photos = gio::ListStore::new::<glib::Object>();
    let photo_selection = gtk::MultiSelection::new(Some(photos.clone()));
    let selected = sender.clone();
    photo_selection
        .connect_selection_changed(move |_, _, _| post(&selected, Message::PhotoSelected));
    let photos_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    // The same actions serve the menu of a photo and the line above them.
    let photo_actions = gio::SimpleActionGroup::new();
    let mut actions_need_ai = std::mem::take(&mut sidebar.actions_need_ai);
    let selection_actions: [(&str, MessageMaker); 14] = [
        ("here", || Message::OpenPhoto(OpenWith::Here)),
        ("full-screen", || Message::ToggleFullScreen),
        ("raw", || Message::OpenPhoto(OpenWith::Raw)),
        ("edit", || Message::OpenPhoto(OpenWith::Edit)),
        ("view", || Message::OpenPhoto(OpenWith::View)),
        ("show-files", || Message::ShowPhotoFiles),
        ("compare", || Message::Compare),
        ("analyse", || Message::Process),
        ("publish", || Message::Publish),
        ("post", || Message::AskPost),
        ("copy-image", || Message::CopyImage),
        ("copy-files", || Message::CopyFiles),
        ("move", || Message::MoveToAlbum),
        ("mark", || Message::ToggleMark),
    ];
    for (name, message) in selection_actions {
        let entry = gio::SimpleAction::new(name, None);
        let sender = sender.clone();
        entry.connect_activate(move |_, _| post(&sender, message()));
        photo_actions.add_action(&entry);
    }
    let post_action = photo_actions
        .lookup_action("post")
        .and_downcast::<gio::SimpleAction>()
        .expect("it was just added");
    for ask in [WorkAsk::Redo, WorkAsk::Erase] {
        for job in Job::ALL {
            let entry = gio::SimpleAction::new(&work_action(ask, job), None);
            let sender = sender.clone();
            entry.connect_activate(move |_, _| post(&sender, Message::PhotosWork(job, ask)));
            photo_actions.add_action(&entry);
            if ask == WorkAsk::Redo {
                actions_need_ai.push((job, entry));
            }
        }
    }
    let photo_menu_model = gio::Menu::new();
    let judging = gio::Menu::new();
    for name in ["rating", "label"] {
        let item = gio::MenuItem::new(None, None);
        item.set_attribute_value("custom", Some(&name.to_variant()));
        judging.append_item(&item);
    }
    photo_menu_model.append_section(None, &judging);
    let opening = gio::Menu::new();
    opening.append(Some(&tr("Open")), Some("photo.here"));
    opening.append_item(&with_key(
        &tr("Full screen"),
        "photo.full-screen",
        Some("F11"),
    ));
    opening.append_submenu(Some(&tr("Open with")), &open_with_menu());
    photo_menu_model.append_section(None, &opening);
    let doing = gio::Menu::new();
    doing.append_item(&with_key(&tr("Compare"), "photo.compare", Some("c")));
    doing.append_submenu(Some(&tr("Analyse")), &analysis_menu("photo"));
    doing.append_submenu(Some(&tr("Share")), &share_menu());
    doing.append_submenu(Some(&tr("Copy")), &copy_menu());
    doing.append(Some(&tr("Move to an album…")), Some("photo.move"));
    photo_menu_model.append_section(None, &doing);
    let throwing = gio::Menu::new();
    throwing.append_item(&with_key(
        &tr("Mark for the trash, or unmark"),
        "photo.mark",
        Some("Delete"),
    ));
    photo_menu_model.append_section(None, &throwing);
    photos_page.insert_action_group("photo", Some(&photo_actions));
    let photo_popover = gtk::PopoverMenu::from_model(Some(&photo_menu_model));
    photo_popover.set_parent(&photos_page);
    photo_popover.set_has_arrow(false);
    photo_popover.set_halign(gtk::Align::Start);
    // The first two lines of the menu: rating and labelling need no key.
    let (rated, closed) = (sender.clone(), photo_popover.downgrade());
    let menu_rating = rating::Editor::new(move |stars| {
        if let Some(menu) = closed.upgrade() {
            menu.popdown();
        }
        post(&rated, Message::SetStars(stars));
    });
    let (labelled, closed) = (sender.clone(), photo_popover.downgrade());
    let menu_labels = rating::LabelPicker::new(move |label| {
        if let Some(menu) = closed.upgrade() {
            menu.popdown();
        }
        post(&labelled, Message::ToggleLabel(label));
    });
    for (name, title, tools) in [
        ("rating", tr("Your rating"), &menu_rating.row),
        ("label", tr("Colour label"), &menu_labels.row),
    ] {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        line.set_margin_start(12);
        line.set_margin_end(6);
        line.set_margin_top(3);
        line.set_margin_bottom(3);
        let title = left_label(&title, None);
        title.set_wrap(false);
        title.set_hexpand(true);
        line.append(&title);
        line.append(tools);
        photo_popover.add_child(&line, name);
    }
    let photo_menu = PhotoMenu {
        popover: photo_popover,
        selection: photo_selection.clone(),
    };
    let pictures: Rc<RefCell<GridPictures>> = Rc::default();
    let said = Said::default();
    let own_stars = OwnStars::default();
    let lens_check: Rc<RefCell<LensCheck>> = Rc::default();
    let grid_quality: Rc<RefCell<GridQuality>> = Rc::default();
    let photo_view = gtk::GridView::new(
        Some(photo_selection.clone()),
        Some(photo_cells(
            &photo_menu,
            &pictures,
            &said,
            &own_stars,
            &lens_check,
            &grid_quality,
            &sender,
        )),
    );
    // Until the grid is laid out and tells its width: no more columns than
    // a window as wide as it opens could hold. See `size_thumbs`.
    photo_view.set_max_columns(grid_columns(OPENING_WIDTH, settings.thumb_width()) as u32);
    photo_view.add_css_class("photos");
    photo_view.add_controller(files_drop(&sender, Message::FilesDroppedHere));
    let activate = sender.clone();
    photo_view.connect_activate(move |_, _| post(&activate, Message::ActivatePhoto));
    let photos_title = left_label("", Some("title-3"));
    // Two lines: what changes the view, then what is done to the photos.
    let photos_bar = gtk::Box::new(gtk::Orientation::Vertical, 6);
    photos_bar.set_margin_top(8);
    photos_bar.set_margin_bottom(8);
    photos_bar.set_margin_start(12);
    photos_bar.set_margin_end(12);
    let seeing = adw::WrapBox::new();
    seeing.set_child_spacing(8);
    seeing.set_line_spacing(6);
    let title_line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    title_line.set_hexpand(true);
    title_line.append(&photos_title);
    let selected_count = gtk::Label::new(None);
    selected_count.add_css_class("heading");
    selected_count.add_css_class("accent");
    title_line.append(&selected_count);
    let unselect_button = text_button(&sender, tr("Unselect all"), || Message::SelectNone);
    button_face::dress(&unselect_button, "edit-clear-symbolic", &tr("Unselect all"));
    unselect_button.set_valign(gtk::Align::Center);
    unselect_button.set_tooltip_text(Some(&tr("Select no photo (Escape)")));
    unselect_button.set_visible(false);
    title_line.append(&unselect_button);
    seeing.set_hexpand(true);
    seeing.set_align(1.0);
    title_line.append(&seeing);
    photos_bar.append(&title_line);
    // What is said of the photos on the left, what is done with them on the
    // right.
    let action_line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    action_line.add_css_class("photo-actions");
    photos_bar.append(&action_line);
    let doing = adw::WrapBox::new();
    doing.set_child_spacing(8);
    doing.set_line_spacing(6);
    doing.set_hexpand(true);
    doing.set_align(1.0);
    // On the timeline, the day of the photos the grid is scrolled to.
    let day_shown = gtk::Label::new(None);
    day_shown.add_css_class("title-3");
    day_shown.add_css_class("dim-label");
    seeing.append(&day_shown);
    let show = left_label(&tr("Show:"), Some("dim-label"));
    show.set_wrap(false);
    seeing.append(&show);
    let thumb_style = gtk::CssProvider::new();
    thumb_style.load_from_string(&thumb_rules(settings.thumb_width(), i32::MAX));
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(&window),
        &thumb_style,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let thumb_size = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        0.0,
        thumb_steps(*THUMB_WIDTHS.end()),
        1.0,
    );
    thumb_size.set_value(thumb_steps(settings.thumb_width()));
    thumb_size.set_size_request(140, -1);
    thumb_size.set_tooltip_text(Some(&tr("Size of the pictures")));
    let resized = sender.clone();
    thumb_size.connect_value_changed(move |scale| {
        post(
            &resized,
            Message::ThumbWidthChosen(thumb_width_at(scale.value())),
        );
    });
    // What each key presses, on the page of photos.
    let mut pressed_by: Vec<KeyOf> = Vec::new();
    let kinds = settings.shown_kinds();
    let photos_check = bar_check(
        &tr("Photos"),
        &tr("Show the photos"),
        "p",
        kinds != Kinds::Videos,
    );
    let videos_check = bar_check(
        &tr("Videos"),
        &tr("Show the videos"),
        "v",
        kinds != Kinds::Photos,
    );
    for (check, other) in [
        (&photos_check, &videos_check),
        (&videos_check, &photos_check),
    ] {
        let (sender, other) = (sender.clone(), other.downgrade());
        let (photos, videos) = (photos_check.downgrade(), videos_check.downgrade());
        check.connect_toggled(move |_| {
            let on = |check: &glib::WeakRef<gtk::CheckButton>| {
                check.upgrade().is_some_and(|check| check.is_active())
            };
            let kinds = match (on(&photos), on(&videos)) {
                (true, true) => Kinds::Both,
                (true, false) => Kinds::Photos,
                (false, true) => Kinds::Videos,
                // A page of nothing is no use: the other kind is shown,
                // and says so in turn.
                (false, false) => {
                    if let Some(other) = other.upgrade() {
                        other.set_active(true);
                    }
                    return;
                }
            };
            post(&sender, Message::KindsChosen(kinds));
        });
    }
    for (check, key) in [(photos_check, gdk::Key::p), (videos_check, gdk::Key::v)] {
        seeing.append(&check);
        pressed_by.push(ticked_by(key, check));
    }
    let alike_check = bar_check(
        &tr("Group"),
        &tr("Show the photos that look alike side by side in a frame, or each at its own time"),
        "l",
        settings.group_alike(),
    );
    let chosen = sender.clone();
    alike_check.connect_toggled(move |check| {
        post(&chosen, Message::GroupAlikeChosen(check.is_active()));
    });
    seeing.append(&alike_check);
    pressed_by.push(ticked_by(gdk::Key::l, alike_check));
    // Its box is empty, or holds a small web or small bars.
    let shown = settings.shown_quality();
    let quality_check = bar_check(
        &tr("Quality"),
        &tr("Show on each photo what was measured of it: as a spider web, as bars, or not"),
        "q",
        shown != ShownQuality::Nothing,
    );
    quality_check.add_css_class("quality");
    quality_check.add_css_class(shown.as_str());
    let (chosen, shown) = (sender.clone(), Cell::new(shown));
    quality_check.connect_toggled(move |check| {
        let before = shown.get();
        // Ticked again below, on its way from the web to the bars.
        if check.is_active() == (before != ShownQuality::Nothing) {
            return;
        }
        let next = before.next();
        shown.set(next);
        check.remove_css_class(before.as_str());
        check.add_css_class(next.as_str());
        check.set_active(next != ShownQuality::Nothing);
        post(&chosen, Message::ShownQualityChosen(next));
    });
    seeing.append(&quality_check);
    pressed_by.push(ticked_by(gdk::Key::q, quality_check.clone()));
    let filter_panel = FilterPanel::new(&sender);
    window.add_controller(filter_keys(
        pressed_by,
        filter_panel.button.clone(),
        filter_panel.clear.clone(),
    ));
    // Before it: the panel stays in place under the pointer when it shows.
    seeing.append(&filter_panel.clear);
    seeing.append(&filter_panel.button);
    // In the bar at the bottom: it is about the display, not the photos.
    let sizing = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let small = gtk::Image::from_icon_name("image-x-generic-symbolic");
    small.set_pixel_size(11);
    let large = gtk::Image::from_icon_name("image-x-generic-symbolic");
    large.set_pixel_size(18);
    sizing.append(&small);
    sizing.append(&thumb_size);
    sizing.append(&large);

    let rated = sender.clone();
    let bar_rating = rating::Editor::new(move |stars| post(&rated, Message::SetStars(stars)));
    let labelled = sender.clone();
    let bar_labels =
        rating::LabelPicker::new(move |label| post(&labelled, Message::ToggleLabel(label)));
    // What needs a photo selected, greyed until there is one.
    let on_selection: Vec<gtk::Widget> = vec![
        bar_rating.row.clone().upcast(),
        bar_labels.row.clone().upcast(),
    ];
    action_line.append(&bar_rating.row);
    action_line.append(&bar_labels.row);
    action_line.append(&doing);
    let compare_button = text_button(&sender, tr("Compare"), || Message::Compare);
    button_face::dress(&compare_button, "view-dual-symbolic", &tr("Compare"));
    compare_button.set_tooltip_text(Some(&tr(
        "Show the selected photos, from 2 to 16, side by side (C)",
    )));
    doing.append(&compare_button);
    let menus = [
        (
            "rangee-sparkle-full-symbolic",
            tr("Analyse"),
            tr(
                "Quality and look-alikes, people, descriptions: of the selected photos, or of all those shown when none is selected (A)",
            ),
            analysis_menu("photo"),
        ),
        (
            "send-to-symbolic",
            tr("Share"),
            tr(
                "Send photos to a server, for others to see them: those selected or, on Immich, all those shown when none is selected",
            ),
            share_menu(),
        ),
        (
            "edit-copy-symbolic",
            tr("Copy"),
            tr("Put the image, or the files, of the selected photos on the clipboard"),
            copy_menu(),
        ),
        (
            "document-open-symbolic",
            tr("Open with"),
            tr("Open the selected photo in another program"),
            open_with_menu(),
        ),
    ];
    let move_button = text_button(&sender, tr("Move"), || Message::MoveToAlbum);
    button_face::dress(&move_button, "folder-drag-accept-symbolic", &tr("Move"));
    move_button.set_tooltip_text(Some(&tr(
        "Move the selected photos, with all their files, to an album",
    )));
    let mut on_selection = on_selection;
    for (index, (icon, label, tooltip, model)) in menus.into_iter().enumerate() {
        let button = gtk::MenuButton::new();
        button_face::dress_menu(&button, icon, &label);
        button.set_always_show_arrow(true);
        button.set_tooltip_text(Some(&tooltip));
        button.set_menu_model(Some(&model));
        // Between copying and opening, as in the menu of a photo.
        if index == 3 {
            doing.append(&move_button);
            on_selection.push(move_button.clone().upcast());
        }
        doing.append(&button);
        // The first two, without a selection, are about all the photos shown.
        if index > 1 {
            on_selection.push(button.upcast());
        }
    }
    let mark_button = text_button(&sender, tr("Mark for the trash"), || Message::ToggleMark);
    button_face::dress(
        &mark_button,
        "user-trash-symbolic",
        &tr("Mark for the trash"),
    );
    mark_button.set_tooltip_text(Some(&tr(
        "Mark the selected photos, or take their mark away (Delete or Backspace). They stay here until the marked ones are moved to the trash",
    )));
    doing.append(&mark_button);
    on_selection.push(mark_button.clone().upcast());
    // Left and Right move that slider; the other keys go from photo to photo.
    let arrows = gtk::EventControllerKey::new();
    arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (grid, selection) = (photo_view.downgrade(), photo_selection.clone());
    let slider = thumb_size.clone();
    arrows.connect_key_pressed(move |_, key, _, held| {
        let with_a_key = held.intersects(
            gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::SHIFT_MASK
                | gdk::ModifierType::ALT_MASK,
        );
        let Some(grid) = grid.upgrade().filter(|_| !with_a_key) else {
            return glib::Propagation::Proceed;
        };
        let step = slider.adjustment().step_increment();
        match key {
            gdk::Key::Left | gdk::Key::KP_Left => slider.set_value(slider.value() - step),
            gdk::Key::Right | gdk::Key::KP_Right => slider.set_value(slider.value() + step),
            _ => {
                let holds_photo = |place| holds_photo(&selection, place);
                let (chosen, count) = (selection.selection(), selection.n_items());
                let from = (!chosen.is_empty()).then(|| (chosen.minimum(), chosen.maximum()));
                let Some(place) = led_to(key, from, grid.max_columns(), count, &holds_photo) else {
                    return glib::Propagation::Proceed;
                };
                let how = gtk::ListScrollFlags::SELECT | gtk::ListScrollFlags::FOCUS;
                grid.scroll_to(place, how, None);
            }
        }
        glib::Propagation::Stop
    });
    photo_view.add_controller(arrows);
    // Ctrl and the wheel over the pictures move it too.
    let wheel = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
    );
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    let slider = thumb_size.clone();
    wheel.connect_scroll(move |wheel, _, down| {
        if !crate::zoom::with_ctrl(wheel) {
            return glib::Propagation::Proceed;
        }
        let step = slider.adjustment().step_increment();
        slider.set_value(slider.value() - down * step);
        glib::Propagation::Stop
    });
    photo_view.add_controller(wheel);
    let grid_keys = gtk::EventControllerKey::new();
    let pressed = sender.clone();
    grid_keys.connect_key_pressed(move |_, key, _, held| {
        let message = match key {
            gdk::Key::Delete | gdk::Key::KP_Delete | gdk::Key::BackSpace => Message::ToggleMark,
            gdk::Key::Escape => Message::SelectNone,
            // Alone: with Ctrl, C copies.
            gdk::Key::c | gdk::Key::C if !held.contains(gdk::ModifierType::CONTROL_MASK) => {
                Message::Compare
            }
            gdk::Key::a | gdk::Key::A if !held.contains(gdk::ModifierType::CONTROL_MASK) => {
                Message::Process
            }
            key => match annotation_key(key) {
                Some(message) => message,
                None => return glib::Propagation::Proceed,
            },
        };
        post(&pressed, message);
        glib::Propagation::Stop
    });
    photo_view.add_controller(grid_keys);
    // Shown while photos of the list are marked.
    let trash_marked_button = text_button(&sender, String::new(), || Message::TrashMarked);
    trash_marked_button.add_css_class("destructive-action");
    trash_marked_button.set_tooltip_text(Some(&tr(
        "Move the marked photos, with all their files, to the trash of their album, from where they can be restored",
    )));
    trash_marked_button.set_visible(false);
    doing.append(&trash_marked_button);
    let unmark_button = text_button(&sender, tr("Unmark all"), || Message::UnmarkAll);
    button_face::dress(&unmark_button, "edit-undo-symbolic", &tr("Unmark all"));
    unmark_button.set_tooltip_text(Some(&tr(
        "Take the mark away from every marked photo of this page: none is moved to the trash",
    )));
    unmark_button.set_visible(false);
    doing.append(&unmark_button);
    let trash_button = text_button(&sender, tr("Trash of this album…"), || {
        Message::ShowTrash(None)
    });
    button_face::dress(
        &trash_button,
        "user-trash-full-symbolic",
        &tr("Trash of this album…"),
    );
    trash_button.set_tooltip_text(Some(&tr(
        "See the photos in the trash of this album, put them back or delete them for good",
    )));
    doing.append(&trash_button);
    // Beside the button of the left panel, of which it is the pair.
    let info_button = gtk::ToggleButton::new();
    info_button.set_icon_name("sidebar-show-right-symbolic");
    info_button.set_tooltip_text(Some(&tr(
        "Show or hide the right panel: what is known of the selected photos (Ctrl+I)",
    )));
    info_button.add_css_class("flat");
    info_button.set_active(settings.info_shown());
    let pressed = sender.clone();
    info_button.connect_toggled(move |button| {
        post(&pressed, Message::ShowInfo(button.is_active()));
    });
    header.insert_child_after(&info_button, Some(&sidebar_button));
    photos_page.append(&photos_bar);
    let position_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    position_bar.set_margin_bottom(8);
    position_bar.set_margin_start(12);
    position_bar.set_margin_end(12);
    let give_all = text_button(&sender, tr("Give them all a position"), || {
        Message::DecidePosition(Decision::AcceptAll)
    });
    give_all.add_css_class("suggested-action");
    give_all.set_tooltip_text(Some(&tr(
        "Every photo of the list takes the position shown in its line",
    )));
    let accept = text_button(&sender, tr("Accept"), || {
        Message::DecidePosition(Decision::Accept)
    });
    accept.set_tooltip_text(Some(&tr(
        "The selected photo takes the position shown in its line",
    )));
    let refuse = text_button(&sender, tr("Refuse"), || {
        Message::DecidePosition(Decision::Refuse)
    });
    refuse.set_tooltip_text(Some(&tr(
        "The selected photo keeps no position and is not offered one again",
    )));
    let borrow_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    borrow_buttons.append(&give_all);
    borrow_buttons.append(&accept);
    borrow_buttons.append(&refuse);
    position_bar.append(&borrow_buttons);
    let set_position = text_button(&sender, tr("Set the position…"), || Message::AskPosition);
    set_position.set_tooltip_text(Some(&tr(
        "Type where the selected photo was taken: coordinates or a place name",
    )));
    position_bar.append(&set_position);
    photos_page.append(&position_bar);

    // The viewer takes the place of the list; the selected photo of the list
    // is the one it shows.
    let picture = gtk::Picture::new();
    picture.set_can_shrink(true);
    picture.set_hexpand(true);
    picture.set_vexpand(true);
    let viewer = gtk::Overlay::new();
    viewer.add_css_class("viewer");
    viewer.set_focusable(true);
    let zoom = crate::zoom::Zoom::new(&picture);
    // A film plays in the place of the photo, with the play button and the
    // time bar GTK gives it.
    let film = gtk::Video::new();
    film.set_hexpand(true);
    film.set_vexpand(true);
    let viewer_stack = gtk::Stack::new();
    viewer_stack.add_named(&zoom.scroller, Some("photo"));
    viewer_stack.add_named(&film, Some("film"));
    viewer.set_child(Some(&viewer_stack));
    let viewer_buttons: [(&str, String, gtk::Align, gtk::Align, MessageMaker); 3] = [
        (
            "go-previous-symbolic",
            tr("Previous photo (Left)"),
            gtk::Align::Start,
            gtk::Align::Center,
            || Message::ViewerMove(-1),
        ),
        (
            "go-next-symbolic",
            tr("Next photo (Right)"),
            gtk::Align::End,
            gtk::Align::Center,
            || Message::ViewerMove(1),
        ),
        (
            "window-close-symbolic",
            tr("Back to the list (Escape)"),
            gtk::Align::End,
            gtk::Align::Start,
            || Message::CloseViewer,
        ),
    ];
    // What is hidden on the whole screen, beside the photo.
    let mut around_photo: Vec<gtk::Widget> = Vec::new();
    for (icon, tooltip, halign, valign, pressed) in viewer_buttons {
        let button = icon_button(&sender, icon, tooltip, pressed);
        button.remove_css_class("flat");
        button.add_css_class("osd");
        button.add_css_class("circular");
        button.set_halign(halign);
        button.set_valign(valign);
        button.set_margin_top(12);
        button.set_margin_bottom(12);
        button.set_margin_start(12);
        button.set_margin_end(12);
        viewer.add_overlay(&button);
        around_photo.push(button.upcast());
    }
    // As on the photos of the list: at the top right, under the pointer.
    // Its box is what the whole screen hides: the pointer rules the button.
    let whole_screen = icon_button(
        &sender,
        "view-fullscreen-symbolic",
        tr("Full screen (F11)"),
        || Message::ToggleFullScreen,
    );
    whole_screen.remove_css_class("flat");
    whole_screen.add_css_class("osd");
    whole_screen.add_css_class("circular");
    let corner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    corner.set_halign(gtk::Align::End);
    corner.set_valign(gtk::Align::Start);
    corner.set_margin_top(12);
    // Beside the button that closes the photo.
    corner.set_margin_end(56);
    corner.append(&whole_screen);
    viewer.add_overlay(&corner);
    crate::compare::show_under_pointer(&viewer, &whole_screen);
    around_photo.push(corner.upcast());
    let viewer_keys = gtk::EventControllerKey::new();
    let pressed = sender.clone();
    viewer_keys.connect_key_pressed(move |_, key, _, _| {
        let message = match key {
            // Its box is with the list, out of sight.
            gdk::Key::q | gdk::Key::Q => {
                quality_check.set_active(!quality_check.is_active());
                return glib::Propagation::Stop;
            }
            gdk::Key::Left => Message::ViewerMove(-1),
            gdk::Key::Right => Message::ViewerMove(1),
            gdk::Key::Escape => Message::CloseViewer,
            gdk::Key::Delete | gdk::Key::KP_Delete | gdk::Key::BackSpace => Message::ToggleMark,
            gdk::Key::space => Message::PlayOrPause,
            gdk::Key::e | gdk::Key::E => Message::ViewerVersion,
            key => match annotation_key(key) {
                Some(message) => message,
                None => return glib::Propagation::Proceed,
            },
        };
        post(&pressed, message);
        glib::Propagation::Stop
    });
    viewer.add_controller(viewer_keys);
    // A click on the photo takes the keys back from a field of the panel.
    let click = gtk::GestureClick::new();
    click.connect_pressed(|gesture, _, _, _| {
        if let Some(viewer) = gesture.widget() {
            viewer.grab_focus();
        }
    });
    viewer.add_controller(click);
    // Over the photo of the viewer: its stars, in the colour of its label.
    // The photo viewed is the one selected.
    let asked = sender.clone();
    let rated = sender.clone();
    let viewer_stars = rating::badge(
        move || post(&asked, Message::Process),
        move |stars| post(&rated, Message::SetStars(stars)),
    );
    viewer_stars.add_css_class("viewer-stars");
    viewer_stars.set_halign(gtk::Align::Center);
    viewer_stars.set_valign(gtk::Align::End);
    viewer_stars.set_margin_bottom(48);
    viewer.add_overlay(&viewer_stars);
    // Over the photo of the viewer when it has exported copies: which
    // version is shown.
    // Over the photo before, which stays until the one asked for is read.
    let viewer_reading = block_spinner(48);
    viewer_reading.add_css_class("reading");
    viewer_reading.set_halign(gtk::Align::Center);
    viewer_reading.set_can_target(false);
    viewer_reading.set_visible(false);
    viewer.add_overlay(&viewer_reading);
    let viewer_version = gtk::Label::new(None);
    viewer_version.add_css_class("badge");
    viewer_version.set_halign(gtk::Align::Start);
    viewer_version.set_valign(gtk::Align::Start);
    viewer_version.set_margin_top(12);
    viewer_version.set_margin_start(12);
    viewer_version.set_visible(false);
    viewer.add_overlay(&viewer_version);
    let render_button = gtk::Button::with_label(&tr("Render with darktable"));
    render_button.add_css_class("osd");
    render_button.set_tooltip_text(Some(&tr(
        "Have darktable make the picture of this raw file, with the edits made there",
    )));
    render_button.set_halign(gtk::Align::Start);
    render_button.set_valign(gtk::Align::Start);
    render_button.set_margin_top(12);
    render_button.set_margin_start(12);
    render_button.set_visible(false);
    let pressed_render = sender.clone();
    render_button.connect_clicked(move |_| post(&pressed_render, Message::RenderWithDarktable));
    viewer.add_overlay(&render_button);
    // Over the photo of the viewer: what was measured of it, if asked.
    let viewer_quality = gtk::Box::new(gtk::Orientation::Vertical, 0);
    viewer_quality.add_css_class("viewer-quality");
    viewer_quality.set_halign(gtk::Align::Start);
    viewer_quality.set_valign(gtk::Align::End);
    viewer_quality.set_can_target(false);
    viewer_quality.set_visible(false);
    viewer.add_overlay(&viewer_quality);
    // Over the photo of the viewer while it is marked.
    let viewer_mark = gtk::Label::new(Some(&tr("Marked for the trash")));
    viewer_mark.add_css_class("viewer-mark");
    viewer_mark.set_halign(gtk::Align::Center);
    viewer_mark.set_valign(gtk::Align::Start);
    viewer_mark.set_margin_top(12);
    viewer_mark.set_visible(false);
    viewer.add_overlay(&viewer_mark);
    let viewer_menu = gtk::GestureClick::new();
    viewer_menu.set_button(gdk::BUTTON_SECONDARY);
    let menu = photo_menu.clone();
    viewer_menu.connect_pressed(move |gesture, _, x, y| {
        if let Some(widget) = gesture.widget() {
            menu.open_at(&widget, x, y);
        }
    });
    viewer.add_controller(viewer_menu);
    let photo_stack = gtk::Stack::new();
    // Tells how wide the grid is, and when it changes: photos are sized to
    // fill its rows.
    let grid_room = gtk::DrawingArea::new();
    grid_room.set_hexpand(true);
    let resized = sender.clone();
    let grid = gtk::Box::new(gtk::Orientation::Vertical, 0);
    grid.append(&grid_room);
    let grid_scroller = scrolled(&photo_view);
    // Beside the photos: over them it would hide their boxes to tick. And
    // always there, for the photos not to change size with it.
    grid_scroller.set_overlay_scrolling(false);
    grid_scroller.set_vscrollbar_policy(gtk::PolicyType::Always);
    let scrolled_to = sender.clone();
    grid_scroller
        .vadjustment()
        .connect_value_changed(move |_| post(&scrolled_to, Message::GridScrolled));
    // Its content or its height changed: other photos are in view.
    let laid_out = sender.clone();
    grid_scroller
        .vadjustment()
        .connect_changed(move |_| post(&laid_out, Message::GridScrolled));
    let bar = grid_scroller.vscrollbar();
    let beside = move |width: i32| width - bar.measure(gtk::Orientation::Horizontal, -1).1;
    let left = beside.clone();
    grid_room.connect_resize(move |_, width, _| post(&resized, Message::GridRoom(left(width))));
    let (resized, room) = (sender.clone(), grid_room.clone());
    grid_scroller
        .vadjustment()
        .connect_page_size_notify(move |_| post(&resized, Message::GridRoom(beside(room.width()))));
    grid_scroller.set_vexpand(true);
    grid.append(&grid_scroller);
    photo_stack.add_named(&grid, Some("list"));
    // The bar acts on the list: over one photo or photos compared, it
    // would only take their room.
    let bar = photos_bar.clone();
    photo_stack.connect_visible_child_name_notify(move |stack| {
        bar.set_visible(stack.visible_child_name().as_deref() == Some("list"));
    });
    photo_stack.add_named(&viewer, Some("viewer"));
    let compare = crate::compare::Compare::new(
        &sender,
        &tr("Back to the list (Escape)"),
        &tr("Enlarge and move together"),
    );
    let compare_keys = gtk::EventControllerKey::new();
    let (pressed, enlarged) = (sender.clone(), compare.clone());
    compare_keys.connect_key_pressed(move |_, key, _, _| {
        match key {
            gdk::Key::plus | gdk::Key::KP_Add | gdk::Key::equal => enlarged.step(true),
            gdk::Key::minus | gdk::Key::KP_Subtract => enlarged.step(false),
            gdk::Key::asterisk | gdk::Key::KP_Multiply => enlarged.fit(),
            _ => {}
        }
        let message = match key {
            gdk::Key::Escape => Message::CloseCompare,
            gdk::Key::Delete | gdk::Key::KP_Delete | gdk::Key::BackSpace => Message::ToggleMark,
            key => match annotation_key(key) {
                Some(message) => message,
                None => return glib::Propagation::Proceed,
            },
        };
        post(&pressed, message);
        glib::Propagation::Stop
    });
    compare.root.add_controller(compare_keys);
    photo_stack.add_named(&compare.root, Some("compare"));
    // Beside the photos, what is known of the selected one.
    let info_lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
    for margin in [
        gtk::Box::set_margin_top,
        gtk::Box::set_margin_bottom,
        gtk::Box::set_margin_start,
        gtk::Box::set_margin_end,
    ] {
        margin(&info_lines, 12);
    }
    // Where the selected photos were taken: put in its section of the
    // lines each time they are filled, and scrolled with them.
    let info_map = crate::map::SmallMap::new(&sender);
    let info_scroller = scrolled(&info_lines);
    info_scroller.set_hexpand(false);
    info_scroller.set_width_request(crate::settings::NARROWEST_INFO);
    info_scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let info_panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    info_panel.append(&info_scroller);
    info_panel.set_visible(settings.info_shown());
    photo_stack.set_hexpand(true);
    // The line between the photos and the panel can be dragged.
    let beside = gtk::Paned::new(gtk::Orientation::Horizontal);
    beside.set_vexpand(true);
    beside.set_start_child(Some(&photo_stack));
    beside.set_end_child(Some(&info_panel));
    beside.set_shrink_start_child(false);
    beside.set_shrink_end_child(false);
    // A wider window gives its room to the photos, not to the panel.
    beside.set_resize_end_child(false);
    // The panel is placed from its width, which is what is remembered; that
    // can be done once the room for both is known.
    let (placed, wanted) = (Rc::new(Cell::new(false)), settings.info_width());
    let place = placed.clone();
    beside.connect_max_position_notify(move |beside| {
        if !place.get() && beside.width() > 0 {
            place.set(true);
            beside.set_position(beside.width() - wanted);
        }
    });
    let dragged = sender.clone();
    beside.connect_position_notify(move |beside| {
        if placed.get() && beside.end_child().is_some_and(|panel| panel.is_visible()) {
            post(
                &dragged,
                Message::InfoWidthChosen(beside.width() - beside.position()),
            );
        }
    });
    photos_page.append(&beside);
    stack.add_named(&photos_page, Some("photos"));
    let faces_page = crate::faces_page::FacesPage::new(&sender);
    stack.add_named(&faces_page.root, Some("faces"));
    let people_page = crate::faces_page::PeoplePage::new(&sender);
    stack.add_named(&people_page.root, Some("people"));
    let albums_page = AlbumsPage::new(&sender, storages.clone(), underway.clone(), copies.clone());
    stack.add_named(&albums_page.root, Some("albums"));
    let memories_page = MemoriesPage::new(&sender);
    stack.add_named(&memories_page.root, Some("memories"));
    let keyword_cloud = KeywordCloud::new(&sender);
    stack.add_named(&keyword_cloud.root, Some("keywords"));

    let import = build_import_page(
        &sender,
        settings.import_by_place(),
        Job::ALL.map(|job| settings.at_import(job)),
    );
    stack.add_named(&import.page, Some("import"));
    let verify = build_verify_page(&sender);
    stack.add_named(&scrolled(&verify.page), Some("verify"));
    let map = MapPage::new(&sender);
    if let Some(map) = &map {
        stack.add_named(map.widget(), Some("map"));
    }

    let settings_page = page_box();
    settings_page.append(&left_label(&tr("Settings"), Some("title-1")));
    // One tab for each kind of settings: what is set on the left, its
    // control on the right, and every list as wide as the widest, whatever
    // its tab.
    let tabs = gtk::Stack::new();
    let tab_bar = gtk::StackSwitcher::new();
    tab_bar.set_stack(Some(&tabs));
    tab_bar.set_halign(gtk::Align::Center);
    settings_page.append(&tab_bar);
    settings_page.append(&tabs);
    let tab = |name: &str, title: String| {
        let table = SettingRows::new();
        // A column in the middle, as wide as reads well.
        let middle = adw::Clamp::new();
        middle.set_maximum_size(820);
        middle.set_child(Some(&table.column));
        tabs.add_titled(&middle, Some(name), &title);
        table
    };
    let lists = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    let table = tab("general", tr("General"));

    table.heading(&tr("Appearance"));
    let theme_names = [tr("Automatic"), tr("Dark"), tr("Light")];
    let language_names = language_names();
    let face_names = [tr("Icons and text"), tr("Icons"), tr("Text")];
    let choices: [SettingChoice; 3] = [
        (
            tr("Theme"),
            tr("Light, dark, or as the system is"),
            &theme_names,
            &THEMES,
            settings.theme(),
            Message::ThemeChosen,
        ),
        (
            tr("Buttons"),
            tr(
                "What buttons show. Those of the top bar are always icons, those of the bottom bar always both",
            ),
            &face_names,
            &FACES,
            settings.button_face(),
            Message::ButtonFaceChosen,
        ),
        (
            tr("Language"),
            tr("The language rangée speaks, from its next start"),
            &language_names,
            &LANGUAGES,
            settings.language(),
            Message::LanguageChosen,
        ),
    ];
    for (title, tooltip, names, keys, current, chosen) in choices {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = setting_list(&lists, &names);
        list.set_tooltip_text(Some(&tooltip));
        let position = keys.iter().position(|key| *key == current).unwrap_or(0);
        list.set_selected(position as u32);
        let sender = sender.clone();
        list.connect_selected_notify(move |list| post(&sender, chosen(list.selected())));
        setting_line(&table, &left_label(&title, None), &list);
    }

    setting_span(
        &table,
        &setting_note(&tr("The language applies the next time rangée starts.")),
    );

    table.heading(&tr("Other software"));
    let rule_names = [
        tr("Fill what the photo does not have"),
        tr("The latest file wins"),
        tr("Show only, copy nothing"),
    ];
    let rule_names: Vec<&str> = rule_names.iter().map(String::as_str).collect();
    let rules = setting_list(&lists, &rule_names);
    rules.set_tooltip_text(Some(&tr(
        "What rangée does with what other software wrote about a photo",
    )));
    let current = settings.other_xmp();
    let position = crate::settings::OTHER_XMP_RULES
        .iter()
        .position(|rule| *rule == current)
        .unwrap_or(0);
    rules.set_selected(position as u32);
    let chosen_rule = sender.clone();
    rules.connect_selected_notify(move |list| {
        post(&chosen_rule, Message::OtherXmpChosen(list.selected()))
    });
    setting_line(
        &table,
        &left_label(
            &tr("Stars, labels, texts and keywords set in darktable or other software"),
            None,
        ),
        &rules,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "Applies each time a drive is opened, to the XMP files that are new or changed since.",
        )),
    );

    table.heading(&tr("Opening photos"));
    let action_names: Vec<String> = OpenWith::ALL.into_iter().map(action_name).collect();
    let action_names: Vec<&str> = action_names.iter().map(String::as_str).collect();
    let double_click = setting_list(&lists, &action_names);
    double_click.set_tooltip_text(Some(&tr("What a double click on a photo does")));
    let current = settings.default_action();
    double_click.set_selected(
        OpenWith::ALL
            .iter()
            .position(|action| *action == current)
            .unwrap_or(0) as u32,
    );
    let chosen = sender.clone();
    double_click.connect_selected_notify(move |list| {
        if let Some(action) = OpenWith::ALL.get(list.selected() as usize) {
            post(&chosen, Message::DefaultActionChosen(*action));
        }
    });
    setting_line(
        &table,
        &left_label(&tr("Double-clicking a photo"), None),
        &double_click,
    );
    for action in OpenWith::EXTERNAL {
        let programs = programs_for(action);
        let names: Vec<String> = programs.iter().map(|p| p.name().to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = setting_list(&lists, &names);
        // Nothing to choose from: no installed program reads such files.
        list.set_tooltip_text(Some(&tr("The installed program this is done with")));
        list.set_sensitive(!programs.is_empty());
        let current = chosen_program(&settings, action).and_then(|chosen| {
            programs
                .iter()
                .position(|program| program.id() == chosen.id())
        });
        list.set_selected(current.unwrap_or(0) as u32);
        let sender = sender.clone();
        list.connect_selected_notify(move |list| {
            if let Some(id) = programs
                .get(list.selected() as usize)
                .and_then(|program| program.id())
            {
                post(&sender, Message::ProgramChosen(action, id.to_string()));
            }
        });
        let name = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        name.append(&gtk::Image::from_icon_name(action_icon(action)));
        name.append(&left_label(&action_name(action), None));
        setting_line(&table, &name, &list);
    }

    table.heading(&tr("Copy image to clipboard"));
    let copy_as = settings.copy_as();
    let original = tr("Original size");
    let size_names: Vec<String> = COPY_SIZES.iter().map(|size| format!("{size} px")).collect();
    let mut size_names: Vec<&str> = size_names.iter().map(String::as_str).collect();
    size_names.push(&original);
    let copy_size = setting_list(&lists, &size_names);
    copy_size.set_tooltip_text(Some(&tr(
        "The longer side of the copied image; a smaller photo is not enlarged",
    )));
    copy_size.set_selected(
        copy_as
            .longest
            .and_then(|longest| COPY_SIZES.iter().position(|size| *size == longest))
            .unwrap_or(COPY_SIZES.len()) as u32,
    );
    let copy_quality = gtk::SpinButton::with_range(10.0, 100.0, 5.0);
    copy_quality.set_value(f64::from(copy_as.quality));
    copy_quality.set_halign(gtk::Align::Start);
    copy_quality.set_valign(gtk::Align::Center);
    copy_quality.set_tooltip_text(Some(&tr(
        "The quality of the JPEG, in percent: a lower one weighs less and shows more flaws",
    )));
    let metadata_names = [
        tr("Copy all metadata"),
        tr("Copy metadata without the location"),
        tr("Remove all metadata"),
    ];
    let metadata_names: Vec<&str> = metadata_names.iter().map(String::as_str).collect();
    let copy_metadata = setting_list(&lists, &metadata_names);
    copy_metadata.set_tooltip_text(Some(&tr(
        "Whether the copied image says when, with what and where it was taken",
    )));
    copy_metadata.set_selected(
        Metadata::ALL
            .iter()
            .position(|kept| *kept == copy_as.metadata)
            .unwrap_or(0) as u32,
    );
    let copy_chosen = {
        let (sender, size, quality, metadata) = (
            sender.clone(),
            copy_size.clone(),
            copy_quality.clone(),
            copy_metadata.clone(),
        );
        move || {
            let copy = CopyAs {
                longest: COPY_SIZES.get(size.selected() as usize).copied(),
                quality: quality.value() as u8,
                metadata: Metadata::ALL[metadata.selected() as usize],
            };
            post(&sender, Message::CopyAsChosen(copy));
        }
    };
    let chosen = copy_chosen.clone();
    copy_size.connect_selected_notify(move |_| chosen());
    let chosen = copy_chosen.clone();
    copy_quality.connect_value_changed(move |_| chosen());
    copy_metadata.connect_selected_notify(move |_| copy_chosen());
    setting_line(&table, &left_label(&tr("Longest side"), None), &copy_size);
    setting_line(
        &table,
        &left_label(&tr("JPEG quality (%)"), None),
        &copy_quality,
    );
    setting_line(&table, &left_label(&tr("Metadata"), None), &copy_metadata);
    let copy_weight = setting_note("");
    setting_span(&table, &copy_weight);
    setting_span(
        &table,
        &setting_note(&tr(
            "The image is copied as a JPEG, whatever the format of the photo, with the ratio of an anamorphic lens applied. “Copy files to clipboard” copies the original files instead.",
        )),
    );

    table.heading(&tr("Working drive"));
    let rebuild = text_button(&sender, tr("Rebuild"), || Message::RebuildMaster);
    rebuild.set_tooltip_text(Some(&tr(
        "Read every album of the working drive again and write its index anew",
    )));
    setting_line(
        &table,
        &left_label(&tr("Rebuild the master database"), None),
        &rebuild,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "The master database is an index of the albums, kept at the root of the drive. rangée keeps it in step by itself; rebuild it only if it seems wrong.",
        )),
    );

    table.heading(&tr("Messages"));
    for (kind, name, tooltip) in [
        (
            bell::Kind::Trouble,
            tr("Tell when something went wrong"),
            tr("A task failed, or a check found a damaged photo"),
        ),
        (
            bell::Kind::Late,
            tr("Remind of late copies and backups"),
            tr("Photos have been waiting for longer than the time chosen below"),
        ),
        (
            bell::Kind::Full,
            tr("Tell when a drive is nearly full"),
            tr("Less than 5 % of the working drive or of a copy is free"),
        ),
        (
            bell::Kind::Done,
            tr("Tell when a long task is done"),
            tr("A task that took more than one minute"),
        ),
    ] {
        let told = gtk::Switch::new();
        told.set_tooltip_text(Some(&tooltip));
        told.set_halign(gtk::Align::Start);
        told.set_valign(gtk::Align::Center);
        told.set_active(settings.tells(kind));
        let chosen = sender.clone();
        told.connect_active_notify(move |switch| {
            post(&chosen, Message::ToldChosen(kind, switch.is_active()));
        });
        setting_line(&table, &left_label(&name, None), &told);
    }
    let on_desktop = gtk::Switch::new();
    on_desktop.set_tooltip_text(Some(&tr(
        "As a notification of your desktop, only while you are not using the window of rangée",
    )));
    on_desktop.set_halign(gtk::Align::Start);
    on_desktop.set_valign(gtk::Align::Center);
    on_desktop.set_active(settings.on_desktop());
    let chosen = sender.clone();
    on_desktop.connect_active_notify(move |switch| {
        post(&chosen, Message::OnDesktopChosen(switch.is_active()));
    });
    let delay_names = DELAYS
        .map(|months| ngettext("{} month", "{} months", months).replace("{}", &months.to_string()));
    let late_after = setting_list(&lists, &delay_names.each_ref().map(String::as_str));
    late_after.set_tooltip_text(Some(&tr(
        "Counted from the last backup or sync, and only when photos are waiting",
    )));
    let chosen_delay = settings.late_after();
    late_after.set_selected(
        DELAYS
            .iter()
            .position(|months| *months == chosen_delay)
            .unwrap_or(0) as u32,
    );
    let chosen = sender.clone();
    late_after.connect_selected_notify(move |list| {
        if let Some(months) = DELAYS.get(list.selected() as usize) {
            post(&chosen, Message::LateAfterChosen(*months));
        }
    });
    setting_line(
        &table,
        &left_label(&tr("A copy or a backup is late after"), None),
        &late_after,
    );
    setting_line(
        &table,
        &left_label(&tr("Show problems and long tasks on the desktop too"), None),
        &on_desktop,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "Messages are in the bell at the top right of the window. A reminder goes by itself once the backup or the sync is done; removed before that, it comes back after the same time.",
        )),
    );

    table.heading(&tr("Reset"));
    let reset = text_button(&sender, tr("Reset rangée…"), || Message::AskReset);
    reset.add_css_class("destructive-action");
    reset.set_tooltip_text(Some(&tr(
        "Say what would be erased, and ask twice before erasing it",
    )));
    setting_line(
        &table,
        &left_label(&tr("Erase all that rangée keeps on this computer"), None),
        &reset,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "rangée closes, and opens again as on the first day. Your photos, your drives and your online backup are not touched.",
        )),
    );

    let table = tab("import", tr("Import"));
    table.heading(&tr("Import"));
    let keep = gtk::CheckButton::with_label(&tr("Keep the files on the source drive"));
    let delete = gtk::CheckButton::with_label(&tr(
        "Delete the files from the source drive, once each is copied and verified",
    ));
    keep.set_tooltip_text(Some(&tr(
        "An import leaves the card, phone or camera as it was",
    )));
    delete.set_tooltip_text(Some(&tr(
        "An import removes each file from the card, phone or camera once its copy is verified",
    )));
    // Two buttons in one group: exactly one of the two is always chosen.
    delete.set_group(Some(&keep));
    if settings.delete_from_card_default() {
        delete.set_active(true);
    } else {
        keep.set_active(true);
    }
    let changed = sender.clone();
    delete.connect_toggled(move |delete| {
        post(&changed, Message::DeleteDefaultChanged(delete.is_active()));
    });
    let after_import = gtk::Box::new(gtk::Orientation::Vertical, 4);
    after_import.append(&keep);
    after_import.append(&delete);
    let after_import_name = left_label(&tr("After an import from a source drive"), None);
    after_import_name.set_valign(gtk::Align::Start);
    setting_line(&table, &after_import_name, &after_import);
    setting_span(
        &table,
        &setting_note(&tr(
            "This is how each import starts: the choice can still be changed while the import runs. Imports from a folder always start by keeping the files.",
        )),
    );

    for (sound, name, tooltip) in [
        (
            Sound::ImportDone,
            tr("Play a sound when an import is done"),
            tr("A sound tells the card can be taken out"),
        ),
        (
            Sound::Error,
            tr("Play a sound when a task meets a problem"),
            tr("A sound tells a task needs to be looked at"),
        ),
    ] {
        let played = gtk::Switch::new();
        played.set_tooltip_text(Some(&tooltip));
        played.set_halign(gtk::Align::Start);
        played.set_valign(gtk::Align::Center);
        played.set_active(settings.sound(sound));
        let chosen = sender.clone();
        played.connect_active_notify(move |switch| {
            post(&chosen, Message::SoundChosen(sound, switch.is_active()));
        });
        setting_line(&table, &left_label(&name, None), &played);
    }

    let table = tab("places", tr("Places"));
    table.heading(&tr("Place names"));
    let place_service = gtk::Entry::new();
    place_service.set_text(&settings.place_service());
    place_service.set_tooltip_text(Some(&tr(
        "The address of the service that names places; empty to ask none",
    )));
    place_service.set_width_chars(44);
    let changed = sender.clone();
    place_service.connect_changed(move |entry| {
        post(
            &changed,
            Message::PlaceServiceChanged(entry.text().trim().to_string()),
        );
    });
    let usual_service = gtk::Button::from_icon_name("edit-undo-symbolic");
    usual_service.set_tooltip_text(Some(&tr(
        "Put back the address of the usual service, of OpenStreetMap",
    )));
    let field = place_service.clone();
    usual_service.connect_clicked(move |_| field.set_text(rangee_core::places::DEFAULT_SERVICE));
    let service_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    service_line.append(&place_service);
    service_line.append(&usual_service);
    setting_line(
        &table,
        &left_label(&tr("Service asked for place names"), None),
        &service_line,
    );
    setting_span(
        &table,
        &setting_note(&format!(
            "{} {ATTRIBUTION}.",
            tr(
                "rangée sends the positions of the photos of a source drive, and of those on the working drive, rounded to about a kilometre, to this service, which answers with the name of each place. Each place is asked once: the answer is kept on the working drive. Leave this empty to send nothing. Names from the default service are",
            ),
        )),
    );
    table.heading(&tr("Photos without a position"));
    let borrow = gtk::Switch::new();
    borrow.set_tooltip_text(Some(&tr(
        "A photo without a position takes that of the photo taken nearest in time",
    )));
    borrow.set_halign(gtk::Align::Start);
    borrow.set_valign(gtk::Align::Center);
    borrow.set_active(settings.borrow_positions());
    let chosen = sender.clone();
    borrow.connect_active_notify(move |switch| {
        post(&chosen, Message::BorrowPositionsChosen(switch.is_active()));
    });
    setting_line(
        &table,
        &left_label(
            &tr("When importing, give them the position of the photo nearest in time"),
            None,
        ),
        &borrow,
    );
    let borrow_minutes = gtk::SpinButton::with_range(1.0, MAX_BORROW_MINUTES.into(), 1.0);
    borrow_minutes.set_tooltip_text(Some(&tr(
        "Beyond this many minutes between two photos, no position is borrowed",
    )));
    borrow_minutes.set_halign(gtk::Align::Start);
    borrow_minutes.set_value(settings.borrow_minutes().into());
    borrow_minutes.set_sensitive(settings.borrow_positions());
    let chosen = sender.clone();
    borrow_minutes.connect_value_changed(move |spin| {
        post(
            &chosen,
            Message::BorrowMinutesChosen(spin.value_as_int().unsigned_abs()),
        );
    });
    setting_line(
        &table,
        &left_label(&tr("Longest time between the two photos, in minutes"), None),
        &borrow_minutes,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "It happens that a camera loses its position for a while. A photo that borrowed a position is listed at that place. Photos already on the working drive are not changed: those that could borrow a position are under “Can borrow” in the left panel.",
        )),
    );
    // What is grey while the AI it needs is turned off.
    let mut needs_ai: Vec<(Job, gtk::Widget)> = Vec::new();
    let table = tab("analysis", tr("Analysis"));
    table.heading(&tr("After an import"));
    for job in SHOWN_JOBS {
        let ticked = gtk::Switch::new();
        ticked.set_tooltip_text(Some(&tr(
            "Whether this box starts ticked on the Import page",
        )));
        ticked.set_halign(gtk::Align::Start);
        ticked.set_valign(gtk::Align::Center);
        ticked.set_active(settings.at_import(job));
        needs_ai.push((job, ticked.clone().upcast()));
        let chosen = sender.clone();
        ticked.connect_active_notify(move |switch| {
            post(&chosen, Message::AtImportChosen(job, switch.is_active()));
        });
        setting_line(&table, &left_label(&at_import_name(job), None), &ticked);
    }
    setting_span(
        &table,
        &setting_note(&tr(
            "These tick the boxes of the Import page, where each import can still choose. No photo is analysed unless asked: there, or by Analyse, above the photos and in the menu of an album.",
        )),
    );
    table.heading(&tr("Photos that look alike"));
    let alike_difference = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        0.0,
        f64::from(rangee_core::alike::LOOSEST_DIFFERENCE),
        1.0,
    );
    alike_difference.set_value(f64::from(settings.alike_difference()));
    alike_difference.set_tooltip_text(Some(&tr(
        "How much two photos may differ and still be taken as look-alikes",
    )));
    alike_difference.set_size_request(260, -1);
    alike_difference.set_halign(gtk::Align::Start);
    alike_difference.set_draw_value(true);
    alike_difference.add_mark(
        f64::from(rangee_core::alike::USUAL_DIFFERENCE),
        gtk::PositionType::Bottom,
        Some(&tr("usual")),
    );
    let chosen = sender.clone();
    alike_difference.connect_value_changed(move |scale| {
        post(
            &chosen,
            Message::AlikeDifferenceChosen(scale.value() as u32),
        );
    });
    setting_line(
        &table,
        &left_label(
            &tr(
                "How alike two photos must be to go together: to the left the same picture nearly, to the right the same scene loosely",
            ),
            None,
        ),
        &alike_difference,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "Photos are compared within their album. A photo of a group shows how many they are; the button above the photos shows only the best of each group, the one with the most stars, or failing that the sharpest.",
        )),
    );
    table.heading(&tr("Anamorphic lenses"));
    let lens_lines = gtk::Box::new(gtk::Orientation::Vertical, 8);
    setting_span(&table, &lens_lines);
    setting_span(
        &table,
        &setting_note(&tr(
            "An anamorphic lens squeezes the picture along its length. Add it here with its ratio and rangée shows its photos as they should be: with 1.6, 7728×5152 becomes 7728×3220. A lens whose name tells its ratio is added by itself. The files are never changed; Immich is sent a corrected copy. Other software still shows the picture as the camera wrote it.",
        )),
    );
    let table = tab(SHARING_TAB, tr("Sharing"));
    table.heading(&tr("Immich"));
    let immich_address = gtk::Entry::new();
    immich_address.set_text(&settings.immich_address());
    immich_address.set_tooltip_text(Some(&tr("The address of your Immich server")));
    immich_address.set_width_chars(44);
    immich_address.set_placeholder_text(Some("https://"));
    let changed = sender.clone();
    immich_address.connect_changed(move |entry| {
        post(
            &changed,
            Message::ImmichAddressChanged(entry.text().trim().to_string()),
        );
    });
    setting_line(
        &table,
        &left_label(&tr("Address of Immich"), None),
        &immich_address,
    );
    // Never filled with the key that is saved: it only takes a new one,
    // and shows dots when one is saved.
    let immich_key = gtk::PasswordEntry::new();
    immich_key.set_width_chars(30);
    immich_key.set_tooltip_text(Some(&tr(
        "An API key made in your Immich account; it is kept in the keyring of the system, not on the drive",
    )));
    let save_key = gtk::Button::with_label(&tr("Save"));
    save_key.set_sensitive(false);
    save_key.set_tooltip_text(Some(&tr("Keep the key typed in the keyring of the system")));
    let save = save_key.clone();
    immich_key.connect_changed(move |entry| save.set_sensitive(!entry.text().trim().is_empty()));
    let (typed, saved) = (immich_key.clone(), sender.clone());
    save_key.connect_clicked(move |_| {
        post(
            &saved,
            Message::ImmichKeyTyped(typed.text().trim().to_string()),
        );
        typed.set_text("");
    });
    let test_key = text_button(&sender, tr("Test"), || Message::TestImmich);
    test_key.set_tooltip_text(Some(&tr(
        "Ask the server whether the address and the key work",
    )));
    let forget_immich_key = text_button(&sender, tr("Forget"), || {
        Message::ImmichKeyTyped(String::new())
    });
    show_immich_key(&immich_key, &forget_immich_key, settings.immich_key_saved());
    forget_immich_key.set_tooltip_text(Some(&tr(
        "Remove the saved key from the keyring of the system",
    )));
    let key_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    key_line.append(&immich_key);
    key_line.append(&save_key);
    key_line.append(&test_key);
    key_line.append(&forget_immich_key);
    setting_line(&table, &left_label(&tr("Key of Immich"), None), &key_line);
    let raw_to_immich = gtk::Switch::new();
    raw_to_immich.set_tooltip_text(Some(&tr(
        "Whether this box starts ticked when you share on Immich",
    )));
    raw_to_immich.set_halign(gtk::Align::Start);
    raw_to_immich.set_valign(gtk::Align::Center);
    raw_to_immich.set_active(settings.publish_with_raw());
    let chosen = sender.clone();
    raw_to_immich.connect_active_notify(move |switch| {
        post(&chosen, Message::RawToImmichChosen(switch.is_active()));
    });
    setting_line(
        &table,
        &left_label(
            &tr("Send the raw files too, stacked under the picture"),
            None,
        ),
        &raw_to_immich,
    );
    let immich_note = setting_note("");
    immich_note.set_visible(false);
    setting_span(&table, &immich_note);
    setting_span(
        &table,
        &setting_note(&tr(
            "The Share button above the photos sends the selected photos to your Immich server, with their caption, stars, keywords and the names of the people on them; a photo the server holds already is not sent again. Make the key in Immich, in your account settings, with these permissions and no other: asset.upload, album.read, album.create, albumAsset.create, stack.create. Save puts the key in the keyring of this computer, never on the drive of the photos; the field then shows dots, and never the key. Test asks the server whether it takes the key that is saved. Forget takes it out of the keyring.",
        )),
    );
    table.heading(&tr("Pixelfed"));
    let pixelfed = pixelfed::Account::new(&sender);
    let (address, name) = settings.pixelfed_account();
    pixelfed.show(&address, &name);
    setting_line(
        &table,
        &left_label(&tr("Address of your Pixelfed server"), None),
        &pixelfed.root,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "Select a few photos, then Share, On Pixelfed: they go in one post, with a text. Connect opens your server in the browser: say yes there, and rangée is connected. rangée never sees your password. The key the server then gives is kept in the keyring of this computer, never on the drive of the photos.",
        )),
    );
    let languages = text_language_names();
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let post_language = gtk::DropDown::from_strings(&languages);
    post_language.set_tooltip_text(Some(&tr(
        "The language of the text, the descriptions and the hashtags of your posts",
    )));
    let chosen = settings.post_language();
    if let Some(at) = TEXT_LANGUAGES.iter().position(|known| *known == chosen) {
        post_language.set_selected(at as u32);
    }
    let changed = sender.clone();
    post_language.connect_selected_notify(move |list| {
        post(
            &changed,
            Message::PostLanguage(TEXT_LANGUAGES[list.selected() as usize]),
        );
    });
    setting_line(
        &table,
        &left_label(&tr("Language of your posts"), None),
        &post_language,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "When it is not the language of your captions, a model translates them for the post. It also writes the text of the post, from the captions and the name of the album. The model is chosen under AI. You read and correct the texts before they are sent. Your photos keep their captions.",
        )),
    );
    table.heading(&tr("Other places"));
    for (name, action) in [
        (tr("Wikimedia Commons"), tr("Connect")),
        (tr("An album behind a link"), tr("Set up")),
    ] {
        setting_line(&table, &left_label(&name, None), &later_button(&action));
    }
    // What is planned has its place already, for the whole to be seen.
    let table = tab(copies_setup::TAB, tr("Local copies"));
    let copies_setup = copies_setup::Setup::new(&sender, copies.clone());
    table.heading(&tr("Copies on your disks"));
    setting_span(
        &table,
        &setting_note(&tr(
            "A copy holds the photos of the active working drive, all of them or only the albums you choose, on another disk or a network folder. Its photos are ordinary files: any program opens them. Nothing is copied nor deleted until you press Sync.",
        )),
    );
    table.heading(&tr("Your copies"));
    setting_span(&table, &copies_setup.none);
    setting_span(&table, &copies_setup.list);
    setting_span(&table, &copies_setup.add);
    setting_line(
        &table,
        &left_label(
            &tr(
                "Sync every ticked copy that is connected, one after the other. You can stop it: the next one goes on from there",
            ),
            None,
        ),
        &copies_setup.sync,
    );
    // What is set for one copy.
    let details = SettingRows::new();
    details.heading(&tr("The copy"));
    setting_line(
        &details,
        &left_label(&tr("Its folder"), None),
        &copies_setup.folder,
    );
    setting_line(
        &details,
        &left_label(&tr("What the next sync does"), None),
        &copies_setup.room,
    );
    details.heading(&tr("What is copied"));
    setting_line(
        &details,
        &left_label(&tr("Copy all the albums by default"), None),
        &copies_setup.by_default,
    );
    setting_line(&details, &copies_setup.chosen, &copies_setup.choose);
    setting_span(
        &details,
        &setting_note(&tr(
            "An album is copied whole or not at all: never only some of its photos. By default is for the albums you say nothing of; what you say of an album comes first.",
        )),
    );
    setting_span(
        &details,
        &setting_note(&tr(
            "“Do not copy” deletes the album from this copy at the next sync, once each of its photos was found on the active working drive. The online backup is different: an album you no longer back up stays online.",
        )),
    );
    copies_setup.details.append(&details.column);
    setting_span(&table, &copies_setup.details);
    let table = tab(online_backup::TAB, tr("S3 Backup"));
    let backup = online_backup::Setup::new(&sender, &settings, underway.clone());
    table.heading(&tr("Encrypted backup online"));
    setting_span(
        &table,
        &setting_note(&tr(
            "rangée sends a copy of the albums you choose, and of what you say of your photos, to storage you rent. Everything is locked on this computer before it leaves: the company that keeps it sees neither your photos nor their names. The steps to follow at OVH are at the bottom of this page. Any other S3 storage works too.",
        )),
    );
    table.heading(&tr("Your storages"));
    setting_span(
        &table,
        &setting_note(&tr(
            "The backups go to every storage that is ticked. Each has its own keys, its own passphrase and its own albums.",
        )),
    );
    setting_span(&table, &backup.list);
    setting_span(&table, &backup.total);
    setting_span(&table, &backup.add);
    setting_line(
        &table,
        &left_label(
            &tr(
                "Send to every ticked storage what it does not hold yet. You can stop it: the next one goes on from there",
            ),
            None,
        ),
        &backup.back_up,
    );
    // The fields of one storage.
    let details = SettingRows::new();
    details.heading(&tr("The storage"));
    setting_line(
        &details,
        &left_label(&tr("Endpoint"), None),
        &backup.address,
    );
    setting_line(
        &details,
        &left_label(&tr("Name of the container"), None),
        &backup.bucket,
    );
    setting_line(
        &details,
        &left_label(
            &tr("The two keys. They are kept in the keyring of this computer, never on the drive"),
            None,
        ),
        &backup.keys,
    );
    setting_span(&details, &backup.said_of_keys);
    details.heading(&tr("The passphrase"));
    setting_line(
        &details,
        &left_label(
            &tr("You choose it and type it twice, or have it generated. It locks the backup"),
            None,
        ),
        &backup.passphrase,
    );
    setting_span(&details, &backup.said_of_passphrase);
    let warning = left_label(
        &tr(
            "Write it on paper and keep it away from this computer. Without it nobody can open the backup, not even you: nothing can replace it.",
        ),
        Some("warning"),
    );
    warning.set_max_width_chars(80);
    setting_span(&details, &warning);
    details.heading(&tr("What is sent"));
    setting_line(
        &details,
        &left_label(&tr("Back up all the albums by default"), None),
        &backup.by_default,
    );
    setting_line(&details, &backup.chosen, &backup.choose);
    setting_span(
        &details,
        &setting_note(&tr(
            "An album is backed up whole or not at all: never only some of its photos. By default is for the albums you say nothing of; what you say of an album comes first.",
        )),
    );
    setting_line(
        &details,
        &left_label(
            &tr("The kind of storage, for the photos sent from now on"),
            None,
        ),
        &backup.class,
    );
    setting_span(
        &details,
        &setting_note(&tr(
            "Infrequent Access and Active Archive are meant for what is seldom read. OVH then charges for getting photos back, and for at least 30 or 90 days. Not every region offers them: Active Archive is only in Paris and Milan. Compare the prices at OVH first.",
        )),
    );
    setting_line(
        &details,
        &left_label(&tr("Price of 1 GiB for a month, in euros"), None),
        &backup.price,
    );
    setting_span(
        &details,
        &setting_note(&tr(
            "For OVH, rangée uses its public prices of December 2026, without tax. For another company, type its price. The costs shown are estimates: getting photos back and the older versions a container keeps are not counted.",
        )),
    );
    setting_line(
        &details,
        &left_label(&tr("See which photos are in this container"), None),
        &backup.check,
    );
    setting_span(&details, &backup.said_of_check);
    setting_line(&details, &backup.about_forget, &backup.forget);
    backup.details.append(&details.column);
    setting_span(&table, &backup.details);
    table.heading(&tr("At OVH"));
    for step in online_backup::steps() {
        let step = left_label(&step, None);
        step.set_max_width_chars(80);
        setting_span(&table, &step);
    }
    let guide = text_button(&sender, tr("Open the guide of OVH"), || {
        Message::OpenLink(online_backup::GUIDE.to_string())
    });
    guide.set_tooltip_text(Some(&tr(
        "Read these steps in the documentation of OVH, in your browser",
    )));
    guide.set_halign(gtk::Align::Start);
    setting_span(&table, &guide);
    let table = tab("scripts", tr("Scripts"));
    table.heading(&tr("Automation"));
    setting_line(
        &table,
        &left_label(&tr("Scripts in Lua"), None),
        &later_button(&tr("Add")),
    );
    let table = tab("ai", tr("AI"));
    table.heading(&tr("What AI may do"));
    for explained in [
        tr("AI does two things in rangée. You choose which ones it may do."),
        tr(
            "Recognising faces: it finds the faces in your photos, groups the photos of the same person, and sees smiles and open eyes. This is part of rangée: there is nothing to install.",
        ),
        tr(
            "Writing texts: it looks at a photo and writes its caption and keywords. It also writes and translates the text of your posts, and sorts the keywords you typed. An AI that writes is called an LLM. It runs in Ollama, a separate program that you install.",
        ),
    ] {
        setting_span(&table, &setting_note(&explained));
    }
    let mut first: Option<gtk::CheckButton> = None;
    for (ai, name, about) in [
        (
            Ai::Off,
            tr("Disable all AI"),
            tr(
                "AI recognises no faces and writes nothing. You write captions, keywords and posts yourself.",
            ),
        ),
        (
            Ai::BuiltIn,
            tr("Disable LLM"),
            tr(
                "AI recognises faces, but writes nothing. You write captions, keywords and posts yourself. Ollama is not used.",
            ),
        ),
        (
            Ai::All,
            tr("Enable AI and LLM"),
            tr("AI recognises faces and writes texts. Ollama must be installed."),
        ),
    ] {
        let choice = gtk::CheckButton::new();
        choice.set_group(first.as_ref());
        choice.set_active(settings.ai() == ai);
        choice.set_tooltip_text(Some(&about));
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.append(&left_label(&name, None));
        words.append(&setting_note(&about));
        choice.set_child(Some(&words));
        let chosen = sender.clone();
        choice.connect_toggled(move |choice| {
            if choice.is_active() {
                post(&chosen, Message::AiChosen(ai));
            }
        });
        let nothing = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        setting_line(&table, &choice, &nothing);
        first.get_or_insert(choice);
    }
    for note in [
        tr(
            "Sharpness, light, the automatic rating and look-alikes work in all three cases: they are calculated, without AI. Turning AI off erases nothing: names, captions and keywords stay.",
        ),
        tr(
            "Everything runs on this computer, and no photo leaves it, unless you type the address of another computer under Ollama.",
        ),
    ] {
        setting_span(&table, &setting_note(&note));
    }
    table.heading(&tr("Ollama"));
    let describe_address = gtk::Entry::new();
    describe_address.set_text(&settings.describe_address());
    describe_address.set_tooltip_text(Some(&tr(
        "The address of the service on this computer that writes descriptions",
    )));
    describe_address.set_width_chars(44);
    let changed = sender.clone();
    describe_address.connect_changed(move |entry| {
        post(
            &changed,
            Message::DescribeAddressChanged(entry.text().trim().to_string()),
        );
    });
    // Enter asks at the address just typed.
    let typed = sender.clone();
    describe_address.connect_activate(move |_| post(&typed, Message::ListDescribeModels));
    setting_line(
        &table,
        &left_label(&tr("Address of Ollama"), None),
        &describe_address,
    );
    let filling_models = Rc::new(Cell::new(false));
    let (describe_models, describe_model_names) = model_list(
        &sender,
        &filling_models,
        &tr(
            "The model that looks at your photos and describes them, among those installed that can see",
        ),
        Message::DescribeModelChosen,
    );
    let list_models = gtk::Button::from_icon_name("view-refresh-symbolic");
    list_models.add_css_class("flat");
    list_models.set_tooltip_text(Some(&tr("Ask Ollama again which models it holds")));
    let asked = sender.clone();
    list_models.connect_clicked(move |_| post(&asked, Message::ListDescribeModels));
    let model_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    model_line.set_halign(gtk::Align::Start);
    model_line.append(&describe_models);
    model_line.append(&list_models);
    setting_line(
        &table,
        &left_label(&tr("Model for captions and keywords"), None),
        &model_line,
    );
    let (post_models, post_model_names) = model_list(
        &sender,
        &filling_models,
        &tr(
            "The model that writes and translates your posts, and sorts keywords, among those installed",
        ),
        Message::PostModelChosen,
    );
    setting_line(
        &table,
        &left_label(&tr("Model for posts and translations"), None),
        &post_models,
    );
    let models_note = setting_note("");
    // The command it tells is to be copied.
    models_note.set_selectable(true);
    models_note.set_visible(false);
    setting_span(&table, &models_note);
    table.heading(&tr("Texts"));
    // The first of the list is none.
    let describe_language = gtk::DropDown::from_strings(&languages[1..]);
    describe_language.set_tooltip_text(Some(&tr(
        "The language captions are written in, among those the usual models know well",
    )));
    let chosen = settings.describe_language();
    if let Some(at) = IN_ENGLISH[1..].iter().position(|known| *known == chosen) {
        describe_language.set_selected(at as u32);
    }
    let changed = sender.clone();
    describe_language.connect_selected_notify(move |list| {
        post(
            &changed,
            Message::DescribeLanguageChosen(IN_ENGLISH[1 + list.selected() as usize]),
        );
    });
    setting_line(
        &table,
        &left_label(&tr("Language of the captions"), None),
        &describe_language,
    );
    let temperature = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        0.0,
        crate::settings::HIGHEST_TEMPERATURE,
        0.1,
    );
    temperature.set_value(settings.rewrite_temperature());
    temperature.set_tooltip_text(Some(&tr(
        "How different the text is each time you have a post written again",
    )));
    temperature.set_size_request(260, -1);
    // The words of its two ends are wider than the ends themselves.
    temperature.set_margin_start(40);
    temperature.set_margin_end(40);
    temperature.set_halign(gtk::Align::Start);
    temperature.set_draw_value(true);
    temperature.set_digits(1);
    for (value, word) in [
        (0.0, tr("plain")),
        (crate::settings::USUAL_REWRITE_TEMPERATURE, tr("usual")),
        (crate::settings::HIGHEST_TEMPERATURE, tr("surprising")),
    ] {
        temperature.add_mark(value, gtk::PositionType::Bottom, Some(&word));
    }
    let chosen = sender.clone();
    temperature.connect_value_changed(move |scale| {
        post(&chosen, Message::RewriteTemperature(scale.value()));
    });
    setting_line(
        &table,
        &left_label(&tr("Temperature when a post is written again"), None),
        &temperature,
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "The temperature is how freely the model picks its words. Lower: safe and plain texts, that look alike each time; at 0, always the same one. Higher: more varied and surprising texts, but with more mistakes and more things that are not true. 1 is a good start; well above, read the texts twice.",
        )),
    );
    setting_span(
        &table,
        &setting_note(&tr(
            "Captions and keywords are written when you press Analyse, above the photos (key A), and only where they are empty. What you typed is never replaced. If you ask for them again, only what AI wrote is replaced. One photo takes from a few seconds to tens of seconds.",
        )),
    );
    setting_line(
        &table,
        &left_label(&tr("Install Ollama and a model that sees pictures"), None),
        &later_button(&tr("Install")),
    );
    table.heading(&tr("Automation"));
    setting_line(
        &table,
        &left_label(&tr("Let an AI assistant drive rangée (MCP)"), None),
        &later_button(&tr("Allow")),
    );
    for asks in [
        describe_address.upcast_ref::<gtk::Widget>(),
        model_line.upcast_ref(),
        post_models.upcast_ref(),
        describe_language.upcast_ref(),
        temperature.upcast_ref(),
    ] {
        needs_ai.push((Job::Describe, asks.clone()));
    }
    post(&sender, Message::ListDescribeModels);
    stack.add_named(&scrolled(&settings_page), Some("settings"));

    // The line between the panel and the page can be dragged.
    let body = gtk::Paned::new(gtk::Orientation::Horizontal);
    body.set_start_child(Some(&sidebar_scroller));
    body.set_end_child(Some(&stack));
    body.set_shrink_start_child(false);
    body.set_shrink_end_child(false);
    // A wider window gives its room to the page, not to the panel.
    body.set_resize_start_child(false);
    body.set_position(settings.sidebar_width());
    let dragged = sender.clone();
    body.connect_position_notify(move |body| {
        post(&dragged, Message::SidebarWidthChosen(body.position()));
    });
    body.set_vexpand(true);

    // Drawer: tasks and log, reachable whatever page is shown.
    let tasks_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    tasks_box.set_margin_top(8);
    tasks_box.set_margin_bottom(8);
    tasks_box.set_margin_start(12);
    tasks_box.set_margin_end(12);
    let queue_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let tasks_pane = gtk::Box::new(gtk::Orientation::Vertical, 0);
    tasks_pane.append(&queue_box);
    tasks_pane.append(&tasks_box);
    queue_box.set_margin_top(8);
    queue_box.set_margin_start(12);
    queue_box.set_margin_end(12);
    let log = gtk::TextBuffer::new(None);
    let log_view = gtk::TextView::with_buffer(&log);
    log_view.set_editable(false);
    log_view.set_monospace(true);
    log_view.set_left_margin(12);
    let drawer_stack = gtk::Stack::new();
    drawer_stack.set_height_request(240);
    let panes: [(&gtk::Widget, &str, String, MessageMaker); 2] = [
        (
            tasks_pane.upcast_ref(),
            "tasks",
            tr("Remove the finished tasks from this list"),
            || Message::ClearTasks,
        ),
        (log_view.upcast_ref(), "log", tr("Empty the log"), || {
            Message::ClearLog
        }),
    ];
    for (child, name, tooltip, cleared) in panes {
        let scroller = scrolled(child);
        // The page above keeps the room; the drawer has a fixed height.
        scroller.set_vexpand(false);
        let clear = text_button(&sender, tr("Clear"), cleared);
        clear.set_tooltip_text(Some(&tooltip));
        clear.set_valign(gtk::Align::Start);
        clear.set_margin_top(8);
        clear.set_margin_end(12);
        let pane = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        pane.append(&scroller);
        pane.append(&clear);
        drawer_stack.add_named(&pane, Some(name));
    }
    let drawer = gtk::Revealer::new();
    drawer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
    drawer.set_child(Some(&drawer_stack));

    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    strip.add_css_class("toolbar");
    strip.add_css_class("bottom-bar");
    let (tasks_button, tasks_icon) = strip_button(
        &sender,
        "rangee-tasks-symbolic",
        &tr("Tasks"),
        &tr("Show or hide what rangée is doing, did, and has waiting"),
        || Message::Drawer("tasks"),
    );
    tasks_button.add_css_class("flat");
    // Room for the circle between the icon and the word.
    tasks_icon.set_margin_end(4);
    let tasks_done = Rc::new(Cell::new(None));
    let tasks_ring = progress_ring(&tasks_done, &tasks_icon);
    let ringed = gtk::Overlay::new();
    ringed.set_child(Some(&tasks_button));
    ringed.add_overlay(&tasks_ring);
    strip.append(&ringed);
    let (log_button, _) = strip_button(
        &sender,
        "text-x-generic-symbolic",
        &tr("Log"),
        &tr("Show or hide what rangée wrote down as it worked"),
        || Message::Drawer("log"),
    );
    log_button.add_css_class("flat");
    strip.append(&log_button);
    let status = left_label("", Some("dim-label"));
    status.set_wrap(false);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    strip.append(&status);
    let (undo_button, _) = strip_button(
        &sender,
        "edit-undo-symbolic",
        &tr("Undo"),
        &tr("Put the photos back where they were"),
        || Message::UndoMove,
    );
    undo_button.set_visible(false);
    strip.append(&undo_button);
    // What can be undone is what the words beside the button tell.
    let undo = undo_button.clone();
    status.connect_label_notify(move |_| undo.set_visible(false));
    let between = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    between.set_hexpand(true);
    strip.append(&between);
    strip.append(&sizing);
    // Only where it changes something: on the pictures of the list.
    let shown_with = {
        let (sizing, pages, photos) = (sizing, stack.clone(), photo_stack.clone());
        move || {
            sizing.set_visible(
                pages.visible_child_name().as_deref() == Some("photos")
                    && photos.visible_child_name().as_deref() == Some("list"),
            );
        }
    };
    shown_with();
    let changed = shown_with.clone();
    stack.connect_visible_child_name_notify(move |_| changed());
    photo_stack.connect_visible_child_name_notify(move |_| shown_with());
    strip.append(&resize_grip(&window));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let (above, under) = (
        gtk::Separator::new(gtk::Orientation::Horizontal),
        gtk::Separator::new(gtk::Orientation::Horizontal),
    );
    let around: [&gtk::Widget; 7] = [
        handle.upcast_ref(),
        above.upcast_ref(),
        sidebar_scroller.upcast_ref(),
        info_panel.upcast_ref(),
        under.upcast_ref(),
        drawer.upcast_ref(),
        strip.upcast_ref(),
    ];
    around_photo.extend(around.into_iter().cloned());
    let changed = sender.clone();
    window.connect_fullscreened_notify(move |_| post(&changed, Message::FullScreenChanged));
    content.append(&handle);
    content.append(&above);
    content.append(&body);
    content.append(&under);
    content.append(&drawer);
    content.append(&strip);
    window.set_content(Some(&content));

    // The location field: typing searches, Return goes to the suggestion.
    let typed = sender.clone();
    prompt.connect_changed(move |_| post(&typed, Message::PromptChanged));
    let entered = sender.clone();
    prompt.connect_activate(move |_| post(&entered, Message::PromptActivated));
    let keys = gtk::EventControllerKey::new();
    let pressed = sender.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let message = match key {
            gtk::gdk::Key::Down => Message::PromptMove(1),
            gtk::gdk::Key::Up => Message::PromptMove(-1),
            gtk::gdk::Key::Escape => Message::PromptClosed,
            _ => return glib::Propagation::Proceed,
        };
        post(&pressed, message);
        glib::Propagation::Stop
    });
    prompt.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let left = sender.clone();
    focus.connect_leave(move |_| post(&left, Message::PromptClosed));
    let entered = sender.clone();
    focus.connect_enter(move |_| post(&entered, Message::PromptEntered));
    prompt.add_controller(focus);

    // A dialog only hears Escape while something in it has the focus: that is
    // lost when the button or the field that had it goes grey.
    let escape = gtk::EventControllerKey::new();
    escape.set_propagation_phase(gtk::PropagationPhase::Capture);
    escape.connect_key_pressed(|keys, key, _, _| {
        let window = keys.widget().and_downcast::<adw::ApplicationWindow>();
        let lost = window
            .filter(|_| key == gdk::Key::Escape)
            .and_then(|window| {
                let dialog = window.visible_dialog()?;
                let focused = gtk::prelude::GtkWindowExt::focus(&window);
                let hears = focused.is_some_and(|focused| focused.is_ancestor(&dialog));
                (!hears).then_some(dialog)
            });
        match lost {
            Some(dialog) => {
                dialog.close();
                glib::Propagation::Stop
            }
            None => glib::Propagation::Proceed,
        }
    });
    window.add_controller(escape);

    // On the whole screen, the arrows go from photo to photo whatever has
    // the focus: the time bar of a video would keep them for itself.
    let arrows = gtk::EventControllerKey::new();
    arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
    let pressed = sender.clone();
    arrows.connect_key_pressed(move |keys, key, _, held| {
        let alone = keys
            .widget()
            .and_downcast::<adw::ApplicationWindow>()
            .is_some_and(|window| window.is_fullscreen() && window.visible_dialog().is_none());
        let with_a_key = held.intersects(
            gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SHIFT_MASK,
        );
        let step = match key {
            gdk::Key::Left | gdk::Key::KP_Left => -1,
            gdk::Key::Right | gdk::Key::KP_Right => 1,
            _ => return glib::Propagation::Proceed,
        };
        if !alone || with_a_key {
            return glib::Propagation::Proceed;
        }
        post(&pressed, Message::ViewerMove(step));
        glib::Propagation::Stop
    });
    window.add_controller(arrows);

    let shortcuts = gtk::ShortcutController::new();
    shortcuts.set_scope(gtk::ShortcutScope::Global);
    let bindings: [(&str, MessageMaker); 7] = [
        ("F11", || Message::ToggleFullScreen),
        ("<Control>l", || Message::FocusPrompt),
        ("<Control>i", || Message::ToggleInfo),
        (bell::KEY, || Message::ToggleBell),
        ("<Control>d", || Message::OpenPhoto(OpenWith::Raw)),
        ("<Alt>Left", || Message::Back),
        ("<Alt>Right", || Message::Forward),
    ];
    for (keys, message) in bindings {
        let sender = sender.clone();
        let action = gtk::CallbackAction::new(move |_, _| {
            post(&sender, message());
            glib::Propagation::Stop
        });
        shortcuts.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string(keys),
            Some(action),
        ));
    }
    window.add_controller(shortcuts);

    let volumes = gio::VolumeMonitor::get();
    let added = sender.clone();
    volumes.connect_mount_added(move |_, _| post(&added, Message::MountsChanged));
    let removed = sender.clone();
    volumes.connect_mount_removed(move |_, _| post(&removed, Message::MountsChanged));
    // A phone or a camera is plugged without being mounted.
    let plugged = sender.clone();
    volumes.connect_volume_added(move |_, _| post(&plugged, Message::MountsChanged));
    let unplugged = sender.clone();
    volumes.connect_volume_removed(move |_, _| post(&unplugged, Message::MountsChanged));

    let style = gtk::CssProvider::new();
    style.load_from_string(&format!(
        "{STYLE}{}{}{}{}{}",
        bell::STYLE,
        dashboard::STYLE,
        memories::STYLE,
        keyword_cloud::STYLE,
        backup_status::STYLE
    ));
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(&window),
        &style,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    // The rules that make home page items slide are written as items move.
    let dashboard = Dashboard::new(&sender);
    let home_shown_at = Rc::new(Cell::new(None));
    let shown_at = home_shown_at.clone();
    home.connect_map(move |_| {
        if shown_at.get().is_none() {
            shown_at.set(Some(Instant::now()));
        }
    });
    let slide_style = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(&window),
        &slide_style,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    apply_theme(settings.theme());
    // The logo is drawn in the theme's main colour: it is drawn again when
    // that colour changes.
    let manager = adw::StyleManager::default();
    let recoloured = sender.clone();
    manager.connect_accent_color_notify(move |_| post(&recoloured, Message::ColoursChanged));
    let switched = sender.clone();
    manager.connect_dark_notify(move |_| post(&switched, Message::ColoursChanged));

    // Closing the window is asking to quit, however it is closed: with a
    // task still running, the user is asked first.
    let quitting = Rc::new(Cell::new(false));
    let used = Rc::new(Cell::new(false));
    let once = used.clone();
    window.connect_is_active_notify(move |window| {
        if window.is_active() {
            once.set(true);
        }
    });
    let (decided, asked) = (quitting.clone(), sender.clone());
    window.connect_close_request(move |_| {
        if decided.get() {
            glib::Propagation::Proceed
        } else {
            post(&asked, Message::Quit);
            glib::Propagation::Stop
        }
    });
    let trash_jobs = tasks::spawn_trash_worker(sender.clone());
    let film_frames = crate::film_frames::FilmFrames::new(sender.clone());
    let photo_round: Arc<AtomicU64> = Arc::default();
    let read_ahead = ReadAhead::start(sender.clone());
    let picture_wishes = tasks::spawn_small_pictures_worker(sender.clone(), photo_round.clone());
    let ui = Rc::new(Ui {
        quitting,
        used,
        resetting: Cell::default(),
        borrow_minutes,
        window: window.clone(),
        sender,
        settings,
        extra,
        tip: {
            let tips = tips();
            let chosen = glib::random_int_range(0, tips.len() as i32);
            tips[chosen as usize].clone()
        },
        volumes,
        device_round: Arc::default(),
        device_previews: Arc::default(),
        back,
        forward,
        prompt,
        suggestions,
        suggestions_popover: suggestions_popover.clone(),
        history,
        bookmark,
        bookmarks,
        bell,
        sidebar_scroller,
        import_button,
        import_ring,
        import_done,
        tasks_button,
        tasks_ring,
        tasks_done,
        sidebar,
        stack,
        home,
        home_cards: RefCell::default(),
        not_compared: RefCell::default(),
        home_places: RefCell::default(),
        immich_held: RefCell::default(),
        immich_asked: Cell::new(false),
        kept_covers: RefCell::default(),
        dashboard,
        tally: RefCell::default(),
        tally_question: Cell::new(0),
        tally_asked_of: RefCell::default(),
        memories: RefCell::default(),
        memories_asked: RefCell::default(),
        recalled: RefCell::default(),
        tallied: RefCell::default(),
        summed: RefCell::default(),
        tally_wanted: Cell::new(true),
        copies,
        copies_setup,
        copies_to_sync: RefCell::default(),
        copies_wanted: Cell::new(true),
        waiting: RefCell::default(),
        slide_style,
        opening: RefCell::default(),
        home_shown_at,
        sound: RefCell::new(None),
        manual: OnceCell::new(),
        health_window: RefCell::default(),
        trash_window: RefCell::default(),
        trash_jobs,
        picture_wishes,
        read_ahead,
        film_frames,
        trash_marked_button,
        unmark_button,
        trash_button,
        viewer_mark,
        viewer_quality,
        viewer_stars,
        said,
        own_stars,
        grid_quality,
        with_face: WithFace::default(),
        lens_check,
        described_by: RefCell::default(),
        published: RefCell::default(),
        pixelfed,
        connecting: RefCell::default(),
        writing: RefCell::default(),
        settings_tabs: tabs,
        immich_window: RefCell::default(),
        post_window: RefCell::default(),
        to_post: RefCell::default(),
        immich_note,
        immich_key,
        backup,
        backups_to_do: RefCell::default(),
        restore_window: RefCell::default(),
        restoring: Cell::new(false),
        storages,
        albums_page,
        memories_page,
        keyword_cloud,
        underway,
        forget_immich_key,
        faces_page,
        people_page,
        faces_round: Cell::new(0),
        describe_models,
        describe_model_names,
        post_models,
        post_model_names,
        models_note,
        filling_models,
        needs_ai,
        actions_need_ai,
        other_sidecars: RefCell::default(),
        exports: RefCell::default(),
        viewer_version,
        viewer_reading,
        render_button,
        darktable: std::cell::OnceCell::new(),
        thumb_style,
        photos,
        pictures,
        photo_round,
        info_round: Arc::default(),
        photo_selection,
        photos_title,
        filter_panel,
        page: RefCell::default(),
        undo_button,
        selected_count,
        on_selection,
        compare_button,
        post_action,
        mark_button,
        ratings: [bar_rating, menu_rating],
        labels: [bar_labels, menu_labels],
        unselect_button,
        day_shown,
        grid_scroller,
        photo_grid: photo_view,
        position_bar,
        borrow_buttons,
        photo_stack,
        info_button,
        info_panel,
        around_photo,
        hidden_around: RefCell::default(),
        from_comparison: Cell::default(),
        lens_lines,
        copy_weight,
        weighing: Arc::default(),
        info_lines,
        info_backups: gtk::Box::new(gtk::Orientation::Vertical, 6),
        info_map,
        info_sections: RefCell::new(HashMap::new()),
        face_fields: RefCell::default(),
        viewer,
        zoom,
        compare,
        compare_round: Cell::new(0),
        picture,
        viewer_stack,
        film,
        import,
        verify,
        map,
        drawer,
        drawer_stack,
        tasks: tasks_box,
        queue: queue_box,
        log,
        status,
        state: RefCell::new(State {
            history: History::new(Place::Home),
            viewing: None,
            version: 0,
            logo_played: false,
            logo_playing: Rc::default(),
            library: None,
            cards: Vec::new(),
            libraries: Vec::new(),
            other_drives: Vec::new(),
            health: None,
            phones: Vec::new(),
            opening: Vec::new(),
            reading: ReadingBar::new("").1,
            folder_view: FolderView::default(),
            folder_summary: {
                let summary = left_label("", Some("dim-label"));
                summary.set_wrap(false);
                summary.set_ellipsize(gtk::pango::EllipsizeMode::End);
                summary
            },
            import_folders: Vec::new(),
            sources: Vec::new(),
            scanned: None,
            import_lines: Vec::new(),
            import_table: gtk::Grid::new(),
            stroke_ticks: None,
            naming_places: false,
            thumbnails_checked: None,
            job: None,
            processing: false,
            sorting_keywords: false,
            sorting_gave_up: false,
            to_process: Vec::new(),
            publishing: false,
            filter: Filter::default(),
            moved: None,
            filtered: None,
            let_through: HashSet::new(),
            naming_gave_up: false,
            preview_room: 0,
            grid_room: 0,
            scan_round: 0,
            verify_albums: Vec::new(),
            tasks: HashMap::new(),
            next_task: 0,
            stopping: false,
            analysed: Default::default(),
            stopping_said: gio::Cancellable::new(),
            glances: HashMap::new(),
            glancing: HashSet::new(),
            glance_round: 0,
            differences: HashMap::new(),
            comparing: HashSet::new(),
            to_bring: HashMap::new(),
            alike_ranks: None,
        }),
    });

    // A popover given a parent by hand must be detached by hand.
    let album_popover = ui.import.album_popover.clone();
    window.connect_destroy(move |_| {
        suggestions_popover.unparent();
        album_popover.unparent();
    });

    ui.volumes_changed();
    match start {
        Some(Place::Help) => post(&ui.sender, Message::Go(Place::Help)),
        Some(place) => ui.state.borrow_mut().history.visit(place),
        None => {}
    }
    ui.arrange_ai();
    ui.bell_kept(ui.bell.load());
    ui.show_current();
    let handler = ui.clone();
    let clock = ui.sender.clone();
    glib::timeout_add_seconds_local(1, move || {
        post(&clock, Message::TaskClock);
        glib::ControlFlow::Continue
    });
    let hourly = ui.sender.clone();
    glib::timeout_add_seconds_local(HEALTH_CHECK_EVERY, move || {
        post(&hourly, Message::CheckHealth);
        glib::ControlFlow::Continue
    });
    glib::spawn_future_local(async move {
        while let Ok(message) = receiver.recv().await {
            // The window answers nothing while a message is handled: one
            // that takes long is told on the terminal, by its rank among
            // the messages, to find what froze the window.
            let kind = std::mem::discriminant(&message);
            let begun = Instant::now();
            handler.handle(message);
            handler.show_importing();
            handler.show_working();
            let held = begun.elapsed();
            if held >= HELD_TOO_LONG {
                eprintln!(
                    "rangee: the window was held {:.1} s by {kind:?}",
                    held.as_secs_f64()
                );
            }
        }
    });
    window.present();
    Ok(())
}

fn build_import_page(sender: &Sender<Message>, by_place: bool, ticked: [bool; 3]) -> ImportPage {
    let page = page_box();
    // What stays in sight above the lines. It asks for no height of its
    // own: in a window too low for it, it scrolls rather than hold the
    // window open.
    let above = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let above_scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&above)
        .build();
    page.append(&above_scroller);
    // The button stays in sight, top right, however long the list below.
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title = left_label(&tr("Import"), Some("title-1"));
    title.set_hexpand(true);
    top.append(&title);
    // What is worked out of the photos once imported: ticked or unticked
    // until the import ends.
    let after = Job::ALL.map(|job| gtk::CheckButton::with_label(&at_import_name(job)));
    for (box_of, ticked) in after.iter().zip(ticked) {
        box_of.set_active(ticked);
    }
    // Describing beside what it needs, people last.
    for job in SHOWN_JOBS {
        top.append(&after[Job::ALL.iter().position(|other| *other == job).unwrap_or(0)]);
    }
    after[0].set_tooltip_text(Some(&tr(
        "Once imported, photos get stars by sharpness and exposure, and look-alikes go together. “Describe photos” needs this box: it stays ticked while that one is ticked.",
    )));
    after[1].set_tooltip_text(Some(&tr(
        "Once imported, the faces of the photos are looked for, to name the people",
    )));
    after[2].set_tooltip_text(Some(&tr(
        "Once imported, a model writes a caption and keywords for photos that have none; nearly identical photos get the same. It needs “Quality and look-alikes”, so it ticks that box and keeps it ticked.",
    )));
    // Describing leans on which photos look alike.
    let measure = after[0].clone();
    let needs_measure = move |describe: &gtk::CheckButton| {
        if describe.is_active() {
            measure.set_active(true);
        }
        measure.set_sensitive(!describe.is_active());
    };
    needs_measure(&after[2]);
    after[2].connect_toggled(needs_measure);
    let start = gtk::Button::with_label(&tr("Import"));
    start.add_css_class("suggested-action");
    start.set_valign(gtk::Align::Center);
    start.set_tooltip_text(Some(&tr(
        "Copy the chosen photos to the working drive and verify each copy",
    )));
    let clicked = sender.clone();
    start.connect_clicked(move |_| post(&clicked, Message::StartImport));
    top.append(&start);
    above.append(&top);
    // How much goes where, under the button it is about.
    let destination = left_label("", Some("dim-label"));
    destination.set_xalign(1.0);
    destination.set_justify(gtk::Justification::Right);
    above.append(&destination);
    let room = left_label("", Some("dim-label"));
    room.set_xalign(1.0);
    room.set_justify(gtk::Justification::Right);
    above.append(&room);

    // Three lines, their names in one column and their fields in the next,
    // all as wide as the widest.
    let choices = gtk::Grid::new();
    choices.set_row_spacing(8);
    choices.set_column_spacing(12);
    let name = |text: String, line: i32| {
        let name = left_label(&text, Some("heading"));
        name.set_wrap(false);
        choices.attach(&name, 0, line, 1, 1);
    };
    name(tr("From"), 0);
    let sources = gtk::DropDown::from_strings(&[]);
    sources.set_tooltip_text(Some(&tr(
        "The card, phone, camera or folder to import from",
    )));
    let selected = sender.clone();
    sources.connect_selected_notify(move |_| post(&selected, Message::SourceSelected));
    choices.attach(&sources, 1, 0, 1, 1);
    let choose = text_button(sender, tr("Choose a folder…"), || Message::ChooseSource);
    let take_in = later_button(&tr("Take in a drive that already holds photos"));
    choose.set_tooltip_text(Some(&tr(
        "Import from a folder of this computer or of another drive",
    )));
    choose.set_halign(gtk::Align::Start);
    choices.attach(&choose, 2, 0, 1, 1);
    choices.attach(&take_in, 3, 0, 1, 1);

    name(tr("What to import"), 1);
    let order =
        gtk::DropDown::from_strings(&[&tr("By date, then place"), &tr("By place, then date")]);
    order.set_selected(u32::from(by_place));
    order.set_tooltip_text(Some(&tr(
        "How the photos to import are grouped in the list below",
    )));
    let chosen = sender.clone();
    order.connect_selected_notify(move |order| {
        post(
            &chosen,
            Message::ImportOrderChosen {
                by_place: order.selected() == 1,
            },
        );
    });
    choices.attach(&order, 1, 1, 1, 1);

    name(tr("Album"), 2);
    let brush_name = gtk::Entry::new();
    brush_name.set_placeholder_text(Some(&tr("Album name")));
    brush_name.set_tooltip_text(Some(&tr("The name of the album photos are imported into")));
    brush_name.set_width_chars(28);
    let typed = sender.clone();
    brush_name.connect_changed(move |_| post(&typed, Message::AlbumNameTyped));
    choices.attach(&brush_name, 1, 2, 1, 1);
    let brush_hint = left_label(&brush_hint_for(""), Some("dim-label"));
    brush_hint.set_hexpand(true);
    choices.attach(&brush_hint, 2, 2, 1, 1);

    // What to say of the photos of the album named above. Each album has
    // its own: the fields show those of the name typed.
    let said: Rc<RefCell<HashMap<String, [String; 3]>>> = Rc::default();
    let said_fields = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    said_fields.set_sensitive(false);
    said_fields.set_tooltip_text(Some(&tr(
        "Optional: written on every photo imported into the album named above. Photos already on the drive are left as they are.",
    )));
    let fields: [gtk::Entry; 3] = [
        tr("Title"),
        tr("Caption"),
        tr("Keywords, separated by commas"),
    ]
    .map(|hint| {
        let field = gtk::Entry::new();
        field.set_placeholder_text(Some(&hint));
        field.set_hexpand(true);
        said_fields.append(&field);
        field
    });
    for (index, field) in fields.iter().enumerate() {
        let (said, album) = (said.clone(), brush_name.downgrade());
        field.connect_changed(move |field| {
            let Some(album) = album.upgrade() else {
                return;
            };
            let album = album.text().trim().to_string();
            if album.is_empty() {
                return;
            }
            let mut said = said.borrow_mut();
            let typed = said.entry(album.clone()).or_default();
            typed[index] = field.text().to_string();
            // An album nothing is said of is not kept: each letter typed
            // of a name would otherwise be one.
            if typed.iter().all(String::is_empty) {
                said.remove(&album);
            }
        });
    }
    let (said_of, shown, enabled) = (said.clone(), fields.clone(), said_fields.clone());
    brush_name.connect_changed(move |album| {
        let album = album.text().trim().to_string();
        enabled.set_sensitive(!album.is_empty());
        // Read before the fields are set: setting them writes it again.
        let typed = said_of.borrow().get(&album).cloned().unwrap_or_default();
        for (field, text) in shown.iter().zip(&typed) {
            field.set_text(text);
        }
    });
    choices.attach(&said_fields, 1, 3, 2, 1);
    let backups = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    choices.attach(&backups, 1, 4, 2, 1);
    // The existing albums whose name holds what is typed, to choose from.
    let album_choices = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let album_popover = gtk::Popover::new();
    album_popover.set_child(Some(&album_choices));
    album_popover.set_parent(&brush_name);
    // Typing goes on while the names are shown.
    album_popover.set_autohide(false);
    album_popover.set_can_focus(false);
    album_popover.set_has_arrow(false);
    album_popover.set_position(gtk::PositionType::Bottom);
    album_popover.set_halign(gtk::Align::Start);
    // Leaving the field with a name in it arms the brush: the next click
    // on the lines, or drag over them, puts them in that album.
    let brush_armed = Rc::new(Cell::new(false));
    let focus = gtk::EventControllerFocus::new();
    let (armed, hint) = (brush_armed.clone(), brush_hint.clone());
    focus.connect_enter(move |_| {
        armed.set(false);
        hint.set_text(&brush_hint_for(""));
    });
    let (armed, hint) = (brush_armed.clone(), brush_hint.clone());
    let closing = album_popover.clone();
    let field = brush_name.downgrade();
    focus.connect_leave(move |_| {
        closing.popdown();
        if let Some(field) = field.upgrade() {
            let name = field.text().trim().to_string();
            armed.set(!name.is_empty());
            hint.set_text(&brush_hint_for(&name));
        }
    });
    brush_name.add_controller(focus);
    brush_name.set_icon_from_icon_name(
        gtk::EntryIconPosition::Secondary,
        Some("edit-clear-symbolic"),
    );
    brush_name.set_icon_tooltip_text(
        gtk::EntryIconPosition::Secondary,
        Some(&tr("Empty the album name")),
    );
    let (armed, hint) = (brush_armed.clone(), brush_hint.clone());
    brush_name.connect_icon_release(move |field, _| {
        field.set_text("");
        armed.set(false);
        hint.set_text(&brush_hint_for(""));
    });
    // Return leaves the field, as a click elsewhere does.
    brush_name.connect_activate(|field| {
        if let Some(root) = field.root() {
            root.set_focus(gtk::Widget::NONE);
        }
    });
    above.append(&choices);
    let note = left_label(
        &tr(
            "One line per event: the photos taken one after the other at the same place. An album is optional: lines given the same album go together, and lines without an album are filed by day.",
        ),
        Some("dim-label"),
    );
    note.set_wrap(true);
    above.append(&note);
    // Only what is to import scrolls: the album is named above while
    // looking at any of the lines.
    let scrolling = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let folders = gtk::Box::new(gtk::Orientation::Vertical, 2);
    scrolling.append(&folders);
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 4);
    scrolling.append(&lines);
    let status = left_label("", None);
    scrolling.append(&status);
    page.append(&scrolled(&scrolling));

    ImportPage {
        page,
        sources,
        folders,
        lines,
        brush_name,
        brush_armed,
        brush_hint,
        said,
        backups,
        backed_up: Rc::default(),
        album_choices,
        album_popover,
        destination,
        room,
        after,
        start,
        status,
    }
}

fn build_verify_page(sender: &Sender<Message>) -> VerifyPage {
    let page = page_box();
    page.append(&left_label(&tr("Verify the drive"), Some("title-1")));
    page.append(&left_label(
        &tr("Every file is read again from the drive and compared with the checksum recorded when it was imported. A full drive takes hours; the check can be stopped and resumed."),
        None,
    ));
    let scope = gtk::DropDown::from_strings(&[]);
    scope.set_tooltip_text(Some(&tr("What to verify")));
    page.append(&scope);
    let resume = gtk::CheckButton::with_label(&tr(
        "Resume the previous check (skip the files it already verified)",
    ));
    page.append(&resume);
    resume.set_tooltip_text(Some(&tr(
        "Files the stopped check had verified are not read again",
    )));
    let start = gtk::Button::with_label(&tr("Verify"));
    start.add_css_class("suggested-action");
    start.set_halign(gtk::Align::Start);
    let clicked = sender.clone();
    start.set_tooltip_text(Some(&tr(
        "Read every file again and compare it with its checksum",
    )));
    start.connect_clicked(move |_| post(&clicked, Message::StartVerify));
    page.append(&start);
    let status = left_label("", None);
    page.append(&status);
    VerifyPage {
        page,
        scope,
        resume,
        status,
    }
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// The tab of the settings that has the accounts.
const SHARING_TAB: &str = "sharing";

/// What the lists call each of [`LANGUAGES`].
pub fn language_names() -> [String; LANGUAGES.len()] {
    [
        tr("Automatic"),
        tr("English"),
        tr("French"),
        tr("German"),
        tr("Spanish"),
        tr("Italian"),
        tr("Dutch"),
    ]
}

/// What the lists call each of [`TEXT_LANGUAGES`].
pub fn text_language_names() -> [String; TEXT_LANGUAGES.len()] {
    [
        tr("Same as the captions"),
        tr("English"),
        tr("French"),
        tr("German"),
        tr("Spanish"),
        tr("Italian"),
        tr("Dutch"),
        tr("Catalan"),
        tr("Chinese"),
        tr("Indonesian"),
        tr("Japanese"),
        tr("Portuguese"),
        tr("Russian"),
        tr("Swedish"),
        tr("Thai"),
        tr("Vietnamese"),
    ]
}

fn month_label(year: i32, month: u32) -> String {
    format!("{year:04}-{month:02}")
}

impl Ui {
    fn handle(self: &Rc<Self>, message: Message) {
        match message {
            Message::Go(Place::Import) if self.library_root().is_none() => {
                self.close_prompt();
                gtk::AlertDialog::builder()
                    .message(tr("No active working drive"))
                    .detail(tr(
                        "Photos are imported to the active working drive. Select the working drive first, then import.",
                    ))
                    .modal(true)
                    .build()
                    .show(Some(&self.window));
            }
            // Read beside the page it is about, which stays shown.
            Message::Go(Place::Help) => {
                self.close_prompt();
                self.manual
                    .get_or_init(|| {
                        ManualWindow::new(
                            &self.window,
                            &self.sender,
                            self.settings.manual_language(),
                        )
                    })
                    .present();
            }
            Message::Remembered { root, result } => {
                if self.library_root().as_ref() != Some(&root) {
                    return;
                }
                let found = Some((root, self.logged(&tr("Memories"), result)));
                if *self.memories.borrow() != found {
                    self.memories.replace(found);
                    self.fill_sidebar();
                    let shown = self.state.borrow().history.current().clone();
                    match shown {
                        Place::Home => self.fill_home(),
                        Place::Memories => self.fill_memories(),
                        _ => {}
                    }
                }
            }
            Message::Recalled {
                root,
                subject,
                result,
            } => {
                let memory = self.logged(&tr("Memories"), result);
                let place = Place::Memory(subject.clone());
                self.recalled.replace(Some((root, subject, memory)));
                if *self.state.borrow().history.current() == place {
                    self.show_current();
                }
            }
            Message::Go(place) => {
                self.state.borrow_mut().history.visit(place);
                self.close_prompt();
                self.show_current();
            }
            Message::Back => {
                self.state.borrow_mut().history.back();
                self.show_current();
            }
            Message::Forward => {
                self.state.borrow_mut().history.forward();
                self.show_current();
            }
            Message::ToggleSidebar => self
                .sidebar_scroller
                .set_visible(!self.sidebar_scroller.is_visible()),
            Message::ToggleBookmark => self.toggle_bookmark(),
            Message::BellOpened => self.bell_kept(self.bell.opened()),
            Message::ToggleBell => self.bell.toggle(),
            Message::OpenTold(place) => self.open_told(place),
            Message::OpenNotified(id) => {
                self.window.present();
                if let Some(place) = self.bell.place_of(id) {
                    self.bell_kept(self.bell.saw(place));
                    self.open_told(place);
                }
            }
            Message::RemoveTold(id) => self.bell_kept(self.bell.remove(id)),
            Message::RemoveAllTold => self.bell_kept(self.bell.remove_all()),
            Message::Drawer(tab) => {
                let showing = self.drawer.reveals_child()
                    && self.drawer_stack.visible_child_name().as_deref() == Some(tab);
                self.drawer_stack.set_visible_child_name(tab);
                self.drawer.set_reveal_child(!showing);
            }
            Message::FocusPrompt => {
                self.prompt.grab_focus();
            }
            // The trail says where you are; typing says where to go, and
            // starts from nothing. Leaving the field puts the trail back.
            Message::PromptEntered => self.prompt.set_text(""),
            Message::PromptChanged => self.suggest(),
            Message::PromptActivated => {
                let chosen = self
                    .suggestions
                    .list
                    .selected_row()
                    .map_or(0, |row| row.index());
                if let Some(place) = self.suggestions.place_at(chosen) {
                    // The field has done its job: the next time the cursor
                    // enters it, it starts empty again.
                    gtk::prelude::GtkWindowExt::set_focus(&self.window, gtk::Widget::NONE);
                    self.handle(Message::Go(place));
                }
            }
            Message::PromptMove(step) => {
                let count = self.suggestions.len();
                if count > 0 {
                    let current = self
                        .suggestions
                        .list
                        .selected_row()
                        .map_or(-1, |row| row.index());
                    let next = (current + step).rem_euclid(count);
                    self.suggestions
                        .list
                        .select_row(self.suggestions.list.row_at_index(next).as_ref());
                }
            }
            Message::PromptClosed => self.close_prompt(),
            Message::MountsChanged => {
                self.forget_glances();
                self.volumes_changed();
                self.show_current();
            }
            Message::ChooseDrive => {
                self.choose_folder(tr("Select the working drive"), Message::DriveChosen)
            }
            Message::DriveChosen(root) => self.drive_chosen(root),
            Message::OpenLibrary(root) => {
                if self.library_root().as_ref() == Some(&root) {
                    self.show_current();
                } else if !self.ask_to_switch(&root) {
                    self.switch_to(&root);
                }
            }
            Message::OpenLibraryAnyway(root) => {
                self.open_library(&root, Taking::Decided);
                self.volumes_changed();
                self.show_current();
            }
            Message::OpenLastAlbum => {
                let last =
                    Place::of_album_key(&self.settings.last_album()).filter(|last| match last {
                        Place::Album(album) => {
                            self.albums().iter().any(|known| known.target == *album)
                        }
                        Place::AlbumFolder(folder) => self.album_under(folder).is_some(),
                        _ => false,
                    });
                self.handle(Message::Go(last.unwrap_or(Place::Timeline)));
            }
            Message::EjectSource(root) => self.eject(&root),
            Message::CloseDrive => {
                self.release_drive();
                self.state.borrow_mut().library = None;
                if let Err(error) = self.settings.no_active_drive() {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.show_current();
            }
            Message::ConnectDrive(root) => match network_address(&root) {
                Some(address) => {
                    self.say(&format!("{} {address}…", tr("Connecting to")));
                    // The system asks for the password itself when it needs
                    // one.
                    let asking = gtk::MountOperation::new(Some(&self.window));
                    let sender = self.sender.clone();
                    gio::File::for_uri(&address).mount_enclosing_volume(
                        gio::MountMountFlags::NONE,
                        Some(&asking),
                        gio::Cancellable::NONE,
                        move |result| {
                            let result = match result {
                                // Something else connected it meanwhile.
                                Err(error) if error.matches(gio::IOErrorEnum::AlreadyMounted) => {
                                    Ok(())
                                }
                                other => other.map_err(|error| error.to_string()),
                            };
                            post(&sender, Message::DriveConnected(root, result));
                        },
                    );
                }
                None => self.say(&format!(
                    "{}: {}",
                    root.display(),
                    tr("not a network folder rangée can connect")
                )),
            },
            // The drive then shows as connected by itself: the system tells
            // of every drive that appears.
            Message::DriveConnected(root, result) => match result {
                Ok(()) => {
                    let said = match root.is_dir() {
                        true => tr("Connected:"),
                        false => tr("Connected, but this folder is not there any more:"),
                    };
                    self.say(&format!("{said} {}", root.display()));
                    self.volumes_changed();
                    self.show_current();
                }
                Err(error) => self.say(&format!("{}: {error}", tr("Could not connect"))),
            },
            Message::RemoveDrive(root) => {
                let name = root.display().to_string();
                self.forget_covers(&name);
                for folder in [kept::drives_folder(), kept::copies_folder()] {
                    if let Err(error) = kept::forget(&folder, &name) {
                        self.log_line(&format!("{name}: {error}"));
                    }
                }
                self.tally_wanted.set(true);
                if let Err(error) = self.settings.forget_drive(&root) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                if self.library_root().as_ref() == Some(&root) {
                    self.release_drive();
                    self.state.borrow_mut().library = None;
                }
                // Reads the plugged drives again, now without that one.
                self.volumes_changed();
                self.show_current();
            }
            Message::ChooseSource => {
                self.choose_folder(tr("Import from a folder"), Message::SourceChosen)
            }
            Message::SourceChosen(folder) => {
                {
                    let mut state = self.state.borrow_mut();
                    if !state.import_folders.contains(&folder) {
                        state.import_folders.push(folder.clone());
                    }
                }
                self.fill_sources(Some(&folder));
            }
            Message::ImportFrom(card) => {
                self.fill_sources(Some(&card));
                self.handle(Message::Go(Place::Import));
            }
            Message::SourceSelected => self.scan_selected_source(false),
            Message::DaysChanged => self.selection_changed(),
            Message::ImportOrderChosen { by_place } => {
                if let Err(error) = self.settings.set_import_by_place(by_place) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.arrange_import_lines();
            }
            Message::ToggleFold(fold) => self.toggle_fold(fold),
            Message::PlaceServiceChanged(service) => {
                if let Err(error) = self.settings.set_place_service(&service) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::ToldChosen(kind, told) => {
                if let Err(error) = self.settings.set_tells(kind, told) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.remind();
            }
            Message::OnDesktopChosen(told) => {
                if let Err(error) = self.settings.set_on_desktop(told) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::LateAfterChosen(months) => {
                if let Err(error) = self.settings.set_late_after(months) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.remind();
            }
            Message::SoundChosen(sound, played) => {
                if let Err(error) = self.settings.set_sound(sound, played) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                // Switched on, it lets itself be heard.
                if played {
                    self.play(sound);
                }
            }
            Message::ShowDriveHealth(root) => {
                // Nothing can be run as administrator from inside a Flatpak.
                let mut runs: Vec<crate::health_window::Run> = Vec::new();
                if !crate::health::sandboxed() {
                    let of = root.clone();
                    runs.push((
                        tr("New report"),
                        tr("Ask the drive for its full health report: the system asks for the administrator password"),
                        Box::new(move || Message::HealthReport(of.clone())),
                    ));
                }
                let dir = rangee_core::reports::reports_dir(&root, None);
                self.show_health(&root, Some(dir), runs);
            }
            Message::ShowCardHealth(card) => {
                let of = card.clone();
                let mut runs: Vec<crate::health_window::Run> = vec![(
                    tr("Check the files"),
                    tr(
                        "Read every file of the card and tell which cannot be read. Nothing is written on the card.",
                    ),
                    Box::new(move || Message::CheckCardFiles(of.clone())),
                )];
                if !crate::health::sandboxed() {
                    let of = card.clone();
                    runs.push((
                        tr("Check the whole card"),
                        tr("Read the whole card, its empty room included: the system asks for the administrator password. Nothing is written on the card."),
                        Box::new(move || Message::CheckWholeCard(of.clone())),
                    ));
                }
                let dir = match self.card_reports(&card) {
                    Ok(dir) => dir,
                    Err(error) => {
                        self.say(&error);
                        return;
                    }
                };
                self.show_health(&card, dir, runs);
            }
            Message::CheckCardFiles(card) => self.check_card(card, false),
            Message::CheckWholeCard(card) => self.check_card(card, true),
            Message::HealthReportSaved { of, path } => {
                if let Some(shown) = self
                    .health_window
                    .borrow()
                    .as_ref()
                    .filter(|shown| shown.of == of)
                {
                    shown.refresh(Some(&path));
                }
            }
            Message::HealthReport(root) => {
                self.say(&tr(
                    "Reading the full health report: the system asks for the administrator password…",
                ));
                tasks::spawn_health_report(self.sender.clone(), root);
            }
            Message::HealthReportRead { root, result } => match result {
                Ok(report) => {
                    let dir = rangee_core::reports::reports_dir(&root, None);
                    let kept = rangee_core::reports::save(
                        &dir,
                        &rangee_core::now_utc(),
                        rangee_core::reports::Kind::Full,
                        &report,
                    );
                    match kept {
                        Ok(path) => {
                            self.say(&format!("{} {}", tr("Health report of"), root.display()));
                            post(&self.sender, Message::HealthReportSaved { of: root, path });
                        }
                        Err(error) => {
                            self.say(&format!("{}: {error}", tr("Health report not kept")));
                            // It was read all the same: it is shown.
                            if let Some(shown) = self
                                .health_window
                                .borrow()
                                .as_ref()
                                .filter(|shown| shown.of == root)
                            {
                                shown.say(&report);
                            }
                        }
                    }
                }
                Err(reason) => self.say(&format!(
                    "{}: {}",
                    tr("No health report"),
                    no_report_text(&reason)
                )),
            },
            Message::CheckHealth => {
                // Months go by for an application left open too.
                self.remind();
                if let Some(root) = self.library_root() {
                    tasks::spawn_health(self.sender.clone(), root);
                }
            }
            Message::Health { root, result } => {
                if self.library_root().as_ref() != Some(&root) {
                    return;
                }
                let known = match result {
                    Ok(known) => known,
                    Err(error) => {
                        self.log_line(&format!("{}: {error}", tr("Drive health not read")));
                        None
                    }
                };
                let told = {
                    let state = self.state.borrow();
                    state
                        .health
                        .as_ref()
                        .filter(|(of, _, _)| *of == root)
                        .map(|(_, _, worries)| worries.clone())
                        .unwrap_or_default()
                };
                let worries = known
                    .as_ref()
                    .map(|(_, worries)| worries.clone())
                    .unwrap_or_default();
                self.state.borrow_mut().health =
                    known.map(|(health, worries)| (root, health, worries));
                // Said once, not at every check, while nothing new is wrong.
                if !worries.is_empty() && worries != told {
                    for worry in &worries {
                        self.log_line(&format!("{}: {}", tr("Drive health"), worry_text(worry)));
                    }
                    self.say(&format!(
                        "{}: {}",
                        tr("The working drive reports a problem"),
                        worry_text(&worries[0])
                    ));
                    self.play(Sound::Error);
                }
                if *self.state.borrow().history.current() == Place::Home {
                    self.show_current();
                }
            }
            Message::AskDelete { files, answer } => {
                // Quitting does not wait for an answer: nothing is deleted.
                if self.state.borrow().stopping {
                    return;
                }
                let (keep, delete) = (tr("Keep them"), tr("Delete them"));
                let dialog = gtk::AlertDialog::builder()
                    .message(tr("Delete the imported files from the origin?"))
                    .detail(format!(
                        "{files} {} {}",
                        ngettext(
                            "file was copied and verified, or was already on the drive.",
                            "files were copied and verified, or were already on the drive.",
                            files as u32
                        ),
                        tr(
                            "Each is checked once more before it is deleted from the card, the phone or the camera."
                        ),
                    ))
                    .buttons([keep.as_str(), delete.as_str()])
                    .cancel_button(0)
                    .default_button(0)
                    .modal(true)
                    .build();
                dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |chosen| {
                    // The import that asked may be gone: nothing to tell then.
                    let _ = answer.send(chosen == Ok(1));
                });
            }
            Message::ImportDone { task, albums } => {
                if let Some(widgets) = self.state.borrow_mut().tasks.get_mut(&task) {
                    widgets.about = page_of(&albums);
                }
                self.play(Sound::ImportDone);
                let jobs: Vec<Job> = Job::ALL
                    .into_iter()
                    .zip(&self.import.after)
                    .filter(|(job, box_of)| box_of.is_active() && self.settings.ai().does(*job))
                    .map(|(job, _)| job)
                    .collect();
                self.change_queue(|queue| {
                    for album in &albums {
                        queue.ask(album, &jobs);
                    }
                });
            }
            Message::GroupAlikeChosen(group) => {
                if let Err(error) = self.settings.set_group_alike(group) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.show_current();
            }
            Message::ShownQualityChosen(shown) => {
                if let Err(error) = self.settings.set_shown_quality(shown) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                // The page is not filled again: that would leave the photo
                // looked at.
                self.show_quality();
            }
            Message::KindsChosen(kinds) => {
                if let Err(error) = self.settings.set_shown_kinds(kinds) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.show_current();
            }
            Message::FilterChosen(filter) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.filter = filter;
                    state.let_through.clear();
                }
                self.show_current();
            }
            Message::AlikeDifferenceChosen(difference) => {
                if difference != self.settings.alike_difference()
                    && let Err(error) = self.settings.set_alike_difference(difference)
                {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.state.borrow_mut().alike_ranks = None;
            }
            Message::SelectAlike(group) => {
                let members: Vec<(String, String)> = self
                    .listed_rows()
                    .iter()
                    .filter_map(|row| {
                        let listed = row.borrow::<ListedPhoto>();
                        let alike = listed.alike.as_ref()?;
                        (alike.group == group).then(|| picture_key(&listed.photo))
                    })
                    .collect();
                self.select_only(&members);
                // For the keys to act on them.
                self.photo_grid.grab_focus();
            }
            Message::BorrowPositionsChosen(borrow) => {
                if let Err(error) = self.settings.set_borrow_positions(borrow) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.borrow_minutes.set_sensitive(borrow);
                // The Import page reads its source again when next shown.
                self.state.borrow_mut().scanned = None;
            }
            Message::InfoWidthChosen(width) => {
                // Told at every step of a drag, and when the window changes.
                if width != self.settings.info_width()
                    && width >= crate::settings::NARROWEST_INFO
                    && let Err(error) = self.settings.set_info_width(width)
                {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::SidebarWidthChosen(width) => {
                // Told at every step of a drag, and when the window opens.
                if width != self.settings.sidebar_width()
                    && width >= crate::settings::NARROWEST_SIDEBAR
                    && let Err(error) = self.settings.set_sidebar_width(width)
                {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::ThumbWidthChosen(width) => {
                if let Err(error) = self.settings.set_thumb_width(width) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.size_thumbs();
            }
            Message::GridRoom(room) => {
                self.state.borrow_mut().grid_room = room;
                self.size_thumbs();
                self.show_day();
            }
            Message::GridScrolled => {
                self.show_day();
                self.want_sharp_pictures();
            }
            Message::SharpPicture {
                photo,
                edge,
                result,
            } => self.keep_sharp_picture(photo, edge, result),
            Message::BorrowMinutesChosen(minutes) => {
                if let Err(error) = self.settings.set_borrow_minutes(minutes) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.state.borrow_mut().scanned = None;
            }
            Message::PlaceNamed { round, line, name } => {
                let state = self.state.borrow();
                if round == state.scan_round
                    && let Some(line) = state.import_lines.get(line)
                {
                    line.place.set_text(&name);
                }
            }
            Message::Previews {
                round,
                line,
                previews,
            } => {
                let shown = {
                    let state = self.state.borrow();
                    (round == state.scan_round)
                        .then(|| {
                            state
                                .import_lines
                                .get(line)
                                .map(|l| (l.previews.clone(), l.light_previews.clone()))
                        })
                        .flatten()
                };
                let from_device = self.chosen_device().is_some();
                if let Some((shown, light)) = shown {
                    if let Some(waiting) = shown
                        .first_child()
                        .filter(|first| first.has_css_class(WAITING_PREVIEWS))
                    {
                        shown.remove(&waiting);
                    }
                    // An empty line would look like one still being read.
                    if previews.is_empty() && shown.first_child().is_none() {
                        let none = gtk::Label::new(Some(&tr("No preview")));
                        none.add_css_class("dim-label");
                        shown.append(&none);
                    }
                    for (file, preview) in previews {
                        let Some(preview) = preview else {
                            let tile = film_tile(&file, light.contains(&file));
                            tile.set_widget_name(&file.to_string_lossy());
                            shown.append(&tile);
                            self.show_frame_on(&tile, file);
                            continue;
                        };
                        let tile = gtk::Image::from_paintable(Some(&preview));
                        // Found again by it once it is imported.
                        tile.set_widget_name(&file.to_string_lossy());
                        if light.contains(&file) {
                            tile.add_css_class("imported-preview");
                        }
                        // What a phone holds is not at hand to show bigger.
                        if !from_device {
                            enlarge_on_hover(&tile, Enlarged::Photo(file), &self.sender);
                        }
                        tile.set_pixel_size(PREVIEW_SIZE);
                        tile.add_css_class("home-tile");
                        // The rounded corners clip the picture.
                        tile.set_overflow(gtk::Overflow::Hidden);
                        shown.append(&tile);
                    }
                    Self::fit_previews(&shown, self.state.borrow().preview_room);
                }
            }
            Message::StartImport => self.start_import(false),
            Message::StartImportAsItIs => self.start_import(true),
            Message::StartVerify => self.start_verify(),
            Message::OpenPhoto(action) => self.open_photo(action),
            Message::ToggleInfo => self.info_button.set_active(!self.info_button.is_active()),
            Message::ShowInfo(shown) => {
                if let Err(error) = self.settings.set_info_shown(shown) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.info_panel.set_visible(shown);
                self.fill_info();
            }
            Message::PhotoInfo {
                round,
                result,
                fields,
            } => {
                // Only for the photo the panel now tells about: an earlier
                // one may answer late.
                if round != self.info_round.load(Ordering::Relaxed) {
                    return;
                }
                match result {
                    Ok(details) => {
                        let written: Vec<_> = details.iter().map(detail_lines).collect();
                        // A file that says nothing of how it was taken
                        // has no such section.
                        for (name, value) in shared_lines(&written) {
                            self.info_section("camera")
                                .append(&info_line(&name, &value));
                            if name == tr("Lens") {
                                self.fill_lens_check();
                            }
                        }
                        for (name, value) in credit_lines(&fields) {
                            self.info_section("camera")
                                .append(&info_line(&name, &Shared::Same(value)));
                        }
                        for (name, value) in other_fields(fields) {
                            self.info_section("exif")
                                .append(&info_line(&name, &Shared::Same(value)));
                        }
                    }
                    Err(error) => self.log_line(&error),
                }
                // Last, so that the parts of the panel stay in one order.
                self.fill_other_sidecars();
            }
            Message::PhotoSelected => {
                self.show_selection_tools();
                self.fill_info();
                self.show_marks();
                if self.viewer_shown()
                    && let Some(path) = self.selected_file(OpenWith::Here)
                {
                    self.state.borrow_mut().version = 0;
                    self.view_version(path);
                }
            }
            Message::PicturesWanted(album) => {
                if let Some(root) = self.library_root() {
                    let wish = tasks::PicturesWanted {
                        round: self.photo_round.load(Ordering::Relaxed),
                        root,
                        album,
                    };
                    // It only stops answering if it crashed.
                    if self.picture_wishes.send(wish).is_err() {
                        self.say(&tr(
                            "Small pictures are no longer read: close rangée and open it again.",
                        ));
                    }
                }
            }
            Message::SmallPictures {
                round,
                album,
                pictures,
            } => {
                if round == self.photo_round.load(Ordering::Relaxed) {
                    let keys: Vec<(String, String)> = {
                        let mut shared = self.pictures.borrow_mut();
                        shared.keep(&album, pictures);
                        shared
                            .shown
                            .keys()
                            .filter(|(of, _)| *of == album)
                            .cloned()
                            .collect()
                    };
                    // Cells drawn before their picture was read get it now.
                    for key in keys {
                        show_small_picture(&self.pictures, &self.sender, key);
                    }
                    self.want_film_pictures(&album);
                }
            }
            Message::FilmPicture { album, stem, jpeg } => {
                let key = (album, stem.to_lowercase());
                // Kept only while the pictures of its album are.
                if let Some(pictures) = self.pictures.borrow_mut().jpegs.get_mut(&key.0) {
                    pictures.insert(key.1.clone(), glib::Bytes::from_owned(jpeg));
                }
                show_small_picture(&self.pictures, &self.sender, key);
            }
            Message::DecidePosition(decision) => self.decide_position(decision),
            Message::AskPosition => self.ask_position(),
            Message::PositionTyped { album, stem, text } => {
                if let Some(position) = parse_position(&text) {
                    self.decide(&[(album, stem, PositionChoice::ByHand(position))]);
                } else {
                    let service = self.settings.place_service();
                    if service.is_empty() {
                        self.say(&tr(
                            "Place names are turned off in the settings: type coordinates instead",
                        ));
                    } else {
                        let language = self.place_language();
                        tasks::spawn_find_place(
                            self.sender.clone(),
                            service,
                            language,
                            album,
                            stem,
                            text,
                        );
                    }
                }
            }
            Message::PlaceFound {
                album,
                stem,
                text,
                result,
            } => match result {
                Ok(Some(position)) => {
                    self.decide(&[(album, stem, PositionChoice::ByHand(position))])
                }
                Ok(None) => self.say(&format!("{text}: {}", tr("no place found by that name"))),
                Err(error) => self.say(&error),
            },
            Message::ViewerMove(step) if self.from_comparison.get() => {
                if let Some(place) = self.compare.beside_chosen(step) {
                    self.choose_compared(place);
                }
            }
            Message::ViewerMove(step) => {
                let shown = first_selected(&self.photo_selection).unwrap_or(0);
                if self.viewer_shown()
                    && let Some(target) = self.photo_beside(shown, step > 0)
                {
                    self.photo_selection.select_item(target, true);
                }
            }
            // Escape first leaves the whole screen, then the photo.
            Message::CloseViewer if self.window.is_fullscreen() => self.window.unfullscreen(),
            Message::CloseViewer => self.close_viewer(),
            Message::ToggleFullScreen => {
                if self.window.is_fullscreen() {
                    self.window.unfullscreen();
                } else if self.stack.visible_child_name().as_deref() != Some("photos") {
                    self.say(&tr("Select a photo first"));
                } else if self.photo_stack.visible_child_name().as_deref() != Some("list") {
                    self.window.fullscreen();
                } else if let Some(path) = self.selected_file(OpenWith::Here) {
                    self.state.borrow_mut().version = 0;
                    self.view_version(path);
                    self.window.fullscreen();
                } else {
                    self.say(&tr("Select a photo first"));
                }
            }
            Message::FullScreenChanged => self.show_photo_alone(self.window.is_fullscreen()),
            Message::AddLens => self.ask_lens_to_add(),
            Message::LensRatioTyped { lens, ratio } => self.set_lens_ratio(&lens, &ratio),
            Message::ViewerVersion => self.next_version(),
            Message::RenderWithDarktable => self.render_with_darktable(),
            Message::Rendered { photo, result } => self.rendered(photo, result),
            Message::PlayOrPause => {
                if let Some(film) = self.film.media_stream() {
                    film.set_playing(!film.is_playing());
                }
            }
            Message::ToggleMark => {
                self.toggle_mark();
                self.show_compared();
            }
            Message::Compare => self.compare_selected(),
            Message::NamePeople(set) => {
                let asked = set.clone();
                let named = move |name| Message::PeopleNamed {
                    set: asked.clone(),
                    name,
                };
                match &set {
                    FaceSet::Person(name) => self.ask_album_name(
                        &format!("{} “{name}”", tr("Rename")),
                        &tr("Giving the name of someone else makes one person of the two."),
                        name,
                        &tr("Rename"),
                        named,
                    ),
                    _ => self.ask_album_name(
                        &tr("Name these faces"),
                        &tr("All the faces of this group are given the name."),
                        "",
                        &tr("Name"),
                        named,
                    ),
                }
            }
            Message::MergePeople(set) => self.ask_whom_to_merge_with(set),
            Message::PeopleNamed { set, name } => {
                let person = Some(Place::Faces(FaceSet::Person(name.clone())));
                match (&set, self.library_root()) {
                    (FaceSet::Person(old), _) if *old == name => {}
                    (FaceSet::Person(old), Some(root)) => self.ask_trash(tasks::TrashJob::People {
                        task: self.add_task(&people_task_title(None), None, false).0,
                        root,
                        said: tasks::SaidOfPeople::Renamed(old.clone(), name),
                        go: person,
                    }),
                    _ => self.say_of_faces(self.faces_of(&set), SaidOfFace::Is(name), person),
                }
            }
            Message::PeopleAside(set, aside) => {
                self.say_of_faces(self.faces_of(&set), SaidOfFace::SetAside(aside), None);
            }
            Message::FacesName => self.name_faces(),
            Message::FacesPhotos => {
                if let Some(FaceSet::Person(name)) = self.faces_shown() {
                    post(&self.sender, Message::Go(person_photos(&name)));
                }
            }
            Message::FacesConfirm => {
                if let Some(FaceSet::Person(name)) = self.faces_shown() {
                    let selected = self.faces_page.selected();
                    let from = match selected.is_empty() {
                        true => self.faces_page.all(),
                        false => selected,
                    };
                    let faces: Vec<FaceKey> = from
                        .into_iter()
                        .filter(|face| face.maybe)
                        .map(|face| face.key)
                        .collect();
                    self.say_of_faces(faces, SaidOfFace::Is(name), None);
                }
            }
            Message::FacesRefuse => {
                if let Some(FaceSet::Person(name)) = self.faces_shown() {
                    let faces = self.selected_face_keys();
                    if faces.is_empty() {
                        self.say(&tr("Select the faces that are not this person"));
                    } else {
                        self.say_of_faces(faces, SaidOfFace::IsNot(name), None);
                    }
                }
            }
            Message::FacesAside(aside) => {
                let mut faces = self.selected_face_keys();
                // Taking back acts on all of them when none is selected.
                if faces.is_empty() && !aside {
                    faces = self
                        .faces_page
                        .all()
                        .into_iter()
                        .map(|face| face.key)
                        .collect();
                }
                if faces.is_empty() {
                    self.say(&tr("Select the faces to set aside"));
                } else {
                    self.say_of_faces(faces, SaidOfFace::SetAside(aside), None);
                }
            }
            Message::FacesAskName => {
                let faces = self.selected_face_keys();
                if faces.is_empty() {
                    self.say(&tr("Select the faces to name"));
                } else {
                    self.ask_album_name(
                        &tr("Name these faces"),
                        &tr("The selected faces are given the name."),
                        "",
                        &tr("Name"),
                        move |name| Message::FacesNamed {
                            faces: faces.clone(),
                            name,
                        },
                    );
                }
            }
            Message::FacesNamed { faces, name } => {
                self.say_of_faces(faces, SaidOfFace::Is(name), None);
            }
            Message::FaceRefused { face, name } => {
                self.say_of_faces(vec![face], SaidOfFace::IsNot(name), None);
            }
            Message::FacesShowPhoto => {
                if let Some(face) = self.faces_page.clicked() {
                    let (album, stem, _) = face.key;
                    match AlbumTarget::from_relative_path(&album) {
                        Some(folder) => {
                            self.handle(Message::Go(Place::Album(folder)));
                            self.select_only(&[(album, stem.to_lowercase())]);
                            self.open_photo(OpenWith::Here);
                        }
                        None => self.say(&format!("{album}: {}", tr("not a folder of photos"))),
                    }
                }
            }
            Message::FacesMarkPhotos => self.mark_photos_of_faces(),
            Message::FacePicturesLoaded { round, pictures } => {
                if round.is_none_or(|round| round == self.faces_round.get()) {
                    for (key, picture) in pictures {
                        match picture {
                            Ok(picture) if round.is_none() => {
                                if let Some(fields) = self.face_fields.borrow().as_ref() {
                                    fields.set_picture(&key, &picture);
                                }
                            }
                            Ok(picture) => {
                                self.faces_page.set_picture(&key, &picture);
                                self.people_page.set_picture(&key, &picture);
                            }
                            Err(error) => self.say(&format!("{}/{}: {error}", key.0, key.1)),
                        }
                    }
                }
            }
            Message::PeopleChanged { go } => {
                self.fill_sidebar();
                // Only from a page of faces: the user may have gone
                // elsewhere meanwhile.
                if let (Some(place), Some(_)) = (go, self.faces_shown()) {
                    self.state.borrow_mut().history.visit(place);
                }
                let on_people = *self.state.borrow().history.current() == Place::People;
                if on_people || self.faces_shown().is_some() {
                    self.show_current();
                } else {
                    self.read_said();
                    self.fill_info();
                }
            }
            Message::Process => {
                self.process(self.selected_or_shown_photos());
            }
            Message::ProcessPhoto(album, stem) => self.process(vec![(album, stem)]),
            Message::RatePhoto(album, stem, stars) => {
                let change = rangee_core::albums::Change {
                    stars: Some(stars),
                    ..Default::default()
                };
                self.annotate(&[(album, stem)], &change);
                self.show_selection_tools();
                self.show_compared();
                self.fill_info();
            }
            Message::AnalyseAlbum(album) => {
                let ai = self.settings.ai();
                for job in Job::ALL.into_iter().filter(|job| ai.does(*job)) {
                    post(
                        &self.sender,
                        Message::AlbumWork(album.clone(), job, WorkAsk::Do),
                    );
                }
            }
            Message::Processed { stopped } => {
                let next = {
                    let mut state = self.state.borrow_mut();
                    state.processing = false;
                    std::mem::take(&mut state.to_process)
                };
                if !stopped {
                    self.sort_keywords();
                    if !next.is_empty() {
                        self.process(next);
                    }
                }
            }
            Message::Publish => {
                let photos = self.selected_or_shown_photos();
                if photos.is_empty() {
                    self.say(&tr("There is no photo to share here"));
                } else {
                    self.ask_how_to_publish(photos);
                }
            }
            Message::PublishAlbum(album) => {
                let Some(name) = album.name() else {
                    return;
                };
                // An album over several days is one folder per day.
                let photos = {
                    let state = self.state.borrow();
                    let Some(library) = state.library.as_ref() else {
                        return;
                    };
                    let folders: Vec<String> = self
                        .albums()
                        .iter()
                        .filter(|known| known.target.name() == Some(name))
                        .map(|known| known.target.relative_path())
                        .collect();
                    self.checked(folders.iter().try_fold(Vec::new(), |mut photos, folder| {
                        photos.extend(
                            library
                                .photos_in_album(folder)?
                                .into_iter()
                                .map(|photo| (photo.album, photo.stem)),
                        );
                        Ok(photos)
                    }))
                };
                if photos.is_empty() {
                    self.say(&tr("This album has no photo to share"));
                } else {
                    self.ask_how_to_publish(photos);
                }
            }
            Message::PublishConfirmed {
                photos,
                into,
                with_raw,
            } => self.publish(photos, into, with_raw),
            Message::Published => {
                self.state.borrow_mut().publishing = false;
                self.forget_immich();
            }
            Message::AskPost => self.ask_what_to_post(),
            Message::PostLimits(limits) => {
                if let Some(window) = &*self.post_window.borrow() {
                    window.show_limits(limits);
                }
            }
            Message::PostLanguage(language) => {
                if let Err(error) = self.settings.set_post_language(language) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::PostModelChosen(model) => {
                if let Err(error) = self.settings.set_post_model(&model) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::StopWritingPost => {
                self.writing.borrow().store(true, Ordering::Relaxed);
                if let Some(window) = &*self.post_window.borrow() {
                    window.show_stopped();
                }
            }
            Message::WritePostAgain => self.write_post_again(None),
            Message::PostWrittenIn(language) => self.write_post_again(Some(language)),
            Message::PostCamera {
                folder,
                stem,
                camera,
            } => {
                if let Some(window) = &*self.post_window.borrow() {
                    window.show_camera(&folder, &stem, &camera);
                }
            }
            Message::FindPostPlace(name) => {
                let (address, _) = self.settings.pixelfed_account();
                tasks::spawn_find_post_places(self.sender.clone(), address, name, None);
            }
            Message::PostPlaces { found, taken_at } => {
                if let Some(window) = &*self.post_window.borrow() {
                    window.show_places(found, taken_at.as_ref());
                }
            }
            Message::PostWritten(written) => {
                if let Some(window) = &*self.post_window.borrow() {
                    window.show_written(written);
                }
            }
            Message::PostDecided(decided) => {
                self.writing.borrow().store(true, Ordering::Relaxed);
                self.post_window.replace(None);
                self.to_post.replace(None);
                if let Some(decided) = decided {
                    self.post(*decided);
                }
            }
            Message::ConnectPixelfed(address) => {
                self.pixelfed.say(&tr("Asking the server…"));
                let stop = Arc::new(AtomicBool::new(false));
                self.connecting
                    .replace(stop.clone())
                    .store(true, Ordering::Relaxed);
                tasks::spawn_connect_pixelfed(self.sender.clone(), address, stop);
            }
            Message::PixelfedAsks(Ok(page)) => {
                self.handle(Message::OpenLink(page));
                self.pixelfed.say(&tr(
                    "Say yes in your browser: rangée is then connected by itself.",
                ));
            }
            Message::PixelfedConnected(Ok(Some((address, name)))) => {
                self.keep_pixelfed_account(&address, &name);
                // The browser is over it since the page was opened.
                self.window.present();
            }
            Message::PixelfedConnected(Ok(None)) => {
                self.pixelfed
                    .say(&tr("Not connected: the server was told no."));
            }
            Message::PixelfedAsks(Err(error))
            | Message::PixelfedConnected(Err(error))
            | Message::PixelfedDisconnected(Err(error)) => self.pixelfed.say(&error),
            Message::DisconnectPixelfed => {
                tasks::spawn_disconnect_pixelfed(self.sender.clone());
            }
            Message::PixelfedDisconnected(Ok(())) => {
                let (address, _) = self.settings.pixelfed_account();
                self.keep_pixelfed_account(&address, "");
            }
            Message::AddStorage => {
                if let Some(storage) = self.new_storage() {
                    self.backup.edit(storage.id, &self.settings);
                }
            }
            Message::EditStorage(id) => self.backup.edit(id, &self.settings),
            Message::DuplicateStorage(id) => match self.settings.duplicate_storage(id) {
                Ok(new) => {
                    if let (Some(from), Some(new)) = (self.settings.storage(id), new) {
                        self.backup.edit(new, &self.settings);
                        tasks::spawn_duplicate_secrets(self.sender.clone(), from, new);
                    }
                }
                Err(error) => {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            },
            Message::ReceiveBackups(id, receives) => {
                if let Some(storage) = self.settings.storage(id) {
                    self.storage_changed(Storage {
                        receives,
                        ..storage
                    });
                }
            }
            Message::RemoveStorage(id) => self.ask_to_forget_storage(id, true),
            Message::StorageForgotten(id) => {
                if let Some(storage) = self.settings.storage(id) {
                    self.backup_kept(self.settings.remove_storage(id));
                    // What it held is not counted should it be added again:
                    // it may have been emptied meanwhile.
                    let name = storage.name();
                    let still = self.settings.storages().iter().any(|s| s.name() == name);
                    if !still && let Err(error) = kept::forget(&kept::drives_folder(), &name) {
                        self.log_line(&format!("{name}: {error}"));
                    }
                    if !still {
                        self.forget_covers(&name);
                    }
                    self.tally_wanted.set(true);
                }
            }
            Message::BackupPlaceChanged { address, bucket } => {
                let edited = self.edited_storage();
                if let Some(before) = edited {
                    self.backup.say_of_keys("");
                    self.backup_kept(self.settings.keep_storage(&Storage {
                        address,
                        bucket,
                        lacking: None,
                        ..before
                    }));
                    self.tally_wanted.set(true);
                }
            }
            Message::CheckStorage { id, again } => {
                if let Some(storage) = self.settings.storage(id) {
                    if self.backup.edited() == Some(id) {
                        self.backup.say_of_check(&tr("Asking the storage…"));
                    }
                    let root = self.library_root();
                    let expected = self.settings.albums_expected_in(&storage);
                    tasks::spawn_check_storage(self.sender.clone(), storage, expected, root, again);
                }
            }
            Message::StorageChecked {
                storage: of,
                held,
                again,
            } => {
                if self.backup.edited() == Some(of.id) {
                    self.backup.say_of_check(&held.told());
                } else if matches!(held, Checked::Failed(_)) {
                    self.log_line(&format!("{}: {}", of.name(), held.told()));
                }
                let now = self.settings.storage(of.id);
                if let Some(storage) = now.filter(|now| now.name() == of.name()) {
                    let lacking = match held {
                        Checked::AllBut(count) => Some(count),
                        Checked::Failed(_) => storage.lacking,
                        Checked::Nothing | Checked::NoAlbum => None,
                    };
                    self.backup_kept(self.settings.keep_storage(&Storage { lacking, ..storage }));
                    // A storage fills another when it can.
                    if again > 0 && !matches!(held, Checked::AllBut(0) | Checked::NoAlbum) {
                        let sender = self.sender.clone();
                        glib::timeout_add_local_once(STORAGES_LOOKED_AT_EVERY, move || {
                            let again = again - 1;
                            post(&sender, Message::CheckStorage { id: of.id, again });
                        });
                    }
                }
                self.tally_wanted.set(true);
            }
            Message::BackupKeysTyped { key_id, secret } => {
                if let Some(storage) = self.edited_storage() {
                    self.backup.say_of_keys(&tr("Asking the storage…"));
                    tasks::spawn_keep_backup_keys(self.sender.clone(), storage, key_id, secret);
                }
            }
            Message::TestBackup => {
                if let Some(storage) = self.storage_with_place() {
                    self.backup.say_of_keys(&tr("Asking the storage…"));
                    tasks::spawn_test_backup(self.sender.clone(), storage);
                }
            }
            Message::BackupPassphraseTyped(passphrase) => {
                if let Some(storage) = self.storage_with_place() {
                    self.backup.say_of_passphrase(&tr("Asking the storage…"));
                    tasks::spawn_keep_passphrase(self.sender.clone(), storage, passphrase);
                }
            }
            Message::BackupKeysSaved(id, saved) => {
                if let Some(storage) = self.settings.storage(id) {
                    self.backup_kept(self.settings.keep_storage(&Storage {
                        keys_saved: saved,
                        ..storage
                    }));
                }
            }
            Message::BackupPassphraseSaved(id, saved) => {
                if let Some(storage) = self.settings.storage(id) {
                    self.backup_kept(self.settings.keep_storage(&Storage {
                        passphrase_saved: saved,
                        ..storage
                    }));
                }
            }
            Message::BackupKeysSaid(id, said) => {
                // Another one may be shown by the time the answer comes.
                if self.backup.edited() == Some(id) {
                    self.backup.say_of_keys(&said);
                }
            }
            Message::BackupPassphraseSaid(id, said) => {
                if self.backup.edited() == Some(id) {
                    self.backup.say_of_passphrase(&said);
                }
            }
            Message::ForgetBackup => {
                if let Some(id) = self.backup.edited() {
                    self.ask_to_forget_storage(id, false);
                }
            }
            Message::AlbumsByDefault(by_default) => {
                if let Some(mut storage) = self.edited_storage() {
                    storage.sends.by_default = by_default;
                    self.storage_changed(storage);
                }
            }
            Message::AlbumBackup {
                storage,
                album,
                send,
            } => {
                if let Some(mut storage) = self.settings.storage(storage)
                    && storage.sends.said_of(album.as_deref()) != send
                {
                    storage.sends.say(album.as_deref(), send);
                    self.storage_changed(storage);
                    self.show_album_again(album.as_deref());
                }
            }
            Message::AlbumAsBefore(album) => self.show_album_again(album.as_deref()),
            Message::AlbumCopy { copy, album, said } => self.choose_for_copy(copy, album, said),
            Message::AlbumCopyAgreed { copy, album, said } => {
                self.say_to_copy(copy, SaidToCopy::Of(album, said));
            }
            Message::CopySeen { main, copy, seen } => {
                if self.library_root() == Some(main) {
                    match seen {
                        Ok(seen) => self.copies.change(&copy, |copy| copy.seen = Some(seen)),
                        Err(why) => self.say(&format!("{}: {why}", folder_name(&copy))),
                    }
                    self.show_copies_again();
                }
            }
            Message::CopyAtRest(copy) => {
                self.copies.running.borrow_mut().remove(&copy);
                self.show_copies_again();
                let seen = self.copies.find(&copy).and_then(|copy| copy.seen);
                let why = seen.and_then(|seen| seen.unfinished);
                // Stopping one is stopping them all.
                if why == Some(WhyUnfinished::Interrupted) {
                    self.copies_to_sync.borrow_mut().clear();
                }
                self.sync_next_copy();
            }
            Message::BackUpAlbum { storage, album } => {
                if let Some(mut of) = self.settings.storage(storage) {
                    // An album is backed up or it is not: what is sent now
                    // goes on being so.
                    if !of.sends.wants(Some(&album)) {
                        of.sends.say(Some(&album), Some(true));
                        self.storage_changed(of);
                    }
                    self.back_up(vec![(storage, Some(album))]);
                }
            }
            Message::AlbumsSummed { root, albums } => {
                if self.library_root().as_ref() == Some(&root) {
                    match albums {
                        Ok(Summed {
                            albums,
                            mut copies,
                            partial,
                        }) => {
                            let aside = self.settings.copies_aside();
                            for copy in &mut copies {
                                copy.used = !aside.contains(&copy.root);
                            }
                            self.copies.list.replace(copies);
                            self.summed.replace(Some(root));
                            self.albums_page.show(albums, partial);
                            self.copies_setup.show(&self.why_no_copy());
                            self.fill_album_backups();
                            if *self.state.borrow().history.current() == Place::Import {
                                self.ask_backups_of_new_album();
                            }
                            if self.weigh_backups() {
                                self.backup.show(&self.settings);
                                if *self.state.borrow().history.current() == Place::Home {
                                    self.fill_home();
                                }
                            }
                            self.remind();
                        }
                        Err(why) => self.say(&why),
                    }
                }
            }
            Message::StorageClassChosen(class) => {
                if let Some(storage) = self.edited_storage() {
                    self.backup_kept(self.settings.keep_storage(&Storage { class, ..storage }));
                }
            }
            Message::StoragePrice(price) => {
                if let Some(storage) = self.edited_storage() {
                    self.backup_kept(self.settings.keep_storage(&Storage { price, ..storage }));
                }
            }
            Message::BackUp(Some(id)) => self.back_up(vec![(id, None)]),
            Message::BackUp(None) => {
                let storages = self.settings.storages().into_iter();
                self.back_up(
                    storages
                        .filter(|storage| storage.receives && storage.is_ready())
                        .map(|storage| (storage.id, None))
                        .collect(),
                );
            }
            Message::ShowStorage(id) => {
                self.handle(Message::ShowBackupSettings);
                self.backup.edit(id, &self.settings);
            }
            Message::ShowBackupSettings => {
                self.handle(Message::Go(Place::Settings));
                self.settings_tabs
                    .set_visible_child_name(online_backup::TAB);
            }
            Message::Restore(id) => {
                let Some(storage) = self.settings.storage(id).filter(Storage::is_ready) else {
                    return;
                };
                if self.restoring.get() {
                    self.say(&tr(
                        "A restore is running already: see the Tasks, where that can be stopped",
                    ));
                    return;
                }
                let window = RestoreWindow::open(&self.window, &self.sender, &storage);
                self.restore_window.replace(Rc::downgrade(&window));
                self.handle(Message::LookAtList(id, None));
            }
            Message::LookAtList(id, list) => {
                if let Some(storage) = self.settings.storage(id) {
                    tasks::spawn_look_at_list(self.sender.clone(), storage, list);
                }
            }
            Message::ListLookedAt(id, looked) => {
                if let Some(window) = self.restore_window().filter(|window| window.storage == id) {
                    window.show(&self.sender, looked);
                }
            }
            Message::ChooseRestoreFolder => self.choose_folder(
                tr("Choose an empty folder for the photos"),
                Message::RestoreFolderChosen,
            ),
            Message::RestoreFolderChosen(folder) => {
                tasks::spawn_look_at_room(self.sender.clone(), folder);
            }
            Message::RestoreFolderSeen(folder, room) => {
                if let Some(window) = self.restore_window() {
                    window.show_room(&self.sender, &folder, room);
                }
            }
            Message::RestoreChosen {
                storage: id,
                list,
                folders,
                to,
            } => {
                let Some(storage) = self.settings.storage(id) else {
                    return;
                };
                self.restoring.set(true);
                let title = format!(
                    "{} — {} → {}",
                    tr("Restore"),
                    online_backup::called(&storage),
                    folder_name(&to)
                );
                let (task, cancel) = self.add_task(&title, None, true);
                self.log_line(&title);
                let sender = self.sender.clone();
                tasks::spawn_restore(sender, task, storage, list, folders, to, cancel);
            }
            Message::Restored(end) => {
                self.restoring.set(false);
                if let Some(end) = end.filter(|_| !self.state.borrow().stopping) {
                    restore_window::tell_end(&self.window, &self.sender, &end);
                }
            }
            Message::OnlineCovers(covers) => {
                let mut changed = false;
                for (name, covers) in covers {
                    if self.kept_covers(&name) != covers {
                        self.keep_covers(&name, &covers);
                        changed = true;
                    }
                }
                if changed && *self.state.borrow().history.current() == Place::Home {
                    self.fill_home();
                }
            }
            Message::BackedUp {
                storage: to,
                whole,
                stopped,
                failed,
            } => {
                let run = self.underway.running.take();
                if stopped {
                    self.backups_to_do.borrow_mut().clear();
                } else if !failed {
                    self.bell
                        .reminders
                        .borrow_mut()
                        .begin(&reminder_of_storage(&to), chrono::Local::now().date_naive());
                    self.remind();
                }
                // It may have been changed or removed meanwhile.
                let storage = self.settings.storage(to.id);
                if let Some(storage) = storage.filter(|now| now.name() == to.name()) {
                    let why = match (stopped, failed) {
                        (true, _) => Some(WhyUnfinished::Interrupted),
                        (false, true) => Some(WhyUnfinished::Failed),
                        (false, false) => None,
                    };
                    let album = run.and_then(|run| run.album);
                    let (last_backup, lacking) = match whole {
                        Some(whole) => (Some(whole), None),
                        None => (storage.last_backup.clone(), storage.lacking),
                    };
                    self.backup_kept(self.settings.keep_storage(&Storage {
                        last_backup,
                        lacking,
                        unfinished: why.map(|why| settings::Unfinished { why, album }),
                        ..storage
                    }));
                    // Those that receive nothing are filled by another one.
                    for other in self.settings.storages() {
                        if other.is_ready() && !other.receives {
                            let (id, again) = (other.id, STORAGES_LOOKS);
                            post(&self.sender, Message::CheckStorage { id, again });
                        }
                    }
                }
                // The 3-2-1 rule is counted again.
                self.tally_wanted.set(true);
                self.back_up_next();
                self.show_backups_again();
            }
            Message::ImmichAddressChanged(address) => {
                let before = self.settings.immich_address();
                if address != before {
                    self.forget_covers(&before);
                }
                if let Err(error) = self.settings.set_immich_address(&address) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.forget_immich();
            }
            Message::ImmichGlanced(held) => {
                // An answer to a question forgotten since is dropped.
                if self.immich_asked.get() {
                    if let Ok(held) = &held {
                        self.keep_covers(&self.settings.immich_address(), &immich_covers(held));
                    }
                    self.immich_held.replace(Some(held));
                    if *self.state.borrow().history.current() == Place::Home {
                        self.fill_home();
                    }
                }
            }
            Message::ImmichKeyTyped(key) => {
                tasks::spawn_keep_immich_key(self.sender.clone(), key);
            }
            Message::ImmichKeySaved(saved) => {
                show_immich_key(&self.immich_key, &self.forget_immich_key, saved);
                if !saved {
                    self.forget_covers(&self.settings.immich_address());
                }
                if let Err(error) = self.settings.set_immich_key_saved(saved) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.forget_immich();
            }
            Message::TestImmich => {
                let address = self.settings.immich_address();
                if address.is_empty() {
                    self.say_of_immich(&tr("Give the address of Immich first"));
                } else {
                    self.say_of_immich(&tr("Asking Immich…"));
                    tasks::spawn_test_immich(self.sender.clone(), address);
                }
            }
            Message::ImmichAlbums(albums) => {
                if let Some(window) = self.immich_window.borrow().upgrade() {
                    window.show_albums(albums);
                }
            }
            Message::ImmichSaid(said) => self.say_of_immich(&said),
            Message::DescribeAddressChanged(address) => {
                if let Err(error) = self.settings.set_describe_address(&address) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::ListDescribeModels => {
                tasks::spawn_list_models(self.sender.clone(), self.settings.describe_address())
            }
            Message::DescribeModelsListed { address, result } => {
                // The answer of an address since replaced is of no use.
                if address == self.settings.describe_address() {
                    self.show_models(result);
                }
            }
            Message::DescribeModelChosen(model) => {
                if let Err(error) = self.settings.set_describe_model(&model) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::AiChosen(ai) => {
                if let Err(error) = self.settings.set_ai(ai) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.arrange_ai();
                // Stopped, it leaves the queue when its turn comes again.
                if let Some(running) = &self.state.borrow().job
                    && !ai.does(running.job)
                {
                    running.stop.store(true, Ordering::Relaxed);
                }
            }
            Message::RawToImmichChosen(with_raw) => {
                if let Err(error) = self.settings.set_publish_with_raw(with_raw) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::RewriteTemperature(temperature) => {
                if let Err(error) = self.settings.set_rewrite_temperature(temperature) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::DescribeLanguageChosen(language) => {
                if let Err(error) = self.settings.set_describe_language(language) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::AtImportChosen(job, ticked) => {
                if let Err(error) = self.settings.set_at_import(job, ticked) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                for (box_of, of) in self.import.after.iter().zip(Job::ALL) {
                    if of == job {
                        box_of.set_active(ticked);
                    }
                }
            }
            Message::CompareLoaded {
                round,
                path,
                result,
            } => {
                if round == self.compare_round.get() {
                    match result {
                        Ok(photo) => self.compare.set_picture(&path, &photo),
                        Err(error) => self.say(&format!("{}: {error}", path.display())),
                    }
                }
            }
            Message::CompareChoose(index) => self.choose_compared(index),
            Message::CompareAlone(index) => {
                self.choose_compared(index);
                if let Some(path) = self.selected_file(OpenWith::Here) {
                    self.from_comparison.set(true);
                    self.state.borrow_mut().version = 0;
                    self.view_version(path);
                    self.window.fullscreen();
                }
            }
            Message::CloseCompare => self.close_compare(),
            Message::SelectNone => {
                self.photo_selection.unselect_all();
            }
            Message::KeywordsWritten => {
                self.fill_sidebar();
                self.sort_keywords();
            }
            Message::KeywordTreeChanged => self.fill_sidebar(),
            Message::MoveKeyword(word) => self.ask_where_keyword_goes(word),
            Message::KeywordMoved {
                word,
                branch,
                group,
            } => self.move_keyword(word, branch, &group),
            Message::KeywordsSorted { again } => {
                {
                    let mut state = self.state.borrow_mut();
                    state.sorting_keywords = false;
                    state.sorting_gave_up = !again;
                }
                if again {
                    self.sort_keywords();
                }
            }
            Message::Annotate { photos, change } => self.annotate(&photos, &change),
            Message::SetStars(stars) => {
                self.annotate_selected(|_| rangee_core::albums::Change {
                    stars: Some(stars),
                    ..Default::default()
                });
                self.show_compared();
                self.show_selection_tools();
                // Hidden there until then: from the first rating on, each is
                // seen, and that of every photo gone to.
                if self.window.is_fullscreen() {
                    self.viewer.add_css_class("rated");
                }
            }
            Message::ToggleLabel(label) => {
                self.annotate_selected(|said| rangee_core::albums::Change {
                    label: Some(label_after_toggle(said, label)),
                    ..Default::default()
                });
                self.show_compared();
                self.show_selection_tools();
            }
            Message::UnmarkAll => {
                if self.library_root().is_some() {
                    self.set_marks(&self.listed_rows(), false);
                }
            }
            Message::TrashMarked => {
                // Those shown, and no other: a marked photo that is hidden
                // is not in the number the button tells.
                let marked: Vec<(String, String)> = self
                    .listed_rows()
                    .iter()
                    .map(|row| row.borrow::<ListedPhoto>())
                    .filter(|listed| listed.photo.marked)
                    .map(|listed| (listed.photo.album.clone(), listed.photo.stem.clone()))
                    .collect();
                self.trash_photos(marked);
            }
            Message::TrashAllMarked => {
                let marked = self.of_library(Library::photos_marked);
                self.trash_photos(marked);
            }
            Message::UnmarkAllMarked => {
                let marked = self.of_library(Library::photos_marked);
                if let Some(root) = self.library_root() {
                    self.ask_trash(tasks::TrashJob::Unmark {
                        root,
                        by_folder: by_folder(marked),
                    });
                }
            }
            Message::RestoreAllTrashed => {
                let trash = self.of_library(Library::photos_in_trash);
                post(&self.sender, Message::RestoreTrashed(trash.photos));
            }
            Message::ShowAllTrashes => {
                let Some(root) = self.library_root() else {
                    return;
                };
                let trash = self.of_library(Library::photos_in_trash);
                let holding: HashSet<String> =
                    trash.photos.into_iter().map(|(folder, _)| folder).collect();
                let folders = self
                    .albums()
                    .into_iter()
                    .map(|album| album.target)
                    .filter(|target| holding.contains(&target.relative_path()))
                    .collect();
                self.show_trash(&folder_name(&root), folders);
            }
            Message::EmptyAllTrashes => {
                let trash = self.of_library(Library::photos_in_trash);
                if !trash.photos.is_empty() {
                    self.ask_to_empty(trash.photos.len(), trash.bytes, &self.window, || {
                        Message::EmptyAllTrashesConfirmed
                    });
                }
            }
            Message::EmptyAllTrashesConfirmed => {
                let trash = self.of_library(Library::photos_in_trash);
                let folders = by_folder(trash.photos)
                    .into_iter()
                    .map(|(folder, _)| folder);
                self.empty_trashes(folders.collect());
            }
            Message::ShowTrash(album) => {
                let here = self.state.borrow().history.current().clone();
                match (album, here) {
                    (Some(album), _) | (None, Place::Album(album)) => {
                        let title = named_album(&album)
                            .map_or_else(|| album.label(), |name| name.to_string());
                        self.show_trash(&title, self.folders_of(&album));
                    }
                    // Each folder has its own trash: those of all the
                    // folders under this one are shown together.
                    (None, Place::AlbumFolder(folder)) => self.show_trash(
                        &self.album_folder_title(&folder),
                        folders_under(&self.albums(), &folder),
                    ),
                    _ => {}
                }
            }
            Message::RestoreTrashed(photos) => {
                let mut by_folder: Vec<(String, Vec<String>)> = Vec::new();
                for (folder, stem) in photos {
                    match by_folder.iter_mut().find(|(known, _)| *known == folder) {
                        Some((_, stems)) => stems.push(stem),
                        None => by_folder.push((folder, vec![stem])),
                    }
                }
                let Some(root) = self.library_root() else {
                    return;
                };
                if by_folder.is_empty() || self.busy_with_a_task() {
                    return;
                }
                let count: usize = by_folder.iter().map(|(_, stems)| stems.len()).sum();
                let title = format!(
                    "{} — {count} {}",
                    tr("Restore from the trash"),
                    ngettext("photo", "photos", count as u32)
                );
                let (task, _) = self.add_task(&title, None, false);
                self.ask_trash(tasks::TrashJob::Restore {
                    task,
                    root,
                    by_folder,
                });
            }
            Message::EmptyTrash => {
                let Some(trash) = self.trash_window.borrow().clone() else {
                    return;
                };
                let (photos, bytes) = trash.held();
                self.ask_to_empty(photos, bytes, trash.window(), || {
                    Message::EmptyTrashConfirmed
                });
            }
            Message::EmptyTrashConfirmed => {
                let Some(trash) = self.trash_window.borrow().clone() else {
                    return;
                };
                self.empty_trashes(
                    trash
                        .folders
                        .iter()
                        .map(AlbumTarget::relative_path)
                        .collect(),
                );
            }
            Message::ShowPhotoFiles => {
                let files = self.files_of_selected_photo();
                if files.is_empty() {
                    self.say(&tr("No photo selected"));
                }
                // The raw file is in a folder of its own: each file is shown
                // where it is.
                for file in files {
                    let sender = self.sender.clone();
                    let shown = file.clone();
                    gtk::FileLauncher::new(Some(&gio::File::for_path(&file)))
                        .open_containing_folder(
                            Some(&self.window),
                            gio::Cancellable::NONE,
                            move |result| {
                                if let Err(error) = result {
                                    post(
                                        &sender,
                                        Message::Notice(format!("{}: {error}", shown.display())),
                                    );
                                }
                            },
                        );
                }
            }
            Message::OpenAlbumFolder(album) => {
                let folder = match &self.state.borrow().library {
                    Some(library) => library.album_dir(&album),
                    None => return,
                };
                let sender = self.sender.clone();
                let shown = folder.clone();
                gtk::FileLauncher::new(Some(&gio::File::for_path(&folder))).launch(
                    Some(&self.window),
                    gio::Cancellable::NONE,
                    move |result| {
                        if let Err(error) = result {
                            post(
                                &sender,
                                Message::Notice(format!("{}: {error}", shown.display())),
                            );
                        }
                    },
                );
            }
            Message::NewAlbum => self.ask_album_name(
                &tr("New album"),
                &tr("The album is filed under the current month."),
                "",
                &tr("Create"),
                Message::NewAlbumNamed,
            ),
            Message::NewAlbumNamed(name) => {
                use chrono::Datelike;
                let today = chrono::Local::now().date_naive();
                self.change_albums(None, |library| {
                    let album = library.create_album(today.year(), today.month(), &name)?;
                    Ok((
                        format!("{} {name}", tr("Album created:")),
                        Some(Place::Album(album)),
                    ))
                });
            }
            Message::RenameAlbum(album) => {
                if let Some(name) = named_album(&album) {
                    let renamed = album.clone();
                    self.ask_album_name(
                        &format!("{} “{name}”", tr("Rename the album")),
                        &tr("Its folder on the drive is renamed; its photos are not touched."),
                        name,
                        &tr("Rename"),
                        move |name| Message::AlbumRenamed {
                            album: renamed.clone(),
                            name,
                        },
                    );
                }
            }
            Message::AlbumRenamed { album, name } => {
                if let Some(old) = album.name() {
                    self.change_albums(Some(&album), |library| {
                        let renamed = library.rename_album(old, &name)?;
                        let copies = self.copies.list.borrow();
                        let there = copies.iter().filter(|copy| copy.connected);
                        tasks::spawn_rename_on_copies(
                            self.sender.clone(),
                            there.map(|copy| copy.root.clone()).collect(),
                            old.to_string(),
                            name.clone(),
                        );
                        if let Err(error) = self.settings.rename_album_sent(old, &name) {
                            self.log_line(&format!(
                                "{}: {error}",
                                tr("Could not save the settings")
                            ));
                        }
                        Ok((
                            format!("{} {old} → {name}", tr("Album renamed:")),
                            Some(match &renamed[..] {
                                [only] => Place::Album(only.clone()),
                                // All its folders: the page of the album.
                                folders => folders
                                    .first()
                                    .and_then(AlbumTarget::album_root)
                                    .map_or(Place::Home, Place::AlbumFolder),
                            }),
                        ))
                    });
                }
            }
            Message::DeleteAlbum(album) => self.confirm_album_deletion(album),
            Message::AlbumDeletionConfirmed(album) => {
                if let Some(name) = album.name() {
                    self.change_albums(Some(&album), |library| {
                        let trashed = library.trash_album(name, &rangee_core::now_utc())?;
                        Ok((
                            format!(
                                "{} {name}. {} {}",
                                tr("Album deleted:"),
                                tr("It is in the trash of the drive:"),
                                trashed.display()
                            ),
                            Some(Place::Home),
                        ))
                    });
                }
            }
            Message::GoToPhoto(index) => {
                // The page may have changed since the picture was shown.
                let mut photos =
                    (0..self.photos.n_items()).filter(|place| holds_photo(&self.photos, *place));
                if let Some(place) = photos.nth(index as usize) {
                    let how = gtk::ListScrollFlags::SELECT | gtk::ListScrollFlags::FOCUS;
                    self.photo_grid.scroll_to(place, how, None);
                }
            }
            Message::MoveToAlbum => self.ask_which_album(),
            Message::AlbumChosen { album, photos } => {
                let label = album.clone().unwrap_or_else(|| tr("the folders by day"));
                self.move_photos(album, label, photos);
            }
            Message::PhotosDropped { onto, photos } => {
                self.move_photos(onto.name().map(str::to_string), onto.label(), photos)
            }
            Message::PhotosMoved(moved) => {
                self.undo_button.set_visible(true);
                self.state.borrow_mut().moved = Some(moved);
            }
            Message::UndoMove => {
                if self.busy_with_a_task() {
                    return;
                }
                let Some(moved) = self.state.borrow_mut().moved.take() else {
                    return;
                };
                self.undo_button.set_visible(false);
                let (task, _) = self.add_task(&tr("Put the photos back"), None, false);
                tasks::spawn_move_back(self.sender.clone(), task, moved);
            }
            Message::FilesDroppedHere(files) => {
                let here = self.state.borrow().history.current().clone();
                match here {
                    Place::Album(album) if named_album(&album).is_some() => {
                        self.files_dropped(&album, files)
                    }
                    Place::AlbumFolder(folder) => {
                        if let Some(album) = self.album_under(&folder) {
                            self.files_dropped(&album, files)
                        }
                    }
                    _ => self.say(&tr(
                        "Files can be dropped on an album only: open one, or drop them on an album of the left panel.",
                    )),
                }
            }
            Message::FilesDropped { album, files } => self.files_dropped(&album, files),
            Message::DroppedRead { root, result } => match result {
                // Dropped files come from anywhere: nothing is deleted
                // there, and there is no source drive to read again.
                Ok(batches) => self.launch_import(root, None, batches, false),
                Err(error) => self.say(&format!("{}: {error}", tr("Import not started"))),
            },
            Message::CopyImage => {
                // The version shown by the viewer, which may be an export.
                let viewed = match self.viewer_shown() {
                    true => self.state.borrow().viewing.clone(),
                    false => None,
                };
                let mut files = self.selected_files();
                match (viewed, files.len()) {
                    (None, 0) => self.say(&tr("No photo selected")),
                    (None, 2..) => {
                        self.say(&tr("Select one photo only: a clipboard holds one image"))
                    }
                    (viewed, _) => {
                        let path = viewed.unwrap_or_else(|| files.remove(0));
                        self.say(&tr("Copying the image…"));
                        let copy = self.settings.copy_as();
                        tasks::spawn_copy_image(self.sender.clone(), path, copy);
                    }
                }
            }
            Message::CopyFiles => {
                let files: Vec<gio::File> = self
                    .selected_files()
                    .iter()
                    .map(gio::File::for_path)
                    .collect();
                if files.is_empty() {
                    self.say(&tr("No photo selected"));
                    return;
                }
                let list = gdk::FileList::from_array(&files);
                let content = gdk::ContentProvider::for_value(&list.to_value());
                match self.window.clipboard().set_content(Some(&content)) {
                    Ok(()) => self.say(&format!("{} {}", files.len(), tr("files copied"))),
                    Err(error) => self.say(&format!("{}: {error}", tr("Could not copy"))),
                }
            }
            Message::ImageToCopy { path, result } => {
                let jpeg = match result {
                    Ok(Some(jpeg)) => glib::Bytes::from_owned(jpeg),
                    Ok(None) => {
                        self.say(&format!("{}: {}", path.display(), tr("no picture to copy")));
                        return;
                    }
                    Err(error) => return self.say(&error),
                };
                let weight = glib::format_size(jpeg.len() as u64);
                // The JPEG as it was made, then the same image for the
                // programs that ask for another format, PNG most often.
                let copied = gdk::Texture::from_bytes(&jpeg).and_then(|image| {
                    let content = gdk::ContentProvider::new_union(&[
                        gdk::ContentProvider::for_bytes("image/jpeg", &jpeg),
                        gdk::ContentProvider::for_value(&image.to_value()),
                    ]);
                    self.window
                        .clipboard()
                        .set_content(Some(&content))
                        .map(|()| (image.width(), image.height()))
                        .map_err(|error| glib::Error::new(gio::IOErrorEnum::Failed, &error.message))
                });
                match copied {
                    Ok((width, height)) => self.say(&format!(
                        "{} — {width} × {height}, {weight}",
                        tr("Image copied")
                    )),
                    Err(error) => self.say(&format!("{}: {error}", tr("Could not copy"))),
                }
            }
            Message::CopyAsChosen(copy) => {
                if let Err(error) = self.settings.set_copy_as(&copy) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.weigh_copies();
            }
            Message::CopyWeighed { round, mean } => {
                if round == self.weighing.load(Ordering::Relaxed) {
                    self.copy_weight.set_text(&match mean {
                        Some((mean, photos)) => copy_weight_text(mean, photos),
                        None => tr("The drive has no photo yet to tell what an image weighs."),
                    });
                }
            }
            Message::PhotoLoaded { path, result } => {
                // Only the photo still wanted is shown: an earlier one may
                // finish decoding after the user moved on.
                if self.state.borrow().viewing.as_ref() == Some(&path) {
                    self.viewer_reading.set_visible(false);
                    match result {
                        Ok(photo) => self.picture.set_paintable(Some(&photo)),
                        Err(error) => self.say(&format!("{}: {error}", path.display())),
                    }
                }
            }
            Message::ActivatePhoto => self.open_photo(self.settings.default_action()),
            Message::ProgramChosen(action, id) => {
                if let Err(error) = self.settings.set_program(action, &id) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::DefaultActionChosen(action) => {
                if let Err(error) = self.settings.set_default_action(action) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::RebuildMaster => self.start_sync(true),
            Message::AskReset => {
                let working = {
                    let state = self.state.borrow();
                    state.job.is_some() || state.tasks.values().any(|task| !task.finished)
                };
                if working {
                    self.say(&tr(
                        "rangée cannot be reset while a task is running: stop it, or wait for it to finish.",
                    ));
                } else {
                    reset::ask(&self.window, &self.sender);
                }
            }
            Message::Reset => {
                // Nothing is to be started, nor kept again, meanwhile.
                self.window.set_sensitive(false);
                tasks::spawn_forget_keys(self.sender.clone());
            }
            Message::KeysForgotten(Ok(())) => {
                self.resetting.set(true);
                post(&self.sender, Message::QuitNow);
            }
            Message::KeysForgotten(Err(error)) => {
                self.window.set_sensitive(true);
                gtk::AlertDialog::builder()
                    .message(tr("rangée could not be reset"))
                    .detail(format!(
                        "{}\n\n{error}",
                        tr("The keyring did not let rangée erase the keys. Your settings are as they were.")
                    ))
                    .modal(true)
                    .build()
                    .show(Some(&self.window));
            }
            Message::About => {
                gtk::AboutDialog::builder()
                    .program_name("rangée")
                    .version(env!("CARGO_PKG_VERSION"))
                    .license_type(gtk::License::Gpl30)
                    .transient_for(&self.window)
                    .modal(true)
                    .build()
                    .present();
            }
            Message::Quit => {
                let running = {
                    let state = self.state.borrow();
                    state.tasks.values().filter(|task| !task.finished).count()
                        + usize::from(state.job.is_some())
                };
                // Asked again while the tasks are stopping: no more waiting.
                if running == 0 || self.state.borrow().stopping {
                    return post(&self.sender, Message::QuitNow);
                }
                let (stay, quit, resume) = (
                    tr("Do not quit"),
                    tr("Quit and stop the tasks"),
                    tr("Quit and resume at next launch"),
                );
                let dialog = gtk::AlertDialog::builder()
                    .message(ngettext(
                        "A task is still running",
                        "Tasks are still running",
                        running as u32,
                    ))
                    .detail(tr(
                        "Quitting stops it before it is done. Resumed, an import, a verification and the albums that wait to be worked on start again where they stopped, the next time their working drive is opened; stopped, they do not. See the Tasks panel at the bottom of the window.",
                    ))
                    .buttons([stay.as_str(), quit.as_str(), resume.as_str()])
                    .cancel_button(0)
                    .default_button(0)
                    .modal(true)
                    .build();
                let sender = self.sender.clone();
                dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |answer| {
                    if let Ok(chosen @ (1 | 2)) = answer {
                        post(
                            &sender,
                            Message::QuitStopping {
                                resume: chosen == 2,
                            },
                        );
                    }
                });
            }
            Message::QuitStopping { resume } => {
                if resume {
                    self.save_unfinished();
                } else if let Some(root) = self.library_root() {
                    // Stopped for good: the albums that wait on the drive
                    // would go on by themselves the next time.
                    let nothing = Queue::default();
                    if let Err(error) = queue::write(&root, &nothing) {
                        self.say(&error.to_string());
                    }
                    self.fill_queue(&nothing);
                }
                let mut state = self.state.borrow_mut();
                state.stopping = true;
                // Stopped rather than killed, so that no file is left half
                // written; the window closes when the last one has stopped.
                for task in state.tasks.values().filter(|task| !task.finished) {
                    task.stop.store(true, Ordering::Relaxed);
                    task.cancel.set_sensitive(false);
                }
                // It stays in the queue of the drive, and goes on the
                // next time.
                if let Some(job) = &state.job {
                    job.stop.store(true, Ordering::Relaxed);
                }
                let said = state.stopping_said.clone();
                drop(state);
                self.status
                    .set_text(&tr("Stopping the tasks before quitting…"));
                // Said in the middle of the window: the wait may last, and
                // nothing else shows that quitting was heard.
                let now = tr("Force quit now");
                let dialog = gtk::AlertDialog::builder()
                    .message(tr("Stopping the tasks before quitting…"))
                    .detail(tr(
                        "The file or the photo being worked on is finished first, so that nothing is left half written. rangée then quits by itself.",
                    ))
                    .buttons([now.as_str()])
                    .modal(true)
                    .build();
                let sender = self.sender.clone();
                dialog.choose(Some(&self.window), Some(&said), move |answer| {
                    if answer.is_ok() {
                        post(&sender, Message::QuitNow);
                    }
                });
            }
            Message::ResumeImport {
                root,
                source,
                card,
                delete_after,
                batches,
            } => {
                if batches.is_empty() {
                    self.say(&format!(
                        "{}: {}",
                        source.display(),
                        tr("nothing was left to import")
                    ));
                } else {
                    self.launch_import(
                        root,
                        Some(Source {
                            path: source,
                            card,
                            device: None,
                        }),
                        batches,
                        delete_after,
                    );
                }
            }
            Message::QuitNow => {
                // A phone or a camera cut off in the middle of an answer
                // stays stuck until it is plugged again: what is being read
                // is left to end, out of sight, before its link is closed.
                self.device_round.fetch_add(1, Ordering::Relaxed);
                let answering = {
                    let state = self.state.borrow();
                    !state.opening.is_empty()
                        || state
                            .phones
                            .iter()
                            .any(|phone| Arc::strong_count(&phone.device) > 1)
                };
                if answering {
                    self.window.set_visible(false);
                    let sender = self.sender.clone();
                    glib::timeout_add_local_once(Duration::from_millis(100), move || {
                        post(&sender, Message::QuitNow);
                    });
                    return;
                }
                self.bell.leave_desktop();
                self.state.borrow().stopping_said.cancel();
                self.state.borrow_mut().phones.clear();
                self.release_drive();
                self.quitting.set(true);
                if self.resetting.get() {
                    let failed = reset::erase(&reset::folders());
                    if !failed.is_empty() {
                        self.window.set_sensitive(true);
                        let window = self.window.clone();
                        gtk::AlertDialog::builder()
                            .message(tr("Some of it could not be erased"))
                            .detail(failed.join("\n"))
                            .buttons([tr("Quit").as_str()])
                            .modal(true)
                            .build()
                            .choose(Some(&self.window), gio::Cancellable::NONE, move |_| {
                                window.close();
                            });
                        return;
                    }
                }
                self.window.close();
            }
            Message::ColoursChanged => {
                // The animated logo keeps the colour it started with.
                self.state.borrow().logo_playing.replace(None);
                if *self.state.borrow().history.current() == Place::Home {
                    self.fill_home();
                }
                if let Some(manual) = self.manual.get() {
                    manual.show(self.settings.manual_language());
                }
            }
            Message::ThemeChosen(index) => {
                let theme = THEMES[index as usize];
                apply_theme(theme);
                if let Err(error) = self.settings.set_theme(theme) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::ButtonFaceChosen(index) => {
                let face = FACES[index as usize];
                button_face::choose(face, &self.window);
                if let Err(error) = self.settings.set_button_face(face) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::OtherXmpChosen(index) => {
                let rule = crate::settings::OTHER_XMP_RULES[index as usize];
                if let Err(error) = self.settings.set_other_xmp(rule) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::LanguageChosen(index) => {
                if let Err(error) = self.settings.set_language(LANGUAGES[index as usize]) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::ManualLanguageChosen(index) => {
                let language = LANGUAGES[index as usize];
                if let Err(error) = self.settings.set_manual_language(language) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                if let Some(manual) = self.manual.get() {
                    manual.show(language);
                }
            }
            Message::OpenLink(link) => {
                let sender = self.sender.clone();
                gtk::UriLauncher::new(&link).launch(
                    Some(&self.window),
                    gio::Cancellable::NONE,
                    move |result| {
                        if let Err(error) = result {
                            post(&sender, Message::Notice(format!("{link}: {error}")));
                        }
                    },
                );
            }
            Message::DeleteDefaultChanged(value) => {
                if let Err(error) = self.settings.set_delete_from_card_default(value) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::Log(line) => self.log_line(&line),
            Message::Notice(line) => self.say(&line),
            Message::Progress {
                task,
                fraction,
                text,
            } => {
                if let Some(widgets) = self.state.borrow().tasks.get(&task) {
                    widgets.bar.set_fraction(fraction);
                    widgets.status.set_text(&text);
                }
            }
            Message::AlbumNameTyped => {
                self.suggest_albums();
                self.ask_backups_of_new_album();
            }
            Message::UnassignAlbum(line) => {
                if let Some(line) = self.state.borrow().import_lines.get(line) {
                    line.album.set_text("");
                    line.album_tag.set_visible(false);
                }
                self.selection_changed();
            }
            Message::SelectStroke { begins_at, down } => {
                let mut state = self.state.borrow_mut();
                if let Some(across) = begins_at {
                    // The line pressed is ticked or unticked, and the lines
                    // dragged over then follow it. A press on the box itself
                    // is the box's own business, and one on the album tag is
                    // for its cross.
                    state.stroke_ticks = line_at(&state, down).and_then(|line| {
                        let on_its_own = [
                            line.check.upcast_ref::<gtk::Widget>(),
                            line.album_tag.upcast_ref(),
                        ]
                        .into_iter()
                        .filter_map(|cell| cell.compute_bounds(&state.import_table))
                        .any(|bounds| {
                            let left = f64::from(bounds.x());
                            (left..left + f64::from(bounds.width())).contains(&across)
                        });
                        (!on_its_own).then(|| !line.check.is_active())
                    });
                }
                let ticked = state.stroke_ticks.and_then(|ticks| {
                    line_at(&state, down).map(|line| (line.check.clone(), ticks))
                });
                drop(state);
                if let Some((check, ticks)) = ticked {
                    check.set_active(ticks);
                }
            }
            Message::MapPicture {
                round,
                photo,
                preview,
            } => {
                if let Some(map) = &self.map {
                    match cover(&preview) {
                        Ok(picture) => map.show_picture(round, photo, picture),
                        Err(error) => self.log_line(&error.to_string()),
                    }
                }
            }
            Message::PreviewRoom(room) => {
                let mut state = self.state.borrow_mut();
                state.preview_room = room;
                for line in &state.import_lines {
                    Self::fit_previews(&line.previews, room);
                }
            }
            Message::PaintAlbum(down) => {
                let state = self.state.borrow();
                let name = self.import.brush_name.text().trim().to_string();
                let under_brush = line_at(&state, down);
                // A drag repeats the same line many times: write it once.
                if let Some(line) = under_brush
                    && line.album.text() != name
                {
                    line.album.set_text(&name);
                    line.album_tag.set_visible(true);
                    drop(state);
                    self.selection_changed();
                }
            }
            Message::TaskClock => {
                let now = chrono::Local::now().naive_local();
                if let Some(job) = &self.state.borrow().job
                    && let Some(shown) = &job.shown
                {
                    shown.times.set_text(&task_times(
                        job.started.elapsed(),
                        Some(job.fraction()),
                        now,
                    ));
                }
                for widgets in self.state.borrow().tasks.values() {
                    if !widgets.finished {
                        widgets.times.set_text(&task_times(
                            widgets.started.elapsed(),
                            Some(widgets.bar.fraction()),
                            now,
                        ));
                    }
                }
            }
            Message::ClearTasks => {
                // A running task stays: it could no longer be followed or stopped.
                self.state.borrow_mut().tasks.retain(|_, widgets| {
                    if widgets.finished {
                        self.tasks.remove(&widgets.row);
                    }
                    !widgets.finished
                });
            }
            Message::ClearLog => self.log.set_text(""),
            Message::Finished {
                task,
                summary,
                failed,
            } => {
                let mut worth_telling = None;
                if let Some(widgets) = self.state.borrow_mut().tasks.get_mut(&task) {
                    widgets.finished = true;
                    worth_telling = bell::worth_telling(
                        widgets.stop.load(Ordering::Relaxed),
                        failed,
                        widgets.by_itself,
                        widgets.started.elapsed(),
                    )
                    .map(|kind| (kind, widgets.title.clone(), widgets.about.clone()));
                    // Grey once done; a task that met trouble keeps the
                    // accent colour, and its last words take it too.
                    if failed {
                        self.play(Sound::Error);
                        widgets.status.remove_css_class("dim-label");
                        widgets.row.add_css_class("task-failed");
                    } else {
                        widgets.row.add_css_class("task-done");
                    }
                    widgets.times.set_text(&task_times(
                        widgets.started.elapsed(),
                        None,
                        chrono::Local::now().naive_local(),
                    ));
                    widgets.bar.set_fraction(1.0);
                    widgets.status.set_text(&summary);
                    widgets.cancel.set_sensitive(false);
                    if let Some(check) = &widgets.delete_check {
                        check.set_sensitive(false);
                    }
                }
                self.status.set_text(&summary);
                if let Some((kind, title, about)) = worth_telling {
                    self.tell(kind, title, summary, about);
                }
                self.quit_if_stopped();
            }
            Message::Scanned { source, result } => self.scanned(source, result),
            Message::Plugged(Ok(found)) => self.devices_found(found),
            Message::Plugged(Err(error)) => self.say(&format!(
                "{}: {error}",
                tr("Could not look for phones and cameras plugged by USB")
            )),
            Message::DeviceOpened { plugged, result } => {
                self.state
                    .borrow_mut()
                    .opening
                    .retain(|opening| *opening != plugged);
                match result {
                    Ok(opened) => {
                        // Listed at once: the home page shows its latest
                        // photos, and the Import page finds it read.
                        tasks::spawn_list_device(
                            self.sender.clone(),
                            plugged.clone(),
                            opened.device.clone(),
                        );
                        self.state.borrow_mut().phones.push(Phone {
                            plugged,
                            device: opened.device,
                            who: opened.who,
                            folders: None,
                            groups: Vec::new(),
                            syncing: Rc::default(),
                            folded: HashSet::new(),
                            listing: true,
                            covers: Vec::new(),
                            read: HashMap::new(),
                        });
                        self.fill_sources(None);
                        self.show_current();
                    }
                    Err(error) => self.say(&format!(
                        "{} ({}): {error}",
                        tr("A phone or a camera plugged by USB did not answer"),
                        plugged.model
                    )),
                }
            }
            Message::DeviceListed { plugged, result } => self.device_listed(plugged, result),
            Message::DeviceFoldersChanged => {
                if let Some(plugged) = self.chosen_device() {
                    let state = self.state.borrow();
                    if let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged)
                    {
                        phone.sync_groups();
                        state.folder_summary.set_text(&phone.ticked_said());
                    }
                }
                self.read_device_days();
            }
            Message::TickFolders(tick) => {
                if let Some(plugged) = self.chosen_device() {
                    let state = self.state.borrow();
                    if let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged)
                        && let Some(folders) = &phone.folders
                    {
                        // One reading for them all, not one a box.
                        phone.syncing.set(true);
                        for (_, check) in folders {
                            check.set_active(tick.of(check.is_active()));
                        }
                        phone.syncing.set(false);
                    }
                }
                post(&self.sender, Message::DeviceFoldersChanged);
            }
            Message::TickLines(tick) => {
                let checks: Vec<gtk::CheckButton> = self
                    .state
                    .borrow()
                    .import_lines
                    .iter()
                    .map(|line| line.check.clone())
                    .collect();
                for check in checks {
                    check.set_active(tick.of(check.is_active()));
                }
            }
            Message::FolderFolded(path) => {
                if let Some(plugged) = self.chosen_device()
                    && let Some(phone) = self
                        .state
                        .borrow_mut()
                        .phones
                        .iter_mut()
                        .find(|phone| phone.plugged == plugged)
                    && !phone.folded.remove(&path)
                {
                    phone.folded.insert(path);
                }
                self.show_device_folders();
            }
            Message::FolderViewChosen(view) => {
                self.state.borrow_mut().folder_view = view;
                self.show_device_folders();
            }
            Message::DeviceReading { round, done, total } => {
                if round == self.device_round.load(Ordering::Relaxed) {
                    self.state.borrow().reading.tell(
                        &tr("Reading when and where each file was taken:"),
                        done,
                        total,
                    );
                }
            }
            Message::Scanning {
                source,
                done,
                total,
            } => {
                let state = self.state.borrow();
                if state.scanned.as_ref().map(|awaited| &awaited.path) == Some(&source) {
                    state.reading.tell(&tr("Reading the files:"), done, total);
                }
            }
            Message::DeviceRead {
                plugged,
                round,
                read,
                error,
            } => {
                if let Some(phone) = self
                    .state
                    .borrow_mut()
                    .phones
                    .iter_mut()
                    .find(|phone| phone.plugged == plugged)
                {
                    phone
                        .read
                        .extend(read.into_iter().map(|file| (file.path.clone(), file)));
                }
                if round != self.device_round.load(Ordering::Relaxed) {
                    return;
                }
                match error {
                    Some(error) => {
                        clear(&self.import.lines);
                        self.import.lines.append(&left_label(&error, Some("error")));
                        self.say(&error);
                    }
                    None => self.read_device_days(),
                }
            }
            Message::Glanced {
                root,
                round,
                result,
            } => {
                {
                    let mut state = self.state.borrow_mut();
                    if round != state.glance_round {
                        return;
                    }
                    // The pictures of a card are not kept: it is only shown
                    // while it is plugged.
                    if let Ok(glance) = &result
                        && glance.library.is_some()
                    {
                        self.keep_covers(&root.display().to_string(), &glance.covers);
                        self.tally_wanted.set(true);
                    }
                    state.glancing.remove(&root);
                    state.glances.insert(root, result);
                }
                self.remind();
                if *self.state.borrow().history.current() == Place::Home {
                    self.fill_home();
                }
            }
            Message::Tallied {
                question,
                tally,
                counts,
                to_back_up,
            } => {
                if question == self.tally_question.get() {
                    self.dashboard.show(&tally, counts.as_ref());
                    self.tally.replace(Some(tally));
                    self.tallied.replace(self.tally_asked_of.borrow().clone());
                    if self.underway.to_send.replace(to_back_up.clone()) != to_back_up {
                        self.backup.show(&self.settings);
                        if *self.state.borrow().history.current() == Place::Home {
                            self.fill_home();
                        }
                    }
                    self.remind();
                }
            }
            Message::WaitingSeen { question, waiting } => {
                if question == self.tally_question.get()
                    && *self.waiting.borrow() != Some(waiting.clone())
                {
                    self.waiting.replace(Some(waiting));
                    if *self.state.borrow().history.current() == Place::Home {
                        self.fill_home();
                    }
                }
            }
            Message::ShowSection(section) => self.show_section(section),
            Message::ShowRule => {
                let Some(details) = self.tally.borrow().as_ref().map(dashboard::rule_details)
                else {
                    return;
                };
                let dialog = adw::AlertDialog::new(Some(&tr("The 3-2-1 rule")), Some(&details));
                dialog.add_response("close", &tr("Close"));
                dialog.set_close_response("close");
                if self.library_root().is_some() {
                    dialog.add_response("copy", &tr("Make a synced copy…"));
                    dialog.set_response_appearance("copy", adw::ResponseAppearance::Suggested);
                    let sender = self.sender.clone();
                    dialog.connect_response(Some("copy"), move |_, _| {
                        post(&sender, Message::MakeCopy);
                    });
                }
                dialog.present(Some(&self.window));
            }
            Message::ShowRoom => {
                let Some(details) = self
                    .tally
                    .borrow()
                    .as_ref()
                    .map(|tally| dashboard::room_details(&tally.room))
                else {
                    return;
                };
                let dialog =
                    adw::AlertDialog::new(Some(&tr("The room of all your drives")), Some(&details));
                dialog.add_response("close", &tr("Close"));
                dialog.set_close_response("close");
                dialog.present(Some(&self.window));
            }
            Message::KeptElsewhere(root) => {
                let elsewhere = !self.settings.drives_elsewhere().contains(&root);
                if let Err(error) = self.settings.set_drive_elsewhere(&root, elsewhere) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.tally_wanted.set(true);
                self.show_current();
            }
            Message::InfoSectionFolded(key, folded) => {
                if let Err(error) = self.settings.set_info_section_folded(key, folded) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
            }
            Message::MakeCopy => {
                if self.library_root().is_some() {
                    self.choose_folder(
                        tr("Choose an empty folder for the copy"),
                        Message::CopyFolderChosen,
                    );
                } else {
                    self.say(&tr("Select the working drive first: a copy is made of it."));
                }
            }
            Message::CopyFolderChosen(there) => {
                let Some(here) = self.library_root() else {
                    return;
                };
                tasks::spawn_albums_to_hold(self.sender.clone(), here, there);
            }
            Message::AlbumsToHold {
                here,
                there,
                result,
            } => match result {
                Ok(to_hold) => {
                    let copy = folder_name(&there);
                    hold_window::ask_new(
                        &self.window,
                        &copy,
                        &to_hold,
                        &self.sender,
                        move |everything| Message::CopyAgreed {
                            here: here.clone(),
                            there: there.clone(),
                            everything,
                        },
                    );
                }
                Err(error) => self.say(&format!("{}: {error}", tr("Could not make the copy"))),
            },
            Message::CopyAgreed {
                here,
                there,
                everything,
            } => {
                // Another drive may be active since it was asked.
                if self.library_root().as_ref() != Some(&here) || self.busy_with_a_task() {
                    return;
                }
                let made = rangee_core::sync::start_copy(&here, &there).and_then(|_| {
                    // Nothing goes there until it is said.
                    match everything {
                        true => Ok(()),
                        false => KeptAlbums::default().write(&there),
                    }
                });
                if let Err(error) = made {
                    return self.say(&format!("{}: {error}", tr("Could not make the copy")));
                }
                if let Err(error) = self.settings.remember_copy(&there) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                if everything {
                    self.sync_copy(there, None);
                } else {
                    self.forget_glances();
                    self.handle(Message::Go(Place::Albums));
                    self.say(&tr(
                        "Say here which albums go to the copy, then sync it from the home page",
                    ));
                }
            }
            Message::EditCopy(copy) => self.copies_setup.edit(&copy, &self.why_no_copy()),
            Message::ShowCopy(copy) => {
                self.handle(Message::Go(Place::Settings));
                self.settings_tabs.set_visible_child_name(copies_setup::TAB);
                self.copies_setup.edit(&copy, &self.why_no_copy());
            }
            Message::CopyTicked(root, used) => {
                if let Err(error) = self.settings.set_copy_aside(&root, !used) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                self.copies.change(&root, |copy| copy.used = used);
                self.show_copies_again();
            }
            Message::CopyByDefault(copy, by_default) => {
                self.choose_by_default_for_copy(copy, by_default);
            }
            Message::CopyByDefaultAgreed {
                copy,
                by_default,
                keep,
            } => {
                let said = SaidToCopy::ByDefault {
                    copied: by_default,
                    keep,
                };
                self.say_to_copy(copy, said);
            }
            Message::CopiesAsBefore => self.show_copies_again(),
            Message::SyncCopies => {
                let ready = |copy: &LocalCopy| copy.answers() && self.copies.is_free(&copy.root);
                let copies = self.copies.used().into_iter().filter(ready);
                self.copies_to_sync
                    .replace(copies.map(|copy| copy.root).collect());
                self.sync_next_copy();
            }
            Message::StaysOnCopy { copy, stays } => {
                const SHOWN: usize = 12;
                let mut lines: Vec<String> = stays.iter().take(SHOWN).cloned().collect();
                if stays.len() > SHOWN {
                    lines.push(tr("The others are in the Log."));
                }
                let heading = tr("Not everything could leave the copy “{}”")
                    .replace("{}", &folder_name(&copy));
                let dialog = adw::AlertDialog::new(Some(&heading), Some(&lines.join("\n")));
                dialog.add_response("close", &tr("Close"));
                dialog.set_close_response("close");
                dialog.present(Some(&self.window));
            }
            Message::SyncCopy(there) => self.sync_copy(there, None),
            Message::CheckCopy(copy) => self.check_copy(copy),
            Message::CopyChecked(copy) => {
                self.copies.checked.borrow_mut().remove(&copy);
                self.show_copies_again();
            }
            Message::SyncThenSwitch(to) => {
                if let Some(from) = self.library_root() {
                    let then = Message::SyncedToSwitch {
                        from,
                        to: to.clone(),
                    };
                    self.sync_copy(to, Some(then));
                }
            }
            Message::SwitchNow(root) => self.switch_to(&root),
            // The switch that was pressed is put back.
            Message::SwitchDeclined => self.show_current(),
            Message::SyncedToSwitch { from, to } => {
                // Another drive may have been taken during the sync.
                if self.library_root() == Some(from) {
                    self.switch_to(&to);
                }
            }
            Message::BringFrom(there) => {
                let Some(here) = self.library_root() else {
                    return;
                };
                if self.used_elsewhere(
                    &there,
                    &tr("marked as in use by another computer; its photos are not brought"),
                ) {
                    return;
                }
                self.say(&format!(
                    "{} {}",
                    tr("Looking for what is new on"),
                    folder_name(&there)
                ));
                tasks::spawn_look_at_other(self.sender.clone(), here, there);
            }
            Message::OtherLookedAt {
                here,
                there,
                result,
            } => match result {
                Ok(albums) if albums.is_empty() => {
                    self.say(&format!("{} {}", folder_name(&there), tr("holds no photo")));
                }
                Ok(albums) => {
                    self.say("");
                    let sender = self.sender.clone();
                    let (from, to) = (folder_name(&there), folder_name(&here));
                    bring_window::ask(&self.window, &from, &to, albums, move |albums| {
                        post(
                            &sender,
                            Message::BringChosen {
                                here: here.clone(),
                                there: there.clone(),
                                albums,
                            },
                        );
                    });
                }
                Err(error) => self.say(&error),
            },
            Message::BringChosen {
                here,
                there,
                albums,
            } => self.launch_bring(here, there, albums),
            Message::AskTrashThere {
                photos,
                there,
                answer,
            } => {
                // Quitting does not wait for an answer: nothing is moved.
                if self.state.borrow().stopping {
                    return;
                }
                let (keep, trash) = (tr("Keep them there"), tr("Move to its trash"));
                let dialog = gtk::AlertDialog::builder()
                    .message(tr("Move the photos brought to the trash of “{}”?").replace("{}", &folder_name(&there)))
                    .detail(format!(
                        "{} {}",
                        ngettext(
                            "{} photo of these albums is on the active drive, with all that goes with it.",
                            "{} photos of these albums are on the active drive, with all that goes with them.",
                            photos as u32
                        )
                        .replace("{}", &photos.to_string()),
                        tr(
                            "Only these would move. They can be put back from that trash until you empty it."
                        ),
                    ))
                    .buttons([keep.as_str(), trash.as_str()])
                    .cancel_button(0)
                    .default_button(0)
                    .modal(true)
                    .build();
                dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |chosen| {
                    // The task that asked may be gone: nothing to tell then.
                    let _ = answer.send(chosen == Ok(1));
                });
            }
            Message::CountedToBring {
                root,
                round,
                result,
            } => {
                {
                    let mut state = self.state.borrow_mut();
                    if round != state.glance_round {
                        return;
                    }
                    state.comparing.remove(&root);
                    state.to_bring.insert(root, result);
                }
                if *self.state.borrow().history.current() == Place::Home {
                    self.fill_home();
                }
            }
            Message::EmptyForTrip(there) => {
                let Some(here) = self.library_root() else {
                    return;
                };
                if self.used_elsewhere(
                    &there,
                    &tr("marked as in use by another computer; it is not emptied"),
                ) {
                    return;
                }
                self.say(&format!(
                    "{} {}",
                    tr("Looking at the trash of"),
                    folder_name(&there)
                ));
                tasks::spawn_look_at_trashes(self.sender.clone(), here, there);
            }
            Message::TrashesLookedAt {
                here,
                there,
                result,
            } => match result {
                Ok((found, _)) if found.photos == 0 && found.staying.is_empty() => {
                    self.say(&tr(
                        "Its trash is empty. Bring its photos to the active drive first, then move them to its trash when asked.",
                    ));
                }
                Ok((found, kept)) => {
                    self.say("");
                    let sender = self.sender.clone();
                    let (from, to) = (folder_name(&there), folder_name(&here));
                    let bytes = found.bytes;
                    empty_window::ask(&self.window, &from, &to, &found, kept, move |thrown_away| {
                        post(
                            &sender,
                            Message::EmptyChosen {
                                here: here.clone(),
                                there: there.clone(),
                                thrown_away,
                                bytes,
                            },
                        );
                    });
                }
                Err(error) => self.say(&error),
            },
            Message::EmptyChosen {
                here,
                there,
                thrown_away,
                bytes,
            } => {
                let title = format!("{} — {}", tr("Empty the drive"), folder_name(&there));
                let (task, cancel) = self.add_task(&title, None, true);
                self.log_line(&title);
                tasks::spawn_empty_brought(
                    self.sender.clone(),
                    task,
                    here,
                    there,
                    thrown_away,
                    bytes,
                    cancel,
                );
            }
            Message::Compared {
                root,
                round,
                result,
            } => {
                {
                    let mut state = self.state.borrow_mut();
                    if round != state.glance_round {
                        return;
                    }
                    state.comparing.remove(&root);
                    state.differences.insert(root, result);
                }
                self.remind();
                if *self.state.borrow().history.current() == Place::Home {
                    self.fill_home();
                }
            }
            Message::LibraryChanged => {
                self.forget_glances();
                self.show_current();
                self.fill_trash_window();
                self.name_places();
                // After the first reading of a drive, when its albums are
                // known.
                if let Some(root) = self.library_root()
                    && self.state.borrow().thumbnails_checked.as_ref() != Some(&root)
                {
                    {
                        let mut state = self.state.borrow_mut();
                        state.thumbnails_checked = Some(root.clone());
                        state.sorting_gave_up = false;
                    }
                    tasks::spawn_thumbnail_check(self.sender.clone(), root);
                    // What waited on this drive when it was left goes on.
                    self.change_queue(|_| {});
                }
                // Those of before the tree, and those that came with other
                // photos.
                self.sort_keywords();
            }
            Message::JobProgress { done, total } => {
                if let Some(job) = &mut self.state.borrow_mut().job {
                    (job.done, job.total) = (done, total);
                    job.show();
                }
            }
            Message::JobEnded {
                root,
                album,
                job,
                result,
            } => self.job_ended(&root, &album, job, result),
            Message::AlbumWork(album, job, ask) => {
                // An album over several days is one folder per day.
                let folders = self
                    .albums()
                    .iter()
                    .filter(|known| album.name().is_some() && known.target.name() == album.name())
                    .map(|known| (known.target.relative_path(), None))
                    .collect();
                self.work_on(folders, job, ask);
            }
            Message::PhotosWork(job, ask) => {
                let photos = self.selected_photos();
                if photos.is_empty() {
                    self.say(&tr("Select photos first"));
                } else {
                    let folders = by_folder(photos)
                        .into_iter()
                        .map(|(folder, stems)| (folder, Some(stems)))
                        .collect();
                    self.work_on(folders, job, ask);
                }
            }
            Message::Erased {
                root,
                folders,
                job,
                redo,
                result,
            } => {
                match result {
                    Ok(()) => self.say(&format!("{}: {}", worked_out_name(job), tr("erased"))),
                    Err(error) => self.say(&error.to_string()),
                }
                if job == Job::People {
                    self.fill_sidebar();
                }
                post(&self.sender, Message::LibraryChanged);
                // The drive may have been left meanwhile.
                if redo && self.library_root().as_ref() == Some(&root) {
                    self.change_queue(|queue| {
                        for folder in &folders {
                            queue.ask(folder, &[job]);
                        }
                    });
                }
            }
            Message::Queue(ask) => self.change_queue(|queue| match &ask {
                QueueAsk::Pause(album, paused) => queue.set_paused(album, *paused),
                QueueAsk::Remove(album) => queue.remove(album),
                QueueAsk::Move(album, place) => queue.move_to(album, *place),
            }),
            Message::CamerasWanted { root, albums } => {
                // The drive may have been left meanwhile.
                if self.library_root().as_ref() == Some(&root) {
                    let (task, cancel) = self.add_task(&tr("Camera details"), None, false);
                    self.by_itself(task);
                    tasks::spawn_cameras(self.sender.clone(), task, root, albums, cancel);
                }
            }
            Message::LensLooksWanted { root, albums } => {
                // The drive may have been left meanwhile.
                if self.library_root().as_ref() == Some(&root)
                    && self.settings.ai().does(Job::People)
                {
                    self.change_queue(|queue| {
                        for album in &albums {
                            queue.ask(album, &[Job::People]);
                        }
                    });
                }
            }
            Message::LensesSaid { root, album } => {
                // The pictures were read with the ratio of the other lens.
                self.read_ahead.forget();
                if self.library_root().as_ref() == Some(&root) {
                    // The page is not filled anew: the photos stay selected.
                    *self.lens_check.borrow_mut() = self.read_lens_check();
                    self.show_lens_questions();
                    self.fill_sidebar();
                    self.fill_info();
                    post(&self.sender, Message::PicturesWanted(album));
                }
            }
            Message::NewLens(photos) => self.ask_new_lens(photos),
            Message::SayLens { photos, lens } => self.say_lens(&photos, lens),
            Message::ThumbnailsWanted {
                root,
                albums,
                photos,
            } => {
                // The drive may have been left meanwhile.
                if self.library_root().as_ref() == Some(&root) {
                    let title = format!("{} — {photos} {}", tr("Small pictures"), tr("photos"));
                    let (task, cancel) = self.add_task(&title, None, false);
                    self.by_itself(task);
                    tasks::spawn_thumbnails(self.sender.clone(), task, albums, photos, cancel);
                }
            }
            Message::PlacesNamed { gave_up } => {
                {
                    let mut state = self.state.borrow_mut();
                    state.naming_places = false;
                    state.naming_gave_up = gave_up;
                }
                self.show_current();
            }
            // What a phone holds is kept once read, and its lines only show
            // what is new.
            Message::SourceImported if self.chosen_device().is_none() => {
                self.forget_glances();
                self.show_what_was_imported();
                self.show_current();
            }
            Message::SourceChanged | Message::SourceImported => {
                self.forget_glances();
                self.scan_selected_source(true);
                self.show_current();
            }
        }
    }

    /// Shows a message in the status strip and keeps it in the log.
    fn say(&self, text: &str) {
        self.status.set_text(text);
        self.log_line(text);
    }

    /// Has the bell tell this, about the active drive.
    fn tell(&self, kind: bell::Kind, title: String, text: String, place: Place) {
        if !self.settings.tells(kind) {
            return;
        }
        let told = bell::Told {
            kind,
            when: chrono::Local::now().naive_local(),
            title,
            text,
            place,
            drive: self.library_root(),
            seen: false,
            reminds_of: None,
        };
        // A window of rangée in use shows the bell, or is close to it.
        let in_use = gtk::Window::list_toplevels()
            .iter()
            .filter_map(|window| window.downcast_ref::<gtk::Window>())
            .any(|window| window.is_active());
        let on_desktop = self.settings.on_desktop() && self.used.get() && !in_use;
        self.bell_kept(self.bell.tell(told, on_desktop));
    }

    /// Looks at what is known of the copies, the storages and the drives,
    /// and has the bell remind of what was left aside.
    fn remind(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        // Until the copies are known, theirs would pass for done.
        if self.summed.borrow().as_ref() != Some(&root) {
            return;
        }
        let albums = self.albums_page.photos();
        let state = self.state.borrow();
        let today = chrono::Local::now();
        let months = self.settings.late_after();
        let mut reminders = self.bell.reminders.borrow_mut();
        let mut now = Vec::new();
        let due = |kind, what: &str, title, text| {
            bell::Now::Due(bell::Told {
                kind,
                when: today.naive_local(),
                title,
                text,
                place: Place::Home,
                drive: None,
                seen: false,
                reminds_of: Some(what.to_string()),
            })
        };
        let today = today.date_naive();

        let copies = self.copies.used();
        if self.settings.tells(bell::Kind::Late) {
            let library = state
                .glances
                .get(&root)
                .and_then(|glance| glance.as_ref().ok())
                .and_then(|glance| glance.library.as_deref());
            let counted = self.tallied.borrow().as_ref() == Some(&root);
            // Another container fills those that receive nothing.
            for storage in self.settings.storages() {
                if !storage.is_ready() || !storage.receives {
                    continue;
                }
                let what = reminder_of_storage(&storage);
                let to_send = self.underway.to_send.borrow().get(&storage.id).copied();
                // Not counted when nothing was ever sent there: all of it is.
                let waiting = to_send.unwrap_or_else(|| {
                    let wanted = albums
                        .iter()
                        .filter(|(name, _)| storage.sends.wants(name.as_deref()));
                    wanted.map(|(_, photos)| photos).sum()
                });
                let found = match (counted && library.is_some()).then_some(waiting) {
                    None => bell::Now::Unknown,
                    Some(waiting) => {
                        // Of another library, it says nothing of this one.
                        let last = storage
                            .last_backup
                            .as_ref()
                            .filter(|(of, _)| Some(of.as_str()) == library)
                            .and_then(|(_, when)| local_time(when));
                        let done = last.as_deref().and_then(day_in);
                        match reminders.is_late(&what, waiting, done, today, months) {
                            false => bell::Now::Fine,
                            true => due(
                                bell::Kind::Late,
                                &what,
                                format!(
                                    "{} — {}",
                                    tr("Online backup"),
                                    online_backup::called(&storage)
                                ),
                                late_told(
                                    ngettext(
                                        "{} photo is waiting to be backed up.",
                                        "{} photos are waiting to be backed up.",
                                        waiting as u32,
                                    ),
                                    waiting,
                                    last.map(|when| format!("{} {when}.", tr("Last backup:"))),
                                ),
                            ),
                        }
                    }
                };
                now.push((what, found));
            }
            for copy in &copies {
                let what = format!("copy {}", copy.root.display());
                let compared = state
                    .differences
                    .get(&copy.root)
                    .and_then(|c| c.as_ref().ok());
                let found = match &copy.seen {
                    // When it was last synced is not known yet.
                    _ if copy.connected && compared.is_none() => bell::Now::Unknown,
                    Some(seen) => {
                        let waiting = match copy.connected {
                            true => seen.to_do().photos_lacking,
                            false => seen.lacks_of(&albums),
                        };
                        let last = compared
                            .and_then(|compared| compared.last_synced.as_deref())
                            .and_then(local_time);
                        let done = last.as_deref().and_then(day_in);
                        match reminders.is_late(&what, waiting, done, today, months) {
                            false => bell::Now::Fine,
                            true => due(
                                bell::Kind::Late,
                                &what,
                                format!("{} — {}", tr("Synced copy"), copy.called()),
                                late_told(
                                    ngettext(
                                        "{} photo is waiting to be copied there.",
                                        "{} photos are waiting to be copied there.",
                                        waiting as u32,
                                    ),
                                    waiting,
                                    last.map(|when| format!("{} {when}.", tr("Last synced:"))),
                                ),
                            ),
                        }
                    }
                    _ => bell::Now::Unknown,
                };
                now.push((what, found));
            }
        }

        if self.settings.tells(bell::Kind::Full) {
            for drive in std::iter::once(&root).chain(copies.iter().map(|copy| &copy.root)) {
                let what = format!("room {}", drive.display());
                let found = match state.glances.get(drive) {
                    Some(Ok(glance)) => {
                        let full = reminders::nearly_full(glance.total, glance.free);
                        match reminders.is_full(&what, full, today, months) {
                            false => bell::Now::Fine,
                            true => due(
                                bell::Kind::Full,
                                &what,
                                folder_name(drive),
                                tr("Only {} left for your photos.")
                                    .replace("{}", &glib::format_size(glance.free)),
                            ),
                        }
                    }
                    _ => bell::Now::Unknown,
                };
                now.push((what, found));
            }
        }
        drop((reminders, state));
        self.bell_kept(self.bell.remind(now));
    }

    fn bell_kept(&self, kept: std::io::Result<()>) {
        if let Err(error) = kept {
            self.say(&format!(
                "{}: {error}",
                tr("The messages could not be kept on this computer")
            ));
        }
    }

    /// Opens what a message of the bell is about.
    fn open_told(&self, place: usize) {
        let Some((told, earlier)) = self.bell.chosen(place) else {
            return;
        };
        if told.kind == bell::Kind::Trouble {
            if earlier {
                // The Log starts empty each time rangée is opened.
                self.log_line(&format!("{} — {}", told.title, told.text));
            }
            self.drawer_stack.set_visible_child_name("log");
            self.drawer.set_reveal_child(true);
            return;
        }
        match told.drive {
            Some(drive)
                if told.place != Place::Home && self.library_root().as_ref() != Some(&drive) =>
            {
                self.say(&format!(
                    "{} {}",
                    tr("Select this working drive first to open what the message is about:"),
                    folder_name(&drive)
                ));
            }
            _ => post(&self.sender, Message::Go(told.place)),
        }
    }

    fn log_line(&self, line: &str) {
        let time = chrono::Local::now().format("%H:%M:%S");
        self.log
            .insert(&mut self.log.end_iter(), &format!("{time}  {line}\n"));
    }

    /// Logs a failed query and carries on with nothing.
    fn checked<T: Default>(&self, result: rangee_core::Result<T>) -> T {
        result.unwrap_or_else(|error| {
            self.say(&error.to_string());
            T::default()
        })
    }

    fn library_root(&self) -> Option<PathBuf> {
        self.state
            .borrow()
            .library
            .as_ref()
            .map(|library| library.root().to_path_buf())
    }

    fn drive_name(&self) -> String {
        self.library_root()
            .and_then(|root| root.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| tr("No drive"))
    }

    /// A folder of photos under a folder of an album, told by its path.
    fn album_under(&self, folder: &str) -> Option<AlbumTarget> {
        folders_under(&self.albums(), folder).into_iter().next()
    }

    /// What to call the page of a folder of an album: the album, and for
    /// one of its years or months, which.
    fn album_folder_title(&self, folder: &str) -> String {
        let part = folder.rsplit('/').next().unwrap_or(folder);
        match self.album_under(folder) {
            Some(album) if album.album_root().as_deref() != Some(folder) => {
                format!("{} — {part}", album.name().unwrap_or_default())
            }
            Some(album) => album.name().unwrap_or(part).to_string(),
            None => part.to_string(),
        }
    }

    fn albums(&self) -> Vec<AlbumInfo> {
        let state = self.state.borrow();
        match &state.library {
            Some(library) => self.checked(library.albums()),
            None => Vec::new(),
        }
    }

    /// How far apart in time, at most, a photo may borrow the position of
    /// another.
    fn longest_borrow(&self) -> chrono::TimeDelta {
        chrono::TimeDelta::minutes(self.settings.borrow_minutes().into())
    }

    /// Records what the user decided about the positions the listed photos
    /// could borrow, and shows what is left.
    fn decide_position(self: &Rc<Self>, decision: Decision) {
        let rows: Vec<glib::BoxedAnyObject> = match decision {
            Decision::AcceptAll => (0..self.photos.n_items())
                .filter_map(|index| self.photos.item(index).and_downcast())
                .collect(),
            Decision::Accept | Decision::Refuse => selected_rows(&self.photo_selection),
        };
        let choices: Vec<(String, String, PositionChoice)> = rows
            .iter()
            .filter_map(|row| {
                let listed = row.borrow::<ListedPhoto>();
                let (position, _) = listed.offer.as_ref()?;
                let choice = match decision {
                    Decision::AcceptAll | Decision::Accept => PositionChoice::Borrow(*position),
                    Decision::Refuse => PositionChoice::Refuse,
                };
                Some((
                    listed.photo.album.clone(),
                    listed.photo.stem.clone(),
                    choice,
                ))
            })
            .collect();
        self.decide(&choices);
    }

    /// Asks, in a small window, where the selected photo was taken.
    fn ask_position(&self) {
        let Some(row) = selected_rows(&self.photo_selection).into_iter().next() else {
            return;
        };
        let (album, stem) = {
            let listed = row.borrow::<ListedPhoto>();
            (listed.photo.album.clone(), listed.photo.stem.clone())
        };
        let dialog = adw::AlertDialog::new(
            Some(&format!("{} — {stem}", tr("Set the position"))),
            Some(&format!(
                "{}\n\n{} {ATTRIBUTION}",
                tr(
                    "Type coordinates, such as 48.8822, 2.3372, or a place name, such as Pigalle, Paris."
                ),
                tr("A place name is sent to the place-name service to find where it is.")
            )),
        );
        let entry = gtk::Entry::new();
        entry.set_activates_default(true);
        dialog.set_extra_child(Some(&entry));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("set", &tr("Set the position"));
        entry.set_tooltip_text(Some(&tr("Coordinates, or the name of a place")));
        dialog.set_response_appearance("set", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("set"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("set"), move |_, _| {
            let text = entry.text().trim().to_string();
            if !text.is_empty() {
                post(
                    &sender,
                    Message::PositionTyped {
                        album: album.clone(),
                        stem: stem.clone(),
                        text,
                    },
                );
            }
        });
        dialog.present(Some(&self.window));
    }

    /// Records choices about where photos were taken, and shows the page
    /// again without the photos that left it.
    fn decide(self: &Rc<Self>, choices: &[(String, String, PositionChoice)]) {
        if choices.is_empty() {
            return;
        }
        let decided = match self.state.borrow_mut().library.as_mut() {
            Some(library) => library.decide_positions(choices),
            None => return,
        };
        if let Err(error) = decided {
            self.say(&error.to_string());
        }
        // The list loses the photos decided about: the selection stays
        // where it was, on the next one.
        let selected = first_selected(&self.photo_selection).unwrap_or(0);
        self.show_current();
        let next = match holds_photo(&self.photos, selected) {
            true => Some(selected),
            false => (self.photo_beside(selected, true))
                .or_else(|| self.photo_beside(selected.min(self.photos.n_items()), false)),
        };
        if let Some(next) = next {
            self.photo_selection.select_item(next, true);
        }
        self.name_places();
    }

    /// The language place names are asked and shown in.
    fn place_language(&self) -> String {
        interface_language()
    }

    fn photos_by_place(&self) -> Vec<(Whereabouts, u64)> {
        let state = self.state.borrow();
        match &state.library {
            Some(library) => self.checked(library.photos_by_place(&self.place_language())),
            None => Vec::new(),
        }
    }

    /// The set of faces the page shows, when it shows faces.
    fn faces_shown(&self) -> Option<FaceSet> {
        match self.state.borrow().history.current() {
            Place::Faces(set) => Some(set.clone()),
            _ => None,
        }
    }

    /// Asks, in a small window, which named person the faces of a set are:
    /// a person merged with another takes their name, and so do the faces
    /// of a group.
    fn ask_whom_to_merge_with(&self, set: FaceSet) {
        let others: Vec<String> = {
            let state = self.state.borrow();
            let Some(library) = state.library.as_ref() else {
                return;
            };
            self.checked(library.people())
                .named
                .into_iter()
                .map(|person| person.name)
                .filter(|name| FaceSet::Person(name.clone()) != set)
                .collect()
        };
        if others.is_empty() {
            self.say(&tr(
                "There is nobody else to merge with: name someone first",
            ));
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some(&format!(
                "{} “{}”",
                tr("Merge"),
                crate::place::face_set_label(&set)
            )),
            Some(&tr(
                "These faces become faces of the person chosen, under that person's name.",
            )),
        );
        let names: Vec<&str> = others.iter().map(String::as_str).collect();
        let choice = gtk::DropDown::from_strings(&names);
        dialog.set_extra_child(Some(&choice));
        choice.set_tooltip_text(Some(&tr("The person these faces are faces of")));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("accept", &tr("Merge"));
        dialog.set_response_appearance("accept", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("accept"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("accept"), move |_, _| {
            if let Some(name) = others.get(choice.selected() as usize) {
                post(
                    &sender,
                    Message::PeopleNamed {
                        set: set.clone(),
                        name: name.clone(),
                    },
                );
            }
        });
        dialog.present(Some(&self.window));
    }

    /// Every face of a set, as the drive knows them.
    fn faces_of(&self, set: &FaceSet) -> Vec<FaceKey> {
        let state = self.state.borrow();
        let Some(library) = state.library.as_ref() else {
            return Vec::new();
        };
        self.checked(library.faces_in(set))
            .into_iter()
            .map(|face| face.key)
            .collect()
    }

    fn selected_face_keys(&self) -> Vec<FaceKey> {
        self.faces_page
            .selected()
            .into_iter()
            .map(|face| face.key)
            .collect()
    }

    /// Marks the photos the selected faces were found in to be moved to
    /// the trash, as Delete does on a page of photos.
    fn mark_photos_of_faces(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        // Several faces may be of one photo.
        let mut photos: Vec<(String, String)> = self
            .selected_face_keys()
            .into_iter()
            .map(|(album, stem, _)| (album, stem))
            .collect();
        photos.sort_unstable();
        photos.dedup();
        if photos.is_empty() {
            self.say(&tr("Select a face first"));
            return;
        }
        let count = photos.len();
        for (folder, stems) in by_folder(photos) {
            self.ask_trash(tasks::TrashJob::Mark {
                root: root.clone(),
                folder,
                stems,
                marked: true,
            });
        }
        self.say(&format!(
            "{count} {}",
            tr("photos marked for the trash: “Move to trash”, on a page of photos, moves them")
        ));
    }

    /// Has what the user says of faces recorded, after what is being
    /// written to the drive; the window follows when it is.
    fn say_of_faces(&self, faces: Vec<FaceKey>, said: SaidOfFace, go: Option<Place>) {
        let Some(root) = self.library_root() else {
            return;
        };
        if !faces.is_empty() {
            let (task, _) = self.add_task(&people_task_title(Some(faces.len())), None, false);
            self.ask_trash(tasks::TrashJob::People {
                task,
                root,
                said: tasks::SaidOfPeople::Faces(faces, said),
                go,
            });
        }
    }

    /// Gives the name typed on the page of faces to the selected faces,
    /// or with none selected to all of them: a person is then renamed,
    /// and a group named whole.
    fn name_faces(&self) {
        let (Some(set), Some(root)) = (self.faces_shown(), self.library_root()) else {
            return;
        };
        let name = self.faces_page.name();
        if name.is_empty() {
            self.say(&tr("Type the name of the person first"));
            return;
        }
        let selected = self.selected_face_keys();
        let person = Place::Faces(FaceSet::Person(name.clone()));
        match (&set, selected.is_empty()) {
            (FaceSet::Person(old), true) if *old == name => {}
            (FaceSet::Person(old), true) => self.ask_trash(tasks::TrashJob::People {
                task: self.add_task(&people_task_title(None), None, false).0,
                root,
                said: tasks::SaidOfPeople::Renamed(old.clone(), name),
                go: Some(person),
            }),
            (_, true) => {
                let all = self
                    .faces_page
                    .all()
                    .into_iter()
                    .map(|face| face.key)
                    .collect();
                self.say_of_faces(all, SaidOfFace::Is(name), Some(person));
            }
            (_, false) => self.say_of_faces(selected, SaidOfFace::Is(name), None),
        }
    }

    /// Where the keywords of the drive stand; empty when that cannot be
    /// read, which is told.
    fn keyword_tree(&self) -> KeywordTree {
        self.library_root()
            .map(|root| self.checked(keyword_tree::read(&root)))
            .unwrap_or_default()
    }

    /// Sorts the keywords that never were, unless that is being done: those
    /// that come meanwhile are sorted after. The model that writes, unless it
    /// is turned off, is asked about those that have no place prepared.
    fn sort_keywords(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        let asking = self.settings.ai().writes() && !self.state.borrow().sorting_gave_up;
        let tree = self.keyword_tree();
        let words: Vec<String> = match &self.state.borrow().library {
            Some(library) => self.checked(library.keywords()),
            None => Vec::new(),
        }
        .into_iter()
        .map(|(word, _)| word)
        .filter(|word| tree.unsettled(word) || (asking && tree.position(word).is_none()))
        .collect();
        if words.is_empty() {
            return;
        }
        if std::mem::replace(&mut self.state.borrow_mut().sorting_keywords, true) {
            return;
        }
        let (task, cancel) = self.add_task(&tr("Sorting the keywords"), None, false);
        if !asking {
            self.by_itself(task);
        }
        let describer = asking.then(|| {
            rangee_core::describe::Describer::new(
                &self.settings.describe_address(),
                &self.settings.post_model(),
                self.settings.describe_language(),
            )
        });
        tasks::spawn_sort_keywords(self.sender.clone(), task, root, words, describer, cancel);
    }

    /// Puts a keyword elsewhere in the tree, for good: shown at once, then
    /// written in the XMP files of its photos behind.
    fn move_keyword(&self, word: String, branch: Branch, group: &str) {
        let Some(root) = self.library_root() else {
            return;
        };
        match keyword_tree::change(&root, |tree| tree.put(&word, branch, group, true)) {
            Ok(true) => {
                self.fill_sidebar();
                let photos = match &self.state.borrow().library {
                    Some(library) => self.checked(library.keywords()),
                    None => Vec::new(),
                }
                .into_iter()
                .find(|(other, _)| other.eq_ignore_ascii_case(&word))
                .map_or(0, |(_, photos)| photos);
                let task = (photos >= ANNOTATING_SHOWN_FROM as u64).then(|| {
                    let title = format!("{} — {word}", tr("Writing the XMP files"));
                    self.add_task(&title, None, false).0
                });
                self.ask_trash(tasks::TrashJob::KeywordMoved { task, root, word });
            }
            Ok(false) => {}
            Err(error) => self.say(&error.to_string()),
        }
    }

    /// Asks which branch and group a keyword goes to: one there is, or a
    /// new group typed.
    fn ask_where_keyword_goes(&self, word: String) {
        let tree = self.keyword_tree();
        let mut places: Vec<(Branch, String)> = Vec::new();
        for branch in Branch::ALL {
            let mut groups: Vec<&str> = branch
                .first_groups()
                .iter()
                .map(|(group, _)| *group)
                .collect();
            for group in tree.groups(branch) {
                if !groups.contains(&group) {
                    groups.push(group);
                }
            }
            places.extend(groups.into_iter().map(|group| (branch, group.to_string())));
        }
        let names: Vec<String> = places
            .iter()
            .map(|(branch, group)| match group.as_str() {
                "" => branch_name(*branch),
                _ => format!("{} › {}", branch_name(*branch), group_name(group)),
            })
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let dialog = adw::AlertDialog::new(
            Some(&format!(
                "{} “{}”",
                tr("Move the keyword"),
                keywords::shown(&word)
            )),
            Some(&tr(
                "It stays where you put it: the model never moves it again. The XMP files of its photos follow.",
            )),
        );
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let to = gtk::DropDown::from_strings(&names);
        to.set_enable_search(true);
        to.set_tooltip_text(Some(&tr(
            "The branch, or the group of a branch, it goes to",
        )));
        let (branch, group) = tree.place(&word);
        let now = places
            .iter()
            .position(|place| *place == (branch, group.to_string()));
        to.set_selected(now.unwrap_or(0) as u32);
        let made = gtk::Entry::new();
        made.set_placeholder_text(Some(&tr("New group in this branch, if you want one")));
        made.set_tooltip_text(Some(&tr(
            "A name typed here makes a group in the branch chosen above, and puts the keyword in it",
        )));
        made.set_activates_default(true);
        fields.append(&to);
        fields.append(&made);
        dialog.set_extra_child(Some(&fields));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("move", &tr("Move"));
        dialog.set_response_appearance("move", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("move"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("move"), move |_, _| {
            let Some((branch, group)) = places.get(to.selected() as usize).cloned() else {
                return;
            };
            let typed = made.text().trim().to_string();
            post(
                &sender,
                Message::KeywordMoved {
                    word: word.clone(),
                    branch,
                    group: if typed.is_empty() { group } else { typed },
                },
            );
        });
        dialog.present(Some(&self.window));
    }

    /// Works out all that is missing of these photos. A whole album waits
    /// its turn in the queue, which is kept on the drive and can be paused;
    /// a few photos are worked on at once, one task at a time.
    fn process(&self, photos: Vec<(String, String)>) {
        let Some(root) = self.library_root() else {
            return;
        };
        if photos.is_empty() {
            self.say(&tr("There is no photo here to analyse"));
            return;
        }
        let albums = self.albums();
        let (whole, some) = whole_albums(by_folder(photos), |folder| {
            albums
                .iter()
                .find(|album| album.target.relative_path() == folder)
                .map(|album| album.photos)
        });
        let ai = self.settings.ai();
        if !whole.is_empty() {
            let jobs: Vec<Job> = Job::ALL.into_iter().filter(|job| ai.does(*job)).collect();
            self.change_queue(|queue| {
                for album in &whole {
                    queue.ask(album, &jobs);
                    queue.set_paused(album, false);
                }
            });
        }
        if !some.is_empty() {
            let mut state = self.state.borrow_mut();
            if std::mem::replace(&mut state.processing, true) {
                state
                    .to_process
                    .extend(some.into_iter().flat_map(|(folder, stems)| {
                        stems.into_iter().map(move |stem| (folder.clone(), stem))
                    }));
                drop(state);
                self.say(&tr(
                    "These photos will be analysed after those being analysed now",
                ));
                return;
            }
            drop(state);
            let describer = ai.does(Job::Describe).then(|| {
                rangee_core::describe::Describer::new(
                    &self.settings.describe_address(),
                    &self.settings.describe_model(),
                    self.settings.describe_language(),
                )
                .sharing_between_alike(rangee_core::quality::USUAL_ALIKE_LIMIT)
            });
            let (task, cancel) = self.add_task(&tr("Analysing photos"), None, false);
            tasks::spawn_process(
                self.sender.clone(),
                task,
                root,
                some,
                ai.does(Job::People),
                describer,
                cancel,
            );
        }
    }

    /// Greys what needs the AI that is turned off.
    fn arrange_ai(&self) {
        let ai = self.settings.ai();
        for (job, control) in &self.needs_ai {
            control.set_sensitive(ai.does(*job));
        }
        for (job, action) in &self.actions_need_ai {
            action.set_enabled(ai.does(*job));
        }
        for (job, box_of) in Job::ALL.into_iter().zip(&self.import.after) {
            if job != Job::Measure {
                box_of.set_sensitive(ai.does(job));
                box_of.set_active(ai.does(job) && self.settings.at_import(job));
            }
        }
    }

    fn keep_pixelfed_account(&self, address: &str, name: &str) {
        if let Err(error) = self.settings.set_pixelfed_account(address, name) {
            self.say(&format!("{}: {error}", tr("Could not save the settings")));
        }
        self.pixelfed.show(address, name);
    }

    /// Has the text of the post of the window written out of what is said of
    /// its photos, at this temperature, and the captions translated when
    /// asked to. The window shows its texts as they are until then, and when
    /// no model answers.
    fn write_post(
        &self,
        window: &pixelfed::PostWindow,
        to_post: &ToPost,
        temperature: f64,
        translating: bool,
    ) {
        if to_post.told.is_empty() || !self.settings.ai().writes() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.writing.replace(stop.clone());
        let captions = self.settings.describe_language();
        let (_, translate_to) = self.settings.language_of_post_in(to_post.language.get());
        let model = rangee_core::describe::Describer::new(
            &self.settings.describe_address(),
            &self.settings.post_model(),
            translate_to.unwrap_or(captions),
        );
        window.wait_for_model(model.model());
        let to_translate = match translate_to {
            Some(_) if translating => window.captions(),
            _ => Vec::new(),
        };
        tasks::spawn_write_post(
            self.sender.clone(),
            model,
            to_post.album.clone(),
            to_post.told.clone(),
            temperature,
            to_translate,
            stop,
        );
    }

    /// Has another text written for the post, or all its texts in another
    /// language.
    fn write_post_again(&self, language: Option<&'static str>) {
        let (window, to_post) = (self.post_window.borrow(), self.to_post.borrow());
        let (Some(window), Some(to_post)) = (&*window, &*to_post) else {
            return;
        };
        let Some(language) = language else {
            let temperature = self.settings.rewrite_temperature();
            return self.write_post(window, to_post, temperature, false);
        };
        to_post.language.set(language);
        window.show_hashtags(&proposed_hashtags(&to_post.said, language));
        if self.settings.language_of_post_in(language).1.is_none() {
            window.show_captions();
        }
        self.write_post(window, to_post, 0.0, true);
    }

    /// Asks what goes in a post on Pixelfed with the selected photos.
    fn ask_what_to_post(self: &Rc<Self>) {
        let (address, name) = self.settings.pixelfed_account();
        if name.is_empty() {
            self.handle(Message::Go(Place::Settings));
            self.settings_tabs.set_visible_child_name(SHARING_TAB);
            self.pixelfed.ask_address();
            return;
        }
        let photos = self.selected_photos();
        let Some(root) = self.library_root().filter(|_| !photos.is_empty()) else {
            self.say(&tr("Select the photos to share"));
            return;
        };
        let photos = self.without_marked(photos);
        if photos.is_empty() {
            return;
        }
        if photos.len() > pixelfed::MOST_LISTED {
            self.say(
                &tr("A post holds a few photos: select {} at most")
                    .replace("{}", &pixelfed::MOST_LISTED.to_string()),
            );
            return;
        }
        let said = self.said_of(&photos);
        let already = {
            let published = self.published.borrow();
            photos
                .iter()
                .filter_map(|(folder, stem)| published.get(&(folder.clone(), stem.to_lowercase())))
                .filter(|places| {
                    places
                        .iter()
                        .any(|place| place.service == rangee_core::pixelfed::NAME)
                })
                .count()
        };
        let (language, _) = self.settings.language_of_post();
        let folders: Vec<AlbumTarget> = photos
            .iter()
            .filter_map(|(folder, _)| AlbumTarget::from_relative_path(folder))
            .collect();
        let told: Vec<String> = said
            .iter()
            .map(|said| proposed_text(std::slice::from_ref(said)).replace('\n', " "))
            .filter(|told| !told.is_empty())
            .collect();
        let taken_at = {
            let state = self.state.borrow();
            let named = |(folder, stem): &(String, String)| {
                let place = state
                    .library
                    .as_ref()?
                    .place_of(folder, stem, &self.place_language());
                self.checked(place).filter(|place| !place.city.is_empty())
            };
            photos.iter().find_map(named)
        };
        let proposal = pixelfed::Proposal {
            server: address
                .split_once("://")
                .map_or(address.as_str(), |(_, server)| server)
                .to_string(),
            language,
            can_rewrite: !told.is_empty() && self.settings.ai().writes(),
            choices: self.settings.post_choices(),
            text: proposed_text(&said),
            hashtags: proposed_hashtags(&said, language),
            already,
            photos: photos
                .iter()
                .cloned()
                .zip(&said)
                .map(|((folder, stem), said)| pixelfed::Proposed {
                    picture: small_texture(&root.join(&folder), &stem).unwrap_or_else(|error| {
                        self.log_line(&error);
                        None
                    }),
                    described: said.caption.clone(),
                    folder,
                    stem,
                })
                .collect(),
        };
        let window = pixelfed::PostWindow::open(&self.window, &self.sender, proposal);
        let to_post = ToPost {
            said,
            told,
            album: album_holding(&folders).map(str::to_string),
            language: Cell::new(language),
        };
        self.write_post(&window, &to_post, 0.0, true);
        tasks::spawn_post_cameras(self.sender.clone(), root, photos);
        if let Some(taken_at) = taken_at {
            window.propose_place(&taken_at.city);
            let town = taken_at.city.clone();
            tasks::spawn_find_post_places(
                self.sender.clone(),
                address.clone(),
                town,
                Some(taken_at),
            );
        }
        self.post_window.replace(Some(window));
        self.to_post.replace(Some(to_post));
        tasks::spawn_post_limits(self.sender.clone(), address);
    }

    /// Shares photos in a post on Pixelfed as a task; one at a time.
    fn post(&self, to_post: rangee_core::pixelfed::Post) {
        let Some(root) = self.library_root() else {
            return;
        };
        let seen_by = pixelfed::place_of(to_post.seen_by);
        let camera = to_post.photos.iter().any(|photo| photo.camera.is_some());
        if let Err(error) = self.settings.set_post_choices(seen_by, camera) {
            self.say(&format!("{}: {error}", tr("Could not save the settings")));
        }
        if std::mem::replace(&mut self.state.borrow_mut().publishing, true) {
            self.say(&tr(
                "Photos are being shared already: see the Tasks, where that can be stopped",
            ));
            return;
        }
        let photos = to_post.photos.len();
        let title = format!(
            "{} — {}",
            tr("Sharing on Pixelfed"),
            ngettext("{} photo", "{} photos", photos as u32).replace("{}", &photos.to_string())
        );
        let (task, cancel) = self.add_task(&title, None, false);
        let (address, _) = self.settings.pixelfed_account();
        tasks::spawn_post(self.sender.clone(), task, root, address, to_post, cancel);
    }

    /// The storage the fields of the settings are about.
    fn edited_storage(&self) -> Option<Storage> {
        self.settings.storage(self.backup.edited()?)
    }

    /// Adds a storage to the list; `None` when that could not be saved.
    fn new_storage(&self) -> Option<Storage> {
        match self.settings.add_storage() {
            Ok(id) => self.settings.storage(id),
            Err(error) => {
                self.say(&format!("{}: {error}", tr("Could not save the settings")));
                None
            }
        }
    }

    /// The storage the fields are about, once its address and the name of its
    /// container were typed; they are asked for otherwise.
    fn storage_with_place(&self) -> Option<Storage> {
        let storage = self.edited_storage().filter(Storage::is_named);
        if storage.is_none() {
            self.backup.say_of_keys(&tr(
                "Type the endpoint and the name of the container first.",
            ));
        }
        storage
    }

    /// Asks before the keys and the passphrase of a storage are forgotten:
    /// rangée keeps the passphrase nowhere else. `remove` when it then leaves
    /// the list.
    fn ask_to_forget_storage(&self, id: u32, remove: bool) {
        let Some(storage) = self.settings.storage(id) else {
            return;
        };
        let (heading, go) = if remove {
            (tr("Remove “{}” from your storages?"), tr("Remove"))
        } else {
            (
                tr("Forget the keys and the passphrase of “{}”?"),
                tr("Forget"),
            )
        };
        let mut body = tr(
            "What it holds stays online. To use it again, you will have to type its keys and its passphrase.",
        );
        if storage.passphrase_saved {
            body = format!(
                "{body}\n\n{}",
                tr(
                    "Make sure the passphrase is written on paper: rangée will not know it any more, and nobody can open the backup without it.",
                )
            );
        }
        let heading = heading.replace("{}", &online_backup::called(&storage));
        let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("go", &go);
        dialog.set_response_appearance("go", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("go"), move |_, _| {
            tasks::spawn_forget_backup(sender.clone(), id, remove);
        });
        dialog.present(Some(&self.window));
    }

    /// Shows what the keyring holds from now on.
    fn backup_kept(&self, saved: Result<(), glib::Error>) {
        if let Err(error) = saved {
            self.say(&format!("{}: {error}", tr("Could not save the settings")));
        }
        self.storages.replace(self.settings.storages());
        self.ask_backups_of_new_album();
        self.weigh_backups();
        self.backup.show(&self.settings);
    }

    /// Counts again how much is paid for on each storage, and how many albums
    /// are there; tells whether that changed.
    fn weigh_backups(&self) -> bool {
        let weights = self.albums_page.weights();
        let there = self.albums_page.albums_there();
        let as_before = self.underway.weights.replace(weights.clone()) == weights
            && *self.underway.albums_there.borrow() == there;
        self.underway.albums_there.replace(there);
        !as_before
    }

    /// Keeps a storage as the user just changed it, and shows it so.
    fn storage_changed(self: &Rc<Self>, storage: Storage) {
        self.backup_kept(self.settings.keep_storage(&storage));
        self.tally_wanted.set(true);
        if *self.state.borrow().history.current() == Place::Home {
            self.fill_home();
        }
    }

    /// Shows the backups anew on the pages that tell of them.
    fn show_backups_again(self: &Rc<Self>) {
        let place = self.state.borrow().history.current().clone();
        match place {
            Place::Home => self.fill_home(),
            _ => self.sum_albums(),
        }
    }

    fn sum_albums(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        let others = {
            let state = self.state.borrow();
            let recents = self.settings.recent_drives();
            working_drives(&recents, &state.libraries, &state.other_drives)
                .into_iter()
                .filter(|other| **other != root)
                .cloned()
                .collect()
        };
        let read_copies = self.copies_wanted.replace(false);
        let storages = self.settings.storages();
        tasks::spawn_album_sums(self.sender.clone(), root, storages, others, read_copies);
    }

    /// Shows an album again where it is told how it is copied and backed up.
    fn show_album_again(self: &Rc<Self>, album: Option<&str>) {
        self.albums_page.show_again(album);
        if self.stack.visible_child_name().as_deref() == Some("photos") {
            self.fill_info();
        }
    }

    /// The same of all of them, once what is known of a copy changed.
    fn show_copies_again(self: &Rc<Self>) {
        self.copies_setup.show(&self.why_no_copy());
        self.albums_page.show_copies_again();
        self.fill_album_backups();
        if *self.state.borrow().history.current() == Place::Import {
            self.ask_backups_of_new_album();
        }
    }

    /// Says whether an album is to be on a copy, once it is agreed that it is
    /// deleted from there if it comes to that.
    fn choose_for_copy(self: &Rc<Self>, copy: PathBuf, album: Option<String>, said: Option<bool>) {
        let known = self.copies.find(&copy);
        let Some((of, seen)) = known.and_then(|of| of.seen.clone().map(|seen| (of, seen))) else {
            return;
        };
        if of.said_of(album.as_deref()) == said {
            return;
        }
        if seen.would_leave(album.as_deref(), said) {
            let held = seen.held(album.as_deref());
            let agreed = Message::AlbumCopyAgreed {
                copy,
                album: album.clone(),
                said,
            };
            let as_before = Message::AlbumAsBefore(album.clone());
            hold_window::ask_to_leave(
                &self.window,
                &of.called(),
                album.as_deref(),
                (held.there, held.bytes),
                &self.sender,
                agreed,
                as_before,
            );
        } else {
            self.say_to_copy(copy, SaidToCopy::Of(album, said));
        }
    }

    /// Says whether the albums nothing is said of are to be on a copy, once it
    /// is known what becomes of those it holds.
    fn choose_by_default_for_copy(self: &Rc<Self>, copy: PathBuf, by_default: bool) {
        let known = self.copies.find(&copy);
        let Some((of, seen)) = known.and_then(|of| of.seen.clone().map(|seen| (of, seen))) else {
            return;
        };
        if seen.choice.albums.by_default == by_default {
            return;
        }
        let there = match by_default {
            true => BTreeSet::new(),
            false => seen.choice.only_by_default(&seen.there()),
        };
        if there.is_empty() {
            let said = SaidToCopy::ByDefault {
                copied: by_default,
                keep: true,
            };
            return self.say_to_copy(copy, said);
        }
        let held = || there.iter().map(|album| seen.held(album.as_deref()));
        let leaving = (
            held().map(|held| held.there).sum(),
            held().map(|held| held.bytes).sum(),
        );
        hold_window::ask_to_keep(
            &self.window,
            &of.called(),
            there.len(),
            leaving,
            &self.sender,
            move |keep| Message::CopyByDefaultAgreed {
                copy: copy.clone(),
                by_default,
                keep,
            },
            Message::CopiesAsBefore,
        );
    }

    fn say_to_copy(self: &Rc<Self>, copy: PathBuf, said: SaidToCopy) {
        let Some(main) = self.library_root() else {
            return;
        };
        let refused = if self.copies.is_running(&copy) {
            self.say(&tr("This copy is being synced: wait for the end."));
            true
        } else {
            self.used_elsewhere(
                &copy,
                &tr("marked as in use by another computer; it is not changed"),
            )
        };
        if refused {
            return self.show_copies_again();
        }
        // Shown at once; what the copy then answers is shown in its turn.
        self.copies.change(&copy, |copy| {
            if let Some(seen) = &mut copy.seen {
                match &said {
                    SaidToCopy::Of(album, said) => seen.say(album.as_deref(), *said),
                    SaidToCopy::ByDefault { copied, keep } => seen.say_by_default(*copied, *keep),
                }
            }
        });
        self.show_copies_again();
        // What a sync would do is no longer what was told.
        self.state.borrow_mut().differences.remove(&copy);
        tasks::spawn_say_to_copy(self.sender.clone(), main, copy, said);
    }

    /// Sends to these storages, one after the other, what they lack of the
    /// active drive, or of one of its albums. What lacks for that is shown
    /// where it is set.
    fn back_up(self: &Rc<Self>, wanted: Vec<(u32, Option<String>)>) {
        let ready = |id| self.settings.storage(id).filter(Storage::is_ready);
        let mut wanted: VecDeque<_> = wanted
            .into_iter()
            .filter(|(id, _)| ready(*id).is_some())
            .collect();
        if wanted.is_empty() {
            self.handle(Message::ShowBackupSettings);
            return;
        }
        wanted.retain(|(id, album)| {
            album.is_some() || ready(*id).is_some_and(|storage| storage.sends.sends_any())
        });
        if wanted.is_empty() {
            self.handle(Message::Go(Place::Albums));
            self.say(&tr(
                "No album is to be backed up yet: say here which ones are",
            ));
            return;
        }
        if self.library_root().is_none() {
            self.say(&tr(
                "Select the working drive first: it is what is backed up.",
            ));
            return;
        }
        if self.underway.running.borrow().is_some() {
            self.say(&tr(
                "A backup is running already: see the Tasks, where that can be stopped",
            ));
            return;
        }
        self.backups_to_do.replace(wanted);
        self.back_up_next();
        self.show_backups_again();
    }

    /// Starts the next backup of those to do, as a task.
    fn back_up_next(&self) {
        let next = self.backups_to_do.borrow_mut().pop_front();
        let Some((id, album)) = next else {
            return;
        };
        let storage = self.settings.storage(id).filter(Storage::is_ready);
        let (Some(storage), Some(root)) = (storage, self.library_root()) else {
            self.back_up_next();
            return;
        };
        self.underway.running.replace(Some(Running {
            storage: id,
            album: album.clone(),
        }));
        // So that it is known, should rangée not run until its end.
        self.backup_kept(self.settings.keep_storage(&Storage {
            unfinished: Some(settings::Unfinished {
                why: WhyUnfinished::Interrupted,
                album: album.clone(),
            }),
            ..storage.clone()
        }));
        let what = album.clone().unwrap_or_else(|| folder_name(&root));
        let title = format!(
            "{} — {what} → {}",
            tr("Online backup"),
            online_backup::called(&storage)
        );
        let (task, cancel) = self.add_task(&title, None, true);
        self.log_line(&title);
        tasks::spawn_backup(self.sender.clone(), task, root, storage, album, cancel);
    }

    fn say_of_immich(&self, said: &str) {
        self.immich_note.set_text(said);
        self.immich_note.set_visible(true);
    }

    /// Asks which album of Immich these photos, each by its album and its
    /// name, go into, and whether their raw files go too.
    fn ask_how_to_publish(&self, photos: Vec<(String, String)>) {
        if self.settings.immich_address().is_empty() {
            self.say(&tr(
                "No Immich server is named yet: give its address and a key in the settings, under Sharing",
            ));
            return;
        }
        let photos = self.without_marked(photos);
        if photos.is_empty() {
            return;
        }
        let proposed = proposed_album(&photos);
        let window = ImmichWindow::open(
            &self.window,
            &self.sender,
            photos,
            proposed,
            self.settings.publish_with_raw(),
        );
        self.immich_window.replace(Rc::downgrade(&window));
        tasks::spawn_immich_albums(self.sender.clone(), self.settings.immich_address());
    }

    /// Publishes photos to Immich as a task; one at a time.
    fn publish(&self, photos: Vec<(String, String)>, into: Option<Destination>, with_raw: bool) {
        let Some(root) = self.library_root() else {
            return;
        };
        if std::mem::replace(&mut self.state.borrow_mut().publishing, true) {
            self.say(&tr(
                "Photos are being shared already: see the Tasks, where that can be stopped",
            ));
            return;
        }
        let title = format!(
            "{} — {}",
            tr("Sharing on Immich"),
            ngettext("{} photo", "{} photos", photos.len() as u32)
                .replace("{}", &photos.len().to_string())
        );
        let (task, cancel) = self.add_task(&title, None, false);
        tasks::spawn_publish(
            self.sender.clone(),
            task,
            tasks::ToPublish {
                root,
                wanted: by_folder(photos),
                address: self.settings.immich_address(),
                files: if with_raw {
                    Files::WithRaw
                } else {
                    Files::BestOnly
                },
                into,
            },
            cancel,
        );
    }

    /// Shows in the settings the models Ollama holds, those chosen selected,
    /// and how to install the ones it lacks. When Ollama did not answer, the
    /// models chosen stay, alone.
    fn show_models(&self, listed: Result<rangee_core::describe::Installed, String>) {
        let sees = self.settings.describe_model();
        let writes = self.settings.post_model();
        let (held, note) = match listed {
            Ok(held) => {
                let mut missing = Vec::new();
                for (model, among) in [(&sees, &held.seeing), (&writes, &held.writing)] {
                    if !among.contains(model) && !missing.contains(model) {
                        missing.push(model.clone());
                    }
                }
                let note = missing
                    .iter()
                    .map(|model| {
                        tr("{} is not installed. Type this in a terminal, then press the button beside the list:")
                            .replace("{}", model)
                            + &format!("\nollama pull {model}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                (held, note)
            }
            Err(error) => (
                Default::default(),
                format!("{}: {error}", tr("Ollama does not answer at this address")),
            ),
        };
        self.filling_models.set(true);
        for (list, names, mut models, chosen) in [
            (
                &self.describe_models,
                &self.describe_model_names,
                held.seeing,
                sees,
            ),
            (
                &self.post_models,
                &self.post_model_names,
                held.writing,
                writes,
            ),
        ] {
            let place = models
                .iter()
                .position(|model| *model == chosen)
                .unwrap_or_else(|| {
                    models.insert(0, chosen);
                    0
                });
            let listed: Vec<&str> = models.iter().map(String::as_str).collect();
            names.splice(0, names.n_items(), &listed);
            list.set_selected(place as u32);
        }
        self.filling_models.set(false);
        self.models_note.set_text(&note);
        self.models_note.set_visible(!note.is_empty());
    }

    // ----- the albums that wait to be worked on ---------------------------

    /// Changes the queue of the drive, shows it and has it go on. The job
    /// that runs is stopped when its album is no longer the one to work
    /// on: it stays in the queue, and what it did is kept.
    fn change_queue(&self, change: impl FnOnce(&mut Queue)) {
        let Some(root) = self.library_root() else {
            return;
        };
        let changed = queue::read(&root).and_then(|mut waiting| {
            change(&mut waiting);
            queue::write(&root, &waiting)?;
            Ok(waiting)
        });
        match changed {
            Ok(waiting) => {
                if let Some(job) = &self.state.borrow().job
                    && (job.root != root
                        || waiting.next().map(|(album, _)| album) != Some(job.album.as_str()))
                {
                    job.stop.store(true, Ordering::Relaxed);
                }
                self.fill_queue(&waiting);
                self.run_queue();
            }
            Err(error) => self.say(&error.to_string()),
        }
    }

    /// What was worked out of each of the selected photos, as lines of the
    /// panel about them, or that it waits to be; and the album they are
    /// all of when it waits in the queue. Nothing beyond a few photos:
    /// each album is read from the drive.
    /// Reads what the grid lays over the photos of these albums, when it
    /// is asked to.
    fn fill_grid_quality(&self, albums: &HashSet<&str>) {
        let mut quality = GridQuality {
            shown: self.settings.shown_quality(),
            ..GridQuality::default()
        };
        if quality.shown != ShownQuality::Nothing
            && let Some(library) = self.state.borrow().library.as_ref()
        {
            for album in albums {
                for (stem, levelled) in self.checked(library.levels_in_album(album)) {
                    quality
                        .levels
                        .insert((album.to_string(), stem.to_lowercase()), levelled.levels);
                }
            }
            for ranked in self.checked(library.alike_ranks(self.settings.alike_difference())) {
                quality
                    .ranks
                    .insert((ranked.album.clone(), ranked.stem.to_lowercase()), ranked);
            }
        }
        *self.grid_quality.borrow_mut() = quality;
    }

    /// Shows on the photos listed, and on the one of the viewer, what was
    /// measured of them, or hides it.
    fn show_quality(&self) {
        let rows = self.listed_rows();
        let albums: HashSet<String> = rows
            .iter()
            .map(|row| row.borrow::<ListedPhoto>().photo.album.clone())
            .collect();
        self.fill_grid_quality(&albums.iter().map(String::as_str).collect());
        let measured = self.grid_quality.borrow();
        for (key, picture) in &self.pictures.borrow().shown {
            if let Some(picture) = picture.upgrade() {
                show_cell_quality(&picture, &measured, key);
            }
        }
        drop(measured);
        self.show_viewer_quality();
    }

    /// Shows over the photo of the viewer, the first selected, what was
    /// measured of it, when that is asked for.
    fn show_viewer_quality(&self) {
        clear(&self.viewer_quality);
        let key = selected_rows(&self.photo_selection)
            .first()
            .map(|row| picture_key(&row.borrow::<ListedPhoto>().photo));
        let mut measured = self.grid_quality.borrow_mut();
        let levels = key.and_then(|key| Some((measured.levels.get(&key).copied()?, key)));
        self.viewer_quality.set_visible(levels.is_some());
        let Some((levels, key)) = levels else {
            return;
        };
        let rank = gtk::Label::new(None);
        rank.set_halign(gtk::Align::Start);
        show_rank(&rank, measured.ranks.get(&key));
        self.viewer_quality.append(&rank);
        // The colours are those of the small picture, as in the list.
        if !measured.curves.contains_key(&key) {
            let jpeg = self
                .pictures
                .borrow()
                .jpegs
                .get(&key.0)
                .and_then(|album| album.get(&key.1))
                .filter(|jpeg| !jpeg.is_empty())
                .cloned();
            match jpeg.map(|jpeg| gdk::Texture::from_bytes(&jpeg)) {
                Some(Ok(texture)) => {
                    let curves = Rc::new(Curves::of(&texture));
                    measured.curves.insert(key.clone(), curves);
                }
                Some(Err(error)) => self.log_line(&format!("{}: {error}", key.1)),
                None => {}
            }
        }
        let curves = measured.curves.get(&key).cloned();
        let shown = measured.shown;
        let drawn = gtk::DrawingArea::new();
        drawn.set_content_width(VIEWER_QUALITY.0);
        drawn.set_content_height(VIEWER_QUALITY.1);
        drawn.set_draw_func(move |_, context, width, height| {
            draw_quality(
                context,
                shown,
                (f64::from(width), f64::from(height)),
                VIEWER_MARGINS,
                &levels,
                curves.as_deref(),
            );
            draw_score(context, &levels, (f64::from(width), 4.0));
        });
        self.viewer_quality.append(&drawn);
    }

    /// Where the photo stands among its look-alikes, if it has some.
    fn alike_rank(&self, photo: &PhotoRow) -> Option<rangee_core::library_db::Ranked> {
        let mut state = self.state.borrow_mut();
        if state.alike_ranks.is_none() {
            let ranked = match state.library.as_ref() {
                Some(library) => {
                    self.checked(library.alike_ranks(self.settings.alike_difference()))
                }
                None => Vec::new(),
            };
            state.alike_ranks = Some(
                ranked
                    .into_iter()
                    .map(|ranked| ((ranked.album.clone(), ranked.stem.clone()), ranked))
                    .collect(),
            );
        }
        state
            .alike_ranks
            .as_ref()
            .and_then(|ranks| ranks.get(&(photo.album.clone(), photo.stem.clone())))
            .cloned()
    }

    /// In the panel, for one measured photo: its place among its
    /// look-alikes, the spider web of its measures, each of them as a bar,
    /// and the colours of its small picture.
    fn fill_quality(&self, photo: &PhotoRow) {
        let Some(root) = self.library_root() else {
            return;
        };
        let levelled = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.levels_in_album(&photo.album)),
            None => return,
        };
        let Some(levelled) = levelled.get(&photo.stem) else {
            return;
        };
        let part = self.info_section("quality");
        part.set_margin_end(12);
        if let Some(ranked) = self.alike_rank(photo) {
            part.append(&left_label(
                &format!(
                    "{} {} {} {} ({:.0} %)",
                    tr("Among its look-alikes:"),
                    ranked.rank,
                    tr("of"),
                    ranked.of,
                    ranked.score * 100.0
                ),
                None,
            ));
        }
        part.append(&info_line(
            &tr("Average score"),
            &Shared::Same(score_text(&levelled.levels)),
        ));
        part.append(&spider_web(levelled.levels));
        for (index, ((name, value), level)) in level_names()
            .into_iter()
            .zip(level_values(&levelled.measures))
            .zip(levelled.levels)
            .enumerate()
        {
            part.append(&level_line(index, &name, &value, level));
        }
        let small = rangee_core::thumbs::ThumbStore::open_or_create(&root.join(&photo.album))
            .and_then(|store| store.get(&photo.stem));
        if let Some(jpeg) = self.checked(small) {
            match gdk::Texture::from_bytes(&glib::Bytes::from_owned(jpeg)) {
                Ok(texture) => part.append(&histogram_picture(&texture)),
                Err(error) => self.log_line(&format!("{}: {error}", photo.stem)),
            }
        }
    }

    /// Lays the sections of the panel, each folded or open as it was left,
    /// and hidden until something is put in it.
    fn lay_info_sections(&self) {
        let folded = self.settings.folded_info_sections();
        let mut sections = self.info_sections.borrow_mut();
        for (key, title) in [
            ("annotations", tr("Annotations")),
            ("quality", tr("Quality")),
            ("people", tr("People")),
            ("published", tr("Shared and described")),
            ("file", tr("File")),
            ("camera", tr("Camera")),
            ("exif", tr("Other EXIF fields")),
            ("place", tr("Place")),
        ] {
            let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
            content.set_margin_top(6);
            content.set_margin_start(12);
            let section = gtk::Expander::new(None);
            section.set_label_widget(Some(&left_label(&title, Some("heading"))));
            section.set_child(Some(&content));
            section.set_expanded(!folded.iter().any(|folded| folded == key));
            section.set_visible(false);
            let sender = self.sender.clone();
            section.connect_expanded_notify(move |section| {
                post(
                    &sender,
                    Message::InfoSectionFolded(key, !section.is_expanded()),
                );
            });
            self.info_lines.append(&section);
            sections.insert(key, (section, content));
        }
    }

    /// Where the lines of a section of the panel go; the section shows
    /// from then on.
    fn info_section(&self, key: &'static str) -> gtk::Box {
        let sections = self.info_sections.borrow();
        let (section, content) = &sections[key];
        section.set_visible(true);
        content.clone()
    }

    fn work_lines(
        &self,
        rows: &[glib::BoxedAnyObject],
    ) -> (Vec<Vec<(String, String)>>, Option<String>) {
        let nothing = (vec![Vec::new(); rows.len()], None);
        let Some(root) = self.library_root() else {
            return nothing;
        };
        if rows.len() > INFO_FILES_AT_MOST {
            return nothing;
        }
        let waiting = self.checked(queue::read(&root));
        let state = self.state.borrow();
        // Why a photo lacks what a job works out.
        let lacking = |album: &str, job: Job| {
            let asked = waiting
                .albums()
                .iter()
                .find(|waits| waits.album == album && waits.jobs.contains(&job));
            match (asked, &state.job) {
                (None, _) => tr("Not analysed"),
                (Some(_), Some(running)) if running.album == album && running.job == job => {
                    match time_left(running.started.elapsed(), running.fraction()) {
                        Some(left) => format!(
                            "{} {}",
                            tr("Being analysed, ends about"),
                            (chrono::Local::now() + left).format("%H:%M")
                        ),
                        None => tr("Being analysed"),
                    }
                }
                (Some(asked), _) if asked.paused => tr("Paused"),
                (Some(_), _) => tr("Waiting to be analysed"),
            }
        };
        let mut albums: HashMap<String, FolderDb> = HashMap::new();
        let lines = rows.iter().try_fold(Vec::new(), |mut all, row| {
            let listed = row.borrow::<ListedPhoto>();
            let (album, stem) = (&listed.photo.album, &listed.photo.stem);
            if !albums.contains_key(album) {
                albums.insert(album.clone(), FolderDb::open_or_create(&root.join(album))?);
            }
            let folder = &albums[album];
            let lacks = |stems: Vec<String>| stems.iter().any(|lacking| lacking == stem);
            let quality = if lacks(folder.unmeasured()?) {
                lacking(album, Job::Measure)
            } else {
                let measured = folder.measures()?;
                match measured.iter().find(|(measured, _)| measured == stem) {
                    Some((_, measures)) => {
                        let quality = format!(
                            "{} {:.0} — {:.1} % {}, {:.1} % {}",
                            tr("Sharpness"),
                            measures.sharpness,
                            measures.blown,
                            tr("too bright"),
                            measures.crushed,
                            tr("too dark"),
                        );
                        // Only the look-alikes of the page are known here.
                        match &listed.alike {
                            Some(alike) => format!(
                                "{quality} — {} {}",
                                alike.count,
                                tr("photos of this page look alike")
                            ),
                            None => quality,
                        }
                    }
                    None => tr("Nothing to measure"),
                }
            };
            let people = if lacks(folder.faces_unlooked()?) {
                lacking(album, Job::People)
            } else {
                let faces = folder
                    .faces()?
                    .into_iter()
                    .find(|(with_faces, _)| with_faces == stem)
                    .map_or(0, |(_, faces)| faces.len());
                let named = folder.people_of(stem)?;
                let found = format!("{faces} {}", ngettext("face", "faces", faces as u32));
                match named.is_empty() {
                    true => found,
                    false => format!("{found}: {}", named.join(", ")),
                }
            };
            let described = match folder.described_of(stem)? {
                Some(wrote) if wrote.caption.is_empty() && wrote.keywords.is_empty() => {
                    format!("{} {}", wrote.model, tr("wrote nothing"))
                }
                Some(wrote) => format!("{} {}", tr("Written by"), wrote.model),
                None => lacking(album, Job::Describe),
            };
            all.push(vec![
                (worked_out_name(Job::Measure), quality),
                (worked_out_name(Job::People), people),
                (worked_out_name(Job::Describe), described),
            ]);
            Ok(all)
        });
        let lines = self.checked(lines);
        if lines.len() != rows.len() {
            return nothing;
        }
        // The album to ask for first: the one of all the photos, if it waits.
        let first = &rows[0].borrow::<ListedPhoto>().photo.album;
        let one_album = rows
            .iter()
            .all(|row| row.borrow::<ListedPhoto>().photo.album == *first)
            && waiting.albums().iter().any(|waits| waits.album == *first);
        (lines, one_album.then(|| first.clone()))
    }

    /// Does what was asked about a job in folders of the drive, for the
    /// photos named when some are: has them wait to be worked on, or
    /// erases what was worked out, to work it out again with `Redo`.
    fn work_on(&self, folders: Vec<(String, Option<Vec<String>>)>, job: Job, ask: WorkAsk) {
        let Some(root) = self.library_root() else {
            return;
        };
        if ask == WorkAsk::Do {
            return self.change_queue(|queue| {
                for (folder, _) in &folders {
                    queue.ask(folder, &[job]);
                }
            });
        }
        // Two cannot write what is known of the photos of an album at once.
        let busy = self
            .state
            .borrow()
            .job
            .as_ref()
            .is_some_and(|running| folders.iter().any(|(folder, _)| *folder == running.album));
        if busy {
            return self.say(&tr(
                "This album is being worked on: pause it in the Tasks first",
            ));
        }
        tasks::spawn_erase(
            self.sender.clone(),
            root,
            folders,
            job,
            ask == WorkAsk::Redo,
        );
    }

    /// Starts the next job of the queue, unless one runs.
    fn run_queue(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        {
            let state = self.state.borrow();
            if state.job.is_some() || state.stopping {
                return;
            }
        }
        let waiting = match queue::read(&root) {
            Ok(waiting) => waiting,
            Err(error) => return self.say(&error.to_string()),
        };
        let Some((album, job)) = waiting.next() else {
            return;
        };
        if !self.settings.ai().does(job) {
            // Asked for before the AI it needs was turned off.
            let album = album.to_string();
            return self.change_queue(|queue| queue.done(&album, job));
        }
        let describer = (job == Job::Describe).then(|| {
            rangee_core::describe::Describer::new(
                &self.settings.describe_address(),
                &self.settings.describe_model(),
                self.settings.describe_language(),
            )
            .sharing_between_alike(rangee_core::quality::USUAL_ALIKE_LIMIT)
        });
        let stop = Arc::new(AtomicBool::new(false));
        self.state.borrow_mut().job = Some(RunningJob {
            root: root.clone(),
            album: album.to_string(),
            job,
            stop: stop.clone(),
            started: Instant::now(),
            done: 0,
            total: 0,
            shown: None,
        });
        tasks::spawn_job(
            self.sender.clone(),
            root,
            album.to_string(),
            job,
            describer,
            stop,
        );
        self.fill_queue(&waiting);
    }

    /// A job of the queue ended: done, it leaves the queue; failed, its
    /// album is paused, not to fail again at once.
    fn job_ended(&self, root: &Path, album: &str, job: Job, result: Result<bool, String>) {
        let complete = matches!(result, Ok(true));
        {
            let mut state = self.state.borrow_mut();
            if let Some(ended) = state.job.take().filter(|_| complete) {
                let (albums, worked) = &mut state.analysed;
                *worked += ended.started.elapsed();
                if !albums.contains(&ended.album) {
                    albums.push(ended.album);
                }
            }
        }
        let marked = queue::read(root).and_then(|mut waiting| {
            match &result {
                Ok(true) => waiting.done(album, job),
                Ok(false) => {}
                Err(_) => waiting.set_paused(album, true),
            }
            queue::write(root, &waiting)?;
            Ok(waiting.next().is_none())
        });
        match marked {
            Ok(true) => self.tell_analysed(),
            Ok(false) => {}
            Err(error) => self.say(&error.to_string()),
        }
        if let Err(error) = result {
            self.play(Sound::Error);
            let title = format!("{album} — {}", job_name(job));
            self.say(&format!("{title}: {error}"));
            self.tell(bell::Kind::Trouble, title, error, Place::Home);
        }
        if self.quit_if_stopped() {
            return;
        }
        if complete {
            if job == Job::People {
                // Faces were found: the people of the left panel follow.
                self.fill_sidebar();
            }
            post(&self.sender, Message::LibraryChanged);
            if job == Job::Describe {
                self.state.borrow_mut().sorting_gave_up = false;
                self.sort_keywords();
            }
        }
        // Shows the queue as it is now, and goes on with it.
        self.change_queue(|_| {});
    }

    /// The queue has nothing left to do: tells what it did, if that was long.
    fn tell_analysed(&self) {
        let (albums, worked) = std::mem::take(&mut self.state.borrow_mut().analysed);
        let what = match albums.as_slice() {
            [] => return,
            [album] => album.clone(),
            _ => format!("{} {}", albums.len(), tr("albums")),
        };
        if let Some(kind) = bell::worth_telling(false, false, false, worked) {
            self.tell(
                kind,
                format!("{} — {what}", tr("Analysing photos")),
                format!("{} {}", tr("Took"), clock(worked)),
                page_of(&albums),
            );
        }
    }

    /// Closes the window when quitting waited for the tasks to stop and
    /// none is left; tells whether it did.
    fn quit_if_stopped(&self) -> bool {
        let state = self.state.borrow();
        let stopped =
            state.stopping && state.job.is_none() && state.tasks.values().all(|task| task.finished);
        if stopped {
            post(&self.sender, Message::QuitNow);
        }
        stopped
    }

    /// Shows the albums that wait in the Tasks, one line each, the first
    /// to be worked on first.
    fn fill_queue(&self, waiting: &Queue) {
        while let Some(line) = self.queue.first_child() {
            self.queue.remove(&line);
        }
        let mut state = self.state.borrow_mut();
        if let Some(job) = &mut state.job {
            job.shown = None;
        }
        let albums = waiting.albums();
        for (place, album) in albums.iter().enumerate() {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let button = |icon: &str, tooltip: String, ask: QueueAsk| {
                let button = gtk::Button::from_icon_name(icon);
                button.set_tooltip_text(Some(&tooltip));
                button.add_css_class("flat");
                let sender = self.sender.clone();
                button.connect_clicked(move |_| post(&sender, Message::Queue(ask.clone())));
                button
            };
            let path = album.album.clone();
            let up = button(
                "go-up-symbolic",
                tr("Work on this album earlier"),
                QueueAsk::Move(path.clone(), place.saturating_sub(1)),
            );
            up.set_sensitive(place > 0);
            let down = button(
                "go-down-symbolic",
                tr("Work on this album later"),
                QueueAsk::Move(path.clone(), place + 1),
            );
            down.set_sensitive(place + 1 < albums.len());
            top.append(&up);
            top.append(&down);
            let jobs: Vec<String> = album.jobs.iter().map(|job| job_name(*job)).collect();
            let name = left_label(
                &format!("{} — {}", album.album, jobs.join(", ")),
                Some("heading"),
            );
            name.set_hexpand(true);
            name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            top.append(&name);
            top.append(&match album.paused {
                true => button(
                    "media-playback-start-symbolic",
                    tr("Go on with this album"),
                    QueueAsk::Pause(path.clone(), false),
                ),
                false => button(
                    "media-playback-pause-symbolic",
                    tr("Pause this album: it keeps its place"),
                    QueueAsk::Pause(path.clone(), true),
                ),
            });
            top.append(&button(
                "window-close-symbolic",
                tr("Stop: what is left to do for this album is not done"),
                QueueAsk::Remove(path.clone()),
            ));
            row.append(&top);
            let status = left_label("", Some("dim-label"));
            match &mut state.job {
                Some(job) if job.album == path => {
                    let bar = gtk::ProgressBar::new();
                    row.append(&bar);
                    row.append(&status);
                    let times = left_label("", Some("dim-label"));
                    row.append(&times);
                    job.shown = Some(JobWidgets { bar, status, times });
                    job.show();
                }
                _ => {
                    status.set_text(&match album.paused {
                        true => tr("Paused"),
                        false => tr("Waiting"),
                    });
                    row.append(&status);
                }
            }
            self.queue.append(&row);
        }
    }

    /// Starts naming the places of the drive's photos that were never asked
    /// about, if there are any and the service is set.
    fn name_places(&self) {
        let service = self.settings.place_service();
        let language = self.place_language();
        let root = {
            let state = self.state.borrow();
            let Some(library) = &state.library else {
                return;
            };
            if service.is_empty()
                || state.naming_places
                || state.naming_gave_up
                || self.checked(library.places_to_name(&language)).is_empty()
            {
                return;
            }
            library.root().to_path_buf()
        };
        self.state.borrow_mut().naming_places = true;
        let title = format!("{} — {ATTRIBUTION}", tr("Place names"));
        let (task, cancel) = self.add_task(&title, None, false);
        self.by_itself(task);
        tasks::spawn_name_places(self.sender.clone(), task, root, service, language, cancel);
    }

    fn months(&self) -> Vec<(i32, u32, u64)> {
        let state = self.state.borrow();
        match &state.library {
            Some(library) => self.checked(library.months()),
            None => Vec::new(),
        }
    }

    // ----- volumes -----------------------------------------------------

    /// Sorts what is plugged in into cards, drives that hold a library and
    /// other drives, and opens a working drive if none is open.
    fn volumes_changed(self: &Rc<Self>) {
        let mut roots: Vec<PathBuf> = self
            .volumes
            .mounts()
            .iter()
            .map(|mount| mount.root())
            // Phones are mounted through a bridge and are not drives. Network
            // folders come through the same bridge: those are opened with
            // "Select the working drive" rather than offered here.
            .filter(|root| root.is_native())
            .filter_map(|root| root.path())
            .collect();
        roots.extend(self.extra.cards.iter().cloned());
        roots.extend(self.extra.libraries.iter().cloned());
        roots.sort();
        roots.dedup();

        let hidden = self.settings.hidden_drives();
        let (mut cards, mut libraries, mut others) = (Vec::new(), Vec::new(), Vec::new());
        for root in roots {
            if root.join(DCIM).is_dir() {
                cards.push(root);
            } else if self.extra.libraries.contains(&root) {
                libraries.push(root);
            } else if Library::exists(&root) {
                // A drive removed from the list stays out of it until it is
                // chosen again.
                if !hidden.contains(&root) {
                    libraries.push(root);
                }
            } else {
                others.push(root);
            }
        }

        // The folders used before that are there without a library: those of
        // the network, or of this computer, are no volume listed above.
        let recents = self.settings.recent_drives();
        for root in &recents {
            if !others.contains(root) && root.is_dir() && !Library::exists(root) {
                others.push(root.clone());
            }
        }

        let open = self.library_root();
        if open.as_ref().is_some_and(|root| !root.is_dir()) {
            self.state.borrow_mut().library = None;
            self.say(&tr("The working drive is no longer connected"));
        }
        {
            let mut state = self.state.borrow_mut();
            state.cards = cards.clone();
            state.libraries = libraries.clone();
            state.other_drives = known_drives(others, &recents);
        }
        if self.library_root().is_none() {
            let choice = drive_to_open(
                self.extra.libraries.first(),
                self.settings.active_drive(),
                Library::exists,
            );
            if let Some(root) = choice {
                self.open_library(&root, Taking::Never);
            }
        }

        self.fill_sources(None);
        tasks::spawn_plugged(self.sender.clone());
    }

    /// Opens the window of the health reports of a drive or of a card, in
    /// place of the one that may be open.
    fn show_health(&self, of: &Path, dir: Option<PathBuf>, runs: Vec<crate::health_window::Run>) {
        let shown = crate::health_window::HealthWindow::open(
            &self.window,
            &self.sender,
            of,
            dir,
            runs,
            local_time,
        );
        if let Some(before) = self.health_window.replace(Some(shown)) {
            before.close();
        }
    }

    /// Where the reports of a memory card are kept: on the working drive,
    /// under the name of the card. `None` while no working drive is open.
    fn card_reports(&self, card: &Path) -> Result<Option<PathBuf>, String> {
        let Some(root) = self.library_root() else {
            return Ok(None);
        };
        let name = crate::health::card_name(card)?;
        Ok(Some(rangee_core::reports::reports_dir(&root, Some(&name))))
    }

    /// Starts reading a memory card, to tell what of it cannot be read.
    fn check_card(&self, card: PathBuf, whole: bool) {
        let reports = match self.card_reports(&card) {
            Ok(Some(reports)) => reports,
            Ok(None) => {
                self.say(&tr(
                    "Open a working drive first: the reports of a memory card are kept on it.",
                ));
                return;
            }
            Err(error) => {
                self.say(&error);
                return;
            }
        };
        let title = format!(
            "{} — {}",
            if whole {
                tr("Check of the whole card")
            } else {
                tr("Check of the files of the card")
            },
            folder_name(&card)
        );
        let (task, cancel) = self.add_task(&title, None, true);
        tasks::spawn_card_check(self.sender.clone(), task, cancel, card, reports, whole);
    }

    /// Asks, in a small window, for the name of an album; `named` makes the
    /// message that carries it.
    fn ask_album_name(
        &self,
        title: &str,
        explanation: &str,
        name: &str,
        accept: &str,
        named: impl Fn(String) -> Message + 'static,
    ) {
        let dialog = adw::AlertDialog::new(Some(title), Some(explanation));
        let entry = gtk::Entry::new();
        entry.set_text(name);
        entry.set_activates_default(true);
        entry.set_tooltip_text(Some(&tr("Type the name, then press Enter")));
        dialog.set_extra_child(Some(&entry));
        // The name is typed at once, without a click in the field first.
        dialog.set_focus(Some(&entry));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("accept", accept);
        dialog.set_response_appearance("accept", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("accept"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("accept"), move |_, _| {
            let text = entry.text().trim().to_string();
            if !text.is_empty() {
                post(&sender, named(text));
            }
        });
        dialog.present(Some(&self.window));
    }

    /// Asks which album the selected photos move to.
    fn ask_which_album(&self) {
        let photos = self.selected_photos();
        if photos.is_empty() || self.busy_with_a_task() {
            return;
        }
        // An album over several days is one folder per day.
        let mut albums: Vec<String> = self
            .albums()
            .iter()
            .filter_map(|album| album.target.name().map(str::to_string))
            .collect();
        albums.sort();
        albums.dedup();
        let holding: HashSet<Option<String>> = photos
            .iter()
            .map(|(folder, _)| {
                AlbumTarget::from_relative_path(folder)
                    .and_then(|folder| folder.name().map(str::to_string))
            })
            .collect();
        // Photos all in one album are not offered to go where they are.
        if holding.len() == 1 {
            albums.retain(|name| !holding.contains(&Some(name.clone())));
        }
        let sender = self.sender.clone();
        crate::move_window::ask(
            &self.window,
            photos.len(),
            albums,
            self.settings.recent_albums(),
            holding.iter().any(Option::is_some),
            move |album| {
                post(
                    &sender,
                    Message::AlbumChosen {
                        album,
                        photos: photos.clone(),
                    },
                )
            },
        );
    }

    /// Moves photos, each told by its folder and its name, to an album, or
    /// to the folders by day; `label` is what to call where they go.
    fn move_photos(&self, album: Option<String>, label: String, photos: Vec<(String, String)>) {
        let Some(root) = self.library_root() else {
            return;
        };
        if self.busy_with_a_task() {
            return;
        }
        if let Some(name) = &album
            && let Err(error) = self.settings.remember_album(name)
        {
            self.say(&error.to_string());
        }
        let title = format!(
            "{} — {} {}",
            tr("Move"),
            photos.len(),
            ngettext("photo", "photos", photos.len() as u32)
        );
        let (task, _) = self.add_task(&title, None, false);
        tasks::spawn_move_photos(
            self.sender.clone(),
            task,
            root,
            // The photos of a page may come from several folders.
            by_folder(photos),
            tasks::MoveTo { album, label },
        );
    }

    /// Asks whether an album is really to be deleted, saying what it holds.
    fn confirm_album_deletion(&self, album: AlbumTarget) {
        let Some(name) = album.name() else {
            return;
        };
        // An album over several days is one folder per day.
        let photos: u64 = self
            .albums()
            .iter()
            .filter(|known| known.target.name() == Some(name))
            .map(|known| known.photos)
            .sum();
        let dialog = adw::AlertDialog::new(
            Some(&format!("{} “{name}”?", tr("Delete the album"))),
            Some(&deletion_warning(photos)),
        );
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("delete", &tr("Delete the album"));
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("delete"), move |_, _| {
            post(&sender, Message::AlbumDeletionConfirmed(album.clone()));
        });
        dialog.present(Some(&self.window));
    }

    /// Whether a task is running, which may be reading or filling the
    /// folders an album change would move; says so when one is.
    fn busy_with_a_task(&self) -> bool {
        let busy = self
            .state
            .borrow()
            .tasks
            .values()
            .any(|task| !task.finished);
        if busy {
            self.say(&tr(
                "Albums cannot be changed while a task is running: wait for it to finish.",
            ));
        }
        busy
    }

    /// Changes the albums of the working drive, says what was done, and
    /// shows the drive as it is now. `leaving` is an album that is no
    /// longer where it was afterwards: when it is the one being shown,
    /// `change` says where to go instead.
    fn change_albums(
        self: &Rc<Self>,
        leaving: Option<&AlbumTarget>,
        change: impl FnOnce(&mut Library) -> rangee_core::Result<(String, Option<Place>)>,
    ) {
        if self.busy_with_a_task() {
            return;
        }
        let changed = match self.state.borrow_mut().library.as_mut() {
            Some(library) => change(library),
            None => return,
        };
        let go = match changed {
            Ok((done, go)) => {
                self.say(&done);
                go
            }
            Err(error) => {
                self.say(&error.to_string());
                None
            }
        };
        let shown_is_leaving = {
            let state = self.state.borrow();
            match (state.history.current(), leaving.and_then(named_album)) {
                (Place::Album(shown), Some(left)) => named_album(shown) == Some(left),
                // Renamed or deleted: nothing is under that folder now.
                (Place::AlbumFolder(folder), Some(_)) => self.album_under(folder).is_none(),
                _ => false,
            }
        };
        match go {
            Some(place) if shown_is_leaving || leaving.is_none() => {
                post(&self.sender, Message::Go(place))
            }
            _ => self.show_current(),
        }
        self.fill_sidebar();
    }

    /// Imports the files dropped on a named album into it.
    fn files_dropped(&self, album: &AlbumTarget, files: Vec<PathBuf>) {
        let (Some(root), Some(name)) = (self.library_root(), album.name()) else {
            return;
        };
        self.say(&format!("{} {name}…", tr("Reading the files dropped on")));
        tasks::spawn_read_dropped(self.sender.clone(), root, name.to_string(), files);
    }

    /// Writes what is known of the selected photo in the panel beside the
    /// photos, if it is shown: first what rangée recorded, then what the
    /// camera wrote, once read from the file.
    /// The faces of a photo in the panel, each with a field for its name.
    fn fill_faces(&self, photo: &PhotoRow, before: Option<&FaceFields>) {
        let (faces, names) = {
            let state = self.state.borrow();
            let Some(library) = state.library.as_ref() else {
                return;
            };
            let faces = self.checked(library.faces_of_photo(&photo.album, &photo.stem));
            if faces.is_empty() {
                return;
            }
            let named = self.checked(library.people()).named;
            let names = named.into_iter().map(|person| person.name).collect();
            (faces, names)
        };
        let fields = FaceFields::new(&self.sender, faces, names, before);
        self.info_section("people").append(&fields.root);
        let wanted = fields.without_picture();
        if let Some(root) = self.library_root()
            && !wanted.is_empty()
        {
            tasks::spawn_load_face_pictures(self.sender.clone(), None, root, wanted);
        }
        self.face_fields.replace(Some(fields));
    }

    fn fill_info(&self) {
        if !self.info_button.is_active() {
            return;
        }
        let round = self.info_round.fetch_add(1, Ordering::Relaxed) + 1;
        // The map outlives the section that held it.
        if let Some(map) = &self.info_map
            && let Some(holder) = map.widget().parent().and_downcast::<gtk::Box>()
        {
            holder.remove(map.widget());
        }
        // Asked before the fields go: a name may be being typed.
        let faces_before = self.face_fields.take();
        let typing = faces_before.as_ref().and_then(FaceFields::typing);
        clear(&self.info_lines);
        self.info_sections.borrow_mut().clear();
        let rows = selected_rows(&self.photo_selection);
        if let Some(map) = &self.info_map {
            // One pin for photos taken at the very same spot.
            let mut positions: Vec<(f64, f64)> = rows
                .iter()
                .filter_map(|row| row.borrow::<ListedPhoto>().photo.position)
                .collect();
            positions.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            positions.dedup();
            map.show(&positions);
        }
        if rows.is_empty() {
            self.fill_page_info();
            return;
        }
        if rows.len() > 1 {
            self.info_lines.append(&left_label(
                &format!("{} {}", rows.len(), tr("photos selected")),
                Some("heading"),
            ));
        }
        self.lay_info_sections();
        // The map hides itself when no selected photo has a position.
        if let Some(map) = &self.info_map
            && map.widget().is_visible()
        {
            self.info_section("place").append(map.widget());
        }
        self.fill_annotations();
        if let [row] = rows.as_slice() {
            self.fill_quality(&row.borrow::<ListedPhoto>().photo);
            self.fill_faces(&row.borrow::<ListedPhoto>().photo, faces_before.as_ref());
            if let (Some(typing), Some(fields)) = (typing, self.face_fields.borrow().as_ref()) {
                fields.type_on(&typing);
            }
        }
        let (worked_out, waiting) = self.work_lines(&rows);
        let recorded: Vec<_> = rows
            .iter()
            .zip(worked_out)
            .map(|(row, worked_out)| {
                let mut lines = record_lines(&row.borrow::<ListedPhoto>());
                lines.extend(worked_out);
                lines
            })
            .collect();
        // Sizes are written with a unit that changes with the size: their
        // interval is taken from the sizes themselves.
        let sizes = rows
            .iter()
            .map(|row| row.borrow::<ListedPhoto>().photo.size);
        let sizes = interval(
            &glib::format_size(sizes.clone().min().unwrap_or_default()),
            &glib::format_size(sizes.max().unwrap_or_default()),
        );
        // For one photo, the size of each of its files.
        let by_file = match (rows.as_slice(), self.state.borrow().library.as_ref()) {
            ([row], Some(library)) => {
                let photo = &row.borrow::<ListedPhoto>().photo;
                self.checked(library.file_sizes(&photo.album, &photo.stem))
            }
            _ => Vec::new(),
        };
        for (name, value) in shared_lines(&recorded) {
            let value = match value {
                Shared::Differ if name == tr("Size on the drive") => Shared::Between(sizes.clone()),
                Shared::Same(_) if name == tr("Size on the drive") && by_file.len() > 1 => {
                    Shared::Same(size_text(&by_file))
                }
                value => value,
            };
            let line = info_line(&name, &value);
            // What waits to be worked out can be asked for first.
            if let Some(album) = &waiting
                && Job::ALL.iter().any(|job| worked_out_name(*job) == name)
            {
                first_on_right_click(&line, album, &self.sender);
            }
            let section = if name == tr("Position") {
                "place"
            } else if name == worked_out_name(Job::Measure) {
                "quality"
            } else if name == worked_out_name(Job::People) {
                "people"
            } else if name == worked_out_name(Job::Describe) {
                "published"
            } else {
                "file"
            };
            self.info_section(section).append(&line);
        }
        // Reading many files takes long on a hard disk: beyond a few, the
        // panel tells what rangée knows already, and says so.
        if rows.len() > INFO_FILES_AT_MOST {
            self.fill_lens_check();
            self.info_section("camera").append(&left_label(
                &format!(
                    "{} {INFO_FILES_AT_MOST} {}",
                    tr("Camera, lens and exposure are shown for"),
                    tr("photos or fewer.")
                ),
                Some("dim-label"),
            ));
            return;
        }
        let files = self.selected_files();
        if files.is_empty() {
            self.fill_other_sidecars();
        } else {
            // What other software keeps for the photo comes after what
            // its file says, once that is read.
            tasks::spawn_photo_info(self.sender.clone(), self.info_round.clone(), round, files);
        }
    }

    /// Fills the end of the panel with very small pictures: the best photos
    /// of the page. Those marked for the trash are not among them, nor are videos.
    fn show_best_pictures(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        let rows = self.listed_rows();
        let candidates = {
            let said = self.said.borrow();
            rows.iter()
                .zip(0..)
                .filter_map(|(row, index)| {
                    let listed = row.borrow::<ListedPhoto>();
                    if listed.photo.marked || is_video(&listed.photo) {
                        return None;
                    }
                    let key = picture_key(&listed.photo);
                    let stars = said.get(&key).map_or(0, |said| said.stars);
                    Some(Candidate {
                        index,
                        stars: (stars, self.own_stars_of(&key)),
                        alike: listed.alike.as_ref().map(|alike| alike.group.clone()),
                    })
                })
                .collect()
        };
        let photos = best(candidates)
            .into_iter()
            .map(|index| {
                let photo = &rows[index as usize].borrow::<ListedPhoto>().photo;
                BestPhoto {
                    index,
                    album: photo.album.clone(),
                    stem: photo.stem.clone(),
                }
            })
            .collect();
        self.info_lines
            .append(&best_pictures(root, self.sender.clone(), photos));
    }

    /// Tells in the panel of the whole page, no photo being selected.
    fn fill_page_info(&self) {
        let page = self.page.borrow();
        if page.photos.is_empty() {
            self.info_lines
                .append(&left_label(&tr("No photo selected"), Some("dim-label")));
            return;
        }
        self.info_lines
            .append(&left_label(&page.title, Some("heading")));
        self.info_lines.append(&left_label(&page.contents, None));
        let said = self.said.borrow();
        let lines = page.lines(
            |key| said.get(key).is_some_and(|said| said.stars > 0),
            |key| self.own_stars_of(key) > 0,
        );
        for (name, value) in lines {
            self.info_lines
                .append(&info_line(&name, &Shared::Same(value)));
        }
        self.info_lines.append(&self.info_backups);
        self.fill_album_backups();
        self.show_best_pictures();
    }

    /// Tells in the panel how the album shown stands on each copy and each
    /// storage, and lets that be changed.
    fn fill_album_backups(&self) {
        clear(&self.info_backups);
        if let Some(album) = self.album_shown() {
            let telling = |keeper: Keeper| {
                let (sender, about) = (self.sender.clone(), album.clone());
                move |said| post(&sender, keeper.told(Some(about.clone()), said))
            };
            for copy in &self.copies.used() {
                let said = copy.said_of(Some(&album));
                let to = Keeper::Copy(copy.root.clone());
                let choice = albums_page::copy_choice(copy, said, telling(to));
                choice.append(&self.albums_page.standing_on_copy(copy, &album));
                self.info_backups.append(&choice);
            }
            for storage in self
                .settings
                .storages()
                .iter()
                .filter(|one| one.takes_albums())
            {
                let said = storage.sends.said_of(Some(&album));
                let to = Keeper::Storage(storage.id);
                let choice = albums_page::backup_choice(storage, said, telling(to));
                if let Some(standing) = self.albums_page.standing_of(storage, &album) {
                    choice.append(&standing);
                }
                self.info_backups.append(&choice);
            }
        }
    }

    /// The name of the album whose page is shown.
    fn album_shown(&self) -> Option<String> {
        let place = self.state.borrow().history.current().clone();
        match place {
            Place::Album(album) => album.name().map(str::to_string),
            Place::AlbumFolder(folder) => self
                .albums()
                .iter()
                .find(|album| Path::new(&album.target.relative_path()).starts_with(&folder))
                .and_then(|album| album.target.name().map(str::to_string)),
            _ => None,
        }
    }

    /// Adds to the panel what is said of the selected photos, with fields
    /// to change it. What is typed in a field is kept when Enter is pressed
    /// or the field is left, for the photos that were selected then.
    fn fill_annotations(&self) {
        use rangee_core::albums::Change;
        let photos = self.selected_photos();
        let said = self.said_of(&photos);
        // A title in grey, then what it is about.
        let titled = |title: &str, tools: &gtk::Box| {
            let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let title = left_label(title, Some("caption"));
            title.add_css_class("dim-label");
            line.append(&title);
            tools.set_halign(gtk::Align::Start);
            line.append(tools);
            line
        };
        let shared = |text: fn(&Annotations) -> String| match shared_text(said.iter().map(text)) {
            Some(value) => Shared::Same(value),
            None => Shared::Differ,
        };
        let (rated, labelled) = (self.sender.clone(), self.sender.clone());
        let rating = rating::Editor::new(move |stars| post(&rated, Message::SetStars(stars)));
        rating.show(same_stars(said.iter().map(|said| said.stars)).unwrap_or(0));
        let labels =
            rating::LabelPicker::new(move |label| post(&labelled, Message::ToggleLabel(label)));
        labels.show(same_label(&said));
        let annotations = self.info_section("annotations");
        annotations.append(&titled(&tr("Your rating"), &rating.row));
        annotations.append(&titled(&tr("Colour label"), &labels.row));
        let own = photos
            .iter()
            .map(|(album, stem)| self.own_stars_of(&(album.clone(), stem.to_lowercase())));
        let title = tr("Automatic rating");
        self.info_section("quality").append(&match same_stars(own) {
            None => info_line(&title, &Shared::Differ),
            Some(0) => info_line(&title, &Shared::Same(tr("Not analysed"))),
            Some(stars) => titled(&title, &rating::row(Giver::Rangee, stars)),
        });
        let face = shared_text(photos.iter().map(|(album, stem)| {
            let key = (album.clone(), stem.to_lowercase());
            if self.with_face.borrow().contains(&key) {
                tr("Found: its eyes and its smile count in the stars")
            } else if self.own_stars_of(&key) > 0 {
                tr("None found")
            } else {
                tr("Not measured yet")
            }
        }));
        self.info_section("people").append(&info_line(
            &tr("Face"),
            &face.map_or(Shared::Differ, Shared::Same),
        ));
        // Of one photo, the fields of its faces tell it.
        if photos.len() > 1 && said.iter().any(|said| !said.people.is_empty()) {
            self.info_section("people").append(&info_line(
                &tr("People"),
                &shared(|said| said.people.join(", ")),
            ));
        }
        {
            let published = self.published.borrow();
            let of_each: Vec<&Vec<Published>> = photos
                .iter()
                .filter_map(|(album, stem)| published.get(&(album.clone(), stem.to_lowercase())))
                .collect();
            match (photos.len(), of_each.as_slice()) {
                (_, []) => {}
                // One photo: a link to each place it was published to.
                (1, [places]) => {
                    let line = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    line.append(&left_label(&tr("Shared"), Some("caption")));
                    line.first_child()
                        .expect("just appended")
                        .add_css_class("dim-label");
                    for place in places.iter() {
                        let link = gtk::LinkButton::with_label(&place.link, &published_text(place));
                        link.set_halign(gtk::Align::Start);
                        line.append(&link);
                    }
                    self.info_section("published").append(&line);
                }
                (all, some) => self.info_section("published").append(&info_line(
                    &tr("Shared"),
                    &Shared::Same(format!("{} / {all}", some.len())),
                )),
            }
        }
        let models: Vec<String> = photos
            .iter()
            .map(|(album, stem)| {
                self.described_by
                    .borrow()
                    .get(&(album.clone(), stem.to_lowercase()))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect();
        // Said only of photos a model wrote something of.
        if models.iter().any(|model| !model.is_empty()) {
            self.info_section("published").append(&info_line(
                &tr("Caption or keywords written by the model"),
                &shared_text(models.into_iter()).map_or(Shared::Differ, Shared::Same),
            ));
        }
        let field =
            |name: String, shown: Option<String>, change_for: Rc<dyn Fn(&str) -> Change>| {
                let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
                let title = left_label(&name, Some("caption"));
                title.add_css_class("dim-label");
                line.append(&title);
                let entry = gtk::TextView::new();
                entry.set_wrap_mode(gtk::WrapMode::WordChar);
                entry.set_accepts_tab(false);
                entry.set_tooltip_text(Some(&tr(
                "Type, then press Enter or click elsewhere: it is written on the selected photos",
            )));
                match &shown {
                    Some(shown) => entry.buffer().set_text(shown),
                    None => title.set_text(&format!("{name} — {}", tr("Different values"))),
                }
                let (sender, photos) = (self.sender.clone(), photos.clone());
                let shown = shown.unwrap_or_default();
                let keep = move |entry: &gtk::TextView| {
                    let buffer = entry.buffer();
                    let typed = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                    if typed.trim() != shown.trim() {
                        post(
                            &sender,
                            Message::Annotate {
                                photos: photos.clone(),
                                change: change_for(&typed),
                            },
                        );
                    }
                };
                let keys = gtk::EventControllerKey::new();
                // Before the field, which would start a new line.
                keys.set_propagation_phase(gtk::PropagationPhase::Capture);
                let entered = keep.clone();
                keys.connect_key_pressed(move |keys, key, _, _| {
                    if !matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(entry) = keys.widget().and_downcast::<gtk::TextView>() {
                        entered(&entry);
                    }
                    glib::Propagation::Stop
                });
                entry.add_controller(keys);
                let leaving = gtk::EventControllerFocus::new();
                let left = entry.downgrade();
                leaving.connect_leave(move |_| {
                    if let Some(entry) = left.upgrade() {
                        keep(&entry);
                    }
                });
                entry.add_controller(leaving);
                line.append(&as_high_as_its_text(&entry));
                self.info_section("annotations").append(&line);
            };
        field(
            tr("Title"),
            shared_text(said.iter().map(|said| said.title.clone())),
            Rc::new(|typed| Change {
                title: Some(typed.to_string()),
                ..Change::default()
            }),
        );
        field(
            tr("Caption"),
            shared_text(said.iter().map(|said| said.caption.clone())),
            Rc::new(|typed| Change {
                caption: Some(typed.to_string()),
                ..Change::default()
            }),
        );
        let shared = shared_keywords(&said);
        let words: Vec<&str> = shared.iter().map(String::as_str).collect();
        field(
            tr("Keywords, with commas between them"),
            Some(keywords::told_apart(&words, keywords::language()).join(", ")),
            Rc::new({
                let shared = shared.clone();
                move |typed| {
                    let (add_keywords, remove_keywords) =
                        keywords::change(&shared, typed, keywords::language());
                    Change {
                        add_keywords,
                        remove_keywords,
                        ..Change::default()
                    }
                }
            }),
        );
    }

    /// Adds to the panel, for one selected photo, what the XMP files other
    /// software keeps for it say: one folding part for each file.
    fn fill_other_sidecars(&self) {
        let rows = selected_rows(&self.photo_selection);
        let (Some(root), [row]) = (self.library_root(), rows.as_slice()) else {
            return;
        };
        let photo = &row.borrow::<ListedPhoto>().photo;
        let others = self.other_sidecars.borrow();
        for name in others.get(&picture_key(photo)).into_iter().flatten() {
            let lines =
                match rangee_core::xmp::read_other_sidecar(&root.join(&photo.album).join(name)) {
                    Ok(found) => other_sidecar_lines(&found),
                    Err(error) => vec![(tr("Not read"), error.to_string())],
                };
            let title = format!("{} {name}", tr("XMP file:"));
            self.info_lines.append(&info_part(&title, &lines));
        }
    }

    /// Gives the photos of the grid the width asked for in the settings,
    /// stretched to fill the rows.
    fn size_thumbs(&self) {
        let room = self.state.borrow().grid_room;
        let wanted = self.settings.thumb_width();
        // Not known either before the grid is laid out.
        let tall = match self.grid_scroller.vadjustment().page_size() as i32 {
            0 => i32::MAX,
            // With the gap under it, a photo as high as the page would be
            // higher: Page Down would come back to it for ever.
            tall => tall - CELL_GAP,
        };
        self.thumb_style
            .load_from_string(&thumb_rules(fitted_thumb_width(room, wanted), tall));
        // The grid draws thirty rows of as many cells as it may ever hold
        // in a row, each with its decoded picture: told the columns it
        // really has, it keeps a fraction of the memory. Before it is
        // laid out, its width is not known.
        if room > 0 {
            self.photo_grid.set_max_columns(self.columns());
            self.lay_out_again();
            self.want_sharp_pictures();
        }
    }

    /// Has the photos in view read from their files when they are shown
    /// larger than their small pictures allow. The others go back to their
    /// small picture: a large one takes over 10 MB.
    fn want_sharp_pictures(&self) {
        let room = self.state.borrow().grid_room;
        let scale = self.window.surface().map_or(1.0, |surface| surface.scale());
        let width = fitted_thumb_width(room, self.settings.thumb_width());
        let edge = sharp_edge(f64::from(width) * scale);
        let wanted: Vec<((String, String), PathBuf)> = match (edge, self.library_root()) {
            (Some(_), Some(root)) => {
                let scroll = self.grid_scroller.vadjustment();
                places_in_view(
                    scroll.value(),
                    scroll.page_size(),
                    scroll.upper(),
                    self.photos.n_items(),
                    self.columns(),
                )
                .into_iter()
                .filter_map(|place| self.photos.item(place))
                .filter_map(|row| row.downcast::<glib::BoxedAnyObject>().ok())
                .filter_map(|row| {
                    let photo = &row.borrow::<ListedPhoto>().photo;
                    let path = root.join(&photo.album).join(&photo.viewable_file);
                    (!is_film(&path)).then(|| (picture_key(photo), path))
                })
                .collect()
            }
            _ => Vec::new(),
        };
        let let_go: Vec<(String, String)> = {
            let mut pictures = self.pictures.borrow_mut();
            let edge = edge.unwrap_or_default();
            let same_edge = pictures.sharp_edge == edge;
            pictures.sharp_edge = edge;
            let let_go = pictures
                .sharp
                .extract_if(|key, _| !same_edge || !wanted.iter().any(|(of, _)| of == key))
                .map(|(key, _)| key)
                .collect();
            pictures.sharp_wanted = wanted;
            let_go
        };
        for key in let_go {
            show_small_picture(&self.pictures, &self.sender, key);
        }
        self.read_sharp_picture();
    }

    /// Reads the next of the photos wanted large. One at a time: those
    /// passed over by a long scroll are never read.
    fn read_sharp_picture(&self) {
        let (photo, path, edge) = {
            let mut pictures = self.pictures.borrow_mut();
            if pictures.reading_sharp {
                return;
            }
            let next = pictures
                .sharp_wanted
                .iter()
                .find(|(key, _)| !pictures.sharp.contains_key(key))
                .cloned();
            let Some((photo, path)) = next else {
                return;
            };
            pictures.reading_sharp = true;
            (photo, path, pictures.sharp_edge)
        };
        let sender = self.sender.clone();
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || tasks::decoded(&path, Some(edge)))
                .await
                .unwrap_or_else(|_| Err(tr("the photo could not be decoded")));
            post(
                &sender,
                Message::SharpPicture {
                    photo,
                    edge,
                    result,
                },
            );
        });
    }

    /// Shows a photo read from its file, if it is still wanted so large,
    /// and reads the next one.
    fn keep_sharp_picture(
        &self,
        photo: (String, String),
        edge: i32,
        result: Result<gdk::Texture, String>,
    ) {
        let wanted = {
            let mut pictures = self.pictures.borrow_mut();
            pictures.reading_sharp = false;
            let wanted = pictures.sharp_edge == edge
                && pictures.sharp_wanted.iter().any(|(key, _)| *key == photo);
            if wanted {
                // One that cannot be read keeps its small picture, and is
                // not tried again while it is in view.
                let read = result
                    .map_err(|error| {
                        post(&self.sender, Message::Log(format!("{}: {error}", photo.1)));
                    })
                    .ok();
                pictures.sharp.insert(photo.clone(), read);
            }
            wanted
        };
        if wanted {
            show_small_picture(&self.pictures, &self.sender, photo);
        }
        self.read_sharp_picture();
    }

    /// How many photos a row of the grid holds. Before it is laid out, as
    /// many as in a window as wide as it opens.
    fn columns(&self) -> u32 {
        let room = match self.state.borrow().grid_room {
            0 => OPENING_WIDTH,
            room => room,
        };
        grid_columns(room, self.settings.thumb_width()) as u32
    }

    /// The photos as the grid is to hold them, with the places left empty.
    fn placed(&self, rows: &[glib::BoxedAnyObject]) -> Vec<glib::Object> {
        let frames: Vec<Option<Framed>> = rows
            .iter()
            .map(|row| row.borrow::<ListedPhoto>().alike.as_ref()?.frame)
            .collect();
        places(&frames, self.columns() as usize)
            .into_iter()
            .map(|place| match place {
                Some(index) => rows[index].clone().upcast(),
                None => glib::Object::new::<glib::Object>(),
            })
            .collect()
    }

    /// Leaves other places empty once the rows hold more photos, or fewer.
    /// What is selected stays so, and the photos in view stay in view.
    fn lay_out_again(&self) {
        let placed = self.placed(&self.listed_rows());
        let same = placed.len() == self.photos.n_items() as usize
            && (0..).zip(&placed).all(|(place, object)| {
                holds_photo(&self.photos, place) == object.is::<glib::BoxedAnyObject>()
            });
        if same {
            return;
        }
        let scroll = self.grid_scroller.vadjustment();
        let part = scroll.value() / scroll.upper().max(1.0);
        let seen = (part * f64::from(self.photos.n_items())) as u32;
        let seen = (seen..self.photos.n_items())
            .find(|place| holds_photo(&self.photos, *place))
            .and_then(|place| self.photos.item(place));
        let chosen: HashSet<glib::Object> = selected_rows(&self.photo_selection)
            .into_iter()
            .map(|row| row.upcast())
            .collect();
        self.photos.splice(0, self.photos.n_items(), &placed);
        let selected = gtk::Bitset::new_empty();
        for (place, object) in (0..).zip(&placed) {
            if chosen.contains(object) {
                selected.add(place);
            }
        }
        if !chosen.is_empty() {
            let all = gtk::Bitset::new_range(0, placed.len() as u32);
            self.photo_selection.set_selection(&selected, &all);
        }
        let seen = seen.and_then(|seen| placed.iter().position(|object| *object == seen));
        if let Some(place) = seen.filter(|_| part > 0.0) {
            self.photo_grid
                .scroll_to(place as u32, gtk::ListScrollFlags::NONE, None);
        }
    }

    /// The place of the next photo of the grid, or of the one before.
    fn photo_beside(&self, place: u32, next: bool) -> Option<u32> {
        let photo = |place: &u32| holds_photo(&self.photos, *place);
        match next {
            true => (place + 1..self.photos.n_items()).find(photo),
            false => (0..place).rev().find(photo),
        }
    }

    /// Plays `sound`, unless the settings say not to.
    fn play(&self, sound: Sound) {
        if !self.settings.sound(sound) {
            return;
        }
        let file = Path::new(sound.file());
        if !file.is_file() {
            // No such sound on this system: its plain bell says it.
            gtk::prelude::WidgetExt::display(&self.window).beep();
            return;
        }
        let media = gtk::MediaFile::for_filename(file);
        let sender = self.sender.clone();
        media.connect_error_notify(move |media| {
            if let Some(error) = media.error() {
                post(
                    &sender,
                    Message::Log(format!("{}: {error}", tr("Could not play a sound"))),
                );
            }
        });
        media.play();
        *self.sound.borrow_mut() = Some(media);
    }

    /// The window that asks what to restore, while it is open.
    fn restore_window(&self) -> Option<Rc<RestoreWindow>> {
        let window = self.restore_window.borrow().upgrade();
        window.filter(|window| window.is_open())
    }

    /// Asks for a folder and sends what `chosen` makes of it.
    fn choose_folder(&self, title: String, chosen: fn(PathBuf) -> Message) {
        let dialog = gtk::FileDialog::builder().title(title).modal(true).build();
        let sender = self.sender.clone();
        dialog.select_folder(
            Some(&self.window),
            gio::Cancellable::NONE,
            move |result| match result {
                Ok(folder) => match folder.path() {
                    Some(path) => post(&sender, chosen(path)),
                    None => post(
                        &sender,
                        Message::Notice(format!(
                            "{}: {}",
                            folder.uri(),
                            tr("connect this folder in Files first")
                        )),
                    ),
                },
                // Closing the dialog without choosing is not a failure.
                Err(error) if error.kind::<gtk::DialogError>().is_some() => {}
                Err(error) => post(&sender, Message::Notice(error.to_string())),
            },
        );
    }

    /// Opens the folder as a drive, after asking when it holds no library yet.
    fn drive_chosen(self: &Rc<Self>, root: PathBuf) {
        if Library::exists(&root) {
            self.handle(Message::OpenLibrary(root));
            return;
        }
        let mut detail = format!(
            "{}\n\n{}",
            root.display(),
            tr(
                "rangée will create a hidden .rangee folder in it and put the photos you import in Year/Month/Album folders. Nothing already in the folder is changed."
            )
        );
        if is_remote(&root) {
            detail = format!("{detail}\n\n{}", remote_warning());
        }
        let (cancel, accept) = (tr("Cancel"), tr("Use this folder"));
        let dialog = gtk::AlertDialog::builder()
            .message(tr("Use this folder as the working drive?"))
            .detail(detail)
            .buttons([cancel.as_str(), accept.as_str()])
            .cancel_button(0)
            .default_button(1)
            .modal(true)
            .build();
        let sender = self.sender.clone();
        dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |answer| {
            if matches!(answer, Ok(1)) {
                post(&sender, Message::OpenLibrary(root));
            }
        });
    }

    /// What tells this computer from the others, on the drives it uses.
    fn computer(&self) -> Option<String> {
        match self.settings.computer() {
            Ok(computer) => Some(computer),
            Err(error) => {
                self.say(&format!("{}: {error}", tr("Could not save the settings")));
                None
            }
        }
    }

    /// Takes the mark of this computer off the active working drive, when
    /// there is one: it is no longer worked on from here.
    fn release_drive(&self) {
        if let (Some(root), Some(computer)) = (self.library_root(), self.computer())
            && let Err(error) = rangee_core::in_use::release(&root, &computer)
        {
            self.say(&error.to_string());
        }
    }

    /// Asks whether to use a drive that another computer marked as in use.
    fn ask_to_take(&self, root: &Path, mark: &rangee_core::in_use::InUse) {
        let (cancel, accept) = (tr("Cancel"), tr("Use it anyway"));
        let dialog = gtk::AlertDialog::builder()
            .message(tr("Another computer is marked as using this working drive"))
            .detail(format!(
                "{}\n{}\n\n{}",
                root.display(),
                in_use_by(mark),
                tr(
                    "If rangée is still open on this drive there, using it here as well could damage what rangée keeps on it. If that computer is off, or rangée stopped there without closing, the drive can be used here."
                )
            ))
            .buttons([cancel.as_str(), accept.as_str()])
            .cancel_button(0)
            .default_button(0)
            .modal(true)
            .build();
        let (sender, root) = (self.sender.clone(), root.to_path_buf());
        dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |answer| {
            if matches!(answer, Ok(1)) {
                post(&sender, Message::OpenLibraryAnyway(root));
            }
        });
    }

    /// Works on the drive at `root` from now on, unless another computer
    /// does, which is then asked about.
    fn switch_to(self: &Rc<Self>, root: &Path) {
        self.open_library(root, Taking::Asked);
        self.volumes_changed();
        self.show_current();
    }

    /// Asks what to do before working on the copy at `to`, when it is not the
    /// same as the active drive. Tells whether it asked.
    fn ask_to_switch(&self, to: &Path) -> bool {
        self.not_compared.replace(None);
        let state = self.state.borrow();
        let Some(library) = &state.library else {
            return false;
        };
        let (from, active) = (library.root(), library.identity());
        // Of another library, or one to be made: there is nothing to compare.
        let same_library =
            |other: &Identity| other.library == active.library && other.copy != active.copy;
        if !matches!(Identity::read(to), Ok(Some(other)) if same_library(&other)) {
            return false;
        }
        let names = (folder_name(from), folder_name(to));
        if !Library::exists(from) {
            let last = self.checked(rangee_core::synced::with(to, &active.copy));
            let short = tr("Not compared with “{}”, which is away").replace("{}", &names.0);
            let whole = format!("{short}. {}", last_synced(last.as_deref()));
            self.log_line(&whole);
            self.not_compared.replace(Some((short, whole)));
            return false;
        }
        let compared = state.differences.get(to);
        if matches!(compared, Some(Ok(found)) if found.differences.is_empty()) {
            return false;
        }
        let dialog = adw::AlertDialog::new(
            Some(&tr("Work on “{}”?").replace("{}", &names.1)),
            Some(&before_switching(&names.0, &names.1, compared)),
        );
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("now", &tr("Switch now"));
        dialog.add_response("sync", &tr("Sync, then switch"));
        dialog.set_response_appearance("sync", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("sync"));
        dialog.set_close_response("cancel");
        let (sender, to) = (self.sender.clone(), to.to_path_buf());
        dialog.connect_response(None, move |_, response| match response {
            "now" => post(&sender, Message::SwitchNow(to.clone())),
            "sync" => post(&sender, Message::SyncThenSwitch(to.clone())),
            _ => post(&sender, Message::SwitchDeclined),
        });
        dialog.present(Some(&self.window));
        true
    }

    fn open_library(self: &Rc<Self>, root: &Path, taking: Taking) {
        let Some(computer) = self.computer() else {
            return;
        };
        if taking != Taking::Decided {
            match rangee_core::in_use::read(root) {
                Ok(Some(mark)) if mark.computer != computer => {
                    return match taking {
                        Taking::Asked => self.ask_to_take(root, &mark),
                        _ => self.say(&format!(
                            "{}: {}",
                            folder_name(root),
                            tr("marked as in use by another computer; open it from the home page to use it here")
                        )),
                    };
                }
                Ok(_) => {}
                Err(error) => return self.say(&error.to_string()),
            }
        }
        match Library::open_or_create(root) {
            Ok(library) => {
                // The drive used until now is no longer.
                self.release_drive();
                let name = glib::host_name();
                if let Err(error) = rangee_core::in_use::mark(root, &computer, &name) {
                    self.say(&error.to_string());
                }
                self.state.borrow_mut().library = Some(library);
                if let Err(error) = self.settings.remember_drive(root) {
                    self.say(&format!("{}: {error}", tr("Could not save the settings")));
                }
                if is_remote(root) {
                    self.log_line(&remote_warning());
                }
                self.start_sync(false);
                self.resume_unfinished(root);
                post(&self.sender, Message::CheckHealth);
            }
            Err(error) => self.say(&error.to_string()),
        }
    }

    /// Asks the system to eject the volume holding `root`, or to unmount it
    /// when it cannot be ejected. The system refuses while files are in use.
    fn eject(&self, root: &Path) {
        let failed = |error: glib::Error| format!("{}: {error}", tr("Could not eject the drive"));
        let mount = match gio::File::for_path(root).find_enclosing_mount(gio::Cancellable::NONE) {
            Ok(mount) => mount,
            Err(error) => return self.say(&failed(error)),
        };
        let sender = self.sender.clone();
        let name = folder_name(root);
        let done = move |result: Result<(), glib::Error>| {
            post(
                &sender,
                Message::Notice(match result {
                    Ok(()) => format!("{name}: {}", tr("ejected, it can be unplugged")),
                    Err(error) => failed(error),
                }),
            );
        };
        let (flags, nobody) = (gio::MountUnmountFlags::NONE, gio::MountOperation::NONE);
        if mount.can_eject() {
            mount.eject_with_operation(flags, nobody, gio::Cancellable::NONE, done);
        } else {
            mount.unmount_with_operation(flags, nobody, gio::Cancellable::NONE, done);
        }
    }

    // ----- pages -------------------------------------------------------

    fn show_current(self: &Rc<Self>) {
        let place = self.state.borrow().history.current().clone();
        if let Some(album) = place.album_key()
            && album != self.settings.last_album()
            && let Err(error) = self.settings.set_last_album(&album)
        {
            self.say(&format!("{}: {error}", tr("Could not save the settings")));
        }
        if self.album_shown().is_some() {
            // The right panel tells how it is backed up.
            self.sum_albums();
        }
        let needs_drive = !matches!(place, Place::Home | Place::Settings | Place::Import);
        let page = if needs_drive && self.library_root().is_none() {
            self.fill_home();
            "home"
        } else {
            match &place {
                Place::Home => {
                    // What was sorted or thrown away since may change them.
                    self.memories_asked.replace(None);
                    self.fill_home();
                    "home"
                }
                Place::Year(_) | Place::Month(..) => {
                    // All the photos of the folders under it.
                    let inside = folders_in(&self.albums(), &place);
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(inside.iter().try_fold(Vec::new(), |mut photos, folder| {
                            photos.extend(library.photos_in_album(&folder.relative_path())?);
                            Ok(photos)
                        }))
                    };
                    let title = match &place {
                        Place::Month(year, month) => month_label(*year, *month),
                        Place::Year(year) => format!("{year:04}"),
                        _ => unreachable!("only a year or a month comes here"),
                    };
                    self.fill_photos(&title, photos);
                    "photos"
                }
                Place::AlbumFolder(folder) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_under(folder))
                    };
                    self.fill_photos(&self.album_folder_title(folder), photos);
                    "photos"
                }
                Place::Album(album) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_in_album(&album.relative_path()))
                    };
                    self.fill_photos(&album.label(), photos);
                    "photos"
                }
                Place::Timeline => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_newest_first())
                    };
                    self.fill_listed(&tr("Timeline"), with_days(photos));
                    "photos"
                }
                Place::Albums => {
                    self.sum_albums();
                    "albums"
                }
                Place::Memories => {
                    self.fill_memories();
                    "memories"
                }
                // Filled with the left panel, that shows the same keywords.
                Place::Keywords => "keywords",
                Place::TakenInYear(year) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_in_year(*year))
                    };
                    self.fill_photos(&format!("{year:04}"), photos);
                    "photos"
                }
                Place::TakenOn(day) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_on_day(*day))
                    };
                    self.fill_photos(&day.format("%Y-%m-%d").to_string(), photos);
                    "photos"
                }
                Place::TakenIn(year, month) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_in_month(*year, *month))
                    };
                    self.fill_photos(&month_label(*year, *month), photos);
                    "photos"
                }
                Place::People => {
                    let people = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.people().and_then(|people| {
                            people_lines(&people)
                                .into_iter()
                                .filter_map(|line| match line.place {
                                    Some(Place::Faces(
                                        set @ (FaceSet::Person(_) | FaceSet::Group(_)),
                                    )) => Some((line.label, line.photos, set)),
                                    _ => None,
                                })
                                .map(|(label, faces, set)| {
                                    let face = library.faces_in(&set)?.into_iter().next();
                                    let place = match &set {
                                        FaceSet::Person(name) => person_photos(name),
                                        _ => Place::Faces(set.clone()),
                                    };
                                    let label = format!(
                                        "{} ({})",
                                        label_markup(&label),
                                        faces.unwrap_or(0)
                                    );
                                    Ok(face.map(|face| (label, face.key, place, set)))
                                })
                                .filter_map(Result::transpose)
                                .collect::<rangee_core::Result<Vec<_>>>()
                        }))
                    };
                    let round = self.faces_round.get() + 1;
                    self.faces_round.set(round);
                    if let Some(root) = self.library_root() {
                        tasks::spawn_load_face_pictures(
                            self.sender.clone(),
                            Some(round),
                            root,
                            people.iter().map(|(_, face, ..)| face.clone()).collect(),
                        );
                    }
                    self.people_page.show(people);
                    "people"
                }
                Place::Faces(set) => {
                    let faces = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.faces_in(set))
                    };
                    let title = format!(
                        "{} — {} {}",
                        crate::place::face_set_label(set),
                        faces.len(),
                        tr("faces")
                    );
                    let round = self.faces_round.get() + 1;
                    self.faces_round.set(round);
                    if let Some(root) = self.library_root() {
                        tasks::spawn_load_face_pictures(
                            self.sender.clone(),
                            Some(round),
                            root,
                            faces.iter().map(|face| face.key.clone()).collect(),
                        );
                    }
                    self.faces_page.show(set, &title, faces);
                    "faces"
                }
                Place::Keyword(word) => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_with_keyword(word))
                    };
                    self.fill_photos(keywords::shown(word), photos);
                    "photos"
                }
                Place::KeywordGroup(branch, group) => {
                    let tree = self.keyword_tree();
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        let words: Vec<String> = self
                            .checked(library.keywords())
                            .into_iter()
                            .map(|(word, _)| word)
                            .filter(|word| {
                                let (of, inside) = tree.place(word);
                                of == *branch && (group.is_empty() || inside == group)
                            })
                            .collect();
                        self.checked(library.photos_with_keywords(&words))
                    };
                    let title = match group.as_str() {
                        "" => branch_name(*branch),
                        _ => group_name(group),
                    };
                    self.fill_photos(&title, photos);
                    "photos"
                }
                Place::Search(text) => {
                    // A search kept as a bookmark may no longer be one.
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(
                            Search::parse(text)
                                .map(|search| search.in_language(keywords::language()))
                                .and_then(|search| library.photos_matching(&search)),
                        )
                    };
                    self.fill_photos(&format!("{} {text}", tr("Search:")), photos);
                    "photos"
                }
                Place::TakenAt {
                    country,
                    city,
                    district,
                } => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_taken_in(
                            &self.place_language(),
                            country,
                            city.as_deref(),
                            district.as_deref(),
                        ))
                    };
                    let title = district
                        .clone()
                        .or_else(|| city.clone())
                        .unwrap_or_else(|| country_label(country));
                    self.fill_photos(&title, photos);
                    "photos"
                }
                Place::UnnamedPlaces => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_at_unnamed_places(&self.place_language()))
                    };
                    self.fill_photos(&tr("Not named yet"), photos);
                    "photos"
                }
                Place::NoPosition => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_without_position(self.longest_borrow()))
                    };
                    self.fill_photos(&tr("No position"), photos);
                    "photos"
                }
                Place::CanBorrow => {
                    let offered =
                        {
                            let state = self.state.borrow();
                            let library = state.library.as_ref().expect("checked above");
                            self.checked(library.photos_that_can_borrow(
                                self.longest_borrow(),
                                &self.place_language(),
                            ))
                        };
                    self.fill_listed(
                        &tr("Position can be borrowed"),
                        offered
                            .into_iter()
                            .map(|borrowable| {
                                let (latitude, longitude) = borrowable.position;
                                let place = match borrowable.place {
                                    Some(name) => name.label(),
                                    None => format!("{latitude:.4}, {longitude:.4}"),
                                };
                                ListedPhoto {
                                    photo: borrowable.photo,
                                    offer: Some((borrowable.position, place)),
                                    day: None,
                                    alike: None,
                                }
                            })
                            .collect(),
                    );
                    "photos"
                }
                Place::BorrowingRefused => {
                    let photos = {
                        let state = self.state.borrow();
                        let library = state.library.as_ref().expect("checked above");
                        self.checked(library.photos_refused_a_position())
                    };
                    self.fill_photos(&tr("Borrowed position refused"), photos);
                    "photos"
                }
                Place::Memory(subject) => {
                    self.fill_memory(subject);
                    "photos"
                }
                Place::Map => match (&self.map, self.library_root()) {
                    (Some(map), Some(root)) => {
                        let photos = {
                            let state = self.state.borrow();
                            let library = state.library.as_ref().expect("checked above");
                            self.checked(library.photos_on_map(&self.place_language()))
                        };
                        map.show(&root, photos);
                        "map"
                    }
                    _ => {
                        self.fill_home();
                        "home"
                    }
                },
                Place::Import => {
                    // Read again when a setting changed what a scan gives.
                    self.scan_selected_source(false);
                    self.selection_changed();
                    // A phone that could not be opened when it was plugged,
                    // held by another program then, is tried again here.
                    tasks::spawn_plugged(self.sender.clone());
                    "import"
                }
                Place::Verify => {
                    self.fill_verify();
                    "verify"
                }
                Place::Settings => {
                    self.fill_lenses();
                    self.weigh_copies();
                    self.sum_albums();
                    "settings"
                }
                Place::Help => unreachable!("it has a window, and is not gone to"),
            }
        };
        // A drive slides to its new place once, while it is looked at: not
        // again each time the home page is come back to.
        if page != "home" {
            self.home_places.borrow_mut().clear();
        }
        self.stack.set_visible_child_name(page);
        if page == "faces" {
            self.faces_page.focus();
        }
        self.position_bar.set_visible(
            page == "photos"
                && matches!(
                    place,
                    Place::NoPosition | Place::CanBorrow | Place::BorrowingRefused
                ),
        );
        self.borrow_buttons.set_visible(place == Place::CanBorrow);

        self.fill_sidebar();
        // Folders, albums and dates belong to a working drive.
        self.sidebar_scroller
            .set_sensitive(self.library_root().is_some());
        let state = self.state.borrow();
        self.back.set_sensitive(state.history.can_go_back());
        self.forward.set_sensitive(state.history.can_go_forward());
        let drive = self.drive_name();
        self.history.fill(
            state
                .history
                .visited()
                .into_iter()
                .map(|place| Line::to(place.trail(&drive), place, 0))
                .collect(),
        );
        drop(state);
        self.prompt.set_text(&place.trail(&drive));
        self.fill_bookmarks();
    }

    /// The value of a result, or nothing once its error is in the log:
    /// for what the page does without.
    fn logged<T: Default>(&self, about: &str, result: Result<T, String>) -> T {
        result.unwrap_or_else(|error| {
            self.log_line(&format!("{about}: {error}"));
            T::default()
        })
    }

    /// The memories of the day, none until they are known. Asks for them
    /// once a day for each drive.
    fn memories_of_the_day(&self) -> Vec<Remembered> {
        let Some(root) = self.library_root() else {
            return Vec::new();
        };
        let asked = Some((root.clone(), chrono::Local::now().date_naive()));
        if *self.memories_asked.borrow() != asked {
            self.memories_asked.replace(asked);
            tasks::spawn_remember(
                self.sender.clone(),
                root.clone(),
                self.place_language(),
                self.settings.alike_difference(),
            );
        }
        match self.memories.borrow().as_ref() {
            Some((of, memories)) if *of == root => memories.clone(),
            _ => Vec::new(),
        }
    }

    /// Fills the page of the memories of the day.
    fn fill_memories(&self) {
        let shown = self.memories_page.show(&self.memories_of_the_day());
        self.logged(&tr("Memories"), shown.map_err(|error| error.to_string()));
    }

    /// The row of the memories of the day, when there are some.
    fn memories_row(&self) -> Option<gtk::Box> {
        let memories = self.memories_of_the_day();
        if memories.is_empty() {
            return None;
        }
        match memories::row(&self.sender, &memories) {
            Ok(row) => {
                row.set_margin_top(HOME_PART_MARGIN);
                Some(row)
            }
            Err(error) => {
                self.log_line(&format!("{}: {error}", tr("Memories")));
                None
            }
        }
    }

    /// Shows the photos of a memory: at once for one of the day, else once
    /// they are picked again.
    fn fill_memory(&self, subject: &Subject) {
        let Some(root) = self.library_root() else {
            return;
        };
        let of_the_day = self.memories.borrow().as_ref().and_then(|(of, memories)| {
            let mut memories = memories.iter().map(|one| &one.memory);
            memories
                .find(|memory| *of == root && memory.subject == *subject)
                .cloned()
        });
        let known = match of_the_day {
            Some(memory) => Some(Some(memory)),
            None => self
                .recalled
                .borrow()
                .as_ref()
                .filter(|(of, about, _)| *of == root && about == subject)
                .map(|(.., memory)| memory.clone()),
        };
        if known.is_none() {
            tasks::spawn_recall(
                self.sender.clone(),
                root,
                self.place_language(),
                self.settings.alike_difference(),
                subject.clone(),
            );
        }
        let memory = known.flatten();
        let photos = match (&memory, self.state.borrow().library.as_ref()) {
            (Some(memory), Some(library)) => {
                self.checked(rangee_core::memories::photos_of(library, memory))
            }
            _ => Vec::new(),
        };
        let south = memory.is_some_and(|memory| memory.south);
        self.fill_photos(&memories::title(subject, south), photos);
    }

    fn fill_home(self: &Rc<Self>) {
        let since_shown = self
            .home_shown_at
            .get()
            .map_or(0, |at| at.elapsed().as_millis() as i64);
        // Where the items are now, to slide those that change place. Items
        // that were never laid out say nothing: the places known before stay.
        // Nor do items still falling into place.
        if !self.opening.borrow().is_going_on(since_shown) {
            let cards = self.home_cards.borrow();
            let laid_out = |card: &HomeCard| card.card.is_mapped() && card.card.width() > 0;
            if !cards.is_empty() && cards.iter().all(laid_out) {
                let place = |widget: &gtk::Widget| {
                    widget
                        .compute_point(&self.home, &gtk::graphene::Point::zero())
                        .map(|point| (point.x(), point.y()))
                };
                let places: Option<Vec<HomePlace>> = cards
                    .iter()
                    .map(|card| {
                        Some(HomePlace {
                            root: card.root.clone(),
                            slot: place(card.slot.upcast_ref())?,
                            card: place(card.card.upcast_ref())?,
                        })
                    })
                    .collect();
                if let Some(places) = places {
                    self.home_places.replace(places);
                }
            }
        }
        clear(&self.home);

        // The first line spans the page: the name on the left, what to do on
        // the right. Everything under it is centred.
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        let image = gtk::Image::new();
        image.set_pixel_size(LOGO_SIZE);
        // The logo's background takes the theme's main colour, the one of the
        // buttons next to it. The theme is only known once the picture is on
        // screen, and it tells that colour through the "logo" style.
        image.add_css_class("logo");
        // The animated logo plays once, when the home page first opens. The
        // page is drawn again whenever a drive has been read, so the logo
        // being played is kept and shown again as it is.
        let shown = self.state.borrow().logo_playing.clone();
        let first_time = !std::mem::replace(&mut self.state.borrow_mut().logo_played, true);
        let sender = self.sender.clone();
        image.connect_map(move |image| {
            if let Some(playing) = shown.borrow().as_ref() {
                image.set_paintable(Some(playing));
                return;
            }
            if first_time && let Some(clock) = image.frame_clock() {
                let animated = gtk::Svg::from_bytes(&recoloured(LOGO_ANIMATED, &image.color()));
                let failed = sender.clone();
                animated.connect_error(move |_, error| {
                    post(
                        &failed,
                        Message::Log(format!("{}: {error}", tr("Could not draw the logo"))),
                    );
                });
                animated.set_frame_clock(&clock);
                animated.play();
                image.set_paintable(Some(&animated));
                shown.replace(Some(animated));
                return;
            }
            match logo(LOGO_SIZE, image.scale_factor(), &image.color()) {
                Ok(logo) => image.set_paintable(Some(&logo)),
                Err(error) => post(
                    &sender,
                    Message::Log(format!("{}: {error}", tr("Could not draw the logo"))),
                ),
            }
        });
        head.append(&image);
        let name = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        name.append(&left_label("rangée", Some("title-1")));
        let version = left_label(env!("CARGO_PKG_VERSION"), Some("dim-label"));
        version.set_valign(gtk::Align::Baseline);
        name.append(&version);
        let licence = icon_button(
            &self.sender,
            "rangee-opensource-symbolic",
            tr("Free software: GNU General Public License, version 3 or later"),
            || Message::OpenLink(LICENCE.to_string()),
        );
        let source = text_button(&self.sender, tr("Source code"), || {
            Message::OpenLink(SOURCE_CODE.to_string())
        });
        source.set_tooltip_text(Some(SOURCE_CODE));
        source.add_css_class("flat");
        let open_source = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for link in [&licence, &source] {
            for class in ["source-link", "caption", "dim-label"] {
                link.add_css_class(class);
            }
            open_source.append(link);
        }
        let words = gtk::Box::new(gtk::Orientation::Vertical, 4);
        words.set_valign(gtk::Align::Center);
        words.set_hexpand(true);
        words.append(&name);
        words.append(&left_label(
            &tr("One photo software to import, sort, share, back up. Running on your laptop only."),
            Some("dim-label"),
        ));
        words.append(&open_source);
        head.append(&words);

        // The working drive comes first: nothing can be done without one.
        let actions = gtk::Box::new(gtk::Orientation::Vertical, 2);
        actions.set_valign(gtk::Align::Center);
        for (icon, label, tooltip, message) in [
            (
                "rangee-choose-drive-symbolic",
                tr("Select the working drive"),
                tr("Choose the drive or the folder where rangée keeps the photos"),
                (|| Message::ChooseDrive) as MessageMaker,
            ),
            (
                "rangee-import-card-symbolic",
                tr("Import to working drive"),
                tr("Copy photos from a card, a phone, a camera or a folder to the working drive"),
                || Message::Go(Place::Import),
            ),
            (
                "edit-copy-symbolic",
                tr("Make a synced copy…"),
                tr(
                    "Choose an empty folder, on another disk or a NAS, that becomes a second copy of the working drive",
                ),
                || Message::MakeCopy,
            ),
        ] {
            let button = labelled_button(&self.sender, icon, label, tooltip, message);
            // Links, as those at the foot of the page, one under the other.
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Start);
            // Their icons are small drawings: too fine for the usual size.
            button.add_css_class("home-action");
            actions.append(&button);
        }
        head.append(&actions);
        self.home.append(&head);
        // Kept while the page is made anew, with its numbers.
        let dashboard = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if let Some(before) = self.dashboard.root.parent().and_downcast::<gtk::Box>() {
            before.remove(&self.dashboard.root);
        }
        dashboard.append(&self.dashboard.root);
        dashboard.set_margin_top(HOME_PART_MARGIN);
        self.home.append(&dashboard);
        let memories = self.memories_row();
        if let Some(row) = &memories {
            self.home.append(row);
        }

        let state = self.state.borrow();
        let open = state.library.as_ref().map(|l| l.root().to_path_buf());
        let active_library = state
            .library
            .as_ref()
            .map(|library| library.identity().library.as_str());

        let recents = self.settings.recent_drives();
        let elsewhere = self.settings.drives_elsewhere();
        let mut counted = Vec::new();
        let mut drives: Vec<HomeItem> = Vec::new();
        for root in working_drives(&recents, &state.libraries, &state.other_drives) {
            let connected = Library::exists(root);
            counted.push(tasks::ToCount {
                root: root.clone(),
                active: open.as_deref() == Some(root.as_path()),
                connected,
                elsewhere: elsewhere.contains(root),
            });
            // Without an active drive there is nothing to be synced with.
            let synced = connected
                && active_library.is_some()
                && matches!(
                    state.glances.get(root),
                    Some(Ok(glance)) if glance.library.as_deref() == active_library
                );
            let active = open.as_ref() == Some(root);
            let kind = drive_kind(root);
            // A network folder that is not connected can be: a disk that is
            // unplugged cannot.
            let reachable = !connected && network_address(root).is_some();
            let mut menu: Vec<ItemAction> = Vec::new();
            let mut buttons = Vec::new();
            let mut planned = Vec::new();
            if active {
                menu.push((tr("Open"), |_| Message::OpenLastAlbum));
                menu.push((tr("Import"), |_| Message::Go(Place::Import)));
                buttons.push((
                    "folder-open-symbolic",
                    tr("See the album you last opened on this drive"),
                ));
                buttons.push(("rangee-import-card-symbolic", tr("Import to working drive")));
                menu.push((tr("Back up now"), |_| Message::BackUp(None)));
            } else if connected {
                if synced {
                    menu.push((tr("Sync"), Message::SyncCopy));
                    buttons.push(("view-refresh-symbolic", tr(
                        "Sync with the active working drive: bring to each what the other has more, and what is said of the photos",
                    )));
                    menu.push((tr("See the albums"), |_| Message::Go(Place::Albums)));
                    menu.push((tr("Check"), Message::CheckCopy));
                    menu.push((tr("Settings"), Message::ShowCopy));
                } else {
                    // On a synced copy the switch is enough: Sync is the button.
                    buttons.push((
                        "rangee-choose-drive-symbolic",
                        tr("Make it the active working drive, where imports go"),
                    ));
                }
                menu.push((tr("Work on it"), Message::OpenLibrary));
                if open.is_some() && !synced {
                    menu.push((bring_label(), Message::BringFrom));
                    menu.push((empty_label(), Message::EmptyForTrip));
                }
            } else if reachable {
                menu.push((tr("Connect"), Message::ConnectDrive));
                buttons.push((
                    "network-server-symbolic",
                    tr("Connect to this network folder"),
                ));
            }
            // A network folder has no drive to report on.
            if connected && !is_remote(root) {
                menu.push((tr("Health reports…"), Message::ShowDriveHealth));
            }
            if connected {
                planned.push(tr("Speed test"));
            }
            if active {
                menu.push((tr("Stop working on it"), |_| Message::CloseDrive));
            }
            menu.push((tr("Remove from this list"), Message::RemoveDrive));
            drives.push(HomeItem {
                root,
                icon: drive_icon(kind),
                title: drive_title(kind),
                status: drive_status(kind, active, connected, synced),
                hint: (!connected).then(|| away_hint(kind)),
                glanced: connected,
                connected,
                synced: synced && !active,
                elsewhere: Some(elsewhere.contains(root)),
                // Known once it was looked at: until then it may be a copy.
                other_library: !active
                    && active_library.is_some()
                    && matches!(
                        state.glances.get(root),
                        Some(Ok(glance)) if glance.library.is_some() && !synced
                    ),
                corner: connected.then_some(Corner::Active(active)),
                pressed: if active {
                    Message::OpenLastAlbum
                } else if reachable {
                    Message::ConnectDrive(root.clone())
                } else {
                    Message::OpenLibrary(root.clone())
                },
                menu,
                buttons,
                planned,
            });
        }
        for root in &state.other_drives {
            let kind = drive_kind(root);
            drives.push(HomeItem {
                root,
                icon: drive_icon(kind),
                title: drive_title(kind),
                status: tr("Connected, no rangée photos here"),
                hint: Some(tr("Turn on its switch to keep photos on it.")),
                glanced: false,
                connected: true,
                synced: false,
                other_library: false,
                elsewhere: None,
                corner: Some(Corner::Unused),
                pressed: Message::DriveChosen(root.clone()),
                menu: {
                    let mut menu: Vec<ItemAction> = vec![(tr("Work on it"), Message::DriveChosen)];
                    if open.is_some() {
                        menu.push((bring_label(), Message::BringFrom));
                        menu.push((empty_label(), Message::EmptyForTrip));
                    }
                    menu.push((tr("Remove from this list"), Message::RemoveDrive));
                    menu
                },
                buttons: vec![(
                    "rangee-choose-drive-symbolic",
                    tr("Make it the active working drive, where imports go"),
                )],
                planned: Vec::new(),
            });
        }
        let phones: Vec<PathBuf> = state
            .phones
            .iter()
            .map(|phone| phone.source().path)
            .collect();
        let phone_covers: HashMap<&Path, &[Thumbnail]> = phones
            .iter()
            .map(PathBuf::as_path)
            .zip(state.phones.iter().map(|phone| phone.covers.as_slice()))
            .collect();
        let mut cards: Vec<HomeItem> = state
            .cards
            .iter()
            .map(|root| HomeItem {
                root,
                icon: "media-flash-symbolic",
                title: tr("Source drive"),
                status: tr("Connected"),
                hint: None,
                glanced: true,
                connected: true,
                synced: false,
                other_library: false,
                elsewhere: None,
                corner: Some(Corner::Source),
                pressed: Message::ImportFrom(root.clone()),
                menu: vec![
                    (tr("Import"), Message::ImportFrom),
                    (tr("Eject"), Message::EjectSource),
                    (tr("Health reports…"), Message::ShowCardHealth),
                ],
                buttons: vec![
                    (
                        "rangee-import-card-symbolic",
                        tr("Choose what to import from it"),
                    ),
                    (
                        "media-eject-symbolic",
                        tr("Eject this drive, to unplug it safely"),
                    ),
                ],
                planned: vec![tr("Speed test")],
            })
            .collect();
        cards.extend(phones.iter().map(|name| HomeItem {
            root: name,
            icon: "phone-symbolic",
            title: tr("Phone or camera by USB"),
            status: tr("Connected"),
            hint: None,
            glanced: false,
            connected: true,
            synced: false,
            other_library: false,
            elsewhere: None,
            corner: Some(Corner::Source),
            pressed: Message::ImportFrom(name.clone()),
            menu: vec![(tr("Import"), Message::ImportFrom)],
            buttons: vec![(
                "rangee-import-card-symbolic",
                tr("Choose what to import from it"),
            )],
            planned: Vec::new(),
        }));

        // One wall for both: there is usually one drive and one card, and
        // each item says which it is.
        let mut wanted = Vec::new();
        let (mut to_compare, mut to_count) = (Vec::new(), Vec::new());
        let wall = gtk::FlowBox::new();
        wall.add_css_class("home-wall");
        wall.set_selection_mode(gtk::SelectionMode::None);
        // The buttons at the foot of the cards stretch them to the tallest,
        // not to the height of the page.
        wall.set_vexpand(false);
        // One size for all, on every row.
        wall.set_homogeneous(true);
        wall.set_column_spacing(CARD_GAP);
        wall.set_row_spacing(CARD_GAP);
        wall.set_margin_top(HOME_PART_MARGIN);
        let items = drives
            .into_iter()
            .map(|item| (item, false))
            .chain(cards.into_iter().map(|item| (item, true)));
        let mut shown = Vec::new();
        let mut pictures = Vec::new();
        let (mut widgets, mut names) = (Vec::new(), Vec::new());
        let mut fall = |widget: &gtk::Widget, item: &Path| {
            widgets.push(widget.clone());
            names.push(item.to_path_buf());
        };
        fall(dashboard.upcast_ref(), Path::new("dashboard"));
        if let Some(row) = &memories {
            fall(row.upcast_ref(), Path::new("memories"));
        }
        for (item, card) in items {
            let glance = state.glances.get(item.root);
            if item.glanced && glance.is_none() {
                wanted.push((item.root.to_path_buf(), card));
            }
            if item.synced && !state.differences.contains_key(item.root) {
                to_compare.push(item.root.to_path_buf());
            }
            if item.other_library && !state.to_bring.contains_key(item.root) {
                to_count.push(item.root.to_path_buf());
            }
            let root = item.root.to_path_buf();
            let kept;
            let covers = match phone_covers.get(item.root) {
                Some(covers) => covers,
                None if card => &[][..],
                None => {
                    kept = self.kept_covers(&root.display().to_string());
                    &kept
                }
            };
            let covers = match glance {
                Some(Ok(glance)) => &glance.covers,
                _ => covers,
            };
            let tiles = match &item.hint {
                Some(hint) if covers.is_empty() => away_tiles(item.icon, hint),
                _ => self.cover_tiles(covers, &root.display().to_string()),
            };
            let active = matches!(item.corner, Some(Corner::Active(true)));
            let card = self.home_card(item, glance, &tiles);
            pictures.push(tiles);
            card.set_hexpand(true);
            // The slot stays in its place of the wall while the card slides
            // to it.
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            slot.append(&card);
            fall(slot.upcast_ref(), &root);
            wall.insert(&slot, -1);
            // Its trash is right beside the active drive.
            if active && let Some(card) = self.trash_card(&root) {
                fall(card.upcast_ref(), Path::new("trash"));
                wall.insert(&card, -1);
            }
            shown.push(HomeCard { root, slot, card });
        }
        for storage in self.settings.storages().iter().filter(|one| one.is_named()) {
            let card = self.backup_card(storage, active_library);
            fall(
                card.upcast_ref(),
                Path::new(&format!("online-backup-{}", storage.id)),
            );
            wall.insert(&card, -1);
        }
        // A place photos are published to is no drive, and is listed after
        // them once it is set up.
        let immich = self.settings.immich_address();
        if !immich.is_empty() {
            let sent = state.library.as_ref().map(|library| {
                self.checked(library.published())
                    .iter()
                    .filter(|(_, _, published)| published.service == rangee_core::immich::NAME)
                    .count()
            });
            // Immich is asked what it holds, whatever drive is active: its
            // photos are there when the drives are not.
            let key_saved = self.settings.immich_key_saved();
            if key_saved && !self.immich_asked.replace(true) {
                tasks::spawn_immich_glance(self.sender.clone(), immich.clone());
            }
            let held = self.immich_held.borrow();
            let card = self.publishing_card("Immich", &immich, key_saved, held.as_ref(), sent);
            fall(card.upcast_ref(), Path::new(&immich));
            wall.insert(&card, -1);
        }
        // No place is left empty at the end of the row: the cards share it.
        let count = wall.observe_children().n_items();
        if let [tiles] = &pictures[..]
            && count == 1
            && tiles.observe_children().n_items() == 4
        {
            in_a_row(tiles);
        }
        wall.set_max_children_per_line(count.clamp(1, MAX_CARDS_PER_ROW));
        self.home.append(&wall);
        // What is planned beside the drives.
        let coming = adw::WrapBox::new();
        coming.set_child_spacing(8);
        coming.set_line_spacing(6);
        coming.set_halign(gtk::Align::Center);
        for label in [tr("Browse the backup"), tr("Wikimedia Commons")] {
            coming.append(&later_button(&label));
        }
        self.home.append(&coming);
        let mut falling = String::new();
        let waits = self.opening.borrow_mut().waits(&names, since_shown);
        for (widget, wait) in widgets.iter().zip(waits) {
            if let Some(wait) = wait {
                let class = format!("fall-{}", falling.len());
                falling.push_str(&opening::rule(&class, wait));
                widget.add_css_class(&class);
            }
        }
        self.slide(&shown, falling);
        self.home_cards.replace(shown);
        if recents.is_empty() && state.libraries.is_empty() && state.other_drives.is_empty() {
            let hint = left_label(
                &tr(
                    "Start by choosing the working drive: the external disk or the folder that will hold your photos.",
                ),
                Some("dim-label"),
            );
            hint.set_halign(gtk::Align::Center);
            self.home.append(&hint);
        }
        drop(state);
        self.glance_at(wanted);
        self.dashboard.root.set_visible(!counted.is_empty());
        if self.tally_wanted.replace(false) {
            self.sum_albums();
            let question = self.tally_question.get() + 1;
            self.tally_question.set(question);
            self.tally_asked_of.replace(open.clone());
            tasks::spawn_tally(
                self.sender.clone(),
                counted,
                open.clone(),
                self.settings.storages(),
                self.place_language(),
                question,
            );
        }
        if let Some(here) = open {
            let mut state = self.state.borrow_mut();
            let round = state.glance_round;
            for there in to_compare {
                if state.comparing.insert(there.clone()) {
                    tasks::spawn_compare(self.sender.clone(), here.clone(), there, round);
                }
            }
            for there in to_count {
                if state.comparing.insert(there.clone()) {
                    tasks::spawn_count_to_bring(self.sender.clone(), here.clone(), there, round);
                }
            }
        }

        // The box spans the page; the bulb and its advice sit in its middle.
        let tip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        tip.add_css_class("tip");
        let centred = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        centred.set_halign(gtk::Align::Center);
        centred.set_hexpand(true);
        let bulb = gtk::Image::from_icon_name("rangee-tip-symbolic");
        bulb.set_pixel_size(24);
        bulb.add_css_class("tip-bulb");
        centred.append(&bulb);
        let advice = left_label(&self.tip, None);
        advice.set_wrap(true);
        centred.append(&advice);
        tip.append(&centred);
        tip.set_margin_top(12);
        self.home.append(&tip);

        let links = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        links.set_halign(gtk::Align::Center);
        for (icon, label, tooltip, message) in [
            (
                "help-browser-symbolic",
                tr("Documentation"),
                tr("Read how rangée works"),
                (|| Message::Go(Place::Help)) as MessageMaker,
            ),
            (
                "rangee-settings-symbolic",
                tr("Settings"),
                tr("Choose how rangée looks and behaves"),
                || Message::Go(Place::Settings),
            ),
        ] {
            let link = labelled_button(&self.sender, icon, label, tooltip, message);
            link.add_css_class("flat");
            links.append(&link);
        }
        self.home.append(&links);
    }

    /// Has Immich asked again what it holds, the next time the home page
    /// shows it.
    fn forget_immich(&self) {
        self.immich_held.replace(None);
        self.immich_asked.set(false);
    }

    /// Offers what can be done with the item of a card, under what is said
    /// of it: the usual in buttons, all of it in a menu, which a right click
    /// opens too.
    fn offer(&self, card: &gtk::Overlay, whole: &gtk::Box, root: &Path, offered: CardOffer) {
        let entries = gio::Menu::new();
        let actions = gio::SimpleActionGroup::new();
        let below = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        below.add_css_class("card-buttons");
        below.set_valign(gtk::Align::End);
        below.set_vexpand(true);
        below.set_margin_top(6);
        below.set_margin_end(CARD_PADDING);
        below.set_margin_bottom(CARD_PADDING);
        below.set_margin_start(CARD_PADDING);
        for (index, (label, message)) in offered.menu.into_iter().enumerate() {
            let action = gio::SimpleAction::new(&index.to_string(), None);
            let (sender, root) = (self.sender.clone(), root.to_path_buf());
            action.connect_activate(move |_, _| post(&sender, message(root.clone())));
            actions.add_action(&action);
            let name = format!("item.{index}");
            entries.append(Some(&label), Some(&name));
            if let Some((icon, tooltip)) = offered.buttons.get(index) {
                let button = gtk::Button::new();
                button_face::dress(&button, icon, &label);
                button.set_action_name(Some(&name));
                button.set_tooltip_text(Some(tooltip));
                below.append(&button);
            }
        }
        if let Some(elsewhere) = offered.elsewhere {
            let action =
                gio::SimpleAction::new_stateful("elsewhere", None, &elsewhere.to_variant());
            let (sender, root) = (self.sender.clone(), root.to_path_buf());
            action.connect_activate(move |_, _| {
                post(&sender, Message::KeptElsewhere(root.clone()));
            });
            actions.add_action(&action);
            let said = gio::Menu::new();
            said.append(Some(&tr("Kept somewhere else")), Some("item.elsewhere"));
            entries.append_section(None, &said);
        }
        if !offered.planned.is_empty() {
            let later = gio::Menu::new();
            for label in &offered.planned {
                later.append_item(&planned(label));
            }
            entries.append_section(None, &later);
        }
        let more = gtk::MenuButton::new();
        button_face::dress_menu(&more, "view-more-symbolic", &tr("More"));
        more.set_tooltip_text(Some(&tr("Everything that can be done with it")));
        more.set_menu_model(Some(&entries));
        below.append(&more);
        whole.append(&below);
        card.insert_action_group("item", Some(&actions));
        let menu = gtk::PopoverMenu::from_model(Some(&entries));
        menu.set_parent(card);
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);
        let right_click = gtk::GestureClick::new();
        right_click.set_button(gdk::BUTTON_SECONDARY);
        right_click.connect_pressed(move |_, _, x, y| {
            menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            menu.popup();
        });
        card.add_controller(right_click);
    }

    /// The card of the trash of the active drive at `root`, laid out as the
    /// card of a drive: the photos in the trash of its albums, and those
    /// marked for it. It has its place before they are counted, for the cards
    /// to fall in their order; `None` when they could not be read.
    fn trash_card(&self, root: &Path) -> Option<gtk::Overlay> {
        let waiting = self.waiting.borrow();
        let counted = waiting.is_some();
        let waiting = match waiting.as_ref() {
            Some(waiting) => waiting.as_ref()?,
            None => &Waiting::default(),
        };
        let empty = waiting.marked + waiting.trashed == 0;
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.set_margin_top(CARD_PADDING);
        words.set_margin_start(CARD_PADDING);
        words.set_margin_end(CARD_PADDING);
        words.append(&card_line(&tr("Trash"), Some("heading")));
        let state = card_line(&tr("Of the active working drive"), None);
        state.set_margin_bottom(6);
        words.append(&state);
        words.append(&self.cover_tiles(&waiting.pictures, &tr("Trash")));
        let name = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        name.set_margin_top(6);
        name.set_margin_bottom(8);
        let icon = gtk::Image::from_icon_name("user-trash-symbolic");
        icon.set_pixel_size(DRIVE_ICON_SIZE);
        name.append(&icon);
        let identity = gtk::Box::new(gtk::Orientation::Vertical, 2);
        identity.set_valign(gtk::Align::Center);
        identity.append(&card_line(&folder_name(root), Some("heading")));
        let path = card_line(&root.display().to_string(), Some("caption"));
        path.add_css_class("dim-label");
        identity.append(&path);
        if waiting.trashed > 0 {
            identity.append(&card_line(&glib::format_size(waiting.bytes), None));
        }
        name.append(&identity);
        words.append(&name);
        if empty {
            let state = match counted {
                true => tr("The trash is empty"),
                false => tr("Counting the photos…"),
            };
            words.append(&card_line(&state, None));
        }
        for (count, what) in [
            (
                waiting.trashed,
                ngettext(
                    "photo in the trash",
                    "photos in the trash",
                    waiting.trashed as u32,
                ),
            ),
            (
                waiting.albums,
                ngettext(
                    "album has photos in the trash",
                    "albums have photos in the trash",
                    waiting.albums as u32,
                ),
            ),
            (
                waiting.marked,
                ngettext(
                    "photo marked for the trash",
                    "photos marked for the trash",
                    waiting.marked as u32,
                ),
            ),
        ] {
            if count > 0 {
                words.append(&card_line(&format!("{count} {what}"), None));
            }
        }

        let press = gtk::Button::new();
        press.set_child(Some(&words));
        press.add_css_class("card-press");
        // Marked photos are still in their albums: there is no trash to see.
        press.set_can_target(waiting.trashed > 0);
        press.set_focusable(waiting.trashed > 0);
        press.set_tooltip_text(Some(&tr(
            "See the photos in the trash of all the albums, put them back or delete them for good",
        )));
        let sender = self.sender.clone();
        press.connect_clicked(move |_| post(&sender, Message::ShowAllTrashes));
        let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
        whole.add_css_class("card");
        whole.add_css_class("trash");
        whole.append(&press);
        let card = gtk::Overlay::new();
        card.set_child(Some(&whole));

        if empty {
            return Some(card);
        }

        // The next step in a button, all of them in the menu.
        let mut menu: Vec<ItemAction> = Vec::new();
        let mut buttons = Vec::new();
        if waiting.marked > 0 {
            menu.push((tr("Move all to trash"), |_| Message::TrashAllMarked));
            menu.push((tr("Unmark all"), |_| Message::UnmarkAllMarked));
            buttons.push((
                "user-trash-symbolic",
                tr(
                    "Move the marked photos of all the albums to the trash of their album, from where they can be restored",
                ),
            ));
        } else {
            buttons.push((
                "user-trash-full-symbolic",
                tr(
                    "Delete for good every photo in the trash of the albums, after a question: they cannot be taken back afterwards",
                ),
            ));
        }
        if waiting.trashed > 0 {
            menu.push((tr("Empty the trash…"), |_| Message::EmptyAllTrashes));
            menu.push((tr("Restore all"), |_| Message::RestoreAllTrashed));
        }
        self.offer(
            &card,
            &whole,
            root,
            CardOffer {
                menu,
                buttons,
                elsewhere: None,
                planned: Vec::new(),
            },
        );
        Some(card)
    }

    /// The card of the encrypted backup online: where it is, when it was last
    /// done, and how many photos of the active drive it lacks.
    fn backup_card(&self, storage: &Storage, library: Option<&str>) -> gtk::Overlay {
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.set_margin_top(CARD_PADDING);
        words.set_margin_start(CARD_PADDING);
        words.set_margin_end(CARD_PADDING);
        words.append(&card_line(&tr("Online backup"), Some("heading")));
        let ready = storage.is_ready();
        let standing = backup_status::of_storage(storage, &self.underway);
        let state = card_line(
            &match storage.lacking {
                _ if !ready || storage.receives => backup_state(
                    ready,
                    standing,
                    storage.sends != rangee_core::backup::Albums::all(),
                    self.underway.to_send.borrow().get(&storage.id).copied(),
                ),
                Some(lacking) => Checked::AllBut(lacking).told(),
                None => tr("Filled by another container, not checked yet"),
            },
            None,
        );
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.set_margin_bottom(6);
        line.append(&standing.picture(&standing.told()));
        // Cut only when the card itself is too narrow.
        state.set_hexpand(true);
        line.append(&state);
        words.append(&line);
        let icon = "rangee-online-backup-symbolic";
        let encrypted = tr("Encrypted: only your passphrase opens it.");
        let covers = self.kept_covers(&storage.name());
        if covers.is_empty() {
            words.append(&away_tiles(icon, &encrypted));
        } else {
            let tiles = self.cover_tiles(&covers, &storage.name());
            tiles.set_tooltip_text(Some(&encrypted));
            words.append(&tiles);
        }
        let name = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        name.set_margin_top(6);
        name.set_margin_bottom(8);
        let picture = gtk::Image::from_icon_name(icon);
        picture.set_pixel_size(DRIVE_ICON_SIZE);
        name.append(&picture);
        let identity = gtk::Box::new(gtk::Orientation::Vertical, 2);
        identity.set_valign(gtk::Align::Center);
        identity.append(&card_line(&storage.bucket, Some("heading")));
        let path = card_line(&storage.address, Some("caption"));
        path.add_css_class("dim-label");
        identity.append(&path);
        name.append(&identity);
        words.append(&name);
        // Of another library, it says nothing of this one.
        let last = storage
            .last_backup
            .as_ref()
            .filter(|(of, _)| Some(of.as_str()) == library)
            .and_then(|(_, when)| local_time(when));
        if let Some(when) = last {
            words.append(&card_line(&format!("{} {when}", tr("Last backup:")), None));
        }
        words.append(&card_line(&self.underway.albums_told(storage), None));
        if let Some(cost) = self.underway.cost_told(storage) {
            let cost = card_line(&cost, None);
            cost.set_tooltip_text(Some(&cost::how()));
            words.append(&cost);
        }
        let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
        whole.add_css_class("card");
        whole.add_css_class("online-backup");
        whole.append(&words);
        let card = gtk::Overlay::new();
        card.set_child(Some(&whole));
        let settings: ItemAction = (tr("Settings"), |id| Message::ShowStorage(storage_in(&id)));
        let check: ItemAction = (tr("Check"), |id| Message::CheckStorage {
            id: storage_in(&id),
            again: 0,
        });
        let send: ItemAction = (tr("Back up now"), |id| {
            Message::BackUp(Some(storage_in(&id)))
        });
        let restore: ItemAction = (tr("Restore…"), |id| Message::Restore(storage_in(&id)));
        let albums: ItemAction = (tr("See the albums"), |_| Message::Go(Place::Albums));
        let bring_back = (
            "document-save-symbolic",
            tr("Bring back photos from this storage to an empty folder"),
        );
        let (menu, buttons) = if !ready {
            let finish = (tr("Finish setting up"), settings.1);
            let tooltip = tr("Open the settings of the backup, where what is lacking is typed");
            (vec![finish, albums], vec![(icon, tooltip)])
        } else if storage.receives {
            let tooltip = tr("Send online what the backup does not hold yet, encrypted");
            (
                vec![send, restore, albums, check, settings],
                vec![(icon, tooltip), bring_back],
            )
        } else {
            let tooltip =
                tr("Look at which photos this container holds, and count them in the 3-2-1 rule");
            (
                vec![check, restore, albums, settings],
                vec![("view-refresh-symbolic", tooltip), bring_back],
            )
        };
        self.offer(
            &card,
            &whole,
            // What the actions are about, which for a drive is its folder.
            Path::new(&storage.id.to_string()),
            CardOffer {
                menu,
                buttons,
                elsewhere: None,
                planned: Vec::new(),
            },
        );
        card
    }

    /// The card of a place photos are published to, laid out as the card
    /// of a drive: the latest photos it holds, its name, its address,
    /// whether its key is kept, how much it holds and how many photos of
    /// the active drive were sent there. Pressing it opens the settings,
    /// where it is set up.
    fn publishing_card(
        &self,
        name: &str,
        address: &str,
        key_saved: bool,
        held: Option<&Result<rangee_core::immich::Held, String>>,
        sent: Option<usize>,
    ) -> gtk::Button {
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for margin in [
            gtk::Box::set_margin_top,
            gtk::Box::set_margin_bottom,
            gtk::Box::set_margin_start,
            gtk::Box::set_margin_end,
        ] {
            margin(&words, CARD_PADDING);
        }
        words.append(&card_line(&tr("Sharing place"), Some("heading")));
        let state = card_line(
            &match held {
                Some(Ok(_)) => tr("Connected"),
                Some(Err(_)) => tr("Not connected"),
                None if key_saved => tr("Reading…"),
                None => tr("No key saved yet"),
            },
            None,
        );
        state.set_margin_bottom(6);
        words.append(&state);
        let covers = held
            .and_then(|held| held.as_ref().ok())
            .map(immich_covers)
            .unwrap_or_else(|| self.kept_covers(address));
        words.append(&self.cover_tiles(&covers, name));
        let identity = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let icon = gtk::Image::from_icon_name("rangee-network-drive-symbolic");
        icon.set_pixel_size(DRIVE_ICON_SIZE);
        identity.append(&icon);
        let named = gtk::Box::new(gtk::Orientation::Vertical, 2);
        named.set_valign(gtk::Align::Center);
        named.append(&card_line(name, Some("heading")));
        let path = card_line(address, Some("caption"));
        path.add_css_class("dim-label");
        named.append(&path);
        named.append(&card_line(
            &if key_saved {
                tr("Key saved")
            } else {
                tr("No key saved yet")
            },
            None,
        ));
        identity.append(&named);
        identity.set_margin_top(6);
        identity.set_margin_bottom(8);
        words.append(&identity);
        let holds = match held {
            Some(Ok(held)) => card_line(&holds_summary(held.count), None),
            Some(Err(error)) => {
                let line = card_line(error, Some("error"));
                line.set_tooltip_text(Some(error));
                line
            }
            None if key_saved => card_line(&tr("Reading…"), None),
            None => card_line("", None),
        };
        words.append(&holds);
        words.append(&card_line(
            &sent.map(sent_summary).unwrap_or_default(),
            None,
        ));

        let press = gtk::Button::new();
        press.set_child(Some(&words));
        press.add_css_class("card");
        press.add_css_class("publishing");
        press.set_tooltip_text(Some(&tr("Open the settings of sharing")));
        let sender = self.sender.clone();
        press.connect_clicked(move |_| post(&sender, Message::Go(Place::Settings)));
        press
    }

    /// Starts reading the drives and cards that the home page has not got yet.
    fn glance_at(&self, wanted: Vec<(PathBuf, bool)>) {
        let mut state = self.state.borrow_mut();
        let round = state.glance_round;
        for (root, card) in wanted {
            if state.glancing.insert(root.clone()) {
                tasks::spawn_glance(self.sender.clone(), root, card, round);
            }
        }
    }

    /// Drops what was read of the drives and cards: their content may have
    /// changed.
    fn forget_glances(&self) {
        let mut state = self.state.borrow_mut();
        state.glances.clear();
        state.glancing.clear();
        state.differences.clear();
        state.comparing.clear();
        state.to_bring.clear();
        state.alike_ranks = None;
        state.glance_round += 1;
        self.tally_wanted.set(true);
        self.copies_wanted.set(true);
    }

    /// The card of a drive or of a memory card: what it is, four previews,
    /// then its details. Pressing it opens the drive, or imports from the card.
    /// Makes the items that changed place slide from where they were to
    /// where they are, so that the eye can follow them. `rules` are the other
    /// styles of the items.
    fn slide(&self, shown: &[HomeCard], mut rules: String) {
        let before = self.home_places.borrow();
        // Only when the same items are shown again: the places of the wall
        // are then the same, and only who is where has changed.
        let same = before.len() == shown.len()
            && shown
                .iter()
                .all(|card| before.iter().any(|known| known.root == card.root));
        if same {
            for (index, card) in shown.iter().enumerate() {
                let Some(was) = before.iter().find(|known| known.root == card.root) else {
                    continue;
                };
                let slot = before[index].slot;
                let (across, down) = (was.card.0 - slot.0, was.card.1 - slot.1);
                if across.abs() < 1.0 && down.abs() < 1.0 {
                    continue;
                }
                let class = format!("slide-{index}");
                rules.push_str(&format!(
                    ".{class} {{ transform: translate({across:.1}px, {down:.1}px); }}\n"
                ));
                card.card.add_css_class(&class);
                // The card is drawn once where it was; from the next frame
                // on it travels to its place.
                let frames = Cell::new(0);
                card.card.add_tick_callback(move |card, _| {
                    frames.set(frames.get() + 1);
                    if frames.get() < 2 {
                        return glib::ControlFlow::Continue;
                    }
                    card.add_css_class("settle");
                    glib::ControlFlow::Break
                });
            }
        }
        // Last, so that it wins over where the card started from.
        rules.push_str(".settle { transform: none; transition: transform 400ms ease-in-out; }\n");
        self.slide_style.load_from_string(&rules);
    }

    /// The pictures kept of the card of a drive or of a sharing place, for
    /// when it cannot be read. They are read from this computer once.
    fn kept_covers(&self, of: &str) -> Vec<Thumbnail> {
        if let Some(kept) = self.kept_covers.borrow().get(of) {
            return kept.clone();
        }
        let kept = kept::covers(&kept::covers_folder(), of).unwrap_or_else(|error| {
            self.log_line(&format!("{of}: {error}"));
            Vec::new()
        });
        self.kept_covers
            .borrow_mut()
            .insert(of.to_string(), kept.clone());
        kept
    }

    /// Keeps the pictures of a card on this computer, when they changed.
    fn keep_covers(&self, of: &str, covers: &[Thumbnail]) {
        if self.kept_covers(of) == covers {
            return;
        }
        if let Err(error) = kept::keep_covers(&kept::covers_folder(), of, covers) {
            self.log_line(&format!("{of}: {error}"));
        }
        self.kept_covers
            .borrow_mut()
            .insert(of.to_string(), covers.to_vec());
    }

    /// Deletes the pictures kept of a card that is no longer to be shown.
    fn forget_covers(&self, of: &str) {
        if let Err(error) = kept::forget(&kept::covers_folder(), of) {
            self.log_line(&format!("{of}: {error}"));
        }
        self.kept_covers.borrow_mut().remove(of);
    }

    /// The four pictures of a card of the home page: those given, then
    /// empty squares. `of` names the card in the log when one cannot be shown.
    fn cover_tiles(&self, covers: &[Thumbnail], of: &str) -> gtk::Grid {
        let tiles = gtk::Grid::new();
        tiles.set_row_spacing(TILE_GAP as u32);
        tiles.set_column_spacing(TILE_GAP as u32);
        tiles.set_column_homogeneous(true);
        for index in 0..4 {
            let preview = covers.get(index).map(cover);
            let tile: gtk::Widget = match preview {
                Some(Ok(texture)) => {
                    let picture = gtk::Picture::for_paintable(&texture);
                    picture.set_content_fit(gtk::ContentFit::Cover);
                    // Laid over an empty box, which gives the size: a
                    // larger picture must not widen the card.
                    let framed = gtk::Overlay::new();
                    framed.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
                    framed.add_overlay(&picture);
                    // The rounded corners clip the picture.
                    framed.set_overflow(gtk::Overflow::Hidden);
                    framed.upcast()
                }
                other => {
                    if let Some(Err(error)) = other {
                        self.log_line(&format!("{of}: {error}"));
                    }
                    let empty = gtk::Image::from_icon_name("image-x-generic-symbolic");
                    empty.set_pixel_size(TILE_SIZE / 4);
                    empty.add_css_class("dim-label");
                    empty.add_css_class("empty");
                    empty.upcast()
                }
            };
            tile.add_css_class("home-tile");
            tile.set_size_request(TILE_SIZE, TILE_SIZE);
            tile.set_hexpand(true);
            tiles.attach(&tile, (index % 2) as i32, (index / 2) as i32, 1, 1);
        }
        tiles
    }

    /// The card of a drive or of a source, with its pictures: four of them,
    /// or what stands in their place.
    fn home_card(
        &self,
        item: HomeItem,
        glance: Option<&Result<Glance, String>>,
        tiles: &gtk::Grid,
    ) -> gtk::Overlay {
        let known = glance.and_then(|glance| glance.as_ref().ok());

        let name = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let icon = gtk::Image::from_icon_name(item.icon);
        icon.set_pixel_size(DRIVE_ICON_SIZE);
        name.append(&icon);
        // Beside the icon, which is as tall as the three: name, path, space.
        let identity = gtk::Box::new(gtk::Orientation::Vertical, 2);
        identity.set_valign(gtk::Align::Center);
        let named = folder_name(item.root);
        identity.append(&card_line(&named, Some("heading")));
        let whole = item.root.display().to_string();
        // A phone has a name and no path: it is not said twice.
        if whole != named {
            let path = card_line(&whole, Some("caption"));
            path.add_css_class("dim-label");
            identity.append(&path);
        }
        name.append(&identity);
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for margin in [
            gtk::Box::set_margin_top,
            gtk::Box::set_margin_bottom,
            gtk::Box::set_margin_start,
            gtk::Box::set_margin_end,
        ] {
            margin(&words, CARD_PADDING);
        }
        words.set_margin_bottom(0);
        words.append(&card_line(&item.title, Some("heading")));
        let state = card_line(&item.status, None);
        state.set_margin_bottom(6);
        if matches!(item.corner, Some(Corner::Active(true))) {
            state.add_css_class("accent");
        }
        words.append(&state);
        words.append(tiles);
        name.set_margin_top(6);
        name.set_margin_bottom(8);
        words.append(&name);
        match glance {
            Some(Ok(glance)) => {
                let space = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let room = card_line(
                    &format!(
                        "{}, {} {}",
                        glib::format_size(glance.total),
                        glib::format_size(glance.free),
                        tr("free")
                    ),
                    None,
                );
                room.set_hexpand(true);
                space.append(&room);
                space.append(&space_pie(used_share(glance.total, glance.free)));
                identity.append(&space);
                let dates = match (&glance.oldest_month, &glance.latest_day) {
                    (Some(oldest), Some(latest)) => format!("{oldest} → {latest}"),
                    _ => tr("No photo yet"),
                };
                words.append(&card_line(&dates, None));
            }
            Some(Err(error)) => words.append(&card_line(error, Some("error"))),
            None if item.glanced => words.append(&card_line(&tr("Reading…"), None)),
            None => {}
        }
        // Without pictures, it is written in their place.
        if let Some(hint) = &item.hint
            && tiles.observe_children().n_items() == 4
        {
            words.append(&card_line(hint, None));
        }
        if let Some((_, health, worries)) = self
            .state
            .borrow()
            .health
            .as_ref()
            .filter(|(of, _, _)| of == item.root)
        {
            let line = card_line(
                &health_summary(health, worries),
                (!worries.is_empty()).then_some("error"),
            );
            line.set_tooltip_text(Some(&health_details(health, worries)));
            words.append(&line);
        }
        if matches!(item.corner, Some(Corner::Active(true)))
            && let Some((short, whole)) = &*self.not_compared.borrow()
        {
            let line = card_line(short, None);
            line.set_tooltip_text(Some(whole));
            words.append(&line);
        }
        if matches!(item.corner, Some(Corner::Active(true))) && self.holds_some_only(item.root) {
            let state = self.state.borrow();
            // How many there are is known from the copies it was compared
            // with.
            let some = state
                .differences
                .values()
                .flatten()
                .filter_map(|found| found.differences.albums_here)
                .max_by_key(|some| some.all);
            let line = card_line(
                &some.map_or_else(|| tr("Holds only some albums"), albums_held),
                None,
            );
            line.set_tooltip_text(Some(&tr(
                "Another copy holds them all. What you import here goes there at the next sync.",
            )));
            words.append(&line);
        }
        if item.synced {
            if let Some(Ok(found)) = self.state.borrow().differences.get(item.root)
                && let Some(some) = found.differences.albums_there
            {
                let line = card_line(&albums_held(some), None);
                line.set_tooltip_text(Some(&tr(
                    "The active working drive holds them all. Choose those of the copy on the page of the albums.",
                )));
                words.append(&line);
            }
            let lines = match self.state.borrow().differences.get(item.root) {
                Some(Ok(found)) => differences_told(&found.differences)
                    .iter()
                    .map(|what| card_line(what, None))
                    .collect(),
                Some(Err(error)) => vec![card_line(error, Some("error"))],
                None => vec![card_line(
                    &tr("Comparing with the active working drive…"),
                    None,
                )],
            };
            for line in lines {
                line.set_tooltip_text(Some(&tr("What a sync would do")));
                words.append(&line);
            }
            if let Some(Ok(Compared {
                last_synced: Some(when),
                ..
            })) = self.state.borrow().differences.get(item.root)
            {
                words.append(&card_line(
                    last_synced(Some(when)).trim_end_matches('.'),
                    None,
                ));
            }
        }
        if item.other_library {
            let state = self.state.borrow();
            let (lines, class) = match state.to_bring.get(item.root) {
                Some(Ok((new, changed))) => (to_bring_lines(*new, *changed), None),
                Some(Err(error)) => (vec![error.clone()], Some("error")),
                None => (vec![tr("Comparing with the active working drive…")], None),
            };
            for text in lines {
                let line = card_line(&text, class);
                line.set_tooltip_text(Some(&tr(
                    "What this drive has that the active working drive lacks",
                )));
                words.append(&line);
            }
        }
        if let Some((albums, photos)) = known.and_then(|glance| glance.contents) {
            words.append(&card_line(
                &format!(
                    "{albums} {}, {photos} {}",
                    ngettext("album", "albums", albums as u32),
                    ngettext("photo", "photos", photos as u32),
                ),
                None,
            ));
        }

        let press = gtk::Button::new();
        press.set_child(Some(&words));
        press.add_css_class("card-press");
        // The buttons are under what is pressed, not in it.
        let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
        whole.append(&press);
        whole.add_css_class("card");
        // A colour tells at a glance where photos go from where they come.
        match item.corner {
            Some(Corner::Active(_) | Corner::Unused) => whole.add_css_class("working"),
            Some(Corner::Source) => whole.add_css_class("source"),
            None => whole.add_css_class("away"),
        }
        // Pressing a network folder connects it.
        press.set_sensitive(item.connected || matches!(item.pressed, Message::ConnectDrive(_)));
        let path = item.root.display().to_string();
        press.set_tooltip_text(Some(&if item.connected {
            path
        } else {
            let seen = tr("Not connected: its pictures are those of the last time it was");
            format!("{path}\n{seen}")
        }));
        let sender = self.sender.clone();
        let pressed = RefCell::new(Some(item.pressed));
        // The page is rebuilt after a press, and this button with it.
        press.connect_clicked(move |_| {
            if let Some(message) = pressed.borrow_mut().take() {
                post(&sender, message);
            }
        });

        let card = gtk::Overlay::new();
        card.set_child(Some(&whole));
        let (sender, root) = (self.sender.clone(), item.root.to_path_buf());
        let corner: Option<gtk::Widget> = match item.corner {
            Some(Corner::Active(active)) => {
                let switch = gtk::Switch::new();
                switch.set_active(active);
                switch.set_tooltip_text(Some(&tr(
                    "On: this is the active working drive, where imports go. Turning it off changes nothing on the drive and does not eject it.",
                )));
                switch.add_css_class("corner-switch");
                switch.connect_active_notify(move |switch| {
                    let message = if switch.is_active() {
                        Message::OpenLibrary(root.clone())
                    } else {
                        Message::CloseDrive
                    };
                    post(&sender, message);
                });
                Some(switch.upcast())
            }
            Some(Corner::Unused) => {
                let switch = gtk::Switch::new();
                switch.set_tooltip_text(Some(&tr(
                    "Turn this on to use this drive as the working drive, where imports go.",
                )));
                switch.add_css_class("corner-switch");
                switch.connect_active_notify(move |switch| {
                    if switch.is_active() {
                        // The question that follows may be declined: the
                        // switch goes on only once the drive is in use.
                        switch.set_active(false);
                        post(&sender, Message::DriveChosen(root.clone()));
                    }
                });
                Some(switch.upcast())
            }
            Some(Corner::Source) | None => None,
        };
        if let Some(corner) = corner {
            corner.set_halign(gtk::Align::End);
            corner.set_valign(gtk::Align::Start);
            corner.set_margin_top(CARD_PADDING);
            corner.set_margin_end(CARD_PADDING);
            card.add_overlay(&corner);
        }
        self.offer(
            &card,
            &whole,
            item.root,
            CardOffer {
                menu: item.menu,
                buttons: item.buttons,
                elsewhere: item.elsewhere,
                planned: item.planned,
            },
        );
        card
    }

    fn fill_photos(&self, title: &str, photos: Vec<PhotoRow>) {
        self.fill_listed(
            title,
            photos
                .into_iter()
                .map(|photo| ListedPhoto {
                    photo,
                    offer: None,
                    day: None,
                    alike: None,
                })
                .collect(),
        );
    }

    /// Reads what is said of the photos of the drive.
    fn read_said(&self) {
        let annotated = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.annotated()),
            None => Vec::new(),
        };
        *self.said.borrow_mut() = annotated
            .into_iter()
            .map(|(album, stem, said)| ((album, stem.to_lowercase()), said))
            .collect();
    }

    fn fill_listed(&self, title: &str, mut photos: Vec<ListedPhoto>) {
        let by_day = photos.iter().any(|listed| listed.day.is_some());
        let all = photos.len();
        let videos = photos
            .iter()
            .filter(|listed| is_video(&listed.photo))
            .count();
        let shown = self.settings.shown_kinds();
        photos.retain(|listed| shown.show(is_video(&listed.photo)));
        let contents = listed_contents((all - videos) as u32, videos as u32, shown);
        self.close_viewer();
        // The pictures read for the photos listed until now are dropped;
        // each album is read when the grid comes to show one of its photos.
        self.photo_round.fetch_add(1, Ordering::Relaxed);
        self.pictures.borrow_mut().clear();
        self.read_said();
        let own_stars = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.automatic_stars()),
            None => Vec::new(),
        };
        *self.own_stars.borrow_mut() = own_stars
            .into_iter()
            .map(|(album, stem, stars)| ((album, stem.to_lowercase()), stars))
            .collect();
        {
            // 0 for the photos not processed yet; a video never is.
            let mut own_stars = self.own_stars.borrow_mut();
            for listed in photos.iter().filter(|listed| !is_video(&listed.photo)) {
                own_stars.entry(picture_key(&listed.photo)).or_insert(0);
            }
        }
        *self.lens_check.borrow_mut() = self.read_lens_check();
        let (filtering, shown) = self.filter(&mut photos);
        let contents = if filtering {
            tr("{shown} of {all}")
                .replace("{shown}", &photos.len().to_string())
                .replace("{all}", &contents)
        } else {
            contents
        };
        self.photos_title.set_text(&format!("{title} — {contents}"));
        self.page.replace(Page {
            title: title.to_string(),
            contents,
            photos: shown,
        });
        if by_day {
            tell_days(&mut photos);
        }
        let albums: HashSet<&str> = photos
            .iter()
            .map(|listed| listed.photo.album.as_str())
            .collect();
        self.fill_grid_quality(&albums);
        let with_face = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.photos_with_a_face()),
            None => Vec::new(),
        };
        *self.with_face.borrow_mut() = with_face
            .into_iter()
            .map(|(album, stem)| (album, stem.to_lowercase()))
            .collect();
        let described_by = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.described_by()),
            None => Vec::new(),
        };
        *self.described_by.borrow_mut() = described_by
            .into_iter()
            .map(|(album, stem, model)| ((album, stem.to_lowercase()), model))
            .collect();
        let published = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.published()),
            None => Vec::new(),
        };
        let mut by_photo: HashMap<(String, String), Vec<Published>> = HashMap::new();
        for (album, stem, published) in published {
            by_photo
                .entry((album, stem.to_lowercase()))
                .or_default()
                .push(published);
        }
        *self.published.borrow_mut() = by_photo;
        let others = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.other_sidecars()),
            None => Vec::new(),
        };
        let mut by_photo: HashMap<(String, String), Vec<String>> = HashMap::new();
        for (album, stem, name) in others {
            by_photo
                .entry((album, stem.to_lowercase()))
                .or_default()
                .push(name);
        }
        let exported = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.exports()),
            None => Vec::new(),
        };
        let mut exports: HashMap<(String, String), Vec<String>> = HashMap::new();
        let mut with_export = HashSet::new();
        for (album, stem, name) in exported {
            let key = (album, stem.to_lowercase());
            with_export.insert(key.clone());
            // The others are known, and not shown: the viewer reads
            // these formats only.
            if matches!(Kind::of(&name), Kind::Jpeg | Kind::Heif) {
                exports.entry(key).or_default().push(name);
            }
        }
        let groups = match self.state.borrow().library.as_ref() {
            Some(library) => self.checked(library.alike_photos(self.settings.alike_difference())),
            None => Vec::new(),
        };
        let mut photos = tell_alike(photos, &groups, self.settings.group_alike());
        for listed in &mut photos {
            let key = picture_key(&listed.photo);
            let has_xmp = self.said.borrow().contains_key(&key) || by_photo.contains_key(&key);
            listed.photo.formats = formats_label(
                &listed.photo.formats,
                has_xmp,
                with_export.contains(&key),
                self.published.borrow().contains_key(&key),
            );
        }
        *self.other_sidecars.borrow_mut() = by_photo;
        *self.exports.borrow_mut() = exports;
        // All at once: told of each photo in turn, the grid takes longer
        // for each one more, and a long list takes minutes.
        let rows: Vec<glib::BoxedAnyObject> =
            photos.into_iter().map(glib::BoxedAnyObject::new).collect();
        self.photos
            .splice(0, self.photos.n_items(), &self.placed(&rows));
        self.fill_info();
        self.show_marks();
        self.show_day();
    }

    fn read_lens_check(&self) -> LensCheck {
        let state = self.state.borrow();
        let Some(library) = state.library.as_ref() else {
            return LensCheck::default();
        };
        let key = |album: String, stem: &str| (album, stem.to_lowercase());
        LensCheck {
            written: self
                .checked(library.photos_without_contacts())
                .into_iter()
                .map(|(album, stem, lens)| (key(album, &stem), lens))
                .collect(),
            doubts: self
                .checked(library.lens_doubts())
                .into_iter()
                .map(|doubt| (key(doubt.album.clone(), &doubt.stem), doubt))
                .collect(),
            known: self.checked(library.lenses_without_contacts()),
        }
    }

    /// Asks again over the photos on screen, now that one was answered: the
    /// answer may settle those taken along with it.
    fn show_lens_questions(&self) {
        let check = self.lens_check.borrow();
        for (key, picture) in &self.pictures.borrow().shown {
            let question = picture
                .upgrade()
                .and_then(|picture| over_picture(&picture, "lens-question"));
            if let Some(question) = question {
                show_lens_question(&question, &check, key, &self.sender);
            }
        }
    }

    /// Tells in the panel which of the selected photos probably name the wrong
    /// lens, and offers to say which one it was. Only when the camera knew
    /// nothing of the lens of any of them.
    fn fill_lens_check(&self) {
        let check = self.lens_check.borrow();
        let photos = self.selected_photos();
        let key = |photo: &(String, String)| (photo.0.clone(), photo.1.to_lowercase());
        if !photos
            .iter()
            .all(|photo| check.written.contains_key(&key(photo)))
        {
            return;
        }
        let section = self.info_section("camera");
        let doubted: Vec<&(String, String)> = photos
            .iter()
            .filter(|photo| check.doubts.contains_key(&key(photo)))
            .collect();
        let doubts = || doubted.iter().map(|photo| &check.doubts[&key(photo)]);
        if let Some(first) = doubts().next() {
            let mut lines = Vec::new();
            if photos.len() > 1 {
                lines.push(
                    tr("{shown} of {all}")
                        .replace("{shown}", &doubted.len().to_string())
                        .replace("{all}", &photos.len().to_string()),
                );
            }
            if doubts().all(|doubt| doubt.reason == first.reason) {
                lines.push(doubt_text(first.reason));
            }
            section.append(&info_line(
                &tr("Probably wrong lens"),
                &Shared::Same(lines.join("\n")),
            ));
        }
        section.append(&lens_answers(&check, &photos, &self.sender));
    }

    /// Asks for a lens no photo names yet, and says that it took these.
    fn ask_new_lens(&self, photos: Vec<(String, String)>) {
        let dialog = adw::AlertDialog::new(
            Some(&tr("Add a lens")),
            Some(&tr(
                "It can then be chosen for the other photos too. When its name says “anamorphic” and a ratio, such as 1.6, its photos are put right.",
            )),
        );
        let name = adw::EntryRow::new();
        name.set_title(&tr("Name"));
        name.set_tooltip_text(Some(&tr(
            "The name of the lens, such as Helios 44-2 58mm f/2",
        )));
        name.set_activates_default(true);
        let focal = adw::EntryRow::new();
        focal.set_title(&tr("Focal length in mm, if you know it"));
        focal.set_tooltip_text(Some(&tr(
            "Helps rangée tell which photos were taken with this lens",
        )));
        focal.set_activates_default(true);
        let fields = gtk::ListBox::new();
        fields.set_selection_mode(gtk::SelectionMode::None);
        fields.add_css_class("boxed-list");
        fields.append(&name);
        fields.append(&focal);
        dialog.set_extra_child(Some(&fields));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("add", &tr("Add"));
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        dialog.set_response_enabled("add", false);
        dialog.set_default_response(Some("add"));
        dialog.set_close_response("cancel");
        for field in [&name, &focal] {
            let (dialog, name, focal) = (dialog.downgrade(), name.downgrade(), focal.downgrade());
            field.connect_changed(move |_| {
                if let (Some(dialog), Some(name), Some(focal)) =
                    (dialog.upgrade(), name.upgrade(), focal.upgrade())
                {
                    let lens = typed_lens(&name.text(), &focal.text());
                    dialog.set_response_enabled("add", lens.is_some());
                }
            });
        }
        let sender = self.sender.clone();
        let typed = name.clone();
        dialog.connect_response(Some("add"), move |_, _| {
            if let Some(lens) = typed_lens(&typed.text(), &focal.text()) {
                let (photos, lens) = (photos.clone(), Some(lens));
                post(&sender, Message::SayLens { photos, lens });
            }
        });
        dialog.present(Some(&self.window));
        name.grab_focus();
    }

    /// Says which lens took these photos. The one the camera wrote is said
    /// too: the photo is then no longer doubted.
    fn say_lens(&self, photos: &[(String, String)], lens: Option<SaidLens>) {
        type Photos = Vec<(String, String)>;
        let mut by_lens: Vec<(Option<SaidLens>, Photos)> = Vec::new();
        for photo in photos {
            let check = self.lens_check.borrow();
            let written = || {
                let key = (photo.0.clone(), photo.1.to_lowercase());
                let name = check.written.get(&key)?.as_ref()?;
                let known = check.known.iter().find(|known| known.lens.name == *name)?;
                Some(known.lens.clone())
            };
            let lens = lens.clone().or_else(written);
            match by_lens.iter_mut().find(|(known, _)| *known == lens) {
                Some((_, photos)) => photos.push(photo.clone()),
                None => by_lens.push((lens, vec![photo.clone()])),
            }
        }
        for (lens, photos) in by_lens {
            let change = rangee_core::albums::Change {
                lens: Some(lens),
                ..Default::default()
            };
            self.annotate(&photos, &change);
        }
    }

    /// Leaves of the photos of a page those the filter lets through, and
    /// shows in its panel what can be asked for there. Tells whether a
    /// filter is on, and what is known of the photos left.
    fn filter(&self, photos: &mut Vec<ListedPhoto>) -> (bool, Vec<Shown>) {
        let (camera_of, lens_of, people_of) = match self.state.borrow().library.as_ref() {
            Some(library) => (
                self.checked(library.camera_of_photos()),
                self.checked(library.lens_of_photos()),
                self.checked(library.people_of_photos()),
            ),
            None => Default::default(),
        };
        let by_photo = |named: Vec<(String, String, String)>| -> HashMap<(String, String), String> {
            named
                .into_iter()
                .map(|(album, stem, name)| ((album, stem.to_lowercase()), name))
                .collect()
        };
        let (camera_of, lens_of) = (by_photo(camera_of), by_photo(lens_of));
        let tree = self.keyword_tree();
        let (said, nothing) = (self.said.borrow(), Annotations::default());
        let keywords = keywords_offered(
            photos
                .iter()
                .filter_map(|listed| said.get(&picture_key(&listed.photo))),
            &tree,
        );
        let mut named: HashMap<(String, String), Vec<String>> = HashMap::new();
        for (album, stem, person) in people_of {
            named
                .entry((album, stem.to_lowercase()))
                .or_default()
                .push(person);
        }
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let place = state.history.current();
        if state.filtered.as_ref() != Some(place) {
            state.filtered = Some(place.clone());
            state.filter = Filter::default();
            state.let_through.clear();
        }
        let lens_check = self.lens_check.borrow();
        let (mut cameras, mut lenses) = (HashSet::new(), HashSet::new());
        let mut people = HashSet::new();
        for listed in photos.iter() {
            let key = picture_key(&listed.photo);
            cameras.insert(camera_of.get(&key).cloned());
            lenses.insert(lens_of.get(&key).cloned());
            people.extend(named.get(&key).into_iter().flatten().cloned());
        }
        let mut offered = Offered {
            cameras: cameras.into_iter().collect(),
            lenses: lenses.into_iter().collect(),
            lens_doubted: photos
                .iter()
                .any(|listed| lens_check.doubts.contains_key(&picture_key(&listed.photo))),
            keywords,
            people: people.into_iter().collect(),
        };
        // Photos that do not say what took them come last.
        offered
            .cameras
            .sort_by_key(|camera| (camera.is_none(), camera.clone()));
        offered.lenses.sort_by_key(|lens| {
            (
                lens.is_none(),
                lens.as_ref().map(|name| name.to_lowercase()),
            )
        });
        offered.people.sort_by_key(|name| name.to_lowercase());
        self.filter_panel.show(offered, &state.filter);
        let on = !state.filter.is_empty();
        photos.retain(|listed| {
            if !on {
                return true;
            }
            let key = picture_key(&listed.photo);
            let kept = state.let_through.contains(&key)
                || state.filter.keeps(&Told {
                    said: said.get(&key).unwrap_or(&nothing),
                    own_stars: self.own_stars_of(&key),
                    camera: camera_of.get(&key).map(String::as_str),
                    lens: lens_of.get(&key).map(String::as_str),
                    lens_doubted: lens_check.doubts.contains_key(&key),
                    people: named.get(&key).map_or(&[], Vec::as_slice),
                });
            if kept {
                state.let_through.insert(key);
            }
            kept
        });
        let shown = photos
            .iter()
            .map(|listed| {
                let photo = &listed.photo;
                let key = picture_key(photo);
                Shown {
                    day: photo.dated.then(|| day_of(photo).to_string()),
                    size: photo.size,
                    album: photo.album.clone(),
                    camera: camera_of.get(&key).cloned(),
                    people: named.get(&key).cloned().unwrap_or_default(),
                    key,
                }
            })
            .collect();
        (on, shown)
    }

    /// Asks for a frame of each film listed of an album that has no small
    /// picture yet: none is made when a film is imported.
    fn want_film_pictures(&self, album: &str) {
        let Some(root) = self.library_root() else {
            return;
        };
        let without: HashSet<String> = match self.pictures.borrow().jpegs.get(album) {
            Some(pictures) => pictures
                .iter()
                .filter(|(_, jpeg)| jpeg.is_empty())
                .map(|(stem, _)| stem.clone())
                .collect(),
            None => return,
        };
        if without.is_empty() {
            return;
        }
        for row in self.listed_rows() {
            let photo = &row.borrow::<ListedPhoto>().photo;
            let file = Path::new(&photo.album).join(&photo.viewable_file);
            if photo.album == album
                && without.contains(&photo.stem.to_lowercase())
                && is_film(&file)
            {
                self.film_frames.want(crate::film_frames::Film {
                    root: root.clone(),
                    album: photo.album.clone(),
                    stem: photo.stem.clone(),
                    file,
                });
            }
        }
    }

    /// On the timeline, tells beside the title the day of the photos the
    /// grid is scrolled to.
    fn show_day(&self) {
        let state = self.state.borrow();
        let on_timeline = *state.history.current() == Place::Timeline;
        self.day_shown.set_visible(on_timeline);
        if !on_timeline {
            return;
        }
        let scroll = self.grid_scroller.vadjustment();
        let first = first_shown(
            scroll.value(),
            scroll.upper(),
            self.photos.n_items(),
            self.columns(),
        );
        let day = self
            .photos
            .item(first)
            .and_downcast::<glib::BoxedAnyObject>()
            .map(|row| day_of(&row.borrow::<ListedPhoto>().photo).to_string());
        self.day_shown.set_text(&day.unwrap_or_default());
    }

    /// The photos of the list, in its order.
    fn listed_rows(&self) -> Vec<glib::BoxedAnyObject> {
        (0..self.photos.n_items())
            .filter_map(|index| self.photos.item(index).and_downcast())
            .collect()
    }

    /// Shows above the photos what can be done to those selected, with the
    /// stars and the label they share.
    fn show_selection_tools(&self) {
        let photos = self.selected_photos();
        let said = self.said_of(&photos);
        self.selected_count.set_text(&match photos.len() {
            0 => String::new(),
            1 => tr("1 selected"),
            count => format!("{count} {}", tr("selected")),
        });
        self.unselect_button
            .set_visible(selected_text(photos.len() as u64).is_some());
        for tool in &self.on_selection {
            tool.set_sensitive(!photos.is_empty());
        }
        self.compare_button.set_sensitive(photos.len() > 1);
        self.post_action.set_enabled(!photos.is_empty());
        // The button does the other way round once all are marked.
        let marked = selected_rows(&self.photo_selection)
            .iter()
            .all(|row| row.borrow::<ListedPhoto>().photo.marked);
        let (icon, words) = match marked && !photos.is_empty() {
            true => ("edit-undo-symbolic", tr("Unmark")),
            false => ("user-trash-symbolic", tr("Mark for the trash")),
        };
        button_face::dress(&self.mark_button, icon, &words);
        let stars = same_stars(said.iter().map(|said| said.stars)).unwrap_or(0);
        for editor in &self.ratings {
            editor.show(stars);
        }
        let label = same_label(&said);
        for picker in &self.labels {
            picker.show(label);
        }
    }

    /// Shows what depends on the marks of the listed photos: the button
    /// that moves them to the trash, and the word over the viewer.
    fn show_marks(&self) {
        self.show_selection_tools();
        let marked = self
            .listed_rows()
            .iter()
            .filter(|row| row.borrow::<ListedPhoto>().photo.marked)
            .count();
        self.trash_marked_button.set_visible(marked > 0);
        self.unmark_button.set_visible(marked > 0);
        self.trash_marked_button
            .set_label(&format!("{} ({marked})", tr("Move to trash")));
        self.trash_button.set_visible(matches!(
            self.state.borrow().history.current(),
            Place::Album(_) | Place::AlbumFolder(_)
        ));
        let viewed = first_selected(&self.photo_selection)
            .and_then(|index| self.photos.item(index))
            .and_downcast::<glib::BoxedAnyObject>();
        let said = self.said.borrow();
        let key = viewed
            .as_ref()
            .map(|row| picture_key(&row.borrow::<ListedPhoto>().photo));
        rating::show(
            &self.viewer_stars,
            key.as_ref().and_then(|key| said.get(key)),
            key.as_ref()
                .and_then(|key| self.own_stars.borrow().get(key).copied()),
        );
        self.viewer_mark
            .set_visible(viewed.is_some_and(|row| row.borrow::<ListedPhoto>().photo.marked));
        self.show_viewer_quality();
    }

    /// Marks the selected photos to be moved to the trash, or takes their
    /// mark away when they all have it.
    fn toggle_mark(&self) {
        if self.stack.visible_child_name().as_deref() != Some("photos") {
            return;
        }
        if self.library_root().is_none() {
            return;
        }
        let rows = selected_rows(&self.photo_selection);
        if rows.is_empty() {
            self.say(&tr("Select a photo first"));
            return;
        }
        let marked = !rows
            .iter()
            .all(|row| row.borrow::<ListedPhoto>().photo.marked);
        self.set_marks(&rows, marked);
    }

    /// Changes what is said of the selected photos, the change being made
    /// from what is said of each of them now.
    fn annotate_selected(
        &self,
        change_for: impl Fn(&[Annotations]) -> rangee_core::albums::Change,
    ) {
        if self.stack.visible_child_name().as_deref() != Some("photos") {
            return;
        }
        let photos = self.selected_photos();
        if photos.is_empty() {
            self.say(&tr("Select a photo first"));
            return;
        }
        let change = change_for(&self.said_of(&photos));
        self.annotate(&photos, &change);
        // The panel tells the stars and the label. It is left as it is
        // when the change comes from one of its own fields, where the
        // typing goes on.
        self.fill_info();
    }

    /// The selected photos, each told by the relative path of its folder
    /// and its name.
    fn selected_photos(&self) -> Vec<(String, String)> {
        selected_rows(&self.photo_selection)
            .iter()
            .map(|row| {
                let photo = &row.borrow::<ListedPhoto>().photo;
                (photo.album.clone(), photo.stem.clone())
            })
            .collect()
    }

    /// These photos but those marked for the trash, which are not to be
    /// shared; tells how many were left out.
    fn without_marked(&self, photos: Vec<(String, String)>) -> Vec<(String, String)> {
        let count = photos.len();
        let kept = left_unmarked(photos, &self.of_library(Library::photos_marked));
        if kept.len() < count {
            self.say(
                &tr("Marked for the trash, so not shared: {}")
                    .replace("{}", &(count - kept.len()).to_string()),
            );
        }
        kept
    }

    /// The photos selected; when none is, all those shown but the videos.
    fn selected_or_shown_photos(&self) -> Vec<(String, String)> {
        let selected = self.selected_photos();
        if !selected.is_empty() {
            return selected;
        }
        self.listed_rows()
            .iter()
            .map(|row| row.borrow::<ListedPhoto>())
            .filter(|listed| !is_video(&listed.photo))
            .map(|listed| (listed.photo.album.clone(), listed.photo.stem.clone()))
            .collect()
    }

    /// The stars rangée gives by itself to a photo, none when it was not
    /// measured.
    fn own_stars_of(&self, key: &(String, String)) -> u8 {
        self.own_stars.borrow().get(key).copied().unwrap_or(0)
    }

    /// What is said of each of these photos.
    fn said_of(&self, photos: &[(String, String)]) -> Vec<Annotations> {
        let said = self.said.borrow();
        photos
            .iter()
            .map(|(album, stem)| {
                said.get(&(album.clone(), stem.to_lowercase()))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Changes what is said of these photos: shown at once, then written
    /// to the drive behind.
    fn annotate(&self, photos: &[(String, String)], change: &rangee_core::albums::Change) {
        let Some(root) = self.library_root() else {
            return;
        };
        let now = self.said_of(photos);
        // The photos of a page may come from several folders.
        let mut by_folder: Vec<(String, Vec<String>)> = Vec::new();
        for ((album, stem), now) in photos.iter().zip(&now) {
            let key = (album.clone(), stem.to_lowercase());
            let wanted = change.applied_to(now);
            if wanted == *now {
                continue;
            }
            let cell = self
                .pictures
                .borrow()
                .shown
                .get(&key)
                .and_then(glib::WeakRef::upgrade);
            if let Some(badge) = cell.as_ref().and_then(|cell| over_picture(cell, "stars")) {
                let own = self.own_stars.borrow().get(&key).copied();
                rating::show(&badge, Some(&wanted), own);
            }
            match by_folder.iter_mut().find(|(known, _)| known == album) {
                Some((_, stems)) => stems.push(stem.clone()),
                None => by_folder.push((album.clone(), vec![stem.clone()])),
            }
            self.said.borrow_mut().insert(key, wanted);
        }
        if by_folder.is_empty() {
            return;
        }
        // A few photos are written at once; many take a while, which the
        // tasks then show.
        let of: usize = by_folder.iter().map(|(_, stems)| stems.len()).sum();
        let task = (of >= ANNOTATING_SHOWN_FROM).then(|| {
            let title = format!("{} — {of} {}", tr("Writing annotations"), tr("photos"));
            self.add_task(&title, None, false).0
        });
        let mut before = 0;
        for (folder, stems) in by_folder {
            let shown = task.map(|task| tasks::AnnotateTask { task, before, of });
            before += stems.len();
            self.ask_trash(tasks::TrashJob::Annotate {
                root: root.clone(),
                folder,
                stems,
                change: change.clone(),
                shown,
            });
        }
        self.show_marks();
    }

    /// Marks these photos of the list to be moved to the trash, or takes
    /// their mark away.
    fn set_marks(&self, rows: &[glib::BoxedAnyObject], marked: bool) {
        let Some(root) = self.library_root() else {
            return;
        };
        // The photos of a page may come from several folders.
        let mut by_folder: Vec<(String, Vec<String>)> = Vec::new();
        for row in rows {
            let mut listed = row.borrow_mut::<ListedPhoto>();
            if listed.photo.marked == marked {
                continue;
            }
            listed.photo.marked = marked;
            let photo = &listed.photo;
            // Shown at once: writing it to the drive is done behind.
            let cell = self
                .pictures
                .borrow()
                .shown
                .get(&picture_key(photo))
                .and_then(glib::WeakRef::upgrade);
            if let Some(picture) = cell {
                show_mark(&picture, marked);
            }
            match by_folder
                .iter_mut()
                .find(|(known, _)| *known == photo.album)
            {
                Some((_, stems)) => stems.push(photo.stem.clone()),
                None => by_folder.push((photo.album.clone(), vec![photo.stem.clone()])),
            }
        }
        for (folder, stems) in by_folder {
            self.ask_trash(tasks::TrashJob::Mark {
                root: root.clone(),
                folder,
                stems,
                marked,
            });
        }
        // The home page tells how many are marked.
        self.tally_wanted.set(true);
        self.show_marks();
    }

    /// Asks the trash worker for something.
    fn ask_trash(&self, job: tasks::TrashJob) {
        // It only stops answering if it crashed.
        if self.trash_jobs.send(job).is_err() {
            self.say(&tr(
                "The trash no longer answers: close rangée and open it again.",
            ));
        }
    }

    /// What the library in use tells; nothing without one, or when it
    /// cannot be read, which is then said.
    fn of_library<T: Default>(&self, read: fn(&Library) -> rangee_core::Result<T>) -> T {
        match &self.state.borrow().library {
            Some(library) => self.checked(read(library)),
            None => T::default(),
        }
    }

    /// Moves these photos to the trash of their album, as a task.
    fn trash_photos(&self, photos: Vec<(String, String)>) {
        let count = photos.len() as u32;
        let Some(root) = self.library_root() else {
            return;
        };
        if count == 0 || self.busy_with_a_task() {
            return;
        }
        let title = format!(
            "{} — {count} {}",
            tr("Move to trash"),
            ngettext("photo", "photos", count)
        );
        let (task, _) = self.add_task(&title, None, false);
        self.ask_trash(tasks::TrashJob::Trash {
            task,
            root,
            by_folder: by_folder(photos),
        });
    }

    /// Asks over `parent` whether to delete for good this many photos;
    /// `confirmed` is posted on a yes.
    fn ask_to_empty(
        &self,
        photos: usize,
        bytes: u64,
        parent: &impl IsA<gtk::Widget>,
        confirmed: fn() -> Message,
    ) {
        let dialog = adw::AlertDialog::new(
            Some(&tr("Empty the trash?")),
            Some(&emptying_warning(photos, &glib::format_size(bytes))),
        );
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("empty", &tr("Delete for good"));
        dialog.set_response_appearance("empty", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let sender = self.sender.clone();
        dialog.connect_response(Some("empty"), move |_, _| post(&sender, confirmed()));
        dialog.present(Some(parent));
    }

    /// Deletes for good what the trashes of these folders hold, as a task.
    fn empty_trashes(&self, folders: Vec<String>) {
        let Some(root) = self.library_root() else {
            return;
        };
        if folders.is_empty() || self.busy_with_a_task() {
            return;
        }
        let (task, _) = self.add_task(&tr("Empty the trash"), None, false);
        self.ask_trash(tasks::TrashJob::Empty {
            task,
            root,
            folders,
        });
    }

    /// The folders of an album: its own, or one per day; a folder of photos
    /// filed by day is alone.
    fn folders_of(&self, album: &AlbumTarget) -> Vec<AlbumTarget> {
        match named_album(album) {
            Some(named) => self
                .albums()
                .into_iter()
                .map(|known| known.target)
                .filter(|target| named_album(target) == Some(named))
                .collect(),
            None => vec![album.clone()],
        }
    }

    /// Opens the window of the trash of folders of photos, as one trash.
    fn show_trash(&self, title: &str, folders: Vec<AlbumTarget>) {
        let shown = crate::trash_window::TrashWindow::open(
            &self.window,
            &self.sender,
            title,
            folders,
            local_time,
        );
        if let Some(before) = self.trash_window.replace(Some(shown)) {
            before.close();
        }
        self.fill_trash_window();
    }

    /// Lists in the trash window, if one is open, what the trash holds now.
    fn fill_trash_window(&self) {
        let Some(trash) = self.trash_window.borrow().clone() else {
            return;
        };
        let state = self.state.borrow();
        let Some(library) = state.library.as_ref() else {
            return;
        };
        let mut entries = Vec::new();
        for folder in &trash.folders {
            match library.trashed_photos(folder) {
                Ok(photos) => {
                    for photo in photos {
                        let picture = self.checked(library.trashed_thumbnail(folder, &photo.stem));
                        entries.push(crate::trash_window::TrashEntry {
                            folder: folder.relative_path(),
                            photo,
                            picture,
                        });
                    }
                }
                // A folder that left the drive since has no trash to show.
                Err(rangee_core::Error::NoSuchAlbum(_)) => {}
                Err(error) => self.say(&error.to_string()),
            }
        }
        trash.fill(entries);
    }

    fn fill_sidebar(&self) {
        let albums = self.albums();
        let mut categories = vec![(
            Section::Folders,
            tr("Folders"),
            tree_lines(&albums, folder_branch),
        )];
        categories.push((
            Section::Albums,
            tr("Albums"),
            tree_lines(&albums, album_branch),
        ));

        let (years, days) = match &self.state.borrow().library {
            Some(library) => (self.checked(library.years()), self.checked(library.days())),
            None => (Vec::new(), Vec::new()),
        };
        categories.push((
            Section::Dates,
            tr("Dates"),
            date_lines(&years, &self.months(), &days),
        ));
        let memories = self.memories_of_the_day();
        if !memories.is_empty() {
            let lines = memories.into_iter().map(|one| {
                let Memory {
                    subject,
                    photos,
                    south,
                    ..
                } = one.memory;
                let title = memories::title(&subject, south);
                Line::counted(title, photos.len() as u64, Place::Memory(subject), 0)
            });
            categories.push((Section::Memories, tr("Memories"), lines.collect()));
        }
        let by_place = self.photos_by_place();
        if !by_place.is_empty() {
            let (can_borrow, refused) = {
                let state = self.state.borrow();
                match &state.library {
                    Some(library) => (
                        self.checked(library.can_borrow_count(self.longest_borrow())),
                        self.checked(library.refused_position_count()),
                    ),
                    None => (0, 0),
                }
            };
            categories.push((
                Section::Places,
                tr("Places"),
                place_lines(&by_place, can_borrow, refused)
                    .into_iter()
                    .map(|(name, photos, place, indent)| Line::counted(name, photos, place, indent))
                    .collect(),
            ));
        }
        let keywords = match &self.state.borrow().library {
            Some(library) => self.checked(library.keywords()),
            None => Vec::new(),
        };
        let keywords = match keywords.is_empty() {
            true => Vec::new(),
            false => {
                let tree = self.keyword_tree();
                let under = match &self.state.borrow().library {
                    Some(library) => self.checked(library.count_keywords_under(|word| {
                        let (branch, group) = tree.place(word);
                        vec![(branch, String::new()), (branch, group.to_string())]
                    })),
                    None => HashMap::new(),
                };
                keyword_lines(&keywords, &tree, &under, keywords::language())
            }
        };
        if *self.state.borrow().history.current() == Place::Keywords {
            self.keyword_cloud.show(&keywords);
        }
        if !keywords.is_empty() {
            categories.push((Section::Keywords, tr("Keywords"), keywords));
        }
        let people = match &self.state.borrow().library {
            Some(library) => self.checked(library.people()),
            None => People::default(),
        };
        let people = people_lines(&people);
        if !people.is_empty() {
            categories.push((Section::People, tr("People"), people));
        }
        let ((cameras, silent), lenses) = match &self.state.borrow().library {
            Some(library) => (
                self.checked(library.cameras()),
                self.checked(library.lenses()),
            ),
            None => Default::default(),
        };
        let cameras = camera_lines(&cameras, &lenses, silent);
        if !cameras.is_empty() {
            categories.push((Section::Cameras, tr("Cameras"), cameras));
        }
        let mut lines = panel_lines(categories, &self.folded());
        // The people have a page of their own, which their heading opens.
        if let Some(heading) = lines
            .iter_mut()
            .find(|line| matches!(line.fold, Some((Fold::Category(Section::People), _))))
        {
            heading.place = Some(Place::People);
        }
        // The page of the places is the map, which shows them all.
        if self.map.is_some()
            && let Some(heading) = lines
                .iter_mut()
                .find(|line| matches!(line.fold, Some((Fold::Category(Section::Places), _))))
        {
            heading.place = Some(Place::Map);
        }
        // That of the albums tells of each, and whether it is backed up.
        if let Some(heading) = lines
            .iter_mut()
            .find(|line| matches!(line.fold, Some((Fold::Category(Section::Albums), _))))
        {
            heading.place = Some(Place::Albums);
        }
        // That of the memories shows a card for each.
        if let Some(heading) = lines
            .iter_mut()
            .find(|line| matches!(line.fold, Some((Fold::Category(Section::Memories), _))))
        {
            heading.place = Some(Place::Memories);
        }
        // That of the keywords is a cloud of them all.
        if let Some(heading) = lines
            .iter_mut()
            .find(|line| matches!(line.fold, Some((Fold::Category(Section::Keywords), _))))
        {
            heading.place = Some(Place::Keywords);
        }
        // The page of the dates is the timeline, which goes through them all.
        if let Some(heading) = lines
            .iter_mut()
            .find(|line| matches!(line.fold, Some((Fold::Category(Section::Dates), _))))
        {
            heading.place = Some(Place::Timeline);
        }
        self.sidebar.fill(lines);
        self.sidebar
            .mark_current(self.state.borrow().history.current());
    }

    // ----- location field ------------------------------------------------

    fn suggest(&self) {
        // Showing the trail also changes the text; only typing counts.
        if !self.prompt.has_focus() && !self.prompt.first_child().is_some_and(|c| c.has_focus()) {
            return;
        }
        let query = self.prompt.text().trim().to_lowercase();
        let drive = self.drive_name();
        if query
            == self
                .state
                .borrow()
                .history
                .current()
                .trail(&drive)
                .to_lowercase()
        {
            return;
        }

        let mut lines: Vec<Line> = Vec::new();
        for (label, place) in [
            (tr("Import"), Place::Import),
            (tr("Verify the drive"), Place::Verify),
            (tr("Map"), Place::Map),
            (tr("Timeline"), Place::Timeline),
            (tr("Albums"), Place::Albums),
            (tr("Memories"), Place::Memories),
            (tr("Keywords"), Place::Keywords),
            (tr("Settings"), Place::Settings),
            (tr("Documentation"), Place::Help),
            (tr("Home"), Place::Home),
        ] {
            if label.to_lowercase().contains(&query) {
                lines.push(Line::to(label, place, 0));
            }
        }
        // What is typed as a search of the photos. One that asks for stars
        // or a label can be nothing else and comes first; plain words come
        // after the albums, places and dates they may be the name of.
        let typed = self.prompt.text().trim().to_string();
        let (search_first, search_last) = match search_line(&typed) {
            Some((line, true)) => (Some(line), None),
            Some((line, false)) => (None, Some(line)),
            None => (None, None),
        };
        lines.extend(search_first);
        if !query.is_empty() {
            for album in self.albums() {
                if album.target.label().to_lowercase().contains(&query) {
                    lines.push(Line::to(
                        format!(
                            "{}  {} › {}",
                            tr("Album"),
                            month_label(album.target.year(), album.target.month()),
                            album.target.label()
                        ),
                        Place::Album(album.target),
                        0,
                    ));
                }
            }
            for (name, photos, place, _) in place_lines(&self.photos_by_place(), 0, 0) {
                if matches!(place, Place::TakenAt { .. }) && name.to_lowercase().contains(&query) {
                    lines.push(Line::to(
                        format!("{}  {name} ({photos})", tr("Place")),
                        place,
                        0,
                    ));
                }
            }
            for (year, month, photos) in self.months() {
                if month_label(year, month).starts_with(&query) {
                    lines.push(Line::to(
                        format!(
                            "{}  {} ({photos} {})",
                            tr("Date"),
                            month_label(year, month),
                            tr("photos")
                        ),
                        Place::TakenIn(year, month),
                        0,
                    ));
                }
            }
        }
        // The search is not what is cut when the list is long.
        lines.truncate(MAX_SUGGESTIONS - usize::from(search_last.is_some()));
        lines.extend(search_last);

        let any = !lines.is_empty();
        self.suggestions.fill(lines);
        if any {
            self.suggestions
                .list
                .select_row(self.suggestions.list.row_at_index(0).as_ref());
            self.suggestions_popover.popup();
        } else {
            self.suggestions_popover.popdown();
        }
    }

    /// Puts the trail back: leaving the field never leaves it saying
    /// something other than where you are.
    fn close_prompt(&self) {
        self.suggestions_popover.popdown();
        let trail = self
            .state
            .borrow()
            .history
            .current()
            .trail(&self.drive_name());
        if self.prompt.text() != trail {
            self.prompt.set_text(&trail);
        }
    }

    /// Folds a line of the left panel, or unfolds it.
    fn toggle_fold(&self, fold: Fold) {
        let Some(path) = self.panel_path() else {
            return;
        };
        let mut folded = self.folded();
        match folded.iter().position(|known| *known == fold) {
            Some(index) => {
                folded.remove(index);
            }
            None => folded.push(fold),
        }
        if let Err(error) = std::fs::write(&path, Fold::to_text(&folded)) {
            self.say(&format!("{}: {error}", path.display()));
            return;
        }
        self.fill_sidebar();
    }

    /// Shows the left panel at one of its categories, unfolded.
    fn show_section(&self, section: Section) {
        self.sidebar_scroller.set_visible(true);
        let fold = Fold::Category(section);
        if self.folded().contains(&fold) {
            self.toggle_fold(fold.clone());
        }
        let row = self
            .sidebar
            .headings
            .borrow()
            .iter()
            .position(|heading| heading.as_ref() == Some(&fold))
            .and_then(|index| self.sidebar.list.row_at_index(index as i32));
        let Some(row) = row else {
            return;
        };
        // Its place is known once the lines are laid out.
        let scroller = self.sidebar_scroller.clone();
        let list = self.sidebar.list.clone();
        let frames = Cell::new(0);
        self.sidebar.list.add_tick_callback(move |_, _| {
            frames.set(frames.get() + 1);
            if frames.get() < 3 {
                return glib::ControlFlow::Continue;
            }
            if let Some(place) = row.compute_point(&list, &gtk::graphene::Point::zero()) {
                scroller.vadjustment().set_value(f64::from(place.y()));
            }
            glib::ControlFlow::Break
        });
    }

    // ----- bookmarks -----------------------------------------------------

    fn panel_path(&self) -> Option<PathBuf> {
        self.library_root()
            .map(|root| root.join(".rangee").join(PANEL_FILE))
    }

    /// What is folded in the left panel on the working drive.
    fn folded(&self) -> Vec<Fold> {
        let Some(path) = self.panel_path() else {
            return Fold::folded_in(None);
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => Fold::folded_in(Some(&text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Fold::folded_in(None),
            Err(error) => {
                self.say(&format!("{}: {error}", path.display()));
                Fold::folded_in(None)
            }
        }
    }

    fn bookmarks_path(&self) -> Option<PathBuf> {
        self.library_root()
            .map(|root| root.join(".rangee").join(BOOKMARKS_FILE))
    }

    fn read_bookmarks(&self) -> Vec<Place> {
        let Some(path) = self.bookmarks_path() else {
            return Vec::new();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => text.lines().filter_map(Place::from_line).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                self.say(&format!("{}: {error}", path.display()));
                Vec::new()
            }
        }
    }

    fn fill_bookmarks(&self) {
        let bookmarks = self.read_bookmarks();
        let drive = self.drive_name();
        let current = self.state.borrow().history.current().clone();
        self.bookmark.set_label(&if bookmarks.contains(&current) {
            tr("Remove the bookmark of this place")
        } else {
            tr("Bookmark this place")
        });
        self.bookmark.set_sensitive(self.library_root().is_some());
        self.bookmarks.fill(
            bookmarks
                .into_iter()
                .map(|place| Line::to(place.trail(&drive), place, 0))
                .collect(),
        );
    }

    fn toggle_bookmark(&self) {
        let Some(path) = self.bookmarks_path() else {
            return;
        };
        let current = self.state.borrow().history.current().clone();
        let mut bookmarks = self.read_bookmarks();
        match bookmarks.iter().position(|place| *place == current) {
            Some(index) => {
                bookmarks.remove(index);
            }
            None => bookmarks.push(current),
        }
        let text: String = bookmarks
            .iter()
            .map(|place| format!("{}\n", place.to_line()))
            .collect();
        if let Err(error) = std::fs::write(&path, text) {
            self.say(&format!("{}: {error}", path.display()));
        }
        self.fill_bookmarks();
    }

    // ----- tasks ---------------------------------------------------------

    /// Marks the Import button of the header while the Import page is at
    /// something, and how far it has gone: importing first, else reading the
    /// files of the origin, else their previews.
    fn show_importing(&self) {
        let state = self.state.borrow();
        let importing = state
            .tasks
            .values()
            // Only an import has the box that deletes from the origin.
            .filter(|task| !task.finished && task.delete_check.is_some())
            .map(|task| task.bar.fraction())
            .reduce(f64::min);
        let reading = &state.reading.bar;
        let reading = reading
            .is_ancestor(&self.import.lines)
            .then(|| reading.fraction());
        let waiting = state
            .import_lines
            .iter()
            .filter_map(|line| line.previews.first_child())
            .filter(|first| first.has_css_class(WAITING_PREVIEWS))
            .count();
        let done = import_page_done(importing, reading, waiting, state.import_lines.len());
        if done.is_some() {
            self.import_button.add_css_class("importing");
        } else {
            self.import_button.remove_css_class("importing");
        }
        if self.import_done.replace(done) != done {
            self.import_ring.queue_draw();
        }
    }

    /// Marks the Tasks button of the bar at the bottom while a task runs,
    /// and how far the one with the most left to do has gone.
    fn show_working(&self) {
        let state = self.state.borrow();
        let done = state
            .tasks
            .values()
            .filter(|task| !task.finished)
            .map(|task| task.bar.fraction())
            .chain(state.job.iter().map(RunningJob::fraction))
            .reduce(f64::min);
        if done.is_some() {
            self.tasks_button.add_css_class("working");
        } else {
            self.tasks_button.remove_css_class("working");
        }
        if self.tasks_done.replace(done) != done {
            self.tasks_ring.queue_draw();
        }
    }

    /// Adds a task to the drawer and returns its id and its cancel flag.
    fn add_task(
        &self,
        title: &str,
        delete_after: Option<Arc<AtomicBool>>,
        reveal: bool,
    ) -> (u64, Arc<AtomicBool>) {
        let cancel = Arc::new(AtomicBool::new(false));
        let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = left_label(title, Some("heading"));
        name.set_hexpand(true);
        top.append(&name);
        let cancel_button = gtk::Button::with_label(&tr("Stop"));
        cancel_button.set_tooltip_text(Some(&tr("Stop this task; what it has done stays done")));
        let flag = cancel.clone();
        cancel_button.connect_clicked(move |button| {
            flag.store(true, Ordering::Relaxed);
            button.set_sensitive(false);
        });
        top.append(&cancel_button);
        row.append(&top);
        let bar = gtk::ProgressBar::new();
        row.append(&bar);
        let status = left_label("", Some("dim-label"));
        status.add_css_class("task-status");
        row.append(&status);
        let times = left_label("", Some("dim-label"));
        row.append(&times);
        let delete_check = delete_after.map(|flag| {
            let check = gtk::CheckButton::with_label(&tr(
                "Delete files from the origin once copied and verified",
            ));
            check.set_tooltip_text(Some(&tr(
                "Each file is removed from where it came from once its copy is verified; this can be changed until the import ends",
            )));
            check.set_active(flag.load(Ordering::Relaxed));
            check.connect_toggled(move |check| flag.store(check.is_active(), Ordering::Relaxed));
            row.append(&check);
            check
        });
        self.tasks.prepend(&row);
        if reveal {
            self.drawer_stack.set_visible_child_name("tasks");
            self.drawer.set_reveal_child(true);
        }

        let mut state = self.state.borrow_mut();
        let about = state.history.current().clone();
        let id = state.next_task;
        state.next_task += 1;
        state.tasks.insert(
            id,
            TaskWidgets {
                title: title.to_string(),
                row,
                finished: false,
                bar,
                status,
                times,
                started: Instant::now(),
                cancel: cancel_button,
                stop: cancel.clone(),
                delete_check,
                by_itself: false,
                about,
                plan: None,
            },
        );
        (id, cancel)
    }

    /// The task was not asked for by the user.
    fn by_itself(&self, task: u64) {
        if let Some(widgets) = self.state.borrow_mut().tasks.get_mut(&task) {
            widgets.by_itself = true;
        }
    }

    fn start_sync(&self, rebuild: bool) {
        let Some(root) = self.library_root() else {
            return;
        };
        let title = format!("{} — {}", tr("Master database"), root.display());
        let (task, _cancel) = self.add_task(&title, None, rebuild);
        if !rebuild {
            self.by_itself(task);
        }
        // A sync is short and is not interruptible.
        if let Some(widgets) = self.state.borrow().tasks.get(&task) {
            widgets.cancel.set_sensitive(false);
        }
        let rule = self.settings.other_sidecar_rule();
        tasks::spawn_sync(self.sender.clone(), task, root, rebuild, rule);
    }

    // ----- import --------------------------------------------------------

    fn selected_source(&self) -> Option<Source> {
        self.state
            .borrow()
            .sources
            .get(self.import.sources.selected() as usize)
            .cloned()
    }

    /// Lists the cards plugged in and the folders chosen, keeping `select`,
    /// or else the current choice, selected.
    fn fill_sources(&self, select: Option<&Path>) {
        let keep = select
            .map(Path::to_path_buf)
            .or_else(|| self.selected_source().map(|source| source.path));
        let sources: Vec<Source> = {
            let state = self.state.borrow();
            let cards = state.cards.iter().map(|path| (path, true));
            let folders = state.import_folders.iter().map(|path| (path, false));
            cards
                .chain(folders)
                .map(|(path, card)| Source {
                    path: path.clone(),
                    card,
                    device: None,
                })
                .chain(state.phones.iter().map(Phone::source))
                .collect()
        };
        let names: Vec<String> = sources
            .iter()
            .map(|source| source.path.display().to_string())
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let selected = keep.and_then(|path| sources.iter().position(|s| s.path == path));
        self.state.borrow_mut().sources = sources;
        self.import
            .sources
            .set_model(Some(&gtk::StringList::new(&names)));
        if let Some(index) = selected {
            self.import.sources.set_selected(index as u32);
        }
        self.scan_selected_source(false);
    }

    /// Scans the source chosen in the list, unless it is the one already shown.
    fn scan_selected_source(&self, again: bool) {
        let source = self.selected_source();
        if !again && source == self.state.borrow().scanned {
            return;
        }
        // The previews kept are those of the source shown until now.
        if source != self.state.borrow().scanned
            && let Ok(mut kept) = self.device_previews.lock()
        {
            kept.clear();
        }
        {
            let mut state = self.state.borrow_mut();
            state.import_lines.clear();
            state.scan_round += 1;
            state.scanned = source.clone();
        }
        clear(&self.import.lines);
        clear(&self.import.folders);
        // Whatever was being read of a phone is no longer waited for.
        self.device_round.fetch_add(1, Ordering::Relaxed);
        match source {
            Some(Source {
                device: Some(plugged),
                ..
            }) => self.list_device(&plugged),
            Some(source) => {
                // A source drive full of photos takes a while to read.
                let (shown, reading) = ReadingBar::new(&tr("Reading the files…"));
                self.import.lines.append(&shown);
                self.state.borrow_mut().reading = reading;
                tasks::spawn_scan(self.sender.clone(), source.path, source.card);
            }
            None => self.import.lines.append(&left_label(
                &tr("Plug in a source drive, or choose a folder."),
                None,
            )),
        }
        self.selection_changed();
    }

    /// Opens the phones and cameras newly plugged, and forgets those gone.
    fn devices_found(self: &Rc<Self>, found: Vec<Plugged>) {
        let (new, gone) = {
            let mut state = self.state.borrow_mut();
            let before = state.phones.len();
            state.phones.retain(|phone| found.contains(&phone.plugged));
            state.opening.retain(|opening| found.contains(opening));
            let new: Vec<Plugged> = found
                .into_iter()
                .filter(|plugged| {
                    !state.opening.contains(plugged)
                        && !state.phones.iter().any(|phone| phone.plugged == *plugged)
                })
                .collect();
            state.opening.extend(new.iter().cloned());
            (new, state.phones.len() < before)
        };
        for plugged in new {
            tasks::spawn_open_device(self.sender.clone(), plugged);
        }
        if gone {
            self.fill_sources(None);
            self.show_current();
        }
    }

    /// Shows the picture folders of the device chosen on the Import page,
    /// asking it for them first if it was not asked, or showed none.
    fn list_device(&self, plugged: &Plugged) {
        let asked = {
            let mut state = self.state.borrow_mut();
            let Some(phone) = state
                .phones
                .iter_mut()
                .find(|phone| phone.plugged == *plugged)
            else {
                return;
            };
            match &phone.folders {
                Some(folders) if !folders.is_empty() => None,
                // Already being listed: only the wait is shown.
                _ if phone.listing => Some(None),
                _ => {
                    phone.listing = true;
                    Some(Some(phone.device.clone()))
                }
            }
        };
        let Some(device) = asked else {
            self.show_device_folders();
            self.read_device_days();
            return;
        };
        // How many folders it holds is not known before they are all read:
        // the bar can only show that it is at it.
        let (shown, reading) = ReadingBar::new(&tr(
            "Reading its picture folders: about half a minute for a phone that holds thousands of photos…",
        ));
        let bar = reading.bar.downgrade();
        glib::timeout_add_local(Duration::from_millis(150), move || match bar.upgrade() {
            Some(bar) if bar.parent().is_some() => {
                bar.pulse();
                glib::ControlFlow::Continue
            }
            _ => glib::ControlFlow::Break,
        });
        self.import.lines.append(&shown);
        if let Some(device) = device {
            tasks::spawn_list_device(self.sender.clone(), plugged.clone(), device);
        }
    }

    fn device_listed(self: &Rc<Self>, plugged: Plugged, result: Result<tasks::Listed, String>) {
        let chosen =
            self.selected_source().and_then(|source| source.device) == Some(plugged.clone());
        if let Some(phone) = self
            .state
            .borrow_mut()
            .phones
            .iter_mut()
            .find(|phone| phone.plugged == plugged)
        {
            phone.listing = false;
        }
        let (folders, covers) = match result {
            Ok(listed) => (listed.folders, listed.covers),
            Err(error) => {
                if chosen {
                    clear(&self.import.lines);
                    self.import.lines.append(&left_label(&error, Some("error")));
                }
                self.say(&error);
                return;
            }
        };
        let none = folders.is_empty();
        let inside: Vec<&str> = folders
            .iter()
            .map(|folder| folder_in_storage(&folder.path))
            .collect();
        let nodes = folder_tree(&inside);
        let checks: Vec<gtk::CheckButton> = nodes
            .iter()
            .map(|node| {
                let check = gtk::CheckButton::new();
                match node.folder {
                    Some(index) => {
                        let path = &folders[index].path;
                        check.set_active(ticked_at_first(path, &folders));
                        check.set_tooltip_text(Some(path));
                        if is_screenshots(path) {
                            check.add_css_class("dim-label");
                        }
                    }
                    None => check.set_label(node.path.rsplit('/').next()),
                }
                check
            })
            .collect();
        let syncing: Rc<Cell<bool>> = Rc::default();
        for (node, check) in nodes.iter().zip(&checks) {
            let under = format!("{}/", node.path);
            let below: Vec<gtk::CheckButton> = nodes
                .iter()
                .zip(&checks)
                .filter(|(other, _)| other.path.starts_with(&under))
                .map(|(_, check)| check.clone())
                .collect();
            let (sender, syncing) = (self.sender.clone(), syncing.clone());
            // Ticking a folder ticks all that is under it, as in any tree.
            check.connect_toggled(move |check| {
                if syncing.get() {
                    return;
                }
                check.set_inconsistent(false);
                for inner in &below {
                    inner.set_active(check.is_active());
                }
                post(&sender, Message::DeviceFoldersChanged);
            });
        }
        let (mut boxes, mut groups) = (Vec::new(), Vec::new());
        for (node, check) in nodes.into_iter().zip(checks) {
            match node.folder {
                Some(index) => boxes.push((folders[index].clone(), check)),
                None => groups.push((node.path, check)),
            }
        }
        if let Some(phone) = self
            .state
            .borrow_mut()
            .phones
            .iter_mut()
            .find(|phone| phone.plugged == plugged)
        {
            phone.folders = Some(boxes);
            phone.covers = covers;
            phone.groups = groups;
            phone.syncing = syncing;
            phone.sync_groups();
        }
        if *self.state.borrow().history.current() == Place::Home {
            self.fill_home();
        }
        if !chosen {
            return;
        }
        clear(&self.import.lines);
        if none {
            // A locked phone answers, and shows no storage.
            self.import.lines.append(&left_label(
                &tr(
                    "It shows no picture folder. Unlock the phone, allow access to its photos if it asks, and choose “Transferring images” as what USB is used for; then read it again.",
                ),
                None,
            ));
            let again = text_button(&self.sender, tr("Read it again"), || Message::SourceChanged);
            again.set_tooltip_text(Some(&tr("Look again at what the source holds")));
            again.set_halign(gtk::Align::Start);
            self.import.lines.append(&again);
            return;
        }
        self.show_device_folders();
        self.read_device_days();
    }

    /// The device chosen on the Import page, when it is one that answered.
    fn chosen_device(&self) -> Option<Plugged> {
        let plugged = self.selected_source()?.device?;
        self.state
            .borrow()
            .phones
            .iter()
            .any(|phone| phone.plugged == plugged)
            .then_some(plugged)
    }

    /// What the working drive says was already taken from a device.
    fn taken_from(&self, who: &Who) -> rangee_core::taken::Taken {
        match self.library_root() {
            Some(root) => self.checked(rangee_core::taken::read(&root, who)),
            None => Default::default(),
        }
    }

    /// Shows the picture folders of the chosen device as a tree, each with
    /// its box and how many of its files are left to take. Only its first
    /// lines show, to be scrolled, until it is asked for whole or hidden: a
    /// phone has many folders.
    fn show_device_folders(&self) {
        clear(&self.import.folders);
        let Some(plugged) = self.chosen_device() else {
            return;
        };
        let who = {
            let state = self.state.borrow();
            let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged) else {
                return;
            };
            phone.who.clone()
        };
        let taken = self.taken_from(&who);
        let state = self.state.borrow();
        let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged) else {
            return;
        };
        let Some(folders) = &phone.folders else {
            return;
        };
        let inside: Vec<&str> = folders
            .iter()
            .map(|(folder, _)| folder_in_storage(&folder.path))
            .collect();
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let mut already = 0;
        let all = folder_tree(&inside);
        let holds_folders: Vec<bool> = (0..all.len())
            .map(|index| {
                all.get(index + 1)
                    .is_some_and(|next| next.depth > all[index].depth)
            })
            .collect();
        let nodes: Vec<(FolderNode, bool)> = all
            .into_iter()
            .zip(holds_folders)
            .filter(|(node, _)| {
                !phone
                    .folded
                    .iter()
                    .any(|folded| node.path.starts_with(&format!("{folded}/")))
            })
            .collect();
        let depths: Vec<usize> = nodes.iter().map(|(node, _)| node.depth).collect();
        let many = nodes.len() > FOLDER_LINES_SHOWN;
        let beyond = nodes.len().saturating_sub(FOLDER_LINES_SHOWN);
        let mut line_height = 0;
        for ((node, holds_folders), continues) in nodes.into_iter().zip(tree_guides(&depths)) {
            let check = match node.folder {
                Some(index) => {
                    let (folder, check) = &folders[index];
                    let (left, known) = taken.left_of(folder.files.clone());
                    already += known;
                    check.set_label(Some(&format!(
                        "{} — {}",
                        node.path.rsplit('/').next().unwrap_or(&node.path),
                        files_left(left.len(), known)
                    )));
                    check
                }
                None => {
                    let Some((_, check)) = phone.groups.iter().find(|(path, _)| *path == node.path)
                    else {
                        continue;
                    };
                    check
                }
            };
            // The boxes outlive the tree they were last shown in.
            if let Some(shown_in) = check.parent().and_downcast::<gtk::Box>() {
                shown_in.remove(check);
            }
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            // As in the left panel: a line without an arrow has its tree
            // line run through where the arrow would be.
            let arrow_room = if holds_folders { 0 } else { TREE_STEP };
            line.append(&tree_guide(
                TREE_STEP * node.depth as i32 + arrow_room,
                (node.depth > 0).then_some(continues),
            ));
            if holds_folders {
                let folded = phone.folded.contains(&node.path);
                let arrow = gtk::Button::new();
                arrow.set_child(Some(&fold_arrow(folded)));
                arrow.add_css_class("flat");
                arrow.add_css_class("fold");
                arrow.set_tooltip_text(Some(&if folded {
                    tr("Show what is under this line")
                } else {
                    tr("Hide what is under this line")
                }));
                let (sender, path) = (self.sender.clone(), node.path.clone());
                arrow.connect_clicked(move |_| {
                    post(&sender, Message::FolderFolded(path.clone()));
                });
                line.append(&arrow);
            }
            line.append(check);
            line_height = line.measure(gtk::Orientation::Vertical, -1).1;
            lines.append(&line);
        }
        state.folder_summary.set_text(&phone.ticked_said());
        if let Some(shown_in) = state.folder_summary.parent().and_downcast::<gtk::Box>() {
            shown_in.remove(&state.folder_summary);
        }
        // A small window of its own: its heading says what is ticked, and
        // bears the buttons that hide the tree, show a few lines or show all.
        let view = match state.folder_view {
            FolderView::Small if !many => FolderView::Whole,
            view => view,
        };
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        heading.add_css_class("folder-heading");
        state.folder_summary.set_hexpand(true);
        heading.append(&state.folder_summary);
        let buttons: [(FolderView, fn() -> Message); 3] = [
            (FolderView::Hidden, || {
                Message::FolderViewChosen(FolderView::Hidden)
            }),
            (FolderView::Small, || {
                Message::FolderViewChosen(FolderView::Small)
            }),
            (FolderView::Whole, || {
                Message::FolderViewChosen(FolderView::Whole)
            }),
        ];
        for (shows, message) in buttons {
            // A tree of a few lines has no smaller size than whole.
            if shows == FolderView::Small && !many {
                continue;
            }
            let (icon, tooltip) = match shows {
                FolderView::Hidden => ("window-minimize-symbolic", tr("Hide the folders")),
                FolderView::Small => ("window-restore-symbolic", tr("Show a few folders")),
                FolderView::Whole => ("window-maximize-symbolic", tr("Show all the folders")),
            };
            let button = icon_button(&self.sender, icon, tooltip, message);
            button.set_sensitive(shows != view);
            heading.append(&button);
        }
        let tree = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&lines)
            .visible(view != FolderView::Hidden)
            .build();
        tree.add_css_class("folder-tree");
        // Its height is set either way, not left to the room there is: the
        // lines under it would take it all.
        if view == FolderView::Small {
            tree.set_min_content_height(line_height * FOLDER_LINES_SHOWN as i32);
        } else {
            tree.set_vscrollbar_policy(gtk::PolicyType::Never);
        }
        let window = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.append(&heading);
        window.append(&tree);
        // Under the tree: what goes on below it, and at the right the
        // buttons that tick all its boxes, just above those of the lines.
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        foot.set_visible(view != FolderView::Hidden);
        if view == FolderView::Small {
            // Says outright that the tree goes on below what shows.
            let more = text_button(
                &self.sender,
                format!(
                    "… {beyond} {}",
                    ngettext("more folder", "more folders", beyond as u32)
                ),
                || Message::FolderViewChosen(FolderView::Whole),
            );
            more.set_tooltip_text(Some(&tr("Show all the folders")));
            more.add_css_class("flat");
            more.add_css_class("dim-label");
            foot.append(&more);
        }
        let ticks = tick_buttons(&self.sender, Message::TickFolders);
        ticks.set_hexpand(true);
        ticks.set_halign(gtk::Align::End);
        ticks.set_margin_end(TICKS_FROM_THE_EDGE);
        ticks.set_margin_bottom(TICKS_FROM_THE_EDGE);
        foot.append(&ticks);
        window.append(&foot);
        let frame = gtk::Frame::new(None);
        frame.set_child(Some(&window));
        self.import.folders.append(&frame);
        if already > 0 {
            lines.append(&left_label(
                &format!(
                    "{already} {}",
                    ngettext(
                        "file already imported from it is not shown.",
                        "files already imported from it are not shown.",
                        already as u32
                    )
                ),
                Some("dim-label"),
            ));
        }
    }

    /// Shows the days of what is left to take in the ticked folders of the
    /// chosen device, first reading from it when and where the files not
    /// read yet were taken.
    fn read_device_days(&self) {
        let Some(plugged) = self.chosen_device() else {
            return;
        };
        let round = self.device_round.fetch_add(1, Ordering::Relaxed) + 1;
        let who = {
            let state = self.state.borrow();
            let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged) else {
                return;
            };
            phone.who.clone()
        };
        let taken = self.taken_from(&who);
        let (source, device, known, unread) = {
            let state = self.state.borrow();
            let Some(phone) = state.phones.iter().find(|phone| phone.plugged == plugged) else {
                return;
            };
            let Some(folders) = &phone.folders else {
                return;
            };
            let (mut known, mut unread) = (Vec::new(), Vec::new());
            for (folder, check) in folders {
                if !check.is_active() {
                    continue;
                }
                for file in taken.left_of(folder.files.clone()).0 {
                    match phone.read.get(&file.path()) {
                        Some(read) => known.push(read.clone()),
                        None => unread.push(file),
                    }
                }
            }
            (phone.source(), phone.device.clone(), known, unread)
        };
        if unread.is_empty() {
            self.scanned(source.path, Ok(known));
            return;
        }
        clear(&self.import.lines);
        self.state.borrow_mut().import_lines.clear();
        let (shown, reading) = ReadingBar::new(&tr("Reading when and where each file was taken…"));
        self.import.lines.append(&shown);
        self.state.borrow_mut().reading = reading;
        self.selection_changed();
        tasks::spawn_read_device(
            self.sender.clone(),
            plugged,
            device,
            unread,
            self.device_round.clone(),
            round,
        );
    }

    /// The speed of the last import, which is kept on the working drive.
    fn import_speed(&self) -> u64 {
        self.library_root()
            .and_then(|root| self.checked(rangee_core::import::remembered_speed(&root)))
            .unwrap_or(rangee_core::import::USUAL_SPEED)
    }

    fn held_of(&self, files: &[SourceFile]) -> Held {
        let mut held = Held {
            files: HashSet::new(),
            to_copy: 0,
            last: None,
            folders: Vec::new(),
        };
        for file in files {
            let found = match self.state.borrow().library.as_ref() {
                Some(library) => self.checked(library.imported(file)),
                None => None,
            };
            match found {
                Some((when, folder)) => {
                    held.files.insert(file.path.clone());
                    held.last = held.last.max(Some(when));
                    held.folders.push(folder);
                }
                None => held.to_copy += file.size,
            }
        }
        held
    }

    /// Shows on the lines of the Import page what an import has just put on
    /// the drive. The origin is not read again: it holds what it held, and
    /// reading a full card takes minutes. The albums and the ticks given to
    /// the lines stay, but for those now imported whole, which are unticked.
    fn show_what_was_imported(&self) {
        let held: Vec<Held> = self
            .state
            .borrow()
            .import_lines
            .iter()
            .map(|line| self.held_of(&line.files))
            .collect();
        let speed = self.import_speed();
        for (line, held) in self.state.borrow_mut().import_lines.iter_mut().zip(held) {
            let total = line.files.len();
            let whole = held.files.len() == total;
            say_held(&line.words, &held, total, speed);
            if whole && !line.order.2 {
                line.check.set_active(false);
            }
            line.order.2 = whole;
            let mut tile = line.previews.first_child();
            while let Some(shown) = tile {
                if held.files.contains(Path::new(shown.widget_name().as_str())) {
                    shown.add_css_class("imported-preview");
                }
                tile = shown.next_sibling();
            }
            line.light_previews = held.files;
        }
        self.import.status.set_text("");
        self.arrange_import_lines();
        self.selection_changed();
    }

    fn scanned(&self, source: PathBuf, result: Result<Vec<SourceFile>, String>) {
        let awaited = self.state.borrow().scanned.clone();
        if awaited.map(|awaited| awaited.path) != Some(source) {
            return;
        }
        clear(&self.import.lines);
        let mut files = match result {
            Ok(files) => files,
            Err(error) => {
                self.import.lines.append(&left_label(&error, Some("error")));
                self.say(&error);
                return;
            }
        };
        if self.settings.borrow_positions() {
            borrow_positions(&mut files, self.longest_borrow());
        }
        let groups = group_by_event(&files);
        if groups.is_empty() {
            self.import
                .lines
                .append(&left_label(&tr("There is no file here."), None));
        }
        let speed = self.import_speed();
        let mut lines = Vec::new();
        let mut wanted = Vec::new();
        let mut places = Vec::new();
        for (row, group) in groups.into_iter().enumerate() {
            // The photos (a JPEG and its raw count once), and the rest.
            let mut photos: Vec<String> = Vec::new();
            let (mut films, mut others) = (0, 0);
            let held = self.held_of(&group.files);
            let known = held.files.len();
            for file in &group.files {
                match file.kind {
                    Kind::Jpeg | Kind::Heif | Kind::Raw => {
                        let stem = rangee_core::names::split_extension(&file.name)
                            .0
                            .to_lowercase();
                        if !photos.contains(&stem) {
                            photos.push(stem);
                        }
                    }
                    Kind::Other if rangee_core::film::is_film(&file.name) => films += 1,
                    Kind::Other => others += 1,
                }
            }
            let total = group.files.len();

            let check = gtk::CheckButton::new();
            check.set_valign(gtk::Align::Center);
            check.set_tooltip_text(Some(&tr("Import the photos of this line")));
            check.set_active(known < total);
            let sender = self.sender.clone();
            check.connect_toggled(move |_| post(&sender, Message::DaysChanged));

            let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
            words.set_valign(gtk::Align::Center);
            let day = left_label(&days_said(&group), None);
            // A wrapped name would run over the line below it.
            day.set_wrap(false);
            words.append(&day);
            let place = left_label(
                &match group.position {
                    Some((latitude, longitude)) => format!("{latitude:.4}, {longitude:.4}"),
                    None => tr("No position"),
                },
                None,
            );
            // The coordinates stay at hand once a name replaces them.
            place.set_tooltip_text(Some(&place.text()));
            place.set_wrap(false);
            words.append(&place);
            match group.position {
                Some(position) => places.push((row, PlaceKey::of(position))),
                None => place.add_css_class("dim-label"),
            }
            words.append(&left_label(
                &day_contents(photos.len() as u32, films, others),
                Some("dim-label"),
            ));
            say_held(&words, &held, total, speed);

            let previews = gtk::Box::new(gtk::Orientation::Horizontal, TILE_GAP);
            previews.set_valign(gtk::Align::Center);
            // Turns until the previews of the line have been read.
            let waiting = block_spinner(24);
            waiting.add_css_class(WAITING_PREVIEWS);
            previews.append(&waiting);
            // A cell that can be narrower than its previews: only those
            // that fit are shown, and a narrow window is not forced wider.
            let preview_cell = gtk::ScrolledWindow::new();
            preview_cell.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
            preview_cell.set_child(Some(&previews));
            preview_cell.set_hexpand(true);
            preview_cell.set_valign(gtk::Align::Center);
            preview_cell.set_size_request(
                MIN_PREVIEWS * (PREVIEW_SIZE + TILE_GAP) - TILE_GAP,
                PREVIEW_SIZE,
            );

            let album = gtk::Label::new(None);
            let album_tag = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            album_tag.add_css_class("album-tag");
            album_tag.set_valign(gtk::Align::Center);
            album_tag.set_halign(gtk::Align::Start);
            // A line partly imported into an album goes on into it.
            let already_in = album_holding(&held.folders);
            if let Some(name) = already_in {
                album.set_text(name);
            }
            album_tag.set_visible(already_in.is_some());
            album_tag.append(&album);
            let unassign = gtk::Button::from_icon_name("window-close-symbolic");
            unassign.add_css_class("flat");
            unassign.add_css_class("circular");
            unassign.set_tooltip_text(Some(&tr("Take this line out of the album")));
            let sender = self.sender.clone();
            unassign.connect_clicked(move |_| post(&sender, Message::UnassignAlbum(row)));
            album_tag.append(&unassign);

            wanted.push(previews_new_first(&group.files, &held.files));
            lines.push(ImportLine {
                light_previews: held.files,
                files: group.files,
                check,
                album,
                album_tag,
                previews,
                preview_cell,
                day,
                place,
                order: (group.day, group.position.map(PlaceKey::of), known == total),
                words,
            });
        }
        let table = gtk::Grid::new();
        table.set_row_spacing(12);
        table.set_column_spacing(12);
        if !lines.is_empty() {
            let ticks = tick_buttons(&self.sender, Message::TickLines);
            ticks.set_halign(gtk::Align::End);
            // One more than in the frame of the folders, for its border:
            // the two groups stand one above the other.
            ticks.set_margin_end(TICKS_FROM_THE_EDGE + 1);
            self.import.lines.append(&ticks);
            self.import.lines.append(&table);
        }
        // An armed brush takes the next click or drag over the lines;
        // otherwise a click ticks or unticks a line, and a drag does the
        // same to every line it passes over.
        let paint = gtk::GestureDrag::new();
        paint.set_propagation_phase(gtk::PropagationPhase::Capture);
        let armed = self.import.brush_armed.clone();
        let field = self.import.brush_name.clone();
        let sender = self.sender.clone();
        paint.connect_drag_begin(move |paint, across, down| {
            // A click on the lines does not take the focus by itself: the
            // field is left here, which arms the brush.
            if let Some(root) = field.root()
                && root
                    .focus()
                    .is_some_and(|focused| focused.is_ancestor(&field))
            {
                root.set_focus(gtk::Widget::NONE);
            }
            if armed.get() {
                paint.set_state(gtk::EventSequenceState::Claimed);
                post(&sender, Message::PaintAlbum(down));
            } else {
                // Not claimed: a box or a cross under the pointer keeps its
                // click, and takes the stroke away.
                post(
                    &sender,
                    Message::SelectStroke {
                        begins_at: Some(across),
                        down,
                    },
                );
            }
        });
        let armed = self.import.brush_armed.clone();
        let sender = self.sender.clone();
        paint.connect_drag_update(move |paint, _, moved| {
            if let Some((_, start)) = paint.start_point() {
                let down = start + moved;
                post(
                    &sender,
                    if armed.get() {
                        Message::PaintAlbum(down)
                    } else {
                        Message::SelectStroke {
                            begins_at: None,
                            down,
                        }
                    },
                );
            }
        });
        // One stroke per name typed.
        let armed = self.import.brush_armed.clone();
        let hint = self.import.brush_hint.clone();
        paint.connect_drag_end(move |_, _, _| {
            if armed.replace(false) {
                hint.set_text(&brush_hint_for(""));
            }
        });
        table.add_controller(paint);
        let service = self.settings.place_service();
        let naming = (!places.is_empty() && !service.is_empty())
            .then(|| self.library_root())
            .flatten();
        if naming.is_some() {
            let attribution = left_label(
                &format!("{} {ATTRIBUTION}", tr("Place names")),
                Some("dim-label"),
            );
            attribution.set_xalign(1.0);
            self.import.lines.append(&attribution);
        }
        let round = {
            let mut state = self.state.borrow_mut();
            state.import_lines = lines;
            state.import_table = table;
            state.scan_round
        };
        self.arrange_import_lines();
        let device = self.chosen_device().and_then(|plugged| {
            let state = self.state.borrow();
            let phone = state.phones.iter().find(|phone| phone.plugged == plugged)?;
            Some(phone.device.clone())
        });
        match device {
            Some(device) => {
                // Photos only: a film carries no preview to ask for.
                let photos: HashMap<PathBuf, DeviceFile> = self
                    .state
                    .borrow()
                    .import_lines
                    .iter()
                    .flat_map(|line| &line.files)
                    .filter(|file| file.kind != Kind::Other)
                    .filter_map(|file| Some((file.path.clone(), described(file)?)))
                    .collect();
                let wanted = wanted
                    .into_iter()
                    .map(|line| {
                        line.into_iter()
                            .filter_map(|path| {
                                let photo = photos.get(&path)?.clone();
                                Some((path, photo))
                            })
                            .collect()
                    })
                    .collect();
                tasks::spawn_device_previews(
                    self.sender.clone(),
                    device,
                    round,
                    wanted,
                    self.device_previews.clone(),
                    self.device_round.clone(),
                    self.device_round.load(Ordering::Relaxed),
                );
            }
            None => tasks::spawn_previews(self.sender.clone(), round, wanted),
        }
        if let Some(root) = naming {
            let language = self.place_language();
            tasks::spawn_place_names(self.sender.clone(), round, root, service, language, places);
        }
        self.selection_changed();
    }

    /// Asks whether the album being named goes to each copy and storage, when
    /// it is a new one: of the others, that is said already.
    fn ask_backups_of_new_album(&self) {
        clear(&self.import.backups);
        let name = self.import.brush_name.text().trim().to_string();
        if name.is_empty() || self.holds_album(&name) {
            return;
        }
        let said = self.import.backed_up.borrow().get(&name).cloned();
        let said = said.unwrap_or_default();
        let keeping = |keeper: Keeper| {
            let (backed_up, album) = (self.import.backed_up.clone(), name.clone());
            move |send| {
                let mut backed_up = backed_up.borrow_mut();
                let said = backed_up.entry(album.clone()).or_default();
                said.insert(keeper.clone(), send);
            }
        };
        // Nothing can be said to a copy that is away.
        for copy in self.copies.used().iter().filter(|c| c.answers()) {
            let to = Keeper::Copy(copy.root.clone());
            let before = said.get(&to).copied();
            let before = before.unwrap_or_else(|| copy.said_of(Some(&name)));
            let choice = albums_page::copy_choice(copy, before, keeping(to));
            self.import.backups.append(&choice);
        }
        for storage in self
            .storages
            .borrow()
            .iter()
            .filter(|one| one.takes_albums())
        {
            let to = Keeper::Storage(storage.id);
            let before = said.get(&to).copied();
            let before = before.unwrap_or_else(|| storage.sends.said_of(Some(&name)));
            let choice = albums_page::backup_choice(storage, before, keeping(to));
            self.import.backups.append(&choice);
        }
    }

    fn holds_album(&self, name: &str) -> bool {
        self.albums()
            .iter()
            .any(|album| album.target.name() == Some(name))
    }

    /// Keeps what was said of the copies and the backup of the albums an import
    /// makes.
    fn keep_backups_of_new_albums(&self, batches: &[Batch]) {
        let albums: BTreeSet<&str> = batches
            .iter()
            .filter_map(|batch| batch.album.as_deref())
            .collect();
        for album in albums {
            let said = self.import.backed_up.borrow_mut().remove(album);
            for (keeper, send) in said.unwrap_or_default() {
                let id = match keeper {
                    Keeper::Storage(id) => id,
                    Keeper::Copy(copy) => {
                        // Made by this import: nothing of it leaves.
                        let (album, said) = (Some(album.to_string()), send);
                        post(&self.sender, Message::AlbumCopyAgreed { copy, album, said });
                        continue;
                    }
                };
                if let Some(mut storage) = self.settings.storage(id) {
                    storage.sends.say(Some(album), send);
                    self.backup_kept(self.settings.keep_storage(&storage));
                    self.tally_wanted.set(true);
                }
            }
        }
    }

    /// Shows, under the album name being typed, the existing albums whose
    /// name holds it.
    fn suggest_albums(&self) {
        let typed = self.import.brush_name.text().trim().to_lowercase();
        let mut names: Vec<String> = self
            .albums()
            .iter()
            .filter_map(|album| album.target.name().map(str::to_string))
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        let names = names_holding(&names, &typed);
        clear(&self.import.album_choices);
        if names.is_empty()
            || !self.import.brush_name.has_focus()
                && !self
                    .import
                    .brush_name
                    .first_child()
                    .is_some_and(|text| text.has_focus())
        {
            self.import.album_popover.popdown();
            return;
        }
        for name in names {
            let choice = gtk::Button::new();
            choice.set_child(Some(&left_label(&name, None)));
            choice.add_css_class("flat");
            choice.set_tooltip_text(Some(&tr("Use the name of this album")));
            let field = self.import.brush_name.clone();
            choice.connect_clicked(move |_| {
                field.set_text(&name);
                field.set_position(-1);
            });
            self.import.album_choices.append(&choice);
        }
        self.import.album_popover.popup();
    }

    /// Puts the lines of the Import page in the order chosen.
    fn arrange_import_lines(&self) {
        let state = self.state.borrow();
        let table = &state.import_table;
        while let Some(cell) = table.first_child() {
            table.remove(&cell);
        }
        let by_place = self.settings.import_by_place();
        let keys: Vec<LineOrder> = state.import_lines.iter().map(|line| line.order).collect();
        for (row, index) in line_order(&keys, by_place).into_iter().enumerate() {
            let line = &state.import_lines[index];
            // What the lines are sorted by comes first, in bold.
            let (first, second) = if by_place {
                (&line.place, &line.day)
            } else {
                (&line.day, &line.place)
            };
            first.add_css_class("heading");
            second.remove_css_class("heading");
            line.words.reorder_child_after(first, gtk::Widget::NONE);
            line.words.reorder_child_after(second, Some(first));
            let row = row as i32;
            table.attach(&line.check, 0, row, 1, 1);
            table.attach(&line.words, 1, row, 1, 1);
            table.attach(&line.preview_cell, 2, row, 1, 1);
            table.attach(&line.album_tag, 3, row, 1, 1);
        }
        // Tells how wide the column of the previews is, and when it changes.
        let room = gtk::DrawingArea::new();
        room.set_hexpand(true);
        let sender = self.sender.clone();
        room.connect_resize(move |_, width, _| post(&sender, Message::PreviewRoom(width)));
        table.attach(&room, 2, state.import_lines.len() as i32, 1, 1);
    }

    /// Puts the first frame of the film in `file` on its tile of the Import
    /// page once it is read, and shows it bigger under the pointer as the
    /// photos are.
    fn show_frame_on(&self, tile: &gtk::Image, file: PathBuf) {
        // A tile of a card scanned again is gone when its frame comes.
        let tile = tile.downgrade();
        let sender = self.sender.clone();
        self.film_frames.frame_of(file.clone(), move |pixels| {
            glib::spawn_future_local(async move {
                let small = gio::spawn_blocking(move || thumbnail_of_pixels(pixels)).await;
                let jpeg = match small {
                    Ok(Ok(jpeg)) => jpeg,
                    Ok(Err(reason)) => {
                        post(
                            &sender,
                            Message::Log(format!("{}: {reason}", file.display())),
                        );
                        return;
                    }
                    Err(_) => {
                        post(&sender, Message::Log(tr("Could not read a picture")));
                        return;
                    }
                };
                let Some(tile) = tile.upgrade() else {
                    return;
                };
                let frame = Thumbnail {
                    jpeg,
                    orientation: 1,
                    photo_size: None,
                };
                match cover(&frame) {
                    Ok(texture) => {
                        tile.set_paintable(Some(&texture));
                        tile.set_pixel_size(PREVIEW_SIZE);
                        tile.remove_css_class("empty");
                        // The rounded corners clip the picture.
                        tile.set_overflow(gtk::Overflow::Hidden);
                        enlarge_on_hover(&tile, Enlarged::Frame(frame.jpeg), &sender);
                    }
                    Err(error) => post(
                        &sender,
                        Message::Log(format!("{}: {error}", file.display())),
                    ),
                }
            });
        });
    }

    /// Shows as many previews of a line as there is room for.
    fn fit_previews(previews: &gtk::Box, room: i32) {
        let tiles: Vec<gtk::Widget> =
            std::iter::successors(previews.first_child(), |tile| tile.next_sibling()).collect();
        // Those still to import come first in the line.
        let new = tiles
            .iter()
            .take_while(|tile| !tile.has_css_class("imported-preview"))
            .count();
        let shown = shown_new_first(new, tiles.len() - new, room);
        for (index, tile) in tiles.iter().enumerate() {
            tile.set_visible(shown.contains(&index));
        }
    }

    /// The ticked lines, each with the album it names if it names one.
    fn selected_batches(&self) -> Vec<Batch> {
        let said = self.import.said.borrow();
        self.state
            .borrow()
            .import_lines
            .iter()
            .filter(|line| line.check.is_active())
            .map(|line| {
                let name = line.album.text().trim().to_string();
                Batch {
                    said: said.get(&name).map(said_at_import).unwrap_or_default(),
                    // The album is optional: without one, photos are filed by day.
                    album: (!name.is_empty()).then_some(name),
                    files: line.files.clone(),
                }
            })
            .collect()
    }

    /// Updates what the Import page says about what will be imported.
    fn selection_changed(&self) {
        let batches = self.selected_batches();
        let files = || batches.iter().flat_map(|batch| &batch.files);
        let count = files().count();
        self.import
            .start
            .set_sensitive(count > 0 && self.library_root().is_some());
        self.import.room.set_text("");
        self.import.room.remove_css_class("error");
        if count == 0 {
            self.import.destination.set_text("");
            return;
        }
        let Some(root) = self.library_root() else {
            self.import
                .destination
                .set_text(&tr("Select the working drive first, from Home."));
            return;
        };
        self.import.destination.set_text(&format!(
            "{count} {}, {}\n{} {}",
            tr("files"),
            glib::format_size(files().map(|file| file.size).sum()),
            tr("Goes to"),
            root.display(),
        ));
        // What the drive holds already is not copied again.
        let to_copy = {
            let state = self.state.borrow();
            let held: HashSet<&PathBuf> = state
                .import_lines
                .iter()
                .flat_map(|line| &line.light_previews)
                .collect();
            files()
                .filter(|file| !held.contains(&file.path))
                .map(|file| file.size)
                .sum()
        };
        // Without an answer nothing is said of it: the import checks again.
        if let Ok(free) = rangee_core::platform::available_space(&root) {
            let (said, lacking) = room_said(free, to_copy);
            self.import.room.set_text(&said);
            if lacking {
                self.import.room.add_css_class("error");
            }
        }
    }

    /// Starts importing the ticked lines. Unless `as_it_is`, an album name
    /// typed but given to none of them is asked about first.
    fn start_import(&self, as_it_is: bool) {
        let batches = self.selected_batches();
        let Some(root) = self.library_root() else {
            return;
        };
        let count: usize = batches.iter().map(|batch| batch.files.len()).sum();
        if count == 0 {
            return;
        }
        let albums: Vec<&str> = batches
            .iter()
            .filter_map(|batch| batch.album.as_deref())
            .collect();
        let mut warnings: Vec<String> = Vec::new();
        if let Some((_, _, worries)) = &self.state.borrow().health
            && !worries.is_empty()
        {
            let said: Vec<String> = worries.iter().map(worry_text).collect();
            warnings.push(format!(
                "{} {}",
                tr("The working drive reports a problem with its health:"),
                said.join("; ")
            ));
        }
        if let Some(name) = forgotten_album(&self.import.brush_name.text(), &albums) {
            warnings.push(format!(
                "{} “{name}” {}",
                tr("The album"),
                tr("is not assigned to any line to import.")
            ));
        }
        let left_out = {
            let state = self.state.borrow();
            let lines: Vec<(bool, String, bool)> = state
                .import_lines
                .iter()
                .map(|line| {
                    (
                        line.check.is_active(),
                        line.album.text().to_string(),
                        line.light_previews.len() == line.files.len(),
                    )
                })
                .collect();
            albums_left_out(&lines)
        };
        if !left_out.is_empty() {
            warnings.push(format!(
                "{} {}",
                tr("Lines assigned to an album are not selected, and will not be imported:"),
                left_out.join(", ")
            ));
        }
        if !as_it_is && !warnings.is_empty() {
            let (cancel, accept) = (tr("Cancel"), tr("Import anyway"));
            let dialog = gtk::AlertDialog::builder()
                .message(warnings.join("\n\n"))
                .detail(tr(
                    "Cancel to go back to the list. An album name goes to the lines you click after typing it, and only ticked lines are imported; lines without an album are filed by day.",
                ))
                .buttons([cancel.as_str(), accept.as_str()])
                .cancel_button(0)
                .default_button(0)
                .modal(true)
                .build();
            let sender = self.sender.clone();
            dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |answer| {
                if matches!(answer, Ok(1)) {
                    post(&sender, Message::StartImportAsItIs);
                }
            });
            return;
        }
        for name in batches.iter().filter_map(|batch| batch.album.as_ref()) {
            if let Err(error) = validate_album_name(name) {
                self.import.status.set_text(&error.to_string());
                return;
            }
        }
        self.keep_backups_of_new_albums(&batches);
        let source = self.state.borrow().scanned.clone();
        self.import
            .status
            .set_text(&tr("Import started. Follow it in Tasks, at the bottom."));
        self.launch_import(
            root,
            source,
            batches,
            self.settings.delete_from_card_default(),
        );
    }

    /// Starts an import as a task. `delete_wanted` is whether its files are
    /// to be deleted from the origin afterwards, where that is possible.
    fn launch_import(
        &self,
        root: PathBuf,
        source: Option<Source>,
        batches: Vec<Batch>,
        delete_wanted: bool,
    ) {
        let count: usize = batches.iter().map(|batch| batch.files.len()).sum();
        // Nothing can be deleted from a write-protected source: the choice
        // is not offered, and says why.
        let plugged = source.as_ref().and_then(|source| source.device.clone());
        let device = match &plugged {
            Some(plugged) => {
                let state = self.state.borrow();
                let phone = state.phones.iter().find(|phone| phone.plugged == *plugged);
                let Some(phone) = phone else {
                    self.import
                        .status
                        .set_text(&tr("The phone or the camera is no longer plugged."));
                    return;
                };
                Some((phone.device.clone(), phone.who.clone()))
            }
            None => None,
        };
        let protected = device.is_none()
            && source.as_ref().is_some_and(|source| {
                self.checked(rangee_core::platform::is_read_only(&source.path))
            });
        // Only a card, a phone or a camera may start with deletion ticked;
        // a folder never does.
        let from_card = source
            .as_ref()
            .is_some_and(|source| source.card || source.device.is_some());
        let delete_after = Arc::new(AtomicBool::new(from_card && !protected && delete_wanted));
        let title = format!("{} — {count} {}", tr("Import"), tr("files"));
        let (task, cancel) = self.add_task(&title, Some(delete_after.clone()), true);
        if protected
            && let Some(check) = self
                .state
                .borrow()
                .tasks
                .get(&task)
                .and_then(|widgets| widgets.delete_check.as_ref())
        {
            check.set_sensitive(false);
            check.set_label(Some(&format!(
                "{} — {}",
                tr("Delete files from the origin once copied and verified"),
                tr(
                    "not possible: the origin is write-protected (on a card, check the lock switch)"
                ),
            )));
        }
        // What a phone holds is not found again by a path: its import does
        // not start again by itself, and asking for it again skips what
        // was taken.
        if let (Some(source), Some(widgets)) = (
            source.filter(|source| source.device.is_none()),
            self.state.borrow_mut().tasks.get_mut(&task),
        ) {
            widgets.plan = Some(Plan {
                root: root.clone(),
                work: Work::Import {
                    source,
                    batches: batches
                        .iter()
                        .map(|batch| {
                            (
                                batch.album.clone(),
                                batch.files.iter().map(|file| file.path.clone()).collect(),
                                batch.said.clone(),
                            )
                        })
                        .collect(),
                    delete_after: delete_after.clone(),
                },
            });
        }
        self.log_line(&title);
        tasks::spawn_import(
            self.sender.clone(),
            task,
            root,
            device,
            batches,
            cancel,
            tasks::Deleting {
                ticked: delete_after,
                ask: from_card && !protected,
            },
        );
    }

    // ----- verify --------------------------------------------------------

    fn fill_verify(&self) {
        let albums: Vec<AlbumTarget> = self.albums().into_iter().map(|a| a.target).collect();
        let mut names = vec![tr("The whole drive")];
        names.extend(albums.iter().map(AlbumTarget::relative_path));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        self.verify
            .scope
            .set_model(Some(&gtk::StringList::new(&names)));
        self.verify
            .resume
            .set_sensitive(self.settings.verify_started().is_some());
        self.state.borrow_mut().verify_albums = albums;
    }

    fn start_verify(&self) {
        let Some(root) = self.library_root() else {
            return;
        };
        let all = self.state.borrow().verify_albums.clone();
        // Entry 0 of the list is the whole drive.
        let chosen = self.verify.scope.selected() as usize;
        let albums = match chosen.checked_sub(1).and_then(|index| all.get(index)) {
            Some(album) => vec![album.clone()],
            None => all,
        };
        let since = if self.verify.resume.is_active() {
            self.settings.verify_started()
        } else {
            let now = rangee_core::now_utc();
            if let Err(error) = self.settings.set_verify_started(&now) {
                self.say(&format!("{}: {error}", tr("Could not save the settings")));
            }
            None
        };
        self.verify.status.set_text(&tr(
            "Verification started. Follow it in Tasks, at the bottom.",
        ));
        self.launch_verify(root, albums, since);
    }

    /// Syncs the active working drive with the copy at `there`, as a task.
    /// A copy another computer marked as in use is left alone.
    /// `then` is what to do once it went to its end.
    fn sync_copy(&self, there: PathBuf, then: Option<Message>) {
        let Some(here) = self.library_root() else {
            return;
        };
        if self.used_elsewhere(
            &there,
            &tr("marked as in use by another computer; it is not synced"),
        ) {
            return;
        }
        if !self.copies.is_free(&there) {
            self.say(&self.why_busy(&there));
            return;
        }
        let title = format!(
            "{} — {} ↔ {}",
            tr("Sync"),
            folder_name(&here),
            folder_name(&there)
        );
        let (task, cancel) = self.add_task(&title, None, true);
        self.log_line(&title);
        self.copies.running.borrow_mut().insert(there.clone());
        tasks::spawn_sync_copies(self.sender.clone(), task, here, there, then, cancel);
    }

    /// Reads every photo of a copy again.
    fn check_copy(self: &Rc<Self>, copy: PathBuf) {
        if self.used_elsewhere(
            &copy,
            &tr("marked as in use by another computer; it is not checked"),
        ) {
            return;
        }
        if !self.copies.is_free(&copy) {
            self.say(&self.why_busy(&copy));
            return;
        }
        let title = format!("{} — {}", tr("Check"), folder_name(&copy));
        let (task, cancel) = self.add_task(&title, None, true);
        self.log_line(&title);
        self.copies.checked.borrow_mut().insert(copy.clone());
        self.show_copies_again();
        tasks::spawn_check_copy(self.sender.clone(), task, copy, cancel);
    }

    /// Why nothing else can be done with a copy now.
    fn why_busy(&self, copy: &Path) -> String {
        if self.copies.is_running(copy) {
            tr("This copy is being synced: wait for the end.")
        } else {
            tr("This copy is being checked: wait for the end, or stop it.")
        }
    }

    /// Whether the drive at `root` is a copy that leaves some albums out.
    fn holds_some_only(&self, root: &Path) -> bool {
        match KeptAlbums::read(root) {
            Ok(choice) => !choice.is_whole(),
            Err(error) => {
                self.say(&error.to_string());
                false
            }
        }
    }

    /// Syncs the next of the copies that wait for it.
    fn sync_next_copy(&self) {
        let next = self.copies_to_sync.borrow_mut().pop_front();
        if let Some(copy) = next {
            self.sync_copy(copy, None);
        }
    }

    /// Why no copy is shown in the settings.
    fn why_no_copy(&self) -> String {
        match self.library_root() {
            None => tr("Select the working drive first: a copy is made of it."),
            Some(_) if self.albums_page.is_partial() => tr(
                "The active working drive holds only some of the albums. To choose the albums of each copy, work on the drive that holds them all.",
            ),
            Some(_) => String::new(),
        }
    }

    /// Whether another computer marked the drive at `there` as in use, or
    /// nothing tells; `said` is then shown.
    fn used_elsewhere(&self, there: &Path, said: &str) -> bool {
        let Some(computer) = self.computer() else {
            return true;
        };
        match rangee_core::in_use::read(there) {
            Ok(Some(mark)) if mark.computer != computer => {
                self.say(&format!(
                    "{}: {said} ({})",
                    folder_name(there),
                    in_use_by(&mark)
                ));
                true
            }
            Ok(_) => false,
            Err(error) => {
                self.say(&error.to_string());
                true
            }
        }
    }

    /// Brings these albums of the library at `there` to the one at `here`,
    /// as a task.
    fn launch_bring(&self, here: PathBuf, there: PathBuf, albums: Vec<Option<String>>) {
        let title = format!(
            "{} — {} → {}",
            tr("Bring photos"),
            folder_name(&there),
            folder_name(&here)
        );
        let (task, cancel) = self.add_task(&title, None, true);
        if let Some(widgets) = self.state.borrow_mut().tasks.get_mut(&task) {
            widgets.plan = Some(Plan {
                root: here.clone(),
                work: Work::Bring {
                    from: there.clone(),
                    albums: albums.clone(),
                },
            });
        }
        self.log_line(&title);
        tasks::spawn_bring(self.sender.clone(), task, here, there, albums, cancel);
    }

    /// Starts a verification as a task; files found intact since `since`
    /// are not read again.
    fn launch_verify(&self, root: PathBuf, albums: Vec<AlbumTarget>, since: Option<String>) {
        let title = format!("{} — {} {}", tr("Verify"), albums.len(), tr("albums"));
        let (task, cancel) = self.add_task(&title, None, true);
        if let Some(widgets) = self.state.borrow_mut().tasks.get_mut(&task) {
            widgets.plan = Some(Plan {
                root: root.clone(),
                work: Work::Verify {
                    albums: albums.iter().map(AlbumTarget::relative_path).collect(),
                },
            });
        }
        self.log_line(&title);
        tasks::spawn_verify(self.sender.clone(), task, root, albums, since, cancel);
    }

    // ----- tasks kept for the next launch --------------------------------

    /// Writes, on their working drive, the running tasks that can start
    /// again, added to those already waiting there.
    fn save_unfinished(&self) {
        let mut by_drive: HashMap<PathBuf, Vec<Unfinished>> = HashMap::new();
        for task in self.state.borrow().tasks.values() {
            let (false, Some(plan)) = (task.finished, &task.plan) else {
                continue;
            };
            by_drive
                .entry(plan.root.clone())
                .or_default()
                .push(match &plan.work {
                    Work::Import {
                        source,
                        batches,
                        delete_after,
                    } => Unfinished::Import {
                        source: source.path.clone(),
                        card: source.card,
                        delete_after: delete_after.load(Ordering::Relaxed),
                        batches: batches.clone(),
                    },
                    Work::Verify { albums } => Unfinished::Verify {
                        albums: albums.clone(),
                    },
                    Work::Bring { from, albums } => Unfinished::Bring {
                        from: from.clone(),
                        albums: albums.clone(),
                    },
                });
        }
        for (root, mut tasks) in by_drive {
            let saved = resume::read(&root).and_then(|mut waiting| {
                waiting.append(&mut tasks);
                resume::save(&root, &waiting)
            });
            if let Err(error) = saved {
                self.say(&format!(
                    "{}: {error}",
                    tr("Could not keep the tasks for the next launch")
                ));
            }
        }
    }

    /// Starts again the tasks of a drive that quitting stopped. An import
    /// whose origin is not plugged in keeps waiting.
    fn resume_unfinished(&self, root: &Path) {
        let waiting = match resume::read(root) {
            Ok(waiting) => waiting,
            Err(error) => return self.say(&error.to_string()),
        };
        let mut still_waiting = Vec::new();
        for task in waiting {
            match task {
                Unfinished::Import { ref source, .. } if !source.is_dir() => {
                    self.say(&format!(
                        "{} {}",
                        tr("An import waits to be resumed. Plug in its origin, then open the working drive again:"),
                        source.display()
                    ));
                    still_waiting.push(task);
                }
                Unfinished::Import {
                    source,
                    card,
                    delete_after,
                    batches,
                } => {
                    self.say(&format!(
                        "{} {}",
                        tr("Resuming the import from"),
                        source.display()
                    ));
                    tasks::spawn_resume_import(
                        self.sender.clone(),
                        root.to_path_buf(),
                        source,
                        card,
                        delete_after,
                        batches,
                        self.settings
                            .borrow_positions()
                            .then(|| self.longest_borrow()),
                    );
                }
                Unfinished::Bring { ref from, .. } if !Library::exists(from) => {
                    self.say(&format!(
                        "{} {}",
                        tr("Photos wait to be brought. Plug in their drive, then open the working drive again:"),
                        from.display()
                    ));
                    still_waiting.push(task);
                }
                Unfinished::Bring { from, albums } => {
                    if self.used_elsewhere(
                        &from,
                        &tr("marked as in use by another computer; its photos are not brought"),
                    ) {
                        still_waiting.push(Unfinished::Bring { from, albums });
                    } else {
                        self.launch_bring(root.to_path_buf(), from, albums);
                    }
                }
                Unfinished::Verify { albums } => {
                    let albums: Vec<AlbumTarget> = albums
                        .iter()
                        .filter_map(|path| AlbumTarget::from_relative_path(path))
                        .collect();
                    self.launch_verify(root.to_path_buf(), albums, self.settings.verify_started());
                }
            }
        }
        if let Err(error) = resume::save(root, &still_waiting) {
            self.say(&error.to_string());
        }
    }

    // ----- other programs ------------------------------------------------

    /// The file to look at of each selected photo.
    fn selected_files(&self) -> Vec<PathBuf> {
        let Some(root) = self.library_root() else {
            return Vec::new();
        };
        selected_rows(&self.photo_selection)
            .iter()
            .map(|row| {
                let photo = &row.borrow::<ListedPhoto>().photo;
                root.join(&photo.album).join(&photo.viewable_file)
            })
            .collect()
    }

    /// The files of the selected photo: the picture and, when there is one,
    /// the raw file. Of several selected photos, the first.
    fn files_of_selected_photo(&self) -> Vec<PathBuf> {
        let (Some(root), Some(row)) = (
            self.library_root(),
            selected_rows(&self.photo_selection).into_iter().next(),
        ) else {
            return Vec::new();
        };
        let photo = &row.borrow::<ListedPhoto>().photo;
        let album = root.join(&photo.album);
        let mut files = vec![album.join(&photo.viewable_file)];
        if photo.preferred_file != photo.viewable_file {
            files.push(album.join(&photo.preferred_file));
        }
        files
    }

    /// The file of the selected photo that suits an action.
    fn selected_file(&self, action: OpenWith) -> Option<PathBuf> {
        let root = self.library_root()?;
        // Of several selected photos, the first is the one acted on.
        let row = selected_rows(&self.photo_selection).into_iter().next()?;
        let photo = &row.borrow::<ListedPhoto>().photo;
        // A raw developer gets the raw file; the others get the JPEG, which
        // every program reads.
        let file = match action {
            OpenWith::Raw => &photo.preferred_file,
            OpenWith::Here | OpenWith::Edit | OpenWith::View => &photo.viewable_file,
        };
        Some(root.join(&photo.album).join(file))
    }

    /// The photos before and after the one selected, the next one first.
    /// Left out: films, and photos of which an exported copy is shown.
    fn photos_beside(&self) -> Vec<PathBuf> {
        let (Some(root), Some(shown)) =
            (self.library_root(), first_selected(&self.photo_selection))
        else {
            return Vec::new();
        };
        [true, false]
            .into_iter()
            .filter_map(|next| self.photo_beside(shown, next))
            .filter_map(|place| self.photos.item(place))
            .filter_map(|row| row.downcast::<glib::BoxedAnyObject>().ok())
            .filter_map(|row| {
                let photo = &row.borrow::<ListedPhoto>().photo;
                let exports = self.exports.borrow();
                let exported = exports
                    .get(&picture_key(photo))
                    .is_some_and(|copies| !copies.is_empty());
                (!exported).then(|| root.join(&photo.album).join(&photo.viewable_file))
            })
            .filter(|path| !is_film(path))
            .collect()
    }

    /// Shows a photo in the viewer, in place of the list. An exported copy
    /// `may_change`; the file of the camera does not.
    fn view(&self, path: PathBuf, may_change: bool) {
        self.state.borrow_mut().viewing = Some(path.clone());
        self.zoom.reset();
        self.photo_stack.set_visible_child_name("viewer");
        self.viewer.grab_focus();
        if is_film(&path) {
            self.viewer_reading.set_visible(false);
            self.picture.set_paintable(gdk::Paintable::NONE);
            self.film.set_file(Some(&gio::File::for_path(&path)));
            self.viewer_stack.set_visible_child_name("film");
        } else {
            // A film left there would go on playing, and be heard.
            self.film.set_file(gio::File::NONE);
            self.viewer_stack.set_visible_child_name("photo");
            let ready = self
                .read_ahead
                .show(&path, may_change, self.photos_beside());
            self.viewer_reading.set_visible(ready.is_none());
            if let Some(photo) = ready {
                self.picture.set_paintable(Some(&photo));
            }
        }
    }

    /// Shows in the viewer the version of the selected photo that is asked
    /// for, `camera` being the file the camera made, and says which it is.
    fn view_version(&self, camera: PathBuf) {
        let exports = selected_rows(&self.photo_selection)
            .first()
            .and_then(|row| {
                let key = picture_key(&row.borrow::<ListedPhoto>().photo);
                self.exports.borrow().get(&key).cloned()
            })
            .unwrap_or_default();
        let shown = self.state.borrow().version;
        self.render_button
            .set_visible(exports.is_empty() && self.to_render().is_some());
        self.render_button.set_sensitive(true);
        self.render_button.set_label(&tr("Render with darktable"));
        let text = version_text(shown, &exports);
        self.viewer_version.set_visible(text.is_some());
        self.viewer_version.set_text(&text.unwrap_or_default());
        match (exports.get(shown), self.selected_album_dir()) {
            (Some(export), Some(album)) => self.view(album.join(export), true),
            _ => self.view(camera, false),
        }
    }

    /// What darktable can render of the selected photo: how to start it,
    /// and the file of the photo it keeps edit steps for. `None` when
    /// darktable cannot be started from here or keeps nothing for it.
    fn to_render(&self) -> Option<(Vec<String>, String)> {
        let rows = selected_rows(&self.photo_selection);
        let photo = &rows.first()?.borrow::<ListedPhoto>().photo;
        let wanted = rangee_core::xmp::sidecar_name(&photo.preferred_file);
        let has_steps = self
            .other_sidecars
            .borrow()
            .get(&picture_key(photo))
            .is_some_and(|names| names.contains(&wanted));
        if !has_steps {
            return None;
        }
        let command = self.darktable.get_or_init(crate::darktable::command);
        Some((command.clone()?, photo.preferred_file.clone()))
    }

    /// Asks darktable for a copy of the photo in the viewer, with its
    /// edits. It is written where darktable exports, and is from then on
    /// an exported copy like any other.
    fn render_with_darktable(&self) {
        let (Some((command, file)), Some(album_dir)) =
            (self.to_render(), self.selected_album_dir())
        else {
            return;
        };
        let rows = selected_rows(&self.photo_selection);
        let Some(row) = rows.first() else {
            return;
        };
        let photo = picture_key(&row.borrow::<ListedPhoto>().photo);
        self.render_button.set_sensitive(false);
        self.render_button.set_label(&tr("Rendering…"));
        let place = crate::darktable::export_place(&file);
        tasks::spawn_render(self.sender.clone(), command, album_dir, photo, file, place);
    }

    /// Takes in the copy darktable rendered: the master learns of it, and
    /// the viewer shows it if it is still on that photo.
    fn rendered(&self, photo: (String, String), result: Result<String, String>) {
        let place = match result {
            Ok(place) => place,
            Err(error) => {
                self.say(&format!("{}: {error}", tr("darktable could not render")));
                self.render_button.set_sensitive(true);
                self.render_button.set_label(&tr("Render with darktable"));
                return;
            }
        };
        if let Some(album) = AlbumTarget::from_relative_path(&photo.0) {
            let noted = match self.state.borrow_mut().library.as_mut() {
                Some(library) => library.note_kept_by_other_software(&album),
                None => Ok(()),
            };
            self.checked(noted);
        }
        self.exports
            .borrow_mut()
            .entry(photo.clone())
            .or_default()
            .push(place);
        let rows = selected_rows(&self.photo_selection);
        let still_shown = self.viewer_shown()
            && rows
                .first()
                .is_some_and(|row| picture_key(&row.borrow::<ListedPhoto>().photo) == photo);
        if still_shown && let Some(camera) = self.selected_file(OpenWith::Here) {
            self.state.borrow_mut().version = 0;
            self.view_version(camera);
        }
    }

    /// The folder of the album of the first selected photo.
    fn selected_album_dir(&self) -> Option<PathBuf> {
        let root = self.library_root()?;
        let row = selected_rows(&self.photo_selection).into_iter().next()?;
        Some(root.join(&row.borrow::<ListedPhoto>().photo.album))
    }

    /// Goes to the next version of the photo in the viewer, and back to
    /// the first after the last.
    fn next_version(&self) {
        if !self.viewer_shown() {
            return;
        }
        let versions = selected_rows(&self.photo_selection)
            .first()
            .and_then(|row| {
                let key = picture_key(&row.borrow::<ListedPhoto>().photo);
                self.exports.borrow().get(&key).map(Vec::len)
            })
            .unwrap_or(0)
            + 1;
        let Some(camera) = self.selected_file(OpenWith::Here) else {
            return;
        };
        {
            let mut state = self.state.borrow_mut();
            state.version = (state.version + 1) % versions;
        }
        self.view_version(camera);
    }

    /// Shows the selected photos side by side, in place of the list. The
    /// first is the chosen one, which the keys act on.
    fn compare_selected(&self) {
        use crate::compare::{Compared, FEWEST, MOST, edge_for};
        if self.stack.visible_child_name().as_deref() != Some("photos")
            || self.photo_stack.visible_child_name().as_deref() != Some("list")
        {
            return;
        }
        let Some(root) = self.library_root() else {
            return;
        };
        let photos: Vec<Compared> = {
            let pictures = self.pictures.borrow();
            selected_rows(&self.photo_selection)
                .iter()
                .map(|row| {
                    let photo = &row.borrow::<ListedPhoto>().photo;
                    let key = picture_key(photo);
                    let small = pictures
                        .jpegs
                        .get(&key.0)
                        .and_then(|album| album.get(&key.1))
                        .filter(|jpeg| !jpeg.is_empty())
                        .and_then(|jpeg| gdk::Texture::from_bytes(jpeg).ok());
                    Compared {
                        key,
                        name: photo.stem.clone(),
                        path: root.join(&photo.album).join(&photo.viewable_file),
                        small,
                    }
                })
                .collect()
        };
        if !(FEWEST..=MOST).contains(&photos.len()) {
            self.say(&tr("Select from 2 to 16 photos to compare them"));
            return;
        }
        if photos.iter().any(|photo| is_film(&photo.path)) {
            self.say(&tr("Films cannot be compared: unselect them first"));
            return;
        }
        let round = self.compare_round.get() + 1;
        self.compare_round.set(round);
        let paths = photos.iter().map(|photo| photo.path.clone()).collect();
        let edge = edge_for(photos.len());
        self.compare.show(photos);
        self.photo_stack.set_visible_child_name("compare");
        self.select_only(&self.compare.chosen_key().into_iter().collect::<Vec<_>>());
        self.show_compared();
        tasks::spawn_load_compared(self.sender.clone(), round, paths, edge);
    }

    /// Writes on each photo compared its stars and whether it is marked.
    fn show_compared(&self) {
        let marked: HashSet<(String, String)> = self
            .listed_rows()
            .iter()
            .filter(|row| row.borrow::<ListedPhoto>().photo.marked)
            .map(|row| picture_key(&row.borrow::<ListedPhoto>().photo))
            .collect();
        let said = self.said.borrow();
        self.compare.for_each_pane(|pane| {
            rating::show(
                &pane.stars,
                said.get(&pane.key),
                self.own_stars.borrow().get(&pane.key).copied(),
            );
            pane.trash.set_visible(marked.contains(&pane.key));
        });
    }

    /// Selects these photos of the list and no other.
    fn select_only(&self, keys: &[(String, String)]) {
        self.photo_selection.unselect_all();
        for place in 0..self.photos.n_items() {
            let photo = self.photos.item(place);
            let Some(row) = photo.and_downcast::<glib::BoxedAnyObject>() else {
                continue;
            };
            if keys.contains(&picture_key(&row.borrow::<ListedPhoto>().photo)) {
                self.photo_selection.select_item(place, false);
            }
        }
    }

    /// Goes back to the list, the photos that were compared selected again.
    fn close_compare(&self) {
        if self.photo_stack.visible_child_name().as_deref() != Some("compare") {
            return;
        }
        let compared = self.compare.keys();
        self.compare.clear();
        self.photo_stack.set_visible_child_name("list");
        self.select_only(&compared);
        self.photo_grid.grab_focus();
    }

    /// Makes one of the photos compared the chosen and only selected one.
    fn choose_compared(&self, place: usize) {
        self.compare.choose(place);
        self.select_only(&self.compare.chosen_key().into_iter().collect::<Vec<_>>());
    }

    fn close_viewer(&self) {
        self.from_comparison.set(false);
        self.compare.clear();
        self.photo_stack.set_visible_child_name("list");
        self.empty_viewer();
    }

    fn empty_viewer(&self) {
        self.state.borrow_mut().viewing = None;
        self.read_ahead.forget();
        self.viewer_reading.set_visible(false);
        // A decoded photo is large: it is not kept once out of sight. A
        // film stops with it.
        self.picture.set_paintable(gdk::Paintable::NONE);
        self.film.set_file(gio::File::NONE);
    }

    /// Hides all that is around the photo, or shows again what was hidden.
    fn show_photo_alone(&self, alone: bool) {
        let mut hidden = self.hidden_around.borrow_mut();
        if alone {
            self.viewer.add_css_class("alone");
            for widget in &self.around_photo {
                if widget.get_visible() {
                    widget.set_visible(false);
                    hidden.push(widget.clone());
                }
            }
        } else {
            self.viewer.remove_css_class("alone");
            self.viewer.remove_css_class("rated");
            for widget in hidden.drain(..) {
                widget.set_visible(true);
            }
            if self.from_comparison.replace(false) {
                self.photo_stack.set_visible_child_name("compare");
                self.empty_viewer();
                self.show_compared();
                self.compare.root.grab_focus();
            }
        }
        if self.viewer_shown() {
            self.viewer.grab_focus();
        }
    }

    /// The lenses of the photos of the drive, sorted: the anamorphic ones,
    /// each with its ratio, then the others.
    fn lenses(&self) -> (Vec<(String, f64)>, Vec<String>) {
        let Some(root) = self.library_root() else {
            return Default::default();
        };
        let ratios = self.checked(rangee_core::lens_ratio::read(&root));
        let mut names: Vec<String> = match &self.state.borrow().library {
            Some(library) => self.checked(library.lenses()),
            None => Vec::new(),
        }
        .into_iter()
        .filter_map(|(_, lens, _)| lens)
        .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        let (anamorphic, others): (Vec<_>, Vec<_>) = names
            .into_iter()
            .map(|name| {
                let ratio = ratios.ratio(&name);
                (name, ratio)
            })
            .partition(|(_, ratio)| *ratio > rangee_core::lens_ratio::SMALLEST);
        (
            anamorphic,
            others.into_iter().map(|(name, _)| name).collect(),
        )
    }

    /// Lists in the settings the anamorphic lenses of the drive, each with
    /// its ratio and a button that takes it out, then one that adds a lens.
    fn fill_lenses(&self) {
        clear(&self.lens_lines);
        let (anamorphic, others) = self.lenses();
        let card = gtk::ListBox::new();
        card.set_selection_mode(gtk::SelectionMode::None);
        card.add_css_class("boxed-list");
        for (name, ratio) in anamorphic {
            let line = adw::EntryRow::new();
            line.set_use_markup(false);
            line.set_title(&name);
            line.set_text(&ratio.to_string());
            line.set_show_apply_button(true);
            line.set_tooltip_text(Some(&tr(
                "By how much this lens squeezes the picture, such as 1.6. Press Enter to keep it",
            )));
            let (sender, lens) = (self.sender.clone(), name.clone());
            line.connect_apply(move |line| {
                post(
                    &sender,
                    Message::LensRatioTyped {
                        lens: lens.clone(),
                        ratio: line.text().to_string(),
                    },
                );
            });
            let remove = gtk::Button::from_icon_name("user-trash-symbolic");
            remove.add_css_class("flat");
            remove.set_valign(gtk::Align::Center);
            remove.set_tooltip_text(Some(&tr(
                "Take this lens out of the table: its photos are shown as the camera wrote them",
            )));
            let sender = self.sender.clone();
            remove.connect_clicked(move |_| {
                post(
                    &sender,
                    Message::LensRatioTyped {
                        lens: name.clone(),
                        ratio: String::new(),
                    },
                );
            });
            line.add_suffix(&remove);
            card.append(&line);
        }
        if card.first_child().is_some() {
            self.lens_lines.append(&card);
        }
        let add = text_button(&self.sender, tr("Add a lens…"), || Message::AddLens);
        add.set_halign(gtk::Align::Start);
        add.set_sensitive(!others.is_empty());
        add.set_tooltip_text(Some(&tr(
            "Choose an anamorphic lens among those of the photos of the active working drive",
        )));
        self.lens_lines.append(&add);
    }

    /// Asks which of the other lenses of the drive is anamorphic, and its
    /// ratio.
    fn ask_lens_to_add(&self) {
        let (_, others) = self.lenses();
        let dialog = adw::AlertDialog::new(
            Some(&tr("Add an anamorphic lens")),
            Some(&tr("These are the lenses of the photos you imported.")),
        );
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let names: Vec<&str> = others.iter().map(String::as_str).collect();
        let which = gtk::DropDown::from_strings(&names);
        which.set_enable_search(true);
        which.set_tooltip_text(Some(&tr("The lens that squeezes the picture")));
        let ratio = gtk::Entry::new();
        ratio.set_placeholder_text(Some(&tr("Ratio, such as 1.6")));
        ratio.set_tooltip_text(Some(&tr("The ratio of a lens is a number from 1 to 2.5")));
        ratio.set_activates_default(true);
        fields.append(&which);
        fields.append(&ratio);
        dialog.set_extra_child(Some(&fields));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("add", &tr("Add"));
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("add"));
        dialog.set_close_response("cancel");
        // Only a ratio that squeezes makes a lens anamorphic.
        dialog.set_response_enabled("add", false);
        let asking = dialog.downgrade();
        ratio.connect_changed(move |ratio| {
            if let Some(dialog) = asking.upgrade() {
                let squeezes = typed_ratio(&ratio.text())
                    .is_some_and(|ratio| ratio > rangee_core::lens_ratio::SMALLEST);
                dialog.set_response_enabled("add", squeezes);
            }
        });
        let sender = self.sender.clone();
        dialog.connect_response(Some("add"), move |_, _| {
            if let Some(lens) = others.get(which.selected() as usize) {
                post(
                    &sender,
                    Message::LensRatioTyped {
                        lens: lens.clone(),
                        ratio: ratio.text().to_string(),
                    },
                );
            }
        });
        dialog.present(Some(&self.window));
    }

    /// Tells in the settings what a copied image weighs, once some photos of
    /// the drive were copied to know it.
    fn weigh_copies(&self) {
        let round = self.weighing.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(root) = self.library_root() else {
            self.copy_weight.set_text("");
            return;
        };
        self.copy_weight
            .set_text(&tr("Working out what an image weighs…"));
        tasks::spawn_weigh_copies(
            self.sender.clone(),
            root,
            self.settings.copy_as(),
            round,
            self.weighing.clone(),
        );
    }

    /// Keeps the ratio typed for a lens, and has the small pictures of its
    /// photos made again.
    fn set_lens_ratio(&self, lens: &str, typed: &str) {
        let Some(root) = self.library_root() else {
            return;
        };
        match typed_ratio(typed) {
            Some(ratio) => match rangee_core::lens_ratio::give(&root, lens, ratio) {
                Ok(()) => {
                    // They were read with the ratio it had.
                    self.read_ahead.forget();
                    tasks::spawn_thumbnail_check(self.sender.clone(), root);
                }
                Err(error) => self.say(&error.to_string()),
            },
            None => self.say(&tr("The ratio of a lens is a number from 1 to 2.5")),
        }
        self.fill_lenses();
    }

    fn viewer_shown(&self) -> bool {
        self.photo_stack.visible_child_name().as_deref() == Some("viewer")
    }

    /// Does one of the actions on the selected photo.
    fn open_photo(&self, action: OpenWith) {
        if self.stack.visible_child_name().as_deref() != Some("photos") {
            return;
        }
        let Some(path) = self.selected_file(action) else {
            self.say(&tr("Select a photo first"));
            return;
        };
        if action == OpenWith::Here {
            self.state.borrow_mut().version = 0;
            self.view_version(path);
            return;
        }
        let Some(program) = chosen_program(&self.settings, action) else {
            self.say(&format!(
                "{}: {}",
                action_name(action),
                tr("no installed program reads such files")
            ));
            return;
        };
        match program.launch(&[gio::File::for_path(&path)], gio::AppLaunchContext::NONE) {
            Ok(()) => self.say(&format!(
                "{} {}: {}",
                tr("Opened in"),
                program.name(),
                path.display()
            )),
            Err(error) => self.say(&format!(
                "{} {}: {error}",
                tr("Could not start"),
                program.name()
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_goes_from_red_through_yellow_to_green() {
        assert_eq!(level_ink(0.0), WORST_INK);
        assert_eq!(level_ink(0.5), MIDDLE_INK);
        assert_eq!(level_ink(1.0), BEST_INK);
        // Orange between red and yellow, light green between yellow and green.
        let (orange, light) = (level_ink(0.25), level_ink(0.75));
        assert!(orange.1 > WORST_INK.1 && orange.1 < MIDDLE_INK.1);
        assert!(light.0 < MIDDLE_INK.0 && light.0 > BEST_INK.0);
    }

    #[test]
    fn the_other_lenses_are_neither_the_one_named_nor_the_one_proposed() {
        let known: Vec<KnownLens> = [("Sirui", 35.0), ("Nikon", 105.0), ("Samyang", 12.0)]
            .into_iter()
            .map(|(name, focal)| KnownLens {
                lens: SaidLens::new(name, Some(focal)),
                ratio: 1.0,
            })
            .collect();
        let names = |suggested| -> Vec<&str> {
            other_lenses(&known, "Samyang", suggested)
                .iter()
                .map(|lens| lens.name.as_str())
                .collect()
        };
        assert_eq!(names(Some(&known[1].lens)), ["Sirui"]);
        assert_eq!(names(None), ["Sirui", "Nikon"]);
    }

    #[test]
    fn a_lens_is_typed_with_or_without_its_focal_length() {
        let helios = |focal| Some(SaidLens::new("Helios 44-2", focal));
        assert_eq!(typed_lens(" Helios 44-2 ", ""), helios(None));
        assert_eq!(typed_lens("Helios 44-2", "58 mm"), helios(Some(58.0)));
        assert_eq!(typed_lens("Helios 44-2", "57,5"), helios(Some(57.5)));
        assert_eq!(typed_lens("Helios 44-2", "long"), None);
        assert_eq!(typed_lens("Helios 44-2", "0"), None);
        assert_eq!(typed_lens("  ", "58"), None);
    }

    #[test]
    fn a_card_says_what_is_to_bring_a_line_each() {
        assert_eq!(
            to_bring_lines(5, 1),
            ["5 photos to bring", "1 photo to complete"]
        );
        assert_eq!(to_bring_lines(0, 0), ["Nothing to bring"]);
    }

    fn file(name: &str) -> SourceFile {
        SourceFile {
            path: PathBuf::from(name),
            name: name.to_string(),
            size: 1,
            modified: std::time::SystemTime::UNIX_EPOCH,
            kind: Kind::of(name),
            taken_at: chrono::NaiveDateTime::default(),
            dated: true,
            position: None,
            position_borrowed: false,
            sha256: None,
        }
    }

    #[test]
    fn the_selection_is_counted_when_it_holds_several_photos() {
        assert_eq!(selected_text(0), None);
        assert_eq!(selected_text(1), None);
        assert_eq!(selected_text(12).as_deref(), Some("12 selected"));
    }

    #[test]
    fn a_phone_starts_with_its_camera_folder_ticked_and_a_camera_with_all_it_made() {
        let folders = |paths: &[&str]| -> Vec<PictureFolder> {
            paths
                .iter()
                .map(|path| PictureFolder {
                    path: path.to_string(),
                    files: Vec::new(),
                })
                .collect()
        };
        let ticked = |folders: &[PictureFolder]| -> Vec<String> {
            folders
                .iter()
                .filter(|folder| ticked_at_first(&folder.path, folders))
                .map(|folder| folder_in_storage(&folder.path).to_string())
                .collect()
        };
        let phone = folders(&[
            "/store/DCIM/Camera",
            "/store/DCIM/Screenshots",
            "/store/DCIM/Restored",
            "/store/Pictures/Signal",
        ]);
        assert_eq!(ticked(&phone), ["DCIM/Camera"]);
        let camera = folders(&[
            "/store/DCIM/100_FUJI",
            "/store/DCIM/101_FUJI",
            "/store/DCIM/Screenshots",
            "/store/Pictures/Other",
        ]);
        assert_eq!(ticked(&camera), ["DCIM/100_FUJI", "DCIM/101_FUJI"]);
        assert!(is_screenshots("/store/Pictures/screenshots"));
        assert!(!is_screenshots("/store/Pictures/Screenshots of mine"));
    }

    #[test]
    fn the_folders_of_a_device_are_laid_out_as_a_tree() {
        let tree = folder_tree(&[
            "Pictures/Signal",
            "DCIM/Fujifilm/Noel 2025",
            "DCIM/Fujifilm Old",
            "DCIM/Fujifilm",
            "DCIM/Camera",
        ]);
        let said: Vec<(&str, usize, Option<usize>)> = tree
            .iter()
            .map(|node| (node.path.as_str(), node.depth, node.folder))
            .collect();
        assert_eq!(
            said,
            [
                ("DCIM", 0, None),
                ("DCIM/Camera", 1, Some(4)),
                ("DCIM/Fujifilm", 1, Some(3)),
                ("DCIM/Fujifilm/Noel 2025", 2, Some(1)),
                ("DCIM/Fujifilm Old", 1, Some(2)),
                ("Pictures", 0, None),
                ("Pictures/Signal", 1, Some(0)),
            ]
        );
    }

    #[test]
    fn a_folder_of_a_device_says_what_is_left_to_take_and_what_was_taken() {
        assert_eq!(files_left(1, 0), "1 file to take");
        assert_eq!(files_left(5470, 0), "5470 files to take");
        assert_eq!(
            files_left(5, 5465),
            "5 files to take, 5465 already imported"
        );
    }

    #[test]
    fn cameras_are_listed_with_their_photos_then_what_says_no_camera() {
        let cameras = [
            ("FUJIFILM X-T3".to_string(), 120),
            ("samsung SM-S926U1".to_string(), 40),
        ];
        let lines: Vec<(String, Option<u64>, Option<Place>)> = camera_lines(&cameras, &[], 7)
            .into_iter()
            .map(|line| (line.label, line.photos, line.place))
            .collect();
        let line = |label: &str, photos: u64, search: &str| {
            (
                label.to_string(),
                Some(photos),
                Some(Place::Search(search.to_string())),
            )
        };
        assert_eq!(
            lines,
            [
                line("FUJIFILM X-T3", 120, "camera:=\"FUJIFILM X-T3\""),
                line("samsung SM-S926U1", 40, "camera:=\"samsung SM-S926U1\""),
                line("Unknown camera", 7, "camera:none"),
            ]
        );
        // Nothing to tell apart on a drive where no photo says what took it.
        assert!(camera_lines(&[], &[], 7).is_empty());
        assert_eq!(camera_lines(&cameras, &[], 0).len(), 2);
    }

    #[test]
    fn the_lenses_of_a_camera_come_under_it_then_its_photos_that_say_none() {
        let cameras = [
            ("FUJIFILM X-T3".to_string(), 120),
            ("samsung SM-S926U1".to_string(), 40),
        ];
        let lens = |camera: &str, lens: Option<&str>, photos: u64| {
            (camera.to_string(), lens.map(str::to_string), photos)
        };
        let lenses = [
            lens("FUJIFILM X-T3", Some("XF23mmF2 R WR"), 100),
            lens("FUJIFILM X-T3", None, 20),
            lens("samsung SM-S926U1", None, 40),
        ];
        let lines: Vec<(String, Option<u64>, Option<Place>, i32)> =
            camera_lines(&cameras, &lenses, 0)
                .into_iter()
                .map(|line| (line.label, line.photos, line.place, line.indent))
                .collect();
        let line = |label: &str, photos: u64, search: &str, indent: i32| {
            (
                label.to_string(),
                Some(photos),
                Some(Place::Search(search.to_string())),
                indent,
            )
        };
        let (fuji, samsung) = ("camera:=\"FUJIFILM X-T3\"", "camera:=\"samsung SM-S926U1\"");
        assert_eq!(
            lines,
            [
                line("FUJIFILM X-T3", 120, fuji, 0),
                line(
                    "XF23mmF2 R WR",
                    100,
                    &format!("{fuji} lens:=\"XF23mmF2 R WR\""),
                    1
                ),
                line("Unknown lens", 20, &format!("{fuji} lens:none"), 1),
                line("samsung SM-S926U1", 40, samsung, 0),
                line("Unknown lens", 40, &format!("{samsung} lens:none"), 1),
            ]
        );
    }

    #[test]
    fn the_faces_waiting_for_an_answer_are_told_from_the_name() {
        assert_eq!(waiting_faces("Sarah (+2 ?)"), Some(("Sarah", "2")));
        assert_eq!(waiting_faces("Sarah B. (+12 ?)"), Some(("Sarah B.", "12")));
        for plain in [
            "Sarah",
            "Not named 1",
            "Sarah (+ ?)",
            "Sarah (+2 ?) x",
            "2026 (+x ?)",
        ] {
            assert_eq!(waiting_faces(plain), None, "{plain}");
        }
    }

    #[test]
    fn people_are_listed_named_first_then_groups_then_the_rest() {
        let people = People {
            named: vec![
                rangee_core::library_db::NamedPerson {
                    name: "Lou".to_string(),
                    faces: 4,
                    maybe: 0,
                },
                rangee_core::library_db::NamedPerson {
                    name: "Sarah".to_string(),
                    faces: 9,
                    maybe: 2,
                },
            ],
            groups: vec![(0, 5), (1, 1), (2, 1)],
            set_aside: 3,
        };
        let lines: Vec<(String, Option<u64>, Option<Place>)> = people_lines(&people)
            .into_iter()
            .map(|line| (line.label, line.photos, line.place))
            .collect();
        let line = |label: &str, faces: u64, set: FaceSet| {
            (label.to_string(), Some(faces), Some(Place::Faces(set)))
        };
        assert_eq!(
            lines,
            [
                line("Lou", 4, FaceSet::Person("Lou".to_string())),
                line("Sarah (+2 ?)", 9, FaceSet::Person("Sarah".to_string())),
                line("Not named 1", 5, FaceSet::Group(0)),
                line("Like no other", 2, FaceSet::Alone),
                line("Set aside", 3, FaceSet::SetAside),
            ]
        );
        assert!(people_lines(&People::default()).is_empty());
    }

    #[test]
    fn a_running_task_tells_what_is_left_and_when_it_ends() {
        let at = |day, hour, minute| {
            chrono::NaiveDate::from_ymd_opt(2026, 12, day)
                .unwrap()
                .and_hms_opt(hour, minute, 0)
                .unwrap()
        };
        let minutes = |minutes: u64| Duration::from_secs(minutes * 60);
        // A quarter done in ten minutes: thirty more.
        assert_eq!(time_left(minutes(10), 0.25), Some(minutes(30)));
        assert_eq!(
            task_times(minutes(10), Some(0.25), at(17, 14, 0)),
            "Elapsed 0:10:00 — about 0:30:00 left, ends about 14:30"
        );
        // Past midnight, the day is told.
        assert_eq!(
            task_times(minutes(90), Some(0.25), at(17, 22, 0)),
            "Elapsed 1:30:00 — about 4:30:00 left, ends about 2026-12-18 02:30"
        );
    }

    #[test]
    fn a_task_that_cannot_be_estimated_only_tells_its_time() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 17)
            .unwrap()
            .and_hms_opt(14, 0, 0)
            .unwrap();
        let seconds = Duration::from_secs;
        assert_eq!(task_times(seconds(75), Some(0.0), now), "Elapsed 0:01:15");
        assert_eq!(task_times(seconds(1), Some(0.5), now), "Elapsed 0:00:01");
        assert_eq!(task_times(seconds(3725), None, now), "Took 1:02:05");
    }

    #[test]
    fn typing_an_album_name_offers_the_existing_ones_that_hold_it() {
        let names: Vec<String> = ["Concert Paris", "Salon", "Salon du livre"]
            .map(str::to_string)
            .into();
        assert_eq!(names_holding(&names, "sal"), ["Salon", "Salon du livre"]);
        assert_eq!(names_holding(&names, "paris"), ["Concert Paris"]);
        // A name typed in full is not offered again, only longer ones.
        assert_eq!(names_holding(&names, "salon"), ["Salon du livre"]);
        assert!(names_holding(&names, "").is_empty());
        assert!(names_holding(&names, "zoo").is_empty());
    }

    #[test]
    fn deleting_an_album_warns_about_the_photos_it_holds() {
        assert_eq!(
            deletion_warning(0),
            "The album is empty. Its folder is moved to the trash of the drive."
        );
        assert!(deletion_warning(1).starts_with("Warning: this album holds 1 photo. "));
        assert!(deletion_warning(36).starts_with("Warning: this album holds 36 photos. "));
    }

    #[test]
    fn moving_photos_says_how_many_and_which_stayed() {
        assert_eq!(moved_summary(1, &[], "Best"), "1 photo moved to Best");
        assert_eq!(
            moved_summary(2, &["DSCF0001".to_string()], "Best"),
            "2 photos moved to Best. Left where they were, a photo of that name being there already: DSCF0001"
        );
    }

    #[test]
    fn what_was_done_about_the_trash_is_said_in_one_line() {
        assert_eq!(
            trashed_summary(1, &[]),
            "1 photo moved to the trash of its album"
        );
        assert_eq!(
            trashed_summary(2, &["DSCF0001".to_string()]),
            "2 photos moved to the trash of their album. Left in the album, the trash holding a photo of that name already: DSCF0001"
        );
        assert_eq!(
            restored_summary(0, &["DSCF0001".to_string(), "DSCF0002".to_string()]),
            "0 photos put back from the trash. Left in the trash, the album holding a photo of that name again: DSCF0001, DSCF0002"
        );
        assert_eq!(
            emptied_summary(3, "80 MB"),
            "3 photos deleted from the trash (80 MB)"
        );
        assert_eq!(
            emptying_warning(1, "24 MB"),
            "1 photo will be deleted from the drive (24 MB). It cannot be taken back afterwards."
        );
        assert_eq!(
            emptying_warning(2, "48 MB"),
            "2 photos will be deleted from the drive (48 MB). They cannot be taken back afterwards."
        );
    }

    #[test]
    fn the_card_of_a_drive_tells_its_health_in_one_line() {
        let health = Health {
            failing: false,
            bad_sectors: 8,
            failing_attributes: 0,
            failed_in_the_past: 1,
            temperature: Some(36.4),
            powered_on_hours: 34,
            self_test: "success".to_string(),
        };
        assert_eq!(health_summary(&health, &[]), "Health: good — 36 °C");
        assert_eq!(
            health_details(&health, &[]),
            "Damaged areas: 8\n\
             Measures beyond their limit, now / in the past: 0 / 1\n\
             Last self-test: success\n\
             Powered on: 34 h"
        );
        let worries = [Worry::MoreBadSectors { before: 0, now: 8 }];
        let silent = Health {
            temperature: None,
            ..health.clone()
        };
        assert_eq!(
            health_summary(&silent, &worries),
            "Health: problem reported"
        );
        assert!(
            health_details(&health, &worries)
                .starts_with("more damaged areas than at the last check (0 → 8)\n")
        );
    }

    #[test]
    fn an_estimate_is_told_in_rounded_words() {
        assert_eq!(how_long(0), "less than a minute");
        assert_eq!(how_long(59), "less than a minute");
        assert_eq!(how_long(60), "about 1 min");
        assert_eq!(how_long(149), "about 2 min");
        assert_eq!(how_long(150), "about 3 min");
        assert_eq!(how_long(3599), "about 1 h 00 min");
        assert_eq!(how_long(2 * 3600 + 5 * 60), "about 2 h 05 min");
    }

    #[test]
    fn the_address_of_a_network_folder_is_read_from_its_path() {
        assert_eq!(
            network_address(Path::new(
                "/run/user/1000/gvfs/smb-share:server=nas.local,share=public/Shared Pictures"
            )),
            Some("smb://nas.local/public".to_string())
        );
        // Other things the system writes there do not get in the way.
        assert_eq!(
            network_address(Path::new(
                "/run/user/1000/gvfs/smb-share:domain=home,server=nas,share=photos,user=me"
            )),
            Some("smb://nas/photos".to_string())
        );
        assert_eq!(network_address(Path::new("/run/media/me/Photos2026")), None);
        assert_eq!(
            network_address(Path::new("/run/user/1000/gvfs/smb-share:server=nas")),
            None
        );
    }

    #[test]
    fn a_plugged_drive_that_was_never_used_is_not_shown() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        // "/hd" was used before and emptied since; "/usb" is any other disk.
        assert_eq!(
            known_drives(paths(&["/hd", "/usb"]), &paths(&["/nas", "/hd"])),
            paths(&["/hd"])
        );
    }

    #[test]
    fn an_emptied_drive_is_not_also_listed_as_a_working_drive() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let recents = paths(&["/nas", "/hd", "/unplugged"]);
        let libraries = paths(&["/nas", "/local"]);
        // "/hd" is plugged in, and its library was deleted.
        let shown = working_drives(&recents, &libraries, &paths(&["/hd", "/usb"]));
        assert_eq!(
            shown,
            [
                &PathBuf::from("/nas"),
                &PathBuf::from("/unplugged"),
                &PathBuf::from("/local")
            ]
        );
    }

    #[test]
    fn the_pie_shows_the_used_share_of_a_drive() {
        assert_eq!(used_share(400, 100), 0.75);
        assert_eq!(used_share(400, 400), 0.0);
        assert_eq!(used_share(0, 0), 0.0);
        // A file system can report more free than its size; nothing is used.
        assert_eq!(used_share(100, 150), 0.0);
    }

    #[test]
    fn the_label_of_a_photo_tells_it_has_an_xmp_file_and_an_exported_copy() {
        assert_eq!(formats_label("jpg+raw", true, false, false), "jpg+raw+xmp");
        assert_eq!(formats_label("jpg+raw", false, false, false), "jpg+raw");
        assert_eq!(
            formats_label("jpg+raw", true, true, false),
            "jpg+raw+xmp+edit"
        );
        assert_eq!(formats_label("jpg", false, true, false), "jpg+edit");
        assert_eq!(formats_label("jpg", true, false, true), "jpg+xmp ↑");
    }

    #[test]
    fn publishing_proposes_the_album_the_photos_are_all_of() {
        let photo = |folder: &str| (folder.to_string(), "DSCF0001".to_string());
        let lunch = photo("2026/2026-08 Lunch");
        assert_eq!(proposed_album(&[lunch.clone(), lunch.clone()]), "Lunch");
        // Of two albums, or of a day without an album: none is proposed.
        assert_eq!(
            proposed_album(&[lunch.clone(), photo("2026/2026-09 Tour")]),
            ""
        );
        assert_eq!(
            proposed_album(&[lunch.clone(), photo("2026/2026-08/2026-08-12")]),
            ""
        );
        assert_eq!(proposed_album(&[]), "");
        assert_eq!(
            by_folder(vec![lunch.clone(), photo("2026/2026-09 Tour"), lunch]),
            [
                (
                    "2026/2026-08 Lunch".to_string(),
                    vec!["DSCF0001".to_string(); 2]
                ),
                (
                    "2026/2026-09 Tour".to_string(),
                    vec!["DSCF0001".to_string()]
                ),
            ]
        );
        assert_eq!(
            published_text(&Published {
                service: "immich".to_string(),
                at: "2026-12-21T00:10:00Z".to_string(),
                link: String::new(),
            }),
            "Immich — 2026-12-21"
        );
    }

    #[test]
    fn the_viewer_tells_which_version_it_shows_when_there_are_several() {
        let exports = ["darktable_exported/DSCF0001.jpg".to_string()];
        assert_eq!(version_text(0, &[]), None);
        assert_eq!(
            version_text(0, &exports).unwrap(),
            "Exported copy: darktable_exported/DSCF0001.jpg — 1 of 2 — E for the next version"
        );
        assert_eq!(
            version_text(1, &exports).unwrap(),
            "The camera's photo — 2 of 2 — E for the next version"
        );
    }

    #[test]
    fn the_panel_shows_only_what_the_file_of_other_software_tells() {
        let found = rangee_core::xmp::OtherSidecar {
            software: "darktable".to_string(),
            annotations: Annotations {
                stars: 3,
                keywords: vec!["places|Paris".to_string(), "Portrait".to_string()],
                ..Annotations::default()
            },
            edit_steps: vec!["exposure".to_string(), "filmicrgb".to_string()],
            ..rangee_core::xmp::OtherSidecar::default()
        };
        assert_eq!(
            other_sidecar_lines(&found),
            [
                ("Written by".to_string(), "darktable".to_string()),
                ("Stars".to_string(), "★★★".to_string()),
                ("Keywords".to_string(), "places|Paris, Portrait".to_string()),
                ("Edit steps".to_string(), "exposure, filmicrgb".to_string()),
            ]
        );
    }

    #[test]
    fn the_author_and_the_rights_are_taken_out_of_the_exif_fields() {
        let fields = [
            ("Make".to_string(), "\"FUJIFILM\"".to_string()),
            ("Artist".to_string(), "\"Someone\"".to_string()),
            ("Copyright".to_string(), "\"\"".to_string()),
        ];
        assert_eq!(
            credit_lines(&fields),
            [("Author".to_string(), "Someone".to_string())]
        );
    }

    #[test]
    fn the_size_of_a_photo_in_several_files_tells_each_of_them() {
        let one = [("jpg".to_string(), 2_000_000)];
        assert_eq!(size_text(&one), glib::format_size(2_000_000));
        let two = [
            ("jpg".to_string(), 2_000_000),
            ("raw".to_string(), 5_000_000),
        ];
        assert_eq!(
            size_text(&two),
            format!(
                "{} (jpg: {} + raw: {})",
                glib::format_size(7_000_000),
                glib::format_size(2_000_000),
                glib::format_size(5_000_000)
            )
        );
        // Several files of a format name it once.
        let three = [
            ("jpg".to_string(), 2_000_000),
            ("jpg".to_string(), 3_000_000),
            ("raw".to_string(), 5_000_000),
        ];
        assert_eq!(
            size_text(&three),
            format!(
                "{} (jpg: {} + {} + raw: {})",
                glib::format_size(10_000_000),
                glib::format_size(2_000_000),
                glib::format_size(3_000_000),
                glib::format_size(5_000_000)
            )
        );
    }

    #[test]
    fn the_other_exif_fields_leave_out_what_the_panel_tells_already() {
        let field = |name: &str| (name.to_string(), "value".to_string());
        let fields = vec![
            field("Make"),
            field("Software"),
            field("GPSLatitude"),
            field("Artist"),
            field("WhiteBalance"),
        ];
        assert_eq!(
            other_fields(fields),
            [field("Software"), field("WhiteBalance")]
        );
    }

    #[test]
    fn dates_are_a_tree_of_years_months_and_days() {
        let day = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let lines = date_lines(
            &[(2026, 5), (2027, 1)],
            &[(2026, 8, 3), (2026, 9, 2), (2027, 1, 1)],
            &[
                (day(2026, 8, 12), 1),
                (day(2026, 8, 13), 2),
                (day(2026, 9, 1), 2),
                (day(2027, 1, 2), 1),
            ],
        );
        let shown: Vec<(i32, Option<Place>)> = lines
            .into_iter()
            .map(|line| (line.indent, line.place))
            .collect();
        assert_eq!(
            shown,
            [
                (0, Some(Place::TakenInYear(2026))),
                (1, Some(Place::TakenIn(2026, 8))),
                (2, Some(Place::TakenOn(day(2026, 8, 12)))),
                (2, Some(Place::TakenOn(day(2026, 8, 13)))),
                (1, Some(Place::TakenIn(2026, 9))),
                (2, Some(Place::TakenOn(day(2026, 9, 1)))),
                (0, Some(Place::TakenInYear(2027))),
                (1, Some(Place::TakenIn(2027, 1))),
                (2, Some(Place::TakenOn(day(2027, 1, 2)))),
            ]
        );
    }

    #[test]
    fn a_folded_category_keeps_its_heading_and_hides_its_lines() {
        let categories = || {
            vec![
                (
                    Section::Albums,
                    "Albums".to_string(),
                    vec![Line::to("Concert (3)".to_string(), Place::Home, 0)],
                ),
                (
                    Section::Dates,
                    "Dates".to_string(),
                    vec![Line::to(
                        "2026-08 (3)".to_string(),
                        Place::TakenIn(2026, 8),
                        0,
                    )],
                ),
            ]
        };
        let labels = |folded: &[Fold]| -> Vec<String> {
            panel_lines(categories(), folded)
                .into_iter()
                .map(|line| line.label)
                .collect()
        };
        assert_eq!(
            labels(&[]),
            ["Albums", "Concert (3)", "Dates", "2026-08 (3)"]
        );
        assert_eq!(
            labels(&[Fold::Category(Section::Albums)]),
            ["Albums", "Dates", "2026-08 (3)"]
        );
        assert_eq!(
            panel_lines(categories(), &[Fold::Category(Section::Dates)])[2],
            Line::heading("Dates".to_string(), Section::Dates, true)
        );
    }

    #[test]
    fn a_line_with_lines_under_it_folds_them_away() {
        let country = |name: &str| Place::TakenAt {
            country: name.to_string(),
            city: None,
            district: None,
        };
        let city = |name: &str| Place::TakenAt {
            country: "France".to_string(),
            city: Some(name.to_string()),
            district: None,
        };
        let places = || {
            vec![(
                Section::Places,
                "Places".to_string(),
                vec![
                    Line::to("France".to_string(), country("France"), 0),
                    Line::to("Paris".to_string(), city("Paris"), 1),
                    Line::to("Pigalle".to_string(), Place::Home, 2),
                    Line::to("Reims".to_string(), city("Reims"), 1),
                    Line::to("Italy".to_string(), country("Italy"), 0),
                    Line::to("No position".to_string(), Place::NoPosition, 0),
                ],
            )]
        };
        let shown = |folded: &[Fold]| -> Vec<(String, Option<bool>)> {
            panel_lines(places(), folded)
                .into_iter()
                .skip(1)
                .map(|line| (line.label, line.fold.map(|(_, folded)| folded)))
                .collect()
        };
        let line = |label: &str, folded: Option<bool>| (label.to_string(), folded);
        // Only the lines with lines under them can be folded.
        assert_eq!(
            shown(&[]),
            [
                line("France", Some(false)),
                line("Paris", Some(false)),
                line("Pigalle", None),
                line("Reims", None),
                line("Italy", None),
                line("No position", None),
            ]
        );
        assert_eq!(
            shown(&[Fold::Under(city("Paris"))]),
            [
                line("France", Some(false)),
                line("Paris", Some(true)),
                line("Reims", None),
                line("Italy", None),
                line("No position", None),
            ]
        );
        // A folded city inside a folded country hides nothing more.
        assert_eq!(
            shown(&[Fold::Under(country("France")), Fold::Under(city("Paris"))]),
            [
                line("France", Some(true)),
                line("Italy", None),
                line("No position", None),
            ]
        );
    }

    #[test]
    fn albums_given_to_lines_that_are_not_selected_are_noticed() {
        let line = |selected: bool, album: &str| (selected, album.to_string(), false);
        // A line already imported is not ticked, and that is as it should.
        assert!(albums_left_out(&[(false, "Salon".to_string(), true)]).is_empty());
        assert_eq!(
            albums_left_out(&[
                line(true, "Concert"),
                line(false, "Salon"),
                line(false, ""),
                line(false, "Salon"),
                line(false, "Concert"),
            ]),
            ["Salon", "Concert"]
        );
        assert!(albums_left_out(&[line(true, "Concert"), line(false, " ")]).is_empty());
    }

    #[test]
    fn an_album_name_typed_but_given_to_no_line_is_noticed() {
        assert_eq!(forgotten_album(" Salon ", &[]).as_deref(), Some("Salon"));
        assert_eq!(
            forgotten_album("Salon", &["Concert"]).as_deref(),
            Some("Salon")
        );
        // Given to a line, whatever the case; or nothing typed.
        assert_eq!(forgotten_album("Salon", &["Concert", "salon"]), None);
        assert_eq!(forgotten_album("  ", &[]), None);
    }

    #[test]
    fn places_are_listed_by_country_city_and_district_with_their_counts() {
        let named = |country: &str, city: &str, district: &str| {
            Whereabouts::Named(rangee_core::places::PlaceName {
                country: country.to_string(),
                city: city.to_string(),
                district: district.to_string(),
            })
        };
        let counts = [
            (Whereabouts::Unnamed, 3),
            (named("France", "Paris", "Sentier"), 294),
            (named("France", "Paris", "Pigalle"), 916),
            (named("France", "Paris", ""), 10),
            (named("France", "Lyon", "Bellecombe"), 60),
            (named("France", "", ""), 5),
            (named("Belgique", "Bruxelles", ""), 7),
            (Whereabouts::NoPosition, 2),
        ];
        let shown: Vec<(String, i32)> = place_lines(&counts, 0, 0)
            .into_iter()
            .map(|(name, photos, _, indent)| (format!("{name} ({photos})"), indent))
            .collect();
        let expected = [
            ("Belgique (7)", 0),
            ("Bruxelles (7)", 1),
            ("France (1285)", 0),
            ("Lyon (60)", 1),
            ("Bellecombe (60)", 2),
            ("Paris (1220)", 1),
            ("Pigalle (916)", 2),
            ("Sentier (294)", 2),
            ("Not named yet (3)", 0),
            ("No position (2)", 0),
        ];
        assert_eq!(
            shown,
            expected.map(|(label, indent)| (label.to_string(), indent))
        );
        // Each line leads to its own level.
        let lines = place_lines(&counts, 0, 0);
        assert_eq!(lines.len(), 10);
        assert_eq!(
            lines[6].2,
            Place::TakenAt {
                country: "France".to_string(),
                city: Some("Paris".to_string()),
                district: Some("Pigalle".to_string()),
            }
        );
        assert_eq!(lines[9].2, Place::NoPosition);
    }

    #[test]
    fn only_the_drive_that_was_active_last_is_made_active_again() {
        let (named, last) = (PathBuf::from("/named"), PathBuf::from("/last"));
        let there = |_: &Path| true;
        let gone = |_: &Path| false;
        assert_eq!(
            drive_to_open(None, Some(last.clone()), there),
            Some(last.clone())
        );
        // Unplugged: no drive is active, whatever else is plugged in.
        assert_eq!(drive_to_open(None, Some(last.clone()), gone), None);
        assert_eq!(drive_to_open(None, None, there), None);
        assert_eq!(drive_to_open(Some(&named), Some(last), there), Some(named));
    }

    #[test]
    fn a_block_of_the_spinner_shrinks_grows_back_then_rests() {
        let close = |left: f64, right: f64| (left - right).abs() < 1e-9;
        assert!(close(block_scale(0.0, 0.0), 1.0));
        assert!(close(block_scale(0.25, 0.0), 0.3));
        assert!(close(block_scale(0.5, 0.0), 1.0));
        assert!(close(block_scale(0.8, 0.0), 1.0));
        // A late block is where the first one was that much earlier, even
        // across the start of a round.
        assert!(close(block_scale(0.35, 0.1), 0.3));
        assert!(close(block_scale(0.05, 0.3), 1.0));
    }

    #[test]
    fn several_photos_show_what_they_share_and_tell_what_differs() {
        let line = |name: &str, value: &str| (name.to_string(), value.to_string());
        let photos = [
            vec![
                line("Camera", "X-T4"),
                line("ISO", "400"),
                line("Lens", "23 mm"),
            ],
            vec![line("Camera", "X-T4"), line("ISO", "800")],
        ];
        assert_eq!(
            shared_lines(&photos),
            vec![
                ("Camera".to_string(), Shared::Same("X-T4".to_string())),
                // Numbers that differ: from the least to the most.
                ("ISO".to_string(), Shared::Between("400 – 800".to_string())),
                // One photo does not say: they do not agree.
                ("Lens".to_string(), Shared::Differ),
            ]
        );
        // Names that differ are not put in order.
        let cameras = [vec![line("Camera", "X-T4")], vec![line("Camera", "X100F")]];
        assert_eq!(
            shared_lines(&cameras),
            vec![("Camera".to_string(), Shared::Differ)]
        );
        // The least and the most, whatever the order of the photos.
        let times = [
            vec![line("Exposure time", "1/60 s")],
            vec![line("Exposure time", "2 s")],
            vec![line("Exposure time", "1/4000 s")],
        ];
        assert_eq!(
            shared_lines(&times),
            vec![(
                "Exposure time".to_string(),
                Shared::Between("1/4000 s – 2 s".to_string())
            )]
        );
        // One photo alone shares everything with itself.
        assert_eq!(
            shared_lines(&photos[..1]),
            vec![
                ("Camera".to_string(), Shared::Same("X-T4".to_string())),
                ("ISO".to_string(), Shared::Same("400".to_string())),
                ("Lens".to_string(), Shared::Same("23 mm".to_string())),
            ]
        );
    }

    /// Folders of photos, one of each shape, with one photo each.
    fn folders_of_every_shape() -> Vec<AlbumInfo> {
        let day = |month, day| chrono::NaiveDate::from_ymd_opt(2026, month, day).unwrap();
        let name = |name: &str| name.to_string();
        [
            AlbumTarget::Day(day(6, 22)),
            AlbumTarget::Album {
                year: 2026,
                month: 6,
                name: name("Party"),
            },
            AlbumTarget::AlbumDay {
                year: 2026,
                month: 6,
                name: name("Concert"),
                day: day(6, 1),
            },
            AlbumTarget::AlbumDay {
                year: 2026,
                month: 6,
                name: name("Concert"),
                day: day(6, 2),
            },
            AlbumTarget::AlbumMonthDay {
                name: name("Tour"),
                day: day(8, 12),
            },
            AlbumTarget::AlbumMonthDay {
                name: name("Tour"),
                day: day(9, 1),
            },
            AlbumTarget::AlbumYearDay {
                name: name("Family"),
                day: chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap(),
            },
        ]
        .into_iter()
        .map(|target| AlbumInfo { target, photos: 1 })
        .collect()
    }

    /// The lines of a tree as text: indent, label and photos.
    fn drawn(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                let photos = line.photos.map_or(String::new(), |n| format!(" ({n})"));
                format!(
                    "{}{}{photos}",
                    "  ".repeat(line.indent as usize),
                    line.label
                )
            })
            .collect()
    }

    #[test]
    fn an_album_is_a_tree_of_its_years_months_and_days() {
        let lines = tree_lines(&folders_of_every_shape(), album_branch);
        assert_eq!(
            drawn(&lines),
            [
                "2026-06-22 (1)",
                "Concert (2)",
                "  2026-06-01 (1)",
                "  2026-06-02 (1)",
                "Family (1)",
                "  2027 (1)",
                "    2027-01 (1)",
                "      2027-01-05 (1)",
                "Party (1)",
                "Tour (2)",
                "  2026-08 (1)",
                "    2026-08-12 (1)",
                "  2026-09 (1)",
                "    2026-09-01 (1)",
            ]
        );
        // The album and its months show all the photos under them.
        let place = |label: &str| {
            lines
                .iter()
                .find(|line| line.label == label)
                .and_then(|line| line.place.clone())
        };
        assert_eq!(
            place("Tour"),
            Some(Place::AlbumFolder("2026/Tour".to_string()))
        );
        assert_eq!(
            place("2026-09"),
            Some(Place::AlbumFolder("2026/Tour/2026-09".to_string()))
        );
        assert_eq!(
            place("2027"),
            Some(Place::AlbumFolder("Family/2027".to_string()))
        );
        assert_eq!(
            place("Concert"),
            Some(Place::AlbumFolder("2026/2026-06 Concert".to_string()))
        );
        // An album in one folder opens that folder.
        assert!(matches!(place("Party"), Some(Place::Album(_))));
        // What is dropped on a line of an album goes to the album.
        assert!(
            lines
                .iter()
                .filter(|line| line.label != "2026-06-22")
                .all(|line| line.album.as_ref().is_some_and(|a| a.name().is_some()))
        );
    }

    #[test]
    fn the_folders_are_a_tree_of_what_is_where_on_the_drive() {
        let lines = tree_lines(&folders_of_every_shape(), folder_branch);
        assert_eq!(
            drawn(&lines),
            [
                "2026 (6)",
                "  2026-06 (4)",
                "    2026-06-22 (1)",
                "    Concert (2)",
                "      2026-06-01 (1)",
                "      2026-06-02 (1)",
                "    Party (1)",
                "  Tour (2)",
                "    2026-08 (1)",
                "      2026-08-12 (1)",
                "    2026-09 (1)",
                "      2026-09-01 (1)",
                "Family (1)",
                "  2027 (1)",
                "    2027-01 (1)",
                "      2027-01-05 (1)",
            ]
        );
        // The page of a year or of a month shows the photos of every
        // folder under it.
        let inside = |place: Place| -> Vec<String> {
            folders_in(&folders_of_every_shape(), &place)
                .iter()
                .map(AlbumTarget::relative_path)
                .collect()
        };
        assert_eq!(inside(Place::Year(2026)).len(), 6);
        assert_eq!(inside(Place::Month(2026, 6)).len(), 4);
        assert!(
            inside(Place::Month(2026, 6))
                .iter()
                .all(|path| path.starts_with("2026/2026-06"))
        );
        assert!(inside(Place::Year(1999)).is_empty());
        // The trash of an album, or of one of its months, is that of the
        // folders under it, and of no folder whose name only starts alike.
        let under = |folder: &str| {
            folders_under(&folders_of_every_shape(), folder)
                .iter()
                .map(AlbumTarget::relative_path)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            under("2026/Tour"),
            [
                "2026/Tour/2026-08/2026-08-12",
                "2026/Tour/2026-09/2026-09-01"
            ]
        );
        assert_eq!(under("2026/Tour/2026-09"), ["2026/Tour/2026-09/2026-09-01"]);
        assert!(under("2026/Tou").is_empty());
    }

    #[test]
    fn what_is_typed_is_offered_as_a_search_of_the_photos() {
        assert_eq!(search_line(""), None);
        // Stars or a label: a search and nothing else, offered first.
        let (line, first) = search_line("stars:4+ Paris").unwrap();
        assert!(first);
        assert_eq!(
            line.place,
            Some(Place::Search("stars:4+ Paris".to_string()))
        );
        // Plain words may name an album or a place: those come first.
        let (line, first) = search_line("Paris").unwrap();
        assert!(!first);
        assert_eq!(line.place, Some(Place::Search("Paris".to_string())));
        // What cannot be searched says why and leads nowhere.
        let (line, first) = search_line("stars:9").unwrap();
        assert!(first);
        assert_eq!(line.place, None);
        assert!(
            line.label.contains("stars go from 0 to 5"),
            "{}",
            line.label
        );
    }

    #[test]
    fn only_named_albums_take_dropped_files() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap();
        assert_eq!(named_album(&AlbumTarget::Day(day)), None);
        let album = AlbumTarget::Album {
            year: 2026,
            month: 6,
            name: "Concert".to_string(),
        };
        assert_eq!(named_album(&album), Some("Concert"));
        // A day of an album stands for the album: files go to their own day
        // inside it.
        let one_day = AlbumTarget::AlbumDay {
            year: 2026,
            month: 6,
            name: "Concert".to_string(),
            day,
        };
        assert_eq!(named_album(&one_day), Some("Concert"));
    }

    #[test]
    fn a_tree_line_goes_on_below_a_line_only_towards_a_later_sibling() {
        // Heading, year, month, day, day, month, heading, line.
        let guides = tree_guides(&[0, 1, 2, 3, 3, 2, 0, 1]);
        assert_eq!(
            guides,
            vec![
                vec![],
                // The only year: nothing more hangs from the heading.
                vec![false],
                // A second month follows, after the days of this one.
                vec![false, true],
                vec![false, true, true],
                vec![false, true, false],
                vec![false, false],
                vec![],
                vec![false],
            ]
        );
    }

    #[test]
    fn the_panel_about_a_photo_leaves_out_what_the_camera_did_not_write() {
        let details = Details {
            camera: Some("FUJIFILM X-T4".to_string()),
            aperture: Some("f/2.8".to_string()),
            flash_fired: Some(false),
            size: Some((6240, 4160)),
            position: Some((48.864_799_7, 2.346_228_6)),
            ..Details::default()
        };
        assert_eq!(
            detail_lines(&details),
            vec![
                ("Camera".to_string(), "FUJIFILM X-T4".to_string()),
                ("Aperture".to_string(), "f/2.8".to_string()),
                ("Flash".to_string(), "Not fired".to_string()),
                ("Picture size".to_string(), "6240 × 4160".to_string()),
                (
                    "Position in the file".to_string(),
                    "48.86480, 2.34623".to_string()
                ),
            ]
        );
        assert!(detail_lines(&Details::default()).is_empty());
    }

    #[test]
    fn the_timeline_tells_the_day_on_the_first_photo_of_each_day() {
        let photo = |stem: &str, taken_at: &str| PhotoRow {
            album: "2026/2026-06/2026-06-22".to_string(),
            stem: stem.to_string(),
            taken_at: taken_at.to_string(),
            dated: true,
            formats: "jpg".to_string(),
            size: 1,
            preferred_file: format!("{stem}.JPG"),
            viewable_file: format!("{stem}.JPG"),
            verified_at: None,
            position_origin: PositionOrigin::Photo,
            imported_at: "2026-06-23T08:00:00Z".to_string(),
            position: None,
            marked: false,
        };
        let listed = with_days(vec![
            photo("C", "2026-06-23T09:00:00"),
            photo("B", "2026-06-22T21:04:05"),
            photo("A", "2026-06-22T08:00:00"),
        ]);
        let days: Vec<Option<&str>> = listed.iter().map(|photo| photo.day.as_deref()).collect();
        assert_eq!(days, [Some("2026-06-23"), Some("2026-06-22"), None]);
    }

    #[test]
    fn what_is_typed_for_an_album_at_import_is_said_of_its_photos() {
        let typed = [
            " On tour ".to_string(),
            String::new(),
            "tour, band ,, ".to_string(),
        ];
        assert_eq!(
            said_at_import(&typed),
            rangee_core::albums::Change {
                title: Some("On tour".to_string()),
                add_keywords: vec!["tour".to_string(), "band".to_string()],
                ..Default::default()
            }
        );
        assert_eq!(said_at_import(&Default::default()), Default::default());
    }

    #[test]
    fn the_computer_that_marked_a_drive_is_told_with_what_its_mark_says() {
        let mark = |name: &str, since: &str| rangee_core::in_use::InUse {
            computer: "abc".to_string(),
            name: name.to_string(),
            since: since.to_string(),
        };
        let told = in_use_by(&mark("desktop", "2026-12-21T12:00:00Z"));
        assert!(told.starts_with("desktop, since 2026-12-2"), "{told}");
        assert_eq!(in_use_by(&mark("desktop", "")), "desktop");
        assert_eq!(
            in_use_by(&mark("", "")),
            "A computer that does not say its name"
        );
    }

    #[test]
    fn a_post_is_proposed_with_what_is_said_of_its_photos_and_never_with_names() {
        let said = |title: &str, caption: &str, keywords: &[&str]| Annotations {
            title: title.to_string(),
            caption: caption.to_string(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
            people: vec!["Ada B.".to_string()],
            ..Annotations::default()
        };
        let one = said("Lunch", "Two plates", &["black and white", "ada b."]);
        assert_eq!(
            proposed_text(std::slice::from_ref(&one)),
            "Lunch\n\nTwo plates"
        );
        let two = [one, said("Lunch", "A cup", &["2026", "black and white"])];
        assert_eq!(proposed_text(&two), "Lunch\n\nTwo plates\n\nA cup");
        assert_eq!(proposed_hashtags(&two, "en"), ["#BlackAndWhite"]);
        let belt = [said("", "", &["belt", "Ada B."])];
        assert_eq!(proposed_hashtags(&belt, "fr"), ["#ceinture"]);
    }

    #[test]
    fn the_online_backup_says_what_is_left_to_send() {
        assert_eq!(
            backup_state(false, Standing::Nothing, false, Some(3)),
            "Not set up yet"
        );
        assert_eq!(
            backup_state(true, Standing::Ongoing, false, Some(3)),
            "Being sent…"
        );
        assert_eq!(
            backup_state(true, Standing::Pending, false, None),
            "Nothing sent yet"
        );
        assert_eq!(
            backup_state(true, Standing::Pending, false, Some(0)),
            "Holds all your photos"
        );
        assert_eq!(
            backup_state(true, Standing::Pending, true, Some(0)),
            "Holds all the albums you chose"
        );
        assert_eq!(
            backup_state(true, Standing::Pending, false, Some(1)),
            "1 photo to send"
        );
        assert_eq!(
            backup_state(true, Standing::Pending, false, Some(3)),
            "3 photos to send"
        );
    }

    #[test]
    fn a_publishing_place_says_how_much_it_holds_and_what_the_drive_sent() {
        assert_eq!(holds_summary(1), "1 photo or film there");
        assert_eq!(holds_summary(1234), "1234 photos and films there");
        assert_eq!(sent_summary(0), "0 sent from the active drive");
        assert_eq!(sent_summary(2), "2 sent from the active drive");
    }

    #[test]
    fn the_state_of_a_drive_is_told_by_what_it_is() {
        let status =
            |active, connected, synced| drive_status(DiskKind::External, active, connected, synced);
        assert_eq!(status(true, true, false), "Active");
        assert_eq!(status(false, true, true), "Synced copy");
        assert_eq!(status(false, true, false), "Working drive");
        assert_eq!(status(false, false, false), "Not plugged in");
        let nas = drive_status(DiskKind::Network, false, false, false);
        assert_eq!(nas, "Not connected");
    }

    #[test]
    fn a_drive_that_is_away_still_tells_what_it_is() {
        let kind = |path: &str| drive_kind(Path::new(path));
        let share = "/run/user/1/gvfs/smb-share:server=nas.invalid,share=public/Photos";
        assert_eq!(kind(share), DiskKind::Network);
        assert_eq!(kind("/run/media/nobody/Away"), DiskKind::External);
        assert_eq!(kind("/nowhere/Pictures"), DiskKind::Internal);
    }

    #[test]
    fn the_videos_of_a_day_to_import_are_counted_apart_when_it_has_some() {
        assert_eq!(day_contents(12, 0, 0), "12 photos, 0 other files");
        assert_eq!(day_contents(12, 1, 0), "12 photos, 1 video, 0 other files");
        assert_eq!(day_contents(0, 2, 1), "0 photos, 2 videos, 1 other file");
    }

    #[test]
    fn number_keys_give_stars_and_function_keys_colour_labels() {
        assert!(matches!(
            annotation_key(gdk::Key::_0),
            Some(Message::SetStars(0))
        ));
        assert!(matches!(
            annotation_key(gdk::Key::KP_5),
            Some(Message::SetStars(5))
        ));
        assert!(matches!(
            annotation_key(gdk::Key::F3),
            Some(Message::ToggleLabel(Label::Green))
        ));
        // The same keys on a French keyboard, without Shift.
        assert!(matches!(
            annotation_key(gdk::Key::apostrophe),
            Some(Message::SetStars(4))
        ));
        assert!(matches!(
            annotation_key(gdk::Key::agrave),
            Some(Message::SetStars(0))
        ));
        assert!(annotation_key(gdk::Key::_6).is_none());
        assert!(annotation_key(gdk::Key::F6).is_none());
    }

    #[test]
    fn a_label_key_takes_the_label_away_only_when_every_photo_has_it() {
        let with = |label| Annotations {
            label,
            ..Annotations::default()
        };
        let red = Some(Label::Red);
        assert_eq!(
            label_after_toggle(&[with(red), with(None)], Label::Red),
            red
        );
        assert_eq!(
            label_after_toggle(&[with(red), with(red)], Label::Red),
            None
        );
        assert_eq!(
            label_after_toggle(&[with(red)], Label::Blue),
            Some(Label::Blue)
        );
    }

    #[test]
    fn the_panel_shows_what_the_selected_photos_share() {
        let with = |title: &str, keywords: &[&str]| Annotations {
            title: title.to_string(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
            ..Annotations::default()
        };
        let said = [
            with("Stage", &["concert", "Paris", "night"]),
            with("Stage", &["paris", "concert"]),
        ];
        assert_eq!(
            shared_text(said.iter().map(|said| said.title.clone())),
            Some("Stage".to_string())
        );
        assert_eq!(shared_keywords(&said), ["concert", "Paris"]);
        let differ = [with("Stage", &[]), with("Crowd", &["x"])];
        assert_eq!(
            shared_text(differ.iter().map(|said| said.title.clone())),
            None
        );
        assert!(shared_keywords(&differ).is_empty());
        assert!(shared_keywords(&[]).is_empty());
    }

    /// A photo of the album "A" for the tests of groups.
    fn listed_for_alike(stem: &str, day: Option<&str>) -> ListedPhoto {
        ListedPhoto {
            photo: PhotoRow {
                album: "A".to_string(),
                stem: stem.to_string(),
                taken_at: "2026-06-22T10:00:00".to_string(),
                dated: true,
                formats: "jpg".to_string(),
                size: 1,
                preferred_file: format!("{stem}.JPG"),
                viewable_file: format!("{stem}.JPG"),
                verified_at: None,
                position_origin: PositionOrigin::Photo,
                imported_at: "2026-06-23T08:00:00Z".to_string(),
                position: None,
                marked: false,
            },
            offer: None,
            day: day.map(str::to_string),
            alike: None,
        }
    }

    /// The photos 0001 to 0004 of that album, as a page lists them.
    #[test]
    fn a_day_is_told_on_the_first_photo_left_of_it() {
        let taken = |stem: &str, at: &str| {
            let mut listed = listed_for_alike(stem, None);
            listed.photo.taken_at = at.to_string();
            listed
        };
        let mut listed = vec![
            taken("1", "2026-08-15T10:00:00"),
            taken("2", "2026-08-15T09:00:00"),
            taken("3", "2026-08-14T10:00:00"),
        ];
        tell_days(&mut listed);
        listed.remove(0);
        tell_days(&mut listed);
        let days: Vec<Option<&str>> = listed.iter().map(|photo| photo.day.as_deref()).collect();
        assert_eq!(days, [Some("2026-08-15"), Some("2026-08-14")]);
    }

    fn page_for_alike() -> Vec<ListedPhoto> {
        ["0001", "0002", "0003", "0004"]
            .into_iter()
            .map(|stem| listed_for_alike(stem, None))
            .collect()
    }

    fn told(photos: &[ListedPhoto]) -> Vec<(&str, Option<usize>)> {
        photos
            .iter()
            .map(|listed| {
                (
                    listed.photo.stem.as_str(),
                    listed.alike.as_ref().map(|alike| alike.count),
                )
            })
            .collect()
    }

    /// For each photo in a frame: whether it is its first, its last, and of
    /// the second colour.
    fn framed(photos: &[ListedPhoto]) -> Vec<Option<(bool, bool, bool)>> {
        photos
            .iter()
            .map(|listed| listed.alike.as_ref()?.frame)
            .map(|frame| frame.map(|frame| (frame.first, frame.last, frame.second_colour)))
            .collect()
    }

    #[test]
    fn photos_that_look_alike_tell_how_many_they_are() {
        let key = |stem: &str| ("A".to_string(), stem.to_string());
        // 0002 is the sharpest of its group; 0009 is not on the page.
        let groups = [
            vec![key("0002"), key("0001"), key("0009")],
            vec![key("0004"), key("0008")],
        ];
        let shown = tell_alike(page_for_alike(), &groups, false);
        assert_eq!(
            told(&shown),
            [
                ("0001", Some(2)),
                ("0002", Some(2)),
                ("0003", None),
                // The only one of its group on the page.
                ("0004", None),
            ]
        );
        assert_eq!(shown[0].alike.as_ref().unwrap().group, key("0002"));
        assert_eq!(framed(&shown), [None; 4]);
    }

    #[test]
    fn photos_that_look_alike_are_brought_together_in_frames() {
        let key = |stem: &str| ("A".to_string(), stem.to_string());
        let groups = [
            vec![key("0003"), key("0001")],
            vec![key("0004"), key("0002")],
        ];
        let shown = tell_alike(page_for_alike(), &groups, true);
        let two = Some(2);
        assert_eq!(
            told(&shown),
            [("0003", two), ("0001", two), ("0004", two), ("0002", two)]
        );
        assert_eq!(
            framed(&shown),
            [
                Some((true, false, false)),
                Some((false, true, false)),
                Some((true, false, true)),
                Some((false, true, true)),
            ]
        );
        // Apart, the page keeps its order.
        let shown = tell_alike(page_for_alike(), &groups, false);
        assert_eq!(told(&shown)[1].0, "0002");
    }

    #[test]
    fn a_switch_to_a_copy_that_is_behind_tells_what_it_lacks() {
        use rangee_core::sync::{Differences, FileAt};
        let file = |name: &str| FileAt {
            folder: "2026/2026-08 Tour".to_string(),
            name: name.to_string(),
            size: 1,
        };
        let answers = "\n\n“Sync, then switch” first copies what is new from one to the other. \
             This can take a while.\n\n\
             “Switch now” works on “NAS” as it is. Nothing is lost: what is new on “Disk” \
             stays there until you sync.";
        let told = before_switching("Disk", "NAS", None);
        let told = told.strip_suffix(answers).unwrap();
        assert_eq!(
            told,
            "“Disk” and “NAS” are two copies of the same library. rangée has not compared \
             them yet: one may lack what is new on the other."
        );
        let told = before_switching(
            "Disk",
            "NAS",
            Some(&Ok(Compared {
                differences: Differences {
                    to_there: vec![file("A.JPG"), file("raw/A.RAF"), file("B.JPG")],
                    ..Differences::default()
                },
                last_synced: None,
            })),
        );
        assert_eq!(
            told.strip_suffix(answers).unwrap(),
            "“NAS” lacks 2 photos of “Disk”.\n\n\
             A sync would do this: 3 files to bring.\n\n\
             When they were last synced is not known."
        );
        let failed = before_switching("Disk", "NAS", Some(&Err("no answer".to_string())));
        assert_eq!(
            failed.strip_suffix(answers).unwrap(),
            "“Disk” and “NAS” could not be compared: no answer"
        );
    }

    #[test]
    fn a_card_says_the_same_only_of_a_whole_copy_of_a_whole_drive() {
        use rangee_core::choose::HoldsSome;
        use rangee_core::sync::Differences;
        let some = |leaving| {
            Some(HoldsSome {
                held: 1,
                all: 3,
                leaving,
            })
        };
        let told = |albums_there, albums_here| {
            differences_summary(&Differences {
                albums_there,
                albums_here,
                ..Differences::default()
            })
        };
        assert_eq!(told(None, None), "Same as the active working drive");
        assert_eq!(told(some(0), None), "Up to date for the albums it holds");
        let empty = Differences {
            albums_there: some(0).map(|some| HoldsSome { held: 0, ..some }),
            ..Differences::default()
        };
        assert_eq!(differences_summary(&empty), "No album chosen yet");
        assert_eq!(
            told(None, some(0)),
            "Up to date for the albums the active drive holds"
        );
        assert_eq!(told(some(1), None), "1 album to delete from the copy");
    }

    #[test]
    fn a_group_has_its_rows_for_itself() {
        let frame = |first, last| {
            Some(Framed {
                first,
                last,
                second_colour: false,
            })
        };
        let pair = [frame(true, false), frame(false, true)];
        let photos = [&[None][..], &pair, &pair, &[None, None]].concat();
        assert_eq!(
            places(&photos, 3),
            [
                [Some(0), None, None],
                [Some(1), Some(2), None],
                [Some(3), Some(4), None],
            ]
            .concat()
            .into_iter()
            .chain([Some(5), Some(6)])
            .collect::<Vec<_>>()
        );
        // Rows that are full need nothing, and one longer than a row goes on.
        assert_eq!(places(&photos[1..], 2).len(), 6);
        assert_eq!(places(&photos, 1).len(), photos.len());
        // The only one of its group under its day stands among the others.
        let alone = [None, frame(true, true), None];
        assert_eq!(places(&alone, 3), [Some(0), Some(1), Some(2)]);
        assert!(places(&[], 3).is_empty());
    }

    #[test]
    fn keys_go_past_the_places_left_empty() {
        // Rows of three: 0 1 -, 3 4 5, 6 - -.
        let holds = |place: u32| [0, 1, 3, 4, 5, 6].contains(&place);
        let go = |key, from| led_to(key, Some((from, from)), 3, 9, &holds);
        assert_eq!(go(gdk::Key::Up, 5), Some(1));
        assert_eq!(go(gdk::Key::Down, 5), Some(6));
        // Onto a photo, and at the end, the grid does it.
        assert_eq!(go(gdk::Key::Up, 4), None);
        assert_eq!(go(gdk::Key::Down, 6), None);
        // One photo after another, from one row to the next.
        assert_eq!(go(gdk::Key::Page_Down, 0), Some(1));
        assert_eq!(go(gdk::Key::Page_Down, 1), Some(3));
        assert_eq!(go(gdk::Key::Page_Up, 3), Some(1));
        // It stays at both ends.
        assert_eq!(go(gdk::Key::Page_Down, 6), Some(6));
        assert_eq!(go(gdk::Key::Page_Up, 0), Some(0));
        // From several, on from their end; from none, to the first photo.
        let from = |from| led_to(gdk::Key::Page_Down, from, 3, 9, &holds);
        assert_eq!(from(Some((0, 4))), Some(5));
        assert_eq!(from(None), Some(0));
    }

    #[test]
    fn the_best_of_a_group_takes_the_day_told_on_its_first_photo() {
        let key = |stem: &str| ("A".to_string(), stem.to_string());
        let groups = [vec![key("0002"), key("0003"), key("0001")]];
        let page = vec![
            listed_for_alike("0001", Some("2026-06-22")),
            listed_for_alike("0002", None),
            listed_for_alike("0003", None),
        ];
        let shown = tell_alike(page, &groups, true);
        let days: Vec<(&str, Option<&str>)> = shown
            .iter()
            .map(|listed| (listed.photo.stem.as_str(), listed.day.as_deref()))
            .collect();
        assert_eq!(
            days,
            [("0002", Some("2026-06-22")), ("0003", None), ("0001", None)]
        );
    }

    #[test]
    fn photos_that_look_alike_stay_under_their_day() {
        let key = |stem: &str| ("A".to_string(), stem.to_string());
        let groups = [vec![key("0003"), key("0001")]];
        let page = vec![
            listed_for_alike("0001", Some("2026-06-22")),
            listed_for_alike("0002", None),
            listed_for_alike("0003", Some("2026-06-21")),
        ];
        let shown = tell_alike(page, &groups, true);
        let stems: Vec<&str> = shown
            .iter()
            .map(|listed| listed.photo.stem.as_str())
            .collect();
        assert_eq!(stems, ["0001", "0002", "0003"]);
        assert_eq!(
            framed(&shown),
            [Some((true, true, false)), None, Some((true, true, true))]
        );
    }

    #[test]
    fn photos_share_their_stars_only_when_all_have_as_many() {
        assert_eq!(same_stars([3, 3, 3].into_iter()), Some(3));
        assert_eq!(same_stars([3, 0].into_iter()), None);
        assert_eq!(same_stars([].into_iter()), None);
    }

    #[test]
    fn videos_are_counted_apart_from_photos() {
        for (photos, videos, shown, said) in [
            (0, 0, Kinds::Both, "0 photos"),
            (5, 0, Kinds::Photos, "5 photos"),
            (5, 11, Kinds::Both, "5 photos, 11 videos"),
            (0, 1, Kinds::Both, "1 video"),
            (5, 11, Kinds::Photos, "5 photos, 11 videos hidden"),
            (5, 11, Kinds::Videos, "5 photos hidden, 11 videos"),
            (1, 0, Kinds::Videos, "1 photo hidden"),
            (0, 0, Kinds::Videos, "0 photos"),
        ] {
            assert_eq!(listed_contents(photos, videos, shown), said);
        }
    }

    #[test]
    fn a_file_is_played_when_its_name_ends_like_a_film_whatever_the_case() {
        assert!(is_film(Path::new("/drive/2026/DSCF9573.MP4")));
        assert!(is_film(Path::new("clip.mov")));
        assert!(!is_film(Path::new("/drive/2026/DSCF9573.JPG")));
        assert!(!is_film(Path::new("/drive/2026/mp4")));
    }

    #[test]
    fn the_albums_read_the_longest_ago_are_forgotten_but_not_those_on_screen() {
        let read: VecDeque<(String, usize)> = [("a", 40), ("b", 40), ("c", 40), ("d", 40)]
            .into_iter()
            .map(|(album, size)| (album.to_string(), size))
            .collect();
        let none = HashSet::new();
        assert!(albums_to_forget(&read, 160, &none).is_empty());
        assert_eq!(albums_to_forget(&read, 100, &none), ["a", "b"]);
        assert_eq!(
            albums_to_forget(&read, 100, &HashSet::from(["a"])),
            ["b", "c"]
        );
        // What is on screen stays, even when it alone is too much.
        let all = HashSet::from(["a", "b", "c", "d"]);
        assert!(albums_to_forget(&read, 0, &all).is_empty());
    }

    #[test]
    fn the_photo_the_grid_is_scrolled_to_is_told_from_how_far_it_is_scrolled() {
        // 10 photos in rows of 4 make 3 rows over 300 pixels.
        assert_eq!(first_shown(0.0, 300.0, 10, 4), 0);
        assert_eq!(first_shown(99.0, 300.0, 10, 4), 0);
        assert_eq!(first_shown(100.0, 300.0, 10, 4), 4);
        assert_eq!(first_shown(250.0, 300.0, 10, 4), 8);
        // Scrolled to the very end, and an empty or unbuilt grid.
        assert_eq!(first_shown(300.0, 300.0, 10, 4), 9);
        assert_eq!(first_shown(0.0, 0.0, 10, 4), 0);
        assert_eq!(first_shown(0.0, 300.0, 0, 4), 0);
        // As many columns as fit, and never more than the grid makes.
        assert_eq!(grid_columns(1000, 240), 4);
        assert_eq!(grid_columns(100, 240), 1);
        assert_eq!(grid_columns(100_000, 240), MAX_COLUMNS);
    }

    #[test]
    fn the_end_of_the_slider_is_one_photo_on_each_row_however_wide_the_window() {
        let end = thumb_width_at(thumb_steps(*THUMB_WIDTHS.end()));
        for room in [400, 1500, 8000] {
            assert_eq!(grid_columns(room, end), 1);
        }
        assert_eq!(thumb_width_at(0.0), *THUMB_WIDTHS.start());
        // A width that was chosen comes back as it was.
        assert_eq!(thumb_width_at(thumb_steps(480)), 480);
        // Two photos on a row come before one.
        assert!((0..13).any(|step| grid_columns(1500, thumb_width_at(f64::from(step))) == 2));
    }

    #[test]
    fn the_names_around_a_web_are_equally_spaced_and_touch_nothing() {
        // As wide as in English.
        let wides = [
            58.0, 71.0, 80.0, 40.0, 62.0, 80.0, 77.0, 60.0, 54.0, 62.0, 52.0,
        ];
        // The panel, and a large photo.
        for size in [(248.0, 170.0), (344.0, 200.0)] {
            let radius = named_web_radius(&wides, size, WEB_SMALLEST).expect("the names fit");
            let heights = web_name_heights(radius);
            for (index, wide) in wides.iter().enumerate().skip(1) {
                let end = radius * web_angle(index).cos().abs();
                assert!(size.0 / 2.0 - wide >= end + WEB_POINTER, "{index}");
            }
            for side in [&heights[1..=5], &heights[6..]] {
                for pair in side.windows(2) {
                    let step = (pair[1] - pair[0]).abs();
                    assert!(step >= WEB_LINE, "{heights:?}");
                    let first = (side[1] - side[0]).abs();
                    assert!((step - first).abs() < 0.001, "{heights:?}");
                }
            }
            assert!(heights.iter().all(|height| height.abs() < size.1 / 2.0));
        }
        // Too narrow for the names, or for a web that is large enough.
        assert_eq!(named_web_radius(&wides, (180.0, 180.0), WEB_SMALLEST), None);
        assert_eq!(named_web_radius(&wides, (240.0, 180.0), NAMED_WEB), None);
    }

    #[test]
    fn a_marked_photo_is_left_out_but_not_one_of_the_same_name_elsewhere() {
        let photo = |album: &str, stem: &str| (album.to_string(), stem.to_string());
        let photos = vec![photo("a", "1"), photo("a", "2"), photo("b", "1")];
        assert_eq!(
            left_unmarked(photos, &[photo("a", "1")]),
            [photo("a", "2"), photo("b", "1")]
        );
    }

    #[test]
    fn photos_shown_larger_than_their_small_pictures_are_read_from_their_files() {
        assert_eq!(sharp_edge(512.0), None);
        assert_eq!(sharp_edge(768.0), None);
        assert_eq!(sharp_edge(1100.0), Some(1536));
        assert_eq!(sharp_edge(1101.0), Some(1536));
        assert_eq!(sharp_edge(2250.0), Some(2560));
    }

    #[test]
    fn the_photos_in_view_are_read_before_those_around_them() {
        // Ten photos, two on each of five rows of 100 pixels.
        assert_eq!(
            places_in_view(150.0, 100.0, 500.0, 10, 2),
            [2, 3, 4, 5, 6, 7, 0, 1]
        );
        // At both ends, and a last row that is not full.
        assert_eq!(places_in_view(0.0, 100.0, 500.0, 10, 2), [0, 1, 2, 3]);
        assert_eq!(places_in_view(400.0, 100.0, 500.0, 9, 2), [8, 6, 7]);
        assert!(places_in_view(0.0, 100.0, 0.0, 10, 2).is_empty());
        assert!(places_in_view(0.0, 100.0, 500.0, 0, 2).is_empty());
    }

    #[test]
    fn photos_are_widened_to_fill_the_rows_of_the_grid() {
        // Four photos of 240 and the pixel beside each fit in 1000, with 36
        // left: each takes 9 more.
        assert_eq!(fitted_thumb_width(1000, 240), 249);
        // Exactly full already.
        assert_eq!(fitted_thumb_width(4 * 241, 240), 240);
        // Narrower than one photo: one column, as wide as there is.
        assert_eq!(fitted_thumb_width(200, 240), 199);
        // Not laid out yet.
        assert_eq!(fitted_thumb_width(0, 240), 240);
    }

    #[test]
    fn a_photo_has_room_for_a_picture_three_wide_for_two_high() {
        assert_eq!(
            thumb_rules(240, 900),
            ".thumb { min-width: 240px; min-height: 160px; }"
        );
        assert_eq!(
            thumb_rules(120, 900),
            ".thumb { min-width: 120px; min-height: 80px; }"
        );
        // Never higher than what is seen of the grid.
        assert_eq!(
            thumb_rules(1500, 900),
            ".thumb { min-width: 1500px; min-height: 900px; }"
        );
    }

    #[test]
    fn the_tooltip_of_a_photo_says_what_the_grid_has_no_room_for() {
        let mut listed = ListedPhoto {
            photo: PhotoRow {
                album: "2026/2026-06 Concert Paris".to_string(),
                stem: "DSCF0001".to_string(),
                taken_at: "2026-06-22T21:04:05".to_string(),
                dated: true,
                formats: "jpg+raw".to_string(),
                size: 1000,
                preferred_file: "raw/DSCF0001.RAF".to_string(),
                viewable_file: "DSCF0001.JPG".to_string(),
                verified_at: None,
                position_origin: PositionOrigin::Borrowed,
                imported_at: "2026-06-23T08:00:00Z".to_string(),
                position: None,
                marked: false,
            },
            offer: None,
            day: None,
            alike: None,
        };
        // The panel about the photo says more, and when it was imported.
        let lines = record_lines(&listed);
        assert_eq!(lines[0], ("Name".to_string(), "DSCF0001".to_string()));
        assert_eq!(
            lines.iter().find(|(name, _)| name == "Imported"),
            Some(&(
                "Imported".to_string(),
                local_time("2026-06-23T08:00:00Z").unwrap()
            ))
        );
        assert_eq!(
            photo_details(&listed).lines().collect::<Vec<_>>(),
            [
                format!("DSCF0001 — jpg+raw, {}", glib::format_size(1000)).as_str(),
                "2026-06-22 21:04:05",
                "2026/2026-06 Concert Paris",
                "Not verified since import",
                "Position borrowed",
            ]
        );
        listed.photo.dated = false;
        listed.photo.position_origin = PositionOrigin::Photo;
        assert_eq!(
            photo_details(&listed).lines().collect::<Vec<_>>()[1..],
            [
                "2026-06-22 21:04:05 (file date)",
                "2026/2026-06 Concert Paris",
                "Not verified since import",
            ]
        );
    }

    #[test]
    fn photos_that_can_borrow_a_position_or_were_refused_one_have_their_own_lines() {
        let shown = |can_borrow, refused| -> Vec<(String, Place)> {
            place_lines(&[(Whereabouts::NoPosition, 10)], can_borrow, refused)
                .into_iter()
                .map(|(name, photos, place, _)| (format!("{name} ({photos})"), place))
                .collect()
        };
        // They are no longer counted as simply without a position.
        assert_eq!(
            shown(6, 1),
            [
                ("No position (3)".to_string(), Place::NoPosition),
                ("Can borrow (6)".to_string(), Place::CanBorrow),
                ("Refused (1)".to_string(), Place::BorrowingRefused),
            ]
        );
        // A line without photos is not shown.
        assert_eq!(
            shown(10, 0),
            [("Can borrow (10)".to_string(), Place::CanBorrow)]
        );
    }

    #[test]
    fn lines_can_be_listed_by_date_or_by_place() {
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 4, d).unwrap();
        let pigalle = Some(PlaceKey::of((48.88, 2.33)));
        let sentier = Some(PlaceKey::of((48.87, 2.35)));
        let lines = [
            (day(5), pigalle, false),
            (day(9), None, false),
            (day(14), sentier, false),
            (day(16), pigalle, false),
            (day(22), sentier, false),
        ];
        assert_eq!(line_order(&lines, false), [4, 3, 2, 1, 0]);
        // Each place with all its days, the newest first, places by their
        // last day, and the line without a position last.
        assert_eq!(line_order(&lines, true), [4, 2, 3, 0, 1]);
    }

    #[test]
    fn the_ring_of_the_import_button_tells_what_goes_on() {
        assert_eq!(import_page_done(None, None, 0, 0), None);
        assert_eq!(import_page_done(None, None, 0, 8), None);
        assert_eq!(import_page_done(None, None, 6, 8), Some(0.25));
        assert_eq!(import_page_done(None, Some(0.5), 0, 0), Some(0.5));
        assert_eq!(import_page_done(Some(0.1), Some(0.5), 6, 8), Some(0.1));
    }

    #[test]
    fn whole_albums_are_set_apart_from_a_few_photos() {
        let folder = |name: &str, count: usize| {
            let stems: Vec<String> = (0..count).map(|n| format!("DSCF{n}")).collect();
            (name.to_string(), stems)
        };
        let held = |name: &str| match name {
            "2026/Tour" => Some(3),
            "2026/Sea" => Some(8),
            "2026/One" => Some(1),
            _ => None,
        };
        let photos = vec![
            folder("2026/Tour", 3),
            folder("2026/Sea", 2),
            folder("2026/One", 1),
            folder("gone", 2),
        ];
        let some = photos[1..].to_vec();
        assert_eq!(
            whole_albums(photos, held),
            (vec!["2026/Tour".to_string()], some)
        );
    }

    #[test]
    fn the_import_page_tells_when_the_drive_lacks_room() {
        let gigabytes = |n: u64| n * 1_000_000_000;
        let (said, lacking) = room_said(gigabytes(111), gigabytes(160));
        assert!(lacking);
        assert!(said.contains("111") && said.contains("49"), "{said}");
        assert!(!room_said(gigabytes(111), gigabytes(111)).1);
        assert!(!room_said(gigabytes(111), 0).1);
    }

    #[test]
    fn the_filter_offers_the_keywords_of_the_page_as_a_tree() {
        let mut tree = KeywordTree::default();
        tree.put("chair", Branch::Object, "Furniture", false);
        tree.put("umbrella", Branch::Object, "", false);
        tree.put("sea", Branch::Nature, "", false);
        let said = |words: &[&str]| Annotations {
            keywords: words.iter().map(|word| word.to_string()).collect(),
            ..Annotations::default()
        };
        let offered = keywords_offered(
            [said(&["Chair", "umbrella"]), said(&["chair"])].iter(),
            &tree,
        );
        let line = |name: &str, words: &[&str], under| Branching {
            name: name.to_string(),
            words: words.iter().map(|word| word.to_string()).collect(),
            under,
        };
        // Nothing of what only other pages have.
        assert_eq!(
            offered,
            [line(
                "Object",
                &["chair", "umbrella"],
                vec![
                    line(
                        "Furniture",
                        &["chair"],
                        vec![line("chair", &["chair"], Vec::new())]
                    ),
                    line(
                        "Other",
                        &["umbrella"],
                        vec![line("umbrella", &["umbrella"], Vec::new())]
                    ),
                ]
            )]
        );
    }

    #[test]
    fn the_tree_shows_and_sorts_keywords_in_the_language_asked_for() {
        let words = [("belt", 1), ("shoe", 2), ("umbrella", 3)]
            .map(|(word, photos)| (word.to_string(), photos));
        let lines = keyword_lines(&words, &KeywordTree::default(), &HashMap::new(), "fr");
        let shown: Vec<(&str, Option<Place>)> = lines[1..]
            .iter()
            .map(|line| (line.label.as_str(), line.place.clone()))
            .collect();
        let to = |word: &str| Some(Place::Keyword(word.to_string()));
        assert_eq!(
            shown,
            [
                ("ceinture", to("belt")),
                ("chaussure", to("shoe")),
                ("parapluie", to("umbrella")),
            ]
        );
    }

    #[test]
    fn keywords_are_a_tree_whose_branches_are_folded_until_asked_for() {
        let mut tree = KeywordTree::default();
        tree.put("chair", Branch::Object, "Furniture", false);
        tree.put("umbrella", Branch::Object, "", false);
        let keywords: Vec<(String, u64)> = ["chair", "other", "umbrella"]
            .map(|word| (word.to_string(), 2))
            .to_vec();
        let under = HashMap::from([
            ((Branch::Object, String::new()), 3),
            ((Branch::Object, "Furniture".to_string()), 2),
            ((Branch::Object, "Other".to_string()), 1),
        ]);
        let shown = |folded: &[Fold]| -> Vec<(String, i32, Option<u64>)> {
            let lines = keyword_lines(&keywords, &tree, &under, "en");
            panel_lines(
                vec![(Section::Keywords, "Keywords".to_string(), lines)],
                folded,
            )
            .into_iter()
            .skip(1)
            .map(|line| (line.label, line.indent, line.photos))
            .collect()
        };
        let line = |label: &str, indent, photos| (label.to_string(), indent, Some(photos));
        assert_eq!(shown(&[]), [line("Object", 0, 3), line("Unsorted", 0, 0)]);
        let opened =
            |group: &str| Fold::Under(Place::KeywordGroup(Branch::Object, group.to_string()));
        assert_eq!(
            shown(&[opened(""), opened("Furniture"), opened("Other")]),
            [
                line("Object", 0, 3),
                line("Furniture", 1, 2),
                line("chair", 2, 2),
                line("Other", 1, 1),
                line("umbrella", 2, 2),
                line("Unsorted", 0, 0),
            ]
        );
    }

    #[test]
    fn the_settings_tell_what_a_copied_image_weighs() {
        let said = copy_weight_text(600_000, 5);
        assert!(said.contains("600") && said.contains(" 5 photos"), "{said}");
        assert!(copy_weight_text(600_000, 1).contains(" 1 photo of"));
    }

    #[test]
    fn a_ratio_is_typed_with_a_comma_or_a_point() {
        assert_eq!(typed_ratio("1.6"), Some(1.6));
        assert_eq!(typed_ratio(" 1,33 "), Some(1.33));
        assert_eq!(typed_ratio(""), Some(1.0));
        for wrong in ["0.5", "3", "wide", "NaN"] {
            assert_eq!(typed_ratio(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn lines_already_imported_come_last() {
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 4, d).unwrap();
        let pigalle = Some(PlaceKey::of((48.88, 2.33)));
        let sentier = Some(PlaceKey::of((48.87, 2.35)));
        let lines = [
            (day(5), pigalle, true),
            (day(9), None, false),
            (day(14), sentier, true),
            (day(16), pigalle, false),
            (day(22), sentier, false),
        ];
        assert_eq!(line_order(&lines, false), [4, 3, 1, 2, 0]);
        assert_eq!(line_order(&lines, true), [4, 3, 1, 2, 0]);
    }

    #[test]
    fn previews_are_a_few_jpegs_spread_over_the_line() {
        let mut files = Vec::new();
        for number in 0..20 {
            files.push(file(&format!("{number:02}.JPG")));
            files.push(file(&format!("{number:02}.RAF")));
        }
        let chosen = preview_files(&files);
        let names: Vec<&str> = chosen.iter().filter_map(|path| path.to_str()).collect();
        assert_eq!(
            names,
            [
                "00.JPG", "01.JPG", "02.JPG", "03.JPG", "05.JPG", "06.JPG", "07.JPG", "08.JPG",
                "10.JPG", "11.JPG", "12.JPG", "13.JPG", "15.JPG", "16.JPG", "17.JPG", "18.JPG"
            ]
        );
    }

    #[test]
    fn the_films_of_a_line_are_among_its_previews() {
        let mut files: Vec<SourceFile> = (0..40)
            .map(|number| file(&format!("{number:02}.JPG")))
            .collect();
        files.push(file("40.MP4"));

        let chosen = preview_files(&files);

        assert_eq!(chosen.len(), PREVIEWS);
        assert_eq!(chosen[0], PathBuf::from("40.MP4"));
        // A line of films only shows a few of them.
        let films: Vec<SourceFile> = (0..9)
            .map(|number| file(&format!("{number}.MOV")))
            .collect();
        assert_eq!(preview_files(&films).len(), MAX_FILM_PREVIEWS);
    }

    #[test]
    fn the_previews_of_a_line_partly_imported_start_with_what_is_new() {
        let files: Vec<SourceFile> = (0..20)
            .map(|number| file(&format!("{number:02}.JPG")))
            .collect();
        // All but two are on the drive already.
        let imported: HashSet<PathBuf> = files
            .iter()
            .map(|file| file.path.clone())
            .filter(|path| ![Path::new("07.JPG"), Path::new("15.JPG")].contains(&path.as_path()))
            .collect();

        let chosen = previews_new_first(&files, &imported);

        assert_eq!(chosen.len(), PREVIEWS);
        assert_eq!(
            chosen[..2],
            [PathBuf::from("07.JPG"), PathBuf::from("15.JPG")]
        );
        assert!(chosen[2..].iter().all(|path| imported.contains(path)));
        // A line the drive holds nothing of is shown as before.
        assert_eq!(
            previews_new_first(&files, &HashSet::new()),
            preview_files(&files)
        );
    }

    #[test]
    fn a_wider_room_shows_more_previews_and_they_stay_spread() {
        let room = |tiles: i32| tiles * (PREVIEW_SIZE + TILE_GAP) - TILE_GAP;
        assert_eq!(shown_previews(16, room(4)), [0, 4, 8, 12]);
        assert_eq!(
            shown_previews(16, room(8) + 10),
            [0, 2, 4, 6, 8, 10, 12, 14]
        );
        assert_eq!(shown_previews(16, room(40)).len(), 16);
        // A line of two photos shows two, and no room still shows one.
        assert_eq!(shown_previews(2, room(8)), [0, 1]);
        assert_eq!(shown_previews(16, 0), [0]);
        assert!(shown_previews(0, room(8)).is_empty());
    }

    #[test]
    fn the_previews_still_to_import_take_the_room_first() {
        let room = |tiles: i32| tiles * (PREVIEW_SIZE + TILE_GAP) - TILE_GAP;
        // Three new ones and thirteen known, room for nine: the three, then
        // six of the others, spread.
        assert_eq!(
            shown_new_first(3, 13, room(9)),
            [0, 1, 2, 3, 5, 7, 9, 11, 13]
        );
        // More new ones than room: none of the others.
        assert_eq!(shown_new_first(12, 4, room(4)), [0, 3, 6, 9]);
        // Exactly the room for the new ones.
        assert_eq!(shown_new_first(4, 12, room(4)), [0, 1, 2, 3]);
        // A line all imported, or all new, is spread as before.
        assert_eq!(shown_new_first(0, 16, room(4)), shown_previews(16, room(4)));
        assert_eq!(shown_new_first(16, 0, room(4)), shown_previews(16, room(4)));
    }

    #[test]
    fn a_line_of_raw_files_only_is_shown_by_its_raw_files() {
        let files = [file("a.RAF"), file("b.MOV"), file("c.RAF")];
        // Its film comes first.
        assert_eq!(
            preview_files(&files),
            [
                PathBuf::from("b.MOV"),
                PathBuf::from("a.RAF"),
                PathBuf::from("c.RAF")
            ]
        );
        assert_eq!(preview_files(&[file("b.MOV")]), [PathBuf::from("b.MOV")]);
    }

    #[test]
    fn numbers_and_dates_count_and_names_do_not() {
        assert_eq!(amount("23 mm"), Some(23.0));
        assert_eq!(amount("f/2.8"), Some(2.8));
        assert_eq!(amount("1/250 s"), Some(0.004));
        assert_eq!(amount("-0.33 EV"), Some(-0.33));
        assert_eq!(amount("400"), Some(400.0));
        assert!(amount("2026-06-22 10:00:00") < amount("2026-06-22 10:00:01"));
        assert!(amount("2026-06-22 10:00") < amount("2026-06-23 09:00"));
        // A photo dated by its file says so after the date.
        assert_eq!(
            amount("2026-06-22 10:00:00 (file date)"),
            amount("2026-06-22 10:00:00")
        );
        for name in [
            "X-T4",
            "DSCF0001",
            "jpg+raw",
            "6240 × 4160",
            "48.85661, 2.35222",
            "2026/2026-06 Paris",
        ] {
            assert_eq!(amount(name), None, "{name}");
        }
    }

    #[test]
    fn a_line_goes_on_into_the_one_album_that_holds_its_files() {
        let album = |name: &str| AlbumTarget::Album {
            year: 2026,
            month: 6,
            name: name.to_string(),
        };
        let day = AlbumTarget::AlbumDay {
            year: 2026,
            month: 6,
            name: "Concert".to_string(),
            day: chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
        };
        // An album over several days is one album, whatever the day.
        assert_eq!(
            album_holding(&[album("Concert"), day.clone()]),
            Some("Concert")
        );
        // Files in two albums, filed by day, or none imported: no album.
        assert_eq!(album_holding(&[album("Concert"), album("Tour")]), None);
        assert_eq!(
            album_holding(&[AlbumTarget::Day(
                chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap()
            )]),
            None
        );
        assert_eq!(album_holding(&[]), None);
    }
}
