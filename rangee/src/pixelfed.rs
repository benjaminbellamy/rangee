//! What is shown of Pixelfed: the account in the settings, and the window
//! that asks what to post.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::gdk;
use rangee_core::pixelfed::{
    Camera, CameraField, Comments, Limits, Post, QuotedBy, Says, SeenBy, Shown, Spot, TooMuch,
    same_place, too_much,
};
use rangee_core::places::PlaceName;
use rangee_core::rights::Rights;

use crate::message::{Message, PostTexts, post};
use crate::rights;
use crate::settings::TEXT_LANGUAGES;
use crate::window::{as_high_as_its_text, sparkle_spinner, text_language_names};

/// The most photos the window lists. How many a post holds is for each
/// server to say, and it is asked once the window is open.
pub const MOST_LISTED: usize = 20;
const PICTURE_WIDTH: i32 = 96;
const WIDTH: i32 = 480;
/// Left empty beside the fields: the scrollbar lies over what it scrolls.
const SCROLLBAR_ROOM: i32 = 24;

/// The account in the settings: its server, and whether it is connected.
pub struct Account {
    pub root: gtk::Box,
    address: gtk::Entry,
    connect: gtk::Button,
    disconnect: gtk::Button,
    note: gtk::Label,
}

impl Account {
    pub fn new(sender: &Sender<Message>) -> Account {
        let address = gtk::Entry::new();
        address.set_width_chars(30);
        address.set_placeholder_text(Some("https://pixelfed.social"));
        address.set_tooltip_text(Some(&tr(
            "The address of the Pixelfed server your account is on, such as https://pixelfed.social",
        )));
        let connect = gtk::Button::with_label(&tr("Connect"));
        connect.set_tooltip_text(Some(&tr(
            "Open your server in the browser, where you say yes to rangée",
        )));
        let disconnect = gtk::Button::with_label(&tr("Disconnect"));
        disconnect.set_tooltip_text(Some(&tr(
            "Remove the key of this account from the keyring of the system",
        )));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&address);
        line.append(&connect);
        line.append(&disconnect);
        let note = gtk::Label::new(None);
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.set_max_width_chars(50);
        note.add_css_class("dim-label");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.set_valign(gtk::Align::Center);
        root.append(&line);
        root.append(&note);

        let typed = connect.clone();
        address.connect_changed(move |address| {
            typed.set_sensitive(!address.text().trim().is_empty());
        });
        let pressed = connect.clone();
        address.connect_activate(move |_| {
            pressed.activate();
        });
        let (typed, asked) = (address.clone(), sender.clone());
        connect.connect_clicked(move |_| {
            post(&asked, Message::ConnectPixelfed(typed.text().to_string()));
        });
        let asked = sender.clone();
        disconnect.connect_clicked(move |_| post(&asked, Message::DisconnectPixelfed));
        Account {
            root,
            address,
            connect,
            disconnect,
            note,
        }
    }

    /// Shows the account connected, `name` on the server at `address`, or
    /// that there is none when the name is empty.
    pub fn show(&self, address: &str, name: &str) {
        let connected = !name.is_empty();
        self.address.set_text(address);
        // The key is for this server alone.
        self.address.set_sensitive(!connected);
        self.connect.set_visible(!connected);
        self.connect.set_sensitive(!address.is_empty());
        self.disconnect.set_visible(connected);
        self.say(&match connected {
            true => tr("Connected as {}").replace("{}", name),
            false => String::new(),
        });
    }

    /// Has the address typed, there being no account yet.
    pub fn ask_address(&self) {
        self.address.grab_focus();
        self.say(&tr("Connect your account to share photos on it."));
    }

    pub fn say(&self, said: &str) {
        self.note.set_text(said);
        self.note.set_visible(!said.is_empty());
    }
}

/// A photo to post, as the window proposes it.
pub struct Proposed {
    pub folder: String,
    pub stem: String,
    pub picture: Option<gdk::Texture>,
    pub described: String,
}

/// What the window proposes.
pub struct Proposal {
    pub photos: Vec<Proposed>,
    pub text: String,
    pub hashtags: Vec<String>,
    /// How many of the photos are on Pixelfed already.
    pub already: usize,
    /// The server of the account, without what stands before its name.
    pub server: String,
    /// The code of the language the texts are to be in.
    pub language: &'static str,
    /// Whether a model can write another text.
    pub can_rewrite: bool,
    /// Who sees the post, by its place in the list, and whether it tells
    /// the camera.
    pub choices: (usize, bool),
    pub rights: rights::Proposed,
}

/// The fields about what took a photo.
struct CameraFields {
    root: gtk::Grid,
    camera: gtk::Entry,
    lens: gtk::Entry,
    focal_length: gtk::Entry,
    aperture: gtk::Entry,
    shutter: gtk::Entry,
    iso: gtk::Entry,
    exposure: gtk::Entry,
    flash: gtk::DropDown,
    edited_with: gtk::Entry,
}

