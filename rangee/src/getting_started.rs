//! The steps that help a new user begin: what rangée does, what can be
//! installed and downloaded, the first library, then what to do with its photos.

use std::cell::Cell;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;

use crate::account_window::Then;
use crate::button_face::dress_in_full;
use crate::detailed_map;
use crate::message::{Message, post};
use crate::ollama_steps::OllamaSteps;
use crate::place::Place;
use crate::window::left_label;

/// What a button does: its icon, its words, why it would be pressed, and
/// what it asks.
type Action = (&'static str, String, String, fn() -> Message);

pub struct GettingStarted {
    pub root: gtk::Box,
    steps: gtk::Stack,
    at: Cell<u32>,
    /// Which step this is, and of how many.
    told: gtk::Label,
    back: gtk::Button,
    next: gtk::Button,
    finish: gtk::Button,
    pub llm: OllamaSteps,
    pub map: detailed_map::Choice,
    /// Which library receives the photos, once there is one.
    library: gtk::Label,
    import: gtk::Button,
}

/// A step: a drawing, a title, and lines one under the other.
fn step(steps: &gtk::Stack, icon: &str, title: &str, lines: &[String]) -> gtk::Box {
    let step = gtk::Box::new(gtk::Orientation::Vertical, 14);
    step.set_valign(gtk::Align::Center);
    let drawing = gtk::Image::from_icon_name(icon);
    drawing.set_pixel_size(64);
    drawing.set_halign(gtk::Align::Start);
    drawing.add_css_class("accent");
    step.append(&drawing);
    step.append(&left_label(title, Some("title-1")));
    for line in lines {
        step.append(&left_label(line, None));
    }
    steps.add_child(&step);
    step
}

fn button(sender: &Sender<Message>, (icon, words, why, message): Action) -> gtk::Button {
    let button = gtk::Button::new();
    dress_in_full(&button, icon, &words);
    button.set_tooltip_text(Some(&why));
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    button
}

fn line_of(buttons: &[&gtk::Button]) -> gtk::FlowBox {
    let line = gtk::FlowBox::new();
    line.set_selection_mode(gtk::SelectionMode::None);
    line.set_halign(gtk::Align::Start);
    line.set_column_spacing(12);
    line.set_row_spacing(12);
    line.set_max_children_per_line(buttons.len() as u32);
    for button in buttons {
        // As wide as its words, even under a wider one.
        button.set_halign(gtk::Align::Start);
        line.append(*button);
    }
    line
}

impl GettingStarted {
    pub fn new(sender: &Sender<Message>) -> GettingStarted {
        let steps = gtk::Stack::new();
        steps.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
        // A short step has no bar to scroll because another one is long.
        steps.set_vhomogeneous(false);
        steps.set_vexpand(true);

        step(
            &steps,
            "rangee-tip-symbolic",
            &tr("Welcome to rangée"),
            &[
                tr("rangée imports your photos, sorts them, shares them and backs them up."),
                tr(
                    "All of it runs on your computer. There is no account to create, and no server to install. Nothing leaves your computer unless you ask for it.",
                ),
                tr(
                    "The next steps help you begin. You can skip any of them, and come back later: “Getting started” is in the main menu and on the home page.",
                ),
            ],
        );

        let llm = OllamaSteps::new(sender);
        step(
            &steps,
            "rangee-edit-symbolic",
            &tr("Ollama, to write for you"),
            &[
                tr("rangée can write titles, captions, keywords and posts. For this it asks an LLM, a program that reads and writes, run by Ollama. Both are free and work on your computer: your photos are not sent anywhere."),
                tr("You can do without: importing, sorting, finding faces, backing up and sharing all work without an LLM."),
            ],
        )
        .append(&llm.ollama);
        step(
            &steps,
            "rangee-sparkle-full-symbolic",
            &tr("Choose a model"),
            &[
                tr("A model is what Ollama runs. One is enough, and you can change your mind later. The more mistakes a model makes, the more you have to correct."),
            ],
        )
        .append(&llm.models);

        let map = detailed_map::Choice::new(sender);
        step(
            &steps,
            "mark-location-symbolic",
            &tr("A more detailed map"),
            &[
                tr("rangée shows on a map where your photos were taken. A rough map is already there. A detailed one, with more towns and roads, is a download of about 65 MB."),
                tr("Many cameras do not write where a photo was taken. If yours does not, skip this step."),
            ],
        )
        .append(&line_of(&[&map.button]));

        let music = button(
            sender,
            (
                "folder-download-symbolic",
                tr("Choose the music…"),
                tr(
                    "A slideshow is livelier with music. Nothing is downloaded before you accept the licences",
                ),
                || Message::ShowMusic,
            ),
        );
        step(
            &steps,
            "folder-music-symbolic",
            &tr("Music for your slideshows"),
            &[
                tr("rangée turns your photos into slideshows. They can play music, which you download once."),
                tr("Without it, slideshows are silent, and work just as well."),
            ],
        )
        .append(&line_of(&[&music]));

        let start = button(
            sender,
            (
                "drive-harddisk-symbolic",
                tr("Start a new library…"),
                tr("To begin: choose an empty folder, on the disk where you want your photos"),
                || Message::StartDrive,
            ),
        );
        let open = button(
            sender,
            (
                "rangee-choose-drive-symbolic",
                tr("Open a library…"),
                tr(
                    "If you already have a library of rangée, on a disk or made on another computer",
                ),
                || Message::ChooseDrive,
            ),
        );
        let import = button(
            sender,
            (
                "rangee-import-card-symbolic",
                tr("Import photos"),
                tr("To fill your library: from a card, a phone, a camera or a folder"),
                || Message::Go(Place::Import),
            ),
        );
        let library = left_label("", Some("heading"));
        let first = step(
            &steps,
            "rangee-import-card-symbolic",
            &tr("Your library"),
            &[
                tr(
                    "A library is a folder that holds your photos. They stay ordinary files: any other program can open them.",
                ),
                tr(
                    "First, start a library in an empty folder. Then import your photos into it. rangée reads each copied file again, to be sure that it is whole.",
                ),
            ],
        );
        first.append(&library);
        first.append(&line_of(&[&start, &open, &import]));

        step(
            &steps,
            "rangee-sparkle-full-symbolic",
            &tr("Then let rangée work"),
            &[
                tr("After an import, rangée looks at your photos by itself:"),
                tr("• it measures their quality, and groups those that look alike"),
                tr("• it finds the faces: you only have to name them"),
                tr(
                    "It can also read the text in your photos, and write titles, captions and keywords. This takes longer: tick it on the Import page if you want it.",
                ),
                tr(
                    "Meanwhile, you can look at your photos, sort them and share them. The Tasks, at the bottom left, tell what is going on.",
                ),
            ],
        );

        let copy = button(
            sender,
            (
                "edit-copy-symbolic",
                tr("Make a synced copy…"),
                tr("If your disk breaks, this copy takes its place at once"),
                || Message::MakeCopy,
            ),
        );
        let online = button(
            sender,
            (
                "rangee-online-backup-symbolic",
                tr("Add an online backup…"),
                tr("If your home is flooded or burgled, your photos are still somewhere else"),
                || Message::AddBackup,
            ),
        );
        step(
            &steps,
            "rangee-backup-done-symbolic",
            &tr("Never lose a photo"),
            &[
                tr("Disks break, and computers get stolen. The 3-2-1 rule protects you: 3 copies of your photos, on 2 different disks, with 1 of them away from home."),
                tr("• your library is the first copy"),
                tr("• a synced copy, on another disk or a NAS, is the second"),
                tr("• an online backup, on your S3 or FTP storage, is the third. It is encrypted: nobody else can see your photos"),
                tr("The home page tells how many of your albums follow the rule."),
            ],
        )
        .append(&line_of(&[&copy, &online]));

        let account = button(
            sender,
            (
                "list-add-symbolic",
                tr("Add an account…"),
                tr(
                    "To share where you already are: rangée then sends the photos you choose, and only those",
                ),
                || Message::AddAccount(Then::Nothing),
            ),
        );
        step(
            &steps,
            "emblem-shared-symbolic",
            &tr("Share, if you want"),
            &[
                tr("Nothing is ever shared unless you ask. When you want to, select photos and press “Share”:"),
                tr("• on Immich or Pixelfed"),
                tr("• as a web page on your own S3 or FTP storage, for anyone with the link"),
                tr("That is all. Enjoy your photos!"),
            ],
        )
        .append(&line_of(&[&account]));

        let moving = |icon: &str, words: &str, why: &str| {
            let button = gtk::Button::new();
            dress_in_full(&button, icon, words);
            button.set_tooltip_text(Some(why));
            button
        };
        let back = moving(
            "go-previous-symbolic",
            &tr("Previous step"),
            &tr("To read a step again, or to change your mind"),
        );
        let next = moving(
            "go-next-symbolic",
            &tr("Next step"),
            &tr("Go on, whether you did this step or not. What is downloading goes on too"),
        );
        next.add_css_class("suggested-action");
        let finish = moving(
            "go-home-symbolic",
            &tr("Go to the home page"),
            &tr("Your libraries, copies and backups are there"),
        );
        finish.add_css_class("suggested-action");
        let told = left_label("", Some("dim-label"));
        told.set_hexpand(true);
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        foot.append(&told);
        foot.append(&back);
        foot.append(&next);
        foot.append(&finish);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_top(24);
        content.set_margin_bottom(24);
        content.set_margin_start(24);
        content.set_margin_end(24);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_overlay_scrolling(false);
        scroll.set_vexpand(true);
        scroll.set_child(Some(&steps));
        content.append(&scroll);
        content.append(&foot);
        let narrow = adw::Clamp::new();
        narrow.set_maximum_size(760);
        narrow.set_child(Some(&content));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&narrow);

        for (button, way) in [(&back, -1), (&next, 1)] {
            let sender = sender.clone();
            button.connect_clicked(move |_| post(&sender, Message::MoveGettingStarted(way)));
        }
        let home = sender.clone();
        finish.connect_clicked(move |_| post(&home, Message::Go(Place::Home)));
        let shown = GettingStarted {
            root,
            steps,
            at: Cell::new(0),
            told,
            back,
            next,
            finish,
            llm,
            map,
            library,
            import,
        };
        shown.move_by(0);
        shown
    }

    /// Goes that many steps further, or back.
    pub fn move_by(&self, way: i32) {
        let pages = self.steps.pages();
        let last = pages.n_items() - 1;
        let at = self.at.get().saturating_add_signed(way).min(last);
        self.at.set(at);
        pages.select_item(at, true);
        let told = tr("Step {} of {}");
        let told = told.replacen("{}", &(at + 1).to_string(), 1);
        self.told
            .set_text(&told.replacen("{}", &(last + 1).to_string(), 1));
        self.back.set_visible(at > 0);
        self.next.set_visible(at < last);
        self.finish.set_visible(at == last);
    }

    /// Tells which library receives the photos.
    pub fn show_library(&self, name: Option<&str>) {
        self.import.set_sensitive(name.is_some());
        self.library.set_visible(name.is_some());
        if let Some(name) = name {
            let told = tr("Your library is there: photos go to “{}”. You can import them now.");
            self.library.set_text(&told.replacen("{}", name, 1));
        }
    }
}
