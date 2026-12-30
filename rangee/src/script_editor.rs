//! The window where a script is written: all that can be written in it on
//! the left, the script, and what it would do under it.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gdk, gio, glib};
use rangee_core::library_db::PhotoRow;
use rangee_core::script::{Header, line_of};
use sourceview5::prelude::*;

use crate::button_face::{dress, tooltip_with_key};
use crate::message::{Message, post};
use crate::script_tree::{Entry, Word, tree};
use crate::scripts::{asked_words, changes_list, told};
use crate::tasks::{Proposal, Text, try_script};
use crate::window::{block_spinner, close_on_escape};

const TREE_WIDTH: i32 = 330;
/// The lines a script printed that are shown: a longer list is not read.
const MOST_PRINTED: usize = 200;
/// Long enough for a change to have been drawn.
const ONE_FRAME: Duration = Duration::from_millis(50);

/// What a script is tried on.
pub struct Trial {
    pub root: PathBuf,
    pub photos: Vec<PhotoRow>,
    /// Whether the script may ask for other programs.
    pub programs: bool,
    /// The language of the names of places.
    pub language: String,
}

pub struct Editor {
    window: adw::Window,
    /// The name of its file, by which the script is known.
    pub file: String,
    path: PathBuf,
    title: adw::WindowTitle,
    buffer: sourceview5::Buffer,
    view: sourceview5::View,
    save: gtk::Button,
    try_it: gtk::Button,
    stop: gtk::Button,
    result: gtk::Box,
    /// Shows the mistake of the last try beside its line.
    mistakes: sourceview5::AnnotationProvider,
    /// The text of the file when it was last read or written here.
    kept: RefCell<String>,
    /// Stops the try that runs.
    trying: RefCell<Option<Arc<AtomicBool>>>,
    /// Whether the user agreed to close it.
    closing: Cell<bool>,
    sender: Sender<Message>,
}

fn read(path: &std::path::Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| told(path, error))
}