/// What the list of the flash stands for, in its order.
const FLASH: [Option<bool>; 3] = [None, Some(true), Some(false)];

/// How a field about the camera is called.
fn camera_field_name(field: CameraField) -> String {
    match field {
        CameraField::Camera => tr("Camera"),
        CameraField::Lens => tr("Lens"),
        CameraField::FocalLength => tr("Focal, mm"),
        CameraField::Aperture => tr("Aperture, f/"),
        CameraField::Shutter => tr("Speed, s"),
        CameraField::Iso => tr("ISO"),
        CameraField::Exposure => tr("Exposure, EV"),
        CameraField::EditedWith => tr("Edited with"),
    }
}

impl CameraFields {
    fn new() -> CameraFields {
        let root = gtk::Grid::new();
        root.set_column_spacing(6);
        root.set_row_spacing(4);
        root.set_column_homogeneous(true);
        let put = |name: &str, control: &gtk::Widget, (column, row, wide): (i32, i32, i32)| {
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let title = label(name, "caption");
            title.add_css_class("dim-label");
            cell.append(&title);
            cell.append(control);
            root.attach(&cell, column, row, wide, 1);
        };
        let entry = |field: CameraField, example: &str, place: (i32, i32, i32)| {
            let entry = gtk::Entry::new();
            entry.set_placeholder_text(Some(example));
            // As narrow as its cell.
            entry.set_width_chars(4);
            entry.set_hexpand(true);
            let name = camera_field_name(field);
            entry.set_tooltip_text(Some(
                &tr("{}: shown with the photo; leave it empty to tell nothing")
                    .replace("{}", &name),
            ));
            put(&name, entry.upcast_ref(), place);
            entry
        };
        let camera = entry(CameraField::Camera, "Pentax K1000", (0, 0, 2));
        let lens = entry(CameraField::Lens, "SMC 50mm F2", (2, 0, 2));
        let focal_length = entry(CameraField::FocalLength, "50", (0, 1, 1));
        let aperture = entry(CameraField::Aperture, "8", (1, 1, 1));
        let shutter = entry(CameraField::Shutter, "1/125", (2, 1, 1));
        let iso = entry(CameraField::Iso, "400", (3, 1, 1));
        let exposure = entry(CameraField::Exposure, "0", (0, 2, 1));
        let names = [tr("Not said"), tr("Fired"), tr("Did not fire")];
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let flash = gtk::DropDown::from_strings(&names);
        flash.set_tooltip_text(Some(&tr("Whether the flash fired")));
        put(&tr("Flash"), flash.upcast_ref(), (1, 2, 1));
        let edited_with = entry(CameraField::EditedWith, "darktable", (2, 2, 2));
        CameraFields {
            root,
            camera,
            lens,
            focal_length,
            aperture,
            shutter,
            iso,
            exposure,
            flash,
            edited_with,
        }
    }

    fn entries(&self) -> [&gtk::Entry; 8] {
        [
            &self.camera,
            &self.lens,
            &self.focal_length,
            &self.aperture,
            &self.shutter,
            &self.iso,
            &self.exposure,
            &self.edited_with,
        ]
    }

    fn show(&self, camera: &Camera) {
        let texts = [
            &camera.camera,
            &camera.lens,
            &camera.focal_length,
            &camera.aperture,
            &camera.shutter,
            &camera.iso,
            &camera.exposure,
            &camera.edited_with,
        ];
        for (entry, text) in self.entries().into_iter().zip(texts) {
            entry.set_text(text);
        }
        let flash = FLASH.iter().position(|flash| *flash == camera.flash);
        self.flash.set_selected(flash.unwrap_or_default() as u32);
    }

    fn typed(&self) -> Camera {
        let text = |entry: &gtk::Entry| entry.text().trim().to_string();
        // Half of Europe types 2,8.
        let number = |entry: &gtk::Entry| text(entry).replace(',', ".");
        Camera {
            camera: text(&self.camera),
            lens: text(&self.lens),
            focal_length: number(&self.focal_length),
            aperture: number(&self.aperture),
            shutter: number(&self.shutter),
            iso: text(&self.iso),
            exposure: number(&self.exposure),
            flash: FLASH[self.flash.selected() as usize],
            edited_with: text(&self.edited_with),
        }
    }
}

struct Row {
    folder: String,
    stem: String,
    line: gtk::Box,
    described: gtk::TextView,
    /// Its caption, which translations are made from.
    caption: String,
    camera: CameraFields,
}