impl Editor {
    pub fn open(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        path: PathBuf,
    ) -> Result<Rc<Editor>, String> {
        let text = read(&path)?;
        let file = path.file_name().unwrap_or_default();
        let file = file.to_string_lossy().into_owned();

        let buffer = sourceview5::Buffer::new(None);
        let lua = sourceview5::LanguageManager::default().language("lua");
        buffer.set_language(lua.as_ref());
        let view = sourceview5::View::with_buffer(&buffer);
        view.set_monospace(true);
        view.set_show_line_numbers(true);
        view.set_highlight_current_line(true);
        view.set_auto_indent(true);
        view.set_insert_spaces_instead_of_tabs(true);
        view.set_tab_width(4);
        view.set_smart_backspace(true);
        view.set_top_margin(6);
        view.set_bottom_margin(6);
        view.set_left_margin(6);
        let mistakes = sourceview5::AnnotationProvider::new();
        view.annotations().add_provider(&mistakes);

        let save = gtk::Button::new();
        dress(&save, "document-save-symbolic", &tr("Save"));
        save.set_tooltip_text(Some(&tooltip_with_key(
            &tr("Save the script. It changes no photo"),
            "<Control>s",
        )));
        let try_it = gtk::Button::new();
        dress(&try_it, "media-playback-start-symbolic", &tr("Try"));
        try_it.set_tooltip_text(Some(&tooltip_with_key(
            &tr(
                "List what the script would change on the photos selected in rangée. Nothing is written, and no other program is run",
            ),
            "<Control>Return",
        )));
        let stop = gtk::Button::new();
        dress(&stop, "media-playback-stop-symbolic", &tr("Stop"));
        stop.set_tooltip_text(Some(&tr("Stop this try")));
        stop.set_visible(false);
        let elsewhere = gtk::Button::new();
        dress(
            &elsewhere,
            "document-open-symbolic",
            &tr("Open in another editor"),
        );
        elsewhere.set_tooltip_text(Some(&tr(
            "Save the script, then open it in the text editor of your computer",
        )));

        let title = adw::WindowTitle::new("", &file);
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));
        header.pack_start(&try_it);
        header.pack_start(&stop);
        header.pack_start(&save);
        header.pack_end(&elsewhere);

        let result = gtk::Box::new(gtk::Orientation::Vertical, 8);
        result.set_margin_top(10);
        result.set_margin_bottom(10);
        result.set_margin_start(12);
        // The scrollbar is never over the words.
        result.set_margin_end(20);
        let script = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (tools, field) = tools(&buffer, &view);
        script.append(&tools);
        script.append(&scrolled(&view));
        let halves = gtk::Paned::new(gtk::Orientation::Vertical);
        halves.set_start_child(Some(&script));
        halves.set_end_child(Some(&scrolled(&result)));
        halves.set_position(440);
        halves.set_shrink_start_child(false);
        halves.set_shrink_end_child(false);

        let sides = gtk::Paned::new(gtk::Orientation::Horizontal);
        let window = adw::Window::builder()
            // Above the window of rangée, where photos are selected
            // meanwhile, as the documentation is.
            .transient_for(parent)
            .destroy_with_parent(true)
            .default_width(1080)
            .default_height(740)
            .build();
        let editor = Rc::new(Editor {
            window,
            file,
            path,
            title,
            buffer,
            view,
            save,
            try_it,
            stop,
            result,
            mistakes,
            kept: RefCell::default(),
            trying: RefCell::default(),
            closing: Cell::default(),
            sender: sender.clone(),
        });
        sides.set_start_child(Some(&editor.words()));
        sides.set_end_child(Some(&halves));
        sides.set_position(TREE_WIDTH);
        sides.set_resize_start_child(false);
        sides.set_shrink_start_child(false);
        sides.set_shrink_end_child(false);
        let whole = adw::ToolbarView::new();
        whole.add_top_bar(&header);
        whole.set_content(Some(&sides));
        editor.window.set_content(Some(&whole));

        editor.fill(&text);
        editor.follow_theme();
        editor.say(&tr(
            "Select photos in rangée, then press “Try”: what the script would change is listed here, and nothing is written.",
        ));
        editor.listen(&elsewhere, &field);
        editor.view.grab_focus();
        Ok(editor)
    }

    fn listen(self: &Rc<Self>, elsewhere: &gtk::Button, field: &gtk::SearchEntry) {
        let on = |act: fn(&Rc<Editor>)| {
            let of = Rc::downgrade(self);
            move || {
                if let Some(editor) = of.upgrade() {
                    act(&editor);
                }
            }
        };
        let saves = |editor: &Rc<Editor>| {
            let editor = editor.clone();
            glib::spawn_future_local(async move { editor.save().await });
        };
        let tries = |editor: &Rc<Editor>| {
            if editor.trying.borrow().is_none() {
                post(&editor.sender, Message::TryScript(editor.file.clone()));
            }
        };
        let act = on(saves);
        self.save.connect_clicked(move |_| act());
        let act = on(tries);
        self.try_it.connect_clicked(move |_| act());
        let act = on(|editor| editor.stop_trying());
        self.stop.connect_clicked(move |_| act());
        let act = on(|editor| {
            let editor = editor.clone();
            glib::spawn_future_local(async move {
                if editor.save().await {
                    let file = editor.file.clone();
                    post(&editor.sender, Message::OpenScriptElsewhere(file));
                }
            });
        });
        elsewhere.connect_clicked(move |_| act());
        let act = on(|editor| editor.show_title());
        self.buffer.connect_modified_changed(move |_| act());
        // What was said of a line may not hold any more.
        let mistakes = self.mistakes.clone();
        self.buffer.connect_changed(move |_| mistakes.remove_all());
        let act = on(|editor| {
            if editor.window.is_active() {
                editor.read_again();
            }
        });
        self.window.connect_is_active_notify(move |_| act());

        let field = field.downgrade();
        let finds = move || {
            if let Some(field) = field.upgrade() {
                field.grab_focus();
            }
        };
        let keys = gtk::ShortcutController::new();
        // Before the text, where Ctrl+Enter begins a line.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        type Act = Box<dyn Fn()>;
        let acts: [(&str, Act); 4] = [
            ("<Control>s", Box::new(on(saves))),
            ("<Control>Return", Box::new(on(tries))),
            ("<Control>KP_Enter", Box::new(on(tries))),
            ("<Control>f", Box::new(finds)),
        ];
        for (key, act) in acts {
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(key),
                Some(gtk::CallbackAction::new(move |_, _| {
                    act();
                    glib::Propagation::Stop
                })),
            ));
        }
        self.window.add_controller(keys);
        close_on_escape(self.window.upcast_ref());
        let of = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(editor) = of.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if editor.is_changed() && !editor.closing.get() {
                editor.close(None);
                return glib::Propagation::Stop;
            }
            editor.stop_trying();
            post(&editor.sender, Message::EditorClosed(editor.file.clone()));
            glib::Propagation::Proceed
        });
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn is_changed(&self) -> bool {
        self.buffer.is_modified()
    }

    fn text(&self) -> String {
        let (start, end) = self.buffer.bounds();
        self.buffer.text(&start, &end, true).to_string()
    }

    /// Shows a text that is the one of the file.
    fn fill(&self, text: &str) {
        self.buffer.begin_irreversible_action();
        self.buffer.set_text(text);
        self.buffer.end_irreversible_action();
        self.buffer.place_cursor(&self.buffer.start_iter());
        self.is_kept(text);
    }

    fn is_kept(&self, text: &str) {
        self.kept.replace(text.to_string());
        self.buffer.set_modified(false);
        self.show_title();
    }

    fn show_title(&self) {
        let name = Header::of(&self.kept.borrow(), &self.file).name;
        let changed = self.is_changed();
        self.title.set_title(&match changed {
            true => format!("• {name}"),
            false => name.clone(),
        });
        self.window.set_title(Some(&name));
        self.save.set_sensitive(changed);
    }

    /// Takes what another editor wrote in the file, unless changes made
    /// here would be lost: saving asks about these.
    fn read_again(&self) {
        if !self.is_changed()
            && let Ok(text) = fs::read_to_string(&self.path)
            && text != *self.kept.borrow()
        {
            self.fill(&text);
        }
    }

    /// Writes the script, and gives whether its file holds it now.
    async fn save(&self) -> bool {
        if !self.is_changed() {
            return true;
        }
        let text = self.text();
        match fs::read_to_string(&self.path) {
            Ok(there) if there != *self.kept.borrow() && there != text => {
                let dialog = adw::AlertDialog::new(
                    Some(&tr("Another program changed this script")),
                    Some(&tr(
                        "Its file is no longer as it was when you began. Saving replaces it by what is written here.",
                    )),
                );
                dialog.add_response("cancel", &tr("Cancel"));
                dialog.add_response("replace", &tr("Replace"));
                dialog.set_close_response("cancel");
                if dialog.choose_future(Some(&self.window)).await != "replace" {
                    return false;
                }
            }
            Err(error) if error.kind() != ErrorKind::NotFound => {
                self.say(&told(&self.path, error));
                return false;
            }
            _ => {}
        }
        if let Err(error) = fs::write(&self.path, &text) {
            self.say(&told(&self.path, error));
            return false;
        }
        // Something may have been typed while the question was asked.
        let typed = self.text() != text;
        self.is_kept(&text);
        self.buffer.set_modified(typed);
        post(&self.sender, Message::ReadScripts);
        true
    }

    /// Closes the window, asking first about changes that are not saved.
    /// `then` is posted once it is closed.
    pub fn close(self: &Rc<Self>, then: Option<Message>) {
        self.present();
        // The question is asked already.
        if self.window.visible_dialog().is_some() {
            return;
        }
        let editor = self.clone();
        glib::spawn_future_local(async move {
            if editor.is_changed() {
                let name = Header::of(&editor.kept.borrow(), &editor.file).name;
                let dialog = adw::AlertDialog::new(
                    Some(&tr("Save the changes of “{}”?").replace("{}", &name)),
                    Some(&tr("What you changed is lost if you do not save it.")),
                );
                dialog.add_response("cancel", &tr("Cancel"));
                dialog.add_response("lose", &tr("Do not save"));
                dialog.add_response("save", &tr("Save"));
                dialog.set_close_response("cancel");
                let goes = match dialog.choose_future(Some(&editor.window)).await.as_str() {
                    "save" => editor.save().await,
                    "lose" => true,
                    _ => false,
                };
                if !goes {
                    return;
                }
            }
            editor.closing.set(true);
            editor.window.close();
            if let Some(then) = then {
                post(&editor.sender, then);
            }
        });
    }

    fn follow_theme(&self) {
        let themes = adw::StyleManager::default();
        let buffer = self.buffer.downgrade();
        let colour = move |themes: &adw::StyleManager| {
            let name = match themes.is_dark() {
                true => "Adwaita-dark",
                false => "Adwaita",
            };
            if let Some(buffer) = buffer.upgrade() {
                let schemes = sourceview5::StyleSchemeManager::default();
                buffer.set_style_scheme(schemes.scheme(name).as_ref());
            }
        };
        colour(&themes);
        let watched = themes.connect_dark_notify(colour);
        let watched = RefCell::new(Some(watched));
        self.window.connect_destroy(move |_| {
            if let Some(watched) = watched.take() {
                themes.disconnect(watched);
            }
        });
    }

    /// The tree of what can be written, and under it what the chosen word
    /// does.
    fn words(self: &Rc<Self>) -> gtk::Box {
        let boxed = |entries: Vec<Entry>| -> gio::ListStore {
            entries.into_iter().map(glib::BoxedAnyObject::new).collect()
        };
        let model = gtk::TreeListModel::new(boxed(tree()), false, false, move |item| {
            let entry = item.downcast_ref::<glib::BoxedAnyObject>()?;
            // Asked more than once for the same group.
            match &*entry.borrow::<Entry>() {
                Entry::Group { under, .. } => Some(boxed(under.clone()).upcast()),
                Entry::Word(_) => None,
            }
        });
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            let line = gtk::TreeExpander::new();
            let name = gtk::Label::new(None);
            name.set_xalign(0.0);
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            line.set_child(Some(&name));
            let item = item.downcast_ref::<gtk::ListItem>().expect("a list item");
            item.set_child(Some(&line));
        });
        factory.connect_bind(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().expect("a list item");
            let line = item.child().and_downcast::<gtk::TreeExpander>();
            let row = item.item().and_downcast::<gtk::TreeListRow>();
            let (Some(line), Some(row)) = (line, row) else {
                return;
            };
            line.set_list_row(Some(&row));
            let name = line.child().and_downcast::<gtk::Label>();
            let entry = row.item().and_downcast::<glib::BoxedAnyObject>();
            if let (Some(name), Some(entry)) = (name, entry) {
                match &*entry.borrow::<Entry>() {
                    Entry::Group { title, .. } => {
                        name.set_text(title);
                        name.remove_css_class("monospace");
                    }
                    Entry::Word(word) => {
                        name.set_text(word.name);
                        name.add_css_class("monospace");
                    }
                }
            }
        });
        let chosen = gtk::SingleSelection::new(Some(model.clone()));
        chosen.set_autoselect(false);
        chosen.set_can_unselect(true);
        let list = gtk::ListView::new(Some(chosen.clone()), Some(factory));
        list.add_css_class("navigation-sidebar");
        list.set_tooltip_text(Some(&tr(
            "A click explains a word, a double click writes it in the script",
        )));
        // The photo first: what it gives is what a script is about.
        if let Some(photo) = model.row(0) {
            photo.set_expanded(true);
        }

        let about = gtk::Label::new(Some(&tr(
            "All that a script can use. A click on a word explains it, a double click writes it in the script.",
        )));
        about.set_xalign(0.0);
        about.set_yalign(0.0);
        about.set_wrap(true);
        about.set_margin_top(10);
        about.set_margin_bottom(10);
        about.set_margin_start(12);
        about.set_margin_end(20);
        let explained = scrolled(&about);
        let explanation = explained.clone();
        explained.set_vexpand(false);
        explained.set_min_content_height(200);
        chosen.connect_selected_item_notify(move |chosen| {
            if let Some(word) = chosen.selected_item().and_then(|row| word_of(&row)) {
                about.set_markup(&format!(
                    "{}\n\n<tt>{}</tt>",
                    glib::markup_escape_text(&word.about),
                    glib::markup_escape_text(word.example)
                ));
                draw_again(&explanation);
            }
        });
        let of = Rc::downgrade(self);
        list.connect_activate(move |_, at| {
            let row = model.item(at);
            let Some(row) = row.and_downcast_ref::<gtk::TreeListRow>() else {
                return;
            };
            match (word_of(row.upcast_ref()), of.upgrade()) {
                (Some(word), Some(editor)) => {
                    editor.write(word.writes);
                    // The list takes the keyboard at the end of the click.
                    glib::idle_add_local_once(move || {
                        editor.view.grab_focus();
                    });
                }
                _ => row.set_expanded(!row.is_expanded()),
            }
        });

        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.append(&scrolled(&list));
        side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        side.append(&explained);
        side
    }

    /// Writes this where the cursor is, in one step to undo, each line as
    /// far from the edge as the first.
    fn write(&self, words: &str) {
        let buffer = &self.buffer;
        buffer.begin_user_action();
        buffer.delete_selection(true, true);
        let cursor = buffer.iter_at_mark(&buffer.get_insert());
        let mut start = cursor;
        start.set_line_offset(0);
        let before = buffer.text(&start, &cursor, true);
        let edge: String = before.chars().take_while(|one| *one == ' ').collect();
        buffer.insert_at_cursor(&words.replace('\n', &format!("\n{edge}")));
        buffer.end_user_action();
        self.view.scroll_mark_onscreen(&buffer.get_insert());
    }

    fn stop_trying(&self) {
        if let Some(trying) = &*self.trying.borrow() {
            trying.store(true, Ordering::Relaxed);
        }
    }

    /// Runs the script as it is written now, which changes nothing, and
    /// shows what it would do.
    pub fn try_on(self: &Rc<Self>, on: Trial) {
        let cancel: Arc<AtomicBool> = Arc::default();
        self.trying.replace(Some(cancel.clone()));
        // Else the button hidden hands the keyboard to the one that follows.
        self.view.grab_focus();
        self.try_it.set_visible(false);
        self.stop.set_visible(true);
        self.mistakes.remove_all();
        self.empty_result();
        self.result.append(&block_spinner(24));
        let (text, file) = (self.text(), self.file.clone());
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let ran = gio::spawn_blocking(move || {
                let script = Text {
                    called: &file,
                    text: &text,
                    programs: on.programs,
                };
                let ran = try_script(&on.root, &script, on.photos, &on.language, &cancel);
                (ran, text)
            })
            .await;
            editor.trying.replace(None);
            editor.view.grab_focus();
            editor.stop.set_visible(false);
            editor.try_it.set_visible(true);
            match ran {
                Ok((Ok(Some((proposal, printed))), _)) => editor.show(&proposal, &printed),
                Ok((Ok(None), _)) => editor.say(&tr("Stopped")),
                Ok((Err(error), tried)) => {
                    // The line is no longer the same once more was typed.
                    let same = tried == editor.text();
                    editor.show_mistake(&error, same);
                }
                Err(_) => editor.say(&tr("The script could not be tried")),
            }
        });
    }

    fn empty_result(&self) {
        while let Some(child) = self.result.first_child() {
            self.result.remove(&child);
        }
        draw_again(&self.result);
    }

    /// Says this alone under the script.
    pub fn say(&self, words: &str) {
        self.empty_result();
        self.result.append(&line(words));
    }

    fn show(&self, proposal: &Proposal, printed: &[String]) {
        if proposal.changes.is_empty() {
            self.say(&tr("The script changes nothing on these photos"));
        } else {
            let [heading, _] = asked_words(proposal);
            self.say(&heading);
            self.result.append(&changes_list(&proposal.changes));
        }
        if let Some(heading) = self.result.first_child() {
            heading.add_css_class("heading");
        }
        if !printed.is_empty() {
            let heading = line(&tr("What the script says"));
            heading.add_css_class("heading");
            self.result.append(&heading);
            let mut lines = printed[..printed.len().min(MOST_PRINTED)].join("\n");
            if printed.len() > MOST_PRINTED {
                lines.push_str("\n…");
            }
            let lines = line(&lines);
            lines.add_css_class("monospace");
            self.result.append(&lines);
        }
    }

    fn show_mistake(&self, error: &str, mark: bool) {
        let Some((number, words)) = line_of(error, &self.file) else {
            return self.say(error);
        };
        self.say(&tr("There is a mistake on line {}").replace("{}", &number.to_string()));
        if let Some(heading) = self.result.first_child() {
            heading.add_css_class("heading");
        }
        self.result.append(&line(words));
        if !mark {
            return;
        }
        let at = number.saturating_sub(1) as i32;
        self.mistakes.add_annotation(&sourceview5::Annotation::new(
            Some(words),
            Some(gio::ThemedIcon::new("dialog-error-symbolic")),
            at,
            sourceview5::AnnotationStyle::Error,
        ));
        if let Some(mut start) = self.buffer.iter_at_line(at) {
            self.buffer.place_cursor(&start);
            self.view.scroll_to_iter(&mut start, 0.1, false, 0.0, 0.0);
        }
    }
}