/// The window that asks what to post.
pub struct PostWindow {
    dialog: adw::AlertDialog,
    list: gtk::Box,
    rows: RefCell<Vec<Row>>,
    text: gtk::TextView,
    hashtags: RefCell<Vec<gtk::CheckButton>>,
    hashtags_box: adw::WrapBox,
    /// What was typed to look for a place, the places the server found, and
    /// their names after "no place".
    place_typed: gtk::Entry,
    found: RefCell<Vec<Spot>>,
    places: gtk::DropDown,
    place_names: gtk::StringList,
    place_note: gtk::Label,
    seen_by: gtk::DropDown,
    only_here: gtk::CheckButton,
    language: gtk::DropDown,
    quoted_by: gtk::DropDown,
    camera: gtk::CheckButton,
    sensitive: gtk::CheckButton,
    warning: gtk::Entry,
    allow_comments: gtk::CheckButton,
    protect_comments: gtk::CheckButton,
    older_note: gtk::Label,
    count: gtk::Label,
    note: gtk::Label,
    limits: Cell<Option<Limits>>,
    fields: gtk::Box,
    /// What is said of the model, with what turns while it writes.
    model_line: gtk::Box,
    model_note: gtk::Label,
    /// The name of the model that writes the texts.
    writer: RefCell<String>,
    waiting: gtk::DrawingArea,
    undo: gtk::Button,
    rewrite: gtk::Button,
    can_rewrite: bool,
    stop: gtk::Button,
    rights: Rc<rights::Fields>,
    /// What the licence adds to the text.
    signed: gtk::Label,
}

const SEEN_BY: [SeenBy; 3] = [SeenBy::Everyone, SeenBy::Unlisted, SeenBy::Followers];
const QUOTED_BY: [QuotedBy; 4] = [
    QuotedBy::Usual,
    QuotedBy::Everyone,
    QuotedBy::Followers,
    QuotedBy::Nobody,
];

fn typed_in(field: &gtk::TextView) -> String {
    let buffer = field.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).trim().to_string()
}

/// Writes a text over that of a field, as one change the user can undo.
fn write_over(field: &gtk::TextView, text: &str) {
    let buffer = field.buffer();
    buffer.begin_user_action();
    let (mut start, mut end) = buffer.bounds();
    buffer.delete(&mut start, &mut end);
    buffer.insert(&mut start, text);
    buffer.end_user_action();
}

/// A field for a text over several lines.
fn field(text: &str, tooltip: &str) -> gtk::TextView {
    let field = gtk::TextView::new();
    field.set_wrap_mode(gtk::WrapMode::WordChar);
    field.set_accepts_tab(false);
    field.set_hexpand(true);
    field.buffer().set_text(text);
    // Every change can be undone, not only the last ones.
    field.buffer().set_max_undo_levels(0);
    field.set_tooltip_text(Some(tooltip));
    field
}

/// A line of the window: what is chosen, then its control.
fn choice(name: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title = label(name, "body");
    title.set_hexpand(true);
    line.append(&title);
    line.append(control);
    line
}

/// Shows a name on one line, cut when there is no room, so that a long one
/// does not make the window wider.
fn cut_when_long() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let name = gtk::Label::new(None);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        item.downcast_ref::<gtk::ListItem>()
            .expect("the factory makes list items")
            .set_child(Some(&name));
    });
    factory.connect_bind(|_, item| {
        let item = item
            .downcast_ref::<gtk::ListItem>()
            .expect("the factory makes list items");
        let text = item.item().and_downcast::<gtk::StringObject>();
        let name = item.child().and_downcast::<gtk::Label>();
        if let (Some(text), Some(name)) = (text, name) {
            name.set_label(&text.string());
        }
    });
    factory
}

/// A list of names to choose from.
fn names_list(names: &[String], tooltip: &str) -> gtk::DropDown {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let list = gtk::DropDown::from_strings(&names);
    list.set_tooltip_text(Some(tooltip));
    list
}

fn tick(name: &str, ticked: bool, tooltip: &str) -> gtk::CheckButton {
    let tick = gtk::CheckButton::with_label(name);
    tick.set_active(ticked);
    tick.set_tooltip_text(Some(tooltip));
    tick
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some(tooltip));
    button
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class(class);
    label
}