fn word_of(row: &glib::Object) -> Option<Word> {
    let entry = row.downcast_ref::<gtk::TreeListRow>()?.item();
    let entry = entry.and_downcast::<glib::BoxedAnyObject>()?;
    match &*entry.borrow::<Entry>() {
        Entry::Word(word) => Some(word.clone()),
        Entry::Group { .. } => None,
    }
}

/// Has all of this drawn again. GTK 4.22 leaves the top of the letters of a
/// line that is gone: a change of opacity makes it draw the whole.
fn draw_again(widget: &impl IsA<gtk::Widget>) {
    widget.set_opacity(0.99);
    let drawn = widget.clone();
    glib::timeout_add_local_once(ONE_FRAME, move || drawn.set_opacity(1.0));
}

fn line(words: &str) -> gtk::Label {
    let line = gtk::Label::new(Some(words));
    line.set_xalign(0.0);
    line.set_wrap(true);
    line.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    line.set_selectable(true);
    line.set_focusable(false);
    line
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_child(Some(child));
    scroller
}

/// The line over the script: undo, redo, and the search, whose field is
/// given too.
fn tools(buffer: &sourceview5::Buffer, view: &sourceview5::View) -> (gtk::Box, gtk::SearchEntry) {
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    tools.add_css_class("toolbar");
    let undo = gtk::Button::new();
    dress(&undo, "edit-undo-symbolic", &tr("Undo"));
    undo.set_tooltip_text(Some(&tooltip_with_key(
        &tr("Take back what you wrote last"),
        "<Control>z",
    )));
    let redo = gtk::Button::new();
    dress(&redo, "edit-redo-symbolic", &tr("Redo"));
    redo.set_tooltip_text(Some(&tooltip_with_key(
        &tr("Write again what you took back"),
        "<Control><Shift>z",
    )));
    for (button, can) in [(&undo, "can-undo"), (&redo, "can-redo")] {
        buffer
            .bind_property(can, button, "sensitive")
            .sync_create()
            .build();
        tools.append(button);
    }
    let edited = buffer.clone();
    undo.connect_clicked(move |_| edited.undo());
    let edited = buffer.clone();
    redo.connect_clicked(move |_| edited.redo());

    let sought = sourceview5::SearchSettings::new();
    sought.set_wrap_around(true);
    let search = sourceview5::SearchContext::new(buffer, Some(&sought));
    let field = gtk::SearchEntry::new();
    field.set_hexpand(true);
    field.set_halign(gtk::Align::End);
    field.set_width_request(240);
    field.set_placeholder_text(Some(&tr("Search the script")));
    field.set_tooltip_text(Some(&tooltip_with_key(
        &tr("Enter goes to the next one, Shift+Enter to the one before"),
        "<Control>f",
    )));
    let step = {
        let (view, search) = (view.clone(), search.clone());
        move |forward: bool| {
            let buffer = search.buffer();
            let (start, end) = buffer.selection_bounds().unwrap_or_else(|| {
                let cursor = buffer.iter_at_mark(&buffer.get_insert());
                (cursor, cursor)
            });
            let found = match forward {
                true => search.forward(&end),
                false => search.backward(&start),
            };
            if let Some((start, end, _)) = found {
                buffer.select_range(&start, &end);
                view.scroll_mark_onscreen(&buffer.get_insert());
            }
        }
    };
    let typed = buffer.clone();
    let first = step.clone();
    field.connect_search_changed(move |field| {
        let words = field.text();
        sought.set_search_text((!words.is_empty()).then_some(words.as_str()));
        if !words.is_empty() {
            // From where the last one began: it may still be the one.
            if let Some((start, _)) = typed.selection_bounds() {
                typed.place_cursor(&start);
            }
            first(true);
        }
    });
    let next = step.clone();
    field.connect_activate(move |_| next(true));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let before = step.clone();
    keys.connect_key_pressed(move |_, key, _, held| {
        let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
        if enter && held.contains(gdk::ModifierType::SHIFT_MASK) {
            before(false);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    field.add_controller(keys);
    // Escape leaves the search first; the window closes from the script.
    let written = view.clone();
    field.connect_stop_search(move |field| {
        field.set_text("");
        written.grab_focus();
    });
    tools.append(&field);
    for (icon, about, forward) in [
        ("go-up-symbolic", tr("The one before (Shift+Enter)"), false),
        ("go-down-symbolic", tr("The next one (Enter)"), true),
    ] {
        let button = gtk::Button::from_icon_name(icon);
        button.set_tooltip_text(Some(&about));
        search
            .bind_property("occurrences-count", &button, "sensitive")
            .transform_to(|_, count: i32| Some(count > 0))
            .sync_create()
            .build();
        let step = step.clone();
        button.connect_clicked(move |_| step(forward));
        tools.append(&button);
    }
    (tools, field)
}