/// The text of the post: what is typed, then the hashtags ticked, then the
/// author and the licence.
fn whole_text(text: &str, hashtags: &[String], rights: Option<&Rights>) -> String {
    let signed = rights.map(Rights::line).unwrap_or_default();
    [text.trim(), &hashtags.join(" "), &signed]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Why the post cannot go, in the words of the window.
fn told(why: &TooMuch) -> String {
    match why {
        TooMuch::Photos(most) => ngettext(
            "Your server takes {} photo in a post: select fewer.",
            "Your server takes {} photos in a post: select fewer.",
            *most as u32,
        )
        .replace("{}", &most.to_string()),
        TooMuch::Letters(most) => {
            tr("The text is too long: your server takes {} letters, hashtags included.")
                .replace("{}", &most.to_string())
        }
        TooMuch::Described(stem, most) => {
            tr("The description of {photo} is too long: your server takes {} letters.")
                .replace("{}", &most.to_string())
                .replace("{photo}", stem)
        }
        TooMuch::Warning(most) => tr("The warning is too long: your server takes {} letters.")
            .replace("{}", &most.to_string()),
        TooMuch::Camera(stem, field) => {
            tr("Your server does not take what is written for {photo} under “{}”.")
                .replace("{}", &camera_field_name(*field))
                .replace("{photo}", stem)
        }
    }
}

impl PostWindow {
    pub fn open(
        parent: &impl IsA<gtk::Widget>,
        sender: &Sender<Message>,
        proposal: Proposal,
    ) -> Rc<PostWindow> {
        let (seen_by, camera) = proposal.choices;
        let photos = proposal.photos.len();
        let dialog = adw::AlertDialog::new(
            Some(
                &ngettext(
                    "Share {} photo on Pixelfed",
                    "Share {} photos on Pixelfed",
                    photos as u32,
                )
                .replace("{}", &photos.to_string()),
            ),
            Some(&tr(
                "One post, with a copy of each photo. Only what you see here is sent: the copies themselves say neither where, nor when. They name you only if you ask for it below.",
            )),
        );
        let text = field(&proposal.text, &tr("The text of the post"));
        let count = label("", "caption");
        count.add_css_class("dim-label");
        count.set_visible(false);
        let several = adw::WrapBox::new();
        several.set_child_spacing(10);
        several.set_line_spacing(2);
        let undo = icon_button(
            "object-rotate-left-symbolic",
            &tr("Go back to the text as it was before, as many times as you want (Ctrl+Z)"),
        );
        undo.set_sensitive(false);
        let undone = text.buffer();
        undo.connect_clicked(move |_| undone.undo());
        let can_undo = undo.clone();
        text.buffer()
            .connect_can_undo_notify(move |buffer| can_undo.set_sensitive(buffer.can_undo()));
        let rewrite = icon_button(
            "object-rotate-right-symbolic",
            &match proposal.can_rewrite {
                true => tr(
                    "The next of the texts already written; after the last one, the model writes another",
                ),
                false => tr(
                    "No model can write: it needs photos with a caption, and “Enable AI and LLM” in the settings, under AI",
                ),
            },
        );
        rewrite.set_sensitive(proposal.can_rewrite);
        let asked = sender.clone();
        let written = text.buffer();
        // A text the user went back from is shown again before a new one is
        // asked for: writing another would lose it.
        rewrite.connect_clicked(move |_| match written.can_redo() {
            true => written.redo(),
            false => post(&asked, Message::WritePostAgain),
        });
        let can_go_on = rewrite.clone();
        let can_rewrite = proposal.can_rewrite;
        text.buffer().connect_can_redo_notify(move |buffer| {
            can_go_on.set_sensitive(can_rewrite || buffer.can_redo());
        });
        let stop = icon_button(
            "media-playback-stop-symbolic",
            &tr("Stop: do not wait for the model, and keep the texts as they are"),
        );
        let asked = sender.clone();
        stop.connect_clicked(move |_| post(&asked, Message::StopWritingPost));
        stop.set_sensitive(false);
        let text_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let text_title = label(&tr("Text"), "heading");
        text_title.set_hexpand(true);
        text_line.append(&text_title);
        text_line.append(&undo);
        text_line.append(&rewrite);
        text_line.append(&stop);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let names = [
            tr("Everyone"),
            tr("Anyone with the link"),
            tr("Followers only"),
        ];
        let who = names_list(&names, &tr("Who can see the post"));
        who.set_selected(seen_by.min(SEEN_BY.len() - 1) as u32);
        let who_note = label("", "dim-label");
        let explain = {
            let note = who_note.clone();
            move |who: &gtk::DropDown| {
                note.set_text(&match SEEN_BY[who.selected() as usize] {
                    SeenBy::Everyone => tr("Shown to all, also in the public lists of the server."),
                    SeenBy::Unlisted => tr(
                        "Not private: whoever has the link sees it, even without an account. It is only left out of public lists.",
                    ),
                    SeenBy::Followers => tr("Only for the people who follow you."),
                });
            }
        };
        explain(&who);
        who.connect_selected_notify(explain);
        let with_camera = tick(
            &tr("Tell the camera and its settings"),
            camera,
            &tr(
                "Show under each photo what is written here of its camera; empty fields tell nothing",
            ),
        );

        let place_typed = gtk::Entry::new();
        place_typed.set_placeholder_text(Some(&tr("A town")));
        place_typed.set_width_chars(14);
        place_typed.set_tooltip_text(Some(&tr(
            "Type a town and press Enter: your server lists the places of that name",
        )));
        let search = icon_button(
            "system-search-symbolic",
            &tr("Ask your server for the places of that name"),
        );
        let place_names = gtk::StringList::new(&[&tr("No place")]);
        let places = gtk::DropDown::new(Some(place_names.clone()), gtk::Expression::NONE);
        places.set_hexpand(true);
        // The names of places can be long: whole in the list, cut on the button.
        places.set_list_factory(places.factory().as_ref());
        places.set_factory(Some(&cut_when_long()));
        places.set_tooltip_text(Some(&tr("The place shown with the post")));
        let place_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        place_line.append(&place_typed);
        place_line.append(&search);
        place_line.append(&places);
        let place_note = label("", "dim-label");
        place_note.set_visible(false);

        let only_here = tick(
            &tr("Only on {}").replace("{}", &proposal.server),
            false,
            &tr("People on other servers cannot see it, answer it or share it"),
        );
        // A post is in one language: the first of the list is none.
        let language = names_list(
            &text_language_names()[1..],
            &tr("The language of the post: choose another and the texts are written again in it"),
        );
        let place = TEXT_LANGUAGES[1..]
            .iter()
            .position(|code| *code == proposal.language);
        language.set_selected(place.unwrap_or_default() as u32);
        let changed = sender.clone();
        language.connect_selected_notify(move |list| {
            post(
                &changed,
                Message::PostWrittenIn(TEXT_LANGUAGES[1 + list.selected() as usize]),
            );
        });
        let quoted_by = names_list(
            &[
                tr("As set in your account"),
                tr("Everyone"),
                tr("Followers only"),
                tr("Nobody"),
            ],
            &tr("Who can show your post inside one of theirs"),
        );
        let sensitive = tick(
            &tr("Sensitive content"),
            false,
            &tr("Hide the photos behind a warning until people press it"),
        );
        let warning = gtk::Entry::new();
        warning.set_placeholder_text(Some(&tr("Why, if you want to say")));
        warning.set_tooltip_text(Some(&tr("The warning shown over the photos")));
        warning.set_visible(false);
        let allow_comments = tick(
            &tr("Allow comments"),
            true,
            &tr("People can comment on the post"),
        );
        let protect_comments = tick(
            &tr("Protect comments"),
            false,
            &tr("Only the comments you let in are shown. Not for a post to followers only"),
        );
        let older_note = label("", "dim-label");
        older_note.set_visible(false);
        let note = label(&tr("Asking your server what it takes…"), "dim-label");

        let fields = gtk::Box::new(gtk::Orientation::Vertical, 10);
        fields.set_size_request(WIDTH, -1);
        // The line of the text is apart: it can stop the wait the fields are
        // grey for.
        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.set_margin_end(SCROLLBAR_ROOM);
        if proposal.already > 0 {
            content.append(&label(
                &ngettext(
                    "{} of these photos is on Pixelfed already.",
                    "{} of these photos are on Pixelfed already.",
                    proposal.already as u32,
                )
                .replace("{}", &proposal.already.to_string()),
                "warning",
            ));
        }
        fields.append(&as_high_as_its_text(&text));
        let signed = label("", "body");
        fields.append(&signed);
        fields.append(&count);
        fields.append(&several);
        fields.append(&label(&tr("Photos"), "heading"));
        fields.append(&with_camera);
        fields.append(&list);
        fields.append(&label(&tr("Place"), "heading"));
        fields.append(&place_line);
        fields.append(&place_note);
        fields.append(&label(&tr("The post"), "heading"));
        fields.append(&choice(&tr("Who can see it"), &who));
        fields.append(&who_note);
        fields.append(&only_here);
        fields.append(&choice(&tr("Language"), &language));
        fields.append(&choice(&tr("Who can quote it"), &quoted_by));
        let rights = rights::Fields::new(
            proposal.rights,
            &tr(
                "Written in the copies, and at the end of the text, as servers may take it out of the copies.",
            ),
            None,
        );
        fields.append(&rights.root);
        fields.append(&sensitive);
        fields.append(&warning);
        fields.append(&allow_comments);
        fields.append(&protect_comments);
        fields.append(&older_note);
        content.append(&text_line);
        content.append(&fields);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(620)
            .child(&content)
            .build();
        let whole = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let model_line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let waiting = sparkle_spinner(24);
        let model_note = label("", "dim-label");
        model_line.append(&waiting);
        model_note.set_hexpand(true);
        model_line.append(&model_note);
        model_line.set_visible(false);
        whole.append(&model_line);
        whole.append(&scroller);
        // Always in sight: it says why Share is grey.
        whole.append(&note);
        dialog.set_extra_child(Some(&whole));
        dialog.set_prefer_wide_layout(true);
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("share", &tr("Share"));
        dialog.set_response_appearance("share", adw::ResponseAppearance::Suggested);
        dialog.set_response_enabled("share", false);
        dialog.set_close_response("cancel");

        let window = Rc::new(PostWindow {
            dialog,
            list,
            rows: RefCell::default(),
            text,
            hashtags: RefCell::default(),
            hashtags_box: several,
            place_typed,
            found: RefCell::default(),
            places,
            place_names,
            place_note,
            seen_by: who,
            only_here,
            language,
            quoted_by,
            camera: with_camera,
            sensitive,
            warning,
            allow_comments,
            protect_comments,
            older_note,
            count,
            note,
            limits: Cell::new(None),
            fields,
            model_line,
            model_note,
            writer: RefCell::default(),
            waiting,
            undo,
            rewrite,
            can_rewrite: proposal.can_rewrite,
            stop,
            rights,
            signed,
        });
        for photo in proposal.photos {
            window.add(photo, photos > 1);
        }
        window.show_hashtags(&proposal.hashtags);
        let shown = Rc::downgrade(&window);
        let tell = move || {
            if let Some(window) = shown.upgrade() {
                window.tell();
            }
        };
        let changed = tell.clone();
        window.text.buffer().connect_changed(move |_| changed());
        window.rights.connect_changed(tell.clone());
        for tick in [
            &window.camera,
            &window.sensitive,
            &window.allow_comments,
            &window.protect_comments,
        ] {
            let changed = tell.clone();
            tick.connect_toggled(move |_| changed());
        }
        let changed = tell.clone();
        window.warning.connect_changed(move |_| changed());
        let changed = tell.clone();
        window.seen_by.connect_selected_notify(move |_| changed());
        for row in window.rows.borrow().iter() {
            let changed = tell.clone();
            row.described.buffer().connect_changed(move |_| changed());
            for entry in row.camera.entries() {
                let changed = tell.clone();
                entry.connect_changed(move |_| changed());
            }
        }
        window.arrange();
        let look = {
            let (typed, asked) = (window.place_typed.clone(), sender.clone());
            move || {
                let name = typed.text().trim().to_string();
                if !name.is_empty() {
                    post(&asked, Message::FindPostPlace(name));
                }
            }
        };
        let pressed = look.clone();
        search.connect_clicked(move |_| pressed());
        window.place_typed.connect_activate(move |_| look());
        let (shown, answered) = (Rc::downgrade(&window), sender.clone());
        window.dialog.connect_response(None, move |_, response| {
            let post_it = shown
                .upgrade()
                .filter(|_| response == "share")
                .and_then(|window| match window.rights.marks(&answered) {
                    Ok(marks) => Some(Box::new(Post {
                        marks,
                        ..window.asked()
                    })),
                    Err(error) => {
                        post(&answered, Message::NotMarked(error));
                        None
                    }
                });
            post(&answered, Message::PostDecided(post_it));
        });
        window.dialog.present(Some(parent));
        window
    }

    /// Lists a photo, with buttons to change its place among several.
    fn add(self: &Rc<Self>, photo: Proposed, several: bool) {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let picture = gtk::Picture::new();
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_paintable(photo.picture.as_ref());
        // Over a frame of fixed size: it would take its full size.
        let room = gtk::Box::new(gtk::Orientation::Vertical, 0);
        room.set_size_request(PICTURE_WIDTH, PICTURE_WIDTH * 2 / 3);
        let frame = gtk::Overlay::new();
        frame.set_child(Some(&room));
        frame.add_overlay(&picture);
        frame.set_valign(gtk::Align::Start);
        line.append(&frame);
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let title = label(
            &format!("{} — {}", photo.stem, tr("description for blind people")),
            "caption",
        );
        title.add_css_class("dim-label");
        words.append(&title);
        let described = field(
            &photo.described,
            &tr("What the photo shows, read aloud to those who cannot see it"),
        );
        words.append(&as_high_as_its_text(&described));
        let camera = CameraFields::new();
        camera.root.set_margin_top(4);
        words.append(&camera.root);
        line.append(&words);
        if several {
            let moves = gtk::Box::new(gtk::Orientation::Vertical, 2);
            moves.set_valign(gtk::Align::Start);
            for (icon, tooltip, earlier) in [
                ("go-up-symbolic", tr("Show this photo earlier"), true),
                ("go-down-symbolic", tr("Show this photo later"), false),
            ] {
                let button = gtk::Button::from_icon_name(icon);
                button.add_css_class("flat");
                button.set_tooltip_text(Some(&tooltip));
                let (window, moved) = (Rc::downgrade(self), line.clone());
                button.connect_clicked(move |_| {
                    if let Some(window) = window.upgrade() {
                        window.move_line(&moved, earlier);
                    }
                });
                moves.append(&button);
            }
            line.append(&moves);
        }
        self.list.append(&line);
        self.rows.borrow_mut().push(Row {
            folder: photo.folder,
            stem: photo.stem,
            line,
            described,
            caption: photo.described,
            camera,
        });
    }

    fn move_line(&self, line: &gtk::Box, earlier: bool) {
        let mut rows = self.rows.borrow_mut();
        let Some(at) = rows.iter().position(|row| row.line == *line) else {
            return;
        };
        let to = if earlier {
            at.checked_sub(1)
        } else {
            Some(at + 1)
        };
        let Some(to) = to.filter(|to| *to < rows.len()) else {
            return;
        };
        rows.swap(at, to);
        let first = at.min(to);
        self.list
            .reorder_child_after(&rows[first + 1].line, Some(&rows[first].line));
    }

    fn asked(&self) -> Post {
        // What is grey is not asked for. Its own state: all is grey while a
        // model writes.
        let chosen = |tick: &gtk::CheckButton| tick.is_active() && tick.get_sensitive();
        let ticked: Vec<String> = self
            .hashtags
            .borrow()
            .iter()
            .filter(|tick| tick.is_active())
            .filter_map(|tick| tick.label())
            .map(String::from)
            .collect();
        let rights = self.rights.rights();
        Post {
            photos: self
                .rows
                .borrow()
                .iter()
                .map(|row| Shown {
                    folder: row.folder.clone(),
                    stem: row.stem.clone(),
                    described: typed_in(&row.described),
                    camera: chosen(&self.camera).then(|| row.camera.typed()),
                })
                .collect(),
            text: whole_text(&typed_in(&self.text), &ticked, rights.as_ref()),
            language: TEXT_LANGUAGES[1 + self.language.selected() as usize].to_string(),
            seen_by: SEEN_BY[self.seen_by.selected() as usize],
            quoted_by: match self.quoted_by.get_sensitive() {
                true => QUOTED_BY[self.quoted_by.selected() as usize],
                false => QuotedBy::Usual,
            },
            only_here: chosen(&self.only_here),
            place: (self.places.selected() as usize)
                .checked_sub(1)
                .and_then(|at| self.found.borrow().get(at).map(|spot| spot.id)),
            sensitive: chosen(&self.sensitive).then(|| self.warning.text().trim().to_string()),
            comments: match (chosen(&self.allow_comments), chosen(&self.protect_comments)) {
                (false, _) => Comments::Closed,
                (true, true) => Comments::Protected,
                (true, false) => Comments::Open,
            },
            rights,
            marks: None,
            largest: self.rights.largest(),
            quality: self.rights.quality(),
        }
    }

    /// The captions of the photos, each once.
    pub fn captions(&self) -> Vec<String> {
        let mut captions: Vec<String> = Vec::new();
        for row in self.rows.borrow().iter() {
            if !row.caption.is_empty() && !captions.contains(&row.caption) {
                captions.push(row.caption.clone());
            }
        }
        captions
    }

    /// The post is in the language of the captions again.
    pub fn show_captions(&self) {
        for row in self.rows.borrow().iter() {
            write_over(&row.described, &row.caption);
        }
    }

    pub fn show_hashtags(self: &Rc<Self>, hashtags: &[String]) {
        for tick in self.hashtags.take() {
            self.hashtags_box.remove(&tick);
        }
        let ticks: Vec<gtk::CheckButton> = hashtags
            .iter()
            .map(|hashtag| {
                let tick = tick(
                    hashtag,
                    true,
                    &tr("Add this hashtag at the end of the text"),
                );
                let shown = Rc::downgrade(self);
                tick.connect_toggled(move |_| {
                    if let Some(window) = shown.upgrade() {
                        window.tell();
                    }
                });
                self.hashtags_box.append(&tick);
                tick
            })
            .collect();
        self.hashtags_box.set_visible(!ticks.is_empty());
        self.hashtags.replace(ticks);
        self.tell();
    }

    /// What took a photo, once its files were read.
    pub fn show_camera(&self, folder: &str, stem: &str, camera: &Camera) {
        for row in self.rows.borrow().iter() {
            if row.folder == folder && row.stem == stem {
                row.camera.show(camera);
            }
        }
    }

    /// The place the photos were taken at, while the server looks for it.
    pub fn propose_place(&self, name: &str) {
        self.place_typed.set_text(name);
    }

    /// The places the server found. One is chosen at once: that of the
    /// photos when it leaves no doubt, or the first the user asked for.
    pub fn show_places(&self, found: Result<Vec<Spot>, String>, taken_at: Option<&PlaceName>) {
        let (found, said) = match found {
            Ok(found) if found.is_empty() => {
                (found, tr("Your server knows no place of that name."))
            }
            Ok(found) => (found, String::new()),
            Err(error) => (
                Vec::new(),
                tr("Your server did not find places: {}").replace("{}", &error),
            ),
        };
        let chosen = match taken_at {
            Some(taken_at) => same_place(&found, taken_at),
            None => (!found.is_empty()).then_some(0),
        };
        let none = tr("No place");
        let names: Vec<String> = found.iter().map(Spot::label).collect();
        let names: Vec<&str> = std::iter::once(none.as_str())
            .chain(names.iter().map(String::as_str))
            .collect();
        self.place_names
            .splice(0, self.place_names.n_items(), &names);
        self.places
            .set_selected(chosen.map_or(0, |at| at as u32 + 1));
        let said = match chosen {
            None if !found.is_empty() => tr("Several places have that name: choose one."),
            _ => said,
        };
        self.place_note.set_text(&said);
        self.place_note.set_visible(!said.is_empty());
        self.found.replace(found);
    }

    /// Greys what has no meaning with the other choices, or on this server.
    fn arrange(&self) {
        let says = self.limits.get().map_or(Says::All, |limits| limits.says);
        let recent = says != Says::Little;
        let public = SEEN_BY[self.seen_by.selected() as usize] != SeenBy::Followers;
        self.only_here.set_sensitive(recent);
        self.quoted_by.set_sensitive(recent && public);
        self.protect_comments
            .set_sensitive(recent && public && self.allow_comments.is_active());
        self.camera.set_sensitive(says == Says::All);
        self.warning.set_visible(self.sensitive.is_active());
        for row in self.rows.borrow().iter() {
            row.camera
                .root
                .set_visible(says == Says::All && self.camera.is_active());
        }
        self.older_note.set_text(&match says {
            Says::Little => tr("Your server is an older one: it cannot do what is grey here."),
            Says::NoCamera => tr("Your server does not show cameras."),
            Says::All => String::new(),
        });
        self.older_note.set_visible(says != Says::All);
    }

    /// Nothing is typed nor sent until the model is done: it would write
    /// over what is typed.
    pub fn wait_for_model(&self, name: &str) {
        self.writer.replace(name.to_string());
        self.fields.set_sensitive(false);
        self.model_note
            .set_text(&tr("{model} writes the texts…").replace("{model}", name));
        self.model_note.remove_css_class("warning");
        self.waiting.set_visible(true);
        self.undo.set_sensitive(false);
        self.rewrite.set_sensitive(false);
        self.stop.set_sensitive(true);
        self.model_line.set_visible(true);
        self.tell();
    }

    pub fn show_written(&self, written: Result<PostTexts, String>) {
        match written {
            Ok(written) => {
                write_over(&self.text, &written.text);
                for row in self.rows.borrow().iter() {
                    if let Some(translated) = written.translated.get(&row.caption) {
                        write_over(&row.described, translated);
                    }
                }
                self.model_note.set_text(
                    &tr("Written by {model}: read the texts before you share.")
                        .replace("{model}", &self.writer.borrow()),
                );
            }
            Err(error) => {
                self.model_note.set_text(
                    &tr("{model} wrote nothing, the texts are as they were: {}")
                        .replace("{model}", &self.writer.borrow())
                        .replace("{}", &error),
                );
                self.model_note.add_css_class("warning");
            }
        }
        self.stop_waiting();
    }

    /// The user would not wait: the texts stay.
    pub fn show_stopped(&self) {
        self.model_note
            .set_text(&tr("Stopped: the texts are as they were."));
        self.stop_waiting();
    }

    fn stop_waiting(&self) {
        self.waiting.set_visible(false);
        self.undo.set_sensitive(self.text.buffer().can_undo());
        self.rewrite
            .set_sensitive(self.can_rewrite || self.text.buffer().can_redo());
        self.stop.set_sensitive(false);
        self.model_line.set_visible(true);
        self.fields.set_sensitive(true);
        self.tell();
    }

    /// What the server takes, once it answered: nothing goes before.
    pub fn show_limits(&self, limits: Result<Limits, String>) {
        match limits {
            Ok(limits) => {
                self.limits.set(Some(limits));
                self.tell();
            }
            Err(error) => {
                self.note.set_text(&error);
                self.note.add_css_class("error");
            }
        }
    }

    fn tell(&self) {
        self.arrange();
        let signed = self.rights.rights().map(|rights| rights.line());
        self.signed.set_visible(signed.is_some());
        self.signed.set_text(&signed.unwrap_or_default());
        let Some(limits) = self.limits.get() else {
            return;
        };
        let asked = self.asked();
        self.count.set_text(
            &tr("{} letters of {most}")
                .replace("{}", &asked.text.chars().count().to_string())
                .replace("{most}", &limits.letters.to_string()),
        );
        self.count.set_visible(true);
        let why = too_much(&asked, &limits)
            .as_ref()
            .map(told)
            .or_else(|| self.rights.why_not());
        self.note.set_text(why.as_deref().unwrap_or_default());
        self.note.set_visible(why.is_some());
        if why.is_some() {
            self.note.add_css_class("error");
        } else {
            self.note.remove_css_class("error");
        }
        self.dialog
            .set_response_enabled("share", why.is_none() && self.fields.is_sensitive());
    }
}

/// The place of who sees a post in the list the window shows.
pub fn place_of(seen_by: SeenBy) -> usize {
    SEEN_BY
        .iter()
        .position(|listed| *listed == seen_by)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hashtags_ticked_follow_the_text() {
        let tags = ["#sushi".to_string(), "#BlackAndWhite".to_string()];
        assert_eq!(
            whole_text("Lunch \n", &tags, None),
            "Lunch\n\n#sushi #BlackAndWhite"
        );
        assert_eq!(whole_text("", &tags[..1], None), "#sushi");
        let rights = Rights {
            licence: rangee_core::rights::Licence::By,
            author: "Ada".to_string(),
        };
        assert_eq!(
            whole_text("Lunch", &[], Some(&rights)),
            "Lunch\n\n© Ada, CC BY 4.0"
        );
    }

    #[test]
    fn why_a_post_cannot_go_is_told_with_the_limit_of_the_server() {
        assert_eq!(
            told(&TooMuch::Photos(4)),
            "Your server takes 4 photos in a post: select fewer."
        );
        assert_eq!(
            told(&TooMuch::Described("DSCF1".to_string(), 1000)),
            "The description of DSCF1 is too long: your server takes 1000 letters."
        );
    }
}
